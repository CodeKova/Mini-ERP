use axum::body::Body;
use axum::http::{header::COOKIE, Method, Request, StatusCode};
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

use erp_mini::auth::password::hash_secret;
use erp_mini::auth::session::{authenticate_user, SESSION_COOKIE_NAME};
use erp_mini::config::Config;
use erp_mini::db::Database;
use erp_mini::domain::ventas::LEYENDA_DOCUMENTO_INTERNO;
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;

struct TestHarness {
    _dir: TempDir,
    db: Database,
    app: axum::Router,
    caja_cookie: String,
    admin_cookie: String,
    admin_id: i64,
    prod_entero_id: i64,
    prod_frac_id: i64,
    cuenta_id: i64,
}

async fn setup_harness() -> TestHarness {
    let dir = TempDir::new().unwrap();
    let db = Database::open(dir.path().join("integration.db"), 5000).unwrap();

    let pass_hash = hash_secret("pass123").unwrap();
    let pin_hash = hash_secret("9876").unwrap();

    let (admin_id, prod_entero_id, prod_frac_id, cuenta_id) = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                 VALUES ('cajero', ?1, 'CAJA', 1, 1000)",
                [&pass_hash],
            )?;

            conn.execute(
                "INSERT INTO usuarios (username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
                 VALUES ('supervisor', ?1, ?2, 'ADMIN', 1, 1000)",
                params![pass_hash, pin_hash],
            )?;
            let admin_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Taladro', 'taladro', 'UN', 0, 5000, 1000, 5000, 5000, 10000, 1, 1000)",
                [],
            )?;
            let prod_entero_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Cable', 'cable', 'M', 1, 5000, 1000, 1000, 5000, 2000, 1, 1000)",
                [],
            )?;
            let prod_frac_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO cuentas_transferencia (nombre, alias_o_cbu, activa)
                 VALUES ('Banco Provincia', 'ALIAS.PROV', 1)",
                [],
            )?;
            let cuenta_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO tarjetas_tasas (nombre_tarjeta, cuotas, tasa_bp)
                 VALUES ('VISA', 1, 0), ('VISA', 3, 1500), ('VISA', 6, NULL)",
                [],
            )?;

            Ok((admin_id, prod_entero_id, prod_frac_id, cuenta_id))
        })
        .await
        .unwrap();

    let (_, caja_tok) = authenticate_user(&db, "cajero", "pass123", 24).await.unwrap();
    let (_, admin_tok) = authenticate_user(&db, "supervisor", "pass123", 24)
        .await
        .unwrap();

    let state = AppState {
        db: db.clone(),
        config: Config::from_env().unwrap(),
        templates: TemplateEngine::new().unwrap(),
    };

    TestHarness {
        _dir: dir,
        db,
        app: build_router(state),
        caja_cookie: format!("{SESSION_COOKIE_NAME}={caja_tok}"),
        admin_cookie: format!("{SESSION_COOKIE_NAME}={admin_tok}"),
        admin_id,
        prod_entero_id,
        prod_frac_id,
        cuenta_id,
    }
}

async fn post_json(app: &axum::Router, uri: &str, cookie: &str, body: Value) -> (StatusCode, Value) {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header("content-type", "application/json")
                .header(COOKIE, cookie)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        json!({ "text": String::from_utf8_lossy(&bytes).to_string() })
    });
    (status, json)
}

async fn get_json(app: &axum::Router, uri: &str, cookie: &str) -> (StatusCode, Value) {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .header(COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        json!({ "text": String::from_utf8_lossy(&bytes).to_string() })
    });
    (status, json)
}

#[tokio::test]
async fn flujo_turnos_movimientos_arqueo_ciego_e_inmutabilidad() {
    let h = setup_harness().await;

    // Venta sin turno abierto -> 409 Conflict
    let (st_no_turno, _) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "sin-turno-1",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 10000 }]
        }),
    )
    .await;
    assert_eq!(st_no_turno, StatusCode::CONFLICT);

    // Apertura exitosa con 100_000 centavos
    let (st_open, turno) = post_json(
        &h.app,
        "/caja/turnos/abrir",
        &h.caja_cookie,
        json!({ "fondo_inicial_centavos": 100_000 }),
    )
    .await;
    assert_eq!(st_open, StatusCode::CREATED);
    let turno_id = turno["id"].as_i64().unwrap();

    // Rechazo de apertura duplicada
    let (st_dup, _) = post_json(
        &h.app,
        "/caja/turnos/abrir",
        &h.caja_cookie,
        json!({ "fondo_inicial_centavos": 50_000 }),
    )
    .await;
    assert_eq!(st_dup, StatusCode::CONFLICT);

    // Movimientos INGRESO (+25_000) y RETIRO (-15_000)
    let (st_ing, _) = post_json(
        &h.app,
        "/caja/turnos/movimientos",
        &h.caja_cookie,
        json!({ "turno_id": turno_id, "tipo": "INGRESO", "monto_centavos": 25_000, "motivo": "Refuerzo de cambio" }),
    )
    .await;
    assert_eq!(st_ing, StatusCode::CREATED);

    let (st_ret, _) = post_json(
        &h.app,
        "/caja/turnos/movimientos",
        &h.caja_cookie,
        json!({ "turno_id": turno_id, "tipo": "RETIRO", "monto_centavos": 15_000, "motivo": "Pago a proveedor gas" }),
    )
    .await;
    assert_eq!(st_ret, StatusCode::CREATED);

    // Rechazo de movimiento sin motivo válido o monto <= 0
    let (st_bad_mov, _) = post_json(
        &h.app,
        "/caja/turnos/movimientos",
        &h.caja_cookie,
        json!({ "turno_id": turno_id, "tipo": "RETIRO", "monto_centavos": 1000, "motivo": "   " }),
    )
    .await;
    assert_eq!(st_bad_mov, StatusCode::UNPROCESSABLE_ENTITY);

    // Cierre por Arqueo Ciego (teórico = 100_000 + 25_000 - 15_000 = 110_000; conteo = 118_000 => +8_000)
    let (st_close, close_json) = post_json(
        &h.app,
        "/caja/turnos/cerrar",
        &h.caja_cookie,
        json!({ "turno_id": turno_id, "conteo_fisico_centavos": 118_000 }),
    )
    .await;
    assert_eq!(st_close, StatusCode::OK);
    assert!(close_json.get("saldo_teorico_centavos").is_none());
    assert!(close_json.get("diferencia_centavos").is_none());

    // ADMIN consulta arqueo completo
    let (st_adm, adm_json) = get_json(
        &h.app,
        &format!("/admin/caja/turnos/{turno_id}/arqueo"),
        &h.admin_cookie,
    )
    .await;
    assert_eq!(st_adm, StatusCode::OK);
    assert_eq!(adm_json["saldo_teorico_centavos"], 110_000);
    assert_eq!(adm_json["diferencia_centavos"], 8_000);

    // Turno cerrado rechaza nuevos movimientos y segundo cierre
    let (st_mov_closed, _) = post_json(
        &h.app,
        "/caja/turnos/movimientos",
        &h.caja_cookie,
        json!({ "turno_id": turno_id, "tipo": "RETIRO", "monto_centavos": 500, "motivo": "Tardío" }),
    )
    .await;
    assert_eq!(st_mov_closed, StatusCode::CONFLICT);

    let (st_reclose, _) = post_json(
        &h.app,
        "/caja/turnos/cerrar",
        &h.caja_cookie,
        json!({ "turno_id": turno_id, "conteo_fisico_centavos": 118_000 }),
    )
    .await;
    assert_eq!(st_reclose, StatusCode::CONFLICT);
}

#[tokio::test]
async fn flujo_ventas_pagos_combinados_descuentos_pin_y_stock() {
    let h = setup_harness().await;

    let (st_open, _) = post_json(
        &h.app,
        "/caja/turnos/abrir",
        &h.caja_cookie,
        json!({ "fondo_inicial_centavos": 50_000 }),
    )
    .await;
    assert_eq!(st_open, StatusCode::CREATED);

    // 1. Venta combinada: 2000 mili de Taladro (20_000c) -> 10_000 EFECTIVO + 10_000 TRANSFERENCIA VERIFICADA
    let venta_payload = json!({
        "idempotency_key": "venta-comb-1",
        "descuento_total_bp": 0,
        "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 2000, "descuento_bp": 0 }],
        "pagos": [
            { "medio": "EFECTIVO", "monto_centavos": 10_000 },
            {
                "medio": "TRANSFERENCIA",
                "monto_centavos": 10_000,
                "cuenta_destino_id": h.cuenta_id,
                "estado_transferencia": "VERIFICADA"
            }
        ]
    });
    let (st_v1, v1) = post_json(&h.app, "/caja/ventas", &h.caja_cookie, venta_payload.clone()).await;
    assert_eq!(st_v1, StatusCode::CREATED);
    assert_eq!(v1["total_centavos"], 20_000);
    assert_eq!(v1["leyenda_comprobante"], LEYENDA_DOCUMENTO_INTERNO);

    let v1_id = v1["venta_id"].as_i64().unwrap();
    // Verificar stock actualizado a 3000 y ultima_venta_ts no nulo + comprobante con snapshot
    let (stock_post, ultima_ts, snap): (i64, Option<i64>, String) = h
        .db
        .reader()
        .query(move |conn| {
            let (s, ts): (i64, Option<i64>) = conn.query_row(
                "SELECT stock_mili, ultima_venta_ts FROM productos WHERE id = ?1",
                [h.prod_entero_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let snap: String = conn.query_row(
                "SELECT snapshot_comercio_json FROM comprobantes WHERE tipo = 'VENTA_CAJA' AND referencia_id = ?1",
                [v1_id],
                |r| r.get(0),
            )?;
            Ok((s, ts, snap))
        })
        .await
        .unwrap();
    assert_eq!(stock_post, 3000);
    assert!(ultima_ts.is_some());
    assert!(snap.contains("Comercio Local"));

    // 2. Reintento idempotente mismo payload -> 200 OK y stock intacto (3000)
    let (st_v1_rep, v1_rep) = post_json(&h.app, "/caja/ventas", &h.caja_cookie, venta_payload).await;
    assert_eq!(st_v1_rep, StatusCode::OK);
    assert_eq!(v1_rep["venta_id"], v1["venta_id"]);
    assert_eq!(v1_rep["reused"], true);

    // 3. Reintento mismo idempotency_key con distinto payload -> 409 Conflict
    let (st_v1_conf, _) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-comb-1",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 10_000 }]
        }),
    )
    .await;
    assert_eq!(st_v1_conf, StatusCode::CONFLICT);

    // 4. Tarjeta 1 cuota = 0 bp vs 3 cuotas = 1500 bp
    let (st_t1, t1) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-tarj-1",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "TARJETA", "monto_centavos": 10_000, "cuotas": 1, "nombre_tarjeta": "VISA" }]
        }),
    )
    .await;
    assert_eq!(st_t1, StatusCode::CREATED);
    assert_eq!(t1["total_centavos"], 10_000);

    let (st_t3, t3) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-tarj-3",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "TARJETA", "monto_centavos": 10_000, "cuotas": 3, "nombre_tarjeta": "VISA" }]
        }),
    )
    .await;
    assert_eq!(st_t3, StatusCode::CREATED);
    assert_eq!(t3["total_centavos"], 11_500);

    // 5. Transferencia PENDIENTE -> verificar -> VERIFICADA sin mutar monto
    let (st_tx, v_tx) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-tx-pend",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_frac_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{
                "medio": "TRANSFERENCIA",
                "monto_centavos": 2_000,
                "cuenta_destino_id": h.cuenta_id,
                "estado_transferencia": "PENDIENTE"
            }]
        }),
    )
    .await;
    assert_eq!(st_tx, StatusCode::CREATED);
    let tx_venta_id = v_tx["venta_id"].as_i64().unwrap();
    let pago_tx_id: i64 = h
        .db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT id FROM venta_pagos WHERE venta_id = ?1",
                [tx_venta_id],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap();
    let (st_verif, verif_json) = post_json(
        &h.app,
        &format!("/caja/transferencias/{pago_tx_id}/verificar"),
        &h.caja_cookie,
        json!({}),
    )
    .await;
    assert_eq!(st_verif, StatusCode::OK);
    assert_eq!(verif_json["estado"], "VERIFICADA");
    assert_eq!(verif_json["monto_centavos"], 2_000);

    // 6. Descuento dentro de tope (500 bp) sin PIN vs sobre tope (1500 bp) con PIN correcto/incorrecto
    let (st_d_ok, _) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-desc-500",
            "descuento_total_bp": 500,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 9_500 }]
        }),
    )
    .await;
    assert_eq!(st_d_ok, StatusCode::CREATED);

    let (st_d_bad_pin, _) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-desc-1500-bad",
            "descuento_total_bp": 1500,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 8_500 }],
            "supervisor_auth": { "username": "supervisor", "pin": "0000" }
        }),
    )
    .await;
    assert_eq!(st_d_bad_pin, StatusCode::FORBIDDEN);

    let (st_d_good_pin, d_good) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-desc-1500-ok",
            "descuento_total_bp": 1500,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 8_500 }],
            "supervisor_auth": { "username": "supervisor", "pin": "9876" }
        }),
    )
    .await;
    assert_eq!(st_d_good_pin, StatusCode::CREATED);
    assert_eq!(d_good["autorizado_por_id"], h.admin_id);

    // 7. Venta que deja stock negativo (quedaba -1000 en Taladro -> vendemos 2000 mili => -3000) con alerta
    let (st_neg, neg_json) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-stock-neg",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 2000, "descuento_bp": 0 }],
            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 20_000 }]
        }),
    )
    .await;
    assert_eq!(st_neg, StatusCode::CREATED);
    assert_eq!(neg_json["alertas_stock"][0]["tipo"], "STOCK_NEGATIVO");
    assert_eq!(neg_json["alertas_stock"][0]["stock_resultante_mili"], -3000);

    // 8. Rechazo de fracción en producto con permite_fraccion = 0
    let (st_frac_err, _) = post_json(
        &h.app,
        "/caja/ventas",
        &h.caja_cookie,
        json!({
            "idempotency_key": "venta-frac-err",
            "descuento_total_bp": 0,
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1500, "descuento_bp": 0 }],
            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 15_000 }]
        }),
    )
    .await;
    assert_eq!(st_frac_err, StatusCode::UNPROCESSABLE_ENTITY);
}
