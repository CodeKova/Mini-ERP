use axum::body::Body;
use axum::http::header::{ALLOW, AUTHORIZATION, CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{create_user, reset_admin};
use erp_mini::auth::tokens::{create_api_token_by_username, revoke_api_token};
use erp_mini::config::Config;
use erp_mini::db::Database;
use erp_mini::domain::ingesta::MAX_PAYLOAD_BYTES;
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_app() -> (TempDir, AppState, axum::Router, String) {
    let dir = TempDir::new().unwrap();
    let config = Config {
        db_path: dir.path().join("mcp-integ.db"),
        ..Default::default()
    };
    let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();
    reset_admin(&db, "admin", "ClaveSegura#2026").unwrap();
    let (_, raw_token) = create_api_token_by_username(&db, "admin", "agente-mcp", None)
        .await
        .unwrap();
    let templates = TemplateEngine::new().unwrap();
    let state = AppState::new(db, config, templates);
    let app = build_router(state.clone());
    (dir, state, app, raw_token)
}

async fn login_cookie(app: &axum::Router, username: &str, password: &str) -> String {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/login")
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("username={username}&password={password}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.headers()
        .get(SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

async fn mcp_call_bearer(app: &axum::Router, token: &str, body: Value) -> (StatusCode, Value) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(CONTENT_TYPE, "application/json")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn mcp_call_cookie(app: &axum::Router, cookie: &str, body: Value) -> (StatusCode, Value) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, cookie)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

#[tokio::test]
async fn mcp_auth_bearer_cookie_rbac_y_limite_payload() {
    let (_dir, state, app, raw_token) = setup_app().await;
    create_user(&state.db, "caja1", "caja123", None, Role::Caja)
        .await
        .unwrap();
    create_user(&state.db, "vend1", "vend123", None, Role::Vendedor)
        .await
        .unwrap();

    // GET /mcp -> 405 + Allow: POST
    let get_res = app
        .clone()
        .oneshot(Request::builder().method(Method::GET).uri("/mcp").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(get_res.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(get_res.headers().get(ALLOW).unwrap(), "POST");

    // Bearer ADMIN -> initialize y tools/list
    let (st_init, init) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await;
    assert_eq!(st_init, StatusCode::OK);
    assert_eq!(init["result"]["serverInfo"]["name"], "erp-mini-mcp");

    let admin_cookie = login_cookie(&app, "admin", "ClaveSegura#2026").await;
    let (st_list, list) = mcp_call_cookie(
        &app,
        &admin_cookie,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    )
    .await;
    assert_eq!(st_list, StatusCode::OK);
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 5);

    // Roles CAJA y VENDEDOR -> 403 Forbidden
    for (u, p) in [("caja1", "caja123"), ("vend1", "vend123")] {
        let cookie = login_cookie(&app, u, p).await;
        let (st, _) = mcp_call_cookie(
            &app,
            &cookie,
            json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }

    // Payload > 2 MiB -> 413 Payload Too Large
    let oversized = "x".repeat(MAX_PAYLOAD_BYTES + 128);
    let res_413 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(CONTENT_TYPE, "application/json")
                .header(AUTHORIZATION, format!("Bearer {raw_token}"))
                .body(Body::from(oversized))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_413.status(), StatusCode::PAYLOAD_TOO_LARGE);

    // Token revocado -> 401
    let (tok_rev_info, tok_rev_raw) = create_api_token_by_username(&state.db, "admin", "rev", None)
        .await
        .unwrap();
    revoke_api_token(&state.db, tok_rev_info.id).await.unwrap();
    let (st_rev, _) = mcp_call_bearer(
        &app,
        &tok_rev_raw,
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/list" }),
    )
    .await;
    assert_eq!(st_rev, StatusCode::UNAUTHORIZED);

    // Token expirado -> 401
    let (tok_exp_info, tok_exp_raw) = create_api_token_by_username(&state.db, "admin", "exp", Some(1))
        .await
        .unwrap();
    state
        .db
        .writer()
        .execute(move |conn| {
            conn.execute("UPDATE api_tokens SET expira_ts = 1 WHERE id = ?1", [tok_exp_info.id])?;
            Ok(())
        })
        .await
        .unwrap();
    let (st_exp, _) = mcp_call_bearer(
        &app,
        &tok_exp_raw,
        json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/list" }),
    )
    .await;
    assert_eq!(st_exp, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn mcp_flujo_completo_cinco_tools_variacion_bp_y_human_in_the_loop() {
    let (_dir, state, app, raw_token) = setup_app().await;

    // 1. ingesta_esquema
    let (_, esq) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 10,
            "method": "tools/call",
            "params": { "name": "ingesta_esquema", "arguments": {} }
        }),
    )
    .await;
    assert_eq!(esq["result"]["isError"], false);
    assert_eq!(esq["result"]["structuredContent"]["limites"]["max_filas_lote"], 1000);

    // 2. Simular y confirmar creación inicial de Cable 2.5mm (CAB-25) a 15000 centavos, stock 8000
    let lote_init = json!({
        "idempotency_key": "11111111-1111-4111-8111-111111111111",
        "modo": "crear_solo",
        "productos": [{
            "codigo": "CAB-25",
            "tipo_codigo": "SKU",
            "nombre": "Cable 2.5mm",
            "precio_venta_centavos": 15000,
            "stock_inicial_mili": 8000
        }]
    });
    let (_, sim1) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 11,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote_init }
        }),
    )
    .await;
    assert_eq!(sim1["result"]["isError"], false);
    let cfm1 = sim1["result"]["structuredContent"]["confirmation_token"]
        .as_str()
        .unwrap()
        .to_string();

    let (_, conf1) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 12,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": cfm1, "lote": lote_init }
            }
        }),
    )
    .await;
    assert_eq!(conf1["result"]["isError"], false);
    assert_eq!(conf1["result"]["structuredContent"]["resumen"]["productos"]["creados"], 1);

    // 3. catalogo_consultar
    let (_, cat) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 13,
            "method": "tools/call",
            "params": {
                "name": "catalogo_consultar",
                "arguments": { "entidad": "productos", "query": "CAB-25", "solo_activos": true }
            }
        }),
    )
    .await;
    assert_eq!(cat["result"]["isError"], false);
    assert_eq!(cat["result"]["structuredContent"]["total"], 1);
    assert_eq!(cat["result"]["structuredContent"]["items"][0]["precio_venta_centavos"], 15000);

    // 4. ingesta_simular upsert CAB-25 15000 -> 19500 (+3000 bp) con stock_inicial_mili 99000 (preservado)
    let lote_upsert = json!({
        "idempotency_key": "22222222-2222-4222-8222-222222222222",
        "modo": "upsert",
        "productos": [{
            "codigo": "CAB-25",
            "tipo_codigo": "SKU",
            "nombre": "Cable 2.5mm",
            "precio_venta_centavos": 19500,
            "stock_inicial_mili": 99000
        }]
    });
    let (_, sim2) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 14,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote_upsert }
        }),
    )
    .await;
    assert_eq!(sim2["result"]["isError"], false);
    let sc2 = &sim2["result"]["structuredContent"];
    assert_eq!(sc2["impacto"]["stock_preservado_productos"], 1);
    assert_eq!(sc2["impacto"]["variaciones_precio"][0]["variacion_bp"], 3000);
    let cfm2 = sc2["confirmation_token"].as_str().unwrap().to_string();

    // Rechazo por payload alterado
    let mut lote_alterado = lote_upsert.clone();
    lote_alterado["productos"][0]["precio_venta_centavos"] = json!(21000);
    let (_, alt_res) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 15,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": cfm2, "lote": lote_alterado }
            }
        }),
    )
    .await;
    assert_eq!(alt_res["result"]["isError"], true);
    assert_eq!(
        alt_res["result"]["structuredContent"]["codigo_error"],
        "CONFIRMATION_PAYLOAD_MISMATCH"
    );

    // Rechazo por otro administrador
    create_user(&state.db, "admin2", "Admin2#2026", None, Role::Admin)
        .await
        .unwrap();
    let admin2_cookie = login_cookie(&app, "admin2", "Admin2#2026").await;
    let (_, otro_res) = mcp_call_cookie(
        &app,
        &admin2_cookie,
        json!({
            "jsonrpc": "2.0",
            "id": 16,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": cfm2, "lote": lote_upsert }
            }
        }),
    )
    .await;
    assert_eq!(otro_res["result"]["isError"], true);
    assert_eq!(
        otro_res["result"]["structuredContent"]["codigo_error"],
        "CONFIRMATION_TOKEN_AUTOR_INVALIDO"
    );

    // Confirmación válida con concurrencia (2 llamadas simultáneas sobre el mismo token y distinto idempotency o igual)
    // Probamos primero que cfm2 sigue válido y confirma
    let (_, conf2) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 17,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": cfm2, "lote": lote_upsert }
            }
        }),
    )
    .await;
    assert_eq!(conf2["result"]["isError"], false);

    // Reintento idempotente post-commit
    let (_, idemp) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 18,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": "mcp_cfm_cualquiera", "lote": lote_upsert }
            }
        }),
    )
    .await;
    assert_eq!(idemp["result"]["isError"], false);
    assert_eq!(idemp["result"]["structuredContent"]["idempotente"], true);

    // 5. ingesta_consultar_lote
    let (_, audit) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 19,
            "method": "tools/call",
            "params": {
                "name": "ingesta_consultar_lote",
                "arguments": { "idempotency_key": "22222222-2222-4222-8222-222222222222" }
            }
        }),
    )
    .await;
    assert_eq!(audit["result"]["isError"], false);
    assert_eq!(
        audit["result"]["structuredContent"]["idempotency_key"],
        "22222222-2222-4222-8222-222222222222"
    );

    // Verificar expiración de token
    let lote_exp = json!({
        "idempotency_key": "33333333-3333-4333-8333-333333333333",
        "modo": "crear_solo",
        "productos": [{
            "codigo": "EXP-01",
            "tipo_codigo": "SKU",
            "nombre": "Expirado",
            "precio_venta_centavos": 500
        }]
    });
    let (_, sim_exp) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 20,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote_exp }
        }),
    )
    .await;
    let tok_exp = sim_exp["result"]["structuredContent"]["confirmation_token"]
        .as_str()
        .unwrap()
        .to_string();
    state.mcp_confirmations.expirar_token(&tok_exp);

    let (_, res_exp) = mcp_call_bearer(
        &app,
        &raw_token,
        json!({
            "jsonrpc": "2.0",
            "id": 21,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": tok_exp, "lote": lote_exp }
            }
        }),
    )
    .await;
    assert_eq!(
        res_exp["result"]["structuredContent"]["codigo_error"],
        "CONFIRMATION_TOKEN_EXPIRADO"
    );
}
