use axum::http::StatusCode;
use cucumber::{given, then, when};
use erp_mini::domain::ventas::LEYENDA_DOCUMENTO_INTERNO;
use rusqlite::params;
use serde_json::json;

use super::ErpWorld;

async fn ensure_producto(
    world: &mut ErpWorld,
    permite_fraccion: i64,
    stock_mili: i64,
    precio_centavos: i64,
) -> i64 {
    if let Some(pid) = world.producto_id {
        return pid;
    }
    let db = world.ensure_db(5000).clone();
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Producto Ventas', 'producto ventas', 'UN', ?1, ?2, 1000, 5000, 5000, ?3, 1, 1000)",
                params![permite_fraccion, stock_mili, precio_centavos],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear producto ventas");
    world.producto_id = Some(pid);
    pid
}

async fn ensure_cuenta_transferencia(world: &mut ErpWorld) -> i64 {
    if let Some(cid) = world.cuenta_transferencia_id {
        return cid;
    }
    let db = world.ensure_db(5000).clone();
    let cid = db
        .writer()
        .execute(|conn| {
            conn.execute(
                "INSERT INTO cuentas_transferencia (nombre, alias_o_cbu, activa)
                 VALUES ('Banco Nacion', 'ALIAS.BDD', 1)",
                [],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear cuenta transferencia");
    world.cuenta_transferencia_id = Some(cid);
    cid
}

#[given(expr = "un producto activo con stock inicial de {int} Mili-unidad")]
async fn given_active_product_with_stock(world: &mut ErpWorld, stock_mili: i64) {
    let db = world.ensure_db(5000).clone();
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Taladro BDD', 'taladro bdd', 'UN', 0, ?1, 1000, 5000, 5000, 10000, 1, 1000)",
                [stock_mili],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("insertar producto");
    world.producto_id = Some(pid);
    world.precio_unitario = Some(erp_mini::domain::money::Centavos(10_000));
}

#[given(expr = "el precio unitario del producto es {int} centavos")]
async fn given_product_unit_price(world: &mut ErpWorld, precio_centavos: i64) {
    let pid = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("Database abierta");
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE productos SET precio_venta_centavos = ?1 WHERE id = ?2",
                params![precio_centavos, pid],
            )?;
            Ok(())
        })
        .await
        .expect("actualizar precio producto");
    world.precio_unitario = Some(erp_mini::domain::money::Centavos(precio_centavos));
}

#[when(expr = "confirma una venta de {int} Mili-unidad con idempotency_key único")]
fn when_prepare_sale_with_unique_key(world: &mut ErpWorld, cantidad_mili: i64) {
    world.pending_venta_cantidad_mili = Some(cantidad_mili);
    world.pending_venta_key = Some("bdd-venta-comb-1".to_string());
}

#[when("abona con pagos combinados en efectivo más transferencia verificada")]
async fn when_pay_combined_cash_and_verified_transfer(world: &mut ErpWorld) {
    let prod_id = world.producto_id.expect("producto_id");
    let cantidad_mili = world
        .pending_venta_cantidad_mili
        .expect("pending_venta_cantidad_mili");
    let key = world
        .pending_venta_key
        .clone()
        .expect("pending_venta_key");
    let precio = world.precio_unitario.map(|c| c.0).unwrap_or(10_000);
    let total = (cantidad_mili / 1000) * precio;
    let mitad = total / 2;
    let resto = total - mitad;
    let cuenta_id = ensure_cuenta_transferencia(world).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");

    let payload = json!({
        "idempotency_key": key,
        "descuento_total_bp": 0,
        "items": [{ "producto_id": prod_id, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }],
        "pagos": [
            { "medio": "EFECTIVO", "monto_centavos": mitad },
            {
                "medio": "TRANSFERENCIA",
                "monto_centavos": resto,
                "cuenta_destino_id": cuenta_id,
                "estado_transferencia": "VERIFICADA"
            }
        ]
    });

    let (st, val) = world.post_json("/caja/ventas", &cookie, payload.clone()).await;
    world.expected_venta_total = Some(total);
    world.last_http_status = Some(st);
    world.venta_id = val["venta_id"].as_i64();
    world.last_venta_payload = Some(payload);
    world.last_json = Some(val);
}

#[then("la venta queda confirmada por el total exacto")]
fn then_sale_confirmed_exact_total(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(
        val["total_centavos"],
        world.expected_venta_total.expect("expected_venta_total")
    );
}

#[then(expr = "el stock del producto disminuye a {int} Mili-unidad con última venta actualizada")]
async fn then_stock_decreases_and_ultima_venta_updated(world: &mut ErpWorld, esperado_mili: i64) {
    let pid = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("Database abierta");
    let (stock, ultima_ts): (i64, Option<i64>) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili, ultima_venta_ts FROM productos WHERE id = ?1",
                [pid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("consultar stock y ultima_venta_ts");
    assert_eq!(stock, esperado_mili);
    assert!(ultima_ts.is_some());
}

#[then("se emite un Documento Interno de venta con snapshot del comercio")]
async fn then_internal_document_emitted_with_snapshot(world: &mut ErpWorld) {
    let venta_id = world.venta_id.expect("venta_id");
    let db = world.db.as_ref().expect("Database abierta");
    let snap: String = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT snapshot_comercio_json FROM comprobantes WHERE tipo = 'VENTA_CAJA' AND referencia_id = ?1",
                [venta_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("consultar comprobante");
    assert!(snap.contains("Comercio Local"));
}

#[then("el Documento Interno incluye la leyenda legal obligatoria")]
fn then_internal_document_has_legal_legend(world: &mut ErpWorld) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["leyenda_comprobante"], LEYENDA_DOCUMENTO_INTERNO);
}

#[given("una venta previamente confirmada con un idempotency_key determinado")]
async fn given_previously_confirmed_sale(world: &mut ErpWorld) {
    let prod_id = ensure_producto(world, 0, 5000, 10_000).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let payload = json!({
        "idempotency_key": "bdd-idem-key-1",
        "descuento_total_bp": 0,
        "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
        "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 10_000 }]
    });
    let (st, val) = world.post_json("/caja/ventas", &cookie, payload.clone()).await;
    assert_eq!(st, StatusCode::CREATED);
    world.venta_id = val["venta_id"].as_i64();
    world.last_venta_payload = Some(payload);
    world.stock_antes = Some(4000);
}

#[when("se reintenta confirmar la misma venta con idéntico idempotency_key")]
async fn when_retry_same_sale_same_key(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let payload = world.last_venta_payload.clone().expect("last_venta_payload");
    let (st, val) = world.post_json("/caja/ventas", &cookie, payload).await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el sistema devuelve la venta original sin duplicar cobros ni stock")]
async fn then_returns_original_sale_without_duplicating(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["reused"], true);
    assert_eq!(val["venta_id"], world.venta_id.expect("venta_id"));

    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("Database abierta");
    let (stock, count_ventas): (i64, i64) = db
        .reader()
        .query(move |conn| {
            let s: i64 = conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?;
            let c: i64 = conn.query_row(
                "SELECT COUNT(*) FROM ventas WHERE idempotency_key = 'bdd-idem-key-1'",
                [],
                |r| r.get(0),
            )?;
            Ok((s, c))
        })
        .await
        .expect("verificar stock y ventas");
    assert_eq!(stock, world.stock_antes.expect("stock_antes"));
    assert_eq!(count_ventas, 1);
}

#[when("se reintenta confirmar una venta diferente reutilizando el mismo idempotency_key")]
async fn when_retry_different_sale_same_key(world: &mut ErpWorld) {
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": "bdd-idem-key-1",
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": 2000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 20_000 }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la operación es rechazada por conflicto de idempotencia")]
fn then_rejected_by_idempotency_conflict(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[given(expr = "una tarjeta con {int} Basis Points en {int} cuota")]
async fn given_card_rate_single(world: &mut ErpWorld, tasa_bp: i64, cuotas: i64) {
    let db = world.ensure_db(5000).clone();
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO tarjetas_tasas (nombre_tarjeta, cuotas, tasa_bp) VALUES ('VISA', ?1, ?2)",
                params![cuotas, tasa_bp],
            )?;
            Ok(())
        })
        .await
        .expect("insertar tasa tarjeta");
}

#[given(expr = "la misma tarjeta configurada con {int} Basis Points en {int} cuotas")]
async fn given_same_card_rate_installments(world: &mut ErpWorld, tasa_bp: i64, cuotas: i64) {
    given_card_rate_single(world, tasa_bp, cuotas).await;
}

#[when(expr = "confirma una venta con tarjeta en {int} cuota sobre {int} centavos base")]
async fn when_confirm_card_sale_single(world: &mut ErpWorld, cuotas: i64, base_centavos: i64) {
    let prod_id = ensure_producto(world, 0, 5000, base_centavos).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-card-{cuotas}"),
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{
                    "medio": "TARJETA",
                    "monto_centavos": base_centavos,
                    "cuotas": cuotas,
                    "nombre_tarjeta": "VISA"
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    world.venta_total_1 = val["total_centavos"].as_i64();
}

#[when(expr = "confirma una venta con tarjeta en {int} cuotas sobre {int} centavos base")]
async fn when_confirm_card_sale_multi(world: &mut ErpWorld, cuotas: i64, base_centavos: i64) {
    let prod_id = ensure_producto(world, 0, 5000, base_centavos).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-card-{cuotas}"),
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{
                    "medio": "TARJETA",
                    "monto_centavos": base_centavos,
                    "cuotas": cuotas,
                    "nombre_tarjeta": "VISA"
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    world.venta_total_2 = val["total_centavos"].as_i64();
}

#[then(expr = "la venta en {int} cuota mantiene un total de {int} centavos")]
fn then_card_sale_single_total(world: &mut ErpWorld, _cuotas: i64, total_esperado: i64) {
    assert_eq!(world.venta_total_1, Some(total_esperado));
}

#[then(expr = "la venta en {int} cuotas resulta en un total de {int} centavos")]
fn then_card_sale_multi_total(world: &mut ErpWorld, _cuotas: i64, total_esperado: i64) {
    assert_eq!(world.venta_total_2, Some(total_esperado));
}

#[given("una cuenta de transferencia activa en el comercio")]
async fn given_active_transfer_account(world: &mut ErpWorld) {
    let _ = ensure_cuenta_transferencia(world).await;
}

#[when("confirma una venta con transferencia en estado pendiente hacia esa cuenta")]
async fn when_confirm_pending_transfer_sale(world: &mut ErpWorld) {
    let prod_id = ensure_producto(world, 0, 5000, 10_000).await;
    let cuenta_id = world.cuenta_transferencia_id.expect("cuenta_transferencia_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": "bdd-tx-pend",
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{
                    "medio": "TRANSFERENCIA",
                    "monto_centavos": 10_000,
                    "cuenta_destino_id": cuenta_id,
                    "estado_transferencia": "PENDIENTE"
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    let venta_id = val["venta_id"].as_i64().expect("venta_id");
    let db = world.db.as_ref().expect("Database abierta");
    let pago_id: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT id FROM venta_pagos WHERE venta_id = ?1",
                [venta_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("obtener pago_id");
    world.pago_transferencia_id = Some(pago_id);
}

#[when("posteriormente un operador de caja verifica la transferencia pendiente")]
async fn when_operator_verifies_pending_transfer(world: &mut ErpWorld) {
    let pago_id = world.pago_transferencia_id.expect("pago_transferencia_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/transferencias/{pago_id}/verificar"),
            &cookie,
            json!({}),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el pago pasa a estado verificada preservando intacto su monto original")]
fn then_transfer_verified_preserving_amount(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado"], "VERIFICADA");
    assert_eq!(val["monto_centavos"], 10_000);
}

#[when(expr = "intenta confirmar una venta con {string}")]
async fn when_try_invalid_payment_condition(world: &mut ErpWorld, condicion: String) {
    let prod_id = ensure_producto(world, 0, 5000, 10_000).await;
    world.stock_antes = Some(5000);
    let cookie = world.caja_cookie.clone().expect("caja_cookie");

    let pagos = match condicion.as_str() {
        "suma de pagos inconsistente" => json!([{ "medio": "EFECTIVO", "monto_centavos": 5_000 }]),
        "medio cuenta corriente" | "medio cuenta corriente sin cliente" => {
            json!([{ "medio": "CUENTA_CORRIENTE", "monto_centavos": 10_000 }])
        }
        other => panic!("condicion_pago desconocida: {other}"),
    };

    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-invalid-{condicion}"),
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": pagos
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la venta es rechazada sin alterar stock ni caja")]
async fn then_sale_rejected_without_altering_stock(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("Database abierta");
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
        .expect("consultar stock");
    assert_eq!(stock, world.stock_antes.expect("stock_antes"));
}

#[when(expr = "confirma una venta aplicando un descuento de {int} Basis Points dentro de su tope")]
async fn when_confirm_sale_within_discount_cap(world: &mut ErpWorld, descuento_bp: i64) {
    let prod_id = ensure_producto(world, 0, 5000, 10_000).await;
    let neto = 10_000 - (10_000 * descuento_bp) / 10_000;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-desc-{descuento_bp}"),
                "descuento_total_bp": descuento_bp,
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": neto }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la venta se confirma con el descuento aplicado sin requerir PIN de supervisor")]
fn then_sale_confirmed_without_supervisor_pin(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let val = world.last_json.as_ref().expect("last_json");
    assert!(val["autorizado_por_id"].is_null());
}

#[when(expr = "intenta confirmar una venta con descuento de {int} Basis Points usando PIN {string}")]
async fn when_try_sale_with_supervisor_pin(
    world: &mut ErpWorld,
    descuento_bp: i64,
    validez_pin: String,
) {
    let prod_id = ensure_producto(world, 0, 5000, 10_000).await;
    let neto = 10_000 - (10_000 * descuento_bp) / 10_000;
    let pin = match validez_pin.as_str() {
        "correcto" => "4321",
        "incorrecto" => "0000",
        other => panic!("validez_pin desconocida: {other}"),
    };
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-sup-{descuento_bp}-{validez_pin}"),
                "descuento_total_bp": descuento_bp,
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": neto }],
                "supervisor_auth": { "username": "supervisor", "pin": pin }
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "la venta con descuento supervisado resulta {string}")]
fn then_supervised_discount_result(world: &mut ErpWorld, resultado: String) {
    match resultado.as_str() {
        "confirmada" => {
            assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
            let val = world.last_json.as_ref().expect("last_json");
            assert_eq!(
                val["autorizado_por_id"],
                world.supervisor_user_id.expect("supervisor_user_id")
            );
        }
        "rechazada" => {
            assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN));
        }
        other => panic!("resultado_venta desconocido: {other}"),
    }
}

#[when(expr = "confirma una venta de {int} Mili-unidad en efectivo")]
async fn when_confirm_cash_sale_mili(world: &mut ErpWorld, cantidad_mili: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let precio = world.precio_unitario.map(|c| c.0).unwrap_or(10_000);
    let total = (cantidad_mili / 1000) * precio;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-neg-{cantidad_mili}"),
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": total }]
            }),
        )
        .await;
    world.expected_venta_total = Some(total);
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "el stock del producto queda en {int} Mili-unidad con alerta de stock negativo")]
fn then_stock_negative_with_alert(world: &mut ErpWorld, stock_esperado: i64) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["alertas_stock"][0]["tipo"], "STOCK_NEGATIVO");
    assert_eq!(val["alertas_stock"][0]["stock_resultante_mili"], stock_esperado);
}

#[given("un producto activo que no admite fraccionamiento")]
async fn given_non_fractionable_product(world: &mut ErpWorld) {
    let _ = ensure_producto(world, 0, 5000, 10_000).await;
}

#[when(expr = "intenta confirmar una venta por {int} Mili-unidad del producto")]
async fn when_try_fractional_sale(world: &mut ErpWorld, cantidad_mili: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-frac-{cantidad_mili}"),
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 15_000 }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la venta es rechazada por cantidad fraccionada no permitida")]
fn then_sale_rejected_fractional_not_allowed(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}
