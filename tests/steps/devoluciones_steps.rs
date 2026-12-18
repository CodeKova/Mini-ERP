use axum::http::StatusCode;
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::create_user;
use serde_json::json;

use super::cc_steps::saldo_teorico_turno_bdd;
use super::ErpWorld;

async fn ensure_supervisor_dev(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let exists: i64 = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM usuarios WHERE username = 'supervisor'",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap_or(0);
    if exists == 0 {
        let uid = create_user(&db, "supervisor", "Pass#1234", Some("4321"), Role::Admin)
            .await
            .expect("crear supervisor");
        world.supervisor_user_id = Some(uid);
    }
}

async fn insert_producto_dev(
    world: &mut ErpWorld,
    nombre: &str,
    stock_mili: i64,
    precio_centavos: i64,
) -> i64 {
    let db = world.ensure_db(5000).clone();
    let nom = nombre.to_string();
    let norm = nombre.to_lowercase();
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES (?1, ?2, 'UN', 0, ?3, 1000, 5000, 5000, ?4, 1, 1000)",
                rusqlite::params![nom, norm, stock_mili, precio_centavos],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("insert producto dev")
}

#[given(expr = "una venta confirmada de {int} Mili-unidad a {int} centavos por unidad")]
async fn given_confirmed_sale_for_return(
    world: &mut ErpWorld,
    cantidad_mili: i64,
    precio_centavos: i64,
) {
    let pid = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE productos SET precio_venta_centavos = ?1 WHERE id = ?2",
                rusqlite::params![precio_centavos, pid],
            )?;
            Ok(())
        })
        .await
        .expect("update precio");
    let total = (cantidad_mili / 1000) * precio_centavos;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-venta-dev-{cantidad_mili}-{precio_centavos}"),
                "descuento_total_bp": 0,
                "items": [{ "producto_id": pid, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": total }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "venta para dev: {val}");
    world.venta_id = val["venta_id"].as_i64();
    let turno_id = world.turno_id.expect("turno_id");
    let teorico = saldo_teorico_turno_bdd(db, turno_id).await;
    world.turno_abierto_teorico_antes = Some(teorico);
}

#[when(expr = "registra una Devolución de {int} Mili-unidad con destino en efectivo de caja")]
async fn when_register_return_cash(world: &mut ErpWorld, cantidad_mili: i64) {
    let pid = world.producto_id.expect("producto_id");
    let vid = world.venta_id.expect("venta_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/devoluciones",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-dev-ef-{cantidad_mili}"),
                "venta_id": vid,
                "destino_monetario": "EFECTIVO_CAJA",
                "motivo": "Producto fallado",
                "items": [{ "producto_id": pid, "cantidad_mili": cantidad_mili }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.devolucion_id = val["devolucion_id"].as_i64();
}

#[then(expr = "el stock del producto aumenta a {int} Mili-unidad con asiento de devolución")]
async fn then_stock_increases_with_return_entry(world: &mut ErpWorld, stock_esperado: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let pid = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("db");
    let (stock, mov_count): (i64, i64) = db
        .reader()
        .query(move |conn| {
            let st: i64 = conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [pid],
                |r| r.get(0),
            )?;
            let mc: i64 = conn.query_row(
                "SELECT COUNT(*) FROM stock_movimientos WHERE producto_id = ?1 AND referencia_tipo = 'DEVOLUCION'",
                [pid],
                |r| r.get(0),
            )?;
            Ok((st, mc))
        })
        .await
        .expect("query stock/movimiento");
    assert_eq!(stock, stock_esperado);
    assert!(mov_count >= 1);
}

#[then(expr = "el Turno de Caja abierto registra el reintegro de {int} centavos en el saldo teórico")]
async fn then_open_turno_records_refund(world: &mut ErpWorld, reintegro: i64) {
    let turno_id = world.turno_id.expect("turno_id");
    let antes = world.turno_abierto_teorico_antes.expect("antes");
    let db = world.db.as_ref().expect("db");
    let despues = saldo_teorico_turno_bdd(db, turno_id).await;
    assert_eq!(despues, antes - reintegro);
}

#[then("se emite un Documento Interno de devolución con la leyenda legal obligatoria")]
async fn then_return_internal_document_emitted(world: &mut ErpWorld) {
    let did = world.devolucion_id.expect("devolucion_id");
    let db = world.db.as_ref().expect("db");
    let (tipo, leyenda): (String, String) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT tipo, leyenda FROM comprobantes WHERE referencia_id = ?1 AND tipo = 'DEVOLUCION'",
                [did],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("query comprobante devolucion");
    assert_eq!(tipo, "DEVOLUCION");
    assert!(leyenda.contains("NO VÁLIDO COMO FACTURA") || leyenda.contains("Documento Interno"));
}

#[given(expr = "una venta en cuenta corriente con Boleta de Cuenta Corriente abierta por {int} centavos")]
async fn given_cc_sale_with_open_boleta(world: &mut ErpWorld, monto: i64) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st_c, val_c) = world
        .post_json(
            "/caja/clientes",
            &cookie,
            json!({ "nombre": "Cli Dev CC", "documento": "31000111", "limite_credito_centavos": 50_000 }),
        )
        .await;
    assert_eq!(st_c, StatusCode::CREATED);
    let cid = val_c["id"].as_i64().expect("cid");
    world.cliente_id = Some(cid);
    let pid = insert_producto_dev(world, "Prod Dev CC", 5000, monto).await;
    world.producto_id = Some(pid);

    let (st_v, val_v) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-v-dev-cc-{monto}"),
                "cliente_id": cid,
                "descuento_total_bp": 0,
                "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "CUENTA_CORRIENTE", "monto_centavos": monto }]
            }),
        )
        .await;
    assert_eq!(st_v, StatusCode::CREATED);
    world.venta_id = val_v["venta_id"].as_i64();
    world.boleta_id = val_v["boleta_cc_id"].as_i64();
}

#[when(expr = "registra una Devolución total por {int} centavos aplicada a reducir la Boleta de Cuenta Corriente")]
async fn when_register_total_return_to_cc_boleta(world: &mut ErpWorld, _monto: i64) {
    let vid = world.venta_id.expect("venta_id");
    let bid = world.boleta_id.expect("boleta_id");
    let pid = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/devoluciones",
            &cookie,
            json!({
                "idempotency_key": "bdd-dev-red-cc",
                "venta_id": vid,
                "boleta_id": bid,
                "destino_monetario": "REDUCCION_CC",
                "motivo": "Devolución sobre fiado",
                "items": [{ "producto_id": pid, "cantidad_mili": 1000 }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.devolucion_id = val["devolucion_id"].as_i64();
}

#[given("una Devolución ya confirmada con un idempotency_key determinado")]
async fn given_return_already_confirmed(world: &mut ErpWorld) {
    let pid = insert_producto_dev(world, "Prod Idem Dev", 5000, 10_000).await;
    world.producto_id = Some(pid);
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st_v, val_v) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": "bdd-v-idem-dev",
                "descuento_total_bp": 0,
                "items": [{ "producto_id": pid, "cantidad_mili": 2000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 20_000 }]
            }),
        )
        .await;
    assert_eq!(st_v, StatusCode::CREATED);
    let vid = val_v["venta_id"].as_i64().expect("vid");
    world.venta_id = Some(vid);

    let key = "bdd-dev-idem-fixed".to_string();
    let payload = json!({
        "idempotency_key": key,
        "venta_id": vid,
        "destino_monetario": "EFECTIVO_CAJA",
        "motivo": "Motivo original",
        "items": [{ "producto_id": pid, "cantidad_mili": 1000 }]
    });
    let (st_d, val_d) = world
        .post_json("/caja/devoluciones", &cookie, payload.clone())
        .await;
    assert_eq!(st_d, StatusCode::OK);
    world.devolucion_idempotency_key = Some(key);
    world.devolucion_last_payload = Some(payload);
    world.devolucion_id = val_d["devolucion_id"].as_i64();
}

#[when("se reintenta confirmar la misma Devolución con idéntico idempotency_key")]
async fn when_retry_same_return(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let payload = world
        .devolucion_last_payload
        .clone()
        .expect("devolucion_last_payload");
    let (st, val) = world
        .post_json("/caja/devoluciones", &cookie, payload)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.devolucion_reused = val["reused"].as_bool();
}

#[when("se intenta otra Devolución diferente reutilizando el mismo idempotency_key")]
async fn when_try_different_return_same_key(world: &mut ErpWorld) {
    let vid = world.venta_id.expect("venta_id");
    let pid = world.producto_id.expect("producto_id");
    let key = world
        .devolucion_idempotency_key
        .clone()
        .expect("devolucion_idempotency_key");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, _) = world
        .post_json(
            "/caja/devoluciones",
            &cookie,
            json!({
                "idempotency_key": key,
                "venta_id": vid,
                "destino_monetario": "EFECTIVO_CAJA",
                "motivo": "Motivo distinto",
                "items": [{ "producto_id": pid, "cantidad_mili": 1000 }]
            }),
        )
        .await;
    world.devolucion_second_status = Some(st);
}

#[then("el reintento devuelve la Devolución original sin duplicar stock")]
async fn then_retry_returns_original_return_without_duplicating_stock(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    assert_eq!(world.devolucion_reused, Some(true));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["devolucion_id"].as_i64(), world.devolucion_id);
    let pid = world.producto_id.expect("producto_id");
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
        .expect("query stock");
    // 5000 inicial - 2000 venta + 1000 devolución = 4000
    assert_eq!(stock, 4000);
}

#[then("la segunda Devolución distinta es rechazada por conflicto de idempotencia")]
fn then_second_return_conflict(world: &mut ErpWorld) {
    assert_eq!(world.devolucion_second_status, Some(StatusCode::CONFLICT));
}

#[given(expr = "una venta confirmada de un artículo de {int} centavos")]
async fn given_confirmed_sale_single_item(world: &mut ErpWorld, precio: i64) {
    let pid = insert_producto_dev(world, "Articulo Original", 5000, precio).await;
    world.producto_id = Some(pid);
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-v-cambio-{precio}"),
                "descuento_total_bp": 0,
                "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": precio }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    world.venta_id = val["venta_id"].as_i64();
    // Stock actual después de la venta: 4000
    world.dev_stock_antes = Some(4000);
}

#[given(expr = "otro producto activo de reemplazo con precio unitario de {int} centavos")]
async fn given_replacement_product(world: &mut ErpWorld, precio: i64) {
    let pid2 = insert_producto_dev(world, "Articulo Reemplazo", 5000, precio).await;
    world.producto_reemplazo_id = Some(pid2);
    world.dev_reemplazo_stock_antes = Some(5000);
}

#[when(expr = "registra una Devolución con destino cambio abonando la diferencia de {int} centavos en efectivo")]
async fn when_register_return_exchange_paying_difference(world: &mut ErpWorld, diferencia: i64) {
    let vid = world.venta_id.expect("venta_id");
    let pid_dev = world.producto_id.expect("producto_id");
    let pid_new = world.producto_reemplazo_id.expect("producto_reemplazo_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/devoluciones",
            &cookie,
            json!({
                "idempotency_key": "bdd-dev-cambio",
                "venta_id": vid,
                "destino_monetario": "CAMBIO",
                "motivo": "Cambio por modelo superior",
                "items": [{ "producto_id": pid_dev, "cantidad_mili": 1000 }],
                "cambio_venta": {
                    "items_nuevos": [{ "producto_id": pid_new, "cantidad_mili": 1000, "descuento_bp": 0 }],
                    "pagos_diferencia": [{ "medio": "EFECTIVO", "monto_centavos": diferencia }]
                }
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el artículo devuelto reingresa al stock del catálogo")]
async fn then_returned_item_restocked(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let pid = world.producto_id.expect("producto_id");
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
    assert_eq!(stock, world.dev_stock_antes.expect("dev_stock_antes") + 1000);
}

#[then("el nuevo producto de reemplazo descuenta su stock vendido")]
async fn then_replacement_product_deducted(world: &mut ErpWorld) {
    let pid2 = world.producto_reemplazo_id.expect("producto_reemplazo_id");
    let db = world.db.as_ref().expect("db");
    let stock: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [pid2],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("stock");
    assert_eq!(
        stock,
        world.dev_reemplazo_stock_antes.expect("reemplazo_antes") - 1000
    );
}

#[then(expr = "la nueva venta vinculada al cambio registra diferencia cobrada de {int} centavos")]
fn then_linked_exchange_sale_records_difference(world: &mut ErpWorld, diferencia: i64) {
    let val = world.last_json.as_ref().expect("last_json");
    assert!(val["venta_cambio_id"].as_i64().is_some());
    assert_eq!(val["diferencia_cambio_centavos"], diferencia);
}

#[given("un producto activo registrado en el catálogo")]
async fn given_active_product_in_catalog(world: &mut ErpWorld) {
    let pid = insert_producto_dev(world, "Prod Sin Ticket", 5000, 10_000).await;
    world.producto_id = Some(pid);
}

#[when(expr = "intenta registrar una Devolución sin venta original usando PIN {string}")]
async fn when_try_return_without_sale_using_pin(world: &mut ErpWorld, validez_pin: String) {
    ensure_supervisor_dev(world).await;
    let pid = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let pin = if validez_pin == "correcto" { "4321" } else { "0000" };
    let (st, val) = world
        .post_json(
            "/caja/devoluciones",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-dev-sinticket-{validez_pin}"),
                "destino_monetario": "EFECTIVO_CAJA",
                "motivo": "Sin ticket",
                "items": [{ "producto_id": pid, "cantidad_mili": 1000 }],
                "supervisor_auth": { "username": "supervisor", "pin": pin }
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "la Devolución sin venta original resulta {string}")]
fn then_return_without_sale_result(world: &mut ErpWorld, resultado: String) {
    match resultado.as_str() {
        "confirmada" => assert_eq!(world.last_http_status, Some(StatusCode::OK)),
        "rechazada" => assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN)),
        other => panic!("resultado inesperado: {other}"),
    }
}

#[given(expr = "un contexto preparado para validar {string}")]
async fn given_context_prepared_for_return_validation(world: &mut ErpWorld, condicion: String) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let pid = insert_producto_dev(world, "Prod Validacion Dev", 5000, 10_000).await;
    world.producto_id = Some(pid);
    world.dev_stock_antes = Some(5000);

    if condicion == "reintegro en efectivo sin Turno de Caja abierto" {
        return;
    }

    // Abrir turno para crear la venta previa
    let (st_t, _) = world
        .post_json(
            "/caja/turnos/abrir",
            &cookie,
            json!({ "fondo_inicial_centavos": 50_000 }),
        )
        .await;
    assert_eq!(st_t, StatusCode::CREATED);

    if condicion == "reducción superior al saldo pendiente de la boleta" {
        let (_, c) = world
            .post_json(
                "/caja/clientes",
                &cookie,
                json!({ "nombre": "Cli Sobregiro", "documento": "32000111", "limite_credito_centavos": 50_000 }),
            )
            .await;
        let cid = c["id"].as_i64().expect("cid");
        let (st_v, v) = world
            .post_json(
                "/caja/ventas",
                &cookie,
                json!({
                    "idempotency_key": "bdd-v-sobregiro",
                    "cliente_id": cid,
                    "descuento_total_bp": 0,
                    "items": [{ "producto_id": pid, "cantidad_mili": 2000, "descuento_bp": 0 }],
                    "pagos": [
                        { "medio": "EFECTIVO", "monto_centavos": 10_000 },
                        { "medio": "CUENTA_CORRIENTE", "monto_centavos": 10_000 }
                    ]
                }),
            )
            .await;
        assert_eq!(st_v, StatusCode::CREATED);
        world.venta_id = v["venta_id"].as_i64();
        world.boleta_id = v["boleta_cc_id"].as_i64();
        world.boleta_saldo_antes = Some(10_000);
        world.dev_stock_antes = Some(3000);
    } else {
        let (st_v, v) = world
            .post_json(
                "/caja/ventas",
                &cookie,
                json!({
                    "idempotency_key": format!("bdd-v-val-{condicion}"),
                    "descuento_total_bp": 0,
                    "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
                    "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 10_000 }]
                }),
            )
            .await;
        assert_eq!(st_v, StatusCode::CREATED);
        world.venta_id = v["venta_id"].as_i64();
        world.dev_stock_antes = Some(4000);
    }
}

#[when(expr = "intenta registrar la Devolución bajo {string}")]
async fn when_try_register_return_under_condition(world: &mut ErpWorld, condicion: String) {
    let pid = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let payload = match condicion.as_str() {
        "cantidad acumulada superior a la vendida" => {
            let vid = world.venta_id.expect("venta_id");
            json!({
                "idempotency_key": "bdd-dev-exceso-cant",
                "venta_id": vid,
                "destino_monetario": "EFECTIVO_CAJA",
                "motivo": "Exceso",
                "items": [{ "producto_id": pid, "cantidad_mili": 2000 }]
            })
        }
        "reducción superior al saldo pendiente de la boleta" => {
            let vid = world.venta_id.expect("venta_id");
            let bid = world.boleta_id.expect("boleta_id");
            json!({
                "idempotency_key": "bdd-dev-exceso-boleta",
                "venta_id": vid,
                "boleta_id": bid,
                "destino_monetario": "REDUCCION_CC",
                "motivo": "Exceso boleta",
                "items": [{ "producto_id": pid, "cantidad_mili": 2000 }]
            })
        }
        "reintegro en efectivo sin Turno de Caja abierto" => {
            ensure_supervisor_dev(world).await;
            json!({
                "idempotency_key": "bdd-dev-sin-turno",
                "destino_monetario": "EFECTIVO_CAJA",
                "motivo": "Sin turno",
                "items": [{ "producto_id": pid, "cantidad_mili": 1000 }],
                "supervisor_auth": { "username": "supervisor", "pin": "4321" }
            })
        }
        "motivo vacío o sin ítems" => {
            let vid = world.venta_id.expect("venta_id");
            json!({
                "idempotency_key": "bdd-dev-vacio",
                "venta_id": vid,
                "destino_monetario": "EFECTIVO_CAJA",
                "motivo": "   ",
                "items": []
            })
        }
        other => panic!("condicion_devolucion desconocida: {other}"),
    };
    let (st, val) = world.post_json("/caja/devoluciones", &cookie, payload).await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la Devolución es rechazada sin alterar stock, caja ni boletas")]
async fn then_return_rejected_nothing_altered(world: &mut ErpWorld) {
    let st = world.last_http_status.expect("last_http_status");
    assert!(
        st == StatusCode::UNPROCESSABLE_ENTITY || st == StatusCode::CONFLICT,
        "status inesperado: {st}"
    );
    let pid = world.producto_id.expect("producto_id");
    let expected_stock = world.dev_stock_antes.expect("dev_stock_antes");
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
        .expect("query stock");
    assert_eq!(stock, expected_stock);

    if let (Some(bid), Some(expected_saldo)) = (world.boleta_id, world.boleta_saldo_antes) {
        let saldo: i64 = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT saldo_pendiente_centavos FROM cc_boletas WHERE id = ?1",
                    [bid],
                    |r| r.get(0),
                )?)
            })
            .await
            .expect("query saldo");
        assert_eq!(saldo, expected_saldo);
    }
}
