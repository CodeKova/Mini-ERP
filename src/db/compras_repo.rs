use rusqlite::{params, Connection, OptionalExtension};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::db::caja_repo::with_savepoint;
use crate::db::{Database, DbError};
use crate::domain::compras::{
    calcular_payload_hash_factura, calcular_variacion_costo_bp, resolver_ganancia_efectiva,
    AlertaVariacionCosto, AnulacionFacturaCompraResult, ComprasError, EstadoFacturaCompra,
    FacturaCompraConfirmada, FacturaCompraResumen, ItemFacturaCompraConfirmado,
    NuevaFacturaCompraInput, TipoComprobanteCompra,
};
use crate::domain::money::{
    calcular_precio_cascada_half_up, calcular_subtotal_proveedor_item, sumar_centavos,
    BasisPoints, Centavos, MoneyError,
};

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

struct ItemPreparado {
    producto_id: i64,
    cantidad_bultos: i64,
    unidades_por_bulto: i64,
    unidades_totales: i64,
    delta_stock_mili: i64,
    costo_neto_centavos: i64,
    iva_bp: i64,
    flete_bp: i64,
    ganancia_aplicada_bp: i64,
    ganancia_desde_objetivo: bool,
    precio_final_centavos: i64,
    subtotal_proveedor_centavos: i64,
    costo_previo_centavos: i64,
    precio_previo_centavos: i64,
    ultima_compra_prev_ts: Option<i64>,
    alerta_variacion: Option<AlertaVariacionCosto>,
}

struct FacturaExistenteRow {
    factura_id: i64,
    proveedor_id: i64,
    tipo_str: String,
    nro_comp: String,
    percepciones_centavos: i64,
    total_centavos: i64,
    saldo_pendiente_centavos: i64,
    estado_str: String,
    payload_hash: String,
}

fn reconstruir_factura_idempotente(
    conn: &Connection,
    idempotency_key: String,
    row: FacturaExistenteRow,
) -> Result<FacturaCompraConfirmada, ComprasError> {
    let tipo_comp = TipoComprobanteCompra::parse(&row.tipo_str).ok_or_else(|| {
        ComprasError::DatosInvalidos(format!("tipo_comp inválido: {}", row.tipo_str))
    })?;
    let estado = EstadoFacturaCompra::parse(&row.estado_str).ok_or_else(|| {
        ComprasError::DatosInvalidos(format!("estado inválido: {}", row.estado_str))
    })?;
    let mut stmt = conn
        .prepare(
            "SELECT producto_id, cantidad_bultos, unidades_por_bulto, costo_neto_centavos,
                    iva_bp, flete_bp, ganancia_bp, precio_final_centavos, costo_previo_centavos
             FROM factura_compra_items
             WHERE factura_id = ?1
             ORDER BY id ASC",
        )
        .map_err(DbError::from)?;

    let rows = stmt
        .query_map([row.factura_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
            ))
        })
        .map_err(DbError::from)?;

    let mut items = Vec::new();
    let mut alertas = Vec::new();

    for row in rows {
        let (
            producto_id,
            cantidad_bultos,
            unidades_por_bulto,
            costo_neto_centavos,
            iva_bp,
            flete_bp,
            ganancia_aplicada_bp,
            precio_final_centavos,
            costo_previo_centavos,
        ) = row.map_err(DbError::from)?;

        let unidades_totales = cantidad_bultos
            .checked_mul(unidades_por_bulto)
            .ok_or(MoneyError::Overflow)?;
        let subtotal_proveedor = calcular_subtotal_proveedor_item(
            Centavos(costo_neto_centavos),
            unidades_totales,
            BasisPoints(iva_bp),
        )?;

        if let Some(variacion) = calcular_variacion_costo_bp(
            Centavos(costo_previo_centavos),
            Centavos(costo_neto_centavos),
        ) {
            alertas.push(AlertaVariacionCosto {
                producto_id,
                costo_previo_centavos,
                costo_nuevo_centavos: costo_neto_centavos,
                variacion_bp: variacion.0,
            });
        }

        items.push(ItemFacturaCompraConfirmado {
            producto_id,
            cantidad_bultos,
            unidades_por_bulto,
            unidades_totales,
            costo_neto_centavos,
            iva_bp,
            flete_bp,
            ganancia_aplicada_bp,
            ganancia_desde_objetivo: false,
            precio_final_centavos,
            subtotal_proveedor_centavos: subtotal_proveedor.0,
        });
    }

    Ok(FacturaCompraConfirmada {
        factura_id: row.factura_id,
        idempotency_key,
        proveedor_id: row.proveedor_id,
        tipo_comp,
        nro_comp: row.nro_comp,
        percepciones_centavos: row.percepciones_centavos,
        total_centavos: row.total_centavos,
        saldo_pendiente_centavos: row.saldo_pendiente_centavos,
        estado,
        reused: true,
        items,
        alertas_variacion_costo: alertas,
    })
}

pub async fn registrar_factura_compra(
    db: &Database,
    actor_user_id: i64,
    input: NuevaFacturaCompraInput,
) -> Result<FacturaCompraConfirmada, ComprasError> {
    let idempotency_key = input.idempotency_key.trim().to_string();
    if idempotency_key.is_empty() {
        return Err(ComprasError::IdempotencyKeyVacio);
    }
    let nro_comp = input.nro_comp.trim().to_string();
    if nro_comp.is_empty() {
        return Err(ComprasError::DatosInvalidos(
            "el número de comprobante es obligatorio".to_string(),
        ));
    }
    if input.percepciones_centavos < 0 {
        return Err(ComprasError::DatosInvalidos(
            "percepciones_centavos no puede ser negativo".to_string(),
        ));
    }
    if input.ganancia_encabezado_bp < 0 {
        return Err(ComprasError::DatosInvalidos(
            "ganancia_encabezado_bp no puede ser negativo".to_string(),
        ));
    }
    if input.items.is_empty() {
        return Err(ComprasError::FacturaSinItems);
    }

    let payload_hash = calcular_payload_hash_factura(&input);

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_registrar_factura_compra", |conn| {
                // 1. Verificar idempotencia
                let existing: Option<FacturaExistenteRow> = conn
                    .query_row(
                        "SELECT id, proveedor_id, tipo_comp, nro_comp, percepciones_centavos,
                                total_centavos, saldo_pendiente_centavos, estado, payload_hash
                         FROM facturas_compra
                         WHERE idempotency_key = ?1",
                        [&idempotency_key],
                        |r| {
                            Ok(FacturaExistenteRow {
                                factura_id: r.get(0)?,
                                proveedor_id: r.get(1)?,
                                tipo_str: r.get(2)?,
                                nro_comp: r.get(3)?,
                                percepciones_centavos: r.get(4)?,
                                total_centavos: r.get(5)?,
                                saldo_pendiente_centavos: r.get(6)?,
                                estado_str: r.get(7)?,
                                payload_hash: r.get(8)?,
                            })
                        },
                    )
                    .optional()
                    .map_err(DbError::from)?;

                if let Some(row) = existing {
                    if row.payload_hash != payload_hash {
                        return Err(ComprasError::IdempotencyConflict);
                    }
                    return reconstruir_factura_idempotente(conn, idempotency_key, row);
                }

                // 2. Validar proveedor activo
                let prov_activo: Option<i64> = conn
                    .query_row(
                        "SELECT activo FROM proveedores WHERE id = ?1",
                        [input.proveedor_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(DbError::from)?;
                if prov_activo != Some(1) {
                    return Err(ComprasError::ProveedorNoEncontrado(input.proveedor_id));
                }

                // 3. Unicidad estricta (proveedor_id, tipo_comp, nro_comp) incluso si fue anulada
                let duplicada: bool = conn
                    .query_row(
                        "SELECT EXISTS(
                            SELECT 1 FROM facturas_compra
                            WHERE proveedor_id = ?1 AND tipo_comp = ?2 AND nro_comp = ?3
                         )",
                        params![input.proveedor_id, input.tipo_comp.as_str(), nro_comp],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                if duplicada {
                    return Err(ComprasError::ComprobanteDuplicado);
                }

                // 4. Preparar ítems y totales
                let mut preparados = Vec::with_capacity(input.items.len());
                let mut suma_subtotales = Centavos(0);

                for item in &input.items {
                    if item.cantidad_bultos <= 0 || item.unidades_por_bulto <= 0 {
                        return Err(ComprasError::DatosInvalidos(
                            "cantidad_bultos y unidades_por_bulto deben ser mayores a cero"
                                .to_string(),
                        ));
                    }
                    if item.costo_neto_centavos < 0 || item.iva_bp < 0 || item.flete_bp < 0 {
                        return Err(ComprasError::DatosInvalidos(
                            "costo_neto_centavos, iva_bp y flete_bp no pueden ser negativos"
                                .to_string(),
                        ));
                    }

                    let prod_row: Option<(i64, i64, i64, Option<i64>)> = conn
                        .query_row(
                            "SELECT costo_neto_centavos, precio_venta_centavos, ganancia_objetivo_bp,
                                    ultima_compra_ts
                             FROM productos
                             WHERE id = ?1",
                            [item.producto_id],
                            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                        )
                        .optional()
                        .map_err(DbError::from)?;

                    let (
                        costo_previo_centavos,
                        precio_previo_centavos,
                        ganancia_objetivo_bp,
                        ultima_compra_prev_ts,
                    ) = prod_row.ok_or(ComprasError::ProductoNoEncontrado(item.producto_id))?;

                    let (ganancia_aplicada, ganancia_desde_objetivo) = resolver_ganancia_efectiva(
                        ganancia_objetivo_bp,
                        input.ganancia_encabezado_bp,
                        item.ganancia_override_bp,
                    )?;

                    let precio_final = calcular_precio_cascada_half_up(
                        Centavos(item.costo_neto_centavos),
                        BasisPoints(item.flete_bp),
                        ganancia_aplicada,
                        BasisPoints(item.iva_bp),
                    )?;

                    let unidades_totales = item
                        .cantidad_bultos
                        .checked_mul(item.unidades_por_bulto)
                        .ok_or(MoneyError::Overflow)?;
                    let delta_stock_mili = unidades_totales
                        .checked_mul(1000)
                        .ok_or(MoneyError::Overflow)?;

                    let subtotal_prov = calcular_subtotal_proveedor_item(
                        Centavos(item.costo_neto_centavos),
                        unidades_totales,
                        BasisPoints(item.iva_bp),
                    )?;
                    suma_subtotales = sumar_centavos(suma_subtotales, subtotal_prov)?;

                    let alerta_variacion = calcular_variacion_costo_bp(
                        Centavos(costo_previo_centavos),
                        Centavos(item.costo_neto_centavos),
                    )
                    .map(|var_bp| AlertaVariacionCosto {
                        producto_id: item.producto_id,
                        costo_previo_centavos,
                        costo_nuevo_centavos: item.costo_neto_centavos,
                        variacion_bp: var_bp.0,
                    });

                    preparados.push(ItemPreparado {
                        producto_id: item.producto_id,
                        cantidad_bultos: item.cantidad_bultos,
                        unidades_por_bulto: item.unidades_por_bulto,
                        unidades_totales,
                        delta_stock_mili,
                        costo_neto_centavos: item.costo_neto_centavos,
                        iva_bp: item.iva_bp,
                        flete_bp: item.flete_bp,
                        ganancia_aplicada_bp: ganancia_aplicada.0,
                        ganancia_desde_objetivo,
                        precio_final_centavos: precio_final.0,
                        subtotal_proveedor_centavos: subtotal_prov.0,
                        costo_previo_centavos,
                        precio_previo_centavos,
                        ultima_compra_prev_ts,
                        alerta_variacion,
                    });
                }

                let total_centavos =
                    sumar_centavos(suma_subtotales, Centavos(input.percepciones_centavos))?.0;

                let ts = now_ts();
                conn.execute(
                    "INSERT INTO facturas_compra (
                        idempotency_key, proveedor_id, tipo_comp, nro_comp, percepciones_centavos,
                        total_centavos, saldo_pendiente_centavos, estado, usuario_id, creado_ts, payload_hash
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'ACTIVA', ?8, ?9, ?10)",
                    params![
                        idempotency_key,
                        input.proveedor_id,
                        input.tipo_comp.as_str(),
                        nro_comp,
                        input.percepciones_centavos,
                        total_centavos,
                        total_centavos,
                        actor_user_id,
                        ts,
                        payload_hash
                    ],
                )
                .map_err(DbError::from)?;
                let factura_id = conn.last_insert_rowid();

                let mut items_confirmados = Vec::with_capacity(preparados.len());
                let mut alertas = Vec::new();

                for p in preparados {
                    conn.execute(
                        "INSERT INTO factura_compra_items (
                            factura_id, producto_id, cantidad_bultos, unidades_por_bulto,
                            costo_neto_centavos, iva_bp, flete_bp, ganancia_bp, precio_final_centavos,
                            costo_previo_centavos, precio_previo_centavos, ultima_compra_prev_ts
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                        params![
                            factura_id,
                            p.producto_id,
                            p.cantidad_bultos,
                            p.unidades_por_bulto,
                            p.costo_neto_centavos,
                            p.iva_bp,
                            p.flete_bp,
                            p.ganancia_aplicada_bp,
                            p.precio_final_centavos,
                            p.costo_previo_centavos,
                            p.precio_previo_centavos,
                            p.ultima_compra_prev_ts
                        ],
                    )
                    .map_err(DbError::from)?;

                    conn.execute(
                        "UPDATE productos
                         SET stock_mili = stock_mili + ?1,
                             costo_neto_centavos = ?2,
                             precio_venta_centavos = ?3,
                             ultima_compra_ts = ?4,
                             estado = 'ACTIVO',
                             activo = 1
                         WHERE id = ?5",
                        params![
                            p.delta_stock_mili,
                            p.costo_neto_centavos,
                            p.precio_final_centavos,
                            ts,
                            p.producto_id
                        ],
                    )
                    .map_err(DbError::from)?;

                    conn.execute(
                        "INSERT INTO stock_movimientos (
                            producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts
                         ) VALUES (?1, ?2, 'COMPRA', 'FACTURA_COMPRA', ?3, ?4, ?5)",
                        params![
                            p.producto_id,
                            p.delta_stock_mili,
                            factura_id,
                            actor_user_id,
                            ts
                        ],
                    )
                    .map_err(DbError::from)?;

                    if let Some(a) = p.alerta_variacion {
                        alertas.push(a);
                    }

                    items_confirmados.push(ItemFacturaCompraConfirmado {
                        producto_id: p.producto_id,
                        cantidad_bultos: p.cantidad_bultos,
                        unidades_por_bulto: p.unidades_por_bulto,
                        unidades_totales: p.unidades_totales,
                        costo_neto_centavos: p.costo_neto_centavos,
                        iva_bp: p.iva_bp,
                        flete_bp: p.flete_bp,
                        ganancia_aplicada_bp: p.ganancia_aplicada_bp,
                        ganancia_desde_objetivo: p.ganancia_desde_objetivo,
                        precio_final_centavos: p.precio_final_centavos,
                        subtotal_proveedor_centavos: p.subtotal_proveedor_centavos,
                    });
                }

                Ok(FacturaCompraConfirmada {
                    factura_id,
                    idempotency_key,
                    proveedor_id: input.proveedor_id,
                    tipo_comp: input.tipo_comp,
                    nro_comp,
                    percepciones_centavos: input.percepciones_centavos,
                    total_centavos,
                    saldo_pendiente_centavos: total_centavos,
                    estado: EstadoFacturaCompra::Activa,
                    reused: false,
                    items: items_confirmados,
                    alertas_variacion_costo: alertas,
                })
            })
        })
        .await?
}

pub async fn anular_factura_compra(
    db: &Database,
    factura_id: i64,
    actor_user_id: i64,
    motivo: String,
) -> Result<AnulacionFacturaCompraResult, ComprasError> {
    let motivo_limpio = motivo.trim().to_string();
    let motivo_final = if motivo_limpio.is_empty() {
        "Anulación administrativa".to_string()
    } else {
        motivo_limpio
    };

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_anular_factura_compra", |conn| {
                let factura_row: Option<(String, i64)> = conn
                    .query_row(
                        "SELECT estado, creado_ts FROM facturas_compra WHERE id = ?1",
                        [factura_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let (estado_str, factura_creado_ts) =
                    factura_row.ok_or(ComprasError::FacturaNoEncontrada(factura_id))?;

                if EstadoFacturaCompra::parse(&estado_str) != Some(EstadoFacturaCompra::Activa) {
                    return Err(ComprasError::FacturaYaAnulada(factura_id));
                }

                let pagos_count: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM proveedor_pagos WHERE factura_id = ?1",
                        [factura_id],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                if pagos_count > 0 {
                    return Err(ComprasError::FacturaConPagosImputados(factura_id));
                }

                let mut stmt = conn
                    .prepare(
                        "SELECT producto_id, cantidad_bultos, unidades_por_bulto,
                                costo_previo_centavos, precio_previo_centavos, ultima_compra_prev_ts
                         FROM factura_compra_items
                         WHERE factura_id = ?1
                         ORDER BY id DESC",
                    )
                    .map_err(DbError::from)?;

                let items = stmt
                    .query_map([factura_id], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, i64>(1)?,
                            r.get::<_, i64>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, i64>(4)?,
                            r.get::<_, Option<i64>>(5)?,
                        ))
                    })
                    .map_err(DbError::from)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(DbError::from)?;

                for (producto_id, _, _, _, _, _) in &items {
                    let hay_venta_posterior: bool = conn
                        .query_row(
                            "SELECT EXISTS(
                                SELECT 1
                                FROM venta_items vi
                                JOIN ventas v ON v.id = vi.venta_id
                                WHERE vi.producto_id = ?1 AND v.creado_ts >= ?2
                             )",
                            params![producto_id, factura_creado_ts],
                            |r| r.get(0),
                        )
                        .map_err(DbError::from)?;
                    if hay_venta_posterior {
                        return Err(ComprasError::FacturaConVentasPosteriores(factura_id));
                    }
                }

                let ts = now_ts();
                let items_revertidos = items.len();

                for (
                    producto_id,
                    cantidad_bultos,
                    unidades_por_bulto,
                    costo_previo,
                    precio_previo,
                    ultima_compra_prev_ts,
                ) in items
                {
                    let unidades = cantidad_bultos
                        .checked_mul(unidades_por_bulto)
                        .ok_or(MoneyError::Overflow)?;
                    let delta_negativo_mili = unidades
                        .checked_mul(-1000)
                        .ok_or(MoneyError::Overflow)?;

                    conn.execute(
                        "UPDATE productos
                         SET stock_mili = stock_mili + ?1,
                             costo_neto_centavos = ?2,
                             precio_venta_centavos = ?3,
                             ultima_compra_ts = ?4,
                             estado = 'ACTIVO',
                             activo = 1
                         WHERE id = ?5",
                        params![
                            delta_negativo_mili,
                            costo_previo,
                            precio_previo,
                            ultima_compra_prev_ts,
                            producto_id
                        ],
                    )
                    .map_err(DbError::from)?;

                    conn.execute(
                        "INSERT INTO stock_movimientos (
                            producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts
                         ) VALUES (?1, ?2, 'ANULACION_FACTURA_COMPRA', 'FACTURA_COMPRA', ?3, ?4, ?5)",
                        params![
                            producto_id,
                            delta_negativo_mili,
                            factura_id,
                            actor_user_id,
                            ts
                        ],
                    )
                    .map_err(DbError::from)?;
                }

                conn.execute(
                    "UPDATE facturas_compra
                     SET estado = 'ANULADA',
                         saldo_pendiente_centavos = 0,
                         anulada_ts = ?1,
                         anulada_por_id = ?2,
                         motivo_anulacion = ?3
                     WHERE id = ?4",
                    params![ts, actor_user_id, motivo_final, factura_id],
                )
                .map_err(DbError::from)?;

                Ok(AnulacionFacturaCompraResult {
                    factura_id,
                    estado: EstadoFacturaCompra::Anulada,
                    saldo_pendiente_centavos: 0,
                    anulada_ts: ts,
                    items_revertidos,
                })
            })
        })
        .await?
}

pub async fn listar_facturas_compra(
    db: &Database,
) -> Result<Vec<FacturaCompraResumen>, ComprasError> {
    db.reader()
        .query(|conn| {
            let mut stmt = conn.prepare(
                "SELECT fc.id, fc.proveedor_id, p.razon_social, fc.tipo_comp, fc.nro_comp,
                        fc.total_centavos, fc.saldo_pendiente_centavos, fc.estado, fc.creado_ts
                 FROM facturas_compra fc
                 JOIN proveedores p ON p.id = fc.proveedor_id
                 ORDER BY fc.creado_ts DESC, fc.id DESC
                 LIMIT 100",
            )?;
            let mut rows = stmt.query([])?;
            let mut out = Vec::new();
            while let Some(r) = rows.next()? {
                let tipo_str: String = r.get(3)?;
                let estado_str: String = r.get(7)?;
                let tipo_comp = TipoComprobanteCompra::parse(&tipo_str)
                    .unwrap_or(TipoComprobanteCompra::A);
                let estado = EstadoFacturaCompra::parse(&estado_str)
                    .unwrap_or(EstadoFacturaCompra::Activa);
                out.push(FacturaCompraResumen {
                    id: r.get(0)?,
                    proveedor_id: r.get(1)?,
                    proveedor_razon_social: r.get(2)?,
                    tipo_comp,
                    nro_comp: r.get(4)?,
                    total_centavos: r.get(5)?,
                    saldo_pendiente_centavos: r.get(6)?,
                    estado,
                    creado_ts: r.get(8)?,
                });
            }
            Ok(out)
        })
        .await
        .map_err(ComprasError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::create_user;
    use crate::db::caja_repo::abrir_turno;
    use crate::db::proveedores_repo::{
        actualizar_ganancia_objetivo_producto, crear_proveedor, registrar_pago_proveedor,
    };
    use crate::db::ventas_repo::registrar_venta;
    use crate::domain::compras::{
        ItemFacturaCompraInput, MedioPagoProveedor, NuevoPagoProveedorInput, NuevoProveedorInput,
    };
    use crate::domain::ventas::{ItemVentaInput, MedioPago, NuevaVentaInput, PagoVentaInput};
    use tempfile::TempDir;

    async fn setup_compra_env() -> (TempDir, Database, i64, i64, i64) {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("compras.db"), 5000).unwrap();
        let admin_id = create_user(&db, "admin_c", "secret123", None, Role::Admin)
            .await
            .unwrap();
        let prov = crear_proveedor(
            &db,
            NuevoProveedorInput {
                razon_social: "Proveedor Uno".to_string(),
                cuit: None,
                telefono: None,
            },
        )
        .await
        .unwrap();
        let prod_id = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, costo_neto_centavos, precio_venta_centavos, creado_ts)
                     VALUES ('Pintura', 'pintura', 1000, 8000, 11000, 1000)",
                    [],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .unwrap();
        (dir, db, admin_id, prov.id, prod_id)
    }

    #[tokio::test]
    async fn confirmacion_factura_bultos_percepciones_idempotencia_y_duplicado() {
        let (_dir, db, admin_id, prov_id, prod_id) = setup_compra_env().await;
        actualizar_ganancia_objetivo_producto(&db, prod_id, 3000)
            .await
            .unwrap();

        let input = NuevaFacturaCompraInput {
            idempotency_key: "fac-1".to_string(),
            proveedor_id: prov_id,
            tipo_comp: TipoComprobanteCompra::A,
            nro_comp: "0001-00000123".to_string(),
            ganancia_encabezado_bp: 1500,
            percepciones_centavos: 5000,
            items: vec![ItemFacturaCompraInput {
                producto_id: prod_id,
                cantidad_bultos: 2,
                unidades_por_bulto: 5,
                costo_neto_centavos: 10_000,
                iva_bp: 2100,
                flete_bp: 1000,
                ganancia_override_bp: None,
            }],
        };

        let res = registrar_factura_compra(&db, admin_id, input.clone())
            .await
            .unwrap();
        assert!(!res.reused);
        assert_eq!(res.total_centavos, 126_000);
        assert_eq!(res.saldo_pendiente_centavos, 126_000);
        assert_eq!(res.items[0].precio_final_centavos, 17_300);
        assert!(res.items[0].ganancia_desde_objetivo);

        let (stock, costo, precio, ultima_compra): (i64, i64, i64, Option<i64>) = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT stock_mili, costo_neto_centavos, precio_venta_centavos, ultima_compra_ts
                     FROM productos WHERE id = ?1",
                    [prod_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(stock, 11_000);
        assert_eq!(costo, 10_000);
        assert_eq!(precio, 17_300);
        assert!(ultima_compra.is_some());

        // Reintento idempotente
        let rep = registrar_factura_compra(&db, admin_id, input.clone())
            .await
            .unwrap();
        assert!(rep.reused);
        assert_eq!(rep.factura_id, res.factura_id);

        // Conflicto de idempotencia
        let mut otro = input.clone();
        otro.nro_comp = "0001-00000124".to_string();
        let conflict = registrar_factura_compra(&db, admin_id, otro).await;
        assert!(matches!(conflict, Err(ComprasError::IdempotencyConflict)));

        // Comprobante duplicado con otro idempotency_key
        let mut dup = input;
        dup.idempotency_key = "fac-2".to_string();
        let err_dup = registrar_factura_compra(&db, admin_id, dup).await;
        assert!(matches!(err_dup, Err(ComprasError::ComprobanteDuplicado)));
    }

    #[tokio::test]
    async fn anulacion_integral_restaura_snapshots_y_bloquea_ante_ventas_o_pagos() {
        let (_dir, db, admin_id, prov_id, prod_id) = setup_compra_env().await;

        let f1 = registrar_factura_compra(
            &db,
            admin_id,
            NuevaFacturaCompraInput {
                idempotency_key: "anul-1".to_string(),
                proveedor_id: prov_id,
                tipo_comp: TipoComprobanteCompra::B,
                nro_comp: "0002-00000789".to_string(),
                ganancia_encabezado_bp: 4000,
                percepciones_centavos: 0,
                items: vec![ItemFacturaCompraInput {
                    producto_id: prod_id,
                    cantidad_bultos: 1,
                    unidades_por_bulto: 5,
                    costo_neto_centavos: 10_000,
                    iva_bp: 0,
                    flete_bp: 0,
                    ganancia_override_bp: None,
                }],
            },
        )
        .await
        .unwrap();

        let anul = anular_factura_compra(&db, f1.factura_id, admin_id, "Error carga".to_string())
            .await
            .unwrap();
        assert_eq!(anul.estado, EstadoFacturaCompra::Anulada);
        assert_eq!(anul.saldo_pendiente_centavos, 0);

        let (stock, costo, precio, ultima): (i64, i64, i64, Option<i64>) = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT stock_mili, costo_neto_centavos, precio_venta_centavos, ultima_compra_ts
                     FROM productos WHERE id = ?1",
                    [prod_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(stock, 1000);
        assert_eq!(costo, 8000);
        assert_eq!(precio, 11_000);
        assert!(ultima.is_none());

        // No permite recargar el mismo número de comprobante anulado
        let recarga = registrar_factura_compra(
            &db,
            admin_id,
            NuevaFacturaCompraInput {
                idempotency_key: "anul-recarga".to_string(),
                proveedor_id: prov_id,
                tipo_comp: TipoComprobanteCompra::B,
                nro_comp: "0002-00000789".to_string(),
                ganancia_encabezado_bp: 4000,
                percepciones_centavos: 0,
                items: vec![ItemFacturaCompraInput {
                    producto_id: prod_id,
                    cantidad_bultos: 1,
                    unidades_por_bulto: 1,
                    costo_neto_centavos: 10_000,
                    iva_bp: 0,
                    flete_bp: 0,
                    ganancia_override_bp: None,
                }],
            },
        )
        .await;
        assert!(matches!(recarga, Err(ComprasError::ComprobanteDuplicado)));

        // Factura con pago imputado no puede anularse
        let f2 = registrar_factura_compra(
            &db,
            admin_id,
            NuevaFacturaCompraInput {
                idempotency_key: "anul-pago".to_string(),
                proveedor_id: prov_id,
                tipo_comp: TipoComprobanteCompra::A,
                nro_comp: "0001-00000900".to_string(),
                ganancia_encabezado_bp: 2000,
                percepciones_centavos: 0,
                items: vec![ItemFacturaCompraInput {
                    producto_id: prod_id,
                    cantidad_bultos: 1,
                    unidades_por_bulto: 2,
                    costo_neto_centavos: 10_000,
                    iva_bp: 0,
                    flete_bp: 0,
                    ganancia_override_bp: None,
                }],
            },
        )
        .await
        .unwrap();

        registrar_pago_proveedor(
            &db,
            admin_id,
            NuevoPagoProveedorInput {
                idempotency_key: "pago-bloqueo".to_string(),
                factura_id: f2.factura_id,
                monto_centavos: 5_000,
                medio: MedioPagoProveedor::Transferencia,
                descontar_de_caja: false,
            },
        )
        .await
        .unwrap();

        let err_pago = anular_factura_compra(&db, f2.factura_id, admin_id, "Intento".to_string())
            .await;
        assert!(matches!(
            err_pago,
            Err(ComprasError::FacturaConPagosImputados(_))
        ));

        // Factura con venta posterior no puede anularse
        let f3 = registrar_factura_compra(
            &db,
            admin_id,
            NuevaFacturaCompraInput {
                idempotency_key: "anul-venta".to_string(),
                proveedor_id: prov_id,
                tipo_comp: TipoComprobanteCompra::A,
                nro_comp: "0001-00000901".to_string(),
                ganancia_encabezado_bp: 2000,
                percepciones_centavos: 0,
                items: vec![ItemFacturaCompraInput {
                    producto_id: prod_id,
                    cantidad_bultos: 1,
                    unidades_por_bulto: 2,
                    costo_neto_centavos: 10_000,
                    iva_bp: 0,
                    flete_bp: 0,
                    ganancia_override_bp: None,
                }],
            },
        )
        .await
        .unwrap();

        abrir_turno(&db, admin_id, 0).await.unwrap();
        registrar_venta(
            &db,
            admin_id,
            Role::Admin,
            NuevaVentaInput {
                idempotency_key: "venta-post".to_string(),
                cliente_id: None,
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: prod_id,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                }],
                pagos: vec![PagoVentaInput {
                    medio: MedioPago::Efectivo,
                    medio_pago_id: None,
                    monto_centavos: 12_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                }],
                supervisor_auth: None,
            },
        )
        .await
        .unwrap();

        let err_venta = anular_factura_compra(&db, f3.factura_id, admin_id, "Intento".to_string())
            .await;
        assert!(matches!(
            err_venta,
            Err(ComprasError::FacturaConVentasPosteriores(_))
        ));
    }
}
