use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use erp_mini::db::catalogo_repo;
use erp_mini::domain::catalogo::{NuevaCategoriaInput, TipoCategoria};
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::HashMap;
use tower::ServiceExt;

use super::ErpWorld;

fn url_encode_form_val(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn encode_form_pairs(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", url_encode_form_val(k), url_encode_form_val(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn current_cookie(world: &ErpWorld) -> String {
    world
        .session_cookie
        .clone()
        .or_else(|| world.vendedor_cookie.clone())
        .or_else(|| world.caja_cookie.clone())
        .expect("cookie de sesión autenticada")
}

fn parse_step_table(step: &Step) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(table) = step.table.as_ref() {
        for row in &table.rows {
            if row.len() >= 2 {
                map.insert(row[0].trim().to_string(), row[1].trim().to_string());
            }
        }
    }
    map
}

async fn send_htmx_post_form(
    world: &mut ErpWorld,
    uri: &str,
    pairs: &[(&str, &str)],
) {
    let app = world.build_app();
    let cookie = current_cookie(world);
    let body = encode_form_pairs(pairs);
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header(COOKIE, cookie)
                .header("HX-Request", "true")
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();

    world.last_http_status = Some(resp.status());
    world.last_hx_trigger = resp
        .headers()
        .get("HX-Trigger")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    world.last_html = Some(String::from_utf8(bytes.to_vec()).unwrap());
}

#[given(expr = "existe categoría de rubro {string}")]
async fn given_categoria_rubro(world: &mut ErpWorld, nombre: String) {
    let db = world.ensure_db(5000).clone();
    let _ = catalogo_repo::crear_categoria(
        &db,
        NuevaCategoriaInput {
            nombre,
            tipo: TipoCategoria::Rubro,
        },
    )
    .await
    .expect("crear rubro");
}

#[given(expr = "existe categoría de marca {string}")]
async fn given_categoria_marca(world: &mut ErpWorld, nombre: String) {
    let db = world.ensure_db(5000).clone();
    let _ = catalogo_repo::crear_categoria(
        &db,
        NuevaCategoriaInput {
            nombre,
            tipo: TipoCategoria::Marca,
        },
    )
    .await
    .expect("crear marca");
}

#[when(expr = "el administrador filtra en vivo el catálogo con el texto {string}")]
async fn when_admin_filtra_en_vivo(world: &mut ErpWorld, texto: String) {
    let app = world.build_app();
    let cookie = current_cookie(world);
    let uri = format!("/admin/codigos?q={}", url_encode_form_val(&texto));
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(&uri)
                .header(COOKIE, cookie)
                .header("HX-Request", "true")
                .header("HX-Target", "admin-codigos-tbody")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    world.last_http_status = Some(resp.status());
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    world.last_html = Some(String::from_utf8(bytes.to_vec()).unwrap());
}

#[when("el administrador crea por HTMX un producto rápido con los datos:")]
async fn when_admin_crea_producto_rapido(world: &mut ErpWorld, step: &Step) {
    let data = parse_step_table(step);
    let nombre = data.get("nombre").cloned().unwrap_or_default();
    let precio = data.get("precio").cloned().unwrap_or_default();
    let modalidad = data.get("modalidad").cloned().unwrap_or_else(|| "UN".to_string());
    let stock = data.get("stock").cloned().unwrap_or_else(|| "0".to_string());
    let codigo = data.get("codigo").cloned().unwrap_or_default();
    let tipo_codigo = data
        .get("tipo_codigo")
        .cloned()
        .unwrap_or_else(|| "SKU".to_string());

    send_htmx_post_form(
        world,
        "/admin/productos",
        &[
            ("nombre", &nombre),
            ("precio", &precio),
            ("modalidad", &modalidad),
            ("stock", &stock),
            ("codigo", &codigo),
            ("tipo_codigo", &tipo_codigo),
        ],
    )
    .await;
}

#[when(expr = "el administrador intenta crear por HTMX el producto {string} con código SKU {string}")]
async fn when_admin_intenta_crear_con_sku(world: &mut ErpWorld, nombre: String, sku: String) {
    send_htmx_post_form(
        world,
        "/admin/productos",
        &[
            ("nombre", &nombre),
            ("precio", "1000,00"),
            ("modalidad", "UN"),
            ("stock", "1"),
            ("codigo", &sku),
            ("tipo_codigo", "SKU"),
        ],
    )
    .await;
}

#[when(expr = "el administrador actualiza por HTMX el producto {string} con los datos:")]
async fn when_admin_actualiza_producto(world: &mut ErpWorld, nombre_orig: String, step: &Step) {
    let data = parse_step_table(step);
    let db = world.db.as_ref().expect("db").clone();

    let pid: i64 = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT id FROM productos WHERE nombre = ?1",
                [nombre_orig.as_str()],
                |r| r.get(0),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .expect("buscar producto por nombre");

    let cats = catalogo_repo::listar_categorias(&db, None).await.unwrap_or_default();
    let rubro_id = data
        .get("rubro")
        .and_then(|n| cats.iter().find(|c| c.tipo == "RUBRO" && c.nombre == *n))
        .map(|c| c.id.to_string())
        .unwrap_or_default();
    let marca_id = data
        .get("marca")
        .and_then(|n| cats.iter().find(|c| c.tipo == "MARCA" && c.nombre == *n))
        .map(|c| c.id.to_string())
        .unwrap_or_default();

    let nombre = data.get("nombre").cloned().unwrap_or_default();
    let precio = data.get("precio").cloned().unwrap_or_default();
    let modalidad = data.get("modalidad").cloned().unwrap_or_else(|| "UN".to_string());
    let stock = data.get("stock").cloned().unwrap_or_else(|| "0".to_string());
    let activo = data.get("activo").cloned().unwrap_or_else(|| "true".to_string());

    let uri = format!("/admin/productos/{pid}/actualizar");
    send_htmx_post_form(
        world,
        &uri,
        &[
            ("nombre", &nombre),
            ("precio", &precio),
            ("modalidad", &modalidad),
            ("stock", &stock),
            ("rubro_id", &rubro_id),
            ("marca_id", &marca_id),
            ("activo", &activo),
        ],
    )
    .await;
}

#[when(expr = "el administrador intenta actualizar por HTMX el producto {string} con precio {string}")]
async fn when_admin_intenta_actualizar_precio(
    world: &mut ErpWorld,
    nombre_orig: String,
    precio: String,
) {
    let db = world.db.as_ref().expect("db").clone();
    let pid: i64 = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT id FROM productos WHERE nombre = ?1",
                [nombre_orig.as_str()],
                |r| r.get(0),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .expect("buscar producto");

    let uri = format!("/admin/productos/{pid}/actualizar");
    send_htmx_post_form(
        world,
        &uri,
        &[
            ("nombre", "Clavo Punta París"),
            ("precio", &precio),
            ("modalidad", "UN"),
            ("stock", "10"),
            ("activo", "true"),
        ],
    )
    .await;
}

#[when(expr = "el administrador asocia por HTMX el código EAN-13 {string} a {string}")]
async fn when_admin_asocia_ean13(world: &mut ErpWorld, codigo: String, nombre: String) {
    let db = world.db.as_ref().expect("db").clone();
    let pid: i64 = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT id FROM productos WHERE nombre = ?1",
                [nombre.as_str()],
                |r| r.get(0),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .expect("buscar producto");

    let uri = format!("/admin/productos/{pid}/codigos");
    send_htmx_post_form(world, &uri, &[("codigo", &codigo), ("tipo", "EAN13")]).await;
}

#[when(expr = "el administrador edita por HTMX el código {string} a OTRO {string}")]
async fn when_admin_edita_codigo_otro(world: &mut ErpWorld, actual: String, nuevo: String) {
    let db = world.db.as_ref().expect("db").clone();
    let norm_actual = actual.trim().to_ascii_uppercase();
    let (pid, cid): (i64, i64) = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT producto_id, id FROM producto_codigos WHERE codigo = ?1",
                [norm_actual.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .expect("buscar codigo_id");

    let uri = format!("/admin/productos/{pid}/codigos/{cid}/editar");
    send_htmx_post_form(world, &uri, &[("codigo", &nuevo), ("tipo", "OTRO")]).await;
}

#[when(expr = "el administrador desvincula por HTMX el código {string} de {string}")]
async fn when_admin_desvincula_codigo(world: &mut ErpWorld, codigo: String, _nombre: String) {
    let db = world.db.as_ref().expect("db").clone();
    let norm = codigo.trim().to_ascii_uppercase();
    let (pid, cid): (i64, i64) = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT producto_id, id FROM producto_codigos WHERE codigo = ?1",
                [norm.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .expect("buscar codigo_id");

    let uri = format!("/admin/productos/{pid}/codigos/{cid}/eliminar");
    send_htmx_post_form(world, &uri, &[]).await;
}

#[when(expr = "el administrador intenta editar por HTMX el código {string} a SKU {string}")]
async fn when_admin_intenta_editar_sku(world: &mut ErpWorld, actual: String, nuevo: String) {
    let db = world.db.as_ref().expect("db").clone();
    let norm_actual = actual.trim().to_ascii_uppercase();
    let (pid, cid): (i64, i64) = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT producto_id, id FROM producto_codigos WHERE codigo = ?1",
                [norm_actual.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .expect("buscar codigo_id");

    let uri = format!("/admin/productos/{pid}/codigos/{cid}/editar");
    send_htmx_post_form(world, &uri, &[("codigo", &nuevo), ("tipo", "SKU")]).await;
}

#[when(expr = "solicita acceder al panel {string}")]
async fn when_solicita_acceder_panel(world: &mut ErpWorld, ruta: String) {
    let app = world.build_app();
    let cookie = current_cookie(world);
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(&ruta)
                .header(COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    world.last_http_status = Some(resp.status());
}

#[when(expr = "solicita crear un producto por JSON llamado {string} con código SKU {string}")]
async fn when_crea_producto_json(world: &mut ErpWorld, nombre: String, sku: String) {
    let app = world.build_app();
    let cookie = current_cookie(world);
    let payload = json!({
        "nombre": nombre,
        "precio": "1200,00",
        "modalidad": "UN",
        "stock": "5",
        "codigo": sku,
        "tipo_codigo": "SKU"
    });
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/productos")
                .header(COOKIE, cookie)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    world.last_http_status = Some(resp.status());
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    world.last_response_json = serde_json::from_slice::<Value>(&bytes).ok();
}

#[then(expr = "la respuesta devuelve fragmento HTML de tabla con {string}")]
async fn then_fragmento_tabla_con(world: &mut ErpWorld, texto: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let html = world.last_html.as_deref().unwrap_or("");
    assert!(!html.contains("<!DOCTYPE html>"), "no debe devolver página completa");
    assert!(html.contains(&texto), "HTML debe contener '{texto}'");
}

#[then(expr = "el fragmento HTML omite {string}")]
async fn then_fragmento_omite(world: &mut ErpWorld, texto: String) {
    let html = world.last_html.as_deref().unwrap_or("");
    assert!(!html.contains(&texto), "HTML no debe contener '{texto}'");
}

#[then(expr = "la respuesta devuelve la fila HTML del producto {string} sin recargar")]
async fn then_fila_producto_sin_recargar(world: &mut ErpWorld, nombre: String) {
    let status = world.last_http_status.unwrap();
    assert!(status == StatusCode::CREATED || status == StatusCode::OK);
    let html = world.last_html.as_deref().unwrap_or("");
    assert!(html.contains("<tr id=\"producto-row-"));
    assert!(html.contains(&nombre));
}

#[then(expr = "el producto {string} registra precio {int} centavos con stock {int} Mili-unidad")]
async fn then_producto_precio_y_stock(
    world: &mut ErpWorld,
    nombre: String,
    precio_centavos: i64,
    stock_mili: i64,
) {
    let db = world.db.as_ref().expect("db");
    let (p, s): (i64, i64) = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT precio_venta_centavos, stock_mili FROM productos WHERE nombre = ?1",
                [nombre.as_str()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .expect("consultar producto");
    assert_eq!(p, precio_centavos);
    assert_eq!(s, stock_mili);
}

#[then(expr = "el catálogo ubica al producto {string} por {string}")]
async fn then_catalogo_ubica_por(world: &mut ErpWorld, nombre: String, query: String) {
    let db = world.db.as_ref().expect("db");
    let items = catalogo_repo::listar_productos_con_codigos(db, Some(&query))
        .await
        .unwrap();
    assert!(
        items.iter().any(|p| p.nombre == nombre),
        "debe ubicar '{nombre}' por '{query}'"
    );
}

#[then(expr = "la respuesta devuelve conflicto 409 con alerta HTML sobre {string}")]
async fn then_conflicto_409_alerta(world: &mut ErpWorld, texto: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
    let html = world.last_html.as_deref().unwrap_or("");
    assert!(html.contains("alert-danger"));
    assert!(html.contains(&texto));
}

#[then(expr = "no existe ningún producto registrado llamado {string}")]
async fn then_no_existe_producto(world: &mut ErpWorld, nombre: String) {
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT COUNT(*) FROM productos WHERE nombre = ?1",
                [nombre.as_str()],
                |r| r.get(0),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[then(expr = "la respuesta devuelve la fila HTML actualizada de {string} con alerta OOB")]
async fn then_fila_actualizada_con_oob(world: &mut ErpWorld, nombre: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let html = world.last_html.as_deref().unwrap_or("");
    assert!(html.contains("<tr id=\"producto-row-"));
    assert!(html.contains(&nombre));
    assert!(html.contains("hx-swap-oob=\"innerHTML\""));
}

#[then(expr = "el producto {string} queda en estado inactivo")]
async fn then_producto_inactivo(world: &mut ErpWorld, nombre: String) {
    let db = world.db.as_ref().expect("db");
    let activo: i64 = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT activo FROM productos WHERE nombre = ?1",
                [nombre.as_str()],
                |r| r.get(0),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .unwrap();
    assert_eq!(activo, 0);
}

#[then(expr = "existe un movimiento de ajuste de catálogo por {int} Mili-unidad")]
async fn then_movimiento_ajuste(world: &mut ErpWorld, esperado: i64) {
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(move |c| {
            c.query_row(
                "SELECT COUNT(*)
                 FROM stock_movimientos sm
                 JOIN productos p ON p.id = sm.producto_id
                 WHERE sm.motivo = 'AJUSTE_CATALOGO'
                   AND sm.cantidad_mili != 0
                   AND (sm.cantidad_mili = ?1 OR p.stock_mili = ?1)",
                params![esperado],
                |r| r.get(0),
            )
            .map_err(erp_mini::db::DbError::Sqlite)
        })
        .await
        .unwrap();
    assert!(count >= 1);
}

#[then(expr = "la respuesta devuelve la fila HTML de {string} conteniendo {string}")]
async fn then_fila_conteniendo(world: &mut ErpWorld, nombre: String, codigo: String) {
    let status = world.last_http_status.unwrap();
    assert!(status == StatusCode::OK || status == StatusCode::CREATED);
    let html = world.last_html.as_deref().unwrap_or("");
    assert!(html.contains(&nombre));
    assert!(html.contains(&codigo));
}

#[then(expr = "la respuesta devuelve la fila HTML de {string} sin el código {string}")]
async fn then_fila_sin_codigo(world: &mut ErpWorld, nombre: String, codigo: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let html = world.last_html.as_deref().unwrap_or("");
    assert!(html.contains(&nombre));
    assert!(!html.contains(&codigo));
}

#[then(expr = "el sistema rechaza la operación con estado {int}")]
async fn then_sistema_rechaza_estado(world: &mut ErpWorld, code: u16) {
    assert_eq!(
        world.last_http_status,
        Some(StatusCode::from_u16(code).unwrap())
    );
}

#[then("la respuesta devuelve estado 201 con cuerpo JSON del producto creado")]
async fn then_json_201_producto_creado(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let json = world.last_response_json.as_ref().expect("JSON");
    assert!(json.get("id").is_some());
    assert!(json.get("nombre").is_some());
}
