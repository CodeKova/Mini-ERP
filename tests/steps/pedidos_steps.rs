use axum::http::StatusCode;
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user};
use rusqlite::params;
use serde_json::{json, Value};

use super::ErpWorld;

async fn crear_producto_pedido(
    world: &mut ErpWorld,
    permite_fraccion: i64,
    stock_mili: i64,
    precio_centavos: i64,
) -> i64 {
    let db = world.ensure_db(5000).clone();
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Producto Pedido', 'producto pedido', 'UN', ?1, ?2, 1000, 5000, 5000, ?3, 1, 1000)",
                params![permite_fraccion, stock_mili, precio_centavos],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear producto pedido");
    world.producto_id = Some(pid);
    pid
}

async fn ensure_producto_pedido(world: &mut ErpWorld) -> i64 {
    if let Some(pid) = world.producto_id {
        return pid;
    }
    crear_producto_pedido(world, 0, 5000, 10_000).await
}

async fn crear_pedido_api(
    world: &ErpWorld,
    cookie: &str,
    producto_id: i64,
    cantidad_mili: i64,
    descuento_bp: i64,
) -> (StatusCode, Value) {
    world
        .post_json(
            "/pos/pedidos",
            cookie,
            json!({
                "items": [{
                    "producto_id": producto_id,
                    "cantidad_mili": cantidad_mili,
                    "descuento_bp": descuento_bp
                }]
            }),
        )
        .await
}

async fn tomar_pedido_api(world: &ErpWorld, cookie: &str, pedido_id: i64, terminal: &str) {
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/tomar"),
            cookie,
            json!({ "terminal_lock_id": terminal }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "tomar pedido falló: {val}");
}

// ============================================================================
// Rule 1: Mostrador POS crea Pedidos POS congelando precios sin reservar stock
// ============================================================================

#[when(expr = "el vendedor crea un Pedido POS por {int} Mili-unidad del producto")]
async fn when_vendedor_crea_pedido(world: &mut ErpWorld, cantidad_mili: i64) {
    let prod_id = ensure_producto_pedido(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, cantidad_mili, 0).await;
    world.pedido_id = val["pedido"]["id"].as_i64();
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "el Pedido POS queda en estado pendiente con precio unitario congelado de {int} centavos")]
fn then_pedido_pendiente_con_precio(world: &mut ErpWorld, precio: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["pedido"]["estado"], "PENDIENTE");
    assert_eq!(val["items"][0]["precio_unitario_centavos"], precio);
}

#[then(expr = "el stock del producto permanece en {int} Mili-unidad sin movimientos")]
async fn then_stock_permanece_sin_movimientos(world: &mut ErpWorld, stock_esperado: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("Database abierta");
    let (stock, movs): (i64, i64) = db
        .reader()
        .query(move |conn| {
            let s: i64 = conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?;
            let m: i64 = conn.query_row(
                "SELECT COUNT(*) FROM stock_movimientos WHERE producto_id = ?1",
                [prod_id],
                |r| r.get(0),
            )?;
            Ok((s, m))
        })
        .await
        .expect("consultar stock y movimientos");
    assert_eq!(stock, stock_esperado);
    assert_eq!(movs, 0);
}

#[when("el vendedor intenta crear un Pedido POS aplicando un descuento superior a su tope")]
async fn when_vendedor_intenta_pedido_con_descuento_excesivo(world: &mut ErpWorld) {
    let prod_id = ensure_producto_pedido(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, 1000, 600).await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la creación del Pedido POS es rechazada por superar el tope de descuento del rol")]
fn then_creacion_rechazada_por_tope(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

#[when(expr = "el vendedor intenta crear un Pedido POS por {int} Mili-unidad del producto")]
async fn when_vendedor_intenta_pedido_fraccionado(world: &mut ErpWorld, cantidad_mili: i64) {
    let prod_id = ensure_producto_pedido(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, cantidad_mili, 0).await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la creación del Pedido POS es rechazada por cantidad fraccionada no permitida")]
fn then_creacion_rechazada_fraccion(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

// ============================================================================
// Rule 2: Toma en Caja, heartbeat y liberación tras diez minutos
// ============================================================================

#[given("existe un Pedido POS pendiente en la cola de Caja")]
async fn given_existe_pedido_pendiente_en_cola(world: &mut ErpWorld) {
    let prod_id = ensure_producto_pedido(world).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, 1000, 0).await;
    assert_eq!(st, StatusCode::CREATED, "crear pedido en cola: {val}");
    world.pedido_id = Some(val["pedido"]["id"].as_i64().expect("pedido id"));
}

#[when("dos terminales de Caja intentan tomar simultáneamente el mismo Pedido POS")]
async fn when_dos_terminales_toman_simultaneamente(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let uri = format!("/caja/pedidos/{pid}/tomar");
    let (r1, r2) = tokio::join!(
        world.post_json(&uri, &cookie, json!({ "terminal_lock_id": "term-A" })),
        world.post_json(&uri, &cookie, json!({ "terminal_lock_id": "term-B" })),
    );
    world.pedido_concurrent_results = vec![r1, r2];
}

#[then("solo una terminal obtiene el bloqueo del Pedido POS en estado en proceso")]
fn then_solo_una_terminal_obtiene_bloqueo(world: &mut ErpWorld) {
    let ok_results: Vec<&Value> = world
        .pedido_concurrent_results
        .iter()
        .filter(|(st, _)| *st == StatusCode::OK)
        .map(|(_, val)| val)
        .collect();
    assert_eq!(ok_results.len(), 1);
    assert_eq!(ok_results[0]["estado"], "EN_PROCESO");
    assert!(!ok_results[0]["terminal_lock_id"].is_null());
}

#[then("la otra terminal recibe un rechazo por pedido ya tomado")]
fn then_otra_terminal_rechazada(world: &mut ErpWorld) {
    let conflict_count = world
        .pedido_concurrent_results
        .iter()
        .filter(|(st, _)| *st == StatusCode::CONFLICT)
        .count();
    assert_eq!(conflict_count, 1);
}

#[given("el Pedido POS está tomado en proceso por la terminal A")]
async fn given_pedido_tomado_terminal_a(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    tomar_pedido_api(world, &cookie, pid, "term-A").await;
}

#[when("la terminal A envía un heartbeat válido antes de cumplirse diez minutos")]
async fn when_terminal_a_envia_heartbeat(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/heartbeat"),
            &cookie,
            json!({ "terminal_lock_id": "term-A" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "heartbeat terminal A: {val}");
}

#[when("otra terminal intenta retomar el Pedido POS antes de diez minutos sin actividad")]
async fn when_otra_terminal_intenta_retomar_vigente(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/liberar-y-retomar"),
            &cookie,
            json!({ "terminal_lock_id": "term-B" }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el intento de retoma es rechazado por bloqueo vigente")]
fn then_retoma_rechazada_bloqueo_vigente(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[when("la terminal A libera voluntariamente el Pedido POS")]
async fn when_terminal_a_libera_voluntariamente(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/liberar"),
            &cookie,
            json!({ "terminal_lock_id": "term-A" }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el Pedido POS vuelve a estado pendiente sin bloqueo de terminal")]
fn then_pedido_vuelve_a_pendiente(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado"], "PENDIENTE");
    assert!(val["terminal_lock_id"].is_null());
}

#[when("transcurren diez minutos sin heartbeat")]
async fn when_transcurren_diez_minutos(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let db = world.db.as_ref().expect("Database abierta");
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE pedidos SET locked_at = locked_at - 601 WHERE id = ?1",
                [pid],
            )?;
            Ok(())
        })
        .await
        .expect("envejecer locked_at");
}

#[when("la terminal B ejecuta retomar el Pedido POS vencido")]
async fn when_terminal_b_retoma_vencido(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/liberar-y-retomar"),
            &cookie,
            json!({ "terminal_lock_id": "term-B" }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el Pedido POS continúa en proceso ahora bloqueado para la terminal B")]
fn then_pedido_en_proceso_terminal_b(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado"], "EN_PROCESO");
    assert_eq!(val["terminal_lock_id"], "term-B");
}

#[when("la terminal B intenta enviar heartbeat sobre el Pedido POS")]
async fn when_terminal_b_intenta_heartbeat(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, _) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/heartbeat"),
            &cookie,
            json!({ "terminal_lock_id": "term-B" }),
        )
        .await;
    world.pedido_op_statuses.push(st);
}

#[when("la terminal B intenta liberar voluntariamente el Pedido POS")]
async fn when_terminal_b_intenta_liberar(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, _) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/liberar"),
            &cookie,
            json!({ "terminal_lock_id": "term-B" }),
        )
        .await;
    world.pedido_op_statuses.push(st);
}

#[then("la operación sobre el bloqueo ajeno es rechazada por conflicto de terminal")]
fn then_operacion_bloqueo_ajeno_rechazada(world: &mut ErpWorld) {
    assert_eq!(world.pedido_op_statuses.len(), 2);
    assert!(world
        .pedido_op_statuses
        .iter()
        .all(|st| *st == StatusCode::CONFLICT));
}

// ============================================================================
// Rule 3: Cobro atómico, precios congelados, idempotencia y PIN supervisor
// ============================================================================

#[given(expr = "un Pedido POS tomado por {int} Mili-unidad a precio congelado de {int} centavos con stock inicial de {int}")]
async fn given_pedido_tomado_precio_congelado(
    world: &mut ErpWorld,
    cantidad_mili: i64,
    precio: i64,
    stock_inicial: i64,
) {
    let prod_id = crear_producto_pedido(world, 0, stock_inicial, precio).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, cantidad_mili, 0).await;
    assert_eq!(st, StatusCode::CREATED);
    let pid = val["pedido"]["id"].as_i64().expect("pedido id");
    tomar_pedido_api(world, &cookie, pid, "term-A").await;
    world.pedido_id = Some(pid);
    world.pedido_base_centavos = Some((cantidad_mili / 1000) * precio);
}

#[given(expr = "el precio de catálogo del producto sube posteriormente a {int} centavos")]
async fn given_precio_catalogo_sube(world: &mut ErpWorld, nuevo_precio: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let db = world.db.as_ref().expect("Database abierta");
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE productos SET precio_venta_centavos = ?1 WHERE id = ?2",
                params![nuevo_precio, prod_id],
            )?;
            Ok(())
        })
        .await
        .expect("subir precio de catálogo");
}

#[when("el operador cobra el Pedido POS en efectivo con idempotency_key único")]
async fn when_operador_cobra_pedido_efectivo(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let total = world.pedido_base_centavos.expect("pedido_base_centavos");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/cobrar"),
            &cookie,
            json!({
                "idempotency_key": "bdd-pedido-cobro-1",
                "terminal_lock_id": "term-A",
                "descuento_total_bp": 0,
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": total }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.venta_id = val["venta_id"].as_i64();
    world.last_json = Some(val);
}

#[then(expr = "la venta queda confirmada por {int} centavos")]
fn then_venta_confirmada_por_monto(world: &mut ErpWorld, monto: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["total_centavos"], monto);
}

#[then("el Pedido POS pasa a estado cobrado")]
async fn then_pedido_pasa_a_cobrado(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let db = world.db.as_ref().expect("Database abierta");
    let estado: String = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado FROM pedidos WHERE id = ?1",
                [pid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("consultar estado pedido");
    assert_eq!(estado, "COBRADO");
}

#[given("un Pedido POS ya cobrado mediante un idempotency_key determinado")]
async fn given_pedido_ya_cobrado_con_key(world: &mut ErpWorld) {
    let prod_id = crear_producto_pedido(world, 0, 5000, 10_000).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, 1000, 0).await;
    assert_eq!(st, StatusCode::CREATED);
    let pid = val["pedido"]["id"].as_i64().expect("pedido id");
    tomar_pedido_api(world, &cookie, pid, "term-A").await;

    let payload = json!({
        "idempotency_key": "bdd-idem-key-1",
        "terminal_lock_id": "term-A",
        "descuento_total_bp": 0,
        "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 10_000 }]
    });
    let (st_cobro, val_cobro) = world
        .post_json(&format!("/caja/pedidos/{pid}/cobrar"), &cookie, payload.clone())
        .await;
    assert_eq!(st_cobro, StatusCode::OK, "cobro inicial: {val_cobro}");

    world.pedido_id = Some(pid);
    world.venta_id = val_cobro["venta_id"].as_i64();
    world.stock_antes = Some(4000);
    world.last_pedido_cobro_payload = Some(payload);
}

#[when("se reintenta cobrar el mismo Pedido POS con idéntico idempotency_key")]
async fn when_reintenta_cobrar_mismo_key(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let payload = world
        .last_pedido_cobro_payload
        .clone()
        .expect("last_pedido_cobro_payload");
    let (st, val) = world
        .post_json(&format!("/caja/pedidos/{pid}/cobrar"), &cookie, payload)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[when("otra terminal intenta cobrar el mismo Pedido POS con un idempotency_key diferente")]
async fn when_otra_terminal_cobra_key_diferente(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/cobrar"),
            &cookie,
            json!({
                "idempotency_key": "bdd-idem-key-distinto",
                "terminal_lock_id": "term-B",
                "descuento_total_bp": 0,
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 10_000 }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el segundo cobro del Pedido POS es rechazado por conflicto")]
fn then_segundo_cobro_rechazado_conflicto(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[given(expr = "un Pedido POS tomado en proceso por {int} centavos base")]
async fn given_pedido_tomado_por_base(world: &mut ErpWorld, base_centavos: i64) {
    let prod_id = crear_producto_pedido(world, 0, 5000, base_centavos).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, 1000, 0).await;
    assert_eq!(st, StatusCode::CREATED);
    let pid = val["pedido"]["id"].as_i64().expect("pedido id");
    tomar_pedido_api(world, &cookie, pid, "term-A").await;
    world.pedido_id = Some(pid);
    world.pedido_base_centavos = Some(base_centavos);
}

#[when(expr = "el operador cobra el Pedido POS aplicando un descuento adicional de {int} Basis Points con PIN correcto")]
async fn when_cobra_pedido_con_descuento_y_pin(world: &mut ErpWorld, descuento_bp: i64) {
    let pid = world.pedido_id.expect("pedido_id");
    let base = world.pedido_base_centavos.expect("pedido_base_centavos");
    let neto = base - (base * descuento_bp) / 10_000;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/cobrar"),
            &cookie,
            json!({
                "idempotency_key": format!("bdd-pedido-pin-{descuento_bp}"),
                "terminal_lock_id": "term-A",
                "descuento_total_bp": descuento_bp,
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": neto }],
                "supervisor_auth": { "username": "supervisor", "pin": "4321" }
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la venta del Pedido POS queda confirmada con el descuento autorizado registrado")]
fn then_venta_pedido_con_descuento_autorizado(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(
        val["autorizado_por_id"],
        world.supervisor_user_id.expect("supervisor_user_id")
    );
}

// ============================================================================
// Rule 4: Cancelación de Pedidos POS respeta roles y titularidad del bloqueo
// ============================================================================

#[given("un Pedido POS pendiente creado por ese vendedor")]
async fn given_pedido_pendiente_de_ese_vendedor(world: &mut ErpWorld) {
    let prod_id = crear_producto_pedido(world, 0, 5000, 10_000).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, 1000, 0).await;
    assert_eq!(st, StatusCode::CREATED);
    world.pedido_id = Some(val["pedido"]["id"].as_i64().expect("pedido id"));
    world.stock_antes = Some(5000);
}

#[when("el vendedor cancela su Pedido POS pendiente")]
async fn when_vendedor_cancela_pendiente(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(&format!("/pos/pedidos/{pid}/cancelar"), &cookie, json!({}))
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el Pedido POS pasa a estado cancelado sin afectar stock")]
async fn then_pedido_cancelado_sin_afectar_stock(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado"], "CANCELADO");
    then_stock_permanece_sin_movimientos(world, world.stock_antes.unwrap_or(5000)).await;
}

#[given(expr = "un Pedido POS en estado {string}")]
async fn given_pedido_en_estado(world: &mut ErpWorld, estado_pedido: String) {
    let db = world.ensure_db(5000).clone();

    create_user(&db, "vendedor_cancel", "Pass#1234", None, Role::Caja)
        .await
        .expect("crear vendedor_cancel");
    let (_, vend_tok) = authenticate_user(&db, "vendedor_cancel", "Pass#1234", 12)
        .await
        .expect("autenticar vendedor_cancel");
    let vend_cookie = format!("erp_session={vend_tok}");

    create_user(&db, "cajero_cancel", "Pass#1234", None, Role::Caja)
        .await
        .expect("crear cajero_cancel");
    let (_, caja_tok) = authenticate_user(&db, "cajero_cancel", "Pass#1234", 12)
        .await
        .expect("autenticar cajero_cancel");
    let caja_cookie = format!("erp_session={caja_tok}");

    let (st_turno, _) = world
        .post_json(
            "/caja/turnos/abrir",
            &caja_cookie,
            json!({ "fondo_inicial_centavos": 50_000 }),
        )
        .await;
    assert_eq!(st_turno, StatusCode::CREATED);

    world.vendedor_cookie = Some(vend_cookie.clone());
    world.caja_cookie = Some(caja_cookie.clone());

    let prod_id = crear_producto_pedido(world, 0, 5000, 10_000).await;
    let (st_crea, val_crea) = crear_pedido_api(world, &vend_cookie, prod_id, 1000, 0).await;
    assert_eq!(st_crea, StatusCode::CREATED);
    let pid = val_crea["pedido"]["id"].as_i64().expect("pedido id");
    world.pedido_id = Some(pid);

    match estado_pedido.as_str() {
        "tomado en proceso por caja" | "tomado en proceso vigente" => {
            tomar_pedido_api(world, &caja_cookie, pid, "term-A").await;
        }
        "ya cobrado" => {
            tomar_pedido_api(world, &caja_cookie, pid, "term-A").await;
            let (st_cobro, val_cobro) = world
                .post_json(
                    &format!("/caja/pedidos/{pid}/cobrar"),
                    &caja_cookie,
                    json!({
                        "idempotency_key": "bdd-cancel-cobrado",
                        "terminal_lock_id": "term-A",
                        "descuento_total_bp": 0,
                        "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 10_000 }]
                    }),
                )
                .await;
            assert_eq!(st_cobro, StatusCode::OK, "cobrar pedido: {val_cobro}");
        }
        other => panic!("estado_pedido desconocido: {other}"),
    }
}

#[when(expr = "un {string} intenta cancelar ese Pedido POS")]
async fn when_actor_intenta_cancelar(world: &mut ErpWorld, actor: String) {
    let pid = world.pedido_id.expect("pedido_id");
    let (st, val) = match actor.as_str() {
        "vendedor dueño" => {
            let cookie = world.vendedor_cookie.clone().expect("vendedor_cookie");
            world
                .post_json(&format!("/pos/pedidos/{pid}/cancelar"), &cookie, json!({}))
                .await
        }
        "otra terminal de caja" => {
            let cookie = world.caja_cookie.clone().expect("caja_cookie");
            world
                .post_json(
                    &format!("/caja/pedidos/{pid}/cancelar"),
                    &cookie,
                    json!({ "terminal_lock_id": "term-B" }),
                )
                .await
        }
        "operador de caja" => {
            let cookie = world.caja_cookie.clone().expect("caja_cookie");
            world
                .post_json(
                    &format!("/caja/pedidos/{pid}/cancelar"),
                    &cookie,
                    json!({ "terminal_lock_id": "term-A" }),
                )
                .await
        }
        other => panic!("actor desconocido: {other}"),
    };
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la cancelación del Pedido POS es rechazada")]
async fn then_cancelacion_rechazada(world: &mut ErpWorld) {
    assert!(
        matches!(
            world.last_http_status,
            Some(StatusCode::FORBIDDEN | StatusCode::CONFLICT)
        ),
        "status inesperado: {:?}",
        world.last_http_status
    );
    let pid = world.pedido_id.expect("pedido_id");
    let db = world.db.as_ref().expect("Database abierta");
    let estado: String = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado FROM pedidos WHERE id = ?1",
                [pid],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("consultar estado pedido");
    assert_ne!(estado, "CANCELADO");
}

#[given("un Pedido POS tomado en proceso por otra terminal con diez minutos sin actividad")]
async fn given_pedido_abandonado_otra_terminal(world: &mut ErpWorld) {
    let prod_id = crear_producto_pedido(world, 0, 5000, 10_000).await;
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = crear_pedido_api(world, &cookie, prod_id, 1000, 0).await;
    assert_eq!(st, StatusCode::CREATED);
    let pid = val["pedido"]["id"].as_i64().expect("pedido id");
    tomar_pedido_api(world, &cookie, pid, "term-A").await;

    let db = world.db.as_ref().expect("Database abierta");
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE pedidos SET locked_at = locked_at - 601 WHERE id = ?1",
                [pid],
            )?;
            Ok(())
        })
        .await
        .expect("envejecer locked_at");

    world.pedido_id = Some(pid);
}

#[when("el operador de caja cancela el Pedido POS abandonado")]
async fn when_operador_cancela_abandonado(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pid}/cancelar"),
            &cookie,
            json!({ "terminal_lock_id": "term-B" }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el Pedido POS pasa a estado cancelado sin bloqueo activo")]
fn then_pedido_cancelado_sin_bloqueo(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado"], "CANCELADO");
    assert!(val["terminal_lock_id"].is_null());
}

// ============================================================================
// Edición de Pedido POS tomado en panel POS con bloqueo y precios congelados
// ============================================================================

async fn crear_segundo_producto_pedido(
    world: &mut ErpWorld,
    precio_centavos: i64,
) -> i64 {
    let db = world.ensure_db(5000).clone();
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Segundo Producto Pedido', 'segundo producto pedido', 'UN', 0, 5000, 1000, 3000, 5000, ?1, 1, 1000)",
                params![precio_centavos],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear segundo producto pedido");
    world.segundo_producto_id = Some(pid);
    pid
}

#[given(expr = "existe un segundo producto activo con precio vigente de {int} centavos")]
async fn given_segundo_producto_activo(world: &mut ErpWorld, precio_centavos: i64) {
    crear_segundo_producto_pedido(world, precio_centavos).await;
}

#[when(expr = "la terminal A edita el Pedido POS ajustando el ítem original a {int} Mili-unidad")]
async fn when_terminal_a_edita_item_original(world: &mut ErpWorld, nueva_cantidad_mili: i64) {
    let pid = world.pedido_id.expect("pedido_id");
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .put_json(
            &format!("/caja/pedidos/{pid}/items"),
            &cookie,
            json!({
                "terminal_lock_id": "term-A",
                "items": [{
                    "producto_id": prod_id,
                    "cantidad_mili": nueva_cantidad_mili,
                    "descuento_bp": 0
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "editar ítem original: {val}");
    world.pedido_edit_qty_original = Some(nueva_cantidad_mili);
    world.pedido_base_centavos = val["pedido"]["total_centavos"].as_i64();
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[when(expr = "la terminal A suma {int} Mili-unidad del segundo producto al Pedido POS")]
async fn when_terminal_a_suma_segundo_producto(world: &mut ErpWorld, cantidad_mili: i64) {
    let pid = world.pedido_id.expect("pedido_id");
    let prod_id = world.producto_id.expect("producto_id");
    let seg_id = world.segundo_producto_id.expect("segundo_producto_id");
    let qty_orig = world.pedido_edit_qty_original.unwrap_or(1000);
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .put_json(
            &format!("/caja/pedidos/{pid}/items"),
            &cookie,
            json!({
                "terminal_lock_id": "term-A",
                "items": [
                    { "producto_id": prod_id, "cantidad_mili": qty_orig, "descuento_bp": 0 },
                    { "producto_id": seg_id, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }
                ]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "sumar segundo producto: {val}");
    world.pedido_base_centavos = val["pedido"]["total_centavos"].as_i64();
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "el total del Pedido POS queda en {int} centavos")]
fn then_total_pedido_queda_en(world: &mut ErpWorld, esperado: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["pedido"]["total_centavos"].as_i64(), Some(esperado));
}

#[then(expr = "el ítem original del Pedido POS conserva {int} centavos congelados")]
fn then_item_original_conserva_precio(world: &mut ErpWorld, precio_esperado: i64) {
    let prod_id = world.producto_id.expect("producto_id");
    let val = world.last_json.as_ref().expect("last_json");
    let item = val["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|i| i["producto_id"].as_i64() == Some(prod_id))
        .expect("ítem original en respuesta");
    assert_eq!(
        item["precio_unitario_centavos"].as_i64(),
        Some(precio_esperado)
    );
}

#[then(expr = "el nuevo ítem del Pedido POS registra precio unitario de {int} centavos")]
fn then_nuevo_item_registra_precio(world: &mut ErpWorld, precio_esperado: i64) {
    let seg_id = world.segundo_producto_id.expect("segundo_producto_id");
    let val = world.last_json.as_ref().expect("last_json");
    let item = val["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|i| i["producto_id"].as_i64() == Some(seg_id))
        .expect("nuevo ítem en respuesta");
    assert_eq!(
        item["precio_unitario_centavos"].as_i64(),
        Some(precio_esperado)
    );
}

#[then(expr = "el Pedido POS conserva {int} Mili-unidad con total de {int} centavos")]
async fn then_pedido_conserva_cantidad_y_total(
    world: &mut ErpWorld,
    cantidad_esperada: i64,
    total_esperado: i64,
) {
    let pid = world.pedido_id.expect("pedido_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world.get_json(&format!("/caja/pedidos/{pid}"), &cookie).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(val["pedido"]["total_centavos"].as_i64(), Some(total_esperado));
    assert_eq!(
        val["items"][0]["cantidad_mili"].as_i64(),
        Some(cantidad_esperada)
    );
}

#[when("la terminal B intenta editar el Pedido POS tomado por la terminal A")]
async fn when_terminal_b_intenta_editar(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .put_json(
            &format!("/caja/pedidos/{pid}/items"),
            &cookie,
            json!({
                "terminal_lock_id": "term-B",
                "items": [{ "producto_id": prod_id, "cantidad_mili": 2000, "descuento_bp": 0 }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la edición del Pedido POS es rechazada por terminal no autorizada")]
fn then_edicion_rechazada_terminal_no_autorizada(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[when("la terminal A intenta editar el Pedido POS ya cobrado")]
async fn when_terminal_a_intenta_editar_cobrado(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .put_json(
            &format!("/caja/pedidos/{pid}/items"),
            &cookie,
            json!({
                "terminal_lock_id": "term-A",
                "items": [{ "producto_id": prod_id, "cantidad_mili": 2000, "descuento_bp": 0 }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la edición del Pedido POS es rechazada por estado incompatible")]
fn then_edicion_rechazada_estado_incompatible(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[when(expr = "la terminal A intenta editar el Pedido POS con {int} Mili-unidad del producto")]
async fn when_terminal_a_intenta_editar_fraccionado(world: &mut ErpWorld, cantidad_mili: i64) {
    let pid = world.pedido_id.expect("pedido_id");
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .put_json(
            &format!("/caja/pedidos/{pid}/items"),
            &cookie,
            json!({
                "terminal_lock_id": "term-A",
                "items": [{ "producto_id": prod_id, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[when("la terminal A intenta agregar el producto de precio cero al Pedido POS")]
async fn when_terminal_a_intenta_agregar_precio_cero(world: &mut ErpWorld) {
    let pid = world.pedido_id.expect("pedido_id");
    let cero_id = world.producto_id.expect("producto_id precio cero");
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (get_st, detalle) = world.get_json(&format!("/caja/pedidos/{pid}"), &cookie).await;
    assert_eq!(get_st, StatusCode::OK, "obtener pedido: {detalle}");
    let prod_orig_id = detalle["items"][0]["producto_id"]
        .as_i64()
        .expect("producto original del pedido");
    let (st, val) = world
        .put_json(
            &format!("/caja/pedidos/{pid}/items"),
            &cookie,
            json!({
                "terminal_lock_id": "term-A",
                "items": [
                    { "producto_id": prod_orig_id, "cantidad_mili": 1000, "descuento_bp": 0 },
                    { "producto_id": cero_id, "cantidad_mili": 1000, "descuento_bp": 0 }
                ]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("la edición del Pedido POS es rechazada por datos inválidos")]
fn then_edicion_rechazada_datos_invalidos(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

#[then("la vista incluye controles para editar un Pedido POS tomado en panel")]
fn then_vista_incluye_controles_edicion_pedido(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains("id=\"pos-editando-pedido-banner\""),
        "falta #pos-editando-pedido-banner en /pos/panel"
    );
    assert!(
        html.contains("id=\"pos-guardar-pedido-btn\""),
        "falta #pos-guardar-pedido-btn en /pos/panel"
    );
    assert!(
        html.contains("id=\"pos-liberar-pedido-btn\""),
        "falta #pos-liberar-pedido-btn en /pos/panel"
    );
}
