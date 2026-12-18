use axum::http::{Method, StatusCode};
use cucumber::{given, then, when};
use erp_mini::db::backup_repo::{
    aplicar_poda_gfs_en_directorio, ejecutar_backup_321, listar_historial_backups,
    BackupOpciones,
};
use erp_mini::db::catalogo_repo::buscar_productos_sync;
use erp_mini::db::compras_repo::registrar_factura_compra;
use erp_mini::db::dashboard_repo::{
    consultar_alertas, consultar_dashboard, evaluar_transiciones_estado,
};
use erp_mini::domain::backups::{formatear_nombre_backup, BackupPoliticaGfs, OrigenBackup};
use erp_mini::domain::compras::{
    ItemFacturaCompraInput, NuevaFacturaCompraInput, TipoComprobanteCompra,
};
use erp_mini::domain::dashboard::{days_from_civil, PeriodoDashboard};
use rusqlite::params;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::ErpWorld;

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn active_cookie(world: &ErpWorld) -> String {
    world
        .session_cookie
        .clone()
        .or_else(|| world.caja_cookie.clone())
        .or_else(|| world.vendedor_cookie.clone())
        .expect("cookie de sesión")
}

#[given(
    "una operación mixta con contado, transferencia pendiente, cobro CC, reversión, devolución y deuda proveedor"
)]
async fn given_operacion_mixta(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let ahora = now_ts();
    world.dash_ref_ts = Some(ahora);

    db.writer()
        .execute(move |conn| {
            let admin_id: i64 =
                conn.query_row("SELECT id FROM usuarios ORDER BY id ASC LIMIT 1", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, costo_neto_centavos, precio_venta_centavos, activo, estado, creado_ts)
                 VALUES ('Item Mixto', 'item mixto', 10000, 4000, 10000, 1, 'ACTIVO', ?1)",
                [ahora],
            )?;
            let prod_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO clientes (nombre, limite_credito_centavos, activo, creado_ts) VALUES ('Cli Mix', 50000, 1, ?1)",
                [ahora],
            )?;
            let cli_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO cuentas_transferencia (nombre, alias_o_cbu, activa) VALUES ('Banco Mix', 'mix.cbu', 1)",
                [],
            )?;
            let cuenta_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                 VALUES (?1, 'ABIERTO', 0, ?2)",
                params![admin_id, ahora],
            )?;
            let turno_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('bdd-mix-1', ?1, ?2, 10000, ?3)",
                params![turno_id, admin_id, ahora],
            )?;
            let venta_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_items (venta_id, producto_id, cantidad_mili, precio_unitario_centavos, costo_unitario_snapshot_centavos, descuento_bp, subtotal_centavos)
                 VALUES (?1, ?2, 1000, 10000, 4000, 0, 10000)",
                params![venta_id, prod_id],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'EFECTIVO', 6000)",
                [venta_id],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, cuenta_destino_id, estado_transferencia)
                 VALUES (?1, 'TRANSFERENCIA', 4000, ?2, 'PENDIENTE')",
                params![venta_id, cuenta_id],
            )?;

            conn.execute(
                "INSERT INTO cc_boletas (cliente_id, venta_id, monto_original_centavos, saldo_pendiente_centavos, estado, creado_ts)
                 VALUES (?1, ?2, 3000, 2000, 'ABIERTA', ?3)",
                params![cli_id, venta_id, ahora],
            )?;
            let boleta_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, monto_centavos, turno_id, usuario_id, medio, creado_ts)
                 VALUES ('bdd-cc-c1', ?1, 'COBRO', 1500, ?2, ?3, 'EFECTIVO', ?4)",
                params![boleta_id, turno_id, admin_id, ahora],
            )?;
            let mov_c = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, monto_centavos, turno_id, usuario_id, autorizado_por_id, medio, referencia_movimiento_id, motivo, creado_ts)
                 VALUES ('bdd-cc-r1', ?1, 'REVERSION', 500, ?2, ?3, ?3, 'EFECTIVO', ?4, 'Error de cobro', ?5)",
                params![boleta_id, turno_id, admin_id, mov_c, ahora],
            )?;

            conn.execute(
                "INSERT INTO devoluciones (idempotency_key, venta_id, turno_id, usuario_id, destino_monetario, monto_centavos, motivo, creado_ts)
                 VALUES ('bdd-dev-1', ?1, ?2, ?3, 'EFECTIVO_CAJA', 300, 'Garantía', ?4)",
                params![venta_id, turno_id, admin_id, ahora],
            )?;

            conn.execute(
                "INSERT INTO proveedores (razon_social, activo, creado_ts) VALUES ('Prov Mix', 1, ?1)",
                [ahora],
            )?;
            let prov_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO facturas_compra (idempotency_key, proveedor_id, tipo_comp, nro_comp, total_centavos, saldo_pendiente_centavos, estado, usuario_id, creado_ts)
                 VALUES ('bdd-fc-1', ?1, 'A', '0001-0001', 12000, 12000, 'ACTIVA', ?2, ?3)",
                params![prov_id, admin_id, ahora],
            )?;
            Ok(())
        })
        .await
        .expect("seed operacion mixta");
}

#[when(expr = "el administrador consulta el panel gerencial para el período {string}")]
async fn when_consulta_panel(world: &mut ErpWorld, periodo: String) {
    let cookie = active_cookie(world);
    let (status, val) = world
        .get_json_accept(&format!("/admin/panel?periodo={periodo}"), &cookie)
        .await;
    assert_eq!(status, StatusCode::OK);
    world.last_http_status = Some(status);
    world.last_json = Some(val);
}

#[then("el panel informa ventas devengadas mayores al dinero real percibido")]
fn then_devengadas_mayor_real(world: &mut ErpWorld) {
    let v = world.last_json.as_ref().expect("last_json");
    let dev = v["ventas_devengadas_centavos"].as_i64().unwrap();
    let real = v["dinero_real_centavos"].as_i64().unwrap();
    assert_eq!(dev, 10_000);
    assert_eq!(real, 6_700);
    assert!(dev > real);
}

#[then("los indicadores de transferencias pendientes, deuda CC y deuda a proveedores muestran los saldos exactos")]
fn then_saldos_exactos(world: &mut ErpWorld) {
    let v = world.last_json.as_ref().expect("last_json");
    assert_eq!(v["transferencias_pendientes_centavos"].as_i64().unwrap(), 4_000);
    assert_eq!(v["transferencias_pendientes_cantidad"].as_i64().unwrap(), 1);
    assert_eq!(v["deuda_cc_centavos"].as_i64().unwrap(), 2_000);
    assert_eq!(v["deuda_proveedores_centavos"].as_i64().unwrap(), 12_000);
}

#[given("ventas confirmadas hoy y hace diez días sobre el mismo catálogo")]
async fn given_ventas_hoy_y_10d(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let ref_ts = days_from_civil(2026, 6, 15) * 86_400 + 12 * 3600;
    let hace_10_dias = ref_ts - 10 * 86_400;
    world.dash_ref_ts = Some(ref_ts);

    db.writer()
        .execute(move |conn| {
            let admin_id: i64 =
                conn.query_row("SELECT id FROM usuarios ORDER BY id ASC LIMIT 1", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                 VALUES (?1, 'ABIERTO', 0, ?2)",
                params![admin_id, hace_10_dias],
            )?;
            let turno_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('bdd-t-hoy', ?1, ?2, 3000, ?3)",
                params![turno_id, admin_id, ref_ts],
            )?;
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('bdd-t-10d', ?1, ?2, 5000, ?3)",
                params![turno_id, admin_id, hace_10_dias],
            )?;
            Ok(())
        })
        .await
        .expect("seed ventas temporales");
}

#[when(expr = "el administrador consulta el panel gerencial para los períodos {string}, {string} y {string}")]
async fn when_consulta_tres_periodos(world: &mut ErpWorld, p1: String, p2: String, p3: String) {
    let db = world.db.as_ref().expect("db");
    let ref_ts = world.dash_ref_ts;
    world.dash_periodos_resumen.clear();
    for p in [p1, p2, p3] {
        let per = PeriodoDashboard::from_query(Some(&p));
        let res = consultar_dashboard(db, per, ref_ts)
            .await
            .expect("consultar dashboard");
        world.dash_periodos_resumen.push(serde_json::to_value(res).unwrap());
    }
}

#[then("cada ventana temporal incluye únicamente los movimientos del período seleccionado")]
fn then_ventanas_separadas(world: &mut ErpWorld) {
    assert_eq!(world.dash_periodos_resumen.len(), 3);
    assert_eq!(world.dash_periodos_resumen[0]["ventas_devengadas_centavos"], 3_000);
    assert_eq!(world.dash_periodos_resumen[1]["ventas_devengadas_centavos"], 3_000);
    assert_eq!(world.dash_periodos_resumen[2]["ventas_devengadas_centavos"], 8_000);
}

#[given(
    expr = "una venta confirmada de {int} Mili-unidad con costo unitario de {int} centavos y subtotal de {int} centavos"
)]
async fn given_venta_margen(world: &mut ErpWorld, cant: i64, costo: i64, subtotal: i64) {
    let db = world.ensure_db(5000).clone();
    let ahora = now_ts();
    db.writer()
        .execute(move |conn| {
            let admin_id: i64 =
                conn.query_row("SELECT id FROM usuarios ORDER BY id ASC LIMIT 1", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, costo_neto_centavos, precio_venta_centavos, activo, estado, creado_ts)
                 VALUES ('Prod Margen', 'prod margen', 10000, ?1, ?2, 1, 'ACTIVO', ?3)",
                params![costo, subtotal, ahora],
            )?;
            let prod_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                 VALUES (?1, 'ABIERTO', 0, ?2)",
                params![admin_id, ahora],
            )?;
            let turno_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('bdd-m-1', ?1, ?2, ?3, ?4)",
                params![turno_id, admin_id, subtotal, ahora],
            )?;
            let venta_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_items (venta_id, producto_id, cantidad_mili, precio_unitario_centavos, costo_unitario_snapshot_centavos, descuento_bp, subtotal_centavos)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
                params![venta_id, prod_id, cant, subtotal, costo, subtotal],
            )?;
            Ok(())
        })
        .await
        .expect("seed venta margen");
}

#[when("el administrador consulta el margen bruto estimado en el panel gerencial")]
async fn when_consulta_margen(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    let (status, val) = world.get_json_accept("/admin/panel?periodo=hoy", &cookie).await;
    assert_eq!(status, StatusCode::OK);
    world.last_json = Some(val);
}

#[then(expr = "el margen bruto estimado resulta exacto en {int} centavos con redondeo Half-Up")]
fn then_margen_exacto(world: &mut ErpWorld, esperado: i64) {
    let v = world.last_json.as_ref().expect("last_json");
    assert_eq!(v["margen_bruto_centavos"].as_i64().unwrap(), esperado);
}

#[given("productos con stock negativo, stock por debajo del mínimo y stock en cero con mínimo cero")]
async fn given_productos_stock_alertas(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let ahora = now_ts();
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, activo, estado, creado_ts)
                 VALUES ('Prod Negativo', 'prod negativo', -1000, 1000, 1, 'ACTIVO', ?1)",
                [ahora],
            )?;
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, activo, estado, creado_ts)
                 VALUES ('Prod Bajo', 'prod bajo', 500, 2000, 1, 'ACTIVO', ?1)",
                [ahora],
            )?;
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, activo, estado, creado_ts)
                 VALUES ('Prod Min Cero', 'prod min cero', 0, 0, 1, 'ACTIVO', ?1)",
                [ahora],
            )?;
            Ok(())
        })
        .await
        .expect("seed stock alertas");
}

#[when("el administrador consulta el panel de alertas operativas")]
async fn when_consulta_alertas(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    let (status, val) = world.get_json_accept("/admin/alertas", &cookie).await;
    assert_eq!(status, StatusCode::OK);
    world.last_json = Some(val);
}

#[then("el panel alerta el producto con stock negativo y el de stock bajo")]
fn then_alerta_negativo_y_bajo(world: &mut ErpWorld) {
    let v = world.last_json.as_ref().expect("last_json");
    assert_eq!(v["stock_negativo"].as_array().unwrap().len(), 1);
    assert_eq!(v["stock_negativo"][0]["nombre"], "Prod Negativo");
    assert_eq!(v["stock_bajo"].as_array().unwrap().len(), 1);
    assert_eq!(v["stock_bajo"][0]["nombre"], "Prod Bajo");
}

#[then("omite el producto con stock mínimo configurado en cero")]
fn then_omite_minimo_cero(world: &mut ErpWorld) {
    let v = world.last_json.as_ref().expect("last_json");
    let bajos = v["stock_bajo"].as_array().unwrap();
    assert!(!bajos.iter().any(|x| x["nombre"] == "Prod Min Cero"));
}

#[given("un catálogo numeroso con productos sin rotación, transferencias pendientes y desvío de margen")]
async fn given_catalogo_numeroso_alertas(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let ahora = now_ts();
    db.writer()
        .execute(move |conn| {
            let admin_id: i64 =
                conn.query_row("SELECT id FROM usuarios ORDER BY id ASC LIMIT 1", [], |r| r.get(0))?;
            for i in 0..400 {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, costo_neto_centavos, precio_venta_centavos, ganancia_objetivo_bp, activo, estado, creado_ts)
                     VALUES (?1, ?2, 5000, 1000, 1000, 1500, 3000, 1, 'ACTIVO', ?3)",
                    params![format!("Cat {i}"), format!("cat {i}"), ahora],
                )?;
            }
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, activo, estado, ultima_venta_ts, creado_ts)
                 VALUES ('SinRot BDD', 'sinrot bdd', 2000, 1, 'SIN_ROTACION', ?1, ?1)",
                [ahora - 100 * 86_400],
            )?;
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, costo_neto_centavos, precio_venta_centavos, ganancia_objetivo_bp, activo, estado, creado_ts)
                 VALUES ('Desvio BDD', 'desvio bdd', 2000, 1000, 1100, 3000, 1, 'ACTIVO', ?1)",
                [ahora],
            )?;
            conn.execute(
                "INSERT INTO cuentas_transferencia (nombre, alias_o_cbu, activa) VALUES ('Cta', 'cta.alias', 1)",
                [],
            )?;
            let cta_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts) VALUES (?1, 'ABIERTO', 0, ?2)",
                params![admin_id, ahora],
            )?;
            let turno_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts) VALUES ('bdd-tx-p', ?1, ?2, 1000, ?3)",
                params![turno_id, admin_id, ahora],
            )?;
            let vid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, cuenta_destino_id, estado_transferencia)
                 VALUES (?1, 'TRANSFERENCIA', 1000, ?2, 'PENDIENTE')",
                params![vid, cta_id],
            )?;
            Ok(())
        })
        .await
        .expect("seed catalogo numeroso");
}

#[when("el administrador consulta el panel de alertas operativas midiendo su latencia")]
async fn when_consulta_alertas_con_latencia(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    let (status, val) = world.get_json_accept("/admin/alertas", &cookie).await;
    assert_eq!(status, StatusCode::OK);
    world.last_json = Some(val);
}

#[then("la consulta de alertas responde en menos de 5 milisegundos con todos los grupos informados")]
fn then_alertas_menos_5ms(world: &mut ErpWorld) {
    let v = world.last_json.as_ref().expect("last_json");
    let lat_ms = v["latencia_ms"].as_u64().unwrap();
    assert!(lat_ms < 5, "latencia_ms={lat_ms}");
    assert!(!v["sin_rotacion"].as_array().unwrap().is_empty());
    assert!(!v["transferencias_pendientes"].as_array().unwrap().is_empty());
    assert!(!v["desvio_margen"].as_array().unwrap().is_empty());
}

#[given(
    expr = "un producto en estado {string} con stock {int} Mili-unidad y última venta hace {int} días"
)]
async fn given_prod_estado_stock_dias(
    world: &mut ErpWorld,
    estado: String,
    stock: i64,
    dias: i64,
) {
    let db = world.ensure_db(5000).clone();
    let ahora = now_ts();
    let venta_ts = ahora - dias * 86_400;
    world.dash_ref_ts = Some(ahora);
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, precio_venta_centavos, activo, estado, ultima_venta_ts, creado_ts)
                 VALUES ('Router WiFi', 'router wifi', ?1, 25000, 1, ?2, ?3, ?3)",
                params![stock, estado, venta_ts],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed prod rotacion");
    world.producto_id = Some(pid);
}

#[given(
    expr = "un producto en estado {string} con stock {int} Mili-unidad y sin ventas ni compras desde hace {int} días"
)]
async fn given_prod_sin_stock_ni_movs(
    world: &mut ErpWorld,
    estado: String,
    stock: i64,
    dias: i64,
) {
    let db = world.ensure_db(5000).clone();
    let ahora = now_ts();
    let viejo_ts = ahora - dias * 86_400;
    world.dash_ref_ts = Some(ahora);
    let pid = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, precio_venta_centavos, activo, estado, ultima_venta_ts, ultima_compra_ts, creado_ts)
                 VALUES ('Router Legacy', 'router legacy', ?1, 15000, 1, ?2, ?3, ?3, ?3)",
                params![stock, estado, viejo_ts],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed prod inactivo");
    world.producto_id = Some(pid);
}

#[when("se ejecuta la evaluación automática de estados de productos")]
async fn when_evaluar_estados(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db");
    let res = evaluar_transiciones_estado(db, world.dash_ref_ts)
        .await
        .expect("evaluar estados");
    world.last_json = Some(serde_json::to_value(res).unwrap());
}

#[then(
    expr = "el producto pasa a estado {string} permaneciendo vendible y localizable por búsqueda FTS5"
)]
async fn then_pasa_a_sin_rotacion_fts5(world: &mut ErpWorld, esperado: String) {
    let db = world.db.as_ref().expect("db");
    let pid = world.producto_id.expect("producto_id");
    db.reader()
        .query(move |conn| {
            let (st, act): (String, i64) = conn.query_row(
                "SELECT estado, activo FROM productos WHERE id = ?1",
                [pid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            assert_eq!(st, esperado);
            assert_eq!(act, 1);
            let hits = buscar_productos_sync(conn, "router", true, 10).unwrap();
            assert!(hits.iter().any(|h| h.id == pid));
            Ok(())
        })
        .await
        .unwrap();
}

#[then(
    expr = "el producto pasa a estado {string} y queda excluido de la búsqueda operativa en mostrador"
)]
async fn then_pasa_a_inactivo_excluido(world: &mut ErpWorld, esperado: String) {
    let db = world.db.as_ref().expect("db");
    let pid = world.producto_id.expect("producto_id");
    db.reader()
        .query(move |conn| {
            let (st, act): (String, i64) = conn.query_row(
                "SELECT estado, activo FROM productos WHERE id = ?1",
                [pid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            assert_eq!(st, esperado);
            assert_eq!(act, 0);
            let hits = buscar_productos_sync(conn, "router", true, 10).unwrap();
            assert!(!hits.iter().any(|h| h.id == pid));
            Ok(())
        })
        .await
        .unwrap();
}

#[given(expr = "productos en estado {string} e {string}")]
async fn given_prods_sin_rot_e_inactivo(world: &mut ErpWorld, e1: String, e2: String) {
    let db = world.ensure_db(5000).clone();
    let ahora = now_ts();
    let (p1, p2, prov) = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, precio_venta_centavos, activo, estado, creado_ts)
                 VALUES ('Prod Rot', 'prod rot', 1000, 5000, 1, ?1, ?2)",
                params![e1, ahora],
            )?;
            let p1 = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, precio_venta_centavos, activo, estado, creado_ts)
                 VALUES ('Prod Inact', 'prod inact', 0, 5000, 0, ?1, ?2)",
                params![e2, ahora],
            )?;
            let p2 = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO proveedores (razon_social, activo, creado_ts) VALUES ('Prov R', 1, ?1)",
                [ahora],
            )?;
            let prov = conn.last_insert_rowid();
            Ok((p1, p2, prov))
        })
        .await
        .unwrap();
    world.dash_productos_por_nombre.insert("rot".to_string(), p1);
    world.dash_productos_por_nombre.insert("inact".to_string(), p2);
    world.proveedor_id = Some(prov);
}

#[when(
    "se registra una compra sobre el producto inactivo y el administrador reactiva manualmente el restante"
)]
async fn when_compra_y_reactivacion_manual(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db").clone();
    let p_rot = *world.dash_productos_por_nombre.get("rot").unwrap();
    let p_inact = *world.dash_productos_por_nombre.get("inact").unwrap();
    let prov_id = world.proveedor_id.unwrap();
    let admin_id: i64 = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT id FROM usuarios ORDER BY id ASC LIMIT 1",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .unwrap();

    registrar_factura_compra(
        &db,
        admin_id,
        NuevaFacturaCompraInput {
            idempotency_key: "bdd-react-comp".to_string(),
            proveedor_id: prov_id,
            tipo_comp: TipoComprobanteCompra::A,
            nro_comp: "0001-0123".to_string(),
            percepciones_centavos: 0,
            ganancia_encabezado_bp: 3000,
            items: vec![ItemFacturaCompraInput {
                producto_id: p_inact,
                cantidad_bultos: 1,
                unidades_por_bulto: 3,
                costo_neto_centavos: 2000,
                iva_bp: 2100,
                flete_bp: 0,
                ganancia_override_bp: None,
            }],
        },
    )
    .await
    .unwrap();

    let cookie = active_cookie(world);
    let (status, _) = world
        .post_json(
            &format!("/admin/productos/{p_rot}/reactivar"),
            &cookie,
            serde_json::json!({}),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[then(expr = "ambos productos recuperan el estado {string} y quedan disponibles en mostrador")]
async fn then_ambos_activos(world: &mut ErpWorld, esperado: String) {
    let db = world.db.as_ref().expect("db");
    let p_rot = *world.dash_productos_por_nombre.get("rot").unwrap();
    let p_inact = *world.dash_productos_por_nombre.get("inact").unwrap();
    db.reader()
        .query(move |conn| {
            for pid in [p_rot, p_inact] {
                let (st, act): (String, i64) = conn.query_row(
                    "SELECT estado, activo FROM productos WHERE id = ?1",
                    [pid],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                assert_eq!(st, esperado);
                assert_eq!(act, 1);
            }
            Ok(())
        })
        .await
        .unwrap();
}

#[given("ventas confirmadas registradas en la base operativa")]
async fn given_ventas_confirmadas_base(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let ahora = now_ts();
    db.writer()
        .execute(move |conn| {
            let admin_id: i64 =
                conn.query_row("SELECT id FROM usuarios ORDER BY id ASC LIMIT 1", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                 VALUES (?1, 'ABIERTO', 0, ?2)",
                params![admin_id, ahora],
            )?;
            let tid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('bdd-bkp-v1', ?1, ?2, 5000, ?3)",
                params![tid, admin_id, ahora],
            )?;
            Ok(())
        })
        .await
        .unwrap();
}

#[when("el administrador dispara un backup manual con destino local configurado")]
async fn when_dispara_backup_local(world: &mut ErpWorld) {
    let bdir = world.temp_dir.as_ref().unwrap().path().join("backups");
    world.dash_backup_dir = Some(bdir);
    world.dash_external_dir = None;
    let cookie = active_cookie(world);
    let (status, val) = world
        .post_json("/admin/backups/ejecutar", &cookie, serde_json::json!({}))
        .await;
    world.last_http_status = Some(status);
    world.last_json = Some(val);
}

#[then("se genera un respaldo validado con integrity_check, foreign_key_check y ventas no decrecientes")]
fn then_respaldo_validado(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let v = world.last_json.as_ref().expect("last_json");
    let ruta = PathBuf::from(v["ruta_local"].as_str().unwrap());
    assert!(ruta.exists());
    assert!(v["ventas_count"].as_i64().unwrap() >= 1);
}

#[then(expr = "queda asentado un registro inmutable en el historial de backups con estado {string}")]
async fn then_historial_con_estado(world: &mut ErpWorld, esperado: String) {
    let db = world.db.as_ref().expect("db");
    let hist = listar_historial_backups(db, 10).await.unwrap();
    assert!(!hist.is_empty());
    assert_eq!(hist[0].estado, esperado);
}

#[given("un destino externo de respaldo inaccesible o desmontado")]
fn given_destino_externo_inaccesible(world: &mut ErpWorld) {
    let base = world.temp_dir.as_ref().unwrap().path();
    world.dash_backup_dir = Some(base.join("backups"));
    world.dash_external_dir = Some(base.join("usb_inexistente"));
}

#[when("el administrador dispara un backup manual 3-2-1")]
async fn when_dispara_backup_321(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    let (status, val) = world
        .post_json("/admin/backups/ejecutar", &cookie, serde_json::json!({}))
        .await;
    world.last_http_status = Some(status);
    world.last_json = Some(val);
}

#[then(expr = "el backup local válido se conserva en disco y el historial registra estado {string}")]
async fn then_backup_local_conservado(world: &mut ErpWorld, esperado: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let v = world.last_json.as_ref().expect("last_json");
    assert!(PathBuf::from(v["ruta_local"].as_str().unwrap()).exists());
    let db = world.db.as_ref().expect("db");
    let hist = listar_historial_backups(db, 10).await.unwrap();
    assert_eq!(hist[0].estado, esperado);
}

#[given("un respaldo previo exitoso con mayor cantidad de ventas que la base actual simulada")]
async fn given_respaldo_previo_mayor_ventas(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let base = world.temp_dir.as_ref().unwrap().path();
    world.dash_backup_dir = Some(base.join("backups_fail"));
    db.writer()
        .execute(|conn| {
            conn.execute(
                "INSERT INTO backup_historial (creado_ts, origen, estado, ventas_count, integrity_check_ok, foreign_key_check_ok)
                 VALUES (100, 'MANUAL', 'OK', 50, 1, 1)",
                [],
            )?;
            Ok(())
        })
        .await
        .unwrap();
}

#[when("se ejecuta la validación de integridad del backup")]
async fn when_ejecuta_validacion_fallida(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("db");
    let res = ejecutar_backup_321(
        db,
        &world.dash_backup_coord,
        &BackupOpciones {
            backup_dir: world.dash_backup_dir.clone().unwrap(),
            external_dir: None,
            politica_gfs: BackupPoliticaGfs::default(),
        },
        OrigenBackup::Manual,
        None,
    )
    .await;
    assert!(res.is_err());
}

#[then(expr = "el archivo temporal es eliminado y el historial registra estado {string} visible como alerta crítica")]
async fn then_tmp_eliminado_y_alerta_critica(world: &mut ErpWorld, esperado: String) {
    let bdir = world.dash_backup_dir.as_ref().unwrap();
    let tmps: Vec<_> = std::fs::read_dir(bdir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(tmps.is_empty());

    let db = world.db.as_ref().expect("db");
    let hist = listar_historial_backups(db, 5).await.unwrap();
    assert_eq!(hist[0].estado, esperado);

    let alertas = consultar_alertas(db).await.unwrap();
    assert_eq!(alertas.ultimo_backup.severidad, "critica");
}

#[given("un directorio de respaldos con archivos diarios históricos que exceden la ventana de retención")]
fn given_directorio_gfs_historico(world: &mut ErpWorld) {
    let gfs_dir = world.temp_dir.as_ref().unwrap().path().join("gfs_bdd");
    std::fs::create_dir_all(&gfs_dir).unwrap();
    let base_day = days_from_civil(2026, 12, 16);
    for d in 0..50 {
        let ts = (base_day - d) * 86_400 + 3600;
        std::fs::write(gfs_dir.join(formatear_nombre_backup(ts)), b"db").unwrap();
    }
    world.dash_backup_dir = Some(gfs_dir);
}

#[when("se ejecuta la poda de retención GFS sobre el directorio local")]
fn when_ejecuta_poda_gfs(world: &mut ErpWorld) {
    let gfs_dir = world.dash_backup_dir.as_ref().unwrap();
    let podados =
        aplicar_poda_gfs_en_directorio(gfs_dir, BackupPoliticaGfs::default(), None).unwrap();
    world.dash_podados = podados;
}

#[then("se conservan las copias dentro de las ventanas diaria, semanal y mensual y se eliminan las excedentes")]
fn then_conserva_gfs(world: &mut ErpWorld) {
    assert!(!world.dash_podados.is_empty());
    let gfs_dir = world.dash_backup_dir.as_ref().unwrap();
    let restantes = std::fs::read_dir(gfs_dir).unwrap().count();
    assert!((7..=23).contains(&restantes), "restantes={restantes}");
}

#[given("un proceso de backup en ejecución sobre el coordinador")]
fn given_backup_en_ejecucion(world: &mut ErpWorld) {
    let guard = world.dash_backup_coord.try_acquire().unwrap();
    world.dash_backup_guard = Some(guard);
}

#[when("se solicita iniciar un segundo backup en paralelo")]
async fn when_segundo_backup_paralelo(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    let (status, val) = world
        .post_json("/admin/backups/ejecutar", &cookie, serde_json::json!({}))
        .await;
    world.last_http_status = Some(status);
    world.last_json = Some(val);
}

#[then("la segunda solicitud es rechazada por conflicto de concurrencia sin afectar el respaldo en curso")]
fn then_rechazado_409(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
    world.dash_backup_guard.take();
}

#[when("el usuario intenta acceder al panel gerencial, alertas operativas o ejecución de backups")]
async fn when_usuario_accede_admin_dash(world: &mut ErpWorld) {
    let cookie = active_cookie(world);
    world.dash_rbac_statuses.clear();
    for (method, uri) in [
        (Method::GET, "/admin/panel"),
        (Method::GET, "/admin/alertas"),
        (Method::GET, "/admin/backups"),
        (Method::POST, "/admin/backups/ejecutar"),
    ] {
        let status = match method {
            Method::GET => world.get_json_accept(uri, &cookie).await.0,
            _ => world.post_json(uri, &cookie, serde_json::json!({})).await.0,
        };
        world.dash_rbac_statuses.push(status);
    }
}

#[then("el acceso administrativo es denegado por falta de permisos RBAC")]
fn then_acceso_denegado_rbac_dash(world: &mut ErpWorld) {
    if !world.dash_rbac_statuses.is_empty() {
        assert_eq!(world.dash_rbac_statuses.len(), 4);
        for st in &world.dash_rbac_statuses {
            assert_eq!(*st, StatusCode::FORBIDDEN);
        }
    } else {
        assert_eq!(
            world.last_http_status,
            Some(StatusCode::FORBIDDEN),
            "El acceso administrativo debía responder 403 Forbidden"
        );
    }
}
