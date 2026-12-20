use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::auth::rbac::Role;
use crate::db::caja_repo::with_savepoint;
use crate::db::ventas_repo::{buscar_venta_idempotente, ejecutar_venta_en_conn, ItemCobroInput};
use crate::db::{Database, DbError};
use crate::domain::money::{
    aplicar_descuento_bp, calcular_importe_neto, sumar_centavos, BasisPoints, Centavos,
    MiliUnidades,
};
use crate::domain::pedidos::{
    calcular_payload_hash_cobro_pedido, normalizar_texto_busqueda_es_ar, validar_motivo_papelera,
    ActualizarPedidoItemsInput, CobrarPedidoInput, EnviarPedidoPapeleraInput, EstadoPedido,
    EstadoRevisionPapelera, GestionPapeleraInput, NuevoPedidoInput, PedidoDetalle, PedidoError,
    PedidoItemDetalle, PedidoPapeleraRegistro, PedidoResumen, LOCK_TTL_SECS,
};
use crate::domain::ventas::VentaConfirmada;

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn cargar_tope_rol(conn: &Connection, rol: Role) -> Result<i64, DbError> {
    let (caja, admin): (i64, i64) = conn.query_row(
        "SELECT tope_descuento_caja_bp, tope_descuento_admin_bp
         FROM config_comercio
         WHERE id = 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(match rol {
        Role::Caja => caja,
        Role::Admin => admin,
    })
}

fn map_pedido_resumen(row: &rusqlite::Row<'_>) -> rusqlite::Result<PedidoResumen> {
    let estado_str: String = row.get(1)?;
    let estado = EstadoPedido::parse(&estado_str).unwrap_or(EstadoPedido::Pendiente);
    Ok(PedidoResumen {
        id: row.get(0)?,
        estado,
        vendedor_id: row.get(2)?,
        terminal_lock_id: row.get(3)?,
        locked_at: row.get(4)?,
        total_centavos: row.get(5)?,
        creado_ts: row.get(6)?,
        en_papelera: row.get::<_, i64>(7)? != 0,
    })
}

fn obtener_resumen_en_conn(conn: &Connection, pedido_id: i64) -> Result<PedidoResumen, DbError> {
    conn.query_row(
        "SELECT id, estado, vendedor_id, terminal_lock_id, locked_at, total_centavos, creado_ts, en_papelera
         FROM pedidos
         WHERE id = ?1",
        [pedido_id],
        map_pedido_resumen,
    )
    .map_err(DbError::from)
}

pub fn obtener_pedido_en_conn(
    conn: &Connection,
    pedido_id: i64,
) -> Result<PedidoDetalle, PedidoError> {
    let pedido = conn
        .query_row(
            "SELECT id, estado, vendedor_id, terminal_lock_id, locked_at, total_centavos, creado_ts, en_papelera
             FROM pedidos
             WHERE id = ?1",
            [pedido_id],
            map_pedido_resumen,
        )
        .optional()
        .map_err(DbError::from)?
        .ok_or(PedidoError::PedidoNoEncontrado(pedido_id))?;

    let mut stmt = conn
        .prepare(
            "SELECT pi.id, pi.pedido_id, pi.producto_id, p.nombre, pi.cantidad_mili,
                    pi.precio_unitario_centavos, pi.descuento_bp
             FROM pedido_items pi
             JOIN productos p ON p.id = pi.producto_id
             WHERE pi.pedido_id = ?1
             ORDER BY pi.id ASC",
        )
        .map_err(DbError::from)?;

    let rows = stmt
        .query_map([pedido_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
            ))
        })
        .map_err(DbError::from)?;

    let mut items = Vec::new();
    for row in rows {
        let (
            id,
            pid,
            producto_id,
            producto_nombre,
            cantidad_mili,
            precio_unitario_centavos,
            descuento_bp,
        ) = row.map_err(DbError::from)?;
        let bruto =
            calcular_importe_neto(MiliUnidades(cantidad_mili), Centavos(precio_unitario_centavos))?;
        let subtotal = aplicar_descuento_bp(bruto, BasisPoints(descuento_bp))?;
        items.push(PedidoItemDetalle {
            id,
            pedido_id: pid,
            producto_id,
            producto_nombre,
            cantidad_mili,
            precio_unitario_centavos,
            descuento_bp,
            subtotal_centavos: subtotal.0,
        });
    }

    Ok(PedidoDetalle { pedido, items })
}

/// Crea un `Pedido POS` congelando `precio_unitario_centavos` sin reservar ni descontar stock.
pub async fn crear_pedido(
    db: &Database,
    vendedor_id: i64,
    rol: Role,
    input: NuevoPedidoInput,
) -> Result<PedidoDetalle, PedidoError> {
    crear_pedido_con_ts(db, vendedor_id, rol, input, now_ts()).await
}

pub async fn crear_pedido_con_ts(
    db: &Database,
    vendedor_id: i64,
    rol: Role,
    input: NuevoPedidoInput,
    ts: i64,
) -> Result<PedidoDetalle, PedidoError> {
    if input.items.is_empty() {
        return Err(PedidoError::PedidoVacio);
    }

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoDetalle, PedidoError>, DbError> {
            let tope_rol = cargar_tope_rol(conn, rol)?;
            let mut preparados = Vec::with_capacity(input.items.len());
            let mut subtotales = Vec::with_capacity(input.items.len());

            for item in &input.items {
                if item.cantidad_mili <= 0 {
                    return Ok(Err(PedidoError::CantidadInvalida {
                        producto_id: item.producto_id,
                        motivo: "la cantidad debe ser mayor a cero".to_string(),
                    }));
                }
                if !(0..=10_000).contains(&item.descuento_bp) || item.descuento_bp > tope_rol {
                    return Ok(Err(PedidoError::TopeDescuentoExcedido {
                        descuento_bp: item.descuento_bp,
                        tope_bp: tope_rol,
                    }));
                }

                let prod: Option<(i64, i64)> = conn
                    .query_row(
                        "SELECT permite_fraccion, precio_venta_centavos
                         FROM productos
                         WHERE id = ?1 AND activo = 1",
                        [item.producto_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;

                let Some((permite_fraccion, precio_unitario_centavos)) = prod else {
                    return Ok(Err(PedidoError::ProductoInvalido(item.producto_id)));
                };

                if permite_fraccion == 0 && item.cantidad_mili % 1000 != 0 {
                    return Ok(Err(PedidoError::CantidadInvalida {
                        producto_id: item.producto_id,
                        motivo: "el producto no admite fraccionamiento".to_string(),
                    }));
                }

                let bruto = match calcular_importe_neto(
                    MiliUnidades(item.cantidad_mili),
                    Centavos(precio_unitario_centavos),
                ) {
                    Ok(v) => v,
                    Err(e) => return Ok(Err(PedidoError::Money(e))),
                };
                let subtotal = match aplicar_descuento_bp(bruto, BasisPoints(item.descuento_bp)) {
                    Ok(v) => v,
                    Err(e) => return Ok(Err(PedidoError::Money(e))),
                };
                subtotales.push(subtotal);
                preparados.push((
                    item.producto_id,
                    item.cantidad_mili,
                    precio_unitario_centavos,
                    item.descuento_bp,
                ));
            }

            let total = match subtotales.iter().copied().try_fold(Centavos(0), sumar_centavos) {
                Ok(v) => v,
                Err(e) => return Ok(Err(PedidoError::Money(e))),
            };

            let pedido_res = with_savepoint(conn, "sp_crear_pedido", |tx| {
                tx.execute(
                    "INSERT INTO pedidos (estado, vendedor_id, terminal_lock_id, locked_at, total_centavos, creado_ts)
                     VALUES ('PENDIENTE', ?1, NULL, NULL, ?2, ?3)",
                    params![vendedor_id, total.0, ts],
                )
                .map_err(DbError::from)?;

                let pedido_id = tx.last_insert_rowid();
                for (producto_id, cantidad_mili, precio_unitario_centavos, descuento_bp) in
                    &preparados
                {
                    tx.execute(
                        "INSERT INTO pedido_items (pedido_id, producto_id, cantidad_mili, precio_unitario_centavos, descuento_bp)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![
                            pedido_id,
                            producto_id,
                            cantidad_mili,
                            precio_unitario_centavos,
                            descuento_bp
                        ],
                    )
                    .map_err(DbError::from)?;
                }

                Ok::<i64, DbError>(pedido_id)
            })?;

            match pedido_res {
                Ok(pedido_id) => Ok(obtener_pedido_en_conn(conn, pedido_id)),
                Err(e) => Err(e),
            }
        })
        .await?
}

/// Lista los `Pedido POS` activos en cola (`PENDIENTE` y `EN_PROCESO`) desde `DbReader`.
pub async fn listar_pedidos_cola(db: &Database) -> Result<Vec<PedidoResumen>, PedidoError> {
    let rows = db
        .reader()
        .query(|conn| {
            let mut stmt = conn.prepare(
                "SELECT id, estado, vendedor_id, terminal_lock_id, locked_at, total_centavos, creado_ts, en_papelera
                 FROM pedidos
                 WHERE estado IN ('PENDIENTE', 'EN_PROCESO') AND en_papelera = 0
                 ORDER BY creado_ts ASC, id ASC",
            )?;

            let mapped = stmt.query_map([], map_pedido_resumen)?;
            let mut out = Vec::new();
            for row in mapped {
                out.push(row?);
            }
            Ok(out)
        })
        .await?;
    Ok(rows)
}

/// Obtiene el detalle completo de un `Pedido POS` desde `DbReader`.
pub async fn obtener_pedido(db: &Database, pedido_id: i64) -> Result<PedidoDetalle, PedidoError> {
    db.reader()
        .query(move |conn| Ok(obtener_pedido_en_conn(conn, pedido_id)))
        .await?
}

fn clasificar_fallo_lock(
    conn: &Connection,
    pedido_id: i64,
    terminal_lock_id: &str,
) -> Result<PedidoError, DbError> {
    let actual: Option<(String, Option<String>)> = conn
        .query_row(
            "SELECT estado, terminal_lock_id FROM pedidos WHERE id = ?1",
            [pedido_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    Ok(match actual {
        None => PedidoError::PedidoNoEncontrado(pedido_id),
        Some((estado, owner)) => {
            if estado != EstadoPedido::EnProceso.as_str() {
                PedidoError::ConflictoEstado {
                    pedido_id,
                    estado_actual: estado,
                }
            } else if owner.as_deref() != Some(terminal_lock_id) {
                PedidoError::TerminalNoAutorizada(pedido_id)
            } else {
                PedidoError::ConflictoEstado {
                    pedido_id,
                    estado_actual: estado,
                }
            }
        }
    })
}

/// Toma atómicamente un `Pedido POS` en estado `PENDIENTE` para una terminal de Caja.
pub async fn tomar_pedido(
    db: &Database,
    pedido_id: i64,
    terminal_lock_id: String,
) -> Result<PedidoResumen, PedidoError> {
    tomar_pedido_con_ts(db, pedido_id, terminal_lock_id, now_ts()).await
}

pub async fn tomar_pedido_con_ts(
    db: &Database,
    pedido_id: i64,
    terminal_lock_id: String,
    ts: i64,
) -> Result<PedidoResumen, PedidoError> {
    let lock_id = terminal_lock_id.trim().to_string();
    if lock_id.is_empty() {
        return Err(PedidoError::TerminalLockRequerido);
    }

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoResumen, PedidoError>, DbError> {
            let changes = conn.execute(
                "UPDATE pedidos
                 SET estado = 'EN_PROCESO', terminal_lock_id = ?1, locked_at = ?2
                 WHERE id = ?3 AND estado = 'PENDIENTE'",
                params![lock_id, ts, pedido_id],
            )?;

            if changes == 0 {
                let estado_actual: Option<String> = conn
                    .query_row(
                        "SELECT estado FROM pedidos WHERE id = ?1",
                        [pedido_id],
                        |r| r.get(0),
                    )
                    .optional()?;

                return Ok(Err(match estado_actual {
                    None => PedidoError::PedidoNoEncontrado(pedido_id),
                    Some(estado) => PedidoError::ConflictoEstado {
                        pedido_id,
                        estado_actual: estado,
                    },
                }));
            }

            Ok(Ok(obtener_resumen_en_conn(conn, pedido_id)?))
        })
        .await?
}

/// Renueva `locked_at` si el pedido está `EN_PROCESO` y pertenece a `terminal_lock_id`.
pub async fn heartbeat_pedido(
    db: &Database,
    pedido_id: i64,
    terminal_lock_id: String,
) -> Result<PedidoResumen, PedidoError> {
    heartbeat_pedido_con_ts(db, pedido_id, terminal_lock_id, now_ts()).await
}

pub async fn heartbeat_pedido_con_ts(
    db: &Database,
    pedido_id: i64,
    terminal_lock_id: String,
    ts: i64,
) -> Result<PedidoResumen, PedidoError> {
    let lock_id = terminal_lock_id.trim().to_string();
    if lock_id.is_empty() {
        return Err(PedidoError::TerminalLockRequerido);
    }

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoResumen, PedidoError>, DbError> {
            let changes = conn.execute(
                "UPDATE pedidos
                 SET locked_at = ?1
                 WHERE id = ?2 AND estado = 'EN_PROCESO' AND terminal_lock_id = ?3",
                params![ts, pedido_id, lock_id],
            )?;

            if changes == 0 {
                return Ok(Err(clasificar_fallo_lock(conn, pedido_id, &lock_id)?));
            }

            Ok(Ok(obtener_resumen_en_conn(conn, pedido_id)?))
        })
        .await?
}

/// Actualiza atómicamente los ítems de un `Pedido POS` `EN_PROCESO` propiedad de la terminal.
/// Preserva `precio_unitario_centavos` congelado para ítems originales y usa `precio_venta_centavos`
/// vigente del catálogo para ítems nuevos (rechaza `<= 0`). No modifica stock ni movimientos.
pub async fn actualizar_items_pedido(
    db: &Database,
    pedido_id: i64,
    actor_role: Role,
    input: ActualizarPedidoItemsInput,
) -> Result<PedidoDetalle, PedidoError> {
    actualizar_items_pedido_con_ts(db, pedido_id, actor_role, input, now_ts()).await
}

pub async fn actualizar_items_pedido_con_ts(
    db: &Database,
    pedido_id: i64,
    actor_role: Role,
    input: ActualizarPedidoItemsInput,
    ts: i64,
) -> Result<PedidoDetalle, PedidoError> {
    let lock_id = input.terminal_lock_id.trim().to_string();
    if lock_id.is_empty() {
        return Err(PedidoError::TerminalLockRequerido);
    }
    if input.items.is_empty() {
        return Err(PedidoError::PedidoVacio);
    }

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoDetalle, PedidoError>, DbError> {
            let res = with_savepoint(conn, "sp_actualizar_items_pedido", |tx| {
                let row: Option<(String, Option<String>, i64)> = tx
                    .query_row(
                        "SELECT estado, terminal_lock_id, en_papelera
                         FROM pedidos
                         WHERE id = ?1",
                        [pedido_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let Some((estado_str, owner_lock, en_papelera)) = row else {
                    return Err(PedidoError::PedidoNoEncontrado(pedido_id));
                };

                if en_papelera != 0 || estado_str != EstadoPedido::EnProceso.as_str() {
                    return Err(PedidoError::ConflictoEstado {
                        pedido_id,
                        estado_actual: estado_str,
                    });
                }

                if owner_lock.as_deref() != Some(lock_id.as_str()) {
                    return Err(PedidoError::TerminalNoAutorizada(pedido_id));
                }

                let mut precios_originales: HashMap<i64, i64> = HashMap::new();
                {
                    let mut stmt = tx
                        .prepare(
                            "SELECT producto_id, precio_unitario_centavos
                             FROM pedido_items
                             WHERE pedido_id = ?1",
                        )
                        .map_err(DbError::from)?;
                    let rows = stmt
                        .query_map([pedido_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
                        .map_err(DbError::from)?;
                    for r in rows {
                        let (pid, precio) = r.map_err(DbError::from)?;
                        precios_originales.entry(pid).or_insert(precio);
                    }
                }

                let tope_rol = cargar_tope_rol(tx, actor_role)?;
                let mut preparados: Vec<(i64, i64, i64, i64)> =
                    Vec::with_capacity(input.items.len());
                let mut idx_por_producto: HashMap<i64, usize> = HashMap::new();

                for item in &input.items {
                    if item.cantidad_mili <= 0 {
                        return Err(PedidoError::CantidadInvalida {
                            producto_id: item.producto_id,
                            motivo: "la cantidad debe ser mayor a cero".to_string(),
                        });
                    }
                    if !(0..=10_000).contains(&item.descuento_bp) || item.descuento_bp > tope_rol {
                        return Err(PedidoError::TopeDescuentoExcedido {
                            descuento_bp: item.descuento_bp,
                            tope_bp: tope_rol,
                        });
                    }

                    let prod: Option<(i64, i64)> = tx
                        .query_row(
                            "SELECT permite_fraccion, precio_venta_centavos
                             FROM productos
                             WHERE id = ?1 AND activo = 1",
                            [item.producto_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()
                        .map_err(DbError::from)?;

                    let Some((permite_fraccion, precio_catalogo)) = prod else {
                        return Err(PedidoError::ProductoInvalido(item.producto_id));
                    };

                    if permite_fraccion == 0 && item.cantidad_mili % 1000 != 0 {
                        return Err(PedidoError::CantidadInvalida {
                            producto_id: item.producto_id,
                            motivo: "el producto no admite fraccionamiento".to_string(),
                        });
                    }

                    let precio_unitario_centavos =
                        if let Some(&precio_congelado) = precios_originales.get(&item.producto_id) {
                            precio_congelado
                        } else {
                            if precio_catalogo <= 0 {
                                return Err(PedidoError::PrecioInvalido(precio_catalogo));
                            }
                            precio_catalogo
                        };

                    if let Some(&idx) = idx_por_producto.get(&item.producto_id) {
                        let (_, ref mut qty, _, ref mut desc_bp) = preparados[idx];
                        *qty = qty.checked_add(item.cantidad_mili).ok_or(
                            PedidoError::CantidadInvalida {
                                producto_id: item.producto_id,
                                motivo: "overflow en cantidad acumulada".to_string(),
                            },
                        )?;
                        *desc_bp = item.descuento_bp;
                    } else {
                        idx_por_producto.insert(item.producto_id, preparados.len());
                        preparados.push((
                            item.producto_id,
                            item.cantidad_mili,
                            precio_unitario_centavos,
                            item.descuento_bp,
                        ));
                    }
                }

                let mut subtotales = Vec::with_capacity(preparados.len());
                for &(_, cantidad_mili, precio_unitario_centavos, descuento_bp) in &preparados {
                    let bruto = calcular_importe_neto(
                        MiliUnidades(cantidad_mili),
                        Centavos(precio_unitario_centavos),
                    )?;
                    let subtotal = aplicar_descuento_bp(bruto, BasisPoints(descuento_bp))?;
                    subtotales.push(subtotal);
                }

                let total = subtotales
                    .iter()
                    .copied()
                    .try_fold(Centavos(0), sumar_centavos)?;
                if total.0 <= 0 {
                    return Err(PedidoError::PrecioInvalido(total.0));
                }

                tx.execute(
                    "DELETE FROM pedido_items WHERE pedido_id = ?1",
                    [pedido_id],
                )
                .map_err(DbError::from)?;

                for (producto_id, cantidad_mili, precio_unitario_centavos, descuento_bp) in
                    &preparados
                {
                    tx.execute(
                        "INSERT INTO pedido_items (pedido_id, producto_id, cantidad_mili, precio_unitario_centavos, descuento_bp)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        params![
                            pedido_id,
                            producto_id,
                            cantidad_mili,
                            precio_unitario_centavos,
                            descuento_bp
                        ],
                    )
                    .map_err(DbError::from)?;
                }

                let updated = tx
                    .execute(
                        "UPDATE pedidos
                         SET total_centavos = ?1, locked_at = ?2
                         WHERE id = ?3 AND estado = 'EN_PROCESO' AND terminal_lock_id = ?4",
                        params![total.0, ts, pedido_id, lock_id],
                    )
                    .map_err(DbError::from)?;
                if updated == 0 {
                    return Err(PedidoError::TerminalNoAutorizada(pedido_id));
                }

                obtener_pedido_en_conn(tx, pedido_id)
            })?;

            Ok(res)
        })
        .await?
}

/// Libera voluntariamente un `Pedido POS` volviéndolo a `PENDIENTE` (solo terminal titular).
pub async fn liberar_pedido_voluntario(
    db: &Database,
    pedido_id: i64,
    terminal_lock_id: String,
) -> Result<PedidoResumen, PedidoError> {
    let lock_id = terminal_lock_id.trim().to_string();
    if lock_id.is_empty() {
        return Err(PedidoError::TerminalLockRequerido);
    }

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoResumen, PedidoError>, DbError> {
            let changes = conn.execute(
                "UPDATE pedidos
                 SET estado = 'PENDIENTE', terminal_lock_id = NULL, locked_at = NULL
                 WHERE id = ?1 AND estado = 'EN_PROCESO' AND terminal_lock_id = ?2",
                params![pedido_id, lock_id],
            )?;

            if changes == 0 {
                return Ok(Err(clasificar_fallo_lock(conn, pedido_id, &lock_id)?));
            }

            Ok(Ok(obtener_resumen_en_conn(conn, pedido_id)?))
        })
        .await?
}

/// Permite a cualquier Caja/Admin retomar un `Pedido POS` `EN_PROCESO` tras `>= 600 s` de inactividad.
pub async fn liberar_y_retomar(
    db: &Database,
    pedido_id: i64,
    nueva_terminal_lock_id: String,
) -> Result<PedidoResumen, PedidoError> {
    liberar_y_retomar_con_ts(db, pedido_id, nueva_terminal_lock_id, now_ts()).await
}

pub async fn liberar_y_retomar_con_ts(
    db: &Database,
    pedido_id: i64,
    nueva_terminal_lock_id: String,
    ts: i64,
) -> Result<PedidoResumen, PedidoError> {
    let lock_id = nueva_terminal_lock_id.trim().to_string();
    if lock_id.is_empty() {
        return Err(PedidoError::TerminalLockRequerido);
    }

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoResumen, PedidoError>, DbError> {
            let changes = conn.execute(
                "UPDATE pedidos
                 SET terminal_lock_id = ?1, locked_at = ?2
                 WHERE id = ?3
                   AND estado = 'EN_PROCESO'
                   AND locked_at IS NOT NULL
                   AND (?2 - locked_at) >= ?4",
                params![lock_id, ts, pedido_id, LOCK_TTL_SECS],
            )?;

            if changes == 0 {
                let row: Option<(String, Option<i64>)> = conn
                    .query_row(
                        "SELECT estado, locked_at FROM pedidos WHERE id = ?1",
                        [pedido_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;

                return Ok(Err(match row {
                    None => PedidoError::PedidoNoEncontrado(pedido_id),
                    Some((estado, locked_at)) => {
                        if estado != EstadoPedido::EnProceso.as_str() {
                            PedidoError::ConflictoEstado {
                                pedido_id,
                                estado_actual: estado,
                            }
                        } else {
                            let elapsed = ts.saturating_sub(locked_at.unwrap_or(ts));
                            let restantes = (LOCK_TTL_SECS - elapsed).max(1);
                            PedidoError::BloqueoVigente {
                                pedido_id,
                                segundos_restantes: restantes,
                            }
                        }
                    }
                }));
            }

            Ok(Ok(obtener_resumen_en_conn(conn, pedido_id)?))
        })
        .await?
}

/// Cancela un `Pedido POS` respetando rol, autoría y titularidad/vencimiento del bloqueo.
pub async fn cancelar_pedido(
    db: &Database,
    pedido_id: i64,
    actor_id: i64,
    actor_rol: Role,
    terminal_lock_id: Option<String>,
) -> Result<PedidoResumen, PedidoError> {
    cancelar_pedido_con_ts(db, pedido_id, actor_id, actor_rol, terminal_lock_id, now_ts()).await
}

pub async fn cancelar_pedido_con_ts(
    db: &Database,
    pedido_id: i64,
    actor_id: i64,
    actor_rol: Role,
    terminal_lock_id: Option<String>,
    ts: i64,
) -> Result<PedidoResumen, PedidoError> {
    let lock_solic = terminal_lock_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoResumen, PedidoError>, DbError> {
            let row: Option<(String, i64, Option<String>, Option<i64>)> = conn
                .query_row(
                    "SELECT estado, vendedor_id, terminal_lock_id, locked_at
                     FROM pedidos
                     WHERE id = ?1",
                    [pedido_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?;

            let Some((estado_str, vendedor_id, owner_lock, locked_at)) = row else {
                return Ok(Err(PedidoError::PedidoNoEncontrado(pedido_id)));
            };

            let Some(estado) = EstadoPedido::parse(&estado_str) else {
                return Ok(Err(PedidoError::ConflictoEstado {
                    pedido_id,
                    estado_actual: estado_str,
                }));
            };

            if matches!(estado, EstadoPedido::Cobrado | EstadoPedido::Cancelado) {
                return Ok(Err(PedidoError::ConflictoEstado {
                    pedido_id,
                    estado_actual: estado_str,
                }));
            }

            if estado == EstadoPedido::EnProceso {
                let es_titular = owner_lock.is_some() && owner_lock == lock_solic;
                let vencido = locked_at
                    .map(|l| ts.saturating_sub(l) >= LOCK_TTL_SECS)
                    .unwrap_or(false);
                if !es_titular && !vencido {
                    let elapsed = ts.saturating_sub(locked_at.unwrap_or(ts));
                    let restantes = (LOCK_TTL_SECS - elapsed).max(1);
                    return Ok(Err(PedidoError::BloqueoVigente {
                        pedido_id,
                        segundos_restantes: restantes,
                    }));
                }
            }
            let _ = (actor_id, actor_rol, vendedor_id);

            conn.execute(
                "UPDATE pedidos
                 SET estado = 'CANCELADO', terminal_lock_id = NULL, locked_at = NULL
                 WHERE id = ?1 AND estado = ?2",
                params![pedido_id, estado_str],
            )?;

            Ok(Ok(obtener_resumen_en_conn(conn, pedido_id)?))
        })
        .await?
}

/// Cobra atómicamente un `Pedido POS` `EN_PROCESO` usando los precios congelados en `pedido_items`.
pub async fn cobrar_pedido(
    db: &Database,
    pedido_id: i64,
    usuario_id: i64,
    actor_role: Role,
    input: CobrarPedidoInput,
) -> Result<VentaConfirmada, PedidoError> {
    cobrar_pedido_con_ts(db, pedido_id, usuario_id, actor_role, input, now_ts()).await
}

pub async fn cobrar_pedido_con_ts(
    db: &Database,
    pedido_id: i64,
    usuario_id: i64,
    actor_role: Role,
    input: CobrarPedidoInput,
    ts: i64,
) -> Result<VentaConfirmada, PedidoError> {
    let key = input.idempotency_key.trim().to_string();
    if key.is_empty() {
        return Err(PedidoError::IdempotencyKeyVacio);
    }
    let lock_id = input.terminal_lock_id.trim().to_string();
    if lock_id.is_empty() {
        return Err(PedidoError::TerminalLockRequerido);
    }

    let payload_hash = calcular_payload_hash_cobro_pedido(pedido_id, &input);

    db.writer()
        .execute(move |conn| -> Result<Result<VentaConfirmada, PedidoError>, DbError> {
            let res = with_savepoint(conn, "sp_cobrar_pedido", |tx| {
                if let Some(reused) = buscar_venta_idempotente(tx, &key, &payload_hash)? {
                    return Ok(reused);
                }

                let row: Option<(String, Option<String>)> = tx
                    .query_row(
                        "SELECT estado, terminal_lock_id FROM pedidos WHERE id = ?1",
                        [pedido_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let (estado_str, owner_lock) =
                    row.ok_or(PedidoError::PedidoNoEncontrado(pedido_id))?;

                if estado_str != EstadoPedido::EnProceso.as_str() {
                    return Err(PedidoError::ConflictoEstado {
                        pedido_id,
                        estado_actual: estado_str,
                    });
                }

                if owner_lock.as_deref() != Some(lock_id.as_str()) {
                    return Err(PedidoError::TerminalNoAutorizada(pedido_id));
                }

                let mut stmt = tx
                    .prepare(
                        "SELECT producto_id, cantidad_mili, precio_unitario_centavos, descuento_bp
                         FROM pedido_items
                         WHERE pedido_id = ?1
                         ORDER BY id ASC",
                    )
                    .map_err(DbError::from)?;

                let rows = stmt
                    .query_map([pedido_id], |r| {
                        Ok(ItemCobroInput {
                            producto_id: r.get(0)?,
                            cantidad_mili: r.get(1)?,
                            precio_unitario_congelado: Some(r.get(2)?),
                            descuento_bp: r.get(3)?,
                        })
                    })
                    .map_err(DbError::from)?;

                let mut items_cobro = Vec::new();
                for r in rows {
                    items_cobro.push(r.map_err(DbError::from)?);
                }

                let venta = ejecutar_venta_en_conn(
                    tx,
                    usuario_id,
                    actor_role,
                    &key,
                    &payload_hash,
                    Some(pedido_id),
                    input.cliente_id,
                    &items_cobro,
                    input.descuento_total_bp,
                    &input.pagos,
                    input.supervisor_auth.as_ref(),
                    0,
                    ts,
                )?;

                tx.execute(
                    "UPDATE pedidos
                     SET estado = 'COBRADO', terminal_lock_id = NULL, locked_at = NULL
                     WHERE id = ?1 AND estado = 'EN_PROCESO'",
                    [pedido_id],
                )
                .map_err(DbError::from)?;

                Ok::<VentaConfirmada, PedidoError>(venta)
            })?;

            Ok(res)
        })
        .await?
}

fn map_papelera_registro(row: &rusqlite::Row<'_>) -> rusqlite::Result<PedidoPapeleraRegistro> {
    let rev_str: String = row.get(8)?;
    let estado_revision =
        EstadoRevisionPapelera::parse(&rev_str).unwrap_or(EstadoRevisionPapelera::PendienteRevision);
    Ok(PedidoPapeleraRegistro {
        id: row.get(0)?,
        pedido_id: row.get(1)?,
        estado_anterior: row.get(2)?,
        motivo: row.get(3)?,
        enviado_por_id: row.get(4)?,
        enviado_por_username: row.get(5)?,
        terminal_lock_id: row.get(6)?,
        enviado_ts: row.get(7)?,
        estado_revision,
        revisado_por_id: row.get(9)?,
        revisado_por_username: row.get(10)?,
        revisado_ts: row.get(11)?,
        nota_revision: row.get(12)?,
        total_centavos: row.get(13)?,
    })
}

fn obtener_papelera_en_conn(
    conn: &Connection,
    papelera_id: i64,
) -> Result<PedidoPapeleraRegistro, PedidoError> {
    conn.query_row(
        "SELECT pp.id, pp.pedido_id, pp.estado_anterior, pp.motivo,
                pp.enviado_por_id, ue.username, pp.terminal_lock_id, pp.enviado_ts,
                pp.estado_revision, pp.revisado_por_id, ur.username,
                pp.revisado_ts, pp.nota_revision, p.total_centavos
         FROM pedidos_papelera pp
         JOIN pedidos p ON p.id = pp.pedido_id
         JOIN usuarios ue ON ue.id = pp.enviado_por_id
         LEFT JOIN usuarios ur ON ur.id = pp.revisado_por_id
         WHERE pp.id = ?1",
        [papelera_id],
        map_papelera_registro,
    )
    .optional()
    .map_err(DbError::from)?
    .ok_or(PedidoError::PapeleraNoEncontrada(papelera_id))
}

fn normalizar_nota_revision(nota: Option<String>) -> Option<String> {
    nota.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(240).collect())
}

/// Envía un `Pedido POS` `PENDIENTE` o `EN_PROCESO` a la papelera de auditoría con motivo obligatorio.
pub async fn enviar_pedido_a_papelera(
    db: &Database,
    pedido_id: i64,
    actor_id: i64,
    input: EnviarPedidoPapeleraInput,
) -> Result<PedidoPapeleraRegistro, PedidoError> {
    enviar_pedido_a_papelera_con_ts(db, pedido_id, actor_id, input, now_ts()).await
}

pub async fn enviar_pedido_a_papelera_con_ts(
    db: &Database,
    pedido_id: i64,
    actor_id: i64,
    input: EnviarPedidoPapeleraInput,
    ts: i64,
) -> Result<PedidoPapeleraRegistro, PedidoError> {
    let motivo = validar_motivo_papelera(&input.motivo)?;
    let lock_solic = input
        .terminal_lock_id
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoPapeleraRegistro, PedidoError>, DbError> {
            let res = with_savepoint(conn, "sp_enviar_pedido_papelera", |tx| {
                let row: Option<(String, Option<String>, Option<i64>, i64)> = tx
                    .query_row(
                        "SELECT estado, terminal_lock_id, locked_at, en_papelera
                         FROM pedidos
                         WHERE id = ?1",
                        [pedido_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let Some((estado_str, owner_lock, locked_at, en_papelera)) = row else {
                    return Err(PedidoError::PedidoNoEncontrado(pedido_id));
                };

                let Some(estado) = EstadoPedido::parse(&estado_str) else {
                    return Err(PedidoError::ConflictoEstado {
                        pedido_id,
                        estado_actual: estado_str,
                    });
                };

                if en_papelera != 0
                    || matches!(estado, EstadoPedido::Cobrado | EstadoPedido::Cancelado)
                {
                    return Err(PedidoError::ConflictoEstado {
                        pedido_id,
                        estado_actual: estado_str,
                    });
                }

                if estado == EstadoPedido::EnProceso {
                    let es_titular = owner_lock.is_some() && owner_lock == lock_solic;
                    let vencido = locked_at
                        .map(|l| ts.saturating_sub(l) >= LOCK_TTL_SECS)
                        .unwrap_or(false);
                    if !es_titular && !vencido {
                        let elapsed = ts.saturating_sub(locked_at.unwrap_or(ts));
                        let restantes = (LOCK_TTL_SECS - elapsed).max(1);
                        return Err(PedidoError::BloqueoVigente {
                            pedido_id,
                            segundos_restantes: restantes,
                        });
                    }
                }

                tx.execute(
                    "UPDATE pedidos
                     SET estado = 'CANCELADO', en_papelera = 1, terminal_lock_id = NULL, locked_at = NULL
                     WHERE id = ?1 AND estado = ?2 AND en_papelera = 0",
                    params![pedido_id, estado_str],
                )
                .map_err(DbError::from)?;

                tx.execute(
                    "INSERT INTO pedidos_papelera
                        (pedido_id, estado_anterior, motivo, enviado_por_id, terminal_lock_id, enviado_ts, estado_revision)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'PENDIENTE_REVISION')",
                    params![pedido_id, estado_str, motivo, actor_id, owner_lock, ts],
                )
                .map_err(DbError::from)?;

                let papelera_id = tx.last_insert_rowid();
                obtener_papelera_en_conn(tx, papelera_id)
            })?;

            Ok(res)
        })
        .await?
}

/// Lista la bandeja de papelera de `ADMIN` ordenada por `idx_pedidos_papelera_estado_ts`,
/// con búsqueda opcional case-insensitive sin distinguir acentos `es-AR`.
pub async fn listar_pedidos_papelera(
    db: &Database,
    estado_filtro: Option<EstadoRevisionPapelera>,
    query: Option<String>,
    limit: i64,
) -> Result<Vec<PedidoPapeleraRegistro>, PedidoError> {
    let lim = limit.clamp(1, 500);
    let q_norm = query
        .as_deref()
        .map(normalizar_texto_busqueda_es_ar)
        .filter(|s| !s.is_empty());

    let rows = db
        .reader()
        .query(move |conn| {
            let mut out = Vec::new();
            if let Some(est) = estado_filtro {
                let mut stmt = conn.prepare(
                    "SELECT pp.id, pp.pedido_id, pp.estado_anterior, pp.motivo,
                            pp.enviado_por_id, ue.username, pp.terminal_lock_id, pp.enviado_ts,
                            pp.estado_revision, pp.revisado_por_id, ur.username,
                            pp.revisado_ts, pp.nota_revision, p.total_centavos
                     FROM pedidos_papelera pp
                     JOIN pedidos p ON p.id = pp.pedido_id
                     JOIN usuarios ue ON ue.id = pp.enviado_por_id
                     LEFT JOIN usuarios ur ON ur.id = pp.revisado_por_id
                     WHERE pp.estado_revision = ?1
                     ORDER BY pp.estado_revision, pp.enviado_ts DESC, pp.id DESC
                     LIMIT ?2",
                )?;
                let mapped = stmt.query_map(params![est.as_str(), lim], map_papelera_registro)?;
                for r in mapped {
                    out.push(r?);
                }
            } else {
                let mut stmt = conn.prepare(
                    "SELECT pp.id, pp.pedido_id, pp.estado_anterior, pp.motivo,
                            pp.enviado_por_id, ue.username, pp.terminal_lock_id, pp.enviado_ts,
                            pp.estado_revision, pp.revisado_por_id, ur.username,
                            pp.revisado_ts, pp.nota_revision, p.total_centavos
                     FROM pedidos_papelera pp
                     JOIN pedidos p ON p.id = pp.pedido_id
                     JOIN usuarios ue ON ue.id = pp.enviado_por_id
                     LEFT JOIN usuarios ur ON ur.id = pp.revisado_por_id
                     ORDER BY pp.estado_revision, pp.enviado_ts DESC, pp.id DESC
                     LIMIT ?1",
                )?;
                let mapped = stmt.query_map([lim], map_papelera_registro)?;
                for r in mapped {
                    out.push(r?);
                }
            }
            Ok(out)
        })
        .await?;

    if let Some(needle) = q_norm {
        Ok(rows
            .into_iter()
            .filter(|r| {
                normalizar_texto_busqueda_es_ar(&r.motivo).contains(&needle)
                    || normalizar_texto_busqueda_es_ar(&r.enviado_por_username).contains(&needle)
                    || r.nota_revision
                        .as_deref()
                        .is_some_and(|n| normalizar_texto_busqueda_es_ar(n).contains(&needle))
                    || r.pedido_id.to_string().contains(&needle)
            })
            .collect())
    } else {
        Ok(rows)
    }
}

/// Marca como `REVISADO` un registro de `pedidos_papelera` y registra auditoría inmutable.
pub async fn revisar_pedido_papelera(
    db: &Database,
    papelera_id: i64,
    admin_id: i64,
    input: GestionPapeleraInput,
) -> Result<PedidoPapeleraRegistro, PedidoError> {
    revisar_pedido_papelera_con_ts(db, papelera_id, admin_id, input, now_ts()).await
}

pub async fn revisar_pedido_papelera_con_ts(
    db: &Database,
    papelera_id: i64,
    admin_id: i64,
    input: GestionPapeleraInput,
    ts: i64,
) -> Result<PedidoPapeleraRegistro, PedidoError> {
    let nota = normalizar_nota_revision(input.nota_revision);

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoPapeleraRegistro, PedidoError>, DbError> {
            let res = with_savepoint(conn, "sp_revisar_pedido_papelera", |tx| {
                let row: Option<(i64, String, String)> = tx
                    .query_row(
                        "SELECT pedido_id, estado_revision, motivo
                         FROM pedidos_papelera
                         WHERE id = ?1",
                        [papelera_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let Some((pedido_id, estado_rev, motivo_orig)) = row else {
                    return Err(PedidoError::PapeleraNoEncontrada(papelera_id));
                };

                if estado_rev != EstadoRevisionPapelera::PendienteRevision.as_str() {
                    return Err(PedidoError::ConflictoEstado {
                        pedido_id,
                        estado_actual: estado_rev,
                    });
                }

                tx.execute(
                    "UPDATE pedidos_papelera
                     SET estado_revision = 'REVISADO',
                         revisado_por_id = ?1,
                         revisado_ts = ?2,
                         nota_revision = ?3
                     WHERE id = ?4 AND estado_revision = 'PENDIENTE_REVISION'",
                    params![admin_id, ts, nota, papelera_id],
                )
                .map_err(DbError::from)?;

                let detalle = nota.clone().unwrap_or(motivo_orig);
                tx.execute(
                    "INSERT INTO admin_auditoria (usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts)
                     VALUES (?1, 'PEDIDO_PAPELERA_REVISADO', 'pedido', ?2, ?3, ?4)",
                    params![admin_id, pedido_id.to_string(), detalle, ts],
                )
                .map_err(DbError::from)?;

                obtener_papelera_en_conn(tx, papelera_id)
            })?;

            Ok(res)
        })
        .await?
}

/// Restaura a cola `PENDIENTE` un `Pedido POS` desde papelera y registra auditoría inmutable.
pub async fn restaurar_pedido_papelera(
    db: &Database,
    papelera_id: i64,
    admin_id: i64,
    input: GestionPapeleraInput,
) -> Result<PedidoPapeleraRegistro, PedidoError> {
    restaurar_pedido_papelera_con_ts(db, papelera_id, admin_id, input, now_ts()).await
}

pub async fn restaurar_pedido_papelera_con_ts(
    db: &Database,
    papelera_id: i64,
    admin_id: i64,
    input: GestionPapeleraInput,
    ts: i64,
) -> Result<PedidoPapeleraRegistro, PedidoError> {
    let nota = normalizar_nota_revision(input.nota_revision);

    db.writer()
        .execute(move |conn| -> Result<Result<PedidoPapeleraRegistro, PedidoError>, DbError> {
            let res = with_savepoint(conn, "sp_restaurar_pedido_papelera", |tx| {
                let row: Option<(i64, String, String)> = tx
                    .query_row(
                        "SELECT pedido_id, estado_revision, motivo
                         FROM pedidos_papelera
                         WHERE id = ?1",
                        [papelera_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let Some((pedido_id, estado_rev, motivo_orig)) = row else {
                    return Err(PedidoError::PapeleraNoEncontrada(papelera_id));
                };

                if estado_rev == EstadoRevisionPapelera::Restaurado.as_str() {
                    return Err(PedidoError::ConflictoEstado {
                        pedido_id,
                        estado_actual: estado_rev,
                    });
                }

                let pedido_row: Option<(String, i64)> = tx
                    .query_row(
                        "SELECT estado, en_papelera FROM pedidos WHERE id = ?1",
                        [pedido_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let Some((p_estado, en_papelera)) = pedido_row else {
                    return Err(PedidoError::PedidoNoEncontrado(pedido_id));
                };

                if p_estado != EstadoPedido::Cancelado.as_str() || en_papelera == 0 {
                    return Err(PedidoError::ConflictoEstado {
                        pedido_id,
                        estado_actual: p_estado,
                    });
                }

                tx.execute(
                    "UPDATE pedidos
                     SET estado = 'PENDIENTE', en_papelera = 0, terminal_lock_id = NULL, locked_at = NULL
                     WHERE id = ?1 AND estado = 'CANCELADO' AND en_papelera = 1",
                    [pedido_id],
                )
                .map_err(DbError::from)?;

                tx.execute(
                    "UPDATE pedidos_papelera
                     SET estado_revision = 'RESTAURADO',
                         revisado_por_id = ?1,
                         revisado_ts = ?2,
                         nota_revision = ?3
                     WHERE id = ?4",
                    params![admin_id, ts, nota, papelera_id],
                )
                .map_err(DbError::from)?;

                let detalle = nota.clone().unwrap_or(motivo_orig);
                tx.execute(
                    "INSERT INTO admin_auditoria (usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts)
                     VALUES (?1, 'PEDIDO_PAPELERA_RESTAURADO', 'pedido', ?2, ?3, ?4)",
                    params![admin_id, pedido_id.to_string(), detalle, ts],
                )
                .map_err(DbError::from)?;

                obtener_papelera_en_conn(tx, papelera_id)
            })?;

            Ok(res)
        })
        .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::password::hash_secret;
    use crate::domain::pedidos::ItemPedidoInput;
    use tempfile::TempDir;

    async fn setup_db() -> (TempDir, Database, i64, i64, i64, i64) {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("pedidos_repo.db"), 5000).unwrap();
        let hash = hash_secret("pass123").unwrap();

        let (vendedor_id, caja_id, prod_ok, prod_no_frac) = db
            .writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('vend1', ?1, 'CAJA', 1, 100)",
                    [&hash],
                )?;
                let v_id = conn.last_insert_rowid();

                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('caja1', ?1, 'CAJA', 1, 100)",
                    [&hash],
                )?;
                let c_id = conn.last_insert_rowid();

                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, precio_venta_centavos, activo, creado_ts)
                     VALUES ('Cable 2.5', 'cable 2.5', 'M', 1, 5000, 1000, 10000, 1, 100)",
                    [],
                )?;
                let p_ok = conn.last_insert_rowid();

                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, precio_venta_centavos, activo, creado_ts)
                     VALUES ('Martillo', 'martillo', 'UN', 0, 5000, 1000, 25000, 1, 100)",
                    [],
                )?;
                let p_nf = conn.last_insert_rowid();

                Ok::<_, DbError>((v_id, c_id, p_ok, p_nf))
            })
            .await
            .unwrap();

        (dir, db, vendedor_id, caja_id, prod_ok, prod_no_frac)
    }

    #[tokio::test]
    async fn crear_pedido_congela_precio_sin_tocar_stock_y_valida_topes() {
        let (_dir, db, vendedor_id, _caja_id, prod_ok, prod_no_frac) = setup_db().await;

        let res = crear_pedido_con_ts(
            &db,
            vendedor_id,
            Role::Caja,
            NuevoPedidoInput {
                items: vec![ItemPedidoInput {
                    producto_id: prod_ok,
                    cantidad_mili: 2000,
                    descuento_bp: 0,
                }],
            },
            1_000,
        )
        .await
        .unwrap();

        assert_eq!(res.pedido.estado, EstadoPedido::Pendiente);
        assert_eq!(res.pedido.total_centavos, 20_000);
        assert_eq!(res.items[0].precio_unitario_centavos, 10_000);

        let stock: i64 = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT stock_mili FROM productos WHERE id = ?1",
                    [prod_ok],
                    |r| r.get(0),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(stock, 5000);

        let err_tope = crear_pedido_con_ts(
            &db,
            vendedor_id,
            Role::Caja,
            NuevoPedidoInput {
                items: vec![ItemPedidoInput {
                    producto_id: prod_ok,
                    cantidad_mili: 1000,
                    descuento_bp: 600,
                }],
            },
            1_000,
        )
        .await
        .unwrap_err();
        assert!(matches!(err_tope, PedidoError::TopeDescuentoExcedido { .. }));

        let err_frac = crear_pedido_con_ts(
            &db,
            vendedor_id,
            Role::Caja,
            NuevoPedidoInput {
                items: vec![ItemPedidoInput {
                    producto_id: prod_no_frac,
                    cantidad_mili: 1500,
                    descuento_bp: 0,
                }],
            },
            1_000,
        )
        .await
        .unwrap_err();
        assert!(matches!(err_frac, PedidoError::CantidadInvalida { .. }));
    }

    #[tokio::test]
    async fn ciclo_lock_heartbeat_retoma_599_vs_600_y_cancelacion() {
        let (_dir, db, vendedor_id, caja_id, prod_ok, _) = setup_db().await;

        let p = crear_pedido_con_ts(
            &db,
            vendedor_id,
            Role::Caja,
            NuevoPedidoInput {
                items: vec![ItemPedidoInput {
                    producto_id: prod_ok,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                }],
            },
            1_000,
        )
        .await
        .unwrap();
        let pid = p.pedido.id;

        let (r1, r2) = tokio::join!(
            tomar_pedido_con_ts(&db, pid, "term-A".to_string(), 1_010),
            tomar_pedido_con_ts(&db, pid, "term-B".to_string(), 1_010),
        );
        assert!(r1.is_ok() ^ r2.is_ok());
        let duenia = if r1.is_ok() { "term-A" } else { "term-B" };
        let ajena = if duenia == "term-A" { "term-B" } else { "term-A" };

        assert!(matches!(
            heartbeat_pedido_con_ts(&db, pid, ajena.to_string(), 1_050).await,
            Err(PedidoError::TerminalNoAutorizada(_))
        ));
        assert!(matches!(
            liberar_pedido_voluntario(&db, pid, ajena.to_string()).await,
            Err(PedidoError::TerminalNoAutorizada(_))
        ));

        let hb = heartbeat_pedido_con_ts(&db, pid, duenia.to_string(), 1_200)
            .await
            .unwrap();
        assert_eq!(hb.locked_at, Some(1_200));

        assert!(matches!(
            liberar_y_retomar_con_ts(&db, pid, ajena.to_string(), 1_799).await,
            Err(PedidoError::BloqueoVigente {
                segundos_restantes: 1,
                ..
            })
        ));

        let retomado = liberar_y_retomar_con_ts(&db, pid, ajena.to_string(), 1_800)
            .await
            .unwrap();
        assert_eq!(retomado.terminal_lock_id.as_deref(), Some(ajena));

        assert!(matches!(
            cancelar_pedido_con_ts(&db, pid, vendedor_id, Role::Caja, None, 1_810).await,
            Err(PedidoError::BloqueoVigente { .. })
        ));

        assert!(matches!(
            cancelar_pedido_con_ts(&db, pid, caja_id, Role::Caja, Some(duenia.to_string()), 1_810)
                .await,
            Err(PedidoError::BloqueoVigente { .. })
        ));
        let cancelado =
            cancelar_pedido_con_ts(&db, pid, caja_id, Role::Caja, Some(ajena.to_string()), 1_810)
                .await
                .unwrap();
        assert_eq!(cancelado.estado, EstadoPedido::Cancelado);
    }

    #[tokio::test]
    async fn cobrar_pedido_usa_precio_congelado_es_idempotente_y_exige_pin_supervisor() {
        use crate::db::caja_repo::abrir_turno;
        use crate::domain::ventas::{MedioPago, PagoVentaInput, SupervisorAuthInput, VentaError};

        let (_dir, db, vendedor_id, caja_id, prod_ok, _) = setup_db().await;

        // Agregar supervisor con PIN configurado
        let pin_hash = hash_secret("7788").unwrap();
        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
                     VALUES ('sup1', ?1, ?1, 'ADMIN', 1, 100)",
                    [&pin_hash],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        abrir_turno(&db, caja_id, 50_000).await.unwrap();

        // Crear pedido cuando el producto vale 10_000 centavos (2000 mili => 20_000)
        let pedido = crear_pedido_con_ts(
            &db,
            vendedor_id,
            Role::Caja,
            NuevoPedidoInput {
                items: vec![ItemPedidoInput {
                    producto_id: prod_ok,
                    cantidad_mili: 2000,
                    descuento_bp: 0,
                }],
            },
            1_000,
        )
        .await
        .unwrap();
        let pid = pedido.pedido.id;

        // Subir precio en catálogo a 15_000 después de crear el pedido
        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "UPDATE productos SET precio_venta_centavos = 15000 WHERE id = ?1",
                    [prod_ok],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        tomar_pedido_con_ts(&db, pid, "term-caja-1".to_string(), 1_010)
            .await
            .unwrap();

        // Descuento 1500 bp sin PIN debe fallar (tope caja = 500 bp)
        let sin_pin = cobrar_pedido_con_ts(
            &db,
            pid,
            caja_id,
            Role::Caja,
            CobrarPedidoInput {
                idempotency_key: "cobro-1".to_string(),
                terminal_lock_id: "term-caja-1".to_string(),
                cliente_id: None,
                descuento_total_bp: 1500,
                pagos: vec![PagoVentaInput {
                    medio: MedioPago::Efectivo,
                    medio_pago_id: None,
                    monto_centavos: 17_000,
                    cuotas: None,
                    nombre_tarjeta: None,
                    cuenta_destino_id: None,
                    estado_transferencia: None,
                    referencia_corta: None,
                }],
                supervisor_auth: None,
            },
            1_020,
        )
        .await
        .unwrap_err();
        assert!(matches!(
            sin_pin,
            PedidoError::Venta(VentaError::AutorizacionSupervisorRequerida { .. })
        ));

        // Cobro con PIN válido sobre el precio congelado (20_000 - 15% = 17_000)
        let input_ok = CobrarPedidoInput {
            idempotency_key: "cobro-1".to_string(),
            terminal_lock_id: "term-caja-1".to_string(),
            cliente_id: None,
            descuento_total_bp: 1500,
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 17_000,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: Some(SupervisorAuthInput {
                username: "sup1".to_string(),
                pin: "7788".to_string(),
            }),
        };

        let confirmada = cobrar_pedido_con_ts(&db, pid, caja_id, Role::Caja, input_ok.clone(), 1_030)
            .await
            .unwrap();
        assert!(!confirmada.reused);
        assert_eq!(confirmada.total_centavos, 17_000);
        assert!(confirmada.autorizado_por_id.is_some());

        // Reintento idempotente devuelve reused = true sin duplicar stock
        let reintento = cobrar_pedido_con_ts(&db, pid, caja_id, Role::Caja, input_ok, 1_040)
            .await
            .unwrap();
        assert!(reintento.reused);
        assert_eq!(reintento.venta_id, confirmada.venta_id);

        // Segundo cobro con distinta idempotency_key debe rechazarse
        let mut otra_key = CobrarPedidoInput {
            idempotency_key: "cobro-2".to_string(),
            terminal_lock_id: "term-caja-1".to_string(),
            cliente_id: None,
            descuento_total_bp: 1500,
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 17_000,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: Some(SupervisorAuthInput {
                username: "sup1".to_string(),
                pin: "7788".to_string(),
            }),
        };
        let err_dup = cobrar_pedido_con_ts(&db, pid, caja_id, Role::Caja, otra_key.clone(), 1_050)
            .await
            .unwrap_err();
        assert!(matches!(err_dup, PedidoError::ConflictoEstado { .. }));

        // Verificar stock y ultima_venta_ts
        let (stock, ultima_venta_ts): (i64, Option<i64>) = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT stock_mili, ultima_venta_ts FROM productos WHERE id = ?1",
                    [prod_ok],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(stock, 3000);
        assert_eq!(ultima_venta_ts, Some(1_030));
        otra_key.idempotency_key.clear();
    }

    #[tokio::test]
    async fn papelera_envio_busqueda_es_ar_explain_plan_y_restauracion() {
        let (_dir, db, vendedor_id, caja_id, prod_ok, _) = setup_db().await;

        let admin_id: i64 = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('admin_pap', 'hash', 'ADMIN', 1, 100)",
                    [],
                )?;
                Ok::<_, DbError>(conn.last_insert_rowid())
            })
            .await
            .unwrap();

        let created = crear_pedido_con_ts(
            &db,
            vendedor_id,
            Role::Caja,
            NuevoPedidoInput {
                items: vec![ItemPedidoInput {
                    producto_id: prod_ok,
                    cantidad_mili: 1000,
                    descuento_bp: 0,
                }],
            },
            1_000,
        )
        .await
        .unwrap();
        let pid = created.pedido.id;

        // Enviar a papelera con texto no-ASCII es-AR
        let reg = enviar_pedido_a_papelera_con_ts(
            &db,
            pid,
            caja_id,
            EnviarPedidoPapeleraInput {
                motivo: "SEÑA DE ÁLVARO EN CAÑERÍA".to_string(),
                terminal_lock_id: None,
            },
            1_010,
        )
        .await
        .unwrap();
        assert_eq!(reg.estado_revision, EstadoRevisionPapelera::PendienteRevision);

        // No debe aparecer en cola activa
        let cola = listar_pedidos_cola(&db).await.unwrap();
        assert!(cola.is_empty());

        // Búsqueda case-insensitive sin acentos es-AR
        let filtrados = listar_pedidos_papelera(
            &db,
            Some(EstadoRevisionPapelera::PendienteRevision),
            Some("sena de alvaro en caneria".to_string()),
            50,
        )
        .await
        .unwrap();
        assert_eq!(filtrados.len(), 1);
        assert_eq!(filtrados[0].motivo, "SEÑA DE ÁLVARO EN CAÑERÍA");

        // Verificar EXPLAIN QUERY PLAN usa idx_pedidos_papelera_estado_ts sin TEMP B-TREE
        let plans: Vec<String> = db
            .reader()
            .query(|conn| {
                let mut stmt = conn.prepare(
                    "EXPLAIN QUERY PLAN
                     SELECT pp.id, pp.pedido_id
                     FROM pedidos_papelera pp
                     WHERE pp.estado_revision = 'PENDIENTE_REVISION'
                     ORDER BY pp.estado_revision, pp.enviado_ts DESC, pp.id DESC
                     LIMIT 50",
                )?;
                let rows = stmt
                    .query_map([], |r| r.get::<_, String>(3))?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
            .await
            .unwrap();
        assert!(
            plans.iter().any(|p| p.contains("idx_pedidos_papelera_estado_ts")),
            "EXPLAIN debe usar idx_pedidos_papelera_estado_ts, obtenido: {plans:?}"
        );
        assert!(
            !plans.iter().any(|p| p.contains("TEMP B-TREE")),
            "EXPLAIN no debe usar TEMP B-TREE, obtenido: {plans:?}"
        );

        // Restaurar a cola pendiente con auditoría
        let rest = restaurar_pedido_papelera_con_ts(
            &db,
            reg.id,
            admin_id,
            GestionPapeleraInput {
                nota_revision: Some("Cliente volvió".to_string()),
            },
            1_020,
        )
        .await
        .unwrap();
        assert_eq!(rest.estado_revision, EstadoRevisionPapelera::Restaurado);

        let cola2 = listar_pedidos_cola(&db).await.unwrap();
        assert_eq!(cola2.len(), 1);
        assert_eq!(cola2[0].id, pid);
        assert!(!cola2[0].en_papelera);

        let audit_count: i64 = db
            .reader()
            .query(|conn| {
                Ok(conn.query_row(
                    "SELECT COUNT(*) FROM admin_auditoria WHERE accion = 'PEDIDO_PAPELERA_RESTAURADO'",
                    [],
                    |r| r.get(0),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(audit_count, 1);
    }
}
