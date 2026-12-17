use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::create_user;
use erp_mini::db::catalogo_repo;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::ErpWorld;

async fn post_mcp_bearer(world: &ErpWorld, token: &str, body: Value) -> (StatusCode, Value) {
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(CONTENT_TYPE, "application/json")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::from(body.to_string()))
                .expect("request post_mcp_bearer"),
        )
        .await
        .expect("response");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn post_mcp_cookie(world: &ErpWorld, cookie: &str, body: Value) -> (StatusCode, Value) {
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/mcp")
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, cookie)
                .body(Body::from(body.to_string()))
                .expect("request post_mcp_cookie"),
        )
        .await
        .expect("response");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, val)
}

async fn mcp_call_current_auth(world: &ErpWorld, body: Value) -> (StatusCode, Value) {
    if let Some(ref raw) = world.ingesta_token_raw {
        post_mcp_bearer(world, raw, body).await
    } else {
        let cookie = world.session_cookie.clone().expect("session_cookie");
        post_mcp_cookie(world, &cookie, body).await
    }
}

#[when("un cliente MCP se inicializa y solicita el catálogo de herramientas con ese API token")]
async fn when_mcp_init_y_tools_list(world: &mut ErpWorld) {
    let raw = world.ingesta_token_raw.clone().expect("raw_token");
    let (st_init, init) = post_mcp_bearer(
        world,
        &raw,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await;
    assert_eq!(st_init, StatusCode::OK);
    assert!(init["result"]["protocolVersion"].is_string());

    let (st_list, list) = post_mcp_bearer(
        world,
        &raw,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    )
    .await;
    world.mcp.last_status = Some(st_list);
    world.mcp.last_json = Some(list);
}

#[then("la sesión MCP responde con las 5 herramientas de introspección e ingesta de maestros")]
fn then_mcp_responde_5_herramientas(world: &mut ErpWorld) {
    assert_eq!(world.mcp.last_status, Some(StatusCode::OK));
    let body = world.mcp.last_json.as_ref().expect("mcp.last_json");
    let tools = body["result"]["tools"].as_array().expect("tools array");
    assert_eq!(tools.len(), 5);
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    for esperado in [
        "ingesta_esquema",
        "catalogo_consultar",
        "ingesta_simular",
        "ingesta_confirmar",
        "ingesta_consultar_lote",
    ] {
        assert!(names.contains(&esperado), "falta herramienta {esperado}");
    }
}

#[when("un cliente MCP intenta descubrir herramientas autenticado con ese Bearer token")]
async fn when_mcp_intenta_tools_list_bearer(world: &mut ErpWorld) {
    let raw = world.ingesta_token_raw.clone().expect("raw_token");
    let (st, body) = post_mcp_bearer(
        world,
        &raw,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(body);
}

#[then("la petición MCP es rechazada por autenticación inválida")]
fn then_mcp_rechazada_auth_invalida(world: &mut ErpWorld) {
    assert_eq!(world.mcp.last_status, Some(StatusCode::UNAUTHORIZED));
}

#[when("el operador intenta invocar el servidor MCP administrativo")]
async fn when_operador_intenta_mcp_admin(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payloads = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "ingesta_esquema", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "catalogo_consultar", "arguments": { "entidad": "productos" } } }),
    ];
    let mut statuses = Vec::with_capacity(4);
    for p in payloads {
        let (st, body) = post_mcp_cookie(world, &cookie, p).await;
        statuses.push(st);
        world.mcp.last_status = Some(st);
        world.mcp.last_json = Some(body);
    }
    world.dash_rbac_statuses = statuses;
}

#[when("un cliente MCP consulta el esquema estructurado de ingesta")]
async fn when_mcp_consulta_esquema(world: &mut ErpWorld) {
    let (st, body) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "ingesta_esquema", "arguments": {} }
        }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(body);
}

#[then("obtiene la definición de entidades, campos enteros exactos, límites de lote y confirmación en dos pasos")]
fn then_obtiene_definicion_esquema(world: &mut ErpWorld) {
    assert_eq!(world.mcp.last_status, Some(StatusCode::OK));
    let sc = &world.mcp.last_json.as_ref().expect("json")["result"]["structuredContent"];
    assert_eq!(sc["limites"]["max_filas_lote"], 1000);
    assert_eq!(sc["politica_unidades_enteras"]["sin_punto_flotante"], true);
    assert!(sc["entidades"]["productos"].is_object());
    assert!(sc["flujo_obligatorio"]["pasos"].is_array());
}

#[when(expr = "un cliente MCP consulta los maestros existentes buscando {string}")]
async fn when_mcp_consulta_maestros(world: &mut ErpWorld, query: String) {
    let (st, body) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "catalogo_consultar",
                "arguments": { "entidad": "productos", "query": query, "solo_activos": true }
            }
        }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(body);
}

#[then(expr = "obtiene el detalle actual del producto {string} con su código SKU y precio sin modificar SQLite")]
async fn then_obtiene_detalle_producto_sin_modificar_sqlite(world: &mut ErpWorld, nombre: String) {
    assert_eq!(world.mcp.last_status, Some(StatusCode::OK));
    let res = &world.mcp.last_json.as_ref().expect("json")["result"];
    assert_eq!(res["isError"], false);
    let items = res["structuredContent"]["items"].as_array().expect("items");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["nombre"], nombre);
    assert_eq!(items[0]["precio_venta_centavos"], 15000);
    assert_eq!(items[0]["codigos"][0]["codigo"], "CAB-25");

    let db = world.db.as_ref().expect("db");
    let lotes: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM ingesta_lotes", [], |r| r.get(0))?))
        .await
        .expect("count ingesta_lotes");
    assert_eq!(lotes, 0);
}

#[when(expr = "un cliente MCP simula un lote upsert para SKU {string} con precio {int} centavos y stock {int}")]
async fn when_mcp_simula_upsert(world: &mut ErpWorld, sku: String, precio: i64, stock: i64) {
    let key = "51515151-5151-4151-8151-515151515151".to_string();
    let lote = json!({
        "idempotency_key": key,
        "modo": "upsert",
        "productos": [{
            "codigo": sku,
            "tipo_codigo": "SKU",
            "nombre": "Cable 2.5mm",
            "precio_venta_centavos": precio,
            "stock_inicial_mili": stock
        }]
    });
    let (st, body) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote }
        }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(body);
    world.mcp.last_lote = Some(lote);
    world.mcp.idempotency_key = Some(key);
}

#[then(expr = "la simulación MCP informa variación de {int} Basis Points y stock preservado sin mutar SQLite")]
async fn then_simulacion_informa_variacion_y_stock_preservado(world: &mut ErpWorld, bp: i64) {
    assert_eq!(world.mcp.last_status, Some(StatusCode::OK));
    let sc = &world.mcp.last_json.as_ref().expect("json")["result"]["structuredContent"];
    assert_eq!(sc["impacto"]["stock_preservado_productos"], 1);
    assert_eq!(sc["impacto"]["variaciones_precio"][0]["variacion_bp"], bp);

    let db = world.db.as_ref().expect("db");
    let (precio_db, stock_db): (i64, i64) = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT precio_venta_centavos, stock_mili FROM productos WHERE nombre = 'Cable 2.5mm'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("query producto");
    assert_eq!(precio_db, 15000);
    assert_eq!(stock_db, 8000);
}

#[then("la simulación MCP emite un token de confirmación efímero ligado al lote simulado")]
fn then_simulacion_emite_token(world: &mut ErpWorld) {
    let sc = &world.mcp.last_json.as_ref().expect("json")["result"]["structuredContent"];
    let tok = sc["confirmation_token"].as_str().expect("confirmation_token");
    assert!(tok.starts_with("mcp_cfm_"));
    assert!(sc["expira_ts"].as_i64().is_some());
    world.mcp.confirmation_token = Some(tok.to_string());
}

#[when(expr = "un cliente MCP simula un lote con monto negativo en {string}")]
async fn when_mcp_simula_monto_negativo(world: &mut ErpWorld, campo: String) {
    let mut prod = json!({
        "codigo": "NEG-MCP",
        "tipo_codigo": "SKU",
        "nombre": "Negativo",
        "precio_venta_centavos": 100
    });
    prod[campo] = json!(-100);
    let lote = json!({
        "idempotency_key": "52525252-5252-4252-8252-525252525252",
        "modo": "crear_solo",
        "productos": [prod]
    });
    let (st, body) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote }
        }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(body);
}

#[then(expr = "la simulación MCP devuelve errores agregados señalando {string} sin emitir token de confirmación")]
fn then_simulacion_devuelve_errores_sin_token(world: &mut ErpWorld, campo: String) {
    let res = &world.mcp.last_json.as_ref().expect("json")["result"];
    assert_eq!(res["isError"], true);
    let sc = &res["structuredContent"];
    assert!(sc.get("confirmation_token").is_none());
    let errs = sc["errores"].as_array().expect("errores");
    assert!(errs.iter().any(|e| e["campo"] == campo));
}

#[when(expr = "un cliente MCP simula y confirma un lote crear_solo para {string} SKU {string} con stock {int}")]
async fn when_mcp_simula_y_confirma(world: &mut ErpWorld, nombre: String, sku: String, stock: i64) {
    let key = "53535353-5353-4353-8353-535353535353".to_string();
    let lote = json!({
        "idempotency_key": key,
        "modo": "crear_solo",
        "productos": [{
            "codigo": sku,
            "tipo_codigo": "SKU",
            "nombre": nombre,
            "precio_venta_centavos": 25000,
            "stock_inicial_mili": stock
        }]
    });
    let (_, sim) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote }
        }),
    )
    .await;
    let tok = sim["result"]["structuredContent"]["confirmation_token"]
        .as_str()
        .expect("confirmation_token")
        .to_string();

    let (st, conf) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": tok, "lote": lote }
            }
        }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(conf);
    world.mcp.idempotency_key = Some(key);
}

#[then(expr = "el producto {string} queda persistido con stock {int} Mili-unidad y búsqueda FTS5 activa")]
async fn then_producto_persistido_con_fts5(world: &mut ErpWorld, nombre: String, stock: i64) {
    assert_eq!(world.mcp.last_status, Some(StatusCode::OK));
    assert_eq!(world.mcp.last_json.as_ref().unwrap()["result"]["isError"], false);

    let db = world.db.as_ref().expect("db");
    let found = catalogo_repo::buscar_productos(db, &nombre, true, 10)
        .await
        .expect("fts5");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].stock_mili, stock);
}

#[then("el lote confirmado queda registrado en la auditoría inmutable de ingesta")]
async fn then_lote_en_auditoria(world: &mut ErpWorld) {
    let key = world.mcp.idempotency_key.as_ref().expect("key").clone();
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM ingesta_lotes WHERE idempotency_key = ?1",
                [key],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("count ingesta_lotes");
    assert_eq!(count, 1);
}

#[when("un cliente MCP intenta confirmar un lote con un token de confirmación desconocido")]
async fn when_mcp_confirma_token_desconocido(world: &mut ErpWorld) {
    let lote = json!({
        "idempotency_key": "54545454-5454-4454-8454-545454545454",
        "modo": "crear_solo",
        "productos": [{
            "codigo": "SIN-SIM",
            "tipo_codigo": "SKU",
            "nombre": "Sin Simulación",
            "precio_venta_centavos": 1000
        }]
    });
    let (st, body) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": "mcp_cfm_desconocido", "lote": lote }
            }
        }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(body);
}

#[then("la confirmación MCP es rechazada por token de confirmación inválido sin mutar SQLite")]
async fn then_confirmacion_rechazada_token_invalido(world: &mut ErpWorld) {
    let res = &world.mcp.last_json.as_ref().expect("json")["result"];
    assert_eq!(res["isError"], true);
    assert_eq!(res["structuredContent"]["codigo_error"], "CONFIRMATION_TOKEN_INVALIDO");
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?))
        .await
        .expect("count productos");
    assert_eq!(count, 0);
}

#[given(expr = "un lote simulado por MCP con un token de confirmación vigente para SKU {string}")]
async fn given_lote_simulado_vigente(world: &mut ErpWorld, sku: String) {
    let key = "55555555-5555-4555-8555-555555555555".to_string();
    let lote = json!({
        "idempotency_key": key,
        "modo": "crear_solo",
        "productos": [{
            "codigo": sku,
            "tipo_codigo": "SKU",
            "nombre": "Taladro",
            "precio_venta_centavos": 10000
        }]
    });
    let (_, sim) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote }
        }),
    )
    .await;
    let tok = sim["result"]["structuredContent"]["confirmation_token"]
        .as_str()
        .expect("confirmation_token")
        .to_string();
    world.mcp.confirmation_token = Some(tok);
    world.mcp.last_lote = Some(lote);
    world.mcp.idempotency_key = Some(key);
}

#[when("el cliente MCP intenta confirmar usando ese token con un precio distinto al simulado")]
async fn when_mcp_confirma_precio_distinto(world: &mut ErpWorld) {
    let tok = world.mcp.confirmation_token.clone().expect("token");
    let mut lote = world.mcp.last_lote.clone().expect("lote");
    lote["productos"][0]["precio_venta_centavos"] = json!(12000);
    let (st, body) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": tok, "lote": lote }
            }
        }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(body);
}

#[then("la confirmación MCP es rechazada por alteración de payload sin mutar SQLite")]
async fn then_confirmacion_rechazada_payload_mismatch(world: &mut ErpWorld) {
    let res = &world.mcp.last_json.as_ref().expect("json")["result"];
    assert_eq!(res["isError"], true);
    assert_eq!(res["structuredContent"]["codigo_error"], "CONFIRMATION_PAYLOAD_MISMATCH");
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?))
        .await
        .expect("count productos");
    assert_eq!(count, 0);
}

#[given(expr = "un token de confirmación MCP en condición {string}")]
async fn given_token_confirmacion_en_condicion(world: &mut ErpWorld, condicion: String) {
    let key = "56565656-5656-4656-8656-565656565656".to_string();
    let lote = json!({
        "idempotency_key": key,
        "modo": "crear_solo",
        "productos": [{
            "codigo": "COND-01",
            "tipo_codigo": "SKU",
            "nombre": "Producto Condición",
            "precio_venta_centavos": 5000
        }]
    });
    let (_, sim) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote }
        }),
    )
    .await;
    let tok = sim["result"]["structuredContent"]["confirmation_token"]
        .as_str()
        .expect("confirmation_token")
        .to_string();

    match condicion.as_str() {
        "expirado" => {
            world.mcp.confirmations.expirar_token(&tok);
        }
        "ya consumido" => {
            // Se consume con un lote distinto con otro idempotency_key o se consume con el mismo lote y luego se reintenta con otro idempotency_key para que no sea idempotente;
            // más directo: confirmamos el mismo lote? Si confirmamos el mismo lote, el reintento con igual idempotency_key devuelve idempotente=true.
            // Para probar CONFIRMATION_TOKEN_CONSUMIDO en HTTP, simulamos otro lote con key2, lo confirmamos, y luego intentamos reusar ese token con key1 o key2 nuevo.
            let key_consumo = "57575757-5757-4757-8757-575757575757".to_string();
            let lote_consumo = json!({
                "idempotency_key": key_consumo,
                "modo": "crear_solo",
                "productos": [{
                    "codigo": "COND-CONS",
                    "tipo_codigo": "SKU",
                    "nombre": "Consumido",
                    "precio_venta_centavos": 5000
                }]
            });
            let (_, sim_c) = mcp_call_current_auth(
                world,
                json!({
                    "jsonrpc": "2.0",
                    "id": 10,
                    "method": "tools/call",
                    "params": { "name": "ingesta_simular", "arguments": lote_consumo }
                }),
            )
            .await;
            let tok_c = sim_c["result"]["structuredContent"]["confirmation_token"]
                .as_str()
                .expect("tok_c")
                .to_string();
            let (_, conf_c) = mcp_call_current_auth(
                world,
                json!({
                    "jsonrpc": "2.0",
                    "id": 11,
                    "method": "tools/call",
                    "params": {
                        "name": "ingesta_confirmar",
                        "arguments": { "confirmation_token": tok_c, "lote": lote_consumo }
                    }
                }),
            )
            .await;
            assert_eq!(conf_c["result"]["isError"], false);
            world.mcp.confirmation_token = Some(tok_c);
            world.mcp.last_lote = Some(lote);
            world.mcp.idempotency_key = Some(key);
            return;
        }
        "emitido para otro administrador" => {
            let db = world.db.as_ref().expect("db");
            create_user(db, "admin_otro", "OtroAdmin#2026", None, Role::Admin)
                .await
                .expect("crear admin_otro");
            let app = world.build_app();
            let res = app
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/login")
                        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                        .body(Body::from("username=admin_otro&password=OtroAdmin#2026"))
                        .expect("login"),
                )
                .await
                .expect("resp");
            let cookie = res
                .headers()
                .get(SET_COOKIE)
                .expect("set-cookie")
                .to_str()
                .unwrap()
                .split(';')
                .next()
                .unwrap()
                .to_string();
            world.mcp.other_admin_cookie = Some(cookie);
        }
        other => panic!("condición desconocida: {other}"),
    }

    world.mcp.confirmation_token = Some(tok);
    world.mcp.last_lote = Some(lote);
    world.mcp.idempotency_key = Some(key);
}

#[when("el cliente MCP intenta confirmar el lote con ese token")]
async fn when_mcp_confirma_con_ese_token(world: &mut ErpWorld) {
    let tok = world.mcp.confirmation_token.clone().expect("token");
    let lote = world.mcp.last_lote.clone().expect("lote");
    let call = json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "tools/call",
        "params": {
            "name": "ingesta_confirmar",
            "arguments": { "confirmation_token": tok, "lote": lote }
        }
    });
    let (st, body) = if let Some(ref other_cookie) = world.mcp.other_admin_cookie {
        post_mcp_cookie(world, other_cookie, call).await
    } else {
        mcp_call_current_auth(world, call).await
    };
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(body);
}

#[then(expr = "la confirmación MCP es rechazada por {string} sin mutar SQLite")]
async fn then_confirmacion_rechazada_por_motivo(world: &mut ErpWorld, motivo: String) {
    let expected_code = match motivo.as_str() {
        "expiración" => "CONFIRMATION_TOKEN_EXPIRADO",
        "reutilización" => "CONFIRMATION_TOKEN_CONSUMIDO",
        "autor distinto" => "CONFIRMATION_TOKEN_AUTOR_INVALIDO",
        other => panic!("motivo inesperado: {other}"),
    };
    let res = &world.mcp.last_json.as_ref().expect("json")["result"];
    assert_eq!(res["isError"], true);
    assert_eq!(res["structuredContent"]["codigo_error"], expected_code);

    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM producto_codigos WHERE codigo = 'COND-01'",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("count COND-01");
    assert_eq!(count, 0);
}

#[given("un lote de ingesta confirmado previamente mediante MCP con un idempotency_key determinado")]
async fn given_lote_confirmado_previamente_mcp(world: &mut ErpWorld) {
    let key = "58585858-5858-4858-8858-585858585858".to_string();
    let lote = json!({
        "idempotency_key": key,
        "modo": "crear_solo",
        "productos": [{
            "codigo": "IDEMP-MCP-01",
            "tipo_codigo": "SKU",
            "nombre": "Producto MCP Idempotente",
            "precio_venta_centavos": 4200,
            "stock_inicial_mili": 3000
        }]
    });
    let (_, sim) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "ingesta_simular", "arguments": lote }
        }),
    )
    .await;
    let tok = sim["result"]["structuredContent"]["confirmation_token"]
        .as_str()
        .expect("token")
        .to_string();
    let (_, conf) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": tok, "lote": lote }
            }
        }),
    )
    .await;
    assert_eq!(conf["result"]["isError"], false);
    world.mcp.confirmation_token = Some(tok);
    world.mcp.last_lote = Some(lote);
    world.mcp.idempotency_key = Some(key);
}

#[when("el cliente MCP reintenta confirmar el mismo lote con idéntico idempotency_key y consulta su auditoría")]
async fn when_mcp_reintenta_y_consulta_auditoria(world: &mut ErpWorld) {
    let tok = world.mcp.confirmation_token.clone().expect("token");
    let lote = world.mcp.last_lote.clone().expect("lote");
    let key = world.mcp.idempotency_key.clone().expect("key");

    let (st, conf) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "ingesta_confirmar",
                "arguments": { "confirmation_token": tok, "lote": lote }
            }
        }),
    )
    .await;
    world.mcp.last_status = Some(st);
    world.mcp.last_json = Some(conf);

    let (st_q, audit) = mcp_call_current_auth(
        world,
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "ingesta_consultar_lote",
                "arguments": { "idempotency_key": key }
            }
        }),
    )
    .await;
    assert_eq!(st_q, StatusCode::OK);
    world.mcp.consulta_json = Some(audit);
}

#[then("la confirmación devuelve el resultado idempotente original sin duplicar entidades ni stock")]
async fn then_mcp_confirmacion_idempotente(world: &mut ErpWorld) {
    let res = &world.mcp.last_json.as_ref().expect("json")["result"];
    assert_eq!(res["isError"], false);
    assert_eq!(res["structuredContent"]["idempotente"], true);

    let db = world.db.as_ref().expect("db");
    let (count, stock): (i64, i64) = db
        .reader()
        .query(|conn| {
            Ok((
                conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?,
                conn.query_row(
                    "SELECT stock_mili FROM productos WHERE nombre = 'Producto MCP Idempotente'",
                    [],
                    |r| r.get(0),
                )?,
            ))
        })
        .await
        .expect("query idemp mcp");
    assert_eq!(count, 1);
    assert_eq!(stock, 3000);
}

#[then("la consulta MCP de auditoría devuelve el resumen inmutable del lote")]
fn then_mcp_consulta_auditoria_ok(world: &mut ErpWorld) {
    let key = world.mcp.idempotency_key.as_ref().expect("key");
    let res = &world.mcp.consulta_json.as_ref().expect("consulta")["result"];
    assert_eq!(res["isError"], false);
    assert_eq!(res["structuredContent"]["idempotency_key"], key.as_str());
    assert_eq!(res["structuredContent"]["resumen"]["productos"]["creados"], 1);
}
