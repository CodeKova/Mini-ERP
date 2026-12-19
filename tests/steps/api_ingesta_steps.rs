use axum::body::Body;
use axum::http::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::auth::session::{hash_token, reset_admin};
use erp_mini::auth::tokens::{create_api_token_by_username, list_api_tokens, revoke_api_token};
use erp_mini::db::catalogo_repo;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::ErpWorld;

async fn post_ingesta_bearer(world: &ErpWorld, token: &str, payload: Value) -> (StatusCode, Value) {
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/v1/ingesta/lote")
                .header(CONTENT_TYPE, "application/json")
                .header(AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::from(payload.to_string()))
                .expect("request post_ingesta_bearer"),
        )
        .await
        .expect("response");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let val = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!({ "text": String::from_utf8_lossy(&bytes).to_string() }));
    (status, val)
}

async fn get_ingesta_cookie(world: &ErpWorld, uri: &str, cookie: &str) -> (StatusCode, Value) {
    world.get_json(uri, cookie).await
}

async fn asegurar_usuario_admin_canonico(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let exists: bool = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM usuarios WHERE username = 'admin')",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("check admin");
    if !exists {
        reset_admin(&db, "admin", "ClaveInicial#2026").expect("reset_admin");
    }
}

async fn crear_producto_seed(
    world: &mut ErpWorld,
    nombre: &str,
    sku: &str,
    stock_mili: i64,
    precio_centavos: i64,
) {
    let db = world.ensure_db(5000).clone();
    let nombre_owned = nombre.to_string();
    let sku_owned = sku.to_string();
    let norm = erp_mini::domain::catalogo::normalizar_texto_busqueda(&nombre_owned);
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, stock_mili, precio_venta_centavos, activo, creado_ts)
                 VALUES (?1, ?2, 'UN', ?3, ?4, 1, 100)",
                rusqlite::params![nombre_owned, norm, stock_mili, precio_centavos],
            )?;
            let pid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, 'SKU')",
                rusqlite::params![pid, sku_owned],
            )?;
            Ok(())
        })
        .await
        .expect("seed producto");
}

#[when(expr = "el administrador genera un API token llamado {string}")]
async fn when_admin_genera_api_token(world: &mut ErpWorld, nombre: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/tokens")
                .header(COOKIE, &cookie)
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("nombre={nombre}")))
                .expect("request crear token"),
        )
        .await
        .expect("response");
    assert_eq!(resp.status(), StatusCode::CREATED);
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_string();

    let start = html.find("erp_tok_").expect("secreto erp_tok_ en HTML");
    let rest = &html[start..];
    let end = rest.find('<').unwrap_or(rest.len());
    let raw_token = rest[..end].trim().to_string();

    let db = world.db.as_ref().expect("db");
    let tokens = list_api_tokens(db, None).await.expect("list_api_tokens");
    let created = tokens
        .into_iter()
        .find(|t| t.nombre == nombre)
        .expect("token creado en DB");

    world.ingesta_token_id = Some(created.id);
    world.ingesta_token_raw = Some(raw_token);
    world.ingesta_token_panel_html = Some(html);
}

#[then("el secreto del API token se expone una única vez")]
async fn then_secreto_expone_una_sola_vez(world: &mut ErpWorld) {
    let raw = world.ingesta_token_raw.as_ref().expect("raw_token");
    let html_creacion = world
        .ingesta_token_panel_html
        .as_ref()
        .expect("html creacion");
    assert!(html_creacion.contains(raw));

    let cookie = world.session_cookie.clone().expect("session_cookie");
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/admin/tokens")
                .header(COOKIE, &cookie)
                .body(Body::empty())
                .expect("request get /admin/tokens"),
        )
        .await
        .expect("response");
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let html_listado = String::from_utf8_lossy(&bytes);
    assert!(!html_listado.contains(raw));
}

#[then("el API token queda almacenado como hash SHA-256")]
async fn then_api_token_en_hash_sha256(world: &mut ErpWorld) {
    let raw = world.ingesta_token_raw.as_ref().expect("raw_token").clone();
    let tid = world.ingesta_token_id.expect("token_id");
    let db = world.db.as_ref().expect("db");
    let stored_hash: String = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT token_hash FROM api_tokens WHERE id = ?1",
                [tid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("query token_hash");
    assert_eq!(stored_hash, hash_token(&raw));
    assert_ne!(stored_hash, raw);
}

#[then("la ingesta mediante Bearer con ese API token queda autorizada")]
async fn then_ingesta_bearer_autorizada(world: &mut ErpWorld) {
    let raw = world.ingesta_token_raw.as_ref().expect("raw_token");
    let (status, _) = post_ingesta_bearer(
        world,
        raw,
        json!({
            "idempotency_key": "10101010-1010-4010-8010-101010101010",
            "dry_run": true,
            "productos": [
                { "codigo": "AUTH-OK", "tipo_codigo": "SKU", "nombre": "Test Auth", "precio_venta_centavos": 100 }
            ]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[given(expr = "un API token de administrador en estado {string}")]
async fn given_api_token_en_estado(world: &mut ErpWorld, estado: String) {
    asegurar_usuario_admin_canonico(world).await;
    let db = world.db.as_ref().expect("db").clone();
    let (info, raw) = create_api_token_by_username(&db, "admin", "tok-test", Some(1))
        .await
        .expect("crear token");

    match estado.as_str() {
        "revocado" => {
            revoke_api_token(&db, info.id).await.expect("revocar");
        }
        "expirado" => {
            db.writer()
                .execute(move |conn| {
                    conn.execute("UPDATE api_tokens SET expira_ts = 1 WHERE id = ?1", [info.id])?;
                    Ok(())
                })
                .await
                .expect("expirar token");
        }
        other => panic!("estado_token desconocido: {other}"),
    }

    world.ingesta_token_id = Some(info.id);
    world.ingesta_token_raw = Some(raw);
}

#[when("se envía un lote de ingesta autenticado con ese Bearer token")]
async fn when_envia_lote_con_bearer_token(world: &mut ErpWorld) {
    let raw = world.ingesta_token_raw.as_ref().expect("raw_token");
    let (status, body) = post_ingesta_bearer(
        world,
        raw,
        json!({
            "idempotency_key": "20202020-2020-4020-8020-202020202020",
            "productos": [
                { "codigo": "TOK-INV", "tipo_codigo": "SKU", "nombre": "Prod", "precio_venta_centavos": 100 }
            ]
        }),
    )
    .await;
    world.ingesta_last_status = Some(status);
    world.ingesta_last_json = Some(body);
}

#[then("la petición de ingesta es rechazada por autenticación inválida")]
fn then_ingesta_rechazada_auth_invalida(world: &mut ErpWorld) {
    assert_eq!(world.ingesta_last_status, Some(StatusCode::UNAUTHORIZED));
}

#[given(expr = "el administrador posee un API token activo llamado {string}")]
async fn given_admin_posee_api_token_activo(world: &mut ErpWorld, nombre: String) {
    asegurar_usuario_admin_canonico(world).await;
    let db = world.db.as_ref().expect("db").clone();
    let (info, raw) = create_api_token_by_username(&db, "admin", &nombre, None)
        .await
        .expect("crear api token activo");
    world.ingesta_token_id = Some(info.id);
    world.ingesta_token_raw = Some(raw);
}

#[then(expr = "el API token {string} queda revocado")]
async fn then_api_token_queda_revocado(world: &mut ErpWorld, nombre: String) {
    let db = world.db.as_ref().expect("db");
    let tokens = list_api_tokens(db, None).await.expect("list_api_tokens");
    let tok = tokens
        .into_iter()
        .find(|t| t.nombre == nombre)
        .expect("token encontrado");
    assert!(tok.revocada_ts.is_some());
}

#[then("el API token revocado no puede autenticar nuevas ingestas")]
async fn then_api_token_revocado_no_autentica(world: &mut ErpWorld) {
    let raw = world.ingesta_token_raw.as_ref().expect("raw_token");
    let (status, _) = post_ingesta_bearer(
        world,
        raw,
        json!({
            "idempotency_key": "30303030-3030-4030-8030-303030303030",
            "productos": [
                { "codigo": "REV-1", "tipo_codigo": "SKU", "nombre": "Prod", "precio_venta_centavos": 100 }
            ]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[when("el operador intenta enviar un lote de ingesta administrativa")]
async fn when_operador_intenta_ingesta_admin(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    world.dash_rbac_statuses.clear();

    let (st1, _) = world
        .post_json(
            "/api/v1/ingesta/lote",
            &cookie,
            json!({
                "idempotency_key": "40404040-4040-4040-8040-404040404040",
                "productos": [{ "codigo": "X", "tipo_codigo": "SKU", "nombre": "X", "precio_venta_centavos": 100 }]
            }),
        )
        .await;
    let (st2, _) = get_ingesta_cookie(
        world,
        "/api/v1/ingesta/lotes/40404040-4040-4040-8040-404040404040",
        &cookie,
    )
    .await;
    let (st3, _) = get_ingesta_cookie(world, "/admin/tokens", &cookie).await;
    let app = world.build_app();
    let resp4 = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/tokens")
                .header(COOKIE, &cookie)
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("nombre=no-permitido"))
                .expect("req"),
        )
        .await
        .expect("resp");

    world.dash_rbac_statuses = vec![st1, st2, st3, resp4.status()];
}

#[when(expr = "envía un lote crear_solo con maestros para {string} SKU {string} y stock {int} Mili-unidad")]
async fn when_envia_lote_crear_solo_maestros(
    world: &mut ErpWorld,
    nombre: String,
    sku: String,
    stock_mili: i64,
) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let key = "50505050-5050-4050-8050-505050505050";
    let payload = json!({
        "idempotency_key": key,
        "modo": "crear_solo",
        "categorias": [
            { "nombre": "Herramientas", "tipo": "RUBRO" }
        ],
        "proveedores": [
            { "razon_social": "Proveedor Maestro", "cuit": "30-70001112-3" }
        ],
        "clientes": [
            { "nombre": "Cliente Inicial", "documento": "30111222" }
        ],
        "productos": [
            {
                "codigo": sku,
                "tipo_codigo": "SKU",
                "codigos_secundarios": [
                    { "codigo": "7791112223334", "tipo": "EAN13" },
                    { "codigo": "7791112223335", "tipo": "EAN13" }
                ],
                "nombre": nombre,
                "rubro": "Herramientas",
                "precio_venta_centavos": 25000,
                "stock_inicial_mili": stock_mili
            }
        ]
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then(expr = "todas las entidades maestras quedan persistidas atómicamente con stock {int} Mili-unidad")]
async fn then_entidades_maestras_persistidas(world: &mut ErpWorld, stock_mili: i64) {
    assert_eq!(world.ingesta_last_status, Some(StatusCode::CREATED));
    let db = world.db.as_ref().expect("db");
    let (cats, provs, clis, stock_mov): (i64, i64, i64, i64) = db
        .reader()
        .query(|conn| {
            Ok((
                conn.query_row("SELECT COUNT(*) FROM categorias", [], |r| r.get(0))?,
                conn.query_row("SELECT COUNT(*) FROM proveedores", [], |r| r.get(0))?,
                conn.query_row("SELECT COUNT(*) FROM clientes", [], |r| r.get(0))?,
                conn.query_row(
                    "SELECT cantidad_mili FROM stock_movimientos WHERE motivo = 'INGESTA_API' LIMIT 1",
                    [],
                    |r| r.get(0),
                )?,
            ))
        })
        .await
        .expect("query entidades");
    assert_eq!(cats, 1);
    assert_eq!(provs, 1);
    assert_eq!(clis, 1);
    assert_eq!(stock_mov, stock_mili);
}

#[then(expr = "el producto {string} resulta buscable por FTS5 tanto por SKU como por EAN-13")]
async fn then_producto_buscable_fts5_sku_y_ean13(world: &mut ErpWorld, nombre: String) {
    let db = world.db.as_ref().expect("db");
    let r_sku = catalogo_repo::buscar_productos(db, "TAL-01", true, 10)
        .await
        .expect("fts sku");
    let r_ean = catalogo_repo::buscar_productos(db, "7791112223334", true, 10)
        .await
        .expect("fts ean13");
    assert_eq!(r_sku.len(), 1);
    assert_eq!(r_sku[0].nombre, nombre);
    assert_eq!(r_ean.len(), 1);
    assert_eq!(r_ean[0].nombre, nombre);
}

// Reutiliza `Given un producto activo {string} código SKU {string} con stock {int} Mili-unidad y precio {int} centavos` de `remarcador_csv_steps.rs`.

#[when(expr = "envía un lote upsert para SKU {string} con precio {int} centavos, EAN-13 {string} y stock {int}")]
async fn when_envia_lote_upsert(
    world: &mut ErpWorld,
    sku: String,
    precio: i64,
    ean13: String,
    stock: i64,
) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = json!({
        "idempotency_key": "60606060-6060-4060-8060-606060606060",
        "modo": "upsert",
        "productos": [
            {
                "codigo": sku,
                "tipo_codigo": "SKU",
                "codigos_secundarios": [{ "codigo": ean13, "tipo": "EAN13" }],
                "nombre": "Cable 2.5mm",
                "precio_venta_centavos": precio,
                "stock_inicial_mili": stock
            }
        ]
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

// Reutiliza `Then el producto {string} actualiza su precio a {int} centavos` de `remarcador_csv_steps.rs`.

#[then(expr = "el producto {string} asocia el código EAN-13 secundario {string}")]
async fn then_producto_asocia_ean13(world: &mut ErpWorld, nombre: String, ean13: String) {
    let db = world.db.as_ref().expect("db");
    let found = catalogo_repo::buscar_productos(db, &ean13, true, 10)
        .await
        .expect("fts ean13");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].nombre, nombre);
}

#[then(expr = "el stock vigente de {string} permanece intacto en {int} Mili-unidad")]
async fn then_stock_permanece_intacto(world: &mut ErpWorld, nombre: String, stock: i64) {
    let db = world.db.as_ref().expect("db");
    let db_stock: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili FROM productos WHERE nombre = ?1",
                [nombre],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("query stock");
    assert_eq!(db_stock, stock);
}

#[when(expr = "envía un lote crear_solo con un proveedor nuevo junto al código duplicado {string}")]
async fn when_envia_crear_solo_conflicto(world: &mut ErpWorld, sku_dup: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = json!({
        "idempotency_key": "70707070-7070-4070-8070-707070707070",
        "modo": "crear_solo",
        "proveedores": [
            { "razon_social": "Proveedor No Persistido", "cuit": "30-99999999-1" }
        ],
        "productos": [
            { "codigo": sku_dup, "tipo_codigo": "SKU", "nombre": "Duplicado", "precio_venta_centavos": 99999 }
        ]
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then(expr = "el lote es rechazado por conflicto sin persistir el proveedor nuevo ni modificar {string}")]
async fn then_lote_rechazado_sin_persistir(world: &mut ErpWorld, sku: String) {
    assert_eq!(world.ingesta_last_status, Some(StatusCode::CONFLICT));
    let db = world.db.as_ref().expect("db");
    let (provs, precio): (i64, i64) = db
        .reader()
        .query(move |conn| {
            Ok((
                conn.query_row("SELECT COUNT(*) FROM proveedores", [], |r| r.get(0))?,
                conn.query_row(
                    "SELECT p.precio_venta_centavos FROM productos p JOIN producto_codigos pc ON pc.producto_id = p.id WHERE pc.codigo = ?1",
                    [sku],
                    |r| r.get(0),
                )?,
            ))
        })
        .await
        .expect("query rollback");
    assert_eq!(provs, 0);
    assert_eq!(precio, 15000);
}

#[given(expr = "un producto activo {string} código SKU {string}")]
async fn given_producto_activo_sku(world: &mut ErpWorld, nombre: String, sku: String) {
    crear_producto_seed(world, &nombre, &sku, 1000, 10000).await;
}

#[when(expr = "envía un lote upsert asignando {string} como código secundario de {string} con proveedor sin CUIT")]
async fn when_upsert_codigo_cruzado_y_sin_cuit(
    world: &mut ErpWorld,
    sec_code: String,
    sku: String,
) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = json!({
        "idempotency_key": "80808080-8080-4080-8080-808080808080",
        "modo": "upsert",
        "proveedores": [
            { "razon_social": "Sin CUIT" }
        ],
        "productos": [
            {
                "codigo": sku,
                "tipo_codigo": "SKU",
                "codigos_secundarios": [{ "codigo": sec_code, "tipo": "SKU" }],
                "nombre": "Amoladora 115mm",
                "precio_venta_centavos": 12000
            }
        ]
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);

    // También verificamos el escenario de código cruzado cuando la validación de dominio pasa
    let payload_cruzado = json!({
        "idempotency_key": "81818181-8181-4181-8181-818181818181",
        "modo": "upsert",
        "productos": [
            {
                "codigo": sku,
                "tipo_codigo": "SKU",
                "codigos_secundarios": [{ "codigo": sec_code, "tipo": "SKU" }],
                "nombre": "Amoladora 115mm",
                "precio_venta_centavos": 12000
            }
        ]
    });
    let (st_cruz, body_cruz) = world
        .post_json("/api/v1/ingesta/lote", &cookie, payload_cruzado)
        .await;
    assert_eq!(st_cruz, StatusCode::CONFLICT);
    let errs_cruz = body_cruz["errores"].as_array().expect("errores cruzado");
    assert!(errs_cruz
        .iter()
        .any(|e| e["codigo_error"] == "CODIGO_CRUZADO"));
}

#[then("el lote es rechazado atómicamente con detalle de conflicto por código cruzado")]
fn then_rechazado_con_detalle_cruzado(world: &mut ErpWorld) {
    assert_eq!(
        world.ingesta_last_status,
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
}

#[then("el detalle de rechazo incluye el campo CUIT faltante")]
fn then_detalle_incluye_cuit_faltante(world: &mut ErpWorld) {
    let body = world.ingesta_last_json.as_ref().expect("json");
    let errs = body["errores"].as_array().expect("errores");
    assert!(errs
        .iter()
        .any(|e| e["entidad"] == "proveedores" && e["campo"] == "cuit"));
}

#[when(expr = "envía un lote calculando precio desde costo {int} con flete {int}, ganancia {int} e IVA {int} Basis Points")]
async fn when_lote_calcula_cascada_half_up(
    world: &mut ErpWorld,
    costo: i64,
    flete: i64,
    ganancia: i64,
    iva: i64,
) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = json!({
        "idempotency_key": "90909090-9090-4090-8090-909090909090",
        "modo": "crear_solo",
        "productos": [
            {
                "codigo": "CASC-01",
                "tipo_codigo": "SKU",
                "nombre": "Producto Cascada",
                "costo_neto_centavos": costo,
                "flete_bp": flete,
                "ganancia_objetivo_bp": ganancia,
                "iva_bp": iva,
                "calcular_precio_desde_costo": true
            }
        ]
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then(expr = "el producto queda registrado con precio de venta redondeado Half-Up a {int} centavos")]
async fn then_producto_precio_half_up(world: &mut ErpWorld, esperado: i64) {
    assert_eq!(world.ingesta_last_status, Some(StatusCode::CREATED));
    let db = world.db.as_ref().expect("db");
    let precio: i64 = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT precio_venta_centavos FROM productos WHERE nombre = 'Producto Cascada'",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("query precio cascada");
    assert_eq!(precio, esperado);
}

#[when(expr = "envía un lote de ingesta con el campo {string} en valor negativo {string}")]
async fn when_lote_campo_negativo(world: &mut ErpWorld, campo: String, valor_str: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let valor: i64 = valor_str.parse().expect("entero negativo");
    let mut prod = json!({
        "codigo": "NEG-01",
        "tipo_codigo": "SKU",
        "nombre": "Negativo",
        "precio_venta_centavos": 100
    });
    prod[campo] = json!(valor);
    let payload = json!({
        "idempotency_key": "a1a1a1a1-a1a1-4a1a-8a1a-a1a1a1a1a1a1",
        "modo": "crear_solo",
        "productos": [prod]
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then(expr = "el lote es rechazado por validación estructurada señalando {string} sin mutar la base")]
async fn then_rechazado_validacion_sin_mutar(world: &mut ErpWorld, campo: String) {
    assert_eq!(
        world.ingesta_last_status,
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
    let body = world.ingesta_last_json.as_ref().expect("json");
    let errs = body["errores"].as_array().expect("errores");
    assert!(errs.iter().any(|e| e["campo"] == campo));

    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?))
        .await
        .expect("count productos");
    assert_eq!(count, 0);
}

#[when("solicita una simulación dry-run de un lote con errores múltiples en varias entidades")]
async fn when_solicita_dry_run_errores_multiples(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = json!({
        "idempotency_key": "b2b2b2b2-b2b2-4b2b-8b2b-b2b2b2b2b2b2",
        "dry_run": true,
        "categorias": [{ "nombre": "", "tipo": "INVALIDO" }],
        "productos": [{ "codigo": "", "tipo_codigo": "SKU", "nombre": "P", "costo_neto_centavos": -10, "precio_venta_centavos": 100 }]
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then("la respuesta informa los errores agregados por entidad, índice y campo sin modificar SQLite")]
async fn then_errores_agregados_sin_modificar_sqlite(world: &mut ErpWorld) {
    assert_eq!(
        world.ingesta_last_status,
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
    let body = world.ingesta_last_json.as_ref().expect("json");
    let errs = body["errores"].as_array().expect("errores");
    assert!(errs.len() >= 3);
    for e in errs {
        assert!(e.get("entidad").is_some());
        assert!(e.get("indice").is_some());
        assert!(e.get("campo").is_some());
    }
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM ingesta_lotes", [], |r| r.get(0))?))
        .await
        .expect("count ingesta_lotes");
    assert_eq!(count, 0);
}

#[when(expr = "intenta enviar un lote que supera las {int} filas permitidas")]
async fn when_envia_lote_mas_de_1000_filas(world: &mut ErpWorld, max_filas: usize) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let mut productos = Vec::with_capacity(max_filas + 1);
    for i in 0..=max_filas {
        productos.push(json!({
            "codigo": format!("LIM-{i}"),
            "tipo_codigo": "SKU",
            "nombre": format!("Prod {i}"),
            "precio_venta_centavos": 100
        }));
    }
    let payload = json!({
        "idempotency_key": "c3c3c3c3-c3c3-4c3c-8c3c-c3c3c3c3c3c3",
        "productos": productos
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then("el servidor rechaza la ingesta protegiendo la disponibilidad del escritor único")]
fn then_servidor_rechaza_exceso_filas(world: &mut ErpWorld) {
    assert_eq!(
        world.ingesta_last_status,
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
    let body = world.ingesta_last_json.as_ref().expect("json");
    let errs = body["errores"].as_array().expect("errores");
    assert!(errs
        .iter()
        .any(|e| e["codigo_error"] == "LIMITE_FILAS_EXCEDIDO"));
}

#[given("un lote de ingesta confirmado previamente con un idempotency_key determinado")]
async fn given_lote_confirmado_previamente(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let key = "d4d4d4d4-d4d4-4d4d-8d4d-d4d4d4d4d4d4".to_string();
    let payload = json!({
        "idempotency_key": key,
        "modo": "crear_solo",
        "productos": [
            {
                "codigo": "IDEMP-01",
                "tipo_codigo": "SKU",
                "nombre": "Producto Idempotente",
                "precio_venta_centavos": 1200,
                "stock_inicial_mili": 3000
            }
        ]
    });
    let (st, body) = world
        .post_json("/api/v1/ingesta/lote", &cookie, payload.clone())
        .await;
    assert_eq!(st, StatusCode::CREATED);
    world.ingesta_idempotency_key = Some(key);
    world.ingesta_last_payload = Some(payload);
    world.ingesta_last_json = Some(body);
}

#[when("reintenta exactamente el mismo lote con idéntico idempotency_key")]
async fn when_reintenta_mismo_lote(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = world.ingesta_last_payload.clone().expect("payload");
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then("el servidor devuelve el resumen original marcando respuesta idempotente sin duplicar el producto ni su stock")]
async fn then_respuesta_idempotente_sin_duplicar(world: &mut ErpWorld) {
    assert_eq!(world.ingesta_last_status, Some(StatusCode::OK));
    let body = world.ingesta_last_json.as_ref().expect("json");
    assert_eq!(body["idempotente"], true);

    let db = world.db.as_ref().expect("db");
    let (count, stock): (i64, i64) = db
        .reader()
        .query(|conn| {
            Ok((
                conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?,
                conn.query_row(
                    "SELECT stock_mili FROM productos WHERE nombre = 'Producto Idempotente'",
                    [],
                    |r| r.get(0),
                )?,
            ))
        })
        .await
        .expect("query idemp");
    assert_eq!(count, 1);
    assert_eq!(stock, 3000);
}

#[when("envía un lote diferente reutilizando el mismo idempotency_key")]
async fn when_envia_lote_diferente_mismo_key(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let key = world.ingesta_idempotency_key.clone().expect("key");
    let payload = json!({
        "idempotency_key": key,
        "modo": "crear_solo",
        "productos": [
            {
                "codigo": "OTRO-DISTINTO",
                "tipo_codigo": "SKU",
                "nombre": "Otro Producto",
                "precio_venta_centavos": 5000
            }
        ]
    });
    let (st, body) = world.post_json("/api/v1/ingesta/lote", &cookie, payload).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then("la ingesta es rechazada por conflicto de idempotencia sin aplicar el segundo lote")]
async fn then_rechazada_conflicto_idempotencia(world: &mut ErpWorld) {
    assert_eq!(world.ingesta_last_status, Some(StatusCode::CONFLICT));
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?))
        .await
        .expect("count productos");
    assert_eq!(count, 1);
}

#[when("consulta el estado del lote por su idempotency_key")]
async fn when_consulta_estado_lote(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let key = world.ingesta_idempotency_key.clone().expect("key");
    let (st, body) = get_ingesta_cookie(world, &format!("/api/v1/ingesta/lotes/{key}"), &cookie).await;
    world.ingesta_last_status = Some(st);
    world.ingesta_last_json = Some(body);
}

#[then("obtiene el resumen auditado del lote desde la tabla inmutable")]
fn then_obtiene_resumen_auditado(world: &mut ErpWorld) {
    assert_eq!(world.ingesta_last_status, Some(StatusCode::OK));
    let body = world.ingesta_last_json.as_ref().expect("json");
    assert_eq!(
        body["idempotency_key"].as_str(),
        world.ingesta_idempotency_key.as_deref()
    );
    assert_eq!(body["resumen"]["productos"]["creados"], 1);
}

#[then("la tabla de lotes rechaza modificaciones físicas")]
async fn then_tabla_lotes_rechaza_modificaciones(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db");
    let key = world.ingesta_idempotency_key.clone().expect("key");
    let res_upd = db
        .writer()
        .execute({
            let k = key.clone();
            move |conn| {
                conn.execute(
                    "UPDATE ingesta_lotes SET total_filas = 99 WHERE idempotency_key = ?1",
                    [k],
                )?;
                Ok(())
            }
        })
        .await;
    assert!(res_upd.is_err());

    let res_del = db
        .writer()
        .execute(move |conn| {
            conn.execute("DELETE FROM ingesta_lotes WHERE idempotency_key = ?1", [key])?;
            Ok(())
        })
        .await;
    assert!(res_del.is_err());
}

#[when("envía múltiples lotes consecutivos de ingesta con categorías compartidas en distinta capitalización")]
async fn when_envia_multiples_lotes_con_categorias(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let marcas = ["Bosch", "bosch", "BOSCH"];

    for lote_idx in 0..2usize {
        let mut productos = Vec::with_capacity(20);
        for i in 0..20usize {
            let seq = lote_idx * 20 + i;
            let ean = format!("779{:010}", seq + 1);
            let marca = marcas[seq % marcas.len()];
            productos.push(json!({
                "codigo": ean,
                "tipo_codigo": "EAN13",
                "nombre": format!("Herramienta Lote {lote_idx} Item #{seq:03}"),
                "marca": marca,
                "unidad_medida": "UN",
                "precio_venta_centavos": 1500 + (seq as i64),
                "calcular_precio_desde_costo": false,
                "activo": true
            }));
        }
        let key = format!("eeeeeeee-eeee-4eee-8eee-{:012}", lote_idx + 1);
        let (st, body) = world
            .post_json(
                "/api/v1/ingesta/lote",
                &cookie,
                json!({
                    "idempotency_key": key,
                    "modo": "upsert",
                    "dry_run": false,
                    "productos": productos
                }),
            )
            .await;
        assert_eq!(st, StatusCode::CREATED, "Lote {lote_idx} falló: {body}");
    }
}

#[then("todos los productos ingresados quedan indexados en FTS5 sin duplicados ni desalineación")]
async fn then_productos_indexados_fts5_sin_desalineacion(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db");
    db.reader()
        .query(|conn| {
            let prod_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?;
            let fts_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM productos_fts", [], |r| r.get(0))?;
            let mismatch: i64 = conn.query_row(
                "SELECT COUNT(*) FROM productos_fts WHERE rowid != producto_id",
                [],
                |r| r.get(0),
            )?;
            let cat_count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM categorias WHERE LOWER(nombre) = 'bosch'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(prod_count, 40);
            assert_eq!(fts_count, 40);
            assert_eq!(mismatch, 0);
            assert_eq!(cat_count, 1);
            Ok(())
        })
        .await
        .expect("verificar fts5 y categorias");
}

#[then("el catálogo ubica productos de los distintos lotes tanto por código EAN-13 como por nombre")]
async fn then_catalogo_ubica_productos_distintos_lotes(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db");
    let by_ean = catalogo_repo::buscar_productos(db, "7790000000035", true, 10)
        .await
        .expect("buscar por ean");
    assert_eq!(by_ean.len(), 1);

    let by_name = catalogo_repo::buscar_productos(db, "Item #005", true, 10)
        .await
        .expect("buscar por nombre lote 0");
    assert_eq!(by_name.len(), 1);
}

#[given("una base SQLite con productos previos a la optimización del índice FTS5")]
async fn given_base_con_productos_previos_fts5(world: &mut ErpWorld) {
    crear_producto_seed(world, "Taladro Preexistente", "TAL-PRE", 10_000, 25_000).await;
    let db = world.db.as_ref().expect("db");
    db.writer()
        .execute(|conn| {
            // Simular estado previo con rowid desalineado respecto a producto_id
            conn.execute("DELETE FROM productos_fts", [])?;
            conn.execute(
                "INSERT INTO productos_fts(rowid, producto_id, nombre_normalizado, codigo)
                 SELECT 999, p.id, p.nombre_normalizado, 'TAL-PRE' FROM productos p LIMIT 1",
                [],
            )?;
            Ok(())
        })
        .await
        .expect("desalinear rowid previo");
}

#[when("se aplica la migración de optimización FTS5 y se incorpora un nuevo producto")]
async fn when_aplica_migracion_fts5_y_nuevo_producto(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db").clone();
    let sql = include_str!("../../migrations/0013_fts5_rowid_y_categorias_lower_idx.sql");
    db.writer()
        .execute(move |conn| {
            conn.execute_batch(sql)?;
            conn.execute(
                "INSERT INTO categorias (nombre, tipo) VALUES ('Bosch', 'MARCA')
                 ON CONFLICT DO NOTHING",
                [],
            )?;
            let norm = erp_mini::domain::catalogo::normalizar_texto_busqueda("Amoladora Nueva");
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, stock_mili, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Amoladora Nueva', ?1, 'UN', 5000, 30000, 1, 200)",
                [norm],
            )?;
            let pid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, 'AMO-NEW', 'SKU')",
                [pid],
            )?;
            Ok(())
        })
        .await
        .expect("aplicar migracion 0013 e insertar producto");
}

#[then("el índice FTS5 mantiene correspondencia exacta para productos preexistentes y nuevos")]
async fn then_fts5_correspondencia_exacta(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db");
    db.reader()
        .query(|conn| {
            let mismatch: i64 = conn.query_row(
                "SELECT COUNT(*) FROM productos_fts WHERE rowid != producto_id",
                [],
                |r| r.get(0),
            )?;
            let fts_count: i64 =
                conn.query_row("SELECT COUNT(*) FROM productos_fts", [], |r| r.get(0))?;
            assert_eq!(mismatch, 0);
            assert_eq!(fts_count, 2);

            let hits_old = catalogo_repo::buscar_productos_sync(conn, "taladro", true, 10)
                .expect("buscar taladro");
            assert_eq!(hits_old.len(), 1);
            let hits_new = catalogo_repo::buscar_productos_sync(conn, "amoladora", true, 10)
                .expect("buscar amoladora");
            assert_eq!(hits_new.len(), 1);
            Ok(())
        })
        .await
        .expect("verificar fts5 post-migracion");
}

#[then("la consulta de categorías sin distinción de mayúsculas utiliza el índice dedicado")]
async fn then_consulta_categorias_usa_indice_dedicado(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db");
    db.reader()
        .query(|conn| {
            let mut stmt = conn.prepare(
                "EXPLAIN QUERY PLAN SELECT id, tipo FROM categorias WHERE LOWER(nombre) = 'bosch'",
            )?;
            let plans: Vec<String> = stmt
                .query_map([], |r| r.get::<_, String>(3))?
                .collect::<Result<Vec<_>, _>>()?;
            assert!(
                plans.iter().any(|p| p.contains("idx_categorias_nombre_lower")),
                "Se esperaba idx_categorias_nombre_lower en EXPLAIN QUERY PLAN: {plans:?}"
            );
            Ok(())
        })
        .await
        .expect("verificar explain query plan");
}
