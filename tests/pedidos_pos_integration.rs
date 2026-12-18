use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

use erp_mini::auth::password::hash_secret;
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, SESSION_COOKIE_NAME};
use erp_mini::config::Config;
use erp_mini::db::{caja_repo, pedidos_repo, Database, DbError};
use erp_mini::domain::pedidos::{
    CobrarPedidoInput, EstadoPedido, ItemPedidoInput, NuevoPedidoInput, PedidoError,
};
use erp_mini::domain::ventas::{MedioPago, PagoVentaInput, SupervisorAuthInput, VentaError};
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;

struct Harness {
    _dir: TempDir,
    db: Database,
    app: axum::Router,
    vend_cookie: String,
    caja_cookie: String,
    vend_id: i64,
    caja_id: i64,
    prod_frac_id: i64,
    prod_entero_id: i64,
}

async fn setup_harness() -> Harness {
    let dir = TempDir::new().unwrap();
    let db = Database::open(dir.path().join("pedidos_int.db"), 5000).unwrap();
    let pass_hash = hash_secret("pass123").unwrap();
    let pin_hash = hash_secret("4321").unwrap();

    let (prod_frac_id, prod_entero_id) = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                 VALUES ('vendedor1', ?1, 'CAJA', 1, 100)",
                [&pass_hash],
            )?;
            conn.execute(
                "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                 VALUES ('cajero1', ?1, 'CAJA', 1, 100)",
                [&pass_hash],
            )?;
            conn.execute(
                "INSERT INTO usuarios (username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
                 VALUES ('supervisor1', ?1, ?2, 'ADMIN', 1, 100)",
                rusqlite::params![&pass_hash, &pin_hash],
            )?;

            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Cable 2.5', 'cable 2.5', 'M', 1, 5000, 1000, 10000, 1, 100)",
                [],
            )?;
            let pf = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Martillo', 'martillo', 'UN', 0, 5000, 1000, 15000, 1, 100)",
                [],
            )?;
            let pe = conn.last_insert_rowid();

            Ok::<_, DbError>((pf, pe))
        })
        .await
        .unwrap();

    let (vend_user, vend_tok) = authenticate_user(&db, "vendedor1", "pass123", 24)
        .await
        .unwrap();
    let (caja_user, caja_tok) = authenticate_user(&db, "cajero1", "pass123", 24)
        .await
        .unwrap();
    caja_repo::abrir_turno(&db, caja_user.user_id, 20_000)
        .await
        .unwrap();

    let state = AppState::new(
        db.clone(),
        Config::from_env().unwrap(),
        TemplateEngine::new().unwrap(),
    );

    Harness {
        _dir: dir,
        db,
        app: build_router(state),
        vend_cookie: format!("{SESSION_COOKIE_NAME}={vend_tok}"),
        caja_cookie: format!("{SESSION_COOKIE_NAME}={caja_tok}"),
        vend_id: vend_user.user_id,
        caja_id: caja_user.user_id,
        prod_frac_id,
        prod_entero_id,
    }
}

async fn post_json(app: &axum::Router, uri: &str, cookie: &str, body: Value) -> (StatusCode, Value) {
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, cookie)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json_val = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        json!({ "text": String::from_utf8_lossy(&bytes).to_string() })
    });
    (status, json_val)
}

#[tokio::test]
async fn flujo_mostrador_creacion_validaciones_y_ui_estatica() {
    let h = setup_harness().await;

    // Escenario 1: creación congela precio unitario sin descontar stock
    let (status, body) = post_json(
        &h.app,
        "/pos/pedidos",
        &h.vend_cookie,
        json!({
            "items": [{ "producto_id": h.prod_frac_id, "cantidad_mili": 2000, "descuento_bp": 0 }]
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["pedido"]["estado"], "PENDIENTE");
    assert_eq!(body["pedido"]["total_centavos"], 20_000);
    assert_eq!(body["items"][0]["precio_unitario_centavos"], 10_000);

    let (stock, movs): (i64, i64) = h
        .db
        .reader()
        .query(move |conn| {
            let s: i64 = conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [h.prod_frac_id],
                |r| r.get(0),
            )?;
            let m: i64 = conn.query_row("SELECT COUNT(*) FROM stock_movimientos", [], |r| r.get(0))?;
            Ok((s, m))
        })
        .await
        .unwrap();
    assert_eq!(stock, 5000);
    assert_eq!(movs, 0);

    // Escenario 2: rechazo por superar tope de descuento de CAJA (500 bp)
    let (status_tope, _) = post_json(
        &h.app,
        "/pos/pedidos",
        &h.vend_cookie,
        json!({
            "items": [{ "producto_id": h.prod_frac_id, "cantidad_mili": 1000, "descuento_bp": 600 }]
        }),
    )
    .await;
    assert_eq!(status_tope, StatusCode::UNPROCESSABLE_ENTITY);

    // Escenario 3: rechazo de cantidad fraccionada en producto indivisible
    let (status_frac, _) = post_json(
        &h.app,
        "/pos/pedidos",
        &h.vend_cookie,
        json!({
            "items": [{ "producto_id": h.prod_entero_id, "cantidad_mili": 1500, "descuento_bp": 0 }]
        }),
    )
    .await;
    assert_eq!(status_frac, StatusCode::UNPROCESSABLE_ENTITY);

    // Paneles HTML y JS estático embebido
    for (uri, cookie) in [
        ("/pos/panel", h.vend_cookie.as_str()),
        ("/caja/panel", h.caja_cookie.as_str()),
        ("/static/pedidos-pos.js", ""),
    ] {
        let mut builder = Request::builder().method(Method::GET).uri(uri);
        if !cookie.is_empty() {
            builder = builder.header(COOKIE, cookie);
        }
        let resp = h.app.clone().oneshot(builder.body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK, "uri {uri}");
    }
}

#[tokio::test]
async fn toma_atomica_heartbeat_liberacion_voluntaria_y_retoma_10_min() {
    let h = setup_harness().await;

    let (_, created) = post_json(
        &h.app,
        "/pos/pedidos",
        &h.vend_cookie,
        json!({
            "items": [{ "producto_id": h.prod_frac_id, "cantidad_mili": 1000 }]
        }),
    )
    .await;
    let pid = created["pedido"]["id"].as_i64().unwrap();

    // Escenario 4: toma atómica concurrente (solo una gana)
    let uri_tomar = format!("/caja/pedidos/{pid}/tomar");
    let (r1, r2) = tokio::join!(
        post_json(
            &h.app,
            &uri_tomar,
            &h.caja_cookie,
            json!({ "terminal_lock_id": "term-A" })
        ),
        post_json(
            &h.app,
            &uri_tomar,
            &h.caja_cookie,
            json!({ "terminal_lock_id": "term-B" })
        ),
    );
    assert!(
        (r1.0 == StatusCode::OK && r2.0 == StatusCode::CONFLICT)
            || (r2.0 == StatusCode::OK && r1.0 == StatusCode::CONFLICT)
    );
    let duenia = if r1.0 == StatusCode::OK { "term-A" } else { "term-B" };
    let ajena = if duenia == "term-A" { "term-B" } else { "term-A" };

    // Escenario 8: terminal ajena rechazada en heartbeat y liberación voluntaria
    let (hb_ajena, _) = post_json(
        &h.app,
        &format!("/caja/pedidos/{pid}/heartbeat"),
        &h.caja_cookie,
        json!({ "terminal_lock_id": ajena }),
    )
    .await;
    assert_eq!(hb_ajena, StatusCode::CONFLICT);

    let (lib_ajena, _) = post_json(
        &h.app,
        &format!("/caja/pedidos/{pid}/liberar"),
        &h.caja_cookie,
        json!({ "terminal_lock_id": ajena }),
    )
    .await;
    assert_eq!(lib_ajena, StatusCode::CONFLICT);

    // Escenario 5: heartbeat de dueña renueva e impide retoma antes de 10 minutos
    let (hb_ok, _) = post_json(
        &h.app,
        &format!("/caja/pedidos/{pid}/heartbeat"),
        &h.caja_cookie,
        json!({ "terminal_lock_id": duenia }),
    )
    .await;
    assert_eq!(hb_ok, StatusCode::OK);

    let (ret_antes, _) = post_json(
        &h.app,
        &format!("/caja/pedidos/{pid}/liberar-y-retomar"),
        &h.caja_cookie,
        json!({ "terminal_lock_id": ajena }),
    )
    .await;
    assert_eq!(ret_antes, StatusCode::CONFLICT);

    // Escenario 6: liberación voluntaria por titular vuelve a PENDIENTE
    let (lib_ok, lib_body) = post_json(
        &h.app,
        &format!("/caja/pedidos/{pid}/liberar"),
        &h.caja_cookie,
        json!({ "terminal_lock_id": duenia }),
    )
    .await;
    assert_eq!(lib_ok, StatusCode::OK);
    assert_eq!(lib_body["estado"], "PENDIENTE");
    assert!(lib_body["terminal_lock_id"].is_null());

    // Escenario 7: tras 10 minutos (>= 600 s) sin actividad, terminal B retoma
    pedidos_repo::tomar_pedido_con_ts(&h.db, pid, "term-A".to_string(), 10_000)
        .await
        .unwrap();
    let retomado = pedidos_repo::liberar_y_retomar_con_ts(&h.db, pid, "term-B".to_string(), 10_600)
        .await
        .unwrap();
    assert_eq!(retomado.estado, EstadoPedido::EnProceso);
    assert_eq!(retomado.terminal_lock_id.as_deref(), Some("term-B"));
}

#[tokio::test]
async fn cobro_atomico_precio_congelado_idempotencia_y_pin_supervisor() {
    let h = setup_harness().await;

    let p = pedidos_repo::crear_pedido_con_ts(
        &h.db,
        h.vend_id,
        Role::Caja,
        NuevoPedidoInput {
            items: vec![ItemPedidoInput {
                producto_id: h.prod_frac_id,
                cantidad_mili: 2000,
                descuento_bp: 0,
            }],
        },
        1_000,
    )
    .await
    .unwrap();
    let pid = p.pedido.id;

    // Precio de catálogo sube a 15_000 luego de creado el pedido
    let prod_id = h.prod_frac_id;
    h.db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE productos SET precio_venta_centavos = 15000 WHERE id = ?1",
                [prod_id],
            )?;
            Ok(())
        })
        .await
        .unwrap();

    pedidos_repo::tomar_pedido_con_ts(&h.db, pid, "term-caja".to_string(), 1_010)
        .await
        .unwrap();

    // Escenario 9: cobro respeta precio congelado (20_000), descuenta stock a 3000 y emite comprobante
    let cobro_input = CobrarPedidoInput {
        idempotency_key: "int-cobro-1".to_string(),
        terminal_lock_id: "term-caja".to_string(),
        cliente_id: None,
        descuento_total_bp: 0,
        pagos: vec![PagoVentaInput {
            medio: MedioPago::Efectivo,
            medio_pago_id: None,
            monto_centavos: 20_000,
            cuotas: None,
            nombre_tarjeta: None,
            cuenta_destino_id: None,
            estado_transferencia: None,
            referencia_corta: None,
        }],
        supervisor_auth: None,
    };
    let venta = pedidos_repo::cobrar_pedido_con_ts(
        &h.db,
        pid,
        h.caja_id,
        Role::Caja,
        cobro_input.clone(),
        1_020,
    )
    .await
    .unwrap();
    assert_eq!(venta.total_centavos, 20_000);
    assert!(!venta.reused);

    // Escenario 10: reintento idempotente devuelve venta original sin duplicar
    let reintento = pedidos_repo::cobrar_pedido_con_ts(
        &h.db,
        pid,
        h.caja_id,
        Role::Caja,
        cobro_input,
        1_030,
    )
    .await
    .unwrap();
    assert!(reintento.reused);
    assert_eq!(reintento.venta_id, venta.venta_id);

    // Escenario 11: segundo cobro con distinta idempotency_key rechazado
    let err_dup = pedidos_repo::cobrar_pedido_con_ts(
        &h.db,
        pid,
        h.caja_id,
        Role::Caja,
        CobrarPedidoInput {
            idempotency_key: "int-cobro-distinto".to_string(),
            terminal_lock_id: "term-caja".to_string(),
            cliente_id: None,
            descuento_total_bp: 0,
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 20_000,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: None,
        },
        1_040,
    )
    .await
    .unwrap_err();
    assert!(matches!(err_dup, PedidoError::ConflictoEstado { .. }));

    // Verificar stock 3000, ultima_venta_ts y comprobante VENTA_CAJA
    let (stock, ultima_venta, comp_count): (i64, Option<i64>, i64) = h
        .db
        .reader()
        .query(move |conn| {
            let (s, uv): (i64, Option<i64>) = conn.query_row(
                "SELECT stock_mili, ultima_venta_ts FROM productos WHERE id = ?1",
                [prod_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let c: i64 = conn.query_row(
                "SELECT COUNT(*) FROM comprobantes WHERE tipo = 'VENTA_CAJA' AND referencia_id = ?1",
                [venta.venta_id],
                |r| r.get(0),
            )?;
            Ok((s, uv, c))
        })
        .await
        .unwrap();
    assert_eq!(stock, 3000);
    assert_eq!(ultima_venta, Some(1_020));
    assert_eq!(comp_count, 1);

    // Escenario 12: descuento adicional de 1500 bp en Caja exige PIN de supervisor
    let p2 = pedidos_repo::crear_pedido_con_ts(
        &h.db,
        h.vend_id,
        Role::Caja,
        NuevoPedidoInput {
            items: vec![ItemPedidoInput {
                producto_id: h.prod_frac_id,
                cantidad_mili: 1000,
                descuento_bp: 0,
            }],
        },
        2_000,
    )
    .await
    .unwrap();
    pedidos_repo::tomar_pedido_con_ts(&h.db, p2.pedido.id, "term-caja".to_string(), 2_010)
        .await
        .unwrap();

    let sin_pin = pedidos_repo::cobrar_pedido_con_ts(
        &h.db,
        p2.pedido.id,
        h.caja_id,
        Role::Caja,
        CobrarPedidoInput {
            idempotency_key: "int-cobro-pin-1".to_string(),
            terminal_lock_id: "term-caja".to_string(),
            cliente_id: None,
            descuento_total_bp: 1500,
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 12_750,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: None,
        },
        2_020,
    )
    .await
    .unwrap_err();
    assert!(matches!(
        sin_pin,
        PedidoError::Venta(VentaError::AutorizacionSupervisorRequerida { .. })
    ));

    let con_pin = pedidos_repo::cobrar_pedido_con_ts(
        &h.db,
        p2.pedido.id,
        h.caja_id,
        Role::Caja,
        CobrarPedidoInput {
            idempotency_key: "int-cobro-pin-1".to_string(),
            terminal_lock_id: "term-caja".to_string(),
            cliente_id: None,
            descuento_total_bp: 1500,
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 12_750,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: Some(SupervisorAuthInput {
                username: "supervisor1".to_string(),
                pin: "4321".to_string(),
            }),
        },
        2_030,
    )
    .await
    .unwrap();
    assert!(con_pin.autorizado_por_id.is_some());
    assert_eq!(con_pin.total_centavos, 12_750);
}

#[tokio::test]
async fn cancelaciones_por_rol_y_abandono_10_min() {
    let h = setup_harness().await;

    // Escenario 13: vendedor cancela su propio pedido PENDIENTE
    let (_, p1) = post_json(
        &h.app,
        "/pos/pedidos",
        &h.vend_cookie,
        json!({
            "items": [{ "producto_id": h.prod_frac_id, "cantidad_mili": 1000 }]
        }),
    )
    .await;
    let p1_id = p1["pedido"]["id"].as_i64().unwrap();

    let (cancel_vend_ok, cancel_vend_body) = post_json(
        &h.app,
        &format!("/pos/pedidos/{p1_id}/cancelar"),
        &h.vend_cookie,
        json!({}),
    )
    .await;
    assert_eq!(cancel_vend_ok, StatusCode::OK);
    assert_eq!(cancel_vend_body["estado"], "CANCELADO");

    // Escenario 14: rechazos de cancelación y cancelación tras 10 min sin actividad
    let p2 = pedidos_repo::crear_pedido_con_ts(
        &h.db,
        h.vend_id,
        Role::Caja,
        NuevoPedidoInput {
            items: vec![ItemPedidoInput {
                producto_id: h.prod_frac_id,
                cantidad_mili: 1000,
                descuento_bp: 0,
            }],
        },
        5_000,
    )
    .await
    .unwrap();
    let p2_id = p2.pedido.id;
    pedidos_repo::tomar_pedido(&h.db, p2_id, "term-A".to_string())
        .await
        .unwrap();

    // Operador CAJA sin lock titular no puede cancelar si está EN_PROCESO (409 Conflict)
    let (r_vend_proc, _) = post_json(
        &h.app,
        &format!("/pos/pedidos/{p2_id}/cancelar"),
        &h.vend_cookie,
        json!({}),
    )
    .await;
    assert_eq!(r_vend_proc, StatusCode::CONFLICT);

    // Otra terminal de caja no puede cancelar si bloqueo sigue vigente
    let (r_otra_caja, _) = post_json(
        &h.app,
        &format!("/caja/pedidos/{p2_id}/cancelar"),
        &h.caja_cookie,
        json!({ "terminal_lock_id": "term-B" }),
    )
    .await;
    assert_eq!(r_otra_caja, StatusCode::CONFLICT);

    // Tras 600 s sin actividad, operador de caja cancela el pedido abandonado
    let p3 = pedidos_repo::crear_pedido_con_ts(
        &h.db,
        h.vend_id,
        Role::Caja,
        NuevoPedidoInput {
            items: vec![ItemPedidoInput {
                producto_id: h.prod_frac_id,
                cantidad_mili: 1000,
                descuento_bp: 0,
            }],
        },
        5_000,
    )
    .await
    .unwrap();
    pedidos_repo::tomar_pedido_con_ts(&h.db, p3.pedido.id, "term-A".to_string(), 5_010)
        .await
        .unwrap();
    let cancelado_abandono = pedidos_repo::cancelar_pedido_con_ts(
        &h.db,
        p3.pedido.id,
        h.caja_id,
        Role::Caja,
        Some("term-B".to_string()),
        5_610,
    )
    .await
    .unwrap();
    assert_eq!(cancelado_abandono.estado, EstadoPedido::Cancelado);
    assert!(cancelado_abandono.terminal_lock_id.is_none());
}
