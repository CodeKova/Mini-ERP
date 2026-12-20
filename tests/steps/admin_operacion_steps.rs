use axum::body::Body;
use axum::http::header::{ACCEPT, CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::domain::catalogo::normalizar_texto_busqueda;
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::json;
use tower::ServiceExt;

use super::ErpWorld;

fn cookie_admin(world: &ErpWorld) -> String {
    world
        .session_cookie
        .clone()
        .expect("cookie de sesión ADMIN requerida")
}

fn cookie_caja(world: &ErpWorld) -> String {
    world
        .caja_cookie
        .clone()
        .or_else(|| world.session_cookie.clone())
        .expect("cookie de sesión CAJA requerida")
}

async fn send_get(
    world: &mut ErpWorld,
    uri: &str,
    cookie: &str,
    htmx: bool,
) -> (StatusCode, String) {
    let app = world.build_app();
    let mut builder = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header(ACCEPT, "text/html")
        .header(COOKIE, cookie);
    if htmx {
        builder = builder.header("HX-Request", "true");
    }
    let resp = app
        .oneshot(builder.body(Body::empty()).expect("request GET"))
        .await
        .expect("response GET");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_string();
    world.last_http_status = Some(status);
    world.last_html = Some(html.clone());
    (status, html)
}

#[when(expr = "el administrador solicita la pantalla administrativa {string}")]
async fn when_admin_requests_screen(world: &mut ErpWorld, ruta: String) {
    let cookie = cookie_admin(world);
    let (status, _) = send_get(world, &ruta, &cookie, false).await;
    assert_eq!(status, StatusCode::OK, "ruta={ruta}");
}

#[then("la barra lateral administrativa enlaza al módulo de inventario")]
fn then_sidebar_links_inventario(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"href="/admin/inventario""#),
        "la barra lateral debe enlazar a /admin/inventario"
    );
}

#[when(expr = "el usuario de caja intenta abrir la ruta administrativa {string}")]
async fn when_caja_tries_admin_route(world: &mut ErpWorld, ruta: String) {
    let cookie = cookie_caja(world);
    let (status, _) = send_get(world, &ruta, &cookie, false).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "ruta={ruta}");
}

#[when(expr = "el administrador filtra alertas administrativas por tipo {string} con cabecera HTMX")]
async fn when_admin_filters_alertas_htmx(world: &mut ErpWorld, tipo: String) {
    let cookie = cookie_admin(world);
    let uri = format!("/admin/alertas?tipo={tipo}");
    let (status, _) = send_get(world, &uri, &cookie, true).await;
    assert_eq!(status, StatusCode::OK);
}

#[then("el fragmento HTMX de alertas muestra la sección de stock sin recargar el documento completo")]
fn then_alertas_fragment_shows_stock(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        !html.contains("<!DOCTYPE html>"),
        "el fragmento HTMX no debe incluir el documento completo"
    );
    assert!(
        html.contains(r#"data-alerta-seccion="stock""#),
        "el fragmento debe incluir la sección de stock"
    );
    assert!(
        !html.contains(r#"data-alerta-seccion="margen""#),
        "el filtro stock no debe incluir la sección de margen"
    );
}

#[given(expr = "un producto en inventario llamado {string} con {int} mili-unidades")]
async fn given_inventario_producto(world: &mut ErpWorld, nombre: String, stock_mili: i64) {
    let db = world.ensure_db(5000).clone();
    let nombre_norm = normalizar_texto_busqueda(&nombre);
    let nombre_clone = nombre.clone();
    let id: i64 = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (
                    nombre, nombre_normalizado, unidad_medida, permite_fraccion,
                    stock_mili, stock_minimo_mili, costo_neto_centavos,
                    ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts
                ) VALUES (?1, ?2, 'UN', 0, ?3, 1000, 1500, 3000, 1950, 1, 1700000000)",
                params![nombre_clone, nombre_norm, stock_mili],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("insertar producto inventario");
    world.producto_id = Some(id);
    world.catalogo_productos_por_nombre.insert(nombre, id);
}

#[when(expr = "el administrador filtra inventario por texto {string} con cabecera HTMX")]
async fn when_admin_filters_inventario_htmx(world: &mut ErpWorld, texto: String) {
    let cookie = cookie_admin(world);
    let mut encoded = String::with_capacity(texto.len() * 3);
    for b in texto.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(*b as char);
            }
            b' ' => encoded.push_str("%20"),
            other => encoded.push_str(&format!("%{other:02X}")),
        }
    }
    let uri = format!("/admin/inventario?q={encoded}");
    let (status, _) = send_get(world, &uri, &cookie, true).await;
    assert_eq!(status, StatusCode::OK);
}

#[then(expr = "el fragmento HTMX de inventario lista el producto {string}")]
fn then_inventario_fragment_lists_product(world: &mut ErpWorld, nombre: String) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        !html.contains("<!DOCTYPE html>"),
        "el fragmento HTMX no debe incluir el documento completo"
    );
    assert!(
        html.contains(&nombre),
        "el fragmento HTMX debe listar el producto {nombre}"
    );
}

async fn post_ajuste_json(
    world: &mut ErpWorld,
    cookie: &str,
    producto_id: i64,
    cantidad_mili: i64,
    motivo: &str,
) -> (StatusCode, String) {
    let app = world.build_app();
    let payload = json!({
        "producto_id": producto_id,
        "cantidad_mili": cantidad_mili,
        "motivo": motivo,
    });
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/inventario/ajustar")
                .header(CONTENT_TYPE, "application/json")
                .header(ACCEPT, "application/json")
                .header(COOKIE, cookie)
                .body(Body::from(payload.to_string()))
                .expect("request ajuste"),
        )
        .await
        .expect("response ajuste");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let text = String::from_utf8_lossy(&bytes).to_string();
    world.last_http_status = Some(status);
    world.last_html = Some(text.clone());
    (status, text)
}

#[when(expr = "el administrador aplica un ajuste manual de {int} mili-unidades con motivo {string}")]
async fn when_admin_applies_ajuste(world: &mut ErpWorld, delta_mili: i64, motivo: String) {
    let cookie = cookie_admin(world);
    let pid = world.producto_id.expect("producto_id");
    let (status, text) = post_ajuste_json(world, &cookie, pid, delta_mili, &motivo).await;
    assert_eq!(status, StatusCode::OK, "body={text}");
}

#[when(expr = "el administrador intenta aplicar un ajuste manual de {int} mili-unidades con motivo {string}")]
async fn when_admin_tries_invalid_ajuste(world: &mut ErpWorld, delta_mili: i64, motivo: String) {
    let cookie = cookie_admin(world);
    let pid = world.producto_id.expect("producto_id");
    let _ = post_ajuste_json(world, &cookie, pid, delta_mili, &motivo).await;
}

#[then(expr = "el stock del producto {string} queda en {int} mili-unidades")]
async fn then_stock_producto_queda_en(world: &mut ErpWorld, nombre: String, esperado: i64) {
    let db = world.db.as_ref().expect("db");
    let stock: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili FROM productos WHERE nombre = ?1",
                params![nombre],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("leer stock");
    assert_eq!(stock, esperado);
}

#[then(expr = "existe un registro de movimiento manual en stock_movimientos por {int} mili-unidades")]
async fn then_existe_movimiento_manual(world: &mut ErpWorld, delta_mili: i64) {
    let db = world.db.as_ref().expect("db");
    let pid = world.producto_id.expect("producto_id");
    let count: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM stock_movimientos
                 WHERE producto_id = ?1
                   AND cantidad_mili = ?2
                   AND referencia_tipo = 'AJUSTE_MANUAL'",
                params![pid, delta_mili],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("contar movimiento");
    assert_eq!(count, 1);
}

#[then("existe una entrada de auditoría administrativa para el ajuste manual de inventario")]
async fn then_existe_auditoria_ajuste(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db");
    let pid = world.producto_id.expect("producto_id").to_string();
    let count: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM admin_auditoria
                 WHERE accion = 'INVENTARIO_AJUSTE_MANUAL'
                   AND objetivo_tipo = 'producto'
                   AND objetivo_id = ?1",
                params![pid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("contar auditoria");
    assert_eq!(count, 1);
}

#[then("el ajuste manual es rechazado por validación de negocio")]
fn then_ajuste_rechazado_validacion(world: &mut ErpWorld) {
    assert_eq!(
        world.last_http_status,
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
}

#[when(expr = "el usuario de caja intenta ajustar manualmente el stock del producto {string}")]
async fn when_caja_tries_ajuste(world: &mut ErpWorld, _nombre: String) {
    let cookie = cookie_caja(world);
    let pid = world.producto_id.expect("producto_id");
    let (status, _) = post_ajuste_json(world, &cookie, pid, 1000, "Intento no autorizado").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[when("el administrador consulta la vista de compras administrativas")]
async fn when_admin_opens_compras(world: &mut ErpWorld) {
    let cookie = cookie_admin(world);
    let (status, _) = send_get(world, "/admin/compras", &cookie, false).await;
    assert_eq!(status, StatusCode::OK);
}

#[then("la pantalla de compras preserva la grilla dinámica de facturas")]
fn then_compras_preserva_grilla(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="compra-factura-form""#));
    assert!(html.contains(r#"id="compra-items-grid""#));
    assert!(html.contains(r#"id="compra-add-item""#));
    assert!(html.contains(r#"id="compra-submit-btn""#));
    assert!(html.contains("/static/compras.js"));
}

#[then("la pantalla de compras preserva sus atajos de teclado")]
fn then_compras_preserva_atajos(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("data-shortcut-f2"));
    assert!(html.contains("data-shortcut-f8"));
    assert!(html.contains("data-shortcut-f9"));
    assert!(html.contains("Esc"));
}

#[when("el administrador consulta la vista de proveedores administrativos")]
async fn when_admin_opens_proveedores(world: &mut ErpWorld) {
    let cookie = cookie_admin(world);
    let (status, _) = send_get(world, "/admin/proveedores", &cookie, false).await;
    assert_eq!(status, StatusCode::OK);
}

#[then("la pantalla de proveedores preserva la asignación USB HID")]
fn then_proveedores_preserva_hid(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="dlg-proveedor""#));
    assert!(html.contains(r#"id="hid-asignar-form""#));
    assert!(html.contains(r#"id="hid-codigo-input""#));
    assert!(html.contains("/static/proveedores-hid.js"));
}

#[then("la pantalla de proveedores preserva el comparador de Costo Aterrizado")]
fn then_proveedores_preserva_comparador(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="comparador-form""#));
    assert!(html.contains("Costo Aterrizado"));
}
