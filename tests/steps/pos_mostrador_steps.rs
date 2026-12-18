use axum::http::StatusCode;
use cucumber::{given, then, when};
use serde_json::json;

use crate::steps::ErpWorld;

#[then("la vista expone la tabla de carrito editable con precio unitario de solo lectura")]
fn then_vista_expone_tabla_carrito(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"class="pos-cart-table""#));
    assert!(html.contains(r#"id="pos-carrito-tbody""#));
    assert!(html.contains(r#"<th scope="col">Cantidad</th>"#));
    assert!(html.contains(r#"<th scope="col" class="num">Precio Unit.</th>"#));
}

#[then("la vista expone los medios de pago activos como opciones radio visibles con su costo")]
fn then_vista_expone_radios_medios_pago(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"class="pos-medios-fieldset""#));
    assert!(html.contains(r#"name="pos_medio_pago""#));
    assert!(html.contains(r#"type="radio""#));
    assert!(html.contains("data-recargo-bp="));
    assert!(html.contains("data-costo-fijo-centavos="));
}

#[then("la acción de confirmar cobro F4 permanece habilitada")]
fn then_cobro_f4_habilitado(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"data-turno-estado="ABIERTO""#));
    let idx = html
        .find(r#"id="pos-cobrar-directo-btn""#)
        .expect("botón pos-cobrar-directo-btn");
    let tag_end = html[idx..].find('>').expect("cierre tag");
    let btn_tag = &html[idx..idx + tag_end];
    assert!(btn_tag.contains("data-shortcut-f4"));
    assert!(
        !btn_tag.contains("disabled"),
        "El botón F4 no debe estar disabled cuando hay turno abierto: {btn_tag}"
    );
}

#[then("la acción de Enviar a Cola F6 permanece como alternativa secundaria")]
fn then_enviar_cola_f6_secundaria(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let idx = html
        .find(r#"id="pos-submit-btn""#)
        .expect("botón pos-submit-btn");
    let tag_start = html[..idx].rfind('<').unwrap_or(idx);
    let tag_end = html[idx..].find('>').expect("cierre tag");
    let btn_tag = &html[tag_start..idx + tag_end];
    assert!(btn_tag.contains("btn-secondary"));
    assert!(btn_tag.contains("data-shortcut-f6"));
}

#[then("la vista incluye diálogos modales nativos de turno y movimientos dentro del POS")]
fn then_vista_incluye_dialogos_pos(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"<dialog id="modal-pos-turno""#));
    assert!(html.contains(r#"<dialog id="modal-pos-movimiento""#));
    assert!(html.contains(r#"hx-post="/caja/turnos/cerrar""#));
    assert!(html.contains(r#"hx-post="/caja/turnos/movimientos""#));
}

async fn insertar_producto_precio(world: &mut ErpWorld, precio_centavos: i64) -> i64 {
    let db = world.db.as_ref().expect("db");
    let pid: i64 = db
        .writer()
        .execute(move |conn| {
            let suffix = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(1);
            let nombre = format!("Prod POS {suffix}");
            let norm = format!("prod pos {suffix}");
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES (?1, ?2, 'UN', 0, 5000, 0, 1000, 0, ?3, 1, 1700000000)",
                rusqlite::params![nombre, norm, precio_centavos],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("insert producto pos");
    world.producto_id = Some(pid);
    pid
}

#[given("un producto activo con precio de venta cero")]
async fn given_producto_precio_cero(world: &mut ErpWorld) {
    insertar_producto_precio(world, 0).await;
}

#[given(expr = "un producto activo con precio de venta de {string} centavos")]
async fn given_producto_precio_str(world: &mut ErpWorld, precio_str: String) {
    let precio: i64 = precio_str.trim().parse().expect("precio centavos");
    insertar_producto_precio(world, precio).await;
}

#[given(expr = "el producto cuenta con {int} Mili-unidad en stock")]
async fn given_producto_con_stock(world: &mut ErpWorld, stock_mili: i64) {
    let pid = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE productos SET stock_mili = ?1 WHERE id = ?2",
                rusqlite::params![stock_mili, pid],
            )?;
            Ok(())
        })
        .await
        .expect("update stock_mili");
}

#[when("intenta confirmar una venta directa por POST /caja/ventas con ese producto")]
async fn when_venta_directa_prod_cero(world: &mut ErpWorld) {
    let pid = world.producto_id.expect("producto_id");
    let cookie = world
        .caja_cookie
        .clone()
        .or_else(|| world.session_cookie.clone())
        .expect("cookie");
    let body = json!({
        "idempotency_key": "bdd-pos-cero-1",
        "descuento_total_bp": 0,
        "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
        "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 100 }]
    });
    let (status, _val) = world.post_json("/caja/ventas", &cookie, body).await;
    world.last_http_status = Some(status);
}

#[when("intenta confirmar una venta directa con descuento total del 100 por ciento")]
async fn when_venta_directa_descuento_100(world: &mut ErpWorld) {
    let pid = world.producto_id.expect("producto_id");
    let cookie = world
        .caja_cookie
        .clone()
        .or_else(|| world.session_cookie.clone())
        .expect("cookie");
    let body = json!({
        "idempotency_key": "bdd-pos-desc100-1",
        "descuento_total_bp": 10000,
        "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
        "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 100 }]
    });
    let (status, _val) = world.post_json("/caja/ventas", &cookie, body).await;
    world.last_http_status = Some(status);
}

#[then("el sistema rechaza la venta con estado 422 sin alterar stock ni caja")]
async fn then_rechaza_422_sin_alterar(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
    let pid = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let (stock, ventas_cnt): (i64, i64) = db
        .reader()
        .query(move |conn| {
            let s: i64 = conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [pid],
                |r| r.get(0),
            )?;
            let v: i64 = conn.query_row("SELECT COUNT(*) FROM ventas", [], |r| r.get(0))?;
            Ok((s, v))
        })
        .await
        .expect("query stock y ventas");
    assert_eq!(stock, 5000);
    assert_eq!(ventas_cnt, 0);
}

#[when(expr = "confirma una venta directa de {int} Mili-unidad con idempotency_key único en efectivo")]
async fn when_confirma_venta_directa_efectivo(world: &mut ErpWorld, cantidad_mili: i64) {
    let pid = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let precio: i64 = db
        .reader()
        .query(move |conn| {
            conn.query_row(
                "SELECT precio_venta_centavos FROM productos WHERE id = ?1",
                [pid],
                |r| r.get(0),
            )
            .map_err(erp_mini::db::DbError::from)
        })
        .await
        .expect("precio producto");
    let total = (precio * cantidad_mili) / 1000;
    let cookie = world
        .caja_cookie
        .clone()
        .or_else(|| world.session_cookie.clone())
        .expect("cookie");
    let body = json!({
        "idempotency_key": format!("bdd-pos-directa-{pid}-{cantidad_mili}"),
        "descuento_total_bp": 0,
        "items": [{ "producto_id": pid, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }],
        "pagos": [{ "medio": "EFECTIVO", "monto_centavos": total }]
    });
    let (status, val) = world.post_json("/caja/ventas", &cookie, body).await;
    world.last_http_status = Some(status);
    world.venta_id = val["venta_id"].as_i64();
    world.last_json = Some(val);
}

#[then(expr = "la venta queda confirmada por el total exacto de {int} centavos")]
fn then_venta_confirmada_total_exacto(world: &mut ErpWorld, total_esperado: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let json = world.last_json.as_ref().expect("last_json");
    assert_eq!(json["total_centavos"].as_i64(), Some(total_esperado));
}
