use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::db::catalogo_repo::{buscar_productos, crear_categoria, obtener_categorias_producto};
use erp_mini::domain::catalogo::{normalizar_texto_busqueda, NuevaCategoriaInput, TipoCategoria};
use erp_mini::domain::csv_bridge::UTF8_BOM;
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::ErpWorld;

fn active_cookie(world: &ErpWorld) -> String {
    world
        .session_cookie
        .clone()
        .or_else(|| world.caja_cookie.clone())
        .or_else(|| world.vendedor_cookie.clone())
        .expect("cookie de sesión autenticada")
}

async fn ensure_categoria_in_db(
    world: &mut ErpWorld,
    nombre: &str,
    tipo: TipoCategoria,
) -> i64 {
    if let Some(&id) = world.categorias_por_nombre.get(nombre) {
        return id;
    }
    let db = world.ensure_db(5000).clone();
    let cat = crear_categoria(
        &db,
        NuevaCategoriaInput {
            nombre: nombre.to_string(),
            tipo,
        },
    )
    .await
    .expect("crear categoría");
    world.categorias_por_nombre.insert(nombre.to_string(), cat.id);
    cat.id
}

async fn seed_producto_con_categoria(
    world: &mut ErpWorld,
    nombre: &str,
    sku: &str,
    rubro_id: Option<i64>,
    marca_id: Option<i64>,
    stock_mili: i64,
    precio_centavos: i64,
) -> i64 {
    let db = world.ensure_db(5000).clone();
    let nombre_s = nombre.to_string();
    let norm = normalizar_texto_busqueda(nombre);
    let sku_s = sku.trim().to_ascii_uppercase();

    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (
                    categoria_id, marca_id, nombre, nombre_normalizado,
                    unidad_medida, permite_fraccion, stock_mili, precio_venta_centavos,
                    activo, creado_ts
                 ) VALUES (?1, ?2, ?3, ?4, 'UN', 0, ?5, ?6, 1, 1700000000)",
                params![rubro_id, marca_id, nombre_s, norm, stock_mili, precio_centavos],
            )?;
            let id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, 'SKU')",
                params![id, sku_s],
            )?;
            Ok(id)
        })
        .await
        .expect("seed producto");

    world
        .catalogo_productos_por_nombre
        .insert(nombre.to_string(), pid);
    world.producto_id = Some(pid);
    pid
}

#[given(expr = "una categoría de tipo {string} llamada {string}")]
async fn given_categoria_tipo_nombre(world: &mut ErpWorld, tipo: String, nombre: String) {
    let t = TipoCategoria::parse(&tipo).expect("tipo categoría válido");
    ensure_categoria_in_db(world, &nombre, t).await;
}

#[when(expr = "el administrador asigna rubro {string} y marca {string} al producto {string}")]
async fn when_admin_asigna_rubro_y_marca(
    world: &mut ErpWorld,
    rubro: String,
    marca: String,
    producto: String,
) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&producto)
        .expect("producto");
    let rubro_id = *world.categorias_por_nombre.get(&rubro).expect("rubro");
    let marca_id = *world.categorias_por_nombre.get(&marca).expect("marca");
    let cookie = active_cookie(world);
    let (st, val) = world
        .post_json(
            &format!("/admin/productos/{pid}/categorias"),
            &cookie,
            json!({ "rubro_id": rubro_id, "marca_id": marca_id }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "respuesta: {val}");
    world.last_http_status = Some(st);
}

#[then(expr = "el producto {string} queda asociado al rubro {string} y marca {string}")]
async fn then_producto_asociado_rubro_marca(
    world: &mut ErpWorld,
    producto: String,
    rubro: String,
    marca: String,
) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&producto)
        .expect("producto");
    let db = world.db.as_ref().expect("db");
    let cats = obtener_categorias_producto(db, pid)
        .await
        .expect("obtener categorias");
    assert_eq!(cats.rubro_nombre.as_deref(), Some(rubro.as_str()));
    assert_eq!(cats.marca_nombre.as_deref(), Some(marca.as_str()));
}

#[when(expr = "el administrador intenta asignar {string} como rubro al producto {string}")]
async fn when_admin_intenta_asignar_como_rubro(
    world: &mut ErpWorld,
    cat_nombre: String,
    producto: String,
) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&producto)
        .expect("producto");
    let cat_id = *world
        .categorias_por_nombre
        .get(&cat_nombre)
        .expect("categoria");
    let cookie = active_cookie(world);
    let (st, val) = world
        .post_json(
            &format!("/admin/productos/{pid}/categorias"),
            &cookie,
            json!({ "rubro_id": cat_id, "marca_id": null }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la asignación de categorías es rechazada por incompatibilidad de tipo")]
fn then_asignacion_rechazada_incompatibilidad(world: &mut ErpWorld) {
    assert_eq!(
        world.last_http_status,
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
}

#[given(expr = "una categoría de tipo {string} llamada {string} asociada al producto {string}")]
async fn given_categoria_asociada_a_producto(
    world: &mut ErpWorld,
    tipo: String,
    cat_nombre: String,
    producto: String,
) {
    let t = TipoCategoria::parse(&tipo).expect("tipo");
    let cat_id = ensure_categoria_in_db(world, &cat_nombre, t).await;
    let (rubro_id, marca_id) = match t {
        TipoCategoria::Rubro => (Some(cat_id), None),
        TipoCategoria::Marca => (None, Some(cat_id)),
    };
    seed_producto_con_categoria(
        world,
        &producto,
        "ELEC-10A",
        rubro_id,
        marca_id,
        5000,
        1000,
    )
    .await;
}

#[when(expr = "el administrador intenta eliminar la categoría {string}")]
async fn when_admin_intenta_eliminar_categoria(world: &mut ErpWorld, cat_nombre: String) {
    let cat_id = *world
        .categorias_por_nombre
        .get(&cat_nombre)
        .expect("categoria");
    let cookie = active_cookie(world);
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/admin/categorias/{cat_id}"))
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request delete cat"),
        )
        .await
        .expect("resp delete cat");
    world.last_http_status = Some(resp.status());
}

#[then("la eliminación de la categoría es rechazada porque está en uso")]
fn then_eliminacion_categoria_rechazada_en_uso(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[given(expr = "un producto activo {string} SKU {string} en rubro {string} a {int} centavos")]
async fn given_producto_en_rubro(
    world: &mut ErpWorld,
    nombre: String,
    sku: String,
    rubro: String,
    precio: i64,
) {
    let rubro_id = ensure_categoria_in_db(world, &rubro, TipoCategoria::Rubro).await;
    seed_producto_con_categoria(world, &nombre, &sku, Some(rubro_id), None, 5000, precio).await;
}

#[given(expr = "un producto activo {string} SKU {string} en marca {string} a {int} centavos")]
async fn given_producto_en_marca(
    world: &mut ErpWorld,
    nombre: String,
    sku: String,
    marca: String,
    precio: i64,
) {
    let marca_id = ensure_categoria_in_db(world, &marca, TipoCategoria::Marca).await;
    seed_producto_con_categoria(world, &nombre, &sku, None, Some(marca_id), 5000, precio).await;
}

#[when(
    expr = "el administrador solicita vista previa de remarcación de {int} Basis Points sobre rubro {string}"
)]
async fn when_admin_preview_remarcacion_rubro(
    world: &mut ErpWorld,
    bp: i64,
    rubro: String,
) {
    let rubro_id = *world.categorias_por_nombre.get(&rubro).expect("rubro");
    let cookie = active_cookie(world);
    let (st, val) = world
        .post_json(
            "/admin/remarcador/preview",
            &cookie,
            json!({ "porcentaje_bp": bp, "rubro_id": rubro_id }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    world.remarcacion_preview_json = Some(val);
}

#[then(expr = "la vista previa informa precio nuevo {int} centavos para {string}")]
fn then_preview_informa_precio_nuevo(world: &mut ErpWorld, esperado: i64, nombre: String) {
    let prev = world
        .remarcacion_preview_json
        .as_ref()
        .expect("preview json");
    let items = prev["items"].as_array().expect("items");
    let item = items
        .iter()
        .find(|i| i["nombre"] == nombre)
        .expect("producto en preview");
    assert_eq!(item["precio_nuevo_centavos"], esperado);
}

async fn leer_precio_vigente_producto(world: &ErpWorld, nombre: &str) -> i64 {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(nombre)
        .expect("producto");
    let db = world.db.as_ref().expect("db");
    db.reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT precio_venta_centavos FROM productos WHERE id = ?1",
                [pid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("precio producto")
}

#[then(expr = "el precio vigente de {string} permanece en {int} centavos")]
async fn then_precio_vigente_permanece(world: &mut ErpWorld, nombre: String, esperado: i64) {
    assert_eq!(leer_precio_vigente_producto(world, &nombre).await, esperado);
}

#[when(
    expr = "confirma remarcación de {int} Basis Points sobre rubro {string} con motivo {string}"
)]
async fn when_confirma_remarcacion_rubro(
    world: &mut ErpWorld,
    bp: i64,
    rubro: String,
    motivo: String,
) {
    let rubro_id = *world.categorias_por_nombre.get(&rubro).expect("rubro");
    let cookie = active_cookie(world);
    let key = format!("bdd-rem-rubro-{bp}-{rubro_id}");
    let (st, val) = world
        .post_json(
            "/admin/remarcador/confirmar",
            &cookie,
            json!({
                "idempotency_key": key,
                "porcentaje_bp": bp,
                "rubro_id": rubro_id,
                "motivo": motivo
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "respuesta: {val}");
    world.remarcacion_last_status = Some(st);
    world.remarcacion_last_json = Some(val);
}

#[when(
    expr = "confirma remarcación de {int} Basis Points sobre marca {string} con motivo {string}"
)]
async fn when_confirma_remarcacion_marca(
    world: &mut ErpWorld,
    bp: i64,
    marca: String,
    motivo: String,
) {
    let marca_id = *world.categorias_por_nombre.get(&marca).expect("marca");
    let cookie = active_cookie(world);
    let key = format!("bdd-rem-marca-{bp}-{marca_id}");
    let (st, val) = world
        .post_json(
            "/admin/remarcador/confirmar",
            &cookie,
            json!({
                "idempotency_key": key,
                "porcentaje_bp": bp,
                "marca_id": marca_id,
                "motivo": motivo
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "respuesta: {val}");
    world.remarcacion_last_status = Some(st);
    world.remarcacion_last_json = Some(val);
}

#[then(expr = "el precio vigente de {string} pasa a {int} centavos")]
async fn then_precio_vigente_pasa_a(world: &mut ErpWorld, nombre: String, esperado: i64) {
    assert_eq!(leer_precio_vigente_producto(world, &nombre).await, esperado);
}

#[then(expr = "queda registrada auditoría inmutable de remarcación de {int} a {int} centavos")]
async fn then_auditoria_inmutable_registrada(world: &mut ErpWorld, antes: i64, despues: i64) {
    let rem_id = world
        .remarcacion_last_json
        .as_ref()
        .and_then(|v| v["remarcacion_id"].as_i64())
        .expect("remarcacion_id");
    let db = world.db.as_ref().expect("db");
    let (p_ant, p_nvo): (i64, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT precio_anterior_centavos, precio_nuevo_centavos
                 FROM remarcacion_items WHERE remarcacion_id = ?1 LIMIT 1",
                [rem_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("auditoria item");
    assert_eq!(p_ant, antes);
    assert_eq!(p_nvo, despues);

    // Verificar inmutabilidad ante UPDATE/DELETE
    let err = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE remarcaciones SET motivo = 'alterado' WHERE id = ?1",
                [rem_id],
            )?;
            Ok(())
        })
        .await;
    assert!(err.is_err());
}

#[given(
    expr = "una remarcación de {int} Basis Points confirmada con idempotency_key sobre {string} a {int} centavos"
)]
async fn given_remarcacion_confirmada_con_key(
    world: &mut ErpWorld,
    bp: i64,
    producto: String,
    precio: i64,
) {
    let rubro_id = ensure_categoria_in_db(world, "Ferretería General", TipoCategoria::Rubro).await;
    seed_producto_con_categoria(
        world,
        &producto,
        "LLAVE-FR",
        Some(rubro_id),
        None,
        5000,
        precio,
    )
    .await;
    let key = "bdd-idemp-key-1".to_string();
    let cookie = active_cookie(world);
    let (st, val) = world
        .post_json(
            "/admin/remarcador/confirmar",
            &cookie,
            json!({
                "idempotency_key": key,
                "porcentaje_bp": bp,
                "rubro_id": rubro_id,
                "motivo": "Ajuste inicial"
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    world.remarcacion_idempotency_key = Some("bdd-idemp-key-1".to_string());
    world.remarcacion_last_json = Some(val);
}

#[when("se reintenta confirmar la misma remarcación con idéntico idempotency_key")]
async fn when_reintenta_misma_remarcacion(world: &mut ErpWorld) {
    let rubro_id = *world
        .categorias_por_nombre
        .get("Ferretería General")
        .expect("rubro");
    let key = world
        .remarcacion_idempotency_key
        .clone()
        .expect("idempotency_key");
    let cookie = active_cookie(world);
    let (st, val) = world
        .post_json(
            "/admin/remarcador/confirmar",
            &cookie,
            json!({
                "idempotency_key": key,
                "porcentaje_bp": 1000,
                "rubro_id": rubro_id,
                "motivo": "Ajuste inicial"
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(val["reutilizada"], true);
    world.remarcacion_last_status = Some(st);
}

#[then(expr = "el precio vigente de {string} permanece en {int} centavos sin duplicar el aumento")]
async fn then_precio_sin_duplicar(world: &mut ErpWorld, nombre: String, esperado: i64) {
    assert_eq!(leer_precio_vigente_producto(world, &nombre).await, esperado);
}

#[when(
    expr = "intenta confirmar otra remarcación de {int} Basis Points reutilizando el mismo idempotency_key"
)]
async fn when_intenta_conflicto_idempotency_key(world: &mut ErpWorld, bp: i64) {
    let rubro_id = *world
        .categorias_por_nombre
        .get("Ferretería General")
        .expect("rubro");
    let key = world
        .remarcacion_idempotency_key
        .clone()
        .expect("idempotency_key");
    let cookie = active_cookie(world);
    let (st, val) = world
        .post_json(
            "/admin/remarcador/confirmar",
            &cookie,
            json!({
                "idempotency_key": key,
                "porcentaje_bp": bp,
                "rubro_id": rubro_id,
                "motivo": "Ajuste inicial"
            }),
        )
        .await;
    world.remarcacion_last_status = Some(st);
    world.remarcacion_last_json = Some(val);
}

#[then("la confirmación de remarcación es rechazada por conflicto de idempotencia")]
fn then_rechazada_conflicto_idempotencia(world: &mut ErpWorld) {
    assert_eq!(world.remarcacion_last_status, Some(StatusCode::CONFLICT));
}

#[when(
    expr = "el administrador intenta confirmar una remarcación de {int} Basis Points sobre {string}"
)]
async fn when_intenta_remarcacion_fuera_rango(
    world: &mut ErpWorld,
    bp: i64,
    _producto: String,
) {
    let cookie = active_cookie(world);
    let (st, val) = world
        .post_json(
            "/admin/remarcador/confirmar",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-bad-bp-{bp}"),
                "porcentaje_bp": bp,
                "motivo": "Prueba rango"
            }),
        )
        .await;
    world.remarcacion_last_status = Some(st);
    world.remarcacion_last_json = Some(val);
}

#[then("la confirmación de remarcación es rechazada por porcentaje fuera de rango")]
fn then_rechazada_porcentaje_fuera_rango(world: &mut ErpWorld) {
    assert_eq!(
        world.remarcacion_last_status,
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
}

async fn post_raw_csv(world: &ErpWorld, body: &str) -> (StatusCode, Value) {
    let cookie = active_cookie(world);
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/csv/catalogo/importar")
                .header(COOKIE, cookie)
                .header(CONTENT_TYPE, "text/csv")
                .body(Body::from(body.to_string()))
                .expect("request csv"),
        )
        .await
        .expect("resp csv");
    let st = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let val = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!({ "text": String::from_utf8_lossy(&bytes).to_string() }));
    (st, val)
}

#[when(
    expr = "importa CSV con producto {string} SKU {string} rubro {string} marca {string} a {string} stock {string}"
)]
async fn when_importa_csv_alta(
    world: &mut ErpWorld,
    nombre: String,
    sku: String,
    rubro: String,
    marca: String,
    precio: String,
    stock: String,
) {
    let csv = format!(
        "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
         {sku};SKU;{nombre};{rubro};{marca};UN;0;1500.00;30.00;{precio};{stock};1\n"
    );
    let (st, val) = post_raw_csv(world, &csv).await;
    assert_eq!(st, StatusCode::OK, "respuesta: {val}");
    world.csv_last_status = Some(st);
    world.csv_last_json = Some(val);
}

#[then(
    expr = "el catálogo contiene {string} buscable por FTS5 con stock {int} Mili-unidad a {int} centavos"
)]
async fn then_catalogo_contiene_fts5(
    world: &mut ErpWorld,
    nombre: String,
    stock_mili: i64,
    precio: i64,
) {
    let db = world.db.as_ref().expect("db");
    let hits = buscar_productos(db, &nombre, true, 10)
        .await
        .expect("buscar fts5");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].nombre, nombre);
    assert_eq!(hits[0].stock_mili, stock_mili);
    assert_eq!(hits[0].precio_venta_centavos, precio);
}

#[given(
    expr = "un producto activo {string} código SKU {string} con stock {int} Mili-unidad y precio {int} centavos"
)]
async fn given_producto_sku_stock_precio(
    world: &mut ErpWorld,
    nombre: String,
    sku: String,
    stock_mili: i64,
    precio: i64,
) {
    seed_producto_con_categoria(world, &nombre, &sku, None, None, stock_mili, precio).await;
}

#[when(
    expr = "el administrador importa CSV actualizando {string} a precio {string} y stock inicial {string}"
)]
async fn when_admin_importa_csv_actualizacion(
    world: &mut ErpWorld,
    sku: String,
    precio: String,
    stock_inicial: String,
) {
    let csv = format!(
        "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
         {sku};SKU;Cable 2.5mm;Electricidad;;M;1;10000.00;50.00;{precio};{stock_inicial};1\n"
    );
    let (st, val) = post_raw_csv(world, &csv).await;
    assert_eq!(st, StatusCode::OK, "respuesta: {val}");
    world.csv_last_status = Some(st);
    world.csv_last_json = Some(val);
}

#[then(expr = "el producto {string} actualiza su precio a {int} centavos")]
async fn then_producto_actualiza_precio(world: &mut ErpWorld, nombre: String, esperado: i64) {
    assert_eq!(leer_precio_vigente_producto(world, &nombre).await, esperado);
}

#[then(expr = "el stock de {string} se mantiene intacto en {int} Mili-unidad")]
async fn then_stock_se_mantiene_intacto(world: &mut ErpWorld, nombre: String, esperado: i64) {
    let pid = *world
        .catalogo_productos_por_nombre
        .get(&nombre)
        .expect("producto");
    let db = world.db.as_ref().expect("db");
    let stock: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [pid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("stock");
    assert_eq!(stock, esperado);
}

#[when(
    expr = "el administrador importa un CSV con una fila válida y otra con precio inválido {string}"
)]
async fn when_admin_importa_csv_con_error(world: &mut ErpWorld, precio_invalido: String) {
    let csv = format!(
        "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
         TOR-1;SKU;Tornillo T1;Ferretería;;UN;0;200.00;20.00;9.00;5;1\n\
         TOR-2;SKU;Tornillo T2;Ferretería;;UN;0;200.00;20.00;{precio_invalido};5;1\n"
    );
    let (st, val) = post_raw_csv(world, &csv).await;
    world.csv_last_status = Some(st);
    world.csv_last_json = Some(val);
}

#[then(expr = "la importación CSV es rechazada informando el error en la fila {int}")]
fn then_importacion_csv_rechazada_fila(world: &mut ErpWorld, fila: usize) {
    assert_eq!(
        world.csv_last_status,
        Some(StatusCode::UNPROCESSABLE_ENTITY)
    );
    let val = world.csv_last_json.as_ref().expect("csv_last_json");
    let errores = val["errores"].as_array().expect("errores array");
    assert!(errores.iter().any(|e| e["fila"] == fila));
}

#[then(expr = "el precio de {string} permanece intacto en {int} centavos")]
async fn then_precio_permanece_intacto(world: &mut ErpWorld, nombre: String, esperado: i64) {
    assert_eq!(leer_precio_vigente_producto(world, &nombre).await, esperado);
}

#[when("el administrador exporta el catálogo en formato CSV")]
async fn when_admin_exporta_catalogo_csv(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/admin/csv/catalogo/exportar")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request export catalogo"),
        )
        .await
        .expect("resp export catalogo");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    world.csv_exported_catalogo = Some(String::from_utf8(bytes.to_vec()).expect("utf8"));
}

#[then(expr = "el archivo CSV inicia con BOM UTF-8 y neutraliza {string} con apóstrofe inicial")]
fn then_csv_inicia_con_bom_y_neutraliza(world: &mut ErpWorld, texto: String) {
    let csv = world
        .csv_exported_catalogo
        .as_deref()
        .expect("csv_exported_catalogo");
    assert!(csv.starts_with(UTF8_BOM));
    assert!(csv.contains(&format!("'{texto}")));
}

#[given("existen una venta confirmada y una factura de compra con percepciones registradas")]
async fn given_venta_y_compra_con_percepciones(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    db.writer()
        .execute(|conn| {
            let uid: i64 = conn.query_row("SELECT id FROM usuarios LIMIT 1", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                 VALUES (?1, 'ABIERTO', 10000, 1700000000)",
                [uid],
            )?;
            let tid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO ventas (
                    idempotency_key, turno_id, usuario_id, total_centavos,
                    requiere_factura_fiscal, nro_comprobante_fiscal, creado_ts
                 ) VALUES ('bdd-v-1', ?1, ?2, 15000, 1, '0001-00000123', 1700000100)",
                params![tid, uid],
            )?;
            let vid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'EFECTIVO', 15000)",
                [vid],
            )?;

            conn.execute(
                "INSERT INTO proveedores (razon_social, cuit, activo, creado_ts)
                 VALUES ('Distribuidora Sur', '30-71111111-9', 1, 1700000000)",
                [],
            )?;
            let prov_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO facturas_compra (
                    idempotency_key, proveedor_id, tipo_comp, nro_comp,
                    percepciones_centavos, total_centavos, saldo_pendiente_centavos,
                    estado, usuario_id, creado_ts
                 ) VALUES ('bdd-fc-1', ?1, 'A', '0002-00004567', 2500, 52500, 52500, 'ACTIVA', ?2, 1700000200)",
                params![prov_id, uid],
            )?;
            Ok(())
        })
        .await
        .expect("seed venta y compra");
}

#[when("el administrador exporta los archivos CSV puente contable de ventas y compras")]
async fn when_admin_exporta_ventas_y_compras_csv(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    for (uri, slot) in [
        ("/admin/csv/ventas/exportar", "ventas"),
        ("/admin/csv/compras/exportar", "compras"),
    ] {
        let app = world.build_app();
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .header(COOKIE, &cookie)
                    .body(Body::empty())
                    .expect("request export"),
            )
            .await
            .expect("resp export");
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.expect("body").to_bytes();
        let s = String::from_utf8(bytes.to_vec()).expect("utf8");
        if slot == "ventas" {
            world.csv_exported_ventas = Some(s);
        } else {
            world.csv_exported_compras = Some(s);
        }
    }
}

#[then("el CSV de ventas incluye las columnas de comprobante fiscal y medios de pago")]
fn then_csv_ventas_columnas(world: &mut ErpWorld) {
    let csv = world
        .csv_exported_ventas
        .as_deref()
        .expect("csv_exported_ventas");
    assert!(csv.contains("fecha;venta_id;cliente;documento;total;medios_pago;requiere_factura_fiscal;nro_comprobante_fiscal"));
    assert!(csv.contains("EFECTIVO"));
    assert!(csv.contains("0001-00000123"));
}

#[then("el CSV de compras incluye tipo de comprobante, número, percepciones y total")]
fn then_csv_compras_columnas(world: &mut ErpWorld) {
    let csv = world
        .csv_exported_compras
        .as_deref()
        .expect("csv_exported_compras");
    assert!(csv.contains("fecha;factura_id;estado;proveedor;cuit;tipo_comp;nro_comp;percepciones;total"));
    assert!(csv.contains("0002-00004567"));
    assert!(csv.contains("25.00"));
    assert!(csv.contains("525.00"));
}

#[when("el usuario intenta acceder a categorías, remarcador masivo o exportación CSV administrativa")]
async fn when_usuario_intenta_acceder_admin_catalogo(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    world.rbac_admin_statuses.clear();
    for (method, uri) in [
        (Method::GET, "/admin/categorias"),
        (Method::GET, "/admin/remarcador"),
        (Method::GET, "/admin/csv/catalogo/exportar"),
    ] {
        let app = world.build_app();
        let resp = app
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(uri)
                    .header(COOKIE, &cookie)
                    .body(Body::empty())
                    .expect("request rbac"),
            )
            .await
            .expect("resp rbac");
        world.rbac_admin_statuses.push(resp.status());
    }
}

#[then("la operación administrativa de catálogo es rechazada por falta de permisos RBAC")]
fn then_operacion_admin_rechazada_rbac(world: &mut ErpWorld) {
    assert_eq!(world.rbac_admin_statuses.len(), 3);
    for st in &world.rbac_admin_statuses {
        assert_eq!(*st, StatusCode::FORBIDDEN);
    }
}
