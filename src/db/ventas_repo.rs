use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::auth::rbac::Role;
use crate::db::caja_repo::with_savepoint;
use crate::db::medios_pago_repo::obtener_medio_por_id;
use crate::db::{Database, DbError};
use crate::domain::medios_pago::TipoBaseMedioPago;
use crate::domain::money::{
    aplicar_descuento_bp, calcular_ajuste_medio_pago, calcular_importe_neto, calcular_recargo_bp,
    sumar_centavos, BasisPoints, Centavos, MiliUnidades,
};
use crate::domain::ventas::{
    calcular_payload_hash, evaluar_alerta_stock, AlertaStock, EstadoTransferencia, MedioPago,
    NuevaVentaInput, PagoVentaInput, SupervisorAuthInput, TransferenciaConciliada, VentaConfirmada,
    VentaError, LEYENDA_DOCUMENTO_INTERNO,
};

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

struct ConfigComercioRow {
    razon_social: String,
    nombre_fantasia: String,
    cuit: Option<String>,
    direccion: Option<String>,
    telefono: Option<String>,
    leyenda_comprobante: String,
    tope_caja_bp: i64,
    tope_admin_bp: i64,
}

impl ConfigComercioRow {
    fn tope_para_rol(&self, role: Role) -> i64 {
        match role {
            Role::Caja => self.tope_caja_bp,
            Role::Admin => self.tope_admin_bp,
        }
    }

    fn snapshot_json(&self) -> String {
        json!({
            "razon_social": self.razon_social,
            "nombre_fantasia": self.nombre_fantasia,
            "cuit": self.cuit,
            "direccion": self.direccion,
            "telefono": self.telefono,
            "leyenda_comprobante": self.leyenda_comprobante,
        })
        .to_string()
    }
}

struct ItemPreparado {
    producto_id: i64,
    nombre: String,
    cantidad_mili: i64,
    precio_unitario_centavos: i64,
    costo_unitario_centavos: i64,
    descuento_bp: i64,
    subtotal_centavos: i64,
    stock_minimo_mili: i64,
}

struct PagoPreparado {
    medio: MedioPago,
    medio_pago_id: Option<i64>,
    monto_centavos: i64,
    cuotas: Option<i64>,
    tasa_bp: Option<i64>,
    recargo_bp: i64,
    costo_fijo_centavos: i64,
    recargo_centavos: i64,
    cuenta_destino_id: Option<i64>,
    estado_transferencia: Option<EstadoTransferencia>,
    referencia_corta: Option<String>,
}

fn cargar_config_comercio(conn: &Connection) -> Result<ConfigComercioRow, DbError> {
    conn.query_row(
        "SELECT razon_social, nombre_fantasia, cuit, direccion, telefono, leyenda_comprobante,
                tope_descuento_caja_bp, tope_descuento_admin_bp
         FROM config_comercio
         WHERE id = 1",
        [],
        |r| {
            Ok(ConfigComercioRow {
                razon_social: r.get(0)?,
                nombre_fantasia: r.get(1)?,
                cuit: r.get(2)?,
                direccion: r.get(3)?,
                telefono: r.get(4)?,
                leyenda_comprobante: r.get(5)?,
                tope_caja_bp: r.get(6)?,
                tope_admin_bp: r.get(7)?,
            })
        },
    )
    .map_err(DbError::from)
}

pub(crate) fn buscar_venta_idempotente(
    conn: &Connection,
    idempotency_key: &str,
    payload_hash: &str,
) -> Result<Option<VentaConfirmada>, VentaError> {
    #[allow(clippy::type_complexity)]
    let existing: Option<(i64, i64, i64, i64, i64, i64, Option<i64>, String)> = conn
        .query_row(
            "SELECT id, turno_id, subtotal_neto_centavos, recargo_total_centavos, total_centavos, descuento_total_bp, autorizado_por_id, payload_hash
             FROM ventas
             WHERE idempotency_key = ?1",
            [idempotency_key],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )
        .optional()
        .map_err(DbError::from)?;

    let Some((
        venta_id,
        turno_id,
        subtotal_neto_centavos,
        recargo_total_centavos,
        total_centavos,
        descuento_total_bp,
        autorizado_por_id,
        stored_hash,
    )) = existing
    else {
        return Ok(None);
    };

    if stored_hash != payload_hash {
        return Err(VentaError::IdempotencyConflict);
    }

    let boleta_cc_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM cc_boletas WHERE venta_id = ?1 LIMIT 1",
            [venta_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(DbError::from)?;

    let (comprobante_id, leyenda): (i64, String) = if let Some(bid) = boleta_cc_id {
        conn.query_row(
            "SELECT id, leyenda FROM comprobantes WHERE tipo = 'VENTA_CC_BOLETA' AND referencia_id = ?1 LIMIT 1",
            [bid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(DbError::from)?
        .unwrap_or((0, LEYENDA_DOCUMENTO_INTERNO.to_string()))
    } else {
        conn.query_row(
            "SELECT id, leyenda FROM comprobantes WHERE tipo = 'VENTA_CAJA' AND referencia_id = ?1 LIMIT 1",
            [venta_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(DbError::from)?
        .unwrap_or((0, LEYENDA_DOCUMENTO_INTERNO.to_string()))
    };

    Ok(Some(VentaConfirmada {
        venta_id,
        idempotency_key: idempotency_key.to_string(),
        turno_id,
        subtotal_neto_centavos,
        recargo_total_centavos,
        total_centavos,
        descuento_total_bp,
        autorizado_por_id,
        comprobante_id,
        boleta_cc_id,
        leyenda_comprobante: leyenda,
        alertas_stock: Vec::new(),
        reused: true,
    }))
}

pub(crate) struct ItemCobroInput {
    pub producto_id: i64,
    pub cantidad_mili: i64,
    pub descuento_bp: i64,
    pub precio_unitario_congelado: Option<i64>,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn ejecutar_venta_en_conn(
    conn: &Connection,
    usuario_id: i64,
    actor_role: Role,
    key: &str,
    payload_hash: &str,
    pedido_id: Option<i64>,
    cliente_id: Option<i64>,
    items: &[ItemCobroInput],
    descuento_total_bp: i64,
    pagos: &[PagoVentaInput],
    supervisor_auth: Option<&SupervisorAuthInput>,
    credito_cambio_centavos: i64,
    ts: i64,
) -> Result<VentaConfirmada, VentaError> {
    if let Some(reused) = buscar_venta_idempotente(conn, key, payload_hash)? {
        return Ok(reused);
    }

    if items.is_empty() || (credito_cambio_centavos == 0 && pagos.is_empty()) {
        return Err(VentaError::VentaVacia);
    }

    let turno_id: i64 = conn
        .query_row(
            "SELECT id FROM caja_turnos WHERE usuario_id = ?1 AND estado = 'ABIERTO'",
            [usuario_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(DbError::from)?
        .ok_or(VentaError::SinTurnoAbierto)?;

    let config = cargar_config_comercio(conn)?;

    let mut items_prep = Vec::with_capacity(items.len());
    let mut total_items_neto = Centavos(0);
    let mut max_descuento_bp = descuento_total_bp;

    for item in items {
        if item.cantidad_mili <= 0 {
            return Err(VentaError::CantidadInvalida {
                producto_id: item.producto_id,
                motivo: "la cantidad debe ser mayor a cero".to_string(),
            });
        }

        let row: Option<(String, i64, i64, i64, i64, i64)> = conn
            .query_row(
                "SELECT nombre, permite_fraccion, precio_venta_centavos, costo_neto_centavos,
                        stock_minimo_mili, activo
                 FROM productos WHERE id = ?1",
                [item.producto_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .optional()
            .map_err(DbError::from)?;

        let (nombre, permite_fraccion, precio_catalogo, costo_unit, stock_min, activo) =
            row.ok_or(VentaError::ProductoInvalido(item.producto_id))?;

        if activo == 0 {
            return Err(VentaError::ProductoInvalido(item.producto_id));
        }

        if permite_fraccion == 0 && item.cantidad_mili % 1000 != 0 {
            return Err(VentaError::CantidadInvalida {
                producto_id: item.producto_id,
                motivo: "el producto no permite fraccionamiento".to_string(),
            });
        }

        let precio_unit = item.precio_unitario_congelado.unwrap_or(precio_catalogo);
        if precio_unit <= 0 {
            return Err(VentaError::ProductoSinPrecio(item.producto_id));
        }
        let bruto =
            calcular_importe_neto(MiliUnidades(item.cantidad_mili), Centavos(precio_unit))?;
        let subtotal = aplicar_descuento_bp(bruto, BasisPoints(item.descuento_bp))?;
        total_items_neto = sumar_centavos(total_items_neto, subtotal)?;

        let d_item = item.descuento_bp as i128;
        let d_total = descuento_total_bp as i128;
        let effective_bp = (d_item + d_total - (d_item * d_total) / 10_000) as i64;
        if effective_bp > max_descuento_bp {
            max_descuento_bp = effective_bp;
        }

        items_prep.push(ItemPreparado {
            producto_id: item.producto_id,
            nombre,
            cantidad_mili: item.cantidad_mili,
            precio_unitario_centavos: precio_unit,
            costo_unitario_centavos: costo_unit,
            descuento_bp: item.descuento_bp,
            subtotal_centavos: subtotal.0,
            stock_minimo_mili: stock_min,
        });
    }

    let total_neto = aplicar_descuento_bp(total_items_neto, BasisPoints(descuento_total_bp))?;
    if total_neto.0 <= 0 {
        return Err(VentaError::TotalVentaInvalido);
    }

    let tope_rol_bp = config.tope_para_rol(actor_role);
    let mut autorizado_por_id: Option<i64> = if max_descuento_bp > tope_rol_bp {
        match supervisor_auth {
            Some(sup) => Some(crate::auth::supervisor::verificar_pin_supervisor_conn(
                conn,
                &sup.username,
                &sup.pin,
            )?),
            None => {
                return Err(VentaError::AutorizacionSupervisorRequerida {
                    tope_bp: tope_rol_bp,
                });
            }
        }
    } else {
        None
    };

    let mut pagos_prep = Vec::with_capacity(pagos.len());
    let mut sum_pagos_base = Centavos(0);
    let mut total_recargos = Centavos(0);
    let mut total_cc_centavos: i64 = 0;

    for pago in pagos {
        if pago.monto_centavos <= 0 {
            return Err(VentaError::PagoInvalido(
                "el monto de cada pago debe ser mayor a cero".to_string(),
            ));
        }

        if let Some(mp_id) = pago.medio_pago_id {
            let mp = obtener_medio_por_id(conn, mp_id)
                .map_err(|e| VentaError::PagoInvalido(e.to_string()))?
                .ok_or(VentaError::MedioPagoInvalido(mp_id))?;
            if !mp.activo {
                return Err(VentaError::MedioPagoInvalido(mp_id));
            }

            let compatible = matches!(
                (mp.tipo_base, pago.medio),
                (TipoBaseMedioPago::Efectivo, MedioPago::Efectivo)
                    | (TipoBaseMedioPago::Tarjeta, MedioPago::Tarjeta)
                    | (TipoBaseMedioPago::Transferencia, MedioPago::Transferencia)
                    | (TipoBaseMedioPago::CuentaCorriente, MedioPago::CuentaCorriente)
            );
            if !compatible {
                return Err(VentaError::PagoInvalido(format!(
                    "el medio de pago '{}' ({}) no coincide con '{}'",
                    mp.codigo,
                    mp.tipo_base.as_str(),
                    pago.medio.as_str()
                )));
            }

            if mp.requiere_cliente {
                let cid = cliente_id.ok_or(VentaError::ClienteRequeridoParaCuentaCorriente)?;
                let cli_activo: Option<i64> = conn
                    .query_row("SELECT activo FROM clientes WHERE id = ?1", [cid], |r| r.get(0))
                    .optional()
                    .map_err(DbError::from)?;
                if cli_activo != Some(1) {
                    return Err(VentaError::ClienteInvalido(cid));
                }
            }

            let cuenta_destino_id = if mp.requiere_cuenta_transferencia {
                let cuenta_id = pago.cuenta_destino_id.ok_or_else(|| {
                    VentaError::PagoInvalido(
                        "cuenta_destino_id obligatorio para transferencia".to_string(),
                    )
                })?;
                let activa: Option<i64> = conn
                    .query_row(
                        "SELECT activa FROM cuentas_transferencia WHERE id = ?1",
                        [cuenta_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(DbError::from)?;
                if activa != Some(1) {
                    return Err(VentaError::CuentaTransferenciaInvalida(cuenta_id));
                }
                Some(cuenta_id)
            } else {
                pago.cuenta_destino_id
            };

            let cuotas = pago.cuotas.or(mp.cuotas);
            if let Some(c) = cuotas {
                if c < 1 {
                    return Err(VentaError::PagoInvalido(
                        "la cantidad de cuotas debe ser >= 1".to_string(),
                    ));
                }
            }

            let recargo = calcular_ajuste_medio_pago(
                Centavos(pago.monto_centavos),
                BasisPoints(mp.recargo_bp),
                Centavos(mp.costo_fijo_centavos),
            )?;
            let monto_final_pago = sumar_centavos(Centavos(pago.monto_centavos), recargo)?;
            if monto_final_pago.0 <= 0 {
                return Err(VentaError::PagoInvalido(
                    "el monto final del pago debe ser mayor a cero".to_string(),
                ));
            }

            total_recargos = sumar_centavos(total_recargos, recargo)?;
            sum_pagos_base = sumar_centavos(sum_pagos_base, Centavos(pago.monto_centavos))?;

            if mp.tipo_base == TipoBaseMedioPago::CuentaCorriente {
                total_cc_centavos = total_cc_centavos
                    .checked_add(monto_final_pago.0)
                    .ok_or_else(|| VentaError::PagoInvalido("overflow en monto CC".to_string()))?;
            }

            let estado_transferencia = if mp.tipo_base == TipoBaseMedioPago::Transferencia {
                Some(
                    pago.estado_transferencia
                        .unwrap_or(EstadoTransferencia::Pendiente),
                )
            } else {
                None
            };

            pagos_prep.push(PagoPreparado {
                medio: pago.medio,
                medio_pago_id: Some(mp.id),
                monto_centavos: monto_final_pago.0,
                cuotas,
                tasa_bp: Some(mp.recargo_bp),
                recargo_bp: mp.recargo_bp,
                costo_fijo_centavos: mp.costo_fijo_centavos,
                recargo_centavos: recargo.0,
                cuenta_destino_id,
                estado_transferencia,
                referencia_corta: pago.referencia_corta.clone(),
            });
            continue;
        }

        match pago.medio {
            MedioPago::CuentaCorriente => {
                sum_pagos_base = sumar_centavos(sum_pagos_base, Centavos(pago.monto_centavos))?;
                total_cc_centavos = total_cc_centavos
                    .checked_add(pago.monto_centavos)
                    .ok_or_else(|| VentaError::PagoInvalido("overflow en monto CC".to_string()))?;
                pagos_prep.push(PagoPreparado {
                    medio: MedioPago::CuentaCorriente,
                    medio_pago_id: None,
                    monto_centavos: pago.monto_centavos,
                    cuotas: None,
                    tasa_bp: None,
                    recargo_bp: 0,
                    costo_fijo_centavos: 0,
                    recargo_centavos: 0,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: pago.referencia_corta.clone(),
                });
            }
            MedioPago::Efectivo => {
                sum_pagos_base = sumar_centavos(sum_pagos_base, Centavos(pago.monto_centavos))?;
                pagos_prep.push(PagoPreparado {
                    medio: MedioPago::Efectivo,
                    medio_pago_id: None,
                    monto_centavos: pago.monto_centavos,
                    cuotas: None,
                    tasa_bp: None,
                    recargo_bp: 0,
                    costo_fijo_centavos: 0,
                    recargo_centavos: 0,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: pago.referencia_corta.clone(),
                });
            }
            MedioPago::Tarjeta => {
                let cuotas = pago.cuotas.unwrap_or(1);
                if cuotas < 1 {
                    return Err(VentaError::PagoInvalido(
                        "la cantidad de cuotas debe ser >= 1".to_string(),
                    ));
                }
                let tarjeta = pago
                    .nombre_tarjeta
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| {
                        VentaError::PagoInvalido(
                            "nombre_tarjeta obligatorio para pagos con tarjeta".to_string(),
                        )
                    })?;

                let tasa_row: Option<Option<i64>> = conn
                    .query_row(
                        "SELECT tasa_bp FROM tarjetas_tasas WHERE lower(nombre_tarjeta) = lower(?1) AND cuotas = ?2",
                        params![tarjeta, cuotas],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let tasa_bp = match tasa_row {
                    Some(Some(bp)) => bp,
                    Some(None) => {
                        return Err(VentaError::CuotasNoOfrecidas {
                            tarjeta: tarjeta.to_string(),
                            cuotas,
                        });
                    }
                    None if cuotas == 1 => 0,
                    None => {
                        return Err(VentaError::CuotasNoOfrecidas {
                            tarjeta: tarjeta.to_string(),
                            cuotas,
                        });
                    }
                };

                let recargo =
                    calcular_recargo_bp(Centavos(pago.monto_centavos), BasisPoints(tasa_bp))?;
                let monto_con_recargo = sumar_centavos(Centavos(pago.monto_centavos), recargo)?;
                total_recargos = sumar_centavos(total_recargos, recargo)?;
                sum_pagos_base = sumar_centavos(sum_pagos_base, Centavos(pago.monto_centavos))?;

                pagos_prep.push(PagoPreparado {
                    medio: MedioPago::Tarjeta,
                    medio_pago_id: None,
                    monto_centavos: monto_con_recargo.0,
                    cuotas: Some(cuotas),
                    tasa_bp: Some(tasa_bp),
                    recargo_bp: tasa_bp,
                    costo_fijo_centavos: 0,
                    recargo_centavos: recargo.0,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: pago.referencia_corta.clone(),
                });
            }
            MedioPago::Transferencia => {
                let cuenta_id = pago.cuenta_destino_id.ok_or_else(|| {
                    VentaError::PagoInvalido(
                        "cuenta_destino_id obligatorio para transferencia".to_string(),
                    )
                })?;

                let activa: Option<i64> = conn
                    .query_row(
                        "SELECT activa FROM cuentas_transferencia WHERE id = ?1",
                        [cuenta_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                if activa != Some(1) {
                    return Err(VentaError::CuentaTransferenciaInvalida(cuenta_id));
                }

                let estado_tx = pago
                    .estado_transferencia
                    .unwrap_or(EstadoTransferencia::Pendiente);

                sum_pagos_base = sumar_centavos(sum_pagos_base, Centavos(pago.monto_centavos))?;

                pagos_prep.push(PagoPreparado {
                    medio: MedioPago::Transferencia,
                    medio_pago_id: None,
                    monto_centavos: pago.monto_centavos,
                    cuotas: None,
                    tasa_bp: None,
                    recargo_bp: 0,
                    costo_fijo_centavos: 0,
                    recargo_centavos: 0,
                    cuenta_destino_id: Some(cuenta_id),
                    estado_transferencia: Some(estado_tx),
                    referencia_corta: pago.referencia_corta.clone(),
                });
            }
        }
    }

    let monto_a_cobrar = if credito_cambio_centavos > 0 {
        (total_neto.0 - credito_cambio_centavos).max(0)
    } else {
        total_neto.0
    };

    if sum_pagos_base.0 != monto_a_cobrar {
        return Err(VentaError::TotalPagosNoCoincide {
            pagos: sum_pagos_base.0,
            total_neto: monto_a_cobrar,
        });
    }

    if total_cc_centavos > 0 {
        let cid = cliente_id.ok_or(VentaError::ClienteRequeridoParaCuentaCorriente)?;
        let cli_row: Option<(i64, i64)> = conn
            .query_row(
                "SELECT activo, limite_credito_centavos FROM clientes WHERE id = ?1",
                [cid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(DbError::from)?;
        let (activo, limite_credito_centavos) = cli_row.ok_or(VentaError::ClienteInvalido(cid))?;
        if activo != 1 {
            return Err(VentaError::ClienteInvalido(cid));
        }

        if limite_credito_centavos > 0 {
            let deuda_abierta: i64 = conn
                .query_row(
                    "SELECT COALESCE(SUM(saldo_pendiente_centavos), 0)
                     FROM cc_boletas
                     WHERE cliente_id = ?1 AND estado = 'ABIERTA'",
                    [cid],
                    |r| r.get(0),
                )
                .map_err(DbError::from)?;
            if deuda_abierta + total_cc_centavos > limite_credito_centavos
                && autorizado_por_id.is_none()
            {
                if let Some(sup) = supervisor_auth {
                    autorizado_por_id = Some(
                        crate::auth::supervisor::verificar_pin_supervisor_conn(
                            conn,
                            &sup.username,
                            &sup.pin,
                        )?,
                    );
                } else {
                    return Err(VentaError::LimiteCreditoExcedido {
                        disponible_centavos: (limite_credito_centavos - deuda_abierta).max(0),
                        solicitado_centavos: total_cc_centavos,
                    });
                }
            }
        }
    }

    let total_final = sumar_centavos(Centavos(monto_a_cobrar), total_recargos)?.0;

    conn.execute(
        "INSERT INTO ventas (
            idempotency_key, turno_id, usuario_id, cliente_id, pedido_id,
            subtotal_neto_centavos, recargo_total_centavos, total_centavos,
            descuento_total_bp, autorizado_por_id, payload_hash, creado_ts
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            key,
            turno_id,
            usuario_id,
            cliente_id,
            pedido_id,
            monto_a_cobrar,
            total_recargos.0,
            total_final,
            descuento_total_bp,
            autorizado_por_id,
            payload_hash,
            ts
        ],
    )
    .map_err(DbError::from)?;

    let venta_id = conn.last_insert_rowid();
    let mut alertas_stock: Vec<AlertaStock> = Vec::new();

    for item in items_prep {
        conn.execute(
            "INSERT INTO venta_items (venta_id, producto_id, cantidad_mili, precio_unitario_centavos, costo_unitario_snapshot_centavos, descuento_bp, subtotal_centavos)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                venta_id,
                item.producto_id,
                item.cantidad_mili,
                item.precio_unitario_centavos,
                item.costo_unitario_centavos,
                item.descuento_bp,
                item.subtotal_centavos
            ],
        )
        .map_err(DbError::from)?;

        let nuevo_stock: i64 = conn
            .query_row(
                "UPDATE productos
                 SET stock_mili = stock_mili - ?1,
                     ultima_venta_ts = ?2,
                     estado = CASE WHEN estado = 'SIN_ROTACION' THEN 'ACTIVO' ELSE estado END
                 WHERE id = ?3
                 RETURNING stock_mili",
                params![item.cantidad_mili, ts, item.producto_id],
                |r| r.get(0),
            )
            .map_err(DbError::from)?;

        conn.execute(
            "INSERT INTO stock_movimientos (producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts)
             VALUES (?1, ?2, 'VENTA', 'VENTA', ?3, ?4, ?5)",
            params![item.producto_id, -item.cantidad_mili, venta_id, usuario_id, ts],
        )
        .map_err(DbError::from)?;

        if let Some(alerta) = evaluar_alerta_stock(
            item.producto_id,
            item.nombre,
            nuevo_stock,
            item.stock_minimo_mili,
        ) {
            if let Some(pos) = alertas_stock
                .iter()
                .position(|a| a.producto_id == alerta.producto_id)
            {
                alertas_stock[pos] = alerta;
            } else {
                alertas_stock.push(alerta);
            }
        }
    }

    for pago in pagos_prep {
        conn.execute(
            "INSERT INTO venta_pagos (
                venta_id, medio, medio_pago_id, monto_centavos, cuotas, tasa_bp,
                recargo_bp, costo_fijo_centavos, recargo_centavos,
                cuenta_destino_id, estado_transferencia, referencia_corta
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                venta_id,
                pago.medio.as_str(),
                pago.medio_pago_id,
                pago.monto_centavos,
                pago.cuotas,
                pago.tasa_bp,
                pago.recargo_bp,
                pago.costo_fijo_centavos,
                pago.recargo_centavos,
                pago.cuenta_destino_id,
                pago.estado_transferencia.map(|e| e.as_str()),
                pago.referencia_corta
            ],
        )
        .map_err(DbError::from)?;
    }

    let snapshot = config.snapshot_json();
    let leyenda = if config.leyenda_comprobante.trim().is_empty() {
        LEYENDA_DOCUMENTO_INTERNO.to_string()
    } else {
        config.leyenda_comprobante
    };

    let boleta_cc_id = if total_cc_centavos > 0 {
        let cid = cliente_id.ok_or(VentaError::ClienteRequeridoParaCuentaCorriente)?;
        conn.execute(
            "INSERT INTO cc_boletas (cliente_id, venta_id, monto_original_centavos, saldo_pendiente_centavos, estado, creado_ts)
             VALUES (?1, ?2, ?3, ?3, 'ABIERTA', ?4)",
            params![cid, venta_id, total_cc_centavos, ts],
        )
        .map_err(DbError::from)?;
        Some(conn.last_insert_rowid())
    } else {
        None
    };

    let (comp_tipo, comp_ref) = if let Some(bid) = boleta_cc_id {
        ("VENTA_CC_BOLETA", bid)
    } else {
        ("VENTA_CAJA", venta_id)
    };

    conn.execute(
        "INSERT INTO comprobantes (tipo, referencia_id, estado, snapshot_comercio_json, leyenda, creado_ts)
         VALUES (?1, ?2, 'EMITIDO', ?3, ?4, ?5)",
        params![comp_tipo, comp_ref, snapshot, leyenda, ts],
    )
    .map_err(DbError::from)?;
    let comprobante_id = conn.last_insert_rowid();

    Ok(VentaConfirmada {
        venta_id,
        idempotency_key: key.to_string(),
        turno_id,
        subtotal_neto_centavos: monto_a_cobrar,
        recargo_total_centavos: total_recargos.0,
        total_centavos: total_final,
        descuento_total_bp,
        autorizado_por_id,
        comprobante_id,
        boleta_cc_id,
        leyenda_comprobante: leyenda,
        alertas_stock,
        reused: false,
    })
}

pub async fn registrar_venta(
    db: &Database,
    usuario_id: i64,
    actor_role: Role,
    input: NuevaVentaInput,
) -> Result<VentaConfirmada, VentaError> {
    let key = input.idempotency_key.trim().to_string();
    if key.is_empty() {
        return Err(VentaError::IdempotencyKeyVacio);
    }
    if input.items.is_empty() || input.pagos.is_empty() {
        return Err(VentaError::VentaVacia);
    }

    let payload_hash = calcular_payload_hash(&input);
    let items_cobro: Vec<ItemCobroInput> = input
        .items
        .iter()
        .map(|i| ItemCobroInput {
            producto_id: i.producto_id,
            cantidad_mili: i.cantidad_mili,
            descuento_bp: i.descuento_bp,
            precio_unitario_congelado: None,
        })
        .collect();

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_registrar_venta", |conn| {
                ejecutar_venta_en_conn(
                    conn,
                    usuario_id,
                    actor_role,
                    &key,
                    &payload_hash,
                    None,
                    input.cliente_id,
                    &items_cobro,
                    input.descuento_total_bp,
                    &input.pagos,
                    input.supervisor_auth.as_ref(),
                    0,
                    now_ts(),
                )
            })
        })
        .await?
}

pub async fn verificar_transferencia(
    db: &Database,
    pago_id: i64,
) -> Result<TransferenciaConciliada, VentaError> {
    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_verificar_tx", |conn| {
                let row: Option<(i64, String, i64, Option<String>)> = conn
                    .query_row(
                        "SELECT venta_id, medio, monto_centavos, estado_transferencia
                         FROM venta_pagos WHERE id = ?1",
                        [pago_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let (venta_id, medio, monto_centavos, estado_actual) =
                    row.ok_or(VentaError::TransferenciaNoConciliable)?;

                if medio != "TRANSFERENCIA" || estado_actual.as_deref() != Some("PENDIENTE") {
                    return Err(VentaError::TransferenciaNoConciliable);
                }

                conn.execute(
                    "UPDATE venta_pagos SET estado_transferencia = 'VERIFICADA' WHERE id = ?1",
                    [pago_id],
                )
                .map_err(DbError::from)?;

                Ok(TransferenciaConciliada {
                    pago_id,
                    venta_id,
                    estado: EstadoTransferencia::Verificada,
                    monto_centavos,
                })
            })
        })
        .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::password::hash_secret;
    use crate::db::caja_repo::abrir_turno;
    use crate::domain::ventas::{ItemVentaInput, PagoVentaInput, SupervisorAuthInput};
    use tempfile::TempDir;

    async fn setup_escenario() -> (TempDir, Database, i64, i64, i64, i64, i64) {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("ventas.db"), 5000).unwrap();

        let pass_hash = hash_secret("pass123").unwrap();
        let pin_hash = hash_secret("4321").unwrap();

        let (caja_id, admin_id, prod_entero_id, prod_frac_id, cuenta_id) = db
            .writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('caja1', ?1, 'CAJA', 1, 1000)",
                    [&pass_hash],
                )?;
                let caja_id = conn.last_insert_rowid();

                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
                     VALUES ('admin1', ?1, ?2, 'ADMIN', 1, 1000)",
                    params![pass_hash, pin_hash],
                )?;
                let admin_id = conn.last_insert_rowid();

                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                     VALUES ('Martillo', 'martillo', 'UN', 0, 2000, 1000, 5000, 5000, 10000, 1, 1000)",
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
                     VALUES ('Banco Nacion', 'ALIAS.ERP', 1)",
                    [],
                )?;
                let cuenta_id = conn.last_insert_rowid();

                conn.execute(
                    "INSERT INTO tarjetas_tasas (nombre_tarjeta, cuotas, tasa_bp)
                     VALUES ('VISA', 1, 0), ('VISA', 3, 1500), ('VISA', 6, NULL)",
                    [],
                )?;

                Ok((caja_id, admin_id, prod_entero_id, prod_frac_id, cuenta_id))
            })
            .await
            .unwrap();

        abrir_turno(&db, caja_id, 10_000).await.unwrap();
        (dir, db, caja_id, admin_id, prod_entero_id, prod_frac_id, cuenta_id)
    }

    #[tokio::test]
    async fn venta_combinada_idempotencia_stock_negativo_y_transferencia() {
        let (_dir, db, caja_id, _admin_id, prod_entero_id, prod_frac_id, cuenta_id) =
            setup_escenario().await;

        // 1. Fraccionamiento rechazado si permite_fraccion = 0
        let err_frac = registrar_venta(
            &db,
            caja_id,
            Role::Caja,
            NuevaVentaInput {
                idempotency_key: "v-frac".into(),
                cliente_id: None,
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: prod_entero_id,
                    cantidad_mili: 1500,
                    descuento_bp: 0,
                }],
                pagos: vec![PagoVentaInput {
                    medio: MedioPago::Efectivo,
                    medio_pago_id: None,
                    monto_centavos: 15_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                }],
                supervisor_auth: None,
            },
        )
        .await;
        assert!(matches!(err_frac, Err(VentaError::CantidadInvalida { .. })));

        // 2. Cuenta corriente sin cliente_id rechazada
        let err_cc = registrar_venta(
            &db,
            caja_id,
            Role::Caja,
            NuevaVentaInput {
                idempotency_key: "v-cc".into(),
                cliente_id: None,
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: prod_entero_id,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                }],
                pagos: vec![PagoVentaInput {
                    medio: MedioPago::CuentaCorriente,
                    medio_pago_id: None,
                    monto_centavos: 10_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                }],
                supervisor_auth: None,
            },
        )
        .await;
        assert!(matches!(err_cc, Err(VentaError::ClienteRequeridoParaCuentaCorriente)));

        // 3. Venta combinada válida: 3 Martillos (stock 2 -> -1 => alerta STOCK_NEGATIVO) + 1.5m Cable (3000c)
        // Total neto = 30_000 + 3_000 = 33_000c.
        // Pagos: 13_000 EFECTIVO + 10_000 TARJETA VISA 3 cuotas (+15% = 11_500) + 10_000 TRANSFERENCIA PENDIENTE
        // Total final = 34_500c
        let input = NuevaVentaInput {
            idempotency_key: "v-ok-1".into(),
            cliente_id: None,
            descuento_total_bp: 0,
            items: vec![
                ItemVentaInput {
                    producto_id: prod_entero_id,
                    cantidad_mili: 3000,
                    descuento_bp: 0,
                },
                ItemVentaInput {
                    producto_id: prod_frac_id,
                    cantidad_mili: 1500,
                    descuento_bp: 0,
                },
            ],
            pagos: vec![
                PagoVentaInput {
                    medio: MedioPago::Efectivo,
                    medio_pago_id: None,
                    monto_centavos: 13_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                },
                PagoVentaInput {
                    medio: MedioPago::Tarjeta,
                    medio_pago_id: None,
                    monto_centavos: 10_000,
                    cuotas: Some(3),
                    nombre_tarjeta: Some("VISA".into()),
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                },
                PagoVentaInput {
                    medio: MedioPago::Transferencia,
                    medio_pago_id: None,
                    monto_centavos: 10_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: Some(cuenta_id),
                    estado_transferencia: Some(EstadoTransferencia::Pendiente),
                    referencia_corta: Some("OP-999".into()),
                },
            ],
            supervisor_auth: None,
        };

        let confirmada = registrar_venta(&db, caja_id, Role::Caja, input.clone())
            .await
            .unwrap();
        assert!(!confirmada.reused);
        assert_eq!(confirmada.total_centavos, 34_500);
        assert_eq!(confirmada.leyenda_comprobante, LEYENDA_DOCUMENTO_INTERNO);
        assert_eq!(confirmada.alertas_stock.len(), 1);
        assert_eq!(
            confirmada.alertas_stock[0].tipo,
            crate::domain::ventas::TipoAlertaStock::StockNegativo
        );

        // Idempotencia: mismo payload -> reused = true, mismo venta_id
        let repetida = registrar_venta(&db, caja_id, Role::Caja, input.clone())
            .await
            .unwrap();
        assert!(repetida.reused);
        assert_eq!(repetida.venta_id, confirmada.venta_id);

        // Idempotencia con payload distinto -> IdempotencyConflict
        let mut modificado = input;
        modificado.descuento_total_bp = 100;
        let conflicto = registrar_venta(&db, caja_id, Role::Caja, modificado).await;
        assert!(matches!(conflicto, Err(VentaError::IdempotencyConflict)));

        // Conciliar transferencia PENDIENTE -> VERIFICADA
        let pago_tx_id: i64 = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT id FROM venta_pagos WHERE venta_id = ?1 AND medio = 'TRANSFERENCIA'",
                    [confirmada.venta_id],
                    |r| r.get(0),
                )?)
            })
            .await
            .unwrap();
        let conciliada = verificar_transferencia(&db, pago_tx_id).await.unwrap();
        assert_eq!(conciliada.estado, EstadoTransferencia::Verificada);
        assert_eq!(conciliada.monto_centavos, 10_000);
    }

    #[tokio::test]
    async fn descuento_sobre_tope_exige_pin_supervisor_argon2id() {
        let (_dir, db, caja_id, admin_id, prod_entero_id, _prod_frac_id, _cuenta_id) =
            setup_escenario().await;

        // CAJA tiene tope 500 bp (5%). Solicitar 1000 bp (10%) sin supervisor falla.
        let base = NuevaVentaInput {
            idempotency_key: "v-desc-1".into(),
            cliente_id: None,
            descuento_total_bp: 1000,
            items: vec![ItemVentaInput {
                producto_id: prod_entero_id,
                cantidad_mili: 1000,
                descuento_bp: 0,
            }],
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 9_000,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: None,
        };

        let sin_pin = registrar_venta(&db, caja_id, Role::Caja, base.clone()).await;
        assert!(matches!(
            sin_pin,
            Err(VentaError::AutorizacionSupervisorRequerida { tope_bp: 500 })
        ));

        // PIN incorrecto
        let mut pin_malo = base.clone();
        pin_malo.supervisor_auth = Some(SupervisorAuthInput {
            username: "admin1".into(),
            pin: "0000".into(),
        });
        assert!(matches!(
            registrar_venta(&db, caja_id, Role::Caja, pin_malo).await,
            Err(VentaError::PinSupervisorInvalido)
        ));

        // PIN válido -> éxito y autorizado_por_id = admin_id
        let mut pin_ok = base;
        pin_ok.supervisor_auth = Some(SupervisorAuthInput {
            username: "admin1".into(),
            pin: "4321".into(),
        });
        let ok = registrar_venta(&db, caja_id, Role::Caja, pin_ok).await.unwrap();
        assert_eq!(ok.total_centavos, 9_000);
        assert_eq!(ok.autorizado_por_id, Some(admin_id));
    }

    #[tokio::test]
    async fn venta_con_producto_duplicado_descuenta_stock_acumulado() {
        let (_dir, db, caja_id, _admin_id, prod_entero_id, _prod_frac_id, _cuenta_id) =
            setup_escenario().await;

        let input = NuevaVentaInput {
            idempotency_key: "v-dup-stock".into(),
            cliente_id: None,
            descuento_total_bp: 0,
            items: vec![
                ItemVentaInput {
                    producto_id: prod_entero_id,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                },
                ItemVentaInput {
                    producto_id: prod_entero_id,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                },
            ],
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

        let confirmada = registrar_venta(&db, caja_id, Role::Caja, input)
            .await
            .unwrap();

        let (stock_restante, movs_count): (i64, i64) = db
            .reader()
            .query(move |conn| {
                let s: i64 = conn.query_row(
                    "SELECT stock_mili FROM productos WHERE id = ?1",
                    [prod_entero_id],
                    |r| r.get(0),
                )?;
                let c: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM stock_movimientos WHERE referencia_tipo = 'VENTA' AND referencia_id = ?1",
                    [confirmada.venta_id],
                    |r| r.get(0),
                )?;
                Ok((s, c))
            })
            .await
            .unwrap();

        assert_eq!(stock_restante, 0);
        assert_eq!(movs_count, 2);
        assert_eq!(confirmada.alertas_stock.len(), 1);
    }

    #[tokio::test]
    async fn descuento_combinado_item_y_total_sobre_tope_exige_supervisor() {
        let (_dir, db, caja_id, admin_id, prod_entero_id, _prod_frac_id, _cuenta_id) =
            setup_escenario().await;

        // 400 bp en ítem + 400 bp en total = 784 bp efectivo (> tope CAJA 500 bp).
        // Neto: 10_000 * 0.96 = 9_600; 9_600 * 0.96 = 9_216 centavos.
        let base = NuevaVentaInput {
            idempotency_key: "v-desc-comb".into(),
            cliente_id: None,
            descuento_total_bp: 400,
            items: vec![ItemVentaInput {
                producto_id: prod_entero_id,
                cantidad_mili: 1000,
                descuento_bp: 400,
            }],
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 9_216,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: None,
        };

        let sin_pin = registrar_venta(&db, caja_id, Role::Caja, base.clone()).await;
        assert!(matches!(
            sin_pin,
            Err(VentaError::AutorizacionSupervisorRequerida { tope_bp: 500 })
        ));

        let mut con_pin = base;
        con_pin.supervisor_auth = Some(SupervisorAuthInput {
            username: "admin1".into(),
            pin: "4321".into(),
        });
        let ok = registrar_venta(&db, caja_id, Role::Caja, con_pin)
            .await
            .unwrap();
        assert_eq!(ok.total_centavos, 9_216);
        assert_eq!(ok.autorizado_por_id, Some(admin_id));
    }

    #[tokio::test]
    async fn venta_combinada_cc_valida_cliente_activo_y_limite_con_pin() {
        let (_dir, db, caja_id, admin_id, prod_entero_id, _prod_frac_id, _cuenta_id) =
            setup_escenario().await;

        let cli_activo = crate::db::cc_repo::crear_cliente(
            &db,
            crate::domain::cc::NuevoClienteInput {
                nombre: "Cliente CC".into(),
                documento: Some("30111222".into()),
                telefono: None,
                limite_credito_centavos: 10_000,
            },
        )
        .await
        .unwrap();

        let cli_inactivo = crate::db::cc_repo::crear_cliente(
            &db,
            crate::domain::cc::NuevoClienteInput {
                nombre: "Cliente Inactivo".into(),
                documento: Some("30999888".into()),
                telefono: None,
                limite_credito_centavos: 50_000,
            },
        )
        .await
        .unwrap();
        crate::db::cc_repo::desactivar_cliente(&db, cli_inactivo.id)
            .await
            .unwrap();

        // Cliente inactivo rechazado
        let err_inact = registrar_venta(
            &db,
            caja_id,
            Role::Caja,
            NuevaVentaInput {
                idempotency_key: "v-cc-inact".into(),
                cliente_id: Some(cli_inactivo.id),
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: prod_entero_id,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                }],
                pagos: vec![PagoVentaInput {
                    medio: MedioPago::CuentaCorriente,
                    medio_pago_id: None,
                    monto_centavos: 10_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                }],
                supervisor_auth: None,
            },
        )
        .await;
        assert!(matches!(err_inact, Err(VentaError::ClienteInvalido(_))));

        // Venta combinada 20_000 = 5_000 efectivo + 15_000 CC (> límite 10_000): sin PIN rechaza
        let mut venta_excede = NuevaVentaInput {
            idempotency_key: "v-cc-comb".into(),
            cliente_id: Some(cli_activo.id),
            descuento_total_bp: 0,
            items: vec![ItemVentaInput {
                producto_id: prod_entero_id,
                cantidad_mili: 2000,
                descuento_bp: 0,
            }],
            pagos: vec![
                PagoVentaInput {
                    medio: MedioPago::Efectivo,
                    medio_pago_id: None,
                    monto_centavos: 5_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                },
                PagoVentaInput {
                    medio: MedioPago::CuentaCorriente,
                    medio_pago_id: None,
                    monto_centavos: 15_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                },
            ],
            supervisor_auth: None,
        };
        let err_lim = registrar_venta(&db, caja_id, Role::Caja, venta_excede.clone()).await;
        assert!(matches!(err_lim, Err(VentaError::LimiteCreditoExcedido { .. })));

        // Con PIN correcto -> crea boleta por 15_000 y comprobante VENTA_CC_BOLETA
        venta_excede.supervisor_auth = Some(SupervisorAuthInput {
            username: "admin1".into(),
            pin: "4321".into(),
        });
        let ok = registrar_venta(&db, caja_id, Role::Caja, venta_excede)
            .await
            .unwrap();
        assert_eq!(ok.autorizado_por_id, Some(admin_id));
        let boleta_id = ok.boleta_cc_id.expect("boleta_cc_id");

        let (saldo, comp_tipo): (i64, String) = db
            .reader()
            .query(move |conn| {
                let s: i64 = conn.query_row(
                    "SELECT saldo_pendiente_centavos FROM cc_boletas WHERE id = ?1",
                    [boleta_id],
                    |r| r.get(0),
                )?;
                let t: String = conn.query_row(
                    "SELECT tipo FROM comprobantes WHERE id = ?1",
                    [ok.comprobante_id],
                    |r| r.get(0),
                )?;
                Ok((s, t))
            })
            .await
            .unwrap();
        assert_eq!(saldo, 15_000);
        assert_eq!(comp_tipo, "VENTA_CC_BOLETA");
    }

    #[tokio::test]
    async fn rechaza_venta_con_producto_precio_cero_o_total_cero() {
        let (_dir, db, caja_id, admin_id, prod_id, _prod_frac_id, _cuenta_id) =
            setup_escenario().await;

        let prod_cero_id: i64 = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                     VALUES ('SinPrecio', 'sinprecio', 'UN', 0, 5000, 0, 0, 0, 0, 1, 1000)",
                    [],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .unwrap();

        let err_cero = registrar_venta(
            &db,
            caja_id,
            Role::Caja,
            NuevaVentaInput {
                idempotency_key: "venta-prod-cero-1".into(),
                cliente_id: None,
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: prod_cero_id,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                }],
                pagos: vec![PagoVentaInput {
                    medio: MedioPago::Efectivo,
                    medio_pago_id: None,
                    monto_centavos: 1,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    referencia_corta: None,
                    estado_transferencia: None,
                }],
                supervisor_auth: None,
            },
        )
        .await;
        assert!(matches!(err_cero, Err(VentaError::ProductoSinPrecio(id)) if id == prod_cero_id));

        abrir_turno(&db, admin_id, 10_000).await.unwrap();
        let err_total_cero = registrar_venta(
            &db,
            admin_id,
            Role::Admin,
            NuevaVentaInput {
                idempotency_key: "venta-total-cero-1".into(),
                cliente_id: None,
                descuento_total_bp: 10_000,
                items: vec![ItemVentaInput {
                    producto_id: prod_id,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                }],
                pagos: vec![PagoVentaInput {
                    medio: MedioPago::Efectivo,
                    medio_pago_id: None,
                    monto_centavos: 1,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    referencia_corta: None,
                    estado_transferencia: None,
                }],
                supervisor_auth: None,
            },
        )
        .await;
        assert!(matches!(err_total_cero, Err(VentaError::TotalVentaInvalido)));
    }
}
