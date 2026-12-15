use axum::http::StatusCode;
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user};
use serde_json::json;

use super::ErpWorld;

async fn ensure_producto_precio(world: &mut ErpWorld, precio_centavos: i64) -> i64 {
    if let Some(pid) = world.producto_id {
        return pid;
    }
    let db = world.ensure_db(5000).clone();
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Producto Caja', 'producto caja', 'UN', 0, 10000, 1000, 5000, 5000, ?1, 1, 1000)",
                [precio_centavos],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear producto caja");
    world.producto_id = Some(pid);
    pid
}

#[given("un operador de caja autenticado en el sistema")]
async fn given_caja_operator_authenticated(world: &mut ErpWorld) {
    world.db = None;
    let db = world.ensure_db(5000).clone();
    create_user(&db, "cajero_bdd", "Pass#1234", None, Role::Caja)
        .await
        .expect("crear cajero_bdd");
    let (_, token) = authenticate_user(&db, "cajero_bdd", "Pass#1234", 12)
        .await
        .expect("autenticar cajero_bdd");
    let cookie = format!("erp_session={token}");
    world.caja_cookie = Some(cookie.clone());
    world.session_cookie = Some(cookie);
}

#[given("el operador posee un Turno de Caja abierto")]
async fn given_operator_has_open_turno(world: &mut ErpWorld) {
    let cookie = world
        .caja_cookie
        .clone()
        .or_else(|| world.session_cookie.clone())
        .expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/turnos/abrir",
            &cookie,
            json!({ "fondo_inicial_centavos": 100_000 }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED);
    world.last_http_status = Some(st);
    world.turno_id = Some(val["id"].as_i64().expect("turno id"));
    world.last_json = Some(val);
}

#[when(expr = "abre un Turno de Caja con un fondo inicial de {int} centavos")]
async fn when_open_turno(world: &mut ErpWorld, fondo_centavos: i64) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/turnos/abrir",
            &cookie,
            json!({ "fondo_inicial_centavos": fondo_centavos }),
        )
        .await;
    world.last_http_status = Some(st);
    if st == StatusCode::CREATED {
        world.turno_id = val["id"].as_i64();
    }
    world.last_json = Some(val);
}

#[then(expr = "el Turno de Caja queda abierto con fondo inicial de {int} centavos")]
fn then_turno_open_with_fund(world: &mut ErpWorld, fondo_centavos: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado"], "ABIERTO");
    assert_eq!(val["fondo_inicial_centavos"], fondo_centavos);
}

#[when(expr = "intenta abrir otro Turno de Caja con un fondo inicial de {int} centavos")]
async fn when_try_open_duplicate_turno(world: &mut ErpWorld, fondo_centavos: i64) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/turnos/abrir",
            &cookie,
            json!({ "fondo_inicial_centavos": fondo_centavos }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la apertura del Turno de Caja es rechazada por turno ya abierto")]
fn then_open_turno_rejected_duplicate(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[when(expr = "intenta confirmar una venta en efectivo por {int} centavos")]
async fn when_try_sale_without_turno(world: &mut ErpWorld, monto_centavos: i64) {
    let prod_id = ensure_producto_precio(world, monto_centavos).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("sin-turno-{monto_centavos}"),
                "descuento_total_bp": 0,
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": monto_centavos }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la venta es rechazada por ausencia de Turno de Caja abierto")]
fn then_sale_rejected_no_turno(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[when(expr = "registra un movimiento manual {string} por {int} centavos con motivo {string}")]
async fn when_register_cash_movement(
    world: &mut ErpWorld,
    tipo: String,
    monto_centavos: i64,
    motivo: String,
) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let (st, val) = world
        .post_json(
            "/caja/turnos/movimientos",
            &cookie,
            json!({
                "turno_id": turno_id,
                "tipo": tipo,
                "monto_centavos": monto_centavos,
                "motivo": motivo
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el movimiento de efectivo queda asentado en el Turno de Caja")]
fn then_cash_movement_recorded(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["turno_id"], world.turno_id.expect("turno_id"));
}

#[when("intenta registrar un retiro de efectivo sin motivo válido")]
async fn when_try_withdrawal_empty_reason(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let (st, val) = world
        .post_json(
            "/caja/turnos/movimientos",
            &cookie,
            json!({
                "turno_id": turno_id,
                "tipo": "RETIRO",
                "monto_centavos": 1000,
                "motivo": "   "
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el movimiento de efectivo es rechazado por datos inválidos")]
fn then_cash_movement_rejected_invalid(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

#[given("existen movimientos de efectivo registrados en el turno")]
async fn given_movements_exist_in_turno(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let (st1, _) = world
        .post_json(
            "/caja/turnos/movimientos",
            &cookie,
            json!({
                "turno_id": turno_id,
                "tipo": "INGRESO",
                "monto_centavos": 25_000,
                "motivo": "Refuerzo de cambio"
            }),
        )
        .await;
    assert_eq!(st1, StatusCode::CREATED);

    let (st2, _) = world
        .post_json(
            "/caja/turnos/movimientos",
            &cookie,
            json!({
                "turno_id": turno_id,
                "tipo": "RETIRO",
                "monto_centavos": 15_000,
                "motivo": "Pago a proveedor gas"
            }),
        )
        .await;
    assert_eq!(st2, StatusCode::CREATED);
}

#[when(expr = "cierra el Turno de Caja declarando un conteo físico de {int} centavos")]
async fn when_close_turno_blind(world: &mut ErpWorld, conteo_centavos: i64) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let (st, val) = world
        .post_json(
            "/caja/turnos/cerrar",
            &cookie,
            json!({
                "turno_id": turno_id,
                "conteo_fisico_centavos": conteo_centavos
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el Turno de Caja queda cerrado de forma inmutable")]
fn then_turno_closed_immutable(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado"], "CERRADO");
}

#[then("la respuesta para el operador omite el saldo teórico")]
fn then_operator_response_omits_theoretical(world: &mut ErpWorld) {
    let val = world.last_json.as_ref().expect("last_json");
    assert!(val.get("saldo_teorico_centavos").is_none());
}

#[then("la respuesta para el operador omite la diferencia de arqueo")]
fn then_operator_response_omits_difference(world: &mut ErpWorld) {
    let val = world.last_json.as_ref().expect("last_json");
    assert!(val.get("diferencia_centavos").is_none());
}

#[given("un Turno de Caja cerrado tras un Arqueo Ciego con diferencia registrada")]
async fn given_closed_turno_with_difference(world: &mut ErpWorld) {
    given_operator_has_open_turno(world).await;
    given_movements_exist_in_turno(world).await;
    when_close_turno_blind(world, 118_000).await;
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
}

#[when("el administrador consulta el detalle del Arqueo Ciego del turno cerrado")]
async fn when_admin_queries_blind_audit(world: &mut ErpWorld) {
    let admin_cookie = world.session_cookie.clone().expect("admin session_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let (st, val) = world
        .get_json(&format!("/admin/caja/turnos/{turno_id}/arqueo"), &admin_cookie)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("visualiza el saldo teórico calculado")]
fn then_admin_sees_theoretical_balance(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["saldo_teorico_centavos"], 110_000);
}

#[then("visualiza la diferencia resultante del arqueo")]
fn then_admin_sees_audit_difference(world: &mut ErpWorld) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["diferencia_centavos"], 8_000);
}

#[when("el operador intenta registrar un retiro sobre el turno cerrado")]
async fn when_try_withdrawal_on_closed_turno(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let (st, _) = world
        .post_json(
            "/caja/turnos/movimientos",
            &cookie,
            json!({
                "turno_id": turno_id,
                "tipo": "RETIRO",
                "monto_centavos": 500,
                "motivo": "Tardío"
            }),
        )
        .await;
    world.closed_op_statuses.push(st);
}

#[when("el operador intenta volver a cerrar el turno cerrado")]
async fn when_try_reclose_closed_turno(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let (st, _) = world
        .post_json(
            "/caja/turnos/cerrar",
            &cookie,
            json!({
                "turno_id": turno_id,
                "conteo_fisico_centavos": 118_000
            }),
        )
        .await;
    world.closed_op_statuses.push(st);
}

#[then("la operación sobre el turno cerrado es rechazada por inmutabilidad")]
fn then_closed_turno_operations_rejected(world: &mut ErpWorld) {
    assert_eq!(world.closed_op_statuses.len(), 2);
    assert!(world
        .closed_op_statuses
        .iter()
        .all(|st| *st == StatusCode::CONFLICT));
}
