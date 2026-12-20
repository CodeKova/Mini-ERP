use axum::http::StatusCode;
use cucumber::{given, then, when};
use erp_mini::domain::money::{calcular_precio_cascada_half_up, BasisPoints, Centavos};
use rusqlite::params;
use serde_json::json;

use super::ErpWorld;

async fn crear_producto_compra(
    world: &mut ErpWorld,
    stock_mili: i64,
    costo_neto_centavos: i64,
    ganancia_objetivo_bp: Option<i64>,
    precio_venta_centavos: i64,
) -> i64 {
    let db = world.ensure_db(5000).clone();
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Producto Compra', 'producto compra', 'UN', 0, ?1, 1000, ?2, ?3, ?4, 1, 1000)",
                params![stock_mili, costo_neto_centavos, ganancia_objetivo_bp.unwrap_or(0), precio_venta_centavos],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear producto compra");
    world.producto_id = Some(pid);
    pid
}

async fn ensure_producto_compra(world: &mut ErpWorld) -> i64 {
    if let Some(pid) = world.producto_id {
        return pid;
    }
    crear_producto_compra(world, 1000, 8000, Some(3000), 11_000).await
}

async fn crear_proveedor_api(world: &mut ErpWorld, razon_social: &str, cuit: Option<&str>) -> i64 {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/proveedores",
            &cookie,
            json!({
                "razon_social": razon_social,
                "cuit": cuit,
                "telefono": "11-4000-0000"
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "crear proveedor falló: {val}");
    let id = val["id"].as_i64().expect("proveedor id");
    world.proveedor_id = Some(id);
    id
}

async fn ensure_proveedor(world: &mut ErpWorld) -> i64 {
    if let Some(id) = world.proveedor_id {
        return id;
    }
    crear_proveedor_api(world, "Distribuidora Norte SRL", Some("30-71111111-9")).await
}

async fn crear_factura_con_saldo(world: &mut ErpWorld, saldo_centavos: i64, nro_comp: &str) -> i64 {
    let prod_id = ensure_producto_compra(world).await;
    let prov_id = ensure_proveedor(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let key = format!("fc-saldo-{nro_comp}-{}", world.factura_compra_id.unwrap_or(0));
    let payload = json!({
        "idempotency_key": key,
        "proveedor_id": prov_id,
        "tipo_comp": "A",
        "nro_comp": nro_comp,
        "ganancia_encabezado_bp": 2000,
        "percepciones_centavos": 0,
        "items": [{
            "producto_id": prod_id,
            "cantidad_bultos": 1,
            "unidades_por_bulto": 1,
            "costo_neto_centavos": saldo_centavos,
            "iva_bp": 0,
            "flete_bp": 0
        }]
    });
    let (st, val) = world
        .post_json("/admin/compras/facturas", &cookie, payload.clone())
        .await;
    assert_eq!(st, StatusCode::CREATED, "crear factura falló: {val}");
    let fid = val["factura_id"].as_i64().expect("factura_id");
    world.factura_compra_id = Some(fid);
    world.compra_idempotency_key = Some(key);
    world.compra_last_payload = Some(payload);
    world.last_http_status = Some(st);
    world.last_json = Some(val);
    fid
}

// ============================================================================
// Compras y precios: Rule 1 (Fórmula en cascada y Ganancia Objetivo)
// ============================================================================

#[given(expr = "un producto en catálogo con costo neto previo de {int} centavos")]
async fn given_producto_con_costo_previo(world: &mut ErpWorld, costo_previo: i64) {
    crear_producto_compra(world, 1000, costo_previo, None, 10_000).await;
}

#[when(expr = "se calcula cascada para costo {int} centavos, flete {int}, ganancia {int} e IVA {int} Basis Points")]
fn when_se_calcula_cascada(
    world: &mut ErpWorld,
    costo: i64,
    flete: i64,
    ganancia: i64,
    iva: i64,
) {
    let res = calcular_precio_cascada_half_up(
        Centavos(costo),
        BasisPoints(flete),
        BasisPoints(ganancia),
        BasisPoints(iva),
    )
    .expect("cálculo cascada válido");
    world.precio_cascada_calculado = Some(res.0);
}

#[then(expr = "el precio de venta calculado resulta {int} centavos por redondeo Half-Up")]
fn then_precio_cascada_half_up(world: &mut ErpWorld, esperado: i64) {
    assert_eq!(world.precio_cascada_calculado, Some(esperado));
}

#[given(expr = "un producto en catálogo con Ganancia Objetivo de {int} Basis Points")]
async fn given_producto_con_ganancia_objetivo(world: &mut ErpWorld, ganancia_bp: i64) {
    crear_producto_compra(world, 1000, 8000, Some(ganancia_bp), 11_000).await;
}

#[when(expr = "el administrador confirma una compra con encabezado {int} Basis Points sobre costo {int} centavos")]
async fn when_admin_confirma_compra_encabezado(
    world: &mut ErpWorld,
    ganancia_encabezado_bp: i64,
    costo_centavos: i64,
) {
    let prod_id = ensure_producto_compra(world).await;
    let prov_id = ensure_proveedor(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/compras/facturas",
            &cookie,
            json!({
                "idempotency_key": "fc-encabezado-1",
                "proveedor_id": prov_id,
                "tipo_comp": "A",
                "nro_comp": "0001-00001001",
                "ganancia_encabezado_bp": ganancia_encabezado_bp,
                "percepciones_centavos": 0,
                "items": [{
                    "producto_id": prod_id,
                    "cantidad_bultos": 1,
                    "unidades_por_bulto": 1,
                    "costo_neto_centavos": costo_centavos,
                    "iva_bp": 0,
                    "flete_bp": 0
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "confirmar compra falló: {val}");
    world.factura_compra_id = val["factura_id"].as_i64();
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "el precio del producto sube a {int} centavos con indicador de Ganancia Objetivo")]
async fn then_precio_sube_con_ganancia_objetivo(world: &mut ErpWorld, precio_esperado: i64) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["items"][0]["ganancia_desde_objetivo"], true);
    assert_eq!(val["items"][0]["precio_final_centavos"], precio_esperado);

    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let precio_db: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT precio_venta_centavos FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("leer precio");
    assert_eq!(precio_db, precio_esperado);
}

#[when(expr = "el administrador confirma una compra con override manual {int} Basis Points sobre costo {int} centavos")]
async fn when_admin_confirma_compra_override(
    world: &mut ErpWorld,
    override_bp: i64,
    costo_centavos: i64,
) {
    let prod_id = ensure_producto_compra(world).await;
    let prov_id = ensure_proveedor(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/compras/facturas",
            &cookie,
            json!({
                "idempotency_key": "fc-override-1",
                "proveedor_id": prov_id,
                "tipo_comp": "A",
                "nro_comp": "0001-00001002",
                "ganancia_encabezado_bp": 2000,
                "percepciones_centavos": 0,
                "items": [{
                    "producto_id": prod_id,
                    "cantidad_bultos": 1,
                    "unidades_por_bulto": 1,
                    "costo_neto_centavos": costo_centavos,
                    "iva_bp": 0,
                    "flete_bp": 0,
                    "ganancia_override_bp": override_bp
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "confirmar compra override falló: {val}");
    world.factura_compra_id = val["factura_id"].as_i64();
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "el precio de venta del producto se actualiza a {int} centavos")]
async fn then_precio_venta_actualizado(world: &mut ErpWorld, precio_esperado: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let precio_db: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT precio_venta_centavos FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("leer precio_venta_centavos");
    assert_eq!(precio_db, precio_esperado);
}

#[then(expr = "la Ganancia Objetivo del producto permanece en {int} Basis Points")]
async fn then_ganancia_objetivo_permanece(world: &mut ErpWorld, ganancia_esperada: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let g_db: Option<i64> = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT ganancia_objetivo_bp FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("leer ganancia_objetivo_bp");
    assert_eq!(g_db, Some(ganancia_esperada));
}

// ============================================================================
// Compras y precios: Rule 2 (Atomicidad, idempotencia y percepciones)
// ============================================================================

#[given("un proveedor activo registrado en el comercio")]
async fn given_proveedor_activo(world: &mut ErpWorld) {
    crear_proveedor_api(world, "Proveedor Activo SA", Some("30-70000001-1")).await;
}

#[given(expr = "un producto con stock inicial de {int} Mili-unidad")]
async fn given_producto_stock_inicial(world: &mut ErpWorld, stock_mili: i64) {
    crear_producto_compra(world, stock_mili, 8000, None, 11_000).await;
}

#[given(expr = "una Ganancia Objetivo configurada en {int} Basis Points")]
async fn given_ganancia_objetivo_configurada(world: &mut ErpWorld, ganancia_bp: i64) {
    let prod_id = ensure_producto_compra(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            &format!("/admin/productos/{prod_id}/ganancia-objetivo"),
            &cookie,
            json!({ "ganancia_objetivo_bp": ganancia_bp }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "configurar ganancia objetivo falló: {val}");
}

#[allow(clippy::too_many_arguments)]
#[when(regex = r#"^confirma factura "([^"]+)" "([^"]+)" \((\d+) bultos de (\d+), costo (\d+), flete (\d+), IVA (\d+) bp, percep (\d+)\)$"#)]
async fn when_confirma_factura_detallada(
    world: &mut ErpWorld,
    tipo_comp: String,
    nro_comp: String,
    bultos: i64,
    unidades_por_bulto: i64,
    costo: i64,
    flete: i64,
    iva_bp: i64,
    percep: i64,
) {
    let prod_id = ensure_producto_compra(world).await;
    let prov_id = ensure_proveedor(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let key = format!("fc-{tipo_comp}-{nro_comp}");
    let payload = json!({
        "idempotency_key": key,
        "proveedor_id": prov_id,
        "tipo_comp": tipo_comp,
        "nro_comp": nro_comp,
        "ganancia_encabezado_bp": 2000,
        "percepciones_centavos": percep,
        "items": [{
            "producto_id": prod_id,
            "cantidad_bultos": bultos,
            "unidades_por_bulto": unidades_por_bulto,
            "costo_neto_centavos": costo,
            "iva_bp": iva_bp,
            "flete_bp": flete
        }]
    });
    let (st, val) = world
        .post_json("/admin/compras/facturas", &cookie, payload.clone())
        .await;
    assert_eq!(st, StatusCode::CREATED, "confirmar factura falló: {val}");
    world.factura_compra_id = val["factura_id"].as_i64();
    world.compra_idempotency_key = Some(key);
    world.compra_last_payload = Some(payload);
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "el stock del producto aumenta a {int} Mili-unidad con última compra actualizada")]
async fn then_stock_aumenta_con_ultima_compra(world: &mut ErpWorld, stock_esperado: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let (stock, ultima_compra_ts): (i64, Option<i64>) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili, ultima_compra_ts FROM productos WHERE id = ?1",
                [prod_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("leer stock y ultima_compra_ts");
    assert_eq!(stock, stock_esperado);
    assert!(ultima_compra_ts.is_some(), "ultima_compra_ts debe estar actualizada");
}

#[then(expr = "la factura queda con total {int} centavos sin flete")]
fn then_factura_total_sin_flete(world: &mut ErpWorld, total_esperado: i64) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["total_centavos"], total_esperado);
}

#[then(expr = "el saldo pendiente de la factura queda en {int} centavos")]
fn then_factura_saldo_pendiente(world: &mut ErpWorld, saldo_esperado: i64) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["saldo_pendiente_centavos"], saldo_esperado);
}

#[given("una factura de compra ya confirmada mediante un idempotency_key determinado")]
async fn given_factura_ya_confirmada(world: &mut ErpWorld) {
    crear_factura_con_saldo(world, 50_000, "0001-00000200").await;
}

#[when("se reintenta confirmar la misma factura de compra con idéntico idempotency_key")]
async fn when_reintenta_misma_factura(world: &mut ErpWorld) {
    let payload = world
        .compra_last_payload
        .clone()
        .expect("compra_last_payload");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json("/admin/compras/facturas", &cookie, payload)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el sistema devuelve la factura original sin duplicar el comprobante ni sumar stock")]
async fn then_devuelve_factura_original_sin_duplicar(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["reused"], true);
    assert_eq!(val["factura_id"].as_i64(), world.factura_compra_id);

    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM facturas_compra", [], |r| r.get(0))?))
        .await
        .expect("contar facturas");
    assert_eq!(count, 1);

    let prod_id = world.producto_id.expect("producto_id");
    let stock: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("leer stock");
    // Inicial 1000 + 1 unidad (1000 mili) = 2000
    assert_eq!(stock, 2000);
}

#[when("el administrador intenta confirmar otra factura de compra reutilizando el mismo idempotency_key")]
async fn when_intenta_otra_factura_mismo_key(world: &mut ErpWorld) {
    let mut payload = world
        .compra_last_payload
        .clone()
        .expect("compra_last_payload");
    payload["nro_comp"] = json!("0001-00000201");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json("/admin/compras/facturas", &cookie, payload)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la carga de factura es rechazada por conflicto de idempotencia")]
fn then_carga_rechazada_idempotencia(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[given(expr = "una factura de compra activa tipo {string} número {string} para un proveedor")]
async fn given_factura_activa_tipo_nro(world: &mut ErpWorld, tipo: String, nro: String) {
    let prod_id = ensure_producto_compra(world).await;
    let prov_id = ensure_proveedor(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/compras/facturas",
            &cookie,
            json!({
                "idempotency_key": format!("fc-dup-{tipo}-{nro}"),
                "proveedor_id": prov_id,
                "tipo_comp": tipo,
                "nro_comp": nro,
                "ganancia_encabezado_bp": 2000,
                "percepciones_centavos": 0,
                "items": [{
                    "producto_id": prod_id,
                    "cantidad_bultos": 1,
                    "unidades_por_bulto": 1,
                    "costo_neto_centavos": 10_000,
                    "iva_bp": 0,
                    "flete_bp": 0
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "crear factura activa falló: {val}");
    world.factura_compra_id = val["factura_id"].as_i64();
}

#[when(expr = "intenta cargar otra factura {string} {string} del mismo proveedor con nuevo idempotency_key")]
async fn when_intenta_cargar_comprobante_duplicado(
    world: &mut ErpWorld,
    tipo: String,
    nro: String,
) {
    let prod_id = ensure_producto_compra(world).await;
    let prov_id = ensure_proveedor(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/compras/facturas",
            &cookie,
            json!({
                "idempotency_key": "fc-dup-nuevo-key",
                "proveedor_id": prov_id,
                "tipo_comp": tipo,
                "nro_comp": nro,
                "ganancia_encabezado_bp": 2000,
                "percepciones_centavos": 0,
                "items": [{
                    "producto_id": prod_id,
                    "cantidad_bultos": 1,
                    "unidades_por_bulto": 1,
                    "costo_neto_centavos": 10_000,
                    "iva_bp": 0,
                    "flete_bp": 0
                }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la carga de factura es rechazada por comprobante duplicado para el proveedor")]
fn then_carga_rechazada_comprobante_duplicado(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

// ============================================================================
// Compras y precios: Rule 3 (Anulación integral y bloqueos)
// ============================================================================

#[given(expr = "un producto con costo previo {int} centavos, precio previo {int} centavos, stock {int} Mili-unidad")]
async fn given_producto_con_snapshots_previos(
    world: &mut ErpWorld,
    costo: i64,
    precio: i64,
    stock: i64,
) {
    crear_producto_compra(world, stock, costo, Some(4000), precio).await;
}

#[given(expr = "una factura confirmada que elevó stock a {int} Mili-unidad, costo {int}, precio {int} centavos")]
async fn given_factura_que_elevo_stock_y_precios(
    world: &mut ErpWorld,
    stock_deseado: i64,
    costo: i64,
    precio_esperado: i64,
) {
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let stock_actual: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("leer stock actual");
    let bultos = (stock_deseado - stock_actual) / 1000;
    assert!(bultos > 0, "bultos debe ser positivo");

    let prov_id = ensure_proveedor(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/compras/facturas",
            &cookie,
            json!({
                "idempotency_key": "fc-anulable-1",
                "proveedor_id": prov_id,
                "tipo_comp": "A",
                "nro_comp": "0001-00000300",
                "ganancia_encabezado_bp": 4000,
                "percepciones_centavos": 0,
                "items": [{
                    "producto_id": prod_id,
                    "cantidad_bultos": bultos,
                    "unidades_por_bulto": 1,
                    "costo_neto_centavos": costo,
                    "iva_bp": 0,
                    "flete_bp": 0
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "crear factura anulable falló: {val}");
    assert_eq!(val["items"][0]["precio_final_centavos"], precio_esperado);
    world.factura_compra_id = val["factura_id"].as_i64();
    world.stock_antes = Some(stock_deseado);
}

#[when("el administrador anula integralmente la factura de compra sin ventas posteriores ni pagos imputados")]
async fn when_admin_anula_factura(world: &mut ErpWorld) {
    let fid = world.factura_compra_id.expect("factura_compra_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            &format!("/admin/compras/facturas/{fid}/anular"),
            &cookie,
            json!({ "motivo": "Error de carga" }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la factura pasa a estado anulada con saldo pendiente cero")]
fn then_factura_anulada_saldo_cero(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado"], "ANULADA");
    assert_eq!(val["saldo_pendiente_centavos"], 0);
}

#[then(expr = "el stock del producto regresa a {int} Mili-unidad con asiento compensatorio")]
async fn then_stock_regresa_con_asiento(world: &mut ErpWorld, stock_esperado: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let (stock, movs_anul): (i64, i64) = db
        .reader()
        .query(move |conn| {
            let s: i64 = conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?;
            let m: i64 = conn.query_row(
                "SELECT COUNT(*) FROM stock_movimientos WHERE producto_id = ?1 AND motivo = 'ANULACION_FACTURA_COMPRA'",
                [prod_id],
                |r| r.get(0),
            )?;
            Ok((s, m))
        })
        .await
        .expect("leer stock y asiento compensatorio");
    assert_eq!(stock, stock_esperado);
    assert_eq!(movs_anul, 1);
}

#[then(expr = "el costo neto del producto se restaura a {int} centavos")]
async fn then_costo_restaurado(world: &mut ErpWorld, costo_esperado: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let costo: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT costo_neto_centavos FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("leer costo_neto_centavos");
    assert_eq!(costo, costo_esperado);
}

#[then(expr = "el precio de venta del producto se restaura a {int} centavos")]
async fn then_precio_restaurado(world: &mut ErpWorld, precio_esperado: i64) {
    then_precio_venta_actualizado(world, precio_esperado).await;
}

#[given(expr = "una factura de compra tipo {string} número {string} ya anulada para un proveedor")]
async fn given_factura_ya_anulada(world: &mut ErpWorld, tipo: String, nro: String) {
    given_factura_activa_tipo_nro(world, tipo, nro).await;
    let fid = world.factura_compra_id.expect("factura_compra_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            &format!("/admin/compras/facturas/{fid}/anular"),
            &cookie,
            json!({ "motivo": "Anulación previa" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "anular factura falló: {val}");
}

#[when(expr = "el administrador intenta cargar nuevamente la factura tipo {string} número {string} para ese proveedor")]
async fn when_intenta_recargar_factura_anulada(
    world: &mut ErpWorld,
    tipo: String,
    nro: String,
) {
    when_intenta_cargar_comprobante_duplicado(world, tipo, nro).await;
}

#[given(expr = "una factura de compra activa para la cual {string}")]
async fn given_factura_con_condicion_impediente(world: &mut ErpWorld, condicion: String) {
    let fid = crear_factura_con_saldo(world, 50_000, "0001-00000400").await;
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");

    let db = world.db.as_ref().expect("db");
    let (stock_actual, precio_actual): (i64, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili, precio_venta_centavos FROM productos WHERE id = ?1",
                [prod_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("leer stock_mili y precio_venta_centavos");
    world.stock_antes = Some(stock_actual);

    if condicion.contains("venta posterior") {
        let (st_t, val_t) = world
            .post_json(
                "/caja/turnos/abrir",
                &cookie,
                json!({ "fondo_inicial_centavos": 10_000 }),
            )
            .await;
        assert_eq!(st_t, StatusCode::CREATED, "abrir turno falló: {val_t}");
        let (st_v, val_v) = world
            .post_json(
                "/caja/ventas",
                &cookie,
                json!({
                    "idempotency_key": "venta-posterior-bloqueo-1",
                    "descuento_bp": 0,
                    "items": [{ "producto_id": prod_id, "cantidad_mili": 1000 }],
                    "pagos": [{ "medio": "EFECTIVO", "monto_centavos": precio_actual }]
                }),
            )
            .await;
        assert_eq!(st_v, StatusCode::CREATED, "registrar venta falló: {val_v}");
        let stock_post_venta: i64 = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT stock_mili FROM productos WHERE id = ?1",
                    [prod_id],
                    |r| r.get(0),
                )?)
            })
            .await
            .expect("leer stock post venta");
        world.stock_antes = Some(stock_post_venta);
    } else if condicion.contains("pago parcial") {
        let (st_p, val_p) = world
            .post_json(
                "/admin/proveedores/pagos",
                &cookie,
                json!({
                    "idempotency_key": "pago-parcial-bloqueo-1",
                    "factura_id": fid,
                    "monto_centavos": 10_000,
                    "medio": "TRANSFERENCIA",
                    "descontar_de_caja": false
                }),
            )
            .await;
        assert_eq!(st_p, StatusCode::CREATED, "registrar pago parcial falló: {val_p}");
    } else {
        panic!("condición impediente no reconocida: {condicion}");
    }
}

#[when("el administrador intenta anular la factura de compra")]
async fn when_admin_intenta_anular_factura(world: &mut ErpWorld) {
    when_admin_anula_factura(world).await;
}

#[then("la anulación de la factura es rechazada manteniendo el stock intacto")]
async fn then_anulacion_rechazada_stock_intacto(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let stock: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("leer stock");
    assert_eq!(Some(stock), world.stock_antes);
}

// ============================================================================
// Proveedores y comparador: Rule 1 (RBAC exclusivo ADMIN)
// ============================================================================

#[when("intenta operar en el área administrativa de compras")]
async fn when_intenta_operar_compras(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world.get_json("/admin/compras", &cookie).await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el acceso al módulo de compras es denegado")]
fn then_acceso_compras_denegado(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN));
}

// ============================================================================
// Proveedores y comparador: Rule 2 (Pagos idempotentes e impacto en Caja)
// ============================================================================

#[given(expr = "una factura de compra activa con saldo pendiente de {int} centavos")]
async fn given_factura_activa_con_saldo(world: &mut ErpWorld, saldo_centavos: i64) {
    crear_factura_con_saldo(world, saldo_centavos, "0001-00000500").await;
}

#[when(expr = "el administrador registra un pago de {int} centavos por transferencia sin descontar de Caja")]
async fn when_admin_registra_pago_transferencia_sin_caja(world: &mut ErpWorld, monto: i64) {
    let fid = world.factura_compra_id.expect("factura_compra_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = json!({
        "idempotency_key": "pago-prov-transf-1",
        "factura_id": fid,
        "monto_centavos": monto,
        "medio": "TRANSFERENCIA",
        "descontar_de_caja": false
    });
    let (st, val) = world
        .post_json("/admin/proveedores/pagos", &cookie, payload.clone())
        .await;
    assert_eq!(st, StatusCode::CREATED, "registrar pago falló: {val}");
    world.pago_proveedor_last_payload = Some(payload);
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "el saldo pendiente de la factura disminuye a {int} centavos sin generar movimientos de caja")]
async fn then_saldo_disminuye_sin_caja(world: &mut ErpWorld, saldo_esperado: i64) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["saldo_pendiente_restante_centavos"], saldo_esperado);
    assert!(val["caja_movimiento_id"].is_null());

    let db = world.db.as_ref().expect("db");
    let movs_caja: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM caja_movimientos", [], |r| r.get(0))?))
        .await
        .expect("contar caja_movimientos");
    assert_eq!(movs_caja, 0);
}

#[when(expr = "el administrador registra un pago en efectivo de {int} centavos descontando del Turno de Caja")]
async fn when_admin_registra_pago_efectivo_con_caja(world: &mut ErpWorld, monto: i64) {
    let fid = world.factura_compra_id.expect("factura_compra_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = json!({
        "idempotency_key": "pago-prov-ef-1",
        "factura_id": fid,
        "monto_centavos": monto,
        "medio": "EFECTIVO",
        "descontar_de_caja": true
    });
    let (st, val) = world
        .post_json("/admin/proveedores/pagos", &cookie, payload.clone())
        .await;
    assert_eq!(st, StatusCode::CREATED, "registrar pago en efectivo falló: {val}");
    world.pago_proveedor_last_payload = Some(payload);
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "el saldo pendiente de la factura disminuye a {int} centavos")]
fn then_saldo_disminuye(world: &mut ErpWorld, saldo_esperado: i64) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["saldo_pendiente_restante_centavos"], saldo_esperado);
}

#[then(expr = "queda asentado un retiro de efectivo por {int} centavos en el Turno de Caja")]
async fn then_queda_retiro_en_turno_caja(world: &mut ErpWorld, monto_esperado: i64) {
    let val = world.last_json.as_ref().expect("last_json");
    let mov_id = val["caja_movimiento_id"]
        .as_i64()
        .expect("caja_movimiento_id presente");
    let db = world.db.as_ref().expect("db");
    let (tipo, monto): (String, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT tipo, monto_centavos FROM caja_movimientos WHERE id = ?1",
                [mov_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("leer caja_movimiento");
    assert_eq!(tipo, "RETIRO");
    assert_eq!(monto, monto_esperado);
}

#[when(expr = "el administrador intenta registrar un pago de {int} centavos sobre esa factura")]
async fn when_admin_intenta_pago_excedido(world: &mut ErpWorld, monto: i64) {
    let fid = world.factura_compra_id.expect("factura_compra_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/proveedores/pagos",
            &cookie,
            json!({
                "idempotency_key": "pago-prov-excedido-1",
                "factura_id": fid,
                "monto_centavos": monto,
                "medio": "TRANSFERENCIA",
                "descontar_de_caja": false
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el pago al proveedor es rechazado por superar el saldo pendiente")]
fn then_pago_rechazado_supera_saldo(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

#[given("el administrador no posee un Turno de Caja abierto")]
fn given_admin_sin_turno_abierto(_world: &mut ErpWorld) {
    // En un núcleo limpio no existe Turno de Caja abierto.
}

#[when("el administrador intenta registrar un pago en efectivo descontando del Turno de Caja")]
async fn when_admin_intenta_pago_efectivo_sin_turno(world: &mut ErpWorld) {
    let fid = world.factura_compra_id.expect("factura_compra_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/proveedores/pagos",
            &cookie,
            json!({
                "idempotency_key": "pago-prov-sin-turno-1",
                "factura_id": fid,
                "monto_centavos": 10_000,
                "medio": "EFECTIVO",
                "descontar_de_caja": true
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el pago al proveedor es rechazado por ausencia de turno abierto")]
fn then_pago_rechazado_sin_turno(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[given(expr = "un pago a proveedor de {int} centavos ya confirmado con un idempotency_key determinado")]
async fn given_pago_proveedor_ya_confirmado(world: &mut ErpWorld, monto: i64) {
    let fid = crear_factura_con_saldo(world, 100_000, "0001-00000600").await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let payload = json!({
        "idempotency_key": "pago-prov-idem-1",
        "factura_id": fid,
        "monto_centavos": monto,
        "medio": "TRANSFERENCIA",
        "descontar_de_caja": false
    });
    let (st, val) = world
        .post_json("/admin/proveedores/pagos", &cookie, payload.clone())
        .await;
    assert_eq!(st, StatusCode::CREATED, "confirmar pago previo falló: {val}");
    world.pago_proveedor_last_payload = Some(payload);
}

#[when("el administrador reintenta el mismo pago a proveedor con idéntico idempotency_key")]
async fn when_admin_reintenta_pago_proveedor(world: &mut ErpWorld) {
    let payload = world
        .pago_proveedor_last_payload
        .clone()
        .expect("pago_proveedor_last_payload");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json("/admin/proveedores/pagos", &cookie, payload)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el sistema devuelve el pago original sin volver a descontar el saldo pendiente")]
async fn then_devuelve_pago_original_sin_duplicar(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["reused"], true);
    assert_eq!(val["saldo_pendiente_restante_centavos"], 60_000);

    let fid = world.factura_compra_id.expect("factura_compra_id");
    let db = world.db.as_ref().expect("db");
    let pagos_count: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM proveedor_pagos WHERE factura_id = ?1",
                [fid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("contar pagos_proveedores");
    assert_eq!(pagos_count, 1);
}

// ============================================================================
// Proveedores y comparador: Rule 3 (Comparador por Costo Aterrizado)
// ============================================================================

async fn registrar_compra_comparador(
    world: &mut ErpWorld,
    razon_social: &str,
    cuit: &str,
    nro_comp: &str,
    costo_neto: i64,
    flete_bp: i64,
    iva_bp: i64,
) -> i64 {
    let prod_id = ensure_producto_compra(world).await;
    let prov_id = crear_proveedor_api(world, razon_social, Some(cuit)).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/compras/facturas",
            &cookie,
            json!({
                "idempotency_key": format!("fc-comp-{nro_comp}"),
                "proveedor_id": prov_id,
                "tipo_comp": "A",
                "nro_comp": nro_comp,
                "ganancia_encabezado_bp": 2000,
                "percepciones_centavos": 0,
                "items": [{
                    "producto_id": prod_id,
                    "cantidad_bultos": 1,
                    "unidades_por_bulto": 1,
                    "costo_neto_centavos": costo_neto,
                    "iva_bp": iva_bp,
                    "flete_bp": flete_bp
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "compra comparador falló: {val}");
    prov_id
}

#[given(expr = "compra al proveedor Alfa: costo neto {int}, flete {int} Basis Points, IVA {int} Basis Points")]
async fn given_compra_proveedor_alfa(
    world: &mut ErpWorld,
    costo_neto: i64,
    flete_bp: i64,
    iva_bp: i64,
) {
    let id = registrar_compra_comparador(
        world,
        "Proveedor Alfa",
        "30-71000001-1",
        "0001-00000701",
        costo_neto,
        flete_bp,
        iva_bp,
    )
    .await;
    world.proveedor_alfa_id = Some(id);
}

#[given(expr = "compra al proveedor Beta: costo neto {int}, flete {int} Basis Points, IVA {int} Basis Points")]
async fn given_compra_proveedor_beta(
    world: &mut ErpWorld,
    costo_neto: i64,
    flete_bp: i64,
    iva_bp: i64,
) {
    let id = registrar_compra_comparador(
        world,
        "Proveedor Beta",
        "30-72000002-2",
        "0001-00000702",
        costo_neto,
        flete_bp,
        iva_bp,
    )
    .await;
    world.proveedor_beta_id = Some(id);
}

#[when("el administrador consulta el comparador de proveedores del producto")]
async fn when_admin_consulta_comparador(world: &mut ErpWorld) {
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .get_json(&format!("/admin/productos/{prod_id}/comparador"), &cookie)
        .await;
    assert_eq!(st, StatusCode::OK, "comparador falló: {val}");
    world.last_http_status = Some(st);
    world.comparador_items = Some(val);
}

#[then(expr = "el comparador prioriza a Beta con Costo Aterrizado {int} sobre Alfa con {int} centavos")]
fn then_comparador_prioriza_beta_sobre_alfa(
    world: &mut ErpWorld,
    costo_beta: i64,
    costo_alfa: i64,
) {
    let items = world
        .comparador_items
        .as_ref()
        .expect("comparador_items")
        .as_array()
        .expect("array de comparador");
    assert!(items.len() >= 2, "deben existir al menos 2 proveedores en el comparador");
    assert_eq!(items[0]["razon_social"], "Proveedor Beta");
    assert_eq!(items[0]["costo_aterrizado_centavos"], costo_beta);
    assert_eq!(items[1]["razon_social"], "Proveedor Alfa");
    assert_eq!(items[1]["costo_aterrizado_centavos"], costo_alfa);
}

// ============================================================================
// admin-proveedores-contacto-y-asignacion-hid (nuevos escenarios)
// ============================================================================

async fn crear_producto_con_codigo_prov(
    world: &mut ErpWorld,
    nombre: &str,
    codigo: &str,
    tipo: &str,
    activo: bool,
) -> i64 {
    let db = world.ensure_db(5000).clone();
    let nombre_owned = nombre.to_string();
    let nombre_norm = erp_mini::domain::catalogo::normalizar_texto_busqueda(nombre);
    let codigo_owned = codigo.to_string();
    let tipo_owned = tipo.to_string();
    let activo_i64 = if activo { 1i64 } else { 0i64 };
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES (?1, ?2, 'UN', 0, 10000, 1000, 5000, 2000, 8000, ?3, 1000)",
                params![nombre_owned, nombre_norm, activo_i64],
            )?;
            let pid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, ?3)",
                params![pid, codigo_owned, tipo_owned],
            )?;
            Ok(pid)
        })
        .await
        .expect("crear producto con código");
    world
        .catalogo_productos_por_nombre
        .insert(nombre.to_string(), pid);
    world.producto_id = Some(pid);
    pid
}

#[when(expr = "el administrador crea el proveedor {string} con contacto completo")]
async fn when_admin_crea_proveedor_contacto_completo(world: &mut ErpWorld, razon_social: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/proveedores",
            &cookie,
            json!({
                "razon_social": razon_social,
                "cuit": "30-71234567-8",
                "telefono": "11-5555-1234",
                "email": "ventas@nandu.com.ar",
                "direccion": "Av. Corrientes 1234",
                "contacto_nombre": "María Pérez",
                "notas": "Entrega martes y jueves"
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.proveedor_id = val["id"].as_i64();
    world.last_json = Some(val);
}

#[then("el proveedor queda registrado con sus datos de contacto en la nómina")]
async fn then_proveedor_con_contacto_en_nomina(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["razon_social"], "Distribuidora Ñandú SA");
    assert_eq!(val["email"], "ventas@nandu.com.ar");
    assert_eq!(val["direccion"], "Av. Corrientes 1234");
    assert_eq!(val["contacto_nombre"], "María Pérez");
    assert_eq!(val["notas"], "Entrega martes y jueves");

    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, list) = world.get_json_accept("/admin/proveedores", &cookie).await;
    assert_eq!(st, StatusCode::OK);
    let arr = list.as_array().expect("lista proveedores");
    assert!(arr.iter().any(|p| p["id"] == val["id"] && p["email"] == "ventas@nandu.com.ar"));
}

#[given(expr = "un proveedor existente {string} con CUIT {string}")]
async fn given_proveedor_existente_con_cuit(
    world: &mut ErpWorld,
    razon_social: String,
    cuit: String,
) {
    crear_proveedor_api(world, &razon_social, Some(&cuit)).await;
}

#[when("el administrador edita sus datos de contacto del proveedor existente")]
async fn when_admin_edita_contacto_proveedor(world: &mut ErpWorld) {
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .put_json(
            &format!("/admin/proveedores/{prov_id}"),
            &cookie,
            json!({
                "razon_social": "Distribuidora Ñandú SA",
                "cuit": "30-71234567-8",
                "telefono": "11-6666-9999",
                "email": "compras@nandu.com.ar",
                "direccion": "Av. Santa Fe 500",
                "contacto_nombre": "José Gómez",
                "notas": "Horario 9 a 17"
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("los datos de contacto actualizados persisten sin alterar el CUIT")]
async fn then_contacto_actualizado_persiste(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["cuit"], "30-71234567-8");
    assert_eq!(val["email"], "compras@nandu.com.ar");
    assert_eq!(val["direccion"], "Av. Santa Fe 500");
    assert_eq!(val["contacto_nombre"], "José Gómez");
    assert_eq!(val["notas"], "Horario 9 a 17");
}

#[when(expr = "el administrador intenta crear otro proveedor con CUIT {string}")]
async fn when_admin_intenta_cuit_duplicado(world: &mut ErpWorld, cuit: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/proveedores",
            &cookie,
            json!({
                "razon_social": "Duplicado SA",
                "cuit": cuit
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la operación de proveedor es rechazada por CUIT duplicado")]
fn then_rechazo_cuit_duplicado(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[when(expr = "el administrador intenta crear un proveedor con email inválido {string}")]
async fn when_admin_intenta_email_invalido(world: &mut ErpWorld, email: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/proveedores",
            &cookie,
            json!({
                "razon_social": "Email Malo SA",
                "email": email
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la operación de proveedor es rechazada por formato de email inválido")]
fn then_rechazo_email_invalido(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

#[when(expr = "el administrador busca proveedores por el término {string}")]
async fn when_admin_busca_proveedores(world: &mut ErpWorld, termino: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let mut encoded = String::with_capacity(termino.len() * 3);
    for b in termino.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            encoded.push(b as char);
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    let (st, val) = world
        .get_json_accept(&format!("/admin/proveedores?q={encoded}"), &cookie)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "la búsqueda devuelve el proveedor {string}")]
fn then_busqueda_devuelve_proveedor(world: &mut ErpWorld, razon_social: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let arr = world
        .last_json
        .as_ref()
        .expect("last_json")
        .as_array()
        .expect("array de proveedores");
    assert!(
        arr.iter().any(|p| p["razon_social"].as_str() == Some(razon_social.as_str())),
        "no se encontró '{razon_social}' en {arr:?}"
    );
}

#[when("el operador de caja intenta crear un proveedor")]
async fn when_caja_intenta_crear_proveedor(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/admin/proveedores",
            &cookie,
            json!({ "razon_social": "Intento Caja" }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la solicitud de proveedor es rechazada por falta de permisos")]
fn then_solicitud_proveedor_403(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN));
}

#[then("el operador de caja tampoco puede editar proveedores ni asignar códigos")]
async fn then_caja_no_puede_editar_ni_asignar(world: &mut ErpWorld) {
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st_put, _) = world
        .put_json(
            &format!("/admin/proveedores/{prov_id}"),
            &cookie,
            json!({ "razon_social": "Editado por Caja" }),
        )
        .await;
    assert_eq!(st_put, StatusCode::FORBIDDEN);

    let (st_post, _) = world
        .post_json(
            &format!("/admin/proveedores/{prov_id}/productos/asignar-codigo"),
            &cookie,
            json!({ "codigo": "CAB-25" }),
        )
        .await;
    assert_eq!(st_post, StatusCode::FORBIDDEN);
}

#[given(expr = "un producto activo {string} con código SKU {string}")]
async fn given_producto_activo_sku(world: &mut ErpWorld, nombre: String, codigo: String) {
    crear_producto_con_codigo_prov(world, &nombre, &codigo, "SKU", true).await;
}

#[given(expr = "un producto activo {string} con código EAN-13 {string}")]
async fn given_producto_activo_ean13(world: &mut ErpWorld, nombre: String, codigo: String) {
    crear_producto_con_codigo_prov(world, &nombre, &codigo, "EAN13", true).await;
}

#[when("el administrador escanea en cadena los códigos del lote para el proveedor seleccionado")]
async fn when_admin_escanea_lote(world: &mut ErpWorld) {
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    for codigo in ["CAB-25", "7790000000111"] {
        let (st, val) = world
            .post_json(
                &format!("/admin/proveedores/{prov_id}/productos/asignar-codigo"),
                &cookie,
                json!({ "codigo": codigo }),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "falló escaneo {codigo}: {val}");
        assert_eq!(val["ya_asignado"], false);
    }
}

#[then("ambos productos quedan asignados al proveedor sin duplicados")]
async fn then_ambos_productos_asignados(world: &mut ErpWorld) {
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .get_json_accept(&format!("/admin/proveedores/{prov_id}/productos"), &cookie)
        .await;
    assert_eq!(st, StatusCode::OK);
    let arr = val.as_array().expect("lista asignados");
    assert_eq!(arr.len(), 2);
}

#[given(expr = "un producto activo {string} asignado al proveedor seleccionado")]
async fn given_producto_activo_asignado(world: &mut ErpWorld, nombre: String) {
    let pid = crear_producto_con_codigo_prov(world, &nombre, "CAB-25", "SKU", true).await;
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, _) = world
        .post_json(
            &format!("/admin/proveedores/{prov_id}/productos/asignar-codigo"),
            &cookie,
            json!({ "codigo": "CAB-25" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    world.producto_id = Some(pid);
}

#[when(expr = "el administrador desvincula el producto {string} del proveedor")]
async fn when_admin_desvincula_producto(world: &mut ErpWorld, nombre: String) {
    use axum::body::Body;
    use axum::http::header::COOKIE;
    use axum::http::{Method, Request};
    use tower::ServiceExt;

    let prov_id = world.proveedor_id.expect("proveedor_id");
    let prod_id = *world
        .catalogo_productos_por_nombre
        .get(&nombre)
        .expect("producto en mapa");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/admin/proveedores/{prov_id}/productos/{prod_id}"))
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("delete request"),
        )
        .await
        .expect("delete response");
    world.last_http_status = Some(resp.status());
}

#[then("el producto deja de figurar asignado al proveedor")]
async fn then_producto_desvinculado(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .get_json_accept(&format!("/admin/proveedores/{prov_id}/productos"), &cookie)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(val.as_array().expect("lista").is_empty());
}

#[given(expr = "un producto activo {string} con código EAN-13 {string} ya asignado al proveedor")]
async fn given_producto_ya_asignado(world: &mut ErpWorld, nombre: String, codigo: String) {
    crear_producto_con_codigo_prov(world, &nombre, &codigo, "EAN13", true).await;
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, _) = world
        .post_json(
            &format!("/admin/proveedores/{prov_id}/productos/asignar-codigo"),
            &cookie,
            json!({ "codigo": codigo }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
}

#[when(expr = "el administrador escanea nuevamente el código {string} para el proveedor seleccionado")]
async fn when_admin_reescanea_codigo(world: &mut ErpWorld, codigo: String) {
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            &format!("/admin/proveedores/{prov_id}/productos/asignar-codigo"),
            &cookie,
            json!({ "codigo": codigo }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la respuesta informa que el producto ya estaba asignado sin duplicar el vínculo")]
async fn then_respuesta_ya_asignado_sin_duplicar(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["ya_asignado"], true);

    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, list) = world
        .get_json_accept(&format!("/admin/proveedores/{prov_id}/productos"), &cookie)
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list.as_array().expect("lista").len(), 1);
}

#[given(expr = "un producto inactivo {string} con código SKU {string}")]
async fn given_producto_inactivo_sku(world: &mut ErpWorld, nombre: String, codigo: String) {
    crear_producto_con_codigo_prov(world, &nombre, &codigo, "SKU", false).await;
}

#[when(expr = "el administrador escanea el código inexistente {string} para el proveedor seleccionado")]
async fn when_admin_escanea_inexistente(world: &mut ErpWorld, codigo: String) {
    let prov_id = world.proveedor_id.expect("proveedor_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st_old, _) = world
        .post_json(
            &format!("/admin/proveedores/{prov_id}/productos/asignar-codigo"),
            &cookie,
            json!({ "codigo": "OLD-99" }),
        )
        .await;
    assert_eq!(st_old, StatusCode::NOT_FOUND);

    let (st, val) = world
        .post_json(
            &format!("/admin/proveedores/{prov_id}/productos/asignar-codigo"),
            &cookie,
            json!({ "codigo": codigo }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la asignación es rechazada por código no disponible")]
fn then_asignacion_rechazada_404(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::NOT_FOUND));
}

#[given(expr = "un segundo proveedor activo {string}")]
async fn given_segundo_proveedor_activo(world: &mut ErpWorld, razon_social: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            "/admin/proveedores",
            &cookie,
            json!({ "razon_social": razon_social }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "crear segundo proveedor falló: {val}");
    world.proveedor_beta_id = val["id"].as_i64();
}

#[when(expr = "el administrador escanea el código {string} para ambos proveedores")]
async fn when_admin_escanea_para_ambos(world: &mut ErpWorld, codigo: String) {
    let p1 = world.proveedor_id.expect("proveedor_id");
    let p2 = world.proveedor_beta_id.expect("proveedor_beta_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    for pid in [p1, p2] {
        let (st, val) = world
            .post_json(
                &format!("/admin/proveedores/{pid}/productos/asignar-codigo"),
                &cookie,
                json!({ "codigo": codigo }),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "falló asignación para proveedor {pid}: {val}");
    }
}

#[then("el producto queda vinculado simultáneamente a los dos proveedores")]
async fn then_producto_vinculado_a_ambos(world: &mut ErpWorld) {
    let p1 = world.proveedor_id.expect("proveedor_id");
    let p2 = world.proveedor_beta_id.expect("proveedor_beta_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    for pid in [p1, p2] {
        let (st, list) = world
            .get_json_accept(&format!("/admin/proveedores/{pid}/productos"), &cookie)
            .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(list.as_array().expect("lista").len(), 1);
    }
}
