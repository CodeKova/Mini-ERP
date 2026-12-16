use axum::body::Body;
use axum::http::header::{ACCEPT, COOKIE};
use axum::http::{Method, Request, StatusCode};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user, reset_admin};
use erp_mini::config::Config;
use erp_mini::db::backup_repo::{
    aplicar_poda_gfs_en_directorio, ejecutar_backup_321, listar_historial_backups, BackupOpciones,
};
use erp_mini::db::catalogo_repo::buscar_productos_sync;
use erp_mini::db::compras_repo::registrar_factura_compra;
use erp_mini::db::dashboard_repo::{
    consultar_alertas, consultar_dashboard, evaluar_transiciones_estado, reactivar_producto_manual,
};
use erp_mini::db::Database;
use erp_mini::domain::backups::{
    formatear_nombre_backup, BackupError, BackupPoliticaGfs, OrigenBackup,
};
use erp_mini::domain::compras::{
    ItemFacturaCompraInput, NuevaFacturaCompraInput, TipoComprobanteCompra,
};
use erp_mini::domain::dashboard::{days_from_civil, PeriodoDashboard};
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::TempDir;
use tower::ServiceExt;

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[tokio::test]
async fn dashboard_6_kpis_y_ventanas_temporales_exactas() {
    let dir = TempDir::new().unwrap();
    let db = Database::open(dir.path().join("dash_kpi.db"), 5000).unwrap();
    reset_admin(&db, "admin", "secret").unwrap();

    let base_day = days_from_civil(2026, 6, 15);
    let hoy_ts = base_day * 86_400 + 12 * 3600;
    let hace_5_dias = hoy_ts - 5 * 86_400;
    let hace_10_dias = hoy_ts - 10 * 86_400;

    db.writer()
        .execute(move |conn| {
            let admin_id: i64 =
                conn.query_row("SELECT id FROM usuarios WHERE username = 'admin'", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, costo_neto_centavos, precio_venta_centavos, activo, estado, creado_ts)
                 VALUES ('Prod KPI', 'prod kpi', 50000, 3333, 10000, 1, 'ACTIVO', ?1)",
                [hace_10_dias],
            )?;
            let prod_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO clientes (nombre, limite_credito_centavos, activo, creado_ts)
                 VALUES ('Cliente Test', 100000, 1, ?1)",
                [hace_10_dias],
            )?;
            let cliente_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO cuentas_transferencia (nombre, alias_o_cbu, activa) VALUES ('MP', 'mp.test', 1)",
                [],
            )?;
            let cuenta_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                 VALUES (?1, 'ABIERTO', 0, ?2)",
                params![admin_id, hace_10_dias],
            )?;
            let turno_id = conn.last_insert_rowid();

            // Venta hoy: 10000 centavos (6000 efectivo + 4000 transferencia pendiente), 1500 mili-u @ costo 3333 -> margen 5000
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('k-hoy', ?1, ?2, 10000, ?3)",
                params![turno_id, admin_id, hoy_ts],
            )?;
            let v_hoy = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_items (venta_id, producto_id, cantidad_mili, precio_unitario_centavos, costo_unitario_snapshot_centavos, descuento_bp, subtotal_centavos)
                 VALUES (?1, ?2, 1500, 10000, 3333, 0, 10000)",
                params![v_hoy, prod_id],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'EFECTIVO', 6000)",
                [v_hoy],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, cuenta_destino_id, estado_transferencia)
                 VALUES (?1, 'TRANSFERENCIA', 4000, ?2, 'PENDIENTE')",
                params![v_hoy, cuenta_id],
            )?;

            // Venta hace 5 días: 2000 efectivo
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('k-5d', ?1, ?2, 2000, ?3)",
                params![turno_id, admin_id, hace_5_dias],
            )?;
            let v_5d = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'EFECTIVO', 2000)",
                [v_5d],
            )?;

            // Venta hace 10 días: 5000 efectivo
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('k-10d', ?1, ?2, 5000, ?3)",
                params![turno_id, admin_id, hace_10_dias],
            )?;
            let v_10d = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'EFECTIVO', 5000)",
                [v_10d],
            )?;

            // Boleta CC abierta + cobro 1500 + reversión 500 hoy
            conn.execute(
                "INSERT INTO cc_boletas (cliente_id, venta_id, monto_original_centavos, saldo_pendiente_centavos, estado, creado_ts)
                 VALUES (?1, ?2, 3000, 2000, 'ABIERTA', ?3)",
                params![cliente_id, v_hoy, hoy_ts],
            )?;
            let boleta_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, monto_centavos, turno_id, usuario_id, medio, creado_ts)
                 VALUES ('cc-c1', ?1, 'COBRO', 1500, ?2, ?3, 'EFECTIVO', ?4)",
                params![boleta_id, turno_id, admin_id, hoy_ts],
            )?;
            let mov_c1 = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, monto_centavos, turno_id, usuario_id, autorizado_por_id, medio, referencia_movimiento_id, motivo, creado_ts)
                 VALUES ('cc-r1', ?1, 'REVERSION', 500, ?2, ?3, ?3, 'EFECTIVO', ?4, 'Error de cobro', ?5)",
                params![boleta_id, turno_id, admin_id, mov_c1, hoy_ts],
            )?;

            // Devolución efectivo hoy: 300
            conn.execute(
                "INSERT INTO devoluciones (idempotency_key, venta_id, turno_id, usuario_id, destino_monetario, monto_centavos, motivo, creado_ts)
                 VALUES ('dev-1', ?1, ?2, ?3, 'EFECTIVO_CAJA', 300, 'Falla', ?4)",
                params![v_hoy, turno_id, admin_id, hoy_ts],
            )?;

            // Proveedor con deuda 12000
            conn.execute(
                "INSERT INTO proveedores (razon_social, activo, creado_ts) VALUES ('Prov SA', 1, ?1)",
                [hoy_ts],
            )?;
            let prov_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO facturas_compra (idempotency_key, proveedor_id, tipo_comp, nro_comp, total_centavos, saldo_pendiente_centavos, estado, usuario_id, creado_ts)
                 VALUES ('fc-1', ?1, 'A', '0001-0001', 12000, 12000, 'ACTIVA', ?2, ?3)",
                params![prov_id, admin_id, hoy_ts],
            )?;
            Ok(())
        })
        .await
        .unwrap();

    let r_hoy = consultar_dashboard(&db, PeriodoDashboard::Hoy, Some(hoy_ts))
        .await
        .unwrap();
    assert_eq!(r_hoy.ventas_devengadas_centavos, 10_000);
    // 6000 (efectivo) + 1500 (cobro CC) - 500 (reversión) - 300 (devolución) = 6700
    assert_eq!(r_hoy.dinero_real_centavos, 6_700);
    assert_eq!(r_hoy.transferencias_pendientes_centavos, 4_000);
    assert_eq!(r_hoy.transferencias_pendientes_cantidad, 1);
    assert_eq!(r_hoy.margen_bruto_centavos, 5_000);
    assert_eq!(r_hoy.deuda_cc_centavos, 2_000);
    assert_eq!(r_hoy.deuda_proveedores_centavos, 12_000);

    let r_7d = consultar_dashboard(&db, PeriodoDashboard::Ultimos7Dias, Some(hoy_ts))
        .await
        .unwrap();
    assert_eq!(r_7d.ventas_devengadas_centavos, 12_000);

    let r_mes = consultar_dashboard(&db, PeriodoDashboard::MesActual, Some(hoy_ts))
        .await
        .unwrap();
    assert_eq!(r_mes.ventas_devengadas_centavos, 17_000);
}

#[tokio::test]
async fn transicion_estados_reactivacion_por_compra_y_fts5() {
    let dir = TempDir::new().unwrap();
    let db = Database::open(dir.path().join("estados.db"), 5000).unwrap();
    let admin_id = create_user(&db, "admin", "secret", None, Role::Admin)
        .await
        .unwrap();
    let now = now_ts();
    let hace_95_dias = now - 95 * 86_400;

    let (prod_rot, prod_inact, prov_id) = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, precio_venta_centavos, activo, estado, ultima_venta_ts, creado_ts)
                 VALUES ('Fuente ATX 600W', 'fuente atx 600w', 3000, 45000, 1, 'ACTIVO', ?1, ?1)",
                [hace_95_dias],
            )?;
            let p1 = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, precio_venta_centavos, activo, estado, ultima_venta_ts, ultima_compra_ts, creado_ts)
                 VALUES ('Fuente SFX 450W', 'fuente sfx 450w', 0, 35000, 1, 'ACTIVO', ?1, ?1, ?1)",
                [hace_95_dias],
            )?;
            let p2 = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO proveedores (razon_social, activo, creado_ts) VALUES ('Distro', 1, ?1)",
                [now],
            )?;
            let prov = conn.last_insert_rowid();
            Ok((p1, p2, prov))
        })
        .await
        .unwrap();

    let eval = evaluar_transiciones_estado(&db, Some(now)).await.unwrap();
    assert_eq!(eval.pasados_a_sin_rotacion, 1);
    assert_eq!(eval.pasados_a_inactivo, 1);

    db.reader()
        .query(move |conn| {
            let hits = buscar_productos_sync(conn, "fuente", true, 10).unwrap();
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].id, prod_rot);
            Ok(())
        })
        .await
        .unwrap();

    // Una compra sobre el producto INACTIVO lo reactiva a ACTIVO
    registrar_factura_compra(
        &db,
        admin_id,
        NuevaFacturaCompraInput {
            idempotency_key: "comp-react-1".to_string(),
            proveedor_id: prov_id,
            tipo_comp: TipoComprobanteCompra::A,
            nro_comp: "0001-0099".to_string(),
            percepciones_centavos: 0,
            ganancia_encabezado_bp: 3000,
            items: vec![ItemFacturaCompraInput {
                producto_id: prod_inact,
                cantidad_bultos: 1,
                unidades_por_bulto: 2,
                costo_neto_centavos: 20000,
                iva_bp: 2100,
                flete_bp: 0,
                ganancia_override_bp: None,
            }],
        },
    )
    .await
    .unwrap();

    reactivar_producto_manual(&db, prod_rot).await.unwrap();

    db.reader()
        .query(move |conn| {
            let e1: String = conn.query_row(
                "SELECT estado FROM productos WHERE id = ?1",
                [prod_rot],
                |r| r.get(0),
            )?;
            let (e2, a2): (String, i64) = conn.query_row(
                "SELECT estado, activo FROM productos WHERE id = ?1",
                [prod_inact],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            assert_eq!(e1, "ACTIVO");
            assert_eq!(e2, "ACTIVO");
            assert_eq!(a2, 1);
            Ok(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn backup_vacuum_into_no_bloquea_writer_y_rbac_endpoints() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("erp_int.db");
    let backup_dir = dir.path().join("backups");
    let external_dir = dir.path().join("external");
    std::fs::create_dir_all(&external_dir).unwrap();

    let db = Database::open(&db_path, 5000).unwrap();
    reset_admin(&db, "admin", "secret").unwrap();
    create_user(&db, "caja1", "pass", None, Role::Caja)
        .await
        .unwrap();
    create_user(&db, "vend1", "pass", None, Role::Vendedor)
        .await
        .unwrap();

    let (_, admin_tok) = authenticate_user(&db, "admin", "secret", 12).await.unwrap();
    let (_, caja_tok) = authenticate_user(&db, "caja1", "pass", 12).await.unwrap();
    let (_, vend_tok) = authenticate_user(&db, "vend1", "pass", 12).await.unwrap();

    let config = Config {
        db_path: db_path.clone(),
        backup_dir: backup_dir.clone(),
        backup_external_dir: Some(external_dir.clone()),
        ..Default::default()
    };
    let templates = TemplateEngine::new().unwrap();
    let state = AppState::new(db.clone(), config, templates);
    let coord = state.backup_coordinator.clone();
    let app = build_router(state);

    // Escrituras concurrentes en DbWriter mientras corre VACUUM INTO
    let db_w = db.clone();
    let writer_task = tokio::spawn(async move {
        for i in 0..10 {
            db_w.writer()
                .execute(move |conn| {
                    conn.execute(
                        "INSERT INTO categorias (nombre, tipo) VALUES (?1, 'RUBRO')",
                        [format!("Cat-{i}")],
                    )?;
                    Ok(())
                })
                .await
                .unwrap();
        }
    });

    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/backups/ejecutar")
                .header(COOKIE, format!("erp_session={admin_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let val: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(val["estado"], "OK");
    writer_task.await.unwrap();

    // Concurrencia -> 409 Conflict
    let _guard = coord.try_acquire().unwrap();
    let res_409 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/backups/ejecutar")
                .header(COOKIE, format!("erp_session={admin_tok}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_409.status(), StatusCode::CONFLICT);
    drop(_guard);

    // RBAC -> 403 para CAJA y VENDEDOR
    for tok in [&caja_tok, &vend_tok] {
        for (method, uri) in [
            (Method::GET, "/admin/panel"),
            (Method::GET, "/admin/alertas"),
            (Method::GET, "/admin/backups"),
            (Method::POST, "/admin/backups/ejecutar"),
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(uri)
                        .header(COOKIE, format!("erp_session={tok}"))
                        .header(ACCEPT, "application/json")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::FORBIDDEN, "uri={uri}");
        }
    }

    // GFS en directorio real
    let gfs_dir = dir.path().join("gfs");
    std::fs::create_dir_all(&gfs_dir).unwrap();
    let base_day = days_from_civil(2026, 12, 16);
    for d in 0..40 {
        let ts = (base_day - d) * 86_400 + 3600;
        std::fs::write(gfs_dir.join(formatear_nombre_backup(ts)), b"db").unwrap();
    }
    let podados =
        aplicar_poda_gfs_en_directorio(&gfs_dir, BackupPoliticaGfs::default(), None).unwrap();
    assert!(!podados.is_empty());

    // Verificar historial y alerta crítica al simular ventas decrecientes
    db.writer()
        .execute(|conn| {
            conn.execute(
                "INSERT INTO backup_historial (creado_ts, origen, estado, ventas_count, integrity_check_ok, foreign_key_check_ok)
                 VALUES (100, 'MANUAL', 'OK', 99, 1, 1)",
                [],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    let err = ejecutar_backup_321(
        &db,
        &coord,
        &BackupOpciones {
            backup_dir,
            external_dir: None,
            politica_gfs: BackupPoliticaGfs::default(),
        },
        OrigenBackup::Manual,
        None,
    )
    .await
    .unwrap_err();
    assert!(matches!(err, BackupError::VentasDecrecientes { .. }));
    let hist = listar_historial_backups(&db, 5).await.unwrap();
    assert_eq!(hist[0].estado, "FALLIDO");
    let alertas = consultar_alertas(&db).await.unwrap();
    assert_eq!(alertas.ultimo_backup.severidad, "critica");
}
