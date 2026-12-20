use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::auth::rbac::Role;
use crate::auth::supervisor::{verificar_pin_supervisor_conn_base, SupervisorAuthError};
use crate::db::caja_repo::with_savepoint;
use crate::db::cc_repo::cargar_snapshot_comercio;
use crate::db::ventas_repo::{ejecutar_venta_en_conn, ItemCobroInput};
use crate::db::{Database, DbError};
use crate::domain::devoluciones::{
    calcular_payload_hash_devolucion, DestinoMonetario, DevolucionConfirmada, DevolucionError,
    NuevaDevolucionInput, TicketDevolucionResumen,
};
use crate::domain::money::{
    aplicar_descuento_bp, calcular_importe_neto, sumar_centavos, BasisPoints, Centavos,
    MiliUnidades,
};
use crate::domain::ventas::LEYENDA_DOCUMENTO_INTERNO;

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

struct ItemDevPreparado {
    producto_id: i64,
    cantidad_mili: i64,
    precio_unitario_centavos: i64,
    subtotal_centavos: i64,
}

fn calcular_total_nuevo_cambio(
    conn: &Connection,
    items: &[crate::domain::ventas::ItemVentaInput],
    descuento_total_bp: i64,
) -> Result<i64, DevolucionError> {
    let mut total_items = Centavos(0);
    for item in items {
        if item.cantidad_mili <= 0 {
            return Err(DevolucionError::CantidadInvalida {
                producto_id: item.producto_id,
                motivo: "la cantidad del producto nuevo debe ser mayor a cero".to_string(),
            });
        }
        let precio: Option<(i64, i64)> = conn
            .query_row(
                "SELECT precio_venta_centavos, activo FROM productos WHERE id = ?1",
                [item.producto_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(DbError::from)?;
        let (precio_unit, activo) = precio.ok_or(DevolucionError::ProductoInvalido(item.producto_id))?;
        if activo != 1 {
            return Err(DevolucionError::ProductoInvalido(item.producto_id));
        }
        let bruto = calcular_importe_neto(MiliUnidades(item.cantidad_mili), Centavos(precio_unit))?;
        let sub = aplicar_descuento_bp(bruto, BasisPoints(item.descuento_bp))?;
        total_items = sumar_centavos(total_items, sub)?;
    }
    let total_neto = aplicar_descuento_bp(total_items, BasisPoints(descuento_total_bp))?;
    Ok(total_neto.0)
}

const LIMITE_TICKETS_DEVOLUCION: usize = 20;

/// Normalización Unicode completa (`es-AR`) para búsquedas insensibles a mayúsculas
/// preservando `Ñ`, `Á`, `É`, `Í`, `Ó`, `Ú`, `Ü` (evita limitación ASCII de `LOWER()` en SQLite).
pub(crate) fn normalizar_busqueda_es_ar(input: &str) -> String {
    input.trim().to_lowercase()
}

/// Búsqueda de solo lectura de tickets/ventas para `Devoluciones`.
/// No selecciona ni expone costos, márgenes ni ganancias (`INV-SEC-01`).
pub async fn buscar_tickets_para_devolucion(
    db: &Database,
    query: &str,
) -> Result<Vec<TicketDevolucionResumen>, DevolucionError> {
    let trimmed = query.trim().to_string();
    let venta_id_exacta = trimmed.parse::<i64>().ok().filter(|id| *id > 0);
    let q_norm = normalizar_busqueda_es_ar(&trimmed);

    let items = db
        .reader()
        .query(move |conn| {
            if let Some(vid) = venta_id_exacta {
                let mut stmt = conn.prepare(
                    "SELECT v.id, v.creado_ts, c.nombre, c.documento,
                            COALESCE((SELECT vp.medio FROM venta_pagos vp WHERE vp.venta_id = v.id ORDER BY vp.id ASC LIMIT 1), 'SIN_PAGO'),
                            v.total_centavos
                     FROM ventas v
                     LEFT JOIN clientes c ON c.id = v.cliente_id
                     WHERE v.id = ?1
                     LIMIT 20",
                )?;
                let rows = stmt
                    .query_map([vid], |r| {
                        Ok(TicketDevolucionResumen {
                            venta_id: r.get(0)?,
                            creado_ts: r.get(1)?,
                            cliente_nombre: r.get(2)?,
                            cliente_documento: r.get(3)?,
                            medio_principal: r.get(4)?,
                            total_centavos: r.get(5)?,
                        })
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                return Ok(rows);
            }

            let sql_limit = if q_norm.is_empty() {
                LIMITE_TICKETS_DEVOLUCION as i64
            } else {
                200_i64
            };
            let mut stmt = conn.prepare(
                "SELECT v.id, v.creado_ts, c.nombre, c.documento,
                        COALESCE((SELECT vp.medio FROM venta_pagos vp WHERE vp.venta_id = v.id ORDER BY vp.id ASC LIMIT 1), 'SIN_PAGO'),
                        v.total_centavos
                 FROM ventas v
                 LEFT JOIN clientes c ON c.id = v.cliente_id
                 ORDER BY v.id DESC
                 LIMIT ?1",
            )?;
            let iter = stmt.query_map([sql_limit], |r| {
                Ok(TicketDevolucionResumen {
                    venta_id: r.get(0)?,
                    creado_ts: r.get(1)?,
                    cliente_nombre: r.get(2)?,
                    cliente_documento: r.get(3)?,
                    medio_principal: r.get(4)?,
                    total_centavos: r.get(5)?,
                })
            })?;

            let mut out = Vec::new();
            for row in iter {
                let item = row?;
                if q_norm.is_empty() {
                    out.push(item);
                } else {
                    let nombre_hit = item
                        .cliente_nombre
                        .as_deref()
                        .is_some_and(|n| normalizar_busqueda_es_ar(n).contains(&q_norm));
                    let doc_hit = item
                        .cliente_documento
                        .as_deref()
                        .is_some_and(|d| normalizar_busqueda_es_ar(d).contains(&q_norm));
                    let id_hit = item.venta_id.to_string().contains(&q_norm);
                    if nombre_hit || doc_hit || id_hit {
                        out.push(item);
                    }
                }
                if out.len() >= LIMITE_TICKETS_DEVOLUCION {
                    break;
                }
            }
            Ok(out)
        })
        .await?;

    Ok(items)
}

pub async fn registrar_devolucion(
    db: &Database,
    usuario_id: i64,
    actor_role: Role,
    input: NuevaDevolucionInput,
) -> Result<DevolucionConfirmada, DevolucionError> {
    let key = input.idempotency_key.trim().to_string();
    if key.is_empty() {
        return Err(DevolucionError::IdempotencyKeyVacio);
    }
    let motivo_trim = input.motivo.trim().to_string();
    if motivo_trim.is_empty() {
        return Err(DevolucionError::MotivoVacio);
    }
    if input.items.is_empty() {
        return Err(DevolucionError::ItemsVacios);
    }

    let payload_hash = calcular_payload_hash_devolucion(&input);

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_devolucion", |conn| {
                // 1. Idempotencia
                #[allow(clippy::type_complexity)]
                let existing: Option<(
                    i64,
                    Option<i64>,
                    Option<i64>,
                    Option<i64>,
                    Option<i64>,
                    String,
                    i64,
                    Option<i64>,
                    String,
                )> = conn
                    .query_row(
                        "SELECT id, venta_id, boleta_id, venta_cambio_id, turno_id, destino_monetario, monto_centavos, autorizado_por_id, payload_hash
                         FROM devoluciones
                         WHERE idempotency_key = ?1",
                        [&key],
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
                                r.get(8)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(DbError::from)?;

                if let Some((
                    dev_id,
                    venta_id,
                    boleta_id,
                    venta_cambio_id,
                    turno_id,
                    dest_str,
                    monto_centavos,
                    autorizado_por_id,
                    stored_hash,
                )) = existing
                {
                    if stored_hash != payload_hash {
                        return Err(DevolucionError::IdempotencyConflict);
                    }
                    let (comp_id, leyenda): (i64, String) = conn
                        .query_row(
                            "SELECT id, leyenda FROM comprobantes
                             WHERE tipo = 'DEVOLUCION' AND referencia_id = ?1 LIMIT 1",
                            [dev_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()
                        .map_err(DbError::from)?
                        .unwrap_or((0, LEYENDA_DOCUMENTO_INTERNO.to_string()));
                    return Ok(DevolucionConfirmada {
                        devolucion_id: dev_id,
                        idempotency_key: key,
                        venta_id,
                        boleta_id,
                        venta_cambio_id,
                        turno_id,
                        destino_monetario: DestinoMonetario::parse(&dest_str)
                            .unwrap_or(input.destino_monetario),
                        monto_centavos,
                        diferencia_cambio_centavos: None,
                        autorizado_por_id,
                        comprobante_id: comp_id,
                        comprobante_cancelacion_cc_id: None,
                        leyenda_comprobante: leyenda,
                        reused: true,
                    });
                }

                // 2. Autorización obligatoria cuando no hay venta_id
                let autorizado_por_id = if input.venta_id.is_none() {
                    if actor_role == Role::Admin {
                        Some(usuario_id)
                    } else {
                        let sup = input
                            .supervisor_auth
                            .as_ref()
                            .ok_or(DevolucionError::AutorizacionSupervisorRequerida)?;
                        let auth_id =
                            verificar_pin_supervisor_conn_base(conn, &sup.username, &sup.pin)
                                .map_err(|e| match e {
                                    SupervisorAuthError::CredencialesInvalidas => {
                                        DevolucionError::PinSupervisorInvalido
                                    }
                                    SupervisorAuthError::Db(db_e) => DevolucionError::Db(db_e),
                                })?;
                        Some(auth_id)
                    }
                } else {
                    None
                };

                // 3. Validar venta original si aplica
                let venta_descuento_total_bp: i64 = if let Some(vid) = input.venta_id {
                    let row: Option<i64> = conn
                        .query_row(
                            "SELECT descuento_total_bp FROM ventas WHERE id = ?1",
                            [vid],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(DbError::from)?;
                    row.ok_or(DevolucionError::VentaNoEncontrada(vid))?
                } else {
                    0
                };

                // 4. Preparar ítems y validar topes acumulados
                let mut items_prep = Vec::with_capacity(input.items.len());
                let mut total_items_neto = Centavos(0);
                let mut acumulados_request: HashMap<i64, i64> = HashMap::new();

                for item in &input.items {
                    if item.cantidad_mili <= 0 {
                        return Err(DevolucionError::CantidadInvalida {
                            producto_id: item.producto_id,
                            motivo: "la cantidad debe ser mayor a cero".to_string(),
                        });
                    }

                    let prod_row: Option<(i64, i64)> = conn
                        .query_row(
                            "SELECT permite_fraccion, precio_venta_centavos FROM productos WHERE id = ?1",
                            [item.producto_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()
                        .map_err(DbError::from)?;

                    let (permite_fraccion, precio_catalogo) =
                        prod_row.ok_or(DevolucionError::ProductoInvalido(item.producto_id))?;

                    if permite_fraccion == 0 && item.cantidad_mili % 1000 != 0 {
                        return Err(DevolucionError::CantidadInvalida {
                            producto_id: item.producto_id,
                            motivo: "el producto no permite fraccionamiento".to_string(),
                        });
                    }

                    let req_acum = acumulados_request
                        .entry(item.producto_id)
                        .or_insert(0);
                    *req_acum += item.cantidad_mili;
                    let total_req_prod = *req_acum;

                    let (precio_unit, descuento_bp_item) = if let Some(vid) = input.venta_id {
                        let vendido_mili: i64 = conn
                            .query_row(
                                "SELECT COALESCE(SUM(cantidad_mili), 0)
                                 FROM venta_items
                                 WHERE venta_id = ?1 AND producto_id = ?2",
                                params![vid, item.producto_id],
                                |r| r.get(0),
                            )
                            .map_err(DbError::from)?;

                        let ya_devuelto_mili: i64 = conn
                            .query_row(
                                "SELECT COALESCE(SUM(di.cantidad_mili), 0)
                                 FROM devolucion_items di
                                 JOIN devoluciones d ON d.id = di.devolucion_id
                                 WHERE d.venta_id = ?1 AND di.producto_id = ?2",
                                params![vid, item.producto_id],
                                |r| r.get(0),
                            )
                            .map_err(DbError::from)?;

                        let acumulada = ya_devuelto_mili + total_req_prod;
                        if acumulada > vendido_mili {
                            return Err(DevolucionError::CantidadExcedeVendida {
                                producto_id: item.producto_id,
                                acumulada_mili: acumulada,
                                vendida_mili: vendido_mili,
                            });
                        }

                        let (p_orig, d_orig): (i64, i64) = conn
                            .query_row(
                                "SELECT precio_unitario_centavos, descuento_bp
                                 FROM venta_items
                                 WHERE venta_id = ?1 AND producto_id = ?2
                                 ORDER BY id ASC LIMIT 1",
                                params![vid, item.producto_id],
                                |r| Ok((r.get(0)?, r.get(1)?)),
                            )
                            .map_err(DbError::from)?;
                        (p_orig, d_orig)
                    } else {
                        let p = item.precio_unitario_centavos.unwrap_or(precio_catalogo);
                        if p < 0 {
                            return Err(DevolucionError::CantidadInvalida {
                                producto_id: item.producto_id,
                                motivo: "el precio unitario no puede ser negativo".to_string(),
                            });
                        }
                        (p, 0)
                    };

                    let bruto = calcular_importe_neto(
                        MiliUnidades(item.cantidad_mili),
                        Centavos(precio_unit),
                    )?;
                    let subtotal = aplicar_descuento_bp(bruto, BasisPoints(descuento_bp_item))?;
                    total_items_neto = sumar_centavos(total_items_neto, subtotal)?;

                    items_prep.push(ItemDevPreparado {
                        producto_id: item.producto_id,
                        cantidad_mili: item.cantidad_mili,
                        precio_unitario_centavos: precio_unit,
                        subtotal_centavos: subtotal.0,
                    });
                }

                let monto_devolucion = aplicar_descuento_bp(
                    total_items_neto,
                    BasisPoints(venta_descuento_total_bp),
                )?
                .0;

                // 5. Resolver destino monetario
                let ts = now_ts();
                let mut turno_id: Option<i64> = None;
                let mut boleta_id_res: Option<i64> = input.boleta_id;
                let mut venta_cambio_id: Option<i64> = None;
                let mut diferencia_cambio_centavos: Option<i64> = None;
                let mut comprobante_cancelacion_cc_id: Option<i64> = None;

                match input.destino_monetario {
                    DestinoMonetario::EfectivoCaja => {
                        let tid: i64 = conn
                            .query_row(
                                "SELECT id FROM caja_turnos WHERE usuario_id = ?1 AND estado = 'ABIERTO'",
                                [usuario_id],
                                |r| r.get(0),
                            )
                            .optional()
                            .map_err(DbError::from)?
                            .ok_or(DevolucionError::SinTurnoAbierto)?;
                        turno_id = Some(tid);
                    }
                    DestinoMonetario::ReduccionCc => {
                        let bid = if let Some(b) = input.boleta_id {
                            b
                        } else if let Some(vid) = input.venta_id {
                            conn.query_row(
                                "SELECT id FROM cc_boletas WHERE venta_id = ?1 LIMIT 1",
                                [vid],
                                |r| r.get(0),
                            )
                            .optional()
                            .map_err(DbError::from)?
                            .ok_or(DevolucionError::BoletaRequerida)?
                        } else {
                            return Err(DevolucionError::BoletaRequerida);
                        };
                        boleta_id_res = Some(bid);

                        let boleta_row: Option<(i64, String)> = conn
                            .query_row(
                                "SELECT saldo_pendiente_centavos, estado FROM cc_boletas WHERE id = ?1",
                                [bid],
                                |r| Ok((r.get(0)?, r.get(1)?)),
                            )
                            .optional()
                            .map_err(DbError::from)?;
                        let (saldo, est) =
                            boleta_row.ok_or(DevolucionError::BoletaNoEncontrada(bid))?;
                        if est != "ABIERTA" {
                            return Err(DevolucionError::BoletaCancelada(bid));
                        }
                        if monto_devolucion > saldo {
                            return Err(DevolucionError::MontoSuperaSaldoBoleta {
                                monto: monto_devolucion,
                                saldo,
                            });
                        }

                        let nuevo_saldo = saldo - monto_devolucion;
                        let nuevo_estado = if nuevo_saldo == 0 {
                            "CANCELADA"
                        } else {
                            "ABIERTA"
                        };
                        conn.execute(
                            "UPDATE cc_boletas
                             SET saldo_pendiente_centavos = ?1, estado = ?2
                             WHERE id = ?3",
                            params![nuevo_saldo, nuevo_estado, bid],
                        )
                        .map_err(DbError::from)?;

                        if nuevo_saldo == 0 {
                            let (snapshot, leyenda) = cargar_snapshot_comercio(conn)?;
                            conn.execute(
                                "INSERT INTO comprobantes (tipo, referencia_id, estado, snapshot_comercio_json, leyenda, creado_ts)
                                 VALUES ('CANCELACION_CC', ?1, 'EMITIDO', ?2, ?3, ?4)",
                                params![bid, snapshot, leyenda, ts],
                            )
                            .map_err(DbError::from)?;
                            comprobante_cancelacion_cc_id = Some(conn.last_insert_rowid());
                        }
                    }
                    DestinoMonetario::Cambio => {
                        let cv = input
                            .cambio_venta
                            .as_ref()
                            .ok_or(DevolucionError::CambioVentaRequerido)?;
                        if cv.items_nuevos.is_empty() {
                            return Err(DevolucionError::CambioInvalido(
                                "items_nuevos no puede estar vacío".to_string(),
                            ));
                        }

                        let total_nuevo = calcular_total_nuevo_cambio(
                            conn,
                            &cv.items_nuevos,
                            cv.descuento_total_bp,
                        )?;
                        let diferencia = total_nuevo - monto_devolucion;
                        diferencia_cambio_centavos = Some(diferencia);

                        let items_cobro: Vec<ItemCobroInput> = cv
                            .items_nuevos
                            .iter()
                            .map(|i| ItemCobroInput {
                                producto_id: i.producto_id,
                                cantidad_mili: i.cantidad_mili,
                                descuento_bp: i.descuento_bp,
                                precio_unitario_congelado: None,
                            })
                            .collect();

                        let cambio_key = format!("{key}:cambio");
                        let cambio_hash = format!("{payload_hash}:cambio");

                        let venta_cambio = ejecutar_venta_en_conn(
                            conn,
                            usuario_id,
                            actor_role,
                            &cambio_key,
                            &cambio_hash,
                            None,
                            cv.cliente_id,
                            &items_cobro,
                            cv.descuento_total_bp,
                            &cv.pagos_diferencia,
                            input.supervisor_auth.as_ref(),
                            monto_devolucion,
                            ts,
                        )?;

                        if diferencia < 0 {
                            conn.execute(
                                "INSERT INTO caja_movimientos (turno_id, tipo, monto_centavos, motivo, usuario_id, creado_ts)
                                 VALUES (?1, 'RETIRO', ?2, 'Reintegro diferencia cambio devolución', ?3, ?4)",
                                params![venta_cambio.turno_id, -diferencia, usuario_id, ts],
                            )
                            .map_err(DbError::from)?;
                        }

                        venta_cambio_id = Some(venta_cambio.venta_id);
                        turno_id = Some(venta_cambio.turno_id);
                    }
                }

                // 6. Insertar devolución, detalle y reingresar stock atómicamente
                conn.execute(
                    "INSERT INTO devoluciones (
                        idempotency_key, venta_id, boleta_id, venta_cambio_id, turno_id,
                        usuario_id, autorizado_por_id, destino_monetario, monto_centavos,
                        motivo, payload_hash, creado_ts
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        key,
                        input.venta_id,
                        boleta_id_res,
                        venta_cambio_id,
                        turno_id,
                        usuario_id,
                        autorizado_por_id,
                        input.destino_monetario.as_str(),
                        monto_devolucion,
                        motivo_trim,
                        payload_hash,
                        ts,
                    ],
                )
                .map_err(DbError::from)?;
                let devolucion_id = conn.last_insert_rowid();

                for item in items_prep {
                    conn.execute(
                        "INSERT INTO devolucion_items (devolucion_id, producto_id, cantidad_mili, precio_unitario_centavos, subtotal_centavos)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![
                            devolucion_id,
                            item.producto_id,
                            item.cantidad_mili,
                            item.precio_unitario_centavos,
                            item.subtotal_centavos,
                        ],
                    )
                    .map_err(DbError::from)?;

                    conn.execute(
                        "UPDATE productos SET stock_mili = stock_mili + ?1 WHERE id = ?2",
                        params![item.cantidad_mili, item.producto_id],
                    )
                    .map_err(DbError::from)?;

                    conn.execute(
                        "INSERT INTO stock_movimientos (producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts)
                         VALUES (?1, ?2, 'DEVOLUCION', 'DEVOLUCION', ?3, ?4, ?5)",
                        params![item.producto_id, item.cantidad_mili, devolucion_id, usuario_id, ts],
                    )
                    .map_err(DbError::from)?;
                }

                let (snapshot, leyenda) = cargar_snapshot_comercio(conn)?;
                conn.execute(
                    "INSERT INTO comprobantes (tipo, referencia_id, estado, snapshot_comercio_json, leyenda, creado_ts)
                     VALUES ('DEVOLUCION', ?1, 'EMITIDO', ?2, ?3, ?4)",
                    params![devolucion_id, snapshot, leyenda, ts],
                )
                .map_err(DbError::from)?;
                let comprobante_id = conn.last_insert_rowid();

                Ok(DevolucionConfirmada {
                    devolucion_id,
                    idempotency_key: key,
                    venta_id: input.venta_id,
                    boleta_id: boleta_id_res,
                    venta_cambio_id,
                    turno_id,
                    destino_monetario: input.destino_monetario,
                    monto_centavos: monto_devolucion,
                    diferencia_cambio_centavos,
                    autorizado_por_id,
                    comprobante_id,
                    comprobante_cancelacion_cc_id,
                    leyenda_comprobante: leyenda,
                    reused: false,
                })
            })
        })
        .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::session::create_user;
    use crate::db::caja_repo::{abrir_turno, cerrar_turno_ciego, obtener_arqueo_admin};
    use crate::db::cc_repo::crear_cliente;
    use crate::db::ventas_repo::registrar_venta;
    use crate::domain::cc::NuevoClienteInput;
    use crate::domain::devoluciones::{CambioVentaInput, ItemDevolucionInput};
    use crate::domain::ventas::{
        ItemVentaInput, MedioPago, NuevaVentaInput, PagoVentaInput, SupervisorAuthInput,
    };
    use tempfile::TempDir;

    async fn setup_dev_escenario() -> (TempDir, Database, i64, i64, i64, i64) {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("dev_test.db"), 5000).unwrap();
        let caja_id = create_user(&db, "caja_d", "pass123", None, Role::Caja)
            .await
            .unwrap();
        let _admin_id = create_user(&db, "admin_d", "pass123", Some("4321"), Role::Admin)
            .await
            .unwrap();

        let (p1, p2): (i64, i64) = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, precio_venta_centavos, costo_neto_centavos, stock_mili, activo, creado_ts)
                     VALUES ('Prod A', 'prod a', 10000, 5000, 5000, 1, 100)",
                    [],
                )?;
                let id1 = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, precio_venta_centavos, costo_neto_centavos, stock_mili, activo, creado_ts)
                     VALUES ('Prod B', 'prod b', 15000, 7000, 5000, 1, 100)",
                    [],
                )?;
                let id2 = conn.last_insert_rowid();
                Ok((id1, id2))
            })
            .await
            .unwrap();

        (dir, db, caja_id, p1, p2, 0)
    }

    #[tokio::test]
    async fn devolucion_efectivo_reduccion_cc_cambio_y_tope_acumulado() {
        let (_dir, db, caja_id, p1, p2, _) = setup_dev_escenario().await;
        let turno = abrir_turno(&db, caja_id, 10_000).await.unwrap();

        let venta1 = registrar_venta(
            &db,
            caja_id,
            Role::Caja,
            NuevaVentaInput {
                idempotency_key: "v-dev-1".into(),
                cliente_id: None,
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: p1,
                    cantidad_mili: 2000,
                    descuento_bp: 0,
                }],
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
        )
        .await
        .unwrap();

        // Devolver 1000 mili en efectivo (10_000c): stock pasa de 3000 a 4000
        let dev1 = registrar_devolucion(
            &db,
            caja_id,
            Role::Caja,
            NuevaDevolucionInput {
                idempotency_key: "dev-ef-1".into(),
                venta_id: Some(venta1.venta_id),
                boleta_id: None,
                destino_monetario: DestinoMonetario::EfectivoCaja,
                motivo: "Falla".into(),
                items: vec![ItemDevolucionInput {
                    producto_id: p1,
                    cantidad_mili: 1000,
                    precio_unitario_centavos: None,
                }],
                cambio_venta: None,
                supervisor_auth: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(dev1.monto_centavos, 10_000);

        // Exceso acumulado (intentar devolver 2000 más sobre venta de 2000 donde ya se devolvió 1000) -> rechaza
        let err_exceso = registrar_devolucion(
            &db,
            caja_id,
            Role::Caja,
            NuevaDevolucionInput {
                idempotency_key: "dev-ef-exceso".into(),
                venta_id: Some(venta1.venta_id),
                boleta_id: None,
                destino_monetario: DestinoMonetario::EfectivoCaja,
                motivo: "Exceso".into(),
                items: vec![ItemDevolucionInput {
                    producto_id: p1,
                    cantidad_mili: 2000,
                    precio_unitario_centavos: None,
                }],
                cambio_venta: None,
                supervisor_auth: None,
            },
        )
        .await;
        assert!(matches!(
            err_exceso,
            Err(DevolucionError::CantidadExcedeVendida { .. })
        ));

        // Cambio atómico de los 1000 mili restantes (10_000) por p2 (15_000) abonando 5_000 en efectivo
        let cambio = registrar_devolucion(
            &db,
            caja_id,
            Role::Caja,
            NuevaDevolucionInput {
                idempotency_key: "dev-cambio-1".into(),
                venta_id: Some(venta1.venta_id),
                boleta_id: None,
                destino_monetario: DestinoMonetario::Cambio,
                motivo: "Cambio por mayor valor".into(),
                items: vec![ItemDevolucionInput {
                    producto_id: p1,
                    cantidad_mili: 1000,
                    precio_unitario_centavos: None,
                }],
                cambio_venta: Some(CambioVentaInput {
                    items_nuevos: vec![ItemVentaInput {
                        producto_id: p2,
                        cantidad_mili: 1000,
                        descuento_bp: 0,
                    }],
                    descuento_total_bp: 0,
                    pagos_diferencia: vec![PagoVentaInput {
                        medio: MedioPago::Efectivo,
                        medio_pago_id: None,
                        monto_centavos: 5_000,
                        cuotas: None,
                        nombre_tarjeta: None,
                        cuenta_destino_id: None,
                        estado_transferencia: None,
                        referencia_corta: None,
                    }],
                    cliente_id: None,
                }),
                supervisor_auth: None,
            },
        )
        .await
        .unwrap();
        assert!(cambio.venta_cambio_id.is_some());
        assert_eq!(cambio.diferencia_cambio_centavos, Some(5_000));

        // Devolución sin venta_id exige PIN supervisor
        let sin_pin = registrar_devolucion(
            &db,
            caja_id,
            Role::Caja,
            NuevaDevolucionInput {
                idempotency_key: "dev-sinticket-no".into(),
                venta_id: None,
                boleta_id: None,
                destino_monetario: DestinoMonetario::EfectivoCaja,
                motivo: "Sin ticket".into(),
                items: vec![ItemDevolucionInput {
                    producto_id: p1,
                    cantidad_mili: 1000,
                    precio_unitario_centavos: None,
                }],
                cambio_venta: None,
                supervisor_auth: None,
            },
        )
        .await;
        assert!(matches!(
            sin_pin,
            Err(DevolucionError::AutorizacionSupervisorRequerida)
        ));

        let con_pin = registrar_devolucion(
            &db,
            caja_id,
            Role::Caja,
            NuevaDevolucionInput {
                idempotency_key: "dev-sinticket-ok".into(),
                venta_id: None,
                boleta_id: None,
                destino_monetario: DestinoMonetario::EfectivoCaja,
                motivo: "Sin ticket autorizado".into(),
                items: vec![ItemDevolucionInput {
                    producto_id: p1,
                    cantidad_mili: 1000,
                    precio_unitario_centavos: None,
                }],
                cambio_venta: None,
                supervisor_auth: Some(SupervisorAuthInput {
                    username: "admin_d".into(),
                    pin: "4321".into(),
                }),
            },
        )
        .await
        .unwrap();
        assert_eq!(con_pin.monto_centavos, 10_000);

        // Reducción CC cancela boleta al llegar a 0
        let cli = crear_cliente(
            &db,
            NuevoClienteInput {
                nombre: "Cli Dev".into(),
                documento: None,
                telefono: None,
                limite_credito_centavos: 0,
            },
        )
        .await
        .unwrap();
        let venta_cc = registrar_venta(
            &db,
            caja_id,
            Role::Caja,
            NuevaVentaInput {
                idempotency_key: "v-cc-dev".into(),
                cliente_id: Some(cli.id),
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: p1,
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
        .await
        .unwrap();
        let dev_cc = registrar_devolucion(
            &db,
            caja_id,
            Role::Caja,
            NuevaDevolucionInput {
                idempotency_key: "dev-red-cc".into(),
                venta_id: Some(venta_cc.venta_id),
                boleta_id: venta_cc.boleta_cc_id,
                destino_monetario: DestinoMonetario::ReduccionCc,
                motivo: "Anulación por CC".into(),
                items: vec![ItemDevolucionInput {
                    producto_id: p1,
                    cantidad_mili: 1000,
                    precio_unitario_centavos: None,
                }],
                cambio_venta: None,
                supervisor_auth: None,
            },
        )
        .await
        .unwrap();
        assert!(dev_cc.comprobante_cancelacion_cc_id.is_some());

        // Verificar arqueo: fondo 10_000 + venta1 20_000 + cambio_dif 5_000 - dev1 10_000 - con_pin 10_000 = 15_000
        cerrar_turno_ciego(&db, turno.id, caja_id, Role::Caja, 15_000)
            .await
            .unwrap();
        let arq = obtener_arqueo_admin(&db, turno.id).await.unwrap();
        assert_eq!(arq.saldo_teorico_centavos, Some(15_000));
    }

    #[tokio::test]
    async fn buscar_tickets_unicode_es_ar_y_explain_query_plan_pk() {
        let (_dir, db, caja_id, _admin_id, p1, _p2) = setup_dev_escenario().await;
        let turno = abrir_turno(&db, caja_id, 10_000).await.unwrap();

        let cliente_id = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO clientes (nombre, documento, limite_credito_centavos, activo, creado_ts)
                     VALUES ('Peña Ñandú Ávila', '20-33445566-7', 100000, 1, 1000)",
                    [],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .unwrap();

        let venta = registrar_venta(
            &db,
            caja_id,
            Role::Caja,
            NuevaVentaInput {
                idempotency_key: "v-unicode-ar".into(),
                cliente_id: Some(cliente_id),
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: p1,
                    cantidad_mili: 1000,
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
        .await
        .unwrap();

        // Verificar que la búsqueda por ID usa índice primario (SEARCH)
        let plan: String = db
            .reader()
            .query(move |conn| {
                let mut stmt = conn.prepare(
                    "EXPLAIN QUERY PLAN
                     SELECT v.id, v.creado_ts, c.nombre, c.documento, v.total_centavos
                     FROM ventas v
                     LEFT JOIN clientes c ON c.id = v.cliente_id
                     WHERE v.id = ?1
                     LIMIT 20",
                )?;
                let details: Vec<String> = stmt
                    .query_map([venta.venta_id], |r| r.get::<_, String>(3))?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(details.join(" | "))
            })
            .await
            .unwrap();
        assert!(
            plan.to_ascii_uppercase().contains("SEARCH"),
            "El plan debe usar SEARCH por PK, obtenido: {plan}"
        );

        // Búsqueda insensible a mayúsculas con caracteres Unicode es-AR
        let hits = buscar_tickets_para_devolucion(&db, "peña ñandú ávila")
            .await
            .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].venta_id, venta.venta_id);
        assert_eq!(
            hits[0].cliente_nombre.as_deref(),
            Some("Peña Ñandú Ávila")
        );

        // Búsqueda exacta por venta_id
        let exact = buscar_tickets_para_devolucion(&db, &venta.venta_id.to_string())
            .await
            .unwrap();
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].venta_id, venta.venta_id);

        // Sin coincidencias
        let empty = buscar_tickets_para_devolucion(&db, "ZZZ_INEXISTENTE_999")
            .await
            .unwrap();
        assert!(empty.is_empty());

        let _ = turno;
    }
}
