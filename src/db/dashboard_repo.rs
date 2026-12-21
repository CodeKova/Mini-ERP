use rusqlite::{params, Connection, OptionalExtension};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::db::caja_repo::with_savepoint;
use crate::db::{Database, DbError};
use crate::domain::dashboard::{
    calcular_desvio_margen_bp, calcular_margen_bruto_item, civil_from_days, AlertaBackupEstado,
    AlertaMargenItem, AlertaSinRotacionItem, AlertaStockItem, AlertaTransferenciaItem,
    AlertasResumen, ConciliacionMedioPagoItem, DashboardAlertaAccionable, DashboardError,
    DashboardPanelExtra, DashboardResumen, EvaluacionEstadosResumen, PeriodoDashboard,
};
use crate::domain::money::{formatear_centavos_ars, formatear_mili_ar, Centavos, MiliUnidades};

fn now_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Consulta los 6 indicadores del Dashboard Admin en `DbReader` (`query_only = ON`).
pub async fn consultar_dashboard(
    db: &Database,
    periodo: PeriodoDashboard,
    ahora_ts: Option<i64>,
) -> Result<DashboardResumen, DashboardError> {
    let ts_ref = ahora_ts.unwrap_or_else(now_unix_ts);
    let (desde_ts, hasta_ts) = periodo.rango_ts(ts_ref);
    let periodo_str = periodo.as_str().to_string();
    let periodo_etiqueta = periodo.etiqueta().to_string();

    db.reader()
        .query(move |conn| {
            Ok(consultar_dashboard_sync(
                conn,
                &periodo_str,
                &periodo_etiqueta,
                desde_ts,
                hasta_ts,
            ))
        })
        .await
        .map_err(DashboardError::Db)?
}

pub fn consultar_dashboard_sync(
    conn: &Connection,
    periodo: &str,
    periodo_etiqueta: &str,
    desde_ts: i64,
    hasta_ts: i64,
) -> Result<DashboardResumen, DashboardError> {
    let ventas_devengadas_centavos: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(total_centavos), 0)
             FROM ventas
             WHERE creado_ts >= ?1 AND creado_ts <= ?2",
            params![desde_ts, hasta_ts],
            |r| r.get(0),
        )
        .map_err(DbError::from)?;

    let pagos_venta_reales: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(vp.monto_centavos), 0)
             FROM venta_pagos vp
             JOIN ventas v ON v.id = vp.venta_id
             WHERE v.creado_ts >= ?1 AND v.creado_ts <= ?2
               AND (
                   vp.medio IN ('EFECTIVO', 'TARJETA')
                   OR (vp.medio = 'TRANSFERENCIA' AND vp.estado_transferencia = 'VERIFICADA')
               )",
            params![desde_ts, hasta_ts],
            |r| r.get(0),
        )
        .map_err(DbError::from)?;

    let cc_cobros_reales: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(cm.monto_centavos), 0)
             FROM cc_movimientos cm
             WHERE cm.creado_ts >= ?1 AND cm.creado_ts <= ?2
               AND cm.tipo = 'COBRO'
               AND (cm.medio != 'TRANSFERENCIA' OR cm.estado_transferencia = 'VERIFICADA')",
            params![desde_ts, hasta_ts],
            |r| r.get(0),
        )
        .map_err(DbError::from)?;

    let cc_reversiones_reales: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(cm.monto_centavos), 0)
             FROM cc_movimientos cm
             WHERE cm.creado_ts >= ?1 AND cm.creado_ts <= ?2
               AND cm.tipo = 'REVERSION'
               AND (cm.medio != 'TRANSFERENCIA' OR cm.estado_transferencia = 'VERIFICADA')",
            params![desde_ts, hasta_ts],
            |r| r.get(0),
        )
        .map_err(DbError::from)?;

    let devoluciones_efectivo: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(d.monto_centavos), 0)
             FROM devoluciones d
             WHERE d.creado_ts >= ?1 AND d.creado_ts <= ?2
               AND d.destino_monetario = 'EFECTIVO_CAJA'",
            params![desde_ts, hasta_ts],
            |r| r.get(0),
        )
        .map_err(DbError::from)?;

    let dinero_real_centavos = pagos_venta_reales
        .saturating_add(cc_cobros_reales)
        .saturating_sub(cc_reversiones_reales)
        .saturating_sub(devoluciones_efectivo);

    let (vp_pend_monto, vp_pend_cnt): (i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(monto_centavos), 0), COUNT(*)
             FROM venta_pagos
             WHERE medio = 'TRANSFERENCIA' AND estado_transferencia = 'PENDIENTE'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(DbError::from)?;

    let (cc_pend_monto, cc_pend_cnt): (i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(monto_centavos), 0), COUNT(*)
             FROM cc_movimientos
             WHERE medio = 'TRANSFERENCIA' AND estado_transferencia = 'PENDIENTE'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(DbError::from)?;

    let transferencias_pendientes_centavos = vp_pend_monto.saturating_add(cc_pend_monto);
    let transferencias_pendientes_cantidad = vp_pend_cnt.saturating_add(cc_pend_cnt);

    let mut stmt_items = conn
        .prepare(
            "SELECT vi.subtotal_centavos, vi.costo_unitario_snapshot_centavos, vi.cantidad_mili
             FROM venta_items vi
             JOIN ventas v ON v.id = vi.venta_id
             WHERE v.creado_ts >= ?1 AND v.creado_ts <= ?2",
        )
        .map_err(DbError::from)?;

    let mut rows = stmt_items
        .query(params![desde_ts, hasta_ts])
        .map_err(DbError::from)?;
    let mut margen_bruto_centavos: i64 = 0;
    while let Some(row) = rows.next().map_err(DbError::from)? {
        let subtotal: i64 = row.get(0).map_err(DbError::from)?;
        let costo_unit: i64 = row.get(1).map_err(DbError::from)?;
        let cantidad_mili: i64 = row.get(2).map_err(DbError::from)?;
        let item_margen = calcular_margen_bruto_item(subtotal, costo_unit, cantidad_mili)?;
        margen_bruto_centavos = margen_bruto_centavos.saturating_add(item_margen);
    }

    let deuda_cc_centavos: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(saldo_pendiente_centavos), 0)
             FROM cc_boletas
             WHERE estado = 'ABIERTA'",
            [],
            |r| r.get(0),
        )
        .map_err(DbError::from)?;

    let deuda_proveedores_centavos: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(saldo_pendiente_centavos), 0)
             FROM facturas_compra
             WHERE estado = 'ACTIVA'",
            [],
            |r| r.get(0),
        )
        .map_err(DbError::from)?;

    Ok(DashboardResumen {
        periodo: periodo.to_string(),
        periodo_etiqueta: periodo_etiqueta.to_string(),
        desde_ts,
        hasta_ts,
        ventas_devengadas_centavos,
        dinero_real_centavos,
        transferencias_pendientes_centavos,
        transferencias_pendientes_cantidad,
        margen_bruto_centavos,
        deuda_cc_centavos,
        deuda_proveedores_centavos,
    })
}

/// Consulta la conciliación agrupada por medio de pago en `DbReader` (`query_only = ON`).
pub async fn consultar_conciliacion_dashboard(
    db: &Database,
    periodo: PeriodoDashboard,
    ahora_ts: Option<i64>,
) -> Result<Vec<ConciliacionMedioPagoItem>, DashboardError> {
    let ts_ref = ahora_ts.unwrap_or_else(now_unix_ts);
    let (desde_ts, hasta_ts) = periodo.rango_ts(ts_ref);
    db.reader()
        .query(move |conn| {
            Ok(consultar_conciliacion_dashboard_sync(
                conn, desde_ts, hasta_ts,
            ))
        })
        .await
        .map_err(DashboardError::Db)?
}

pub fn consultar_conciliacion_dashboard_sync(
    conn: &Connection,
    desde_ts: i64,
    hasta_ts: i64,
) -> Result<Vec<ConciliacionMedioPagoItem>, DashboardError> {
    let query_bucket = |sql: &str| -> Result<(i64, i64), DashboardError> {
        conn.query_row(sql, params![desde_ts, hasta_ts], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .map_err(|e| DashboardError::Db(DbError::from(e)))
    };

    let (ef_ops, ef_monto) = query_bucket(
        "SELECT COUNT(*), COALESCE(SUM(vp.monto_centavos), 0)
         FROM venta_pagos vp
         JOIN ventas v ON v.id = vp.venta_id
         WHERE v.creado_ts >= ?1 AND v.creado_ts <= ?2
           AND vp.medio = 'EFECTIVO'",
    )?;

    let (tar_ops, tar_monto) = query_bucket(
        "SELECT COUNT(*), COALESCE(SUM(vp.monto_centavos), 0)
         FROM venta_pagos vp
         JOIN ventas v ON v.id = vp.venta_id
         WHERE v.creado_ts >= ?1 AND v.creado_ts <= ?2
           AND vp.medio = 'TARJETA'",
    )?;

    let (tx_ver_ops, tx_ver_monto) = query_bucket(
        "SELECT COUNT(*), COALESCE(SUM(vp.monto_centavos), 0)
         FROM venta_pagos vp
         JOIN ventas v ON v.id = vp.venta_id
         WHERE v.creado_ts >= ?1 AND v.creado_ts <= ?2
           AND vp.medio = 'TRANSFERENCIA'
           AND vp.estado_transferencia = 'VERIFICADA'",
    )?;

    let (tx_pend_ops, tx_pend_monto) = query_bucket(
        "SELECT COUNT(*), COALESCE(SUM(vp.monto_centavos), 0)
         FROM venta_pagos vp
         JOIN ventas v ON v.id = vp.venta_id
         WHERE v.creado_ts >= ?1 AND v.creado_ts <= ?2
           AND vp.medio = 'TRANSFERENCIA'
           AND vp.estado_transferencia = 'PENDIENTE'",
    )?;

    let (cc_ops, cc_monto) = query_bucket(
        "SELECT COUNT(*), COALESCE(SUM(vp.monto_centavos), 0)
         FROM venta_pagos vp
         JOIN ventas v ON v.id = vp.venta_id
         WHERE v.creado_ts >= ?1 AND v.creado_ts <= ?2
           AND vp.medio = 'CUENTA_CORRIENTE'",
    )?;

    Ok(vec![
        ConciliacionMedioPagoItem {
            medio_label: "Efectivo".to_string(),
            operaciones: ef_ops,
            estado_label: "En caja".to_string(),
            estado_tone: "success".to_string(),
            monto_centavos: ef_monto,
        },
        ConciliacionMedioPagoItem {
            medio_label: "Débito / Tarjeta".to_string(),
            operaciones: tar_ops,
            estado_label: "Acreditado".to_string(),
            estado_tone: "success".to_string(),
            monto_centavos: tar_monto,
        },
        ConciliacionMedioPagoItem {
            medio_label: "Transferencias verificadas".to_string(),
            operaciones: tx_ver_ops,
            estado_label: "Liquidado".to_string(),
            estado_tone: "success".to_string(),
            monto_centavos: tx_ver_monto,
        },
        ConciliacionMedioPagoItem {
            medio_label: "Transferencias bancarias".to_string(),
            operaciones: tx_pend_ops,
            estado_label: "Por conciliar".to_string(),
            estado_tone: "warning".to_string(),
            monto_centavos: tx_pend_monto,
        },
        ConciliacionMedioPagoItem {
            medio_label: "Cuenta Corriente".to_string(),
            operaciones: cc_ops,
            estado_label: "A cobrar".to_string(),
            estado_tone: "neutral".to_string(),
            monto_centavos: cc_monto,
        },
    ])
}

fn formatear_margen_pct_es(margen_centavos: i64, ventas_centavos: i64) -> String {
    if ventas_centavos <= 0 {
        return "0,0 %".to_string();
    }
    let decimos = Decimal::from(margen_centavos)
        .checked_mul(Decimal::from(1_000_i64))
        .and_then(|v| v.checked_div(Decimal::from(ventas_centavos)))
        .map(|d| d.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero))
        .and_then(|d| d.to_i64())
        .unwrap_or(0);
    let sign = if decimos < 0 { "-" } else { "" };
    let abs = decimos.unsigned_abs();
    format!("{sign}{},{} %", abs / 10, abs % 10)
}

fn formatear_ts_utc_corto(ts: i64) -> String {
    let days = ts.div_euclid(86_400);
    let secs_of_day = ts.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let hh = secs_of_day / 3_600;
    let mm = (secs_of_day % 3_600) / 60;
    format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02} UTC")
}

fn formatear_tamano_bytes(bytes: i64) -> String {
    if bytes < 0 {
        return "0 B".to_string();
    }
    if bytes < 1_024 {
        return format!("{bytes} B");
    }
    if bytes < 1_024 * 1_024 {
        let decimos_kb = Decimal::from(bytes)
            .checked_mul(Decimal::from(10_i64))
            .and_then(|v| v.checked_div(Decimal::from(1_024_i64)))
            .map(|d| d.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero))
            .and_then(|d| d.to_i64())
            .unwrap_or(0);
        return format!("{},{} KB", decimos_kb / 10, decimos_kb % 10);
    }
    let decimos_mb = Decimal::from(bytes)
        .checked_mul(Decimal::from(10_i64))
        .and_then(|v| v.checked_div(Decimal::from(1_024_i64 * 1_024_i64)))
        .map(|d| d.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero))
        .and_then(|d| d.to_i64())
        .unwrap_or(0);
    format!("{},{} MB", decimos_mb / 10, decimos_mb % 10)
}

/// Consulta los datos enriquecidos del panel gerencial (conciliación, alertas accionables,
/// clientes con CC abierta y metadata de backup 3-2-1) sobre `DbReader` (`query_only = ON`).
pub async fn consultar_panel_extra(
    db: &Database,
    resumen: &DashboardResumen,
) -> Result<DashboardPanelExtra, DashboardError> {
    let desde_ts = resumen.desde_ts;
    let hasta_ts = resumen.hasta_ts;
    let margen_bruto_centavos = resumen.margen_bruto_centavos;
    let ventas_devengadas_centavos = resumen.ventas_devengadas_centavos;

    db.reader()
        .query(move |conn| {
            Ok(consultar_panel_extra_sync(
                conn,
                desde_ts,
                hasta_ts,
                margen_bruto_centavos,
                ventas_devengadas_centavos,
            ))
        })
        .await
        .map_err(DashboardError::Db)?
}

pub fn consultar_panel_extra_sync(
    conn: &Connection,
    desde_ts: i64,
    hasta_ts: i64,
    margen_bruto_centavos: i64,
    ventas_devengadas_centavos: i64,
) -> Result<DashboardPanelExtra, DashboardError> {
    let conciliacion = consultar_conciliacion_dashboard_sync(conn, desde_ts, hasta_ts)?;

    let clientes_cc_cantidad: i64 = conn
        .query_row(
            "SELECT COUNT(DISTINCT cliente_id)
             FROM cc_boletas
             WHERE estado = 'ABIERTA'",
            [],
            |r| r.get(0),
        )
        .map_err(DbError::from)?;

    let alertas = consultar_alertas_sync(conn)?;

    let alertas_activas_total = alertas
        .stock_negativo
        .len()
        .saturating_add(alertas.stock_bajo.len())
        .saturating_add(alertas.transferencias_pendientes.len())
        .saturating_add(alertas.desvio_margen.len());

    let mut alertas_items = Vec::with_capacity(3);
    for item in &alertas.stock_negativo {
        if alertas_items.len() >= 3 {
            break;
        }
        alertas_items.push(DashboardAlertaAccionable {
            titulo: format!("Stock negativo: {}", item.nombre),
            detalle: format!(
                "Actual {} (mínimo {})",
                formatear_mili_ar(MiliUnidades(item.stock_mili)),
                formatear_mili_ar(MiliUnidades(item.stock_minimo_mili))
            ),
            severidad: "error".to_string(),
            accion_label: "Reponer".to_string(),
            accion_href: "/admin/inventario".to_string(),
        });
    }
    for item in &alertas.stock_bajo {
        if alertas_items.len() >= 3 {
            break;
        }
        alertas_items.push(DashboardAlertaAccionable {
            titulo: format!("Stock bajo: {}", item.nombre),
            detalle: format!(
                "Actual {} / mínimo {}",
                formatear_mili_ar(MiliUnidades(item.stock_mili)),
                formatear_mili_ar(MiliUnidades(item.stock_minimo_mili))
            ),
            severidad: "warning".to_string(),
            accion_label: "Ordenar".to_string(),
            accion_href: "/admin/compras".to_string(),
        });
    }
    for tx in &alertas.transferencias_pendientes {
        if alertas_items.len() >= 3 {
            break;
        }
        alertas_items.push(DashboardAlertaAccionable {
            titulo: format!("Transferencia pendiente #{}", tx.referencia_id),
            detalle: format!(
                "{} · {}",
                tx.origen,
                formatear_centavos_ars(Centavos(tx.monto_centavos))
            ),
            severidad: "warning".to_string(),
            accion_label: "Conciliar".to_string(),
            accion_href: "/admin/alertas".to_string(),
        });
    }
    for item in &alertas.desvio_margen {
        if alertas_items.len() >= 3 {
            break;
        }
        alertas_items.push(DashboardAlertaAccionable {
            titulo: format!("Desvío de margen: {}", item.nombre),
            detalle: format!(
                "Margen real {} bp vs objetivo {} bp",
                item.margen_real_bp, item.ganancia_objetivo_bp
            ),
            severidad: "info".to_string(),
            accion_label: "Conciliar".to_string(),
            accion_href: "/admin/alertas".to_string(),
        });
    }

    let backup_meta: Option<(i64, i64)> = conn
        .query_row(
            "SELECT creado_ts, tamano_bytes
             FROM backup_historial
             ORDER BY creado_ts DESC, id DESC
             LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(DbError::from)?;

    let (backup_fecha_str, backup_tamano_str) = match backup_meta {
        Some((creado_ts, tamano_bytes)) => (
            Some(formatear_ts_utc_corto(creado_ts)),
            Some(formatear_tamano_bytes(tamano_bytes)),
        ),
        None => (None, None),
    };

    Ok(DashboardPanelExtra {
        margen_bp_str: formatear_margen_pct_es(margen_bruto_centavos, ventas_devengadas_centavos),
        clientes_cc_cantidad,
        conciliacion,
        alertas_activas_total,
        alertas_items,
        backup: alertas.ultimo_backup,
        backup_fecha_str,
        backup_tamano_str,
    })
}

/// Consulta el panel de alertas operativas en `< 5 ms` sobre `DbReader`.
pub async fn consultar_alertas(db: &Database) -> Result<AlertasResumen, DashboardError> {
    db.reader()
        .query(|conn| Ok(consultar_alertas_sync(conn)))
        .await
        .map_err(DashboardError::Db)?
}

pub fn consultar_alertas_sync(conn: &Connection) -> Result<AlertasResumen, DashboardError> {
    let inicio = Instant::now();

    let mut stmt_neg = conn
        .prepare_cached(
            "SELECT id, nombre, stock_mili, stock_minimo_mili
             FROM productos
             WHERE stock_mili < 0
             ORDER BY stock_mili ASC, id ASC
             LIMIT 100",
        )
        .map_err(DbError::from)?;
    let stock_negativo = stmt_neg
        .query_map([], |r| {
            Ok(AlertaStockItem {
                producto_id: r.get(0)?,
                nombre: r.get(1)?,
                stock_mili: r.get(2)?,
                stock_minimo_mili: r.get(3)?,
            })
        })
        .map_err(DbError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(DbError::from)?;

    let mut stmt_bajo = conn
        .prepare_cached(
            "SELECT id, nombre, stock_mili, stock_minimo_mili
             FROM productos
             WHERE activo = 1
               AND stock_minimo_mili > 0
               AND stock_mili >= 0
               AND stock_mili <= stock_minimo_mili
             ORDER BY stock_mili ASC, id ASC
             LIMIT 100",
        )
        .map_err(DbError::from)?;
    let stock_bajo = stmt_bajo
        .query_map([], |r| {
            Ok(AlertaStockItem {
                producto_id: r.get(0)?,
                nombre: r.get(1)?,
                stock_mili: r.get(2)?,
                stock_minimo_mili: r.get(3)?,
            })
        })
        .map_err(DbError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(DbError::from)?;

    let mut stmt_rot = conn
        .prepare_cached(
            "SELECT id, nombre, stock_mili, ultima_venta_ts
             FROM productos
             WHERE estado = 'SIN_ROTACION'
             ORDER BY ultima_venta_ts ASC, id ASC
             LIMIT 100",
        )
        .map_err(DbError::from)?;
    let sin_rotacion = stmt_rot
        .query_map([], |r| {
            Ok(AlertaSinRotacionItem {
                producto_id: r.get(0)?,
                nombre: r.get(1)?,
                stock_mili: r.get(2)?,
                ultima_venta_ts: r.get(3)?,
            })
        })
        .map_err(DbError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(DbError::from)?;

    let mut transferencias_pendientes = Vec::new();
    let mut stmt_tx_venta = conn
        .prepare_cached(
            "SELECT vp.venta_id, vp.monto_centavos, vp.referencia_corta, v.creado_ts
             FROM venta_pagos vp
             JOIN ventas v ON v.id = vp.venta_id
             WHERE vp.estado_transferencia = 'PENDIENTE'
             ORDER BY v.creado_ts DESC
             LIMIT 100",
        )
        .map_err(DbError::from)?;
    let tx_ventas = stmt_tx_venta
        .query_map([], |r| {
            Ok(AlertaTransferenciaItem {
                origen: "VENTA".to_string(),
                referencia_id: r.get(0)?,
                monto_centavos: r.get(1)?,
                referencia_corta: r.get(2)?,
                creado_ts: r.get(3)?,
            })
        })
        .map_err(DbError::from)?;
    for row in tx_ventas {
        transferencias_pendientes.push(row.map_err(DbError::from)?);
    }

    let mut stmt_tx_cc = conn
        .prepare_cached(
            "SELECT id, monto_centavos, referencia_corta, creado_ts
             FROM cc_movimientos
             WHERE estado_transferencia = 'PENDIENTE'
             ORDER BY creado_ts DESC
             LIMIT 100",
        )
        .map_err(DbError::from)?;
    let tx_cc = stmt_tx_cc
        .query_map([], |r| {
            Ok(AlertaTransferenciaItem {
                origen: "CUENTA_CORRIENTE".to_string(),
                referencia_id: r.get(0)?,
                monto_centavos: r.get(1)?,
                referencia_corta: r.get(2)?,
                creado_ts: r.get(3)?,
            })
        })
        .map_err(DbError::from)?;
    for row in tx_cc {
        transferencias_pendientes.push(row.map_err(DbError::from)?);
    }

    let desvio_umbral_bp: i64 = conn
        .query_row(
            "SELECT desvio_margen_alerta_bp FROM config_comercio WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(DbError::from)?
        .unwrap_or(500);

    let mut stmt_margen = conn
        .prepare_cached(
            "SELECT id, nombre, costo_neto_centavos, precio_venta_centavos, ganancia_objetivo_bp
             FROM productos
             WHERE activo = 1
               AND costo_neto_centavos > 0
               AND ganancia_objetivo_bp > 0
               AND (precio_venta_centavos - costo_neto_centavos) * 10000
                   <= costo_neto_centavos * (ganancia_objetivo_bp - ?1) + costo_neto_centavos
             LIMIT 100",
        )
        .map_err(DbError::from)?;
    let mut desvio_margen = Vec::new();
    let mut rows_margen = stmt_margen
        .query([desvio_umbral_bp])
        .map_err(DbError::from)?;
    while let Some(row) = rows_margen.next().map_err(DbError::from)? {
        let producto_id: i64 = row.get(0).map_err(DbError::from)?;
        let nombre: String = row.get(1).map_err(DbError::from)?;
        let costo_neto_centavos: i64 = row.get(2).map_err(DbError::from)?;
        let precio_venta_centavos: i64 = row.get(3).map_err(DbError::from)?;
        let ganancia_objetivo_bp: i64 = row.get(4).map_err(DbError::from)?;
        if let Some((margen_real_bp, desvio_bp)) = calcular_desvio_margen_bp(
            costo_neto_centavos,
            precio_venta_centavos,
            ganancia_objetivo_bp,
        ) {
            if desvio_bp >= desvio_umbral_bp {
                desvio_margen.push(AlertaMargenItem {
                    producto_id,
                    nombre,
                    costo_neto_centavos,
                    precio_venta_centavos,
                    ganancia_objetivo_bp,
                    margen_real_bp,
                    desvio_bp,
                });
            }
        }
    }

    let ultimo_backup_row: Option<(String, i64, Option<String>)> = conn
        .query_row(
            "SELECT estado, creado_ts, detalle_error
             FROM backup_historial
             ORDER BY creado_ts DESC, id DESC
             LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(DbError::from)?;

    let ultimo_backup = match ultimo_backup_row {
        Some((estado, creado_ts, detalle_error)) if estado == "FALLIDO" => AlertaBackupEstado {
            severidad: "critica".to_string(),
            estado,
            mensaje: "El último backup 3-2-1 falló la validación de integridad".to_string(),
            creado_ts: Some(creado_ts),
            detalle_error,
        },
        Some((estado, creado_ts, detalle_error)) if estado == "COPIA_EXTERNA_PENDIENTE" => {
            AlertaBackupEstado {
                severidad: "advertencia".to_string(),
                estado,
                mensaje: "Backup local OK; copia externa pendiente de sincronización".to_string(),
                creado_ts: Some(creado_ts),
                detalle_error,
            }
        }
        Some((estado, creado_ts, detalle_error)) => AlertaBackupEstado {
            severidad: "ok".to_string(),
            estado,
            mensaje: "Último backup 3-2-1 validado correctamente".to_string(),
            creado_ts: Some(creado_ts),
            detalle_error,
        },
        None => AlertaBackupEstado {
            severidad: "advertencia".to_string(),
            estado: "SIN_BACKUPS".to_string(),
            mensaje: "Aún no se ejecutó ningún backup 3-2-1".to_string(),
            creado_ts: None,
            detalle_error: None,
        },
    };

    let elapsed = inicio.elapsed();
    Ok(AlertasResumen {
        latencia_ms: elapsed.as_millis() as u64,
        latencia_us: elapsed.as_micros() as u64,
        stock_negativo,
        stock_bajo,
        sin_rotacion,
        transferencias_pendientes,
        desvio_margen,
        ultimo_backup,
    })
}

/// Evalúa transiciones automáticas a `SIN_ROTACION` e `INACTIVO` en `DbWriter`.
pub async fn evaluar_transiciones_estado(
    db: &Database,
    ahora_ts: Option<i64>,
) -> Result<EvaluacionEstadosResumen, DashboardError> {
    let ts_eval = ahora_ts.unwrap_or_else(now_unix_ts);
    db.writer()
        .execute(move |conn| Ok(evaluar_transiciones_estado_sync(conn, ts_eval)))
        .await
        .map_err(DashboardError::Db)?
}

pub fn evaluar_transiciones_estado_sync(
    conn: &Connection,
    ahora_ts: i64,
) -> Result<EvaluacionEstadosResumen, DashboardError> {
    with_savepoint(conn, "sp_evaluar_estados_productos", |conn| {
        let dias_sin_rotacion: i64 = conn
            .query_row(
                "SELECT dias_sin_rotacion FROM config_comercio WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(DbError::from)?
            .unwrap_or(90);

        let corte_ts = ahora_ts.saturating_sub(dias_sin_rotacion.saturating_mul(86_400));

        let pasados_a_inactivo = conn
            .execute(
                "UPDATE productos
                 SET estado = 'INACTIVO', activo = 0
                 WHERE estado IN ('ACTIVO', 'SIN_ROTACION')
                   AND stock_mili <= 0
                   AND COALESCE(ultima_venta_ts, creado_ts) <= ?1
                   AND COALESCE(ultima_compra_ts, creado_ts) <= ?1",
                [corte_ts],
            )
            .map_err(DbError::from)?;

        let pasados_a_sin_rotacion = conn
            .execute(
                "UPDATE productos
                 SET estado = 'SIN_ROTACION'
                 WHERE estado = 'ACTIVO'
                   AND stock_mili > 0
                   AND COALESCE(ultima_venta_ts, creado_ts) <= ?1",
                [corte_ts],
            )
            .map_err(DbError::from)?;

        Ok(EvaluacionEstadosResumen {
            pasados_a_sin_rotacion,
            pasados_a_inactivo,
            dias_sin_rotacion,
            evaluado_ts: ahora_ts,
        })
    })
    .map_err(DashboardError::Db)?
}

/// Reactiva manualmente un producto a estado `ACTIVO` (`activo = 1`).
pub async fn reactivar_producto_manual(
    db: &Database,
    producto_id: i64,
) -> Result<(), DashboardError> {
    db.writer()
        .execute(move |conn| {
            let changed = conn
                .execute(
                    "UPDATE productos SET estado = 'ACTIVO', activo = 1 WHERE id = ?1",
                    [producto_id],
                )
                .map_err(DbError::from)?;
            Ok(if changed == 0 {
                Err(DashboardError::ProductoNoEncontrado(producto_id))
            } else {
                Ok(())
            })
        })
        .await
        .map_err(DashboardError::Db)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::create_user;
    use crate::db::catalogo_repo::buscar_productos_sync;
    use tempfile::TempDir;

    #[tokio::test]
    async fn alertas_respetan_stock_minimo_cero_y_corren_en_menos_de_5_ms() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("dash.db"), 5000).unwrap();
        let now = now_unix_ts();

        db.writer()
            .execute(move |conn| {
                // 500 productos normales + casos de alerta
                for i in 0..500 {
                    conn.execute(
                        "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, costo_neto_centavos, precio_venta_centavos, ganancia_objetivo_bp, activo, estado, creado_ts, ultima_venta_ts)
                         VALUES (?1, ?2, 10000, 1000, 1000, 1500, 3000, 1, 'ACTIVO', ?3, ?3)",
                        params![format!("Prod {i}"), format!("prod {i}"), now],
                    )?;
                }
                // Stock negativo
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, activo, estado, creado_ts)
                     VALUES ('Negativo', 'negativo', -1000, 2000, 1, 'ACTIVO', ?1)",
                    [now],
                )?;
                // Stock bajo
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, activo, estado, creado_ts)
                     VALUES ('Bajo', 'bajo', 1000, 3000, 1, 'ACTIVO', ?1)",
                    [now],
                )?;
                // Stock 0 con mínimo 0 -> no debe alertar stock bajo
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, activo, estado, creado_ts)
                     VALUES ('SinMinimo', 'sinminimo', 0, 0, 1, 'ACTIVO', ?1)",
                    [now],
                )?;
                // Desvío de margen (costo 1000, precio 1100 -> 1000 bp; objetivo 3000 bp -> desvío 2000 bp)
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, stock_minimo_mili, costo_neto_centavos, precio_venta_centavos, ganancia_objetivo_bp, activo, estado, creado_ts)
                     VALUES ('MargenBajo', 'margenbajo', 5000, 0, 1000, 1100, 3000, 1, 'ACTIVO', ?1)",
                    [now],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let alertas = consultar_alertas(&db).await.unwrap();
        assert_eq!(alertas.stock_negativo.len(), 1);
        assert_eq!(alertas.stock_negativo[0].nombre, "Negativo");
        assert_eq!(alertas.stock_bajo.len(), 1);
        assert_eq!(alertas.stock_bajo[0].nombre, "Bajo");
        assert_eq!(alertas.desvio_margen.len(), 1);
        assert_eq!(alertas.desvio_margen[0].nombre, "MargenBajo");
        assert!(
            alertas.latencia_ms < 5,
            "latencia excesiva: {} ms ({} us)",
            alertas.latencia_ms,
            alertas.latencia_us
        );
    }

    #[tokio::test]
    async fn transiciones_de_estado_preservan_fts5_en_sin_rotacion_y_ocultan_inactivo() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("estados.db"), 5000).unwrap();
        let _u = create_user(&db, "admin", "secret", None, Role::Admin)
            .await
            .unwrap();
        let now = now_unix_ts();
        let hace_95_dias = now - 95 * 86_400;

        let (id_rot, id_inact) = db
            .writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, precio_venta_centavos, activo, estado, ultima_venta_ts, creado_ts)
                     VALUES ('Cable HDMI', 'cable hdmi', 4000, 5000, 1, 'ACTIVO', ?1, ?1)",
                    [hace_95_dias],
                )?;
                let id_rot = conn.last_insert_rowid();

                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, precio_venta_centavos, activo, estado, ultima_venta_ts, ultima_compra_ts, creado_ts)
                     VALUES ('Cable VGA', 'cable vga', 0, 3000, 1, 'ACTIVO', ?1, ?1, ?1)",
                    [hace_95_dias],
                )?;
                let id_inact = conn.last_insert_rowid();
                Ok((id_rot, id_inact))
            })
            .await
            .unwrap();

        let eval = evaluar_transiciones_estado(&db, Some(now)).await.unwrap();
        assert_eq!(eval.pasados_a_sin_rotacion, 1);
        assert_eq!(eval.pasados_a_inactivo, 1);

        db.reader()
            .query(move |conn| {
                let st_rot: String = conn.query_row(
                    "SELECT estado FROM productos WHERE id = ?1",
                    [id_rot],
                    |r| r.get(0),
                )?;
                assert_eq!(st_rot, "SIN_ROTACION");

                let (st_inact, act_inact): (String, i64) = conn.query_row(
                    "SELECT estado, activo FROM productos WHERE id = ?1",
                    [id_inact],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                assert_eq!(st_inact, "INACTIVO");
                assert_eq!(act_inact, 0);

                // FTS5 sigue encontrando SIN_ROTACION y excluye INACTIVO con solo_activos=true
                let hits = buscar_productos_sync(conn, "cable", true, 20).unwrap();
                assert_eq!(hits.len(), 1);
                assert_eq!(hits[0].id, id_rot);
                Ok(())
            })
            .await
            .unwrap();

        reactivar_producto_manual(&db, id_inact).await.unwrap();
        let activo_despues: i64 = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT activo FROM productos WHERE id = ?1",
                    [id_inact],
                    |r| r.get(0),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(activo_despues, 1);
    }

    #[tokio::test]
    async fn conciliacion_y_panel_extra_calculan_enteros_sin_float() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("conciliacion.db"), 5000).unwrap();
        let now = now_unix_ts();

        let user_id = create_user(&db, "admin_dash", "secret", None, Role::Admin)
            .await
            .unwrap();

        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                     VALUES (?1, 'ABIERTO', 0, ?2)",
                    params![user_id, now],
                )?;
                let turno_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                     VALUES ('k-dash-1', ?1, ?2, 10000, ?3)",
                    params![turno_id, user_id, now],
                )?;
                let venta_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO venta_pagos (venta_id, medio, monto_centavos)
                     VALUES (?1, 'EFECTIVO', 4000)",
                    [venta_id],
                )?;
                conn.execute(
                    "INSERT INTO venta_pagos (venta_id, medio, monto_centavos)
                     VALUES (?1, 'TARJETA', 2500)",
                    [venta_id],
                )?;
                conn.execute(
                    "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, estado_transferencia)
                     VALUES (?1, 'TRANSFERENCIA', 1500, 'VERIFICADA')",
                    [venta_id],
                )?;
                conn.execute(
                    "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, estado_transferencia)
                     VALUES (?1, 'TRANSFERENCIA', 1000, 'PENDIENTE')",
                    [venta_id],
                )?;
                conn.execute(
                    "INSERT INTO venta_pagos (venta_id, medio, monto_centavos)
                     VALUES (?1, 'CUENTA_CORRIENTE', 1000)",
                    [venta_id],
                )?;
                conn.execute(
                    "INSERT INTO clientes (nombre, creado_ts) VALUES ('Cliente CC', ?1)",
                    [now],
                )?;
                let cliente_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO cc_boletas (cliente_id, venta_id, monto_original_centavos, saldo_pendiente_centavos, estado, creado_ts)
                     VALUES (?1, ?2, 1000, 1000, 'ABIERTA', ?3)",
                    params![cliente_id, venta_id, now],
                )?;
                conn.execute(
                    "INSERT INTO backup_historial (creado_ts, origen, estado, tamano_bytes, integrity_check_ok, foreign_key_check_ok)
                     VALUES (?1, 'MANUAL', 'OK', 2048, 1, 1)",
                    [now],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let resumen = consultar_dashboard(&db, PeriodoDashboard::Hoy, Some(now))
            .await
            .unwrap();
        let extra = consultar_panel_extra(&db, &resumen).await.unwrap();

        assert_eq!(extra.conciliacion.len(), 5);
        assert_eq!(extra.conciliacion[0].medio_label, "Efectivo");
        assert_eq!(extra.conciliacion[0].monto_centavos, 4000);
        assert_eq!(extra.conciliacion[0].operaciones, 1);
        assert_eq!(extra.conciliacion[1].medio_label, "Débito / Tarjeta");
        assert_eq!(extra.conciliacion[1].monto_centavos, 2500);
        assert_eq!(
            extra.conciliacion[2].medio_label,
            "Transferencias verificadas"
        );
        assert_eq!(extra.conciliacion[2].monto_centavos, 1500);
        assert_eq!(
            extra.conciliacion[3].medio_label,
            "Transferencias bancarias"
        );
        assert_eq!(extra.conciliacion[3].monto_centavos, 1000);
        assert_eq!(extra.conciliacion[3].estado_tone, "warning");
        assert_eq!(extra.conciliacion[4].medio_label, "Cuenta Corriente");
        assert_eq!(extra.conciliacion[4].monto_centavos, 1000);
        assert_eq!(extra.clientes_cc_cantidad, 1);
        assert_eq!(extra.backup.estado, "OK");
        assert!(extra.backup_fecha_str.is_some());
        assert_eq!(extra.backup_tamano_str.as_deref(), Some("2,0 KB"));
        assert_eq!(extra.alertas_activas_total, 1);
        assert_eq!(extra.alertas_items[0].accion_label, "Conciliar");
        assert_eq!(extra.alertas_items[0].accion_href, "/admin/alertas");
        assert_eq!(formatear_margen_pct_es(3090, 10_000), "30,9 %");
        assert_eq!(formatear_margen_pct_es(0, 0), "0,0 %");
    }
}
