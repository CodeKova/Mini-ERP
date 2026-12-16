use axum::http::StatusCode;
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user};
use erp_mini::db::{caja_repo, cc_repo, Database};
use erp_mini::domain::caja::{calcular_saldo_teorico, ComponentesSaldoCaja};
use serde_json::json;

use super::ErpWorld;

pub async fn saldo_teorico_turno_bdd(db: &Database, turno_id: i64) -> i64 {
    db.reader()
        .query(move |conn| {
            let fondo_inicial_centavos: i64 = conn.query_row(
                "SELECT fondo_inicial_centavos FROM caja_turnos WHERE id = ?1",
                [turno_id],
                |r| r.get(0),
            )?;
            let ingresos_centavos: i64 = conn.query_row(
                "SELECT COALESCE(SUM(monto_centavos), 0) FROM caja_movimientos WHERE turno_id = ?1 AND tipo = 'INGRESO'",
                [turno_id],
                |r| r.get(0),
            )?;
            let retiros_centavos: i64 = conn.query_row(
                "SELECT COALESCE(SUM(monto_centavos), 0) FROM caja_movimientos WHERE turno_id = ?1 AND tipo = 'RETIRO'",
                [turno_id],
                |r| r.get(0),
            )?;
            let ventas_efectivo_centavos: i64 = conn.query_row(
                "SELECT COALESCE(SUM(vp.monto_centavos), 0)
                 FROM venta_pagos vp
                 JOIN ventas v ON v.id = vp.venta_id
                 WHERE v.turno_id = ?1 AND vp.medio = 'EFECTIVO'",
                [turno_id],
                |r| r.get(0),
            )?;
            let cobros_cc_efectivo_centavos: i64 = conn.query_row(
                "SELECT COALESCE(SUM(CASE WHEN tipo = 'COBRO' THEN monto_centavos WHEN tipo = 'REVERSION' THEN -monto_centavos ELSE 0 END), 0)
                 FROM cc_movimientos
                 WHERE turno_id = ?1 AND medio = 'EFECTIVO'",
                [turno_id],
                |r| r.get(0),
            )?;
            let devoluciones_efectivo_centavos: i64 = conn.query_row(
                "SELECT COALESCE(SUM(monto_centavos), 0)
                 FROM devoluciones
                 WHERE turno_id = ?1 AND destino_monetario = 'EFECTIVO_CAJA'",
                [turno_id],
                |r| r.get(0),
            )?;
            let saldo = calcular_saldo_teorico(ComponentesSaldoCaja {
                fondo_inicial_centavos,
                ingresos_centavos,
                retiros_centavos,
                ventas_efectivo_centavos,
                cobros_cc_efectivo_centavos,
                devoluciones_efectivo_centavos,
            })
            .expect("calcular_saldo_teorico");
            Ok(saldo)
        })
        .await
        .expect("saldo_teorico_turno_bdd")
}

async fn ensure_supervisor_user(world: &mut ErpWorld) {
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

async fn ensure_producto_cc(world: &mut ErpWorld, precio_centavos: i64) -> i64 {
    if let Some(pid) = world.producto_id {
        return pid;
    }
    let db = world.ensure_db(5000).clone();
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Producto CC', 'producto cc', 'UN', 0, 10000, 1000, 5000, 5000, ?1, 1, 1000)",
                [precio_centavos],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear producto cc");
    world.producto_id = Some(pid);
    pid
}

async fn create_cliente_api(
    world: &mut ErpWorld,
    nombre: &str,
    documento: &str,
    limite_centavos: i64,
) -> i64 {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/clientes",
            &cookie,
            json!({
                "nombre": nombre,
                "documento": documento,
                "limite_credito_centavos": limite_centavos
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "crear cliente: {val}");
    val["id"].as_i64().expect("cliente id")
}

async fn setup_boleta_abierta(world: &mut ErpWorld, saldo_centavos: i64) -> i64 {
    let cid = if let Some(cid) = world.cliente_id {
        cid
    } else {
        let id = create_cliente_api(world, "Cliente Boleta", "30000001", 100_000).await;
        world.cliente_id = Some(id);
        id
    };
    let pid = ensure_producto_cc(world, saldo_centavos).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-setup-boleta-{saldo_centavos}-{cid}"),
                "cliente_id": cid,
                "descuento_total_bp": 0,
                "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "CUENTA_CORRIENTE", "monto_centavos": saldo_centavos }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "setup boleta: {val}");
    let bid = val["boleta_cc_id"].as_i64().expect("boleta_cc_id");
    world.boleta_id = Some(bid);
    world.venta_id = val["venta_id"].as_i64();
    world.boleta_saldo_antes = Some(saldo_centavos);
    bid
}

#[given(expr = "un cliente activo con tope crediticio de {int} centavos")]
async fn given_active_client_with_limit(world: &mut ErpWorld, tope: i64) {
    let cid = create_cliente_api(world, "Cliente Activo BDD", "20111222", tope).await;
    world.cliente_id = Some(cid);
}

#[when(expr = "abona {int} centavos en efectivo más {int} centavos en cuenta corriente")]
async fn when_pay_cash_and_cc(world: &mut ErpWorld, efectivo: i64, cc: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let cantidad_mili = world.pending_venta_cantidad_mili.expect("cantidad_mili");
    let key = world.pending_venta_key.clone().expect("pending_venta_key");
    let cid = world.cliente_id.expect("cliente_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");

    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": key,
                "cliente_id": cid,
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }],
                "pagos": [
                    { "medio": "EFECTIVO", "monto_centavos": efectivo },
                    { "medio": "CUENTA_CORRIENTE", "monto_centavos": cc }
                ]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.venta_id = val["venta_id"].as_i64();
    world.boleta_id = val["boleta_cc_id"].as_i64();
}

#[then(expr = "se crea una Boleta de Cuenta Corriente abierta por {int} centavos")]
async fn then_boleta_created_open(world: &mut ErpWorld, monto: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let (estado, saldo): (String, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado, saldo_pendiente_centavos FROM cc_boletas WHERE id = ?1",
                [bid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("query boleta");
    assert_eq!(estado, "ABIERTA");
    assert_eq!(saldo, monto);
}

#[then("se emite un Documento Interno de venta en cuenta corriente con la leyenda legal obligatoria")]
async fn then_documento_interno_venta_cc(world: &mut ErpWorld) {
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let (tipo, leyenda): (String, String) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT tipo, leyenda FROM comprobantes WHERE referencia_id = ?1 AND tipo = 'VENTA_CC_BOLETA' ORDER BY id DESC LIMIT 1",
                [bid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("query comprobante venta cc");
    assert_eq!(tipo, "VENTA_CC_BOLETA");
    assert!(leyenda.contains("NO VÁLIDO COMO FACTURA"));
}

#[when(expr = "intenta confirmar una venta en cuenta corriente por {int} centavos usando PIN {string}")]
async fn when_try_cc_sale_with_pin(world: &mut ErpWorld, monto: i64, validez_pin: String) {
    let cid = world.cliente_id.expect("cliente_id");
    let pid = ensure_producto_cc(world, monto).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let pin = if validez_pin == "correcto" { "4321" } else { "0000" };
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-cc-pin-{validez_pin}"),
                "cliente_id": cid,
                "descuento_total_bp": 0,
                "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "CUENTA_CORRIENTE", "monto_centavos": monto }],
                "supervisor_auth": { "username": "supervisor", "pin": pin }
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "la venta en cuenta corriente con límite excedido resulta {string}")]
fn then_cc_sale_limit_result(world: &mut ErpWorld, resultado: String) {
    match resultado.as_str() {
        "confirmada" => assert_eq!(world.last_http_status, Some(StatusCode::CREATED)),
        "rechazada" => assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN)),
        other => panic!("resultado inesperado: {other}"),
    }
}

#[given("un cliente inactivo registrado en el comercio")]
async fn given_inactive_client(world: &mut ErpWorld) {
    let cid = create_cliente_api(world, "Cliente Inactivo BDD", "20999888", 50_000).await;
    let db = world.db.as_ref().expect("db");
    cc_repo::desactivar_cliente(db, cid)
        .await
        .expect("desactivar cliente");
    world.cliente_id = Some(cid);
}

#[when("intenta confirmar una venta en cuenta corriente para el cliente inactivo")]
async fn when_try_cc_sale_inactive_client(world: &mut ErpWorld) {
    let cid = world.cliente_id.expect("cliente_id");
    let pid = ensure_producto_cc(world, 10_000).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": "bdd-cc-inactivo",
                "cliente_id": cid,
                "descuento_total_bp": 0,
                "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "CUENTA_CORRIENTE", "monto_centavos": 10_000 }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la venta en cuenta corriente es rechazada por cliente inactivo")]
fn then_cc_sale_rejected_inactive(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

#[given(expr = "una Boleta de Cuenta Corriente abierta con saldo de {int} centavos")]
async fn given_open_boleta_with_balance(world: &mut ErpWorld, saldo: i64) {
    setup_boleta_abierta(world, saldo).await;
}

#[when(expr = "registra un cobro de cuenta corriente en efectivo por {int} centavos con idempotency_key único")]
async fn when_register_cc_cash_payment(world: &mut ErpWorld, monto: i64) {
    let bid = world.boleta_id.expect("boleta_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let key = format!("bdd-cobro-ef-{monto}");
    let payload = json!({
        "idempotency_key": key,
        "boleta_id": bid,
        "medio": "EFECTIVO",
        "monto_centavos": monto
    });
    let (st, val) = world
        .post_json("/caja/cuentas-corrientes/cobros", &cookie, payload.clone())
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.cc_idempotency_key = Some(key);
    world.cc_last_payload = Some(payload);
    world.cc_movimiento_id = val["movimiento_id"].as_i64();
}

#[then(expr = "la Boleta de Cuenta Corriente permanece abierta con saldo de {int} centavos")]
async fn then_boleta_remains_open_with_balance(world: &mut ErpWorld, saldo_esperado: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let (estado, saldo): (String, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado, saldo_pendiente_centavos FROM cc_boletas WHERE id = ?1",
                [bid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("query boleta");
    assert_eq!(estado, "ABIERTA");
    assert_eq!(saldo, saldo_esperado);
}

#[then("el movimiento de cobro queda asentado en el Ledger con impacto en efectivo del Turno de Caja")]
async fn then_cc_payment_in_ledger_and_turno(world: &mut ErpWorld) {
    let mov_id = world.cc_movimiento_id.expect("cc_movimiento_id");
    let db = world.db.as_ref().expect("db");
    let (tipo, medio, turno_id, monto): (String, String, Option<i64>, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT tipo, medio, turno_id, monto_centavos FROM cc_movimientos WHERE id = ?1",
                [mov_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?)
        })
        .await
        .expect("query cc_movimientos");
    assert_eq!(tipo, "COBRO");
    assert_eq!(medio, "EFECTIVO");
    assert!(turno_id.is_some());
    assert!(monto > 0);
}

#[when(expr = "registra un cobro de cuenta corriente por transferencia de {int} centavos")]
async fn when_register_cc_transfer_payment(world: &mut ErpWorld, monto: i64) {
    let bid = world.boleta_id.expect("boleta_id");
    let cuenta_id = world.cuenta_transferencia_id.expect("cuenta_transferencia_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/cuentas-corrientes/cobros",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-cobro-tx-{monto}"),
                "boleta_id": bid,
                "medio": "TRANSFERENCIA",
                "monto_centavos": monto,
                "cuenta_destino_id": cuenta_id,
                "estado_transferencia": "VERIFICADA",
                "referencia_corta": "BDD-TX"
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.cc_movimiento_id = val["movimiento_id"].as_i64();
}

#[then("la Boleta de Cuenta Corriente pasa a estado cancelada con saldo cero")]
async fn then_boleta_cancelled_zero_balance(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let (estado, saldo): (String, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado, saldo_pendiente_centavos FROM cc_boletas WHERE id = ?1",
                [bid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("query boleta");
    assert_eq!(estado, "CANCELADA");
    assert_eq!(saldo, 0);
}

#[then("se emite un Documento Interno de cancelación de cuenta corriente")]
async fn then_documento_interno_cancelacion_cc(world: &mut ErpWorld) {
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM comprobantes WHERE referencia_id = ?1 AND tipo = 'CANCELACION_CC' AND estado = 'EMITIDO'",
                [bid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("query comprobante CANCELACION_CC");
    assert!(count >= 1);
}

#[then("el efectivo teórico del Turno de Caja no incluye el cobro por transferencia")]
async fn then_turno_cash_excludes_transfer(world: &mut ErpWorld) {
    let turno_id = world.turno_id.expect("turno_id");
    let db = world.db.as_ref().expect("db");
    let saldo_teorico = saldo_teorico_turno_bdd(db, turno_id).await;
    // Fondo inicial 100_000, venta CC no sumó efectivo y cobro por transferencia tampoco.
    assert_eq!(saldo_teorico, 100_000);
}

#[given("un cobro de cuenta corriente ya confirmado con un idempotency_key determinado")]
async fn given_cc_payment_already_confirmed(world: &mut ErpWorld) {
    let bid = world.boleta_id.expect("boleta_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let key = "bdd-cc-idem-fixed".to_string();
    let payload = json!({
        "idempotency_key": key,
        "boleta_id": bid,
        "medio": "EFECTIVO",
        "monto_centavos": 5_000
    });
    let (st, val) = world
        .post_json("/caja/cuentas-corrientes/cobros", &cookie, payload.clone())
        .await;
    assert_eq!(st, StatusCode::OK);
    world.cc_idempotency_key = Some(key);
    world.cc_last_payload = Some(payload);
    world.cc_movimiento_id = val["movimiento_id"].as_i64();
}

#[when("se reintenta el mismo cobro de cuenta corriente con idéntico idempotency_key")]
async fn when_retry_same_cc_payment(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let payload = world.cc_last_payload.clone().expect("cc_last_payload");
    let (st, val) = world
        .post_json("/caja/cuentas-corrientes/cobros", &cookie, payload)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.cc_reused = val["reused"].as_bool();
}

#[when("se intenta otro cobro de cuenta corriente diferente reutilizando el mismo idempotency_key")]
async fn when_try_different_cc_payment_same_key(world: &mut ErpWorld) {
    let bid = world.boleta_id.expect("boleta_id");
    let key = world.cc_idempotency_key.clone().expect("cc_idempotency_key");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, _) = world
        .post_json(
            "/caja/cuentas-corrientes/cobros",
            &cookie,
            json!({
                "idempotency_key": key,
                "boleta_id": bid,
                "medio": "EFECTIVO",
                "monto_centavos": 7_000
            }),
        )
        .await;
    world.cc_second_status = Some(st);
}

#[then("el reintento devuelve el movimiento original sin duplicar cobros")]
async fn then_retry_returns_original_cc_movement(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    assert_eq!(world.cc_reused, Some(true));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["movimiento_id"].as_i64(), world.cc_movimiento_id);
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let count: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM cc_movimientos WHERE boleta_id = ?1",
                [bid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("count cc_movimientos");
    assert_eq!(count, 1);
}

#[then("el segundo intento distinto es rechazado por conflicto de idempotencia")]
fn then_second_cc_attempt_conflict(world: &mut ErpWorld) {
    assert_eq!(world.cc_second_status, Some(StatusCode::CONFLICT));
}

#[given(expr = "una Boleta de Cuenta Corriente preparada para validar {string}")]
async fn given_boleta_prepared_for_validation(world: &mut ErpWorld, condicion: String) {
    let bid = setup_boleta_abierta(world, 10_000).await;
    if condicion == "efectivo sin Turno de Caja abierto" {
        let turno_id = world.turno_id.expect("turno_id");
        let db = world.db.as_ref().expect("db");
        let uid: i64 = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT usuario_id FROM caja_turnos WHERE id = ?1",
                    [turno_id],
                    |r| r.get(0),
                )?)
            })
            .await
            .expect("uid turno");
        caja_repo::cerrar_turno_ciego(db, turno_id, uid, Role::Caja, 100_000)
            .await
            .expect("cerrar turno");
    } else if condicion == "boleta ya cancelada" {
        let cookie = world.caja_cookie.clone().expect("caja_cookie");
        let (st, _) = world
            .post_json(
                "/caja/cuentas-corrientes/cobros",
                &cookie,
                json!({
                    "idempotency_key": "bdd-cancel-prev",
                    "boleta_id": bid,
                    "medio": "EFECTIVO",
                    "monto_centavos": 10_000
                }),
            )
            .await;
        assert_eq!(st, StatusCode::OK);
        world.boleta_saldo_antes = Some(0);
    }
}

#[when(expr = "intenta registrar el cobro de cuenta corriente bajo {string}")]
async fn when_try_cc_payment_under_condition(world: &mut ErpWorld, condicion: String) {
    let bid = world.boleta_id.expect("boleta_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let monto = match condicion.as_str() {
        "monto superior al saldo pendiente" => 15_000,
        "efectivo sin Turno de Caja abierto" => 5_000,
        "boleta ya cancelada" => 100,
        other => panic!("condicion_cobro desconocida: {other}"),
    };
    let (st, val) = world
        .post_json(
            "/caja/cuentas-corrientes/cobros",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-cc-inv-{condicion}"),
                "boleta_id": bid,
                "medio": "EFECTIVO",
                "monto_centavos": monto
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el cobro de cuenta corriente es rechazado sin alterar la boleta")]
async fn then_cc_payment_rejected_boleta_unchanged(world: &mut ErpWorld) {
    let st = world.last_http_status.expect("last_http_status");
    assert!(
        st == StatusCode::UNPROCESSABLE_ENTITY || st == StatusCode::CONFLICT,
        "status inesperado: {st}"
    );
    let bid = world.boleta_id.expect("boleta_id");
    let expected = world.boleta_saldo_antes.expect("boleta_saldo_antes");
    let db = world.db.as_ref().expect("db");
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
    assert_eq!(saldo, expected);
}

#[given(expr = "una Boleta de Cuenta Corriente cancelada mediante un cobro en efectivo por {int} centavos")]
async fn given_cancelled_boleta_by_cash(world: &mut ErpWorld, monto: i64) {
    ensure_supervisor_user(world).await;
    let bid = setup_boleta_abierta(world, monto).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/cuentas-corrientes/cobros",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-cob-canc-{monto}"),
                "boleta_id": bid,
                "medio": "EFECTIVO",
                "monto_centavos": monto
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    world.cc_movimiento_id = val["movimiento_id"].as_i64();
    let turno_id = world.turno_id.expect("turno_id");
    let db = world.db.as_ref().expect("db");
    let saldo_antes = saldo_teorico_turno_bdd(db, turno_id).await;
    world.turno_abierto_teorico_antes = Some(saldo_antes);
}

#[when("el operador revierte el cobro con Asiento Compensatorio autorizado por PIN con impacto en caja")]
async fn when_operator_reverts_cc_with_pin_and_cash(world: &mut ErpWorld) {
    let mov_id = world.cc_movimiento_id.expect("cc_movimiento_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/cuentas-corrientes/movimientos/{mov_id}/revertir"),
            &cookie,
            json!({
                "idempotency_key": "bdd-rev-pin-caja",
                "motivo": "Error de cobro",
                "impactar_caja": true,
                "supervisor_auth": { "username": "supervisor", "pin": "4321" }
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "la Boleta de Cuenta Corriente se reabre con saldo de {int} centavos")]
async fn then_boleta_reopened_with_balance(world: &mut ErpWorld, saldo_esperado: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let (estado, saldo): (String, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado, saldo_pendiente_centavos FROM cc_boletas WHERE id = ?1",
                [bid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("query boleta");
    assert_eq!(estado, "ABIERTA");
    assert_eq!(saldo, saldo_esperado);
}

#[then("el comprobante de cancelación previo queda en estado anulado")]
async fn then_previous_cancel_receipt_annulled(world: &mut ErpWorld) {
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let (activos, anulados): (i64, i64) = db
        .reader()
        .query(move |conn| {
            let act: i64 = conn.query_row(
                "SELECT COUNT(*) FROM comprobantes WHERE referencia_id = ?1 AND tipo = 'CANCELACION_CC' AND estado = 'EMITIDO'",
                [bid],
                |r| r.get(0),
            )?;
            let anu: i64 = conn.query_row(
                "SELECT COUNT(*) FROM comprobantes WHERE referencia_id = ?1 AND tipo = 'CANCELACION_CC' AND estado = 'ANULADO'",
                [bid],
                |r| r.get(0),
            )?;
            Ok((act, anu))
        })
        .await
        .expect("query comprobantes");
    assert_eq!(activos, 0);
    assert_eq!(anulados, 1);
}

#[then("el Asiento Compensatorio descuenta el efectivo del Turno de Caja abierto")]
async fn then_compensating_entry_deducts_open_turno_cash(world: &mut ErpWorld) {
    let turno_id = world.turno_id.expect("turno_id");
    let antes = world.turno_abierto_teorico_antes.expect("antes");
    let db = world.db.as_ref().expect("db");
    let despues = saldo_teorico_turno_bdd(db, turno_id).await;
    assert_eq!(despues, antes - 15_000);
}

#[given("un cobro de cuenta corriente en efectivo asentado sobre un Turno de Caja cerrado")]
async fn given_cc_cash_payment_in_closed_turno(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let uid = create_user(&db, "cajero_cerrado", "Pass#1234", None, Role::Caja)
        .await
        .expect("crear cajero_cerrado");
    let (_, tok) = authenticate_user(&db, "cajero_cerrado", "Pass#1234", 12)
        .await
        .expect("auth cajero_cerrado");
    world.caja_cookie = Some(format!("erp_session={tok}"));
    let turno = caja_repo::abrir_turno(&db, uid, 50_000)
        .await
        .expect("abrir turno");
    world.turno_id = Some(turno.id);
    world.turno_cerrado_id = Some(turno.id);

    let bid = setup_boleta_abierta(world, 15_000).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/cuentas-corrientes/cobros",
            &cookie,
            json!({
                "idempotency_key": "bdd-cob-cerrado",
                "boleta_id": bid,
                "medio": "EFECTIVO",
                "monto_centavos": 15_000
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    world.cc_movimiento_id = val["movimiento_id"].as_i64();

    caja_repo::cerrar_turno_ciego(&db, turno.id, uid, Role::Caja, 65_000)
        .await
        .expect("cerrar turno");
    let arq = caja_repo::obtener_arqueo_admin(&db, turno.id)
        .await
        .expect("arqueo antes");
    world.turno_cerrado_teorico_antes = arq.saldo_teorico_centavos;
    world.turno_cerrado_diferencia_antes = arq.diferencia_centavos;
}

#[when("el administrador emite un Asiento Compensatorio contable sin impacto en caja")]
async fn when_admin_emits_accounting_reversion_without_cash(world: &mut ErpWorld) {
    let mov_id = world.cc_movimiento_id.expect("cc_movimiento_id");
    let cookie = world.session_cookie.clone().expect("admin session_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/cuentas-corrientes/movimientos/{mov_id}/revertir"),
            &cookie,
            json!({
                "idempotency_key": "bdd-rev-contable",
                "motivo": "Ajuste contable sin caja",
                "impactar_caja": false
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el Turno de Caja cerrado conserva intacto su saldo teórico original")]
async fn then_closed_turno_keeps_theoretical_balance(world: &mut ErpWorld) {
    let tid = world.turno_cerrado_id.expect("turno_cerrado_id");
    let db = world.db.as_ref().expect("db");
    let arq = caja_repo::obtener_arqueo_admin(db, tid)
        .await
        .expect("arqueo despues");
    assert_eq!(arq.saldo_teorico_centavos, world.turno_cerrado_teorico_antes);
}

#[then("el Turno de Caja cerrado conserva intacta su diferencia original")]
async fn then_closed_turno_keeps_difference(world: &mut ErpWorld) {
    let tid = world.turno_cerrado_id.expect("turno_cerrado_id");
    let db = world.db.as_ref().expect("db");
    let arq = caja_repo::obtener_arqueo_admin(db, tid)
        .await
        .expect("arqueo despues");
    assert_eq!(arq.diferencia_centavos, world.turno_cerrado_diferencia_antes);
}

#[then("la Boleta de Cuenta Corriente se reabre sin generar egresos en caja")]
async fn then_boleta_reopened_without_cash_outflow(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let bid = world.boleta_id.expect("boleta_id");
    let db = world.db.as_ref().expect("db");
    let (estado, egresos): (String, i64) = db
        .reader()
        .query(move |conn| {
            let est: String = conn.query_row(
                "SELECT estado FROM cc_boletas WHERE id = ?1",
                [bid],
                |r| r.get(0),
            )?;
            let eg: i64 = conn.query_row(
                "SELECT COUNT(*) FROM cc_movimientos WHERE boleta_id = ?1 AND tipo = 'REVERSION' AND turno_id IS NOT NULL",
                [bid],
                |r| r.get(0),
            )?;
            Ok((est, eg))
        })
        .await
        .expect("query boleta/egresos");
    assert_eq!(estado, "ABIERTA");
    assert_eq!(egresos, 0);
}

#[given("un cobro de cuenta corriente asentado en el Ledger")]
async fn given_cc_payment_in_ledger(world: &mut ErpWorld) {
    world.db = None;
    let db = world.ensure_db(30_000).clone();
    ensure_supervisor_user(world).await;
    let uid = create_user(&db, "cajero_ledger", "Pass#1234", None, Role::Caja)
        .await
        .expect("crear cajero_ledger");
    let (_, tok) = authenticate_user(&db, "cajero_ledger", "Pass#1234", 12)
        .await
        .expect("auth cajero_ledger");
    world.caja_cookie = Some(format!("erp_session={tok}"));
    let turno = caja_repo::abrir_turno(&db, uid, 50_000)
        .await
        .expect("abrir turno");
    world.turno_id = Some(turno.id);

    let bid = setup_boleta_abierta(world, 10_000).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/cuentas-corrientes/cobros",
            &cookie,
            json!({
                "idempotency_key": "bdd-cob-ledger",
                "boleta_id": bid,
                "medio": "EFECTIVO",
                "monto_centavos": 10_000
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    world.cc_movimiento_id = val["movimiento_id"].as_i64();
}

#[when(expr = "intenta ejecutar {string} sobre el Ledger de cuentas corrientes")]
async fn when_try_invalid_ledger_action(world: &mut ErpWorld, accion: String) {
    let mov_id = world.cc_movimiento_id.expect("cc_movimiento_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    match accion.as_str() {
        "modificación o borrado directo del Ledger" => {
            let db = world.db.as_ref().expect("db");
            let res = db
                .writer()
                .execute(move |conn| {
                    conn.execute(
                        "UPDATE cc_movimientos SET monto_centavos = 1 WHERE id = ?1",
                        [mov_id],
                    )?;
                    Ok(())
                })
                .await;
            world.db_write_blocked = res.is_err();
        }
        "reversión sin autorización de administrador o PIN válido" => {
            let (st, _) = world
                .post_json(
                    &format!("/caja/cuentas-corrientes/movimientos/{mov_id}/revertir"),
                    &cookie,
                    json!({
                        "idempotency_key": "bdd-rev-no-pin",
                        "motivo": "Sin permiso",
                        "impactar_caja": true
                    }),
                )
                .await;
            world.last_http_status = Some(st);
        }
        "segunda reversión sobre el mismo cobro" => {
            ensure_supervisor_user(world).await;
            let (st1, val1) = world
                .post_json(
                    &format!("/caja/cuentas-corrientes/movimientos/{mov_id}/revertir"),
                    &cookie,
                    json!({
                        "idempotency_key": "bdd-rev-primera",
                        "motivo": "Primera reversión",
                        "impactar_caja": true,
                        "supervisor_auth": { "username": "supervisor", "pin": "4321" }
                    }),
                )
                .await;
            assert_eq!(st1, StatusCode::OK, "primera reversion fallo: {val1}");
            let (st2, _) = world
                .post_json(
                    &format!("/caja/cuentas-corrientes/movimientos/{mov_id}/revertir"),
                    &cookie,
                    json!({
                        "idempotency_key": "bdd-rev-segunda",
                        "motivo": "Segunda reversión",
                        "impactar_caja": true,
                        "supervisor_auth": { "username": "supervisor", "pin": "4321" }
                    }),
                )
                .await;
            world.last_http_status = Some(st2);
        }
        other => panic!("accion_invalida desconocida: {other}"),
    }
}

#[then("la operación sobre el Ledger es rechazada preservando la inmutabilidad")]
async fn then_ledger_operation_rejected(world: &mut ErpWorld) {
    if world.db_write_blocked {
        world.db_write_blocked = false;
        return;
    }
    let st = world.last_http_status.expect("last_http_status");
    assert!(
        st == StatusCode::FORBIDDEN || st == StatusCode::CONFLICT,
        "status inesperado: {st}"
    );
}
