use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::domain::catalogo::normalizar_texto_busqueda;
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::ErpWorld;

fn url_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

async fn seed_producto_catalogo(
    world: &mut ErpWorld,
    nombre: &str,
    sku: &str,
    activo: bool,
    fraccion: bool,
    stock_mili: i64,
    precio_centavos: i64,
) -> i64 {
    seed_producto_catalogo_con_tipo(
        world,
        nombre,
        sku,
        "SKU",
        activo,
        fraccion,
        stock_mili,
        precio_centavos,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn seed_producto_catalogo_con_tipo(
    world: &mut ErpWorld,
    nombre: &str,
    codigo: &str,
    tipo_codigo: &str,
    activo: bool,
    fraccion: bool,
    stock_mili: i64,
    precio_centavos: i64,
) -> i64 {
    let db = world.ensure_db(5000).clone();
    let nombre_s = nombre.to_string();
    let norm = normalizar_texto_busqueda(nombre);
    let codigo_s = codigo.trim().to_ascii_uppercase();
    let tipo_s = tipo_codigo.to_string();

    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, precio_venta_centavos, activo, creado_ts)
                 VALUES (?1, ?2, 'UN', ?3, ?4, ?5, ?6, 1700000000)",
                params![
                    nombre_s,
                    norm,
                    if fraccion { 1 } else { 0 },
                    stock_mili,
                    precio_centavos,
                    if activo { 1 } else { 0 }
                ],
            )?;
            let id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, ?3)",
                params![id, codigo_s, tipo_s],
            )?;
            Ok(id)
        })
        .await
        .expect("seed_producto_catalogo_con_tipo");

    world
        .catalogo_productos_por_nombre
        .insert(nombre.to_string(), pid);
    world.producto_id = Some(pid);
    pid
}

fn current_cookie(world: &ErpWorld) -> String {
    world
        .session_cookie
        .clone()
        .or_else(|| world.vendedor_cookie.clone())
        .or_else(|| world.caja_cookie.clone())
        .expect("cookie de sesión autenticada")
}

#[given(expr = "un producto activo llamado {string} con código SKU {string}")]
async fn given_producto_activo_con_sku(world: &mut ErpWorld, nombre: String, sku: String) {
    seed_producto_catalogo(world, &nombre, &sku, true, false, 10_000, 1_000).await;
}

#[given(expr = "un producto inactivo llamado {string} con código SKU {string}")]
async fn given_producto_inactivo_con_sku(world: &mut ErpWorld, nombre: String, sku: String) {
    seed_producto_catalogo(world, &nombre, &sku, false, false, 10_000, 1_000).await;
}

#[given(expr = "un producto activo fraccionable llamado {string} con código SKU {string}")]
async fn given_producto_fraccionable_con_sku(world: &mut ErpWorld, nombre: String, sku: String) {
    seed_producto_catalogo(world, &nombre, &sku, true, true, 10_000, 1_000).await;
}

#[given(expr = "un producto activo llamado {string} con código EAN-13 {string}")]
async fn given_producto_activo_con_ean13(world: &mut ErpWorld, nombre: String, ean13: String) {
    seed_producto_catalogo_con_tipo(world, &nombre, &ean13, "EAN13", true, false, 10_000, 1_000)
        .await;
}

#[given(expr = "el producto {string} tiene stock {int} Mili-unidad a {int} centavos")]
async fn given_producto_stock_y_precio(
    world: &mut ErpWorld,
    nombre: String,
    stock_mili: i64,
    precio_centavos: i64,
) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&nombre)
        .expect("producto registrado");
    let db = world.db.as_ref().expect("db");
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE productos SET stock_mili = ?1, precio_venta_centavos = ?2 WHERE id = ?3",
                params![stock_mili, precio_centavos, pid],
            )?;
            Ok(())
        })
        .await
        .expect("actualizar stock y precio");
}

#[given(expr = "el producto {string} tiene asociado el código OTRO {string}")]
async fn given_producto_tiene_codigo_otro(world: &mut ErpWorld, nombre: String, codigo: String) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&nombre)
        .expect("producto registrado");
    let db = world.db.as_ref().expect("db");
    let code_upper = codigo.trim().to_ascii_uppercase();
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, 'OTRO')",
                params![pid, code_upper],
            )?;
            Ok(())
        })
        .await
        .expect("asociar codigo OTRO");
}

#[given(expr = "el producto {string} tiene asociado el código EAN-13 {string}")]
async fn given_producto_tiene_codigo_ean13(world: &mut ErpWorld, nombre: String, codigo: String) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&nombre)
        .expect("producto registrado");
    let db = world.db.as_ref().expect("db");
    let code_upper = codigo.trim().to_ascii_uppercase();
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, 'EAN13')",
                params![pid, code_upper],
            )?;
            Ok(())
        })
        .await
        .expect("asociar codigo EAN13");
}

#[when(expr = "el usuario busca en el catálogo el texto {string}")]
async fn when_usuario_busca_catalogo(world: &mut ErpWorld, texto: String) {
    let cookie = current_cookie(world);
    let uri = format!("/pos/productos/buscar?q={}", url_encode_query(&texto));
    let (status, val) = world.get_json(&uri, &cookie).await;
    assert_eq!(status, StatusCode::OK);
    world.catalogo_busquedas.push(val.clone());
    world.last_json = Some(val);
}

#[then(expr = "ambas búsquedas devuelven el producto {string}")]
fn then_ambas_busquedas_devuelven(world: &mut ErpWorld, nombre: String) {
    assert!(world.catalogo_busquedas.len() >= 2);
    for res in &world.catalogo_busquedas {
        let items = res["items"].as_array().expect("items array");
        assert!(
            items.iter().any(|i| i["nombre"] == nombre),
            "no se encontró '{nombre}' en {res}"
        );
    }
}

#[then(expr = "la búsqueda devuelve el producto {string}")]
fn then_busqueda_devuelve_producto(world: &mut ErpWorld, nombre: String) {
    let res = world.last_json.as_ref().expect("last_json");
    let items = res["items"].as_array().expect("items array");
    assert!(
        items.iter().any(|i| i["nombre"] == nombre),
        "no se encontró '{nombre}' en {res}"
    );
}

#[then(expr = "el primer resultado de la búsqueda es {string} como coincidencia exacta")]
fn then_primer_resultado_es_exacto(world: &mut ErpWorld, nombre: String) {
    let res = world.last_json.as_ref().expect("last_json");
    let items = res["items"].as_array().expect("items array");
    assert!(!items.is_empty());
    assert_eq!(items[0]["nombre"], nombre);
    assert_eq!(items[0]["es_match_exacto"], true);
}

#[then("la búsqueda en mostrador no devuelve resultados")]
fn then_busqueda_no_devuelve_resultados(world: &mut ErpWorld) {
    let res = world.last_json.as_ref().expect("last_json");
    let items = res["items"].as_array().expect("items array");
    assert!(items.is_empty(), "se esperaban 0 resultados, llegó: {res}");
}

async fn post_asociar_codigo(
    world: &mut ErpWorld,
    pid: i64,
    codigo: &str,
    tipo: &str,
) -> (StatusCode, Value) {
    let cookie = current_cookie(world);
    let uri = format!("/admin/productos/{pid}/codigos");
    let (st, val) = world
        .post_json(&uri, &cookie, json!({ "codigo": codigo, "tipo": tipo }))
        .await;
    world.last_http_status = Some(st);
    world.catalogo_last_response = Some((st, val.clone()));
    (st, val)
}

#[when(expr = "el administrador asocia al producto el código EAN-13 {string}")]
async fn when_admin_asocia_ean13(world: &mut ErpWorld, codigo: String) {
    let pid = world.producto_id.expect("producto_id");
    let (st, _) = post_asociar_codigo(world, pid, &codigo, "EAN13").await;
    assert_eq!(st, StatusCode::CREATED);
}

#[when(expr = "el administrador asocia al producto el código OTRO {string}")]
async fn when_admin_asocia_otro(world: &mut ErpWorld, codigo: String) {
    let pid = world.producto_id.expect("producto_id");
    let (st, _) = post_asociar_codigo(world, pid, &codigo, "OTRO").await;
    assert_eq!(st, StatusCode::CREATED);
}

#[then(expr = "el catálogo ubica al producto {string} tanto por {string} como por {string}")]
async fn then_catalogo_ubica_por_ambos(
    world: &mut ErpWorld,
    nombre: String,
    c1: String,
    c2: String,
) {
    let cookie = current_cookie(world);
    for code in [c1, c2] {
        let uri = format!("/pos/productos/codigo/{}", url_encode_query(&code));
        let (st, val) = world.get_json(&uri, &cookie).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(val["nombre"], nombre);
    }
}

#[then(expr = "el código queda registrado exactamente como {string}")]
fn then_codigo_registrado_como(world: &mut ErpWorld, esperado: String) {
    let (st, val) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(*st, StatusCode::CREATED);
    assert_eq!(val["codigo"], esperado);
}

#[when(expr = "el administrador intenta asociar el código SKU {string} al producto {string}")]
async fn when_admin_intenta_asociar_sku(world: &mut ErpWorld, codigo: String, nombre: String) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&nombre)
        .expect("producto registrado");
    post_asociar_codigo(world, pid, &codigo, "SKU").await;
}

#[when(expr = "el usuario intenta asociar el código SKU {string} al producto {string}")]
async fn when_usuario_intenta_asociar_sku(world: &mut ErpWorld, codigo: String, nombre: String) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&nombre)
        .expect("producto registrado");
    post_asociar_codigo(world, pid, &codigo, "SKU").await;
}

#[then(expr = "la asociación del código es rechazada indicando que pertenece a {string}")]
fn then_asociacion_rechazada_duplicado(world: &mut ErpWorld, dueno: String) {
    let (st, val) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(*st, StatusCode::CONFLICT);
    assert_eq!(val["producto_nombre"], dueno);
}

#[when(expr = "el administrador intenta asociar al producto un código EAN-13 con formato inválido {string}")]
async fn when_admin_intenta_asociar_ean13_invalido(world: &mut ErpWorld, codigo: String) {
    let pid = world.producto_id.expect("producto_id");
    post_asociar_codigo(world, pid, &codigo, "EAN13").await;
}

#[then("la asociación del código es rechazada por formato inválido")]
fn then_asociacion_rechazada_formato_invalido(world: &mut ErpWorld) {
    let (st, _) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(*st, StatusCode::UNPROCESSABLE_ENTITY);
}

#[when(expr = "el administrador elimina el código {string} del producto {string}")]
async fn when_admin_elimina_codigo(world: &mut ErpWorld, codigo: String, nombre: String) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&nombre)
        .expect("producto registrado");
    let db = world.db.as_ref().expect("db");
    let code_upper = codigo.trim().to_ascii_uppercase();
    let codigo_id: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT id FROM producto_codigos WHERE producto_id = ?1 AND codigo = ?2",
                params![pid, code_upper],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("obtener id de codigo");

    let cookie = current_cookie(world);
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/admin/productos/{pid}/codigos/{codigo_id}"))
                .header(COOKIE, cookie)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::empty())
                .expect("request delete"),
        )
        .await
        .expect("response delete");
    assert_eq!(resp.status(), StatusCode::OK);
}

#[then(expr = "el catálogo ya no ubica al producto por el código {string}")]
async fn then_catalogo_ya_no_ubica(world: &mut ErpWorld, codigo: String) {
    let cookie = current_cookie(world);
    let uri = format!("/pos/productos/codigo/{}", url_encode_query(&codigo));
    let (st, _) = world.get_json(&uri, &cookie).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[then("la operación de gestión de códigos es rechazada por falta de permisos RBAC")]
fn then_gestion_codigos_rechazada_rbac(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN));
}

#[when(expr = "el lector USB HID consulta exactamente el código {string}")]
async fn when_hid_consulta_exacto(world: &mut ErpWorld, codigo: String) {
    let cookie = current_cookie(world);
    let uri = format!("/pos/productos/codigo/{}", url_encode_query(&codigo));
    let (st, val) = world.get_json(&uri, &cookie).await;
    world.catalogo_lookup_statuses.push(st);
    world.catalogo_last_response = Some((st, val));
}

#[then(expr = "el lookup exacto devuelve {string} con {int} centavos")]
fn then_lookup_devuelve_producto_y_precio(world: &mut ErpWorld, nombre: String, precio: i64) {
    let (st, val) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(*st, StatusCode::OK);
    assert_eq!(val["nombre"], nombre);
    assert_eq!(val["precio_venta_centavos"], precio);
}

#[then(expr = "el lookup exacto informa {int} Mili-unidad con fraccionamiento habilitado")]
fn then_lookup_informa_stock_y_fraccion(world: &mut ErpWorld, stock_mili: i64) {
    let (_, val) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(val["stock_mili"], stock_mili);
    assert_eq!(val["permite_fraccion"], true);
}

#[then("ambos lookups exactos informan producto no encontrado")]
fn then_ambos_lookups_no_encontrados(world: &mut ErpWorld) {
    assert!(world.catalogo_lookup_statuses.len() >= 2);
    for st in &world.catalogo_lookup_statuses {
        assert_eq!(*st, StatusCode::NOT_FOUND);
    }
}

#[then(expr = "el lookup de balanza informa cantidad sugerida de {int} Mili-unidad")]
fn then_lookup_balanza_cantidad_sugerida(world: &mut ErpWorld, cantidad: i64) {
    let (st, val) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(*st, StatusCode::OK);
    assert_eq!(val["cantidad_mili_sugerida"], cantidad);
}

#[then("el lookup de balanza no sobreescribe la cantidad sugerida")]
fn then_lookup_balanza_no_sobreescribe(world: &mut ErpWorld) {
    let (st, val) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(*st, StatusCode::OK);
    assert!(
        val.get("cantidad_mili_sugerida").is_none() || val["cantidad_mili_sugerida"].is_null(),
        "no debía sobreescribir cantidad_mili_sugerida, obtuvo: {val}"
    );
}

#[then("el lookup de balanza rechaza el código con error de formato")]
fn then_lookup_balanza_rechaza_formato(world: &mut ErpWorld) {
    let (st, _) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(*st, StatusCode::UNPROCESSABLE_ENTITY);
}

#[then("el lookup exacto informa producto no encontrado")]
fn then_lookup_exacto_no_encontrado(world: &mut ErpWorld) {
    let (st, _) = world
        .catalogo_last_response
        .as_ref()
        .expect("catalogo_last_response");
    assert_eq!(*st, StatusCode::NOT_FOUND);
}

#[when("el vendedor abre el panel de mostrador POS")]
async fn when_vendedor_abre_pos_panel(world: &mut ErpWorld) {
    let cookie = current_cookie(world);
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .uri("/pos/panel")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request /pos/panel"),
        )
        .await
        .expect("response /pos/panel");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    world.catalogo_last_html = Some(String::from_utf8_lossy(&bytes).to_string());
}

#[then(expr = "el panel expone el umbral USB HID configurado en {int} milisegundos")]
fn then_panel_expone_umbral_hid(world: &mut ErpWorld, umbral_ms: u64) {
    let html = world
        .catalogo_last_html
        .as_ref()
        .expect("catalogo_last_html");
    let expected = format!("data-hid-max-interval-ms=\"{umbral_ms}\"");
    assert!(html.contains(&expected), "no se encontró {expected} en HTML");
}
