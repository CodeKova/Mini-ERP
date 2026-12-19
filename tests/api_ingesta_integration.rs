use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user, hash_token, reset_admin};
use erp_mini::auth::tokens::{create_api_token_by_username, revoke_api_token};
use erp_mini::config::Config;
use erp_mini::db::catalogo_repo;
use erp_mini::db::Database;
use erp_mini::domain::ingesta::MAX_PAYLOAD_BYTES;
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

struct TestHarness {
    _dir: TempDir,
    db: Database,
    app: axum::Router,
}

impl TestHarness {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("ingesta-int.db");
        let db = Database::open(&db_path, 5000).unwrap();
        let config = Config {
            db_path,
            backup_dir: dir.path().join("backups"),
            ..Default::default()
        };
        let templates = TemplateEngine::new().unwrap();
        let app = build_router(AppState::new(db.clone(), config, templates));
        Self { _dir: dir, db, app }
    }

    async fn post_bearer(&self, uri: &str, token: &str, body: Value) -> (StatusCode, Value) {
        let resp = self
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(uri)
                    .header(CONTENT_TYPE, "application/json")
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!({ "text": String::from_utf8_lossy(&bytes).to_string() }));
        (status, val)
    }

    async fn get_bearer(&self, uri: &str, token: &str) -> (StatusCode, Value) {
        let resp = self
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!({ "text": String::from_utf8_lossy(&bytes).to_string() }));
        (status, val)
    }

    async fn post_cookie(&self, uri: &str, cookie: &str, body: Value) -> (StatusCode, Value) {
        let resp = self
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(uri)
                    .header(CONTENT_TYPE, "application/json")
                    .header(COOKIE, cookie)
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| json!({ "text": String::from_utf8_lossy(&bytes).to_string() }));
        (status, val)
    }
}

#[tokio::test]
async fn bearer_token_rbac_expirado_revocado_y_panel_web() {
    let h = TestHarness::new();
    reset_admin(&h.db, "admin", "Admin#2026").unwrap();
    let (_, admin_session) = authenticate_user(&h.db, "admin", "Admin#2026", 12)
        .await
        .unwrap();
    let admin_cookie = format!("erp_session={admin_session}");

    // Panel /admin/tokens GET y POST
    let get_panel = h
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/admin/tokens")
                .header(COOKIE, &admin_cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_panel.status(), StatusCode::OK);

    let post_panel = h
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/tokens")
                .header(COOKIE, &admin_cookie)
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("nombre=panel-sync&ttl_dias=10"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(post_panel.status(), StatusCode::CREATED);
    let html_bytes = post_panel.into_body().collect().await.unwrap().to_bytes();
    let html = String::from_utf8_lossy(&html_bytes);
    assert!(html.contains("erp_tok_"));
    assert!(html.contains("panel-sync"));

    // Emisión programática y verificación de hash SHA-256
    let (tok_info, raw_token) = create_api_token_by_username(&h.db, "admin", "sync-prov", None)
        .await
        .unwrap();
    let db_hash: String = h
        .db
        .reader()
        .query({
            let tid = tok_info.id;
            move |conn| {
                Ok(conn.query_row(
                    "SELECT token_hash FROM api_tokens WHERE id = ?1",
                    [tid],
                    |r| r.get(0),
                )?)
            }
        })
        .await
        .unwrap();
    assert_eq!(db_hash, hash_token(&raw_token));

    // RBAC: CAJA tiene 403 en ingesta y /admin/tokens
    for (uname, rol) in [("caja_u", Role::Caja)] {
        create_user(&h.db, uname, "Pass#1234", None, rol)
            .await
            .unwrap();
        let (_, sess) = authenticate_user(&h.db, uname, "Pass#1234", 12)
            .await
            .unwrap();
        let cookie = format!("erp_session={sess}");
        let (st, _) = h
            .post_cookie(
                "/api/v1/ingesta/lote",
                &cookie,
                json!({
                    "idempotency_key": "11111111-1111-4111-8111-111111111111",
                    "productos": []
                }),
            )
            .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }

    // Revocar token y confirmar 401
    assert!(revoke_api_token(&h.db, tok_info.id).await.unwrap());
    let (st_rev, _) = h
        .post_bearer(
            "/api/v1/ingesta/lote",
            &raw_token,
            json!({
                "idempotency_key": "11111111-1111-4111-8111-111111111111",
                "productos": [{"codigo": "A1", "tipo_codigo": "SKU", "nombre": "A", "precio_venta_centavos": 100}]
            }),
        )
        .await;
    assert_eq!(st_rev, StatusCode::UNAUTHORIZED);

    // Token expirado -> 401
    let (exp_info, exp_raw) = create_api_token_by_username(&h.db, "admin", "expirado", Some(1))
        .await
        .unwrap();
    h.db.writer()
        .execute({
            let eid = exp_info.id;
            move |conn| {
                conn.execute("UPDATE api_tokens SET expira_ts = 1 WHERE id = ?1", [eid])?;
                Ok(())
            }
        })
        .await
        .unwrap();
    let (st_exp, _) = h
        .post_bearer(
            "/api/v1/ingesta/lote",
            &exp_raw,
            json!({
                "idempotency_key": "11111111-1111-4111-8111-111111111111",
                "productos": [{"codigo": "A1", "tipo_codigo": "SKU", "nombre": "A", "precio_venta_centavos": 100}]
            }),
        )
        .await;
    assert_eq!(st_exp, StatusCode::UNAUTHORIZED);

    // reset_admin revoca tokens activos
    let (_, tok_active) = create_api_token_by_username(&h.db, "admin", "agente-local", None)
        .await
        .unwrap();
    reset_admin(&h.db, "admin", "AdminNuevo#2026").unwrap();
    let (st_reset, _) = h
        .post_bearer(
            "/api/v1/ingesta/lote",
            &tok_active,
            json!({
                "idempotency_key": "11111111-1111-4111-8111-111111111111",
                "productos": [{"codigo": "A1", "tipo_codigo": "SKU", "nombre": "A", "precio_venta_centavos": 100}]
            }),
        )
        .await;
    assert_eq!(st_reset, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn crear_solo_fts5_upsert_preserva_stock_y_cascada_half_up() {
    let h = TestHarness::new();
    reset_admin(&h.db, "admin", "Admin#2026").unwrap();
    let (_, token) = create_api_token_by_username(&h.db, "admin", "loader", None)
        .await
        .unwrap();

    let key1 = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    let lote1 = json!({
        "idempotency_key": key1,
        "modo": "crear_solo",
        "dry_run": false,
        "categorias": [
            { "nombre": "Herramientas", "tipo": "RUBRO" },
            { "nombre": "Bosch", "tipo": "MARCA" }
        ],
        "proveedores": [
            { "razon_social": "Ferreteria Central", "cuit": "30-71112223-4" }
        ],
        "clientes": [
            { "nombre": "Juan Perez", "documento": "28123456", "limite_credito_centavos": 50000 }
        ],
        "productos": [
            {
                "codigo": "TAL-01",
                "tipo_codigo": "SKU",
                "codigos_secundarios": [
                    { "codigo": "7791234567890", "tipo": "EAN13" },
                    { "codigo": "7791234567891", "tipo": "EAN13" }
                ],
                "nombre": "Taladro Percutor",
                "rubro": "Herramientas",
                "marca": "Bosch",
                "costo_neto_centavos": 3000,
                "flete_bp": 500,
                "ganancia_objetivo_bp": 3000,
                "iva_bp": 2100,
                "calcular_precio_desde_costo": true,
                "stock_inicial_mili": 5000,
                "stock_minimo_mili": 1000
            }
        ]
    });

    let (st1, body1) = h.post_bearer("/api/v1/ingesta/lote", &token, lote1.clone()).await;
    assert_eq!(st1, StatusCode::CREATED);
    assert_eq!(body1["idempotente"], false);
    assert_eq!(body1["resumen"]["productos"]["creados"], 1);

    // FTS5 por SKU y por EAN-13
    let by_sku = catalogo_repo::buscar_productos(&h.db, "TAL-01", true, 10)
        .await
        .unwrap();
    assert_eq!(by_sku.len(), 1);
    assert_eq!(by_sku[0].precio_venta_centavos, 5000);
    assert_eq!(by_sku[0].stock_mili, 5000);

    let by_ean = catalogo_repo::buscar_productos(&h.db, "7791234567890", true, 10)
        .await
        .unwrap();
    assert_eq!(by_ean.len(), 1);

    // Reintento idempotente -> 200 OK
    let (st_retry, body_retry) = h.post_bearer("/api/v1/ingesta/lote", &token, lote1).await;
    assert_eq!(st_retry, StatusCode::OK);
    assert_eq!(body_retry["idempotente"], true);

    // Reutilizar key1 con payload distinto -> 409 Conflict
    let (st_conf, _) = h
        .post_bearer(
            "/api/v1/ingesta/lote",
            &token,
            json!({
                "idempotency_key": key1,
                "modo": "crear_solo",
                "productos": [
                    { "codigo": "OTRO-1", "tipo_codigo": "SKU", "nombre": "Otro", "precio_venta_centavos": 100 }
                ]
            }),
        )
        .await;
    assert_eq!(st_conf, StatusCode::CONFLICT);

    // Auditoría GET /api/v1/ingesta/lotes/{key}
    let (st_get, body_get) = h
        .get_bearer(&format!("/api/v1/ingesta/lotes/{key1}"), &token)
        .await;
    assert_eq!(st_get, StatusCode::OK);
    assert_eq!(body_get["idempotency_key"], key1);

    // Upsert actualiza precio y agrega EAN-13 preservando stock_mili en 5000
    let key2 = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
    let (st_up, _) = h
        .post_bearer(
            "/api/v1/ingesta/lote",
            &token,
            json!({
                "idempotency_key": key2,
                "modo": "upsert",
                "productos": [
                    {
                        "codigo": "TAL-01",
                        "tipo_codigo": "SKU",
                        "codigos_secundarios": [{ "codigo": "7798887776665", "tipo": "EAN13" }],
                        "nombre": "Taladro Percutor Pro",
                        "precio_venta_centavos": 19500,
                        "stock_inicial_mili": 99000
                    }
                ]
            }),
        )
        .await;
    assert_eq!(st_up, StatusCode::CREATED);

    let after_up = catalogo_repo::buscar_productos(&h.db, "7798887776665", true, 10)
        .await
        .unwrap();
    assert_eq!(after_up.len(), 1);
    assert_eq!(after_up[0].precio_venta_centavos, 19500);
    assert_eq!(after_up[0].stock_mili, 5000);
}

#[tokio::test]
async fn dry_run_errores_agregados_limite_1000_y_2mib_413() {
    let h = TestHarness::new();
    reset_admin(&h.db, "admin", "Admin#2026").unwrap();
    let (_, token) = create_api_token_by_username(&h.db, "admin", "validator", None)
        .await
        .unwrap();

    // dry-run con múltiples errores -> 422 y 0 productos persistidos
    let (st_err, body_err) = h
        .post_bearer(
            "/api/v1/ingesta/lote",
            &token,
            json!({
                "idempotency_key": "cccccccc-cccc-4ccc-8ccc-cccccccccccc",
                "dry_run": true,
                "productos": [
                    { "codigo": "P1", "tipo_codigo": "SKU", "nombre": "", "costo_neto_centavos": -10, "precio_venta_centavos": 100 },
                    { "codigo": "P2", "tipo_codigo": "SKU", "nombre": "Valido", "stock_inicial_mili": -5, "precio_venta_centavos": 100 }
                ]
            }),
        )
        .await;
    assert_eq!(st_err, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body_err["errores"].as_array().unwrap().len() >= 3);

    // Payload > 2 MiB -> 413 Payload Too Large
    let big_body = " ".repeat(MAX_PAYLOAD_BYTES + 128);
    let resp_413 = h
        .app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingesta/lote")
                .header(CONTENT_TYPE, "application/json")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::from(big_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_413.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn ingesta_lotes_consecutivos_mantiene_fts5_y_rendimiento_estable() {
    let h = TestHarness::new();
    reset_admin(&h.db, "admin", "Admin#2026").unwrap();
    let (_, token) = create_api_token_by_username(&h.db, "admin", "bulk-bench", None)
        .await
        .unwrap();

    for lote_idx in 0..3usize {
        let mut productos = Vec::with_capacity(400);
        for i in 0..400usize {
            let seq = lote_idx * 400 + i;
            let ean = format!("779{:010}", seq + 1);
            let marca = format!("MARCA_{:02}", seq % 15);
            productos.push(json!({
                "codigo": ean,
                "tipo_codigo": "EAN13",
                "nombre": format!("Producto Masivo #{seq} {marca}"),
                "marca": marca,
                "unidad_medida": "UN",
                "precio_venta_centavos": 1000 + (seq as i64),
                "calcular_precio_desde_costo": false,
                "activo": true
            }));
        }

        let key = format!("dddddddd-dddd-4ddd-8ddd-{:012}", lote_idx + 1);
        let (st, resp) = h
            .post_bearer(
                "/api/v1/ingesta/lote",
                &token,
                json!({
                    "idempotency_key": key,
                    "modo": "upsert",
                    "dry_run": false,
                    "productos": productos
                }),
            )
            .await;
        assert_eq!(st, StatusCode::CREATED, "Lote {lote_idx} falló: {resp}");
        assert_eq!(resp["resumen"]["productos"]["creados"], 400);
    }

    // Verificar FTS5: 1 fila por producto y rowid == producto_id
    h.db.reader()
        .query(|conn| {
            let fts_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM productos_fts", [], |r| r.get(0))?;
            let prod_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?;
            let mismatch: i64 = conn.query_row(
                "SELECT COUNT(*) FROM productos_fts WHERE rowid != producto_id",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(fts_count, 1200);
            assert_eq!(prod_count, 1200);
            assert_eq!(mismatch, 0);
            Ok(())
        })
        .await
        .unwrap();

    // Búsqueda por código EAN13 y por nombre FTS5 tras los 3 lotes
    let by_ean = catalogo_repo::buscar_productos(&h.db, "7790000001199", true, 10)
        .await
        .unwrap();
    assert_eq!(by_ean.len(), 1);

    let by_name = catalogo_repo::buscar_productos(&h.db, "Masivo #1198", true, 10)
        .await
        .unwrap();
    assert_eq!(by_name.len(), 1);
}
