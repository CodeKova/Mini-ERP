use axum::body::Body;
use axum::http::header::{ACCEPT, CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::json;
use tower::ServiceExt;

use super::ErpWorld;

async fn insertar_venta_pago_en_turno(
    world: &mut ErpWorld,
    key: &str,
    medio: &str,
    monto_centavos: i64,
    estado_transferencia: Option<&str>,
) {
    let turno_id = world.turno_id.expect("turno_id");
    let key = key.to_string();
    let medio = medio.to_string();
    let estado_tr = estado_transferencia.map(|s| s.to_string());
    let db = world.ensure_db(5000).clone();
    db.writer()
        .execute(move |conn| {
            let uid: i64 = conn.query_row(
                "SELECT usuario_id FROM caja_turnos WHERE id = ?1",
                [turno_id],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES (?1, ?2, ?3, ?4, 1000)",
                params![key, turno_id, uid, monto_centavos],
            )?;
            let v_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, estado_transferencia)
                 VALUES (?1, ?2, ?3, ?4)",
                params![v_id, medio, monto_centavos, estado_tr],
            )?;
            Ok(())
        })
        .await
        .expect("insertar venta_pago no efectivo");
}

#[given("existen pagos con tarjeta en el turno")]
async fn given_pagos_tarjeta_en_turno(world: &mut ErpWorld) {
    insertar_venta_pago_en_turno(world, "bdd-ne-tj", "TARJETA", 12_500, None).await;
}

#[given("existen transferencias verificadas en el turno")]
async fn given_transferencias_verificadas_en_turno(world: &mut ErpWorld) {
    insertar_venta_pago_en_turno(
        world,
        "bdd-ne-tr-ver",
        "TRANSFERENCIA",
        8_000,
        Some("VERIFICADA"),
    )
    .await;
}

#[given("existen transferencias pendientes en el turno")]
async fn given_transferencias_pendientes_en_turno(world: &mut ErpWorld) {
    insertar_venta_pago_en_turno(
        world,
        "bdd-ne-tr-pen",
        "TRANSFERENCIA",
        4_500,
        Some("PENDIENTE"),
    )
    .await;
}

#[then("el operador recibe la autosuma no efectiva con transferencias desglosadas")]
fn then_operador_recibe_autosuma_desglosada(world: &mut ErpWorld) {
    let val = world.last_json.as_ref().expect("last_json");
    let ne = &val["no_efectivo"];
    assert_eq!(ne["ventas_tarjeta_centavos"], 12_500);
    assert_eq!(ne["transferencias_verificadas_centavos"], 8_000);
    assert_eq!(ne["transferencias_pendientes_centavos"], 4_500);
    assert_eq!(ne["total_no_efectivo_centavos"], 25_000);
}

#[then("la autosuma de medios no efectivos del turno es cero")]
fn then_autosuma_no_efectiva_es_cero(world: &mut ErpWorld) {
    let val = world.last_json.as_ref().expect("last_json");
    let ne = &val["no_efectivo"];
    assert_eq!(ne["ventas_tarjeta_centavos"], 0);
    assert_eq!(ne["transferencias_verificadas_centavos"], 0);
    assert_eq!(ne["transferencias_pendientes_centavos"], 0);
    assert_eq!(ne["ventas_cuenta_corriente_centavos"], 0);
    assert_eq!(ne["cobros_cc_tarjeta_centavos"], 0);
    assert_eq!(ne["cobros_cc_transferencia_centavos"], 0);
    assert_eq!(ne["total_no_efectivo_centavos"], 0);
}

#[when("cierra el Turno de Caja por HTMX declarando el conteo físico en pesos")]
async fn when_cierra_turno_htmx_en_pesos(world: &mut ErpWorld) {
    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/caja/turnos/cerrar")
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .header("HX-Request", "true")
                .header(COOKIE, cookie)
                .body(Body::from(format!(
                    "turno_id={turno_id}&conteo_fisico_pesos=1000,00"
                )))
                .expect("request htmx cierre"),
        )
        .await
        .expect("response htmx cierre");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    world.last_http_status = Some(status);
    world.last_html = Some(String::from_utf8_lossy(&bytes).to_string());
}

#[then("la respuesta HTMX confirma la autosuma no efectiva en pesos")]
fn then_htmx_confirma_autosuma_en_pesos(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let html = world.last_html.as_deref().expect("last_html");
    // 12500 + 4500 = 17000 centavos = $ 170,00
    assert!(
        html.contains("$ 170,00"),
        "se esperaba autosuma $ 170,00 en respuesta HTMX: {html}"
    );
    assert!(
        !html.to_lowercase().contains("centavos"),
        "no debe filtrar la palabra centavos en UI: {html}"
    );
}

#[then("la respuesta HTMX omite el saldo teórico del turno")]
fn then_htmx_omite_saldo_teorico(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(!html.contains("saldo_teorico"));
    assert!(!html.contains("diferencia_centavos"));
    assert!(!html.to_lowercase().contains("saldo teórico"));
}

#[given("existen pagos mixtos no efectivos con cobro CC revertido en el turno")]
async fn given_pagos_mixtos_y_cobro_cc_revertido(world: &mut ErpWorld) {
    let turno_id = world.turno_id.expect("turno_id");
    let db = world.ensure_db(5000).clone();
    db.writer()
        .execute(move |conn| {
            let uid: i64 = conn.query_row(
                "SELECT usuario_id FROM caja_turnos WHERE id = ?1",
                [turno_id],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO clientes (nombre, limite_credito_centavos, activo, creado_ts)
                 VALUES ('Ñandú Crédito Ágil', 100000, 1, 100)",
                [],
            )?;
            let cli_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, cliente_id, total_centavos, creado_ts)
                 VALUES ('bdd-mixto-1', ?1, ?2, ?3, 50000, 1000)",
                params![turno_id, uid, cli_id],
            )?;
            let v_id = conn.last_insert_rowid();
            // Efectivo 5000 + Tarjeta 12000 + Transfer verificada 8000 + Transfer pendiente 5000 + CC 20000
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'EFECTIVO', 5000)",
                [v_id],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'TARJETA', 12000)",
                [v_id],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, estado_transferencia) VALUES (?1, 'TRANSFERENCIA', 8000, 'VERIFICADA')",
                [v_id],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, estado_transferencia) VALUES (?1, 'TRANSFERENCIA', 5000, 'PENDIENTE')",
                [v_id],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'CUENTA_CORRIENTE', 20000)",
                [v_id],
            )?;
            conn.execute(
                "INSERT INTO cc_boletas (cliente_id, venta_id, monto_original_centavos, saldo_pendiente_centavos, estado, creado_ts)
                 VALUES (?1, ?2, 20000, 20000, 'ABIERTA', 1000)",
                params![cli_id, v_id],
            )?;
            let b_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, medio, monto_centavos, turno_id, usuario_id, creado_ts)
                 VALUES ('bdd-cc-tj', ?1, 'COBRO', 'TARJETA', 3000, ?2, ?3, 1001)",
                params![b_id, turno_id, uid],
            )?;
            conn.execute(
                "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, medio, monto_centavos, turno_id, usuario_id, creado_ts)
                 VALUES ('bdd-cc-tr', ?1, 'COBRO', 'TRANSFERENCIA', 6000, ?2, ?3, 1002)",
                params![b_id, turno_id, uid],
            )?;
            let cc_tr_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, medio, monto_centavos, turno_id, usuario_id, autorizado_por_id, referencia_movimiento_id, motivo, creado_ts)
                 VALUES ('bdd-cc-tr-rev', ?1, 'REVERSION', 'TRANSFERENCIA', 2000, ?2, ?3, ?3, ?4, 'Señalización revertida', 1003)",
                params![b_id, turno_id, uid, cc_tr_id],
            )?;
            Ok(())
        })
        .await
        .expect("insertar pagos mixtos no efectivos");
}

#[given(expr = "el operador cierra el Turno de Caja declarando un conteo físico de {int} centavos")]
async fn given_operador_cierra_turno_con_conteo(world: &mut ErpWorld, conteo_centavos: i64) {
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
    assert_eq!(st, StatusCode::OK);
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("visualiza el desglose de medios no efectivos del turno")]
fn then_admin_visualiza_desglose_no_efectivo(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    let ne = &val["no_efectivo"];
    assert_eq!(ne["ventas_tarjeta_centavos"], 12_000);
    assert_eq!(ne["transferencias_verificadas_centavos"], 8_000);
    assert_eq!(ne["transferencias_pendientes_centavos"], 5_000);
    assert_eq!(ne["ventas_cuenta_corriente_centavos"], 20_000);
    assert_eq!(ne["cobros_cc_tarjeta_centavos"], 3_000);
    assert_eq!(ne["cobros_cc_transferencia_centavos"], 4_000);
    assert_eq!(ne["total_no_efectivo_centavos"], 52_000);
}

#[then("visualiza el total recaudado exacto del turno")]
fn then_admin_visualiza_total_recaudado(world: &mut ErpWorld) {
    let val = world.last_json.as_ref().expect("last_json");
    // conteo físico 105000 + total no efectivo 52000 = 157000
    assert_eq!(val["total_recaudado_centavos"], 157_000);
}

#[then("la vista HTML del arqueo advierte sobre transferencias pendientes")]
async fn then_vista_html_arqueo_advierte_transferencias_pendientes(world: &mut ErpWorld) {
    let admin_cookie = world.session_cookie.clone().expect("admin session_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/admin/caja/turnos/{turno_id}/arqueo"))
                .header(ACCEPT, "text/html")
                .header(COOKIE, admin_cookie)
                .body(Body::empty())
                .expect("request arqueo html"),
        )
        .await
        .expect("response arqueo html");
    assert_eq!(resp.status(), StatusCode::OK);
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_string();
    assert!(html.contains("transferencias pendientes"));
    assert!(html.contains("$ 520,00"));
    assert!(html.contains("$ 1.570,00"));
    assert!(!html.to_lowercase().contains("centavos"));
    assert!(!html.to_lowercase().contains("mili-unidad"));
    assert!(!html.to_lowercase().contains("basis points"));
}

#[when("el operador intenta consultar el detalle administrativo del Arqueo Ciego")]
async fn when_operador_intenta_consultar_arqueo_admin(world: &mut ErpWorld) {
    let caja_cookie = world.caja_cookie.clone().expect("caja_cookie");
    let turno_id = world.turno_id.expect("turno_id");
    let (st, val) = world
        .get_json(&format!("/admin/caja/turnos/{turno_id}/arqueo"), &caja_cookie)
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el segundo cierre del turno es rechazado por inmutabilidad")]
fn then_segundo_cierre_rechazado(world: &mut ErpWorld) {
    assert_eq!(world.closed_op_statuses.len(), 1);
    assert_eq!(world.closed_op_statuses[0], StatusCode::CONFLICT);
}
