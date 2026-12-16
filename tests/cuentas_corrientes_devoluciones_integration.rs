use axum::body::Body;
use axum::http::header::{ACCEPT, CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

use erp_mini::auth::password::hash_secret;
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, SESSION_COOKIE_NAME};
use erp_mini::config::Config;
use erp_mini::db::{caja_repo, cc_repo, Database};
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;

struct TestHarness {
    _dir: TempDir,
    db: Database,
    app: axum::Router,
    caja_cookie: String,
    admin_cookie: String,
    caja_id: i64,
    prod_a_id: i64,
    prod_b_id: i64,
    cuenta_tx_id: i64,
}

async fn setup_harness() -> TestHarness {
    let dir = TempDir::new().unwrap();
    let db = Database::open(dir.path().join("cc_dev_int.db"), 5000).unwrap();
    let pass_hash = hash_secret("pass123").unwrap();
    let pin_hash = hash_secret("4321").unwrap();

    let (prod_a_id, prod_b_id, cuenta_tx_id) = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                 VALUES ('cajero1', ?1, 'CAJA', 1, 100)",
                [&pass_hash],
            )?;
            conn.execute(
                "INSERT INTO usuarios (username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
                 VALUES ('admin1', ?1, ?2, 'ADMIN', 1, 100)",
                rusqlite::params![&pass_hash, &pin_hash],
            )?;
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, precio_venta_centavos, costo_neto_centavos, activo, creado_ts)
                 VALUES ('Producto A', 'producto a', 'UN', 0, 5000, 1000, 10000, 5000, 1, 100)",
                [],
            )?;
            let pa = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, precio_venta_centavos, costo_neto_centavos, activo, creado_ts)
                 VALUES ('Producto B', 'producto b', 'UN', 0, 5000, 1000, 15000, 7000, 1, 100)",
                [],
            )?;
            let pb = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cuentas_transferencia (nombre, alias_o_cbu, activa) VALUES ('MercadoPago', 'mp.comercio', 1)",
                [],
            )?;
            let ctx = conn.last_insert_rowid();
            Ok((pa, pb, ctx))
        })
        .await
        .unwrap();

    let (caja_user, caja_tok) = authenticate_user(&db, "cajero1", "pass123", 12)
        .await
        .unwrap();
    let (_admin_user, admin_tok) = authenticate_user(&db, "admin1", "pass123", 12)
        .await
        .unwrap();

    let config = Config {
        db_path: dir.path().join("cc_dev_int.db"),
        cookie_secure: false,
        ..Default::default()
    };
    let templates = TemplateEngine::new().unwrap();
    let app = build_router(AppState::new(db.clone(), config, templates));

    TestHarness {
        _dir: dir,
        db,
        app,
        caja_cookie: format!("{SESSION_COOKIE_NAME}={caja_tok}"),
        admin_cookie: format!("{SESSION_COOKIE_NAME}={admin_tok}"),
        caja_id: caja_user.user_id,
        prod_a_id,
        prod_b_id,
        cuenta_tx_id,
    }
}

async fn post_json(app: &axum::Router, uri: &str, cookie: &str, body: Value) -> (StatusCode, Value) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header(COOKIE, cookie)
                .header(CONTENT_TYPE, "application/json")
                .header(ACCEPT, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice::<Value>(&bytes)
        .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes).to_string() }));
    (status, parsed)
}

async fn get_json(app: &axum::Router, uri: &str, cookie: &str) -> (StatusCode, Value) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .header(COOKIE, cookie)
                .header(ACCEPT, "application/json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let parsed = serde_json::from_slice::<Value>(&bytes)
        .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes).to_string() }));
    (status, parsed)
}

#[tokio::test]
async fn cuentas_corrientes_flujo_completo_ledger_reversion_y_turnos() {
    let h = setup_harness().await;
    let turno1 = caja_repo::abrir_turno(&h.db, h.caja_id, 10_000)
        .await
        .unwrap();

    // Venta CC sin cliente_id -> 422
    let (st_no_cli, _) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-no-cli",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "CUENTA_CORRIENTE", "monto_centavos": 10_000 }]
        }),
    )
    .await;
    assert_eq!(st_no_cli, StatusCode::UNPROCESSABLE_ENTITY);

    // Crear clientes (activo con límite 50_000, activo con límite 10_000, inactivo)
    let (st_c1, c1) = post_json(
        &h.app,
        "/caja/clientes",
        &h.caja_cookie,
        json!({ "nombre": "Cli Tope Alto", "documento": "10001", "limite_credito_centavos": 50_000 }),
    )
    .await;
    assert_eq!(st_c1, StatusCode::CREATED);
    let cli1_id = c1["id"].as_i64().unwrap();

    let (_, c2) = post_json(
        &h.app,
        "/caja/clientes",
        &h.caja_cookie,
        json!({ "nombre": "Cli Tope Bajo", "documento": "10002", "limite_credito_centavos": 10_000 }),
    )
    .await;
    let cli2_id = c2["id"].as_i64().unwrap();

    let (_, c3) = post_json(
        &h.app,
        "/caja/clientes",
        &h.caja_cookie,
        json!({ "nombre": "Cli Inactivo", "documento": "10003", "limite_credito_centavos": 50_000 }),
    )
    .await;
    let cli3_id = c3["id"].as_i64().unwrap();
    cc_repo::desactivar_cliente(&h.db, cli3_id).await.unwrap();

    // Cliente inactivo rechazado (422)
    let (st_inact, _) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-cli-inact",
            "cliente_id": cli3_id,
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "CUENTA_CORRIENTE", "monto_centavos": 10_000 }]
        }),
    )
    .await;
    assert_eq!(st_inact, StatusCode::UNPROCESSABLE_ENTITY);

    // Exceso de límite con PIN incorrecto -> 403; con PIN correcto -> 200
    let (st_pin_mal, _) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-lim-pin",
            "cliente_id": cli2_id,
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 2000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "CUENTA_CORRIENTE", "monto_centavos": 20_000 }],
            "supervisor_auth": { "username": "admin1", "pin": "0000" }
        }),
    )
    .await;
    assert_eq!(st_pin_mal, StatusCode::FORBIDDEN);

    let (st_pin_ok, v_lim) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-lim-pin-ok",
            "cliente_id": cli2_id,
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 2000, "descuento_bp": 0 }],
            "pagos": [
                { "medio": "EFECTIVO", "monto_centavos": 5_000 },
                { "medio": "CUENTA_CORRIENTE", "monto_centavos": 15_000 }
            ],
            "supervisor_auth": { "username": "admin1", "pin": "4321" }
        }),
    )
    .await;
    assert_eq!(st_pin_ok, StatusCode::CREATED);
    assert!(v_lim["boleta_cc_id"].as_i64().is_some());

    // Venta combinada 20_000 (5_000 EFECTIVO + 15_000 CC) para cli1
    let (st_comb, v_comb) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-comb-1",
            "cliente_id": cli1_id,
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 2000, "descuento_bp": 0 }],
            "pagos": [
                { "medio": "EFECTIVO", "monto_centavos": 5_000 },
                { "medio": "CUENTA_CORRIENTE", "monto_centavos": 15_000 }
            ]
        }),
    )
    .await;
    assert_eq!(st_comb, StatusCode::CREATED);
    let boleta_id = v_comb["boleta_cc_id"].as_i64().unwrap();

    // Cobro parcial efectivo 8_000
    let (st_cob1, cob1) = post_json(
        &h.app,
        "/caja/cuentas-corrientes/cobros",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-cob-1",
            "boleta_id": boleta_id,
            "medio": "EFECTIVO",
            "monto_centavos": 8_000
        }),
    )
    .await;
    assert_eq!(st_cob1, StatusCode::OK);
    assert_eq!(cob1["saldo_restante_centavos"], 7_000);
    let mov_ef_id = cob1["movimiento_id"].as_i64().unwrap();

    // Idempotencia y conflicto de cobro
    let (st_rep, cob_rep) = post_json(
        &h.app,
        "/caja/cuentas-corrientes/cobros",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-cob-1",
            "boleta_id": boleta_id,
            "medio": "EFECTIVO",
            "monto_centavos": 8_000
        }),
    )
    .await;
    assert_eq!(st_rep, StatusCode::OK);
    assert_eq!(cob_rep["reused"], true);

    let (st_conf, _) = post_json(
        &h.app,
        "/caja/cuentas-corrientes/cobros",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-cob-1",
            "boleta_id": boleta_id,
            "medio": "EFECTIVO",
            "monto_centavos": 5_000
        }),
    )
    .await;
    assert_eq!(st_conf, StatusCode::CONFLICT);

    // Monto superior al saldo -> 422
    let (st_sup, _) = post_json(
        &h.app,
        "/caja/cuentas-corrientes/cobros",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-cob-sup",
            "boleta_id": boleta_id,
            "medio": "EFECTIVO",
            "monto_centavos": 9_000
        }),
    )
    .await;
    assert_eq!(st_sup, StatusCode::UNPROCESSABLE_ENTITY);

    // Cobro restante por transferencia (7_000) -> cancela boleta, emite CANCELACION_CC
    let (st_cob2, cob2) = post_json(
        &h.app,
        "/caja/cuentas-corrientes/cobros",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-cob-2",
            "boleta_id": boleta_id,
            "medio": "TRANSFERENCIA",
            "monto_centavos": 7_000,
            "cuenta_destino_id": h.cuenta_tx_id,
            "estado_transferencia": "VERIFICADA",
            "referencia_corta": "TX-7000"
        }),
    )
    .await;
    assert_eq!(st_cob2, StatusCode::OK);
    assert_eq!(cob2["estado_boleta"], "CANCELADA");
    assert!(cob2["comprobante_cancelacion_id"].as_i64().is_some());

    // Cobro sobre boleta ya cancelada -> 409
    let (st_canc, _) = post_json(
        &h.app,
        "/caja/cuentas-corrientes/cobros",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-cob-canc",
            "boleta_id": boleta_id,
            "medio": "EFECTIVO",
            "monto_centavos": 100
        }),
    )
    .await;
    assert_eq!(st_canc, StatusCode::CONFLICT);

    // Cerrar turno1: fondo 10_000 + v_lim ef 5_000 + v_comb ef 5_000 + cob1 8_000 = 28_000 (transferencia excluida)
    caja_repo::cerrar_turno_ciego(&h.db, turno1.id, h.caja_id, Role::Caja, 28_000)
        .await
        .unwrap();
    let arq1_antes = caja_repo::obtener_arqueo_admin(&h.db, turno1.id)
        .await
        .unwrap();
    assert_eq!(arq1_antes.saldo_teorico_centavos, Some(28_000));
    assert_eq!(arq1_antes.diferencia_centavos, Some(0));

    // Reversión contable (sin impacto en caja) por ADMIN sobre cobro en efectivo del turno cerrado
    let (st_rev, rev) = post_json(
        &h.app,
        &format!("/caja/cuentas-corrientes/movimientos/{mov_ef_id}/revertir"),
        &h.admin_cookie,
        json!({
            "idempotency_key": "int-rev-1",
            "motivo": "Corrección contable",
            "impactar_caja": false
        }),
    )
    .await;
    assert_eq!(st_rev, StatusCode::OK);
    assert_eq!(rev["estado_boleta"], "ABIERTA");
    assert_eq!(rev["saldo_pendiente_centavos"], 8_000);
    assert_eq!(rev["comprobantes_anulados"], 1);

    // El turno cerrado no muta
    let arq1_despues = caja_repo::obtener_arqueo_admin(&h.db, turno1.id)
        .await
        .unwrap();
    assert_eq!(arq1_despues.saldo_teorico_centavos, Some(28_000));
    assert_eq!(arq1_despues.diferencia_centavos, Some(0));

    // Segunda reversión -> 409
    let (st_rev2, _) = post_json(
        &h.app,
        &format!("/caja/cuentas-corrientes/movimientos/{mov_ef_id}/revertir"),
        &h.admin_cookie,
        json!({
            "idempotency_key": "int-rev-2",
            "motivo": "Doble",
            "impactar_caja": false
        }),
    )
    .await;
    assert_eq!(st_rev2, StatusCode::CONFLICT);

    // Estado de cuenta del cliente refleja boleta abierta nuevamente
    let (st_ec, ec) = get_json(
        &h.app,
        &format!("/caja/cuentas-corrientes/clientes/{cli1_id}"),
        &h.caja_cookie,
    )
    .await;
    assert_eq!(st_ec, StatusCode::OK);
    assert_eq!(ec["cliente"]["deuda_abierta_centavos"], 8_000);
}

#[tokio::test]
async fn devoluciones_efectivo_reduccion_cc_cambio_y_validaciones() {
    let h = setup_harness().await;

    // Sin turno abierto -> reintegro en efectivo rechazado (422)
    let (st_no_turno, _) = post_json(
        &h.app,
        "/caja/devoluciones",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-dev-noturno",
            "destino_monetario": "EFECTIVO_CAJA",
            "motivo": "Sin turno",
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000 }],
            "supervisor_auth": { "username": "admin1", "pin": "4321" }
        }),
    )
    .await;
    assert_eq!(st_no_turno, StatusCode::UNPROCESSABLE_ENTITY);

    let turno = caja_repo::abrir_turno(&h.db, h.caja_id, 10_000)
        .await
        .unwrap();

    // Venta original de 2000 mili de prod_a (20_000)
    let (st_v, v) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-v-dev",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 2000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 20_000 }]
        }),
    )
    .await;
    assert_eq!(st_v, StatusCode::CREATED);
    let venta_id = v["venta_id"].as_i64().unwrap();

    // Devolución parcial 1000 mili en efectivo (10_000)
    let (st_d1, d1) = post_json(
        &h.app,
        "/caja/devoluciones",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-dev-1",
            "venta_id": venta_id,
            "destino_monetario": "EFECTIVO_CAJA",
            "motivo": "Producto fallado",
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000 }]
        }),
    )
    .await;
    assert_eq!(st_d1, StatusCode::OK);
    assert_eq!(d1["monto_centavos"], 10_000);

    // Idempotencia y conflicto
    let (st_d1_rep, d1_rep) = post_json(
        &h.app,
        "/caja/devoluciones",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-dev-1",
            "venta_id": venta_id,
            "destino_monetario": "EFECTIVO_CAJA",
            "motivo": "Producto fallado",
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000 }]
        }),
    )
    .await;
    assert_eq!(st_d1_rep, StatusCode::OK);
    assert_eq!(d1_rep["reused"], true);

    let (st_d1_conf, _) = post_json(
        &h.app,
        "/caja/devoluciones",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-dev-1",
            "venta_id": venta_id,
            "destino_monetario": "EFECTIVO_CAJA",
            "motivo": "Otro motivo",
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000 }]
        }),
    )
    .await;
    assert_eq!(st_d1_conf, StatusCode::CONFLICT);

    // Cambio atómico de los 1000 mili restantes (10_000) por prod_b (15_000) abonando diferencia 5_000
    let (st_cam, cam) = post_json(
        &h.app,
        "/caja/devoluciones",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-dev-cambio",
            "venta_id": venta_id,
            "destino_monetario": "CAMBIO",
            "motivo": "Cambio por modelo superior",
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000 }],
            "cambio_venta": {
                "items_nuevos": [{ "producto_id": h.prod_b_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos_diferencia": [{ "medio": "EFECTIVO", "monto_centavos": 5_000 }]
            }
        }),
    )
    .await;
    assert_eq!(st_cam, StatusCode::OK);
    assert!(cam["venta_cambio_id"].as_i64().is_some());
    assert_eq!(cam["diferencia_cambio_centavos"], 5_000);

    // Devolución sin venta_id sin PIN -> 403; con PIN -> 200
    let (st_sin_pin, _) = post_json(
        &h.app,
        "/caja/devoluciones",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-dev-sinv-no",
            "destino_monetario": "EFECTIVO_CAJA",
            "motivo": "Sin ticket",
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000 }]
        }),
    )
    .await;
    assert_eq!(st_sin_pin, StatusCode::FORBIDDEN);

    let (st_con_pin, _) = post_json(
        &h.app,
        "/caja/devoluciones",
        &h.caja_cookie,
        json!({
            "idempotency_key": "int-dev-sinv-ok",
            "destino_monetario": "EFECTIVO_CAJA",
            "motivo": "Sin ticket autorizado",
            "items": [{ "producto_id": h.prod_a_id, "cantidad_mili": 1000 }],
            "supervisor_auth": { "username": "admin1", "pin": "4321" }
        }),
    )
    .await;
    assert_eq!(st_con_pin, StatusCode::OK);

    // Verificar arqueo del turno: 10_000 + 20_000 - 10_000 + 5_000 - 10_000 = 15_000
    caja_repo::cerrar_turno_ciego(&h.db, turno.id, h.caja_id, Role::Caja, 15_000)
        .await
        .unwrap();
    let arq = caja_repo::obtener_arqueo_admin(&h.db, turno.id)
        .await
        .unwrap();
    assert_eq!(arq.saldo_teorico_centavos, Some(15_000));
    assert_eq!(arq.diferencia_centavos, Some(0));
}
