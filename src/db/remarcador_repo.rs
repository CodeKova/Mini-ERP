use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

use crate::db::caja_repo::with_savepoint;
use crate::db::{Database, DbError};
use crate::domain::money::{aplicar_remarcacion_bp_half_up, BasisPoints, Centavos};
use crate::domain::remarcador::{
    calcular_payload_hash_remarcacion, validar_porcentaje_remarcacion, ConfirmarRemarcacionInput,
    FiltroRemarcacion, RemarcacionConfirmada, RemarcacionHistorialItem, RemarcacionPreview,
    RemarcacionPreviewItem, RemarcadorError,
};

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn consultar_productos_filtrados(
    conn: &Connection,
    filtros: &FiltroRemarcacion,
) -> Result<Vec<(i64, String, i64)>, DbError> {
    let solo_activos = if filtros.solo_activos { 1_i64 } else { 0_i64 };
    let mut stmt = conn.prepare(
        "SELECT p.id, p.nombre, p.precio_venta_centavos
         FROM productos p
         WHERE (?1 = 0 OR p.activo = 1)
           AND (?2 IS NULL OR p.categoria_id = ?2)
           AND (?3 IS NULL OR p.marca_id = ?3)
           AND (?4 IS NULL OR EXISTS (
               SELECT 1
               FROM factura_compra_items fci
               JOIN facturas_compra fc ON fc.id = fci.factura_id
               WHERE fci.producto_id = p.id
                 AND fc.proveedor_id = ?4
                 AND fc.estado = 'ACTIVA'
           ))
         ORDER BY p.nombre ASC, p.id ASC",
    )?;

    let rows = stmt.query_map(
        params![
            solo_activos,
            filtros.rubro_id,
            filtros.marca_id,
            filtros.proveedor_id
        ],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

fn calcular_items_preview(
    productos: Vec<(i64, String, i64)>,
    porcentaje_bp: i64,
) -> Result<Vec<RemarcacionPreviewItem>, RemarcadorError> {
    let mut items = Vec::with_capacity(productos.len());
    for (producto_id, nombre, precio_actual) in productos {
        let precio_nuevo = aplicar_remarcacion_bp_half_up(
            Centavos(precio_actual),
            BasisPoints(porcentaje_bp),
        )?;
        items.push(RemarcacionPreviewItem {
            producto_id,
            nombre,
            precio_actual_centavos: precio_actual,
            precio_nuevo_centavos: precio_nuevo.0,
            variacion_centavos: precio_nuevo.0 - precio_actual,
        });
    }
    Ok(items)
}

/// Calcula la vista previa de remarcación en `DbReader` (`query_only = ON`) sin mutar estado.
pub async fn previsualizar_remarcacion(
    db: &Database,
    porcentaje_bp: i64,
    filtros: FiltroRemarcacion,
) -> Result<RemarcacionPreview, RemarcadorError> {
    validar_porcentaje_remarcacion(porcentaje_bp)?;

    let filtros_clone = filtros.clone();
    let productos = db
        .reader()
        .query(move |conn| consultar_productos_filtrados(conn, &filtros_clone))
        .await?;

    let items = calcular_items_preview(productos, porcentaje_bp)?;
    let cantidad_productos = items.len();

    Ok(RemarcacionPreview {
        porcentaje_bp,
        filtros,
        cantidad_productos,
        items,
    })
}

/// Confirma atómicamente una remarcación masiva en `DbWriter` (`BEGIN IMMEDIATE`) con idempotencia estricta.
pub async fn confirmar_remarcacion(
    db: &Database,
    usuario_id: i64,
    input: ConfirmarRemarcacionInput,
) -> Result<RemarcacionConfirmada, RemarcadorError> {
    validar_porcentaje_remarcacion(input.porcentaje_bp)?;
    let key = input.idempotency_key.trim().to_string();
    if key.is_empty() {
        return Err(RemarcadorError::IdempotencyKeyInvalida(
            "la clave de idempotencia no puede estar vacía".to_string(),
        ));
    }
    let motivo = input.motivo.trim().to_string();
    if motivo.is_empty() {
        return Err(RemarcadorError::MotivoInvalido(
            "el motivo es obligatorio".to_string(),
        ));
    }

    let payload_hash =
        calcular_payload_hash_remarcacion(input.porcentaje_bp, &input.filtros, &motivo);
    let filtros_json = serde_json::to_string(&input.filtros).unwrap_or_else(|_| "{}".to_string());
    let porcentaje_bp = input.porcentaje_bp;
    let filtros = input.filtros;

    let res: RemarcacionConfirmada = db
        .writer()
        .execute(move |conn| {
            with_savepoint(
                conn,
                "sp_confirmar_remarcacion",
                |c| -> Result<RemarcacionConfirmada, RemarcadorError> {
                    let existing: Option<(i64, String, i64, String)> = c
                        .query_row(
                            "SELECT id, payload_hash, porcentaje_bp, motivo
                             FROM remarcaciones
                             WHERE idempotency_key = ?1",
                            [key.as_str()],
                            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                        )
                        .optional()
                        .map_err(DbError::from)?;

                    if let Some((rem_id, stored_hash, stored_bp, stored_motivo)) = existing {
                        if stored_hash != payload_hash {
                            return Err(RemarcadorError::ConflictoIdempotencia);
                        }

                        let mut stmt = c
                            .prepare(
                                "SELECT ri.producto_id, p.nombre, ri.precio_anterior_centavos, ri.precio_nuevo_centavos
                                 FROM remarcacion_items ri
                                 JOIN productos p ON p.id = ri.producto_id
                                 WHERE ri.remarcacion_id = ?1
                                 ORDER BY ri.id ASC",
                            )
                            .map_err(DbError::from)?;
                        let items: Vec<RemarcacionPreviewItem> = stmt
                            .query_map([rem_id], |r| {
                                let act: i64 = r.get(2)?;
                                let nvo: i64 = r.get(3)?;
                                Ok(RemarcacionPreviewItem {
                                    producto_id: r.get(0)?,
                                    nombre: r.get(1)?,
                                    precio_actual_centavos: act,
                                    precio_nuevo_centavos: nvo,
                                    variacion_centavos: nvo - act,
                                })
                            })
                            .map_err(DbError::from)?
                            .collect::<Result<Vec<_>, _>>()
                            .map_err(DbError::from)?;

                        return Ok(RemarcacionConfirmada {
                            remarcacion_id: rem_id,
                            idempotency_key: key,
                            reutilizada: true,
                            porcentaje_bp: stored_bp,
                            motivo: stored_motivo,
                            cantidad_productos: items.len(),
                            items,
                        });
                    }

                    let productos = consultar_productos_filtrados(c, &filtros)?;
                    if productos.is_empty() {
                        return Err(RemarcadorError::SinProductosAfectados);
                    }

                    let items = calcular_items_preview(productos, porcentaje_bp)?;

                    let ts = now_ts();
                    c.execute(
                        "INSERT INTO remarcaciones (
                            idempotency_key, payload_hash, porcentaje_bp, filtros_json,
                            motivo, cantidad_productos, usuario_id, creado_ts
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                        params![
                            key,
                            payload_hash,
                            porcentaje_bp,
                            filtros_json,
                            motivo,
                            items.len() as i64,
                            usuario_id,
                            ts
                        ],
                    )
                    .map_err(DbError::from)?;
                    let remarcacion_id = c.last_insert_rowid();

                    for item in &items {
                        c.execute(
                            "UPDATE productos SET precio_venta_centavos = ?1 WHERE id = ?2",
                            params![item.precio_nuevo_centavos, item.producto_id],
                        )
                        .map_err(DbError::from)?;
                        c.execute(
                            "INSERT INTO remarcacion_items (
                                remarcacion_id, producto_id, precio_anterior_centavos, precio_nuevo_centavos
                             ) VALUES (?1, ?2, ?3, ?4)",
                            params![
                                remarcacion_id,
                                item.producto_id,
                                item.precio_actual_centavos,
                                item.precio_nuevo_centavos
                            ],
                        )
                        .map_err(DbError::from)?;
                    }

                    Ok(RemarcacionConfirmada {
                        remarcacion_id,
                        idempotency_key: key,
                        reutilizada: false,
                        porcentaje_bp,
                        motivo,
                        cantidad_productos: items.len(),
                        items,
                    })
                },
            )
        })
        .await??;

    Ok(res)
}

pub async fn listar_historial_remarcaciones(
    db: &Database,
    limit: usize,
) -> Result<Vec<RemarcacionHistorialItem>, RemarcadorError> {
    let lim = limit.clamp(1, 100) as i64;
    db.reader()
        .query(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, porcentaje_bp, motivo, cantidad_productos, usuario_id, creado_ts
                 FROM remarcaciones
                 ORDER BY id DESC
                 LIMIT ?1",
            )?;
            let rows = stmt.query_map([lim], |r| {
                Ok(RemarcacionHistorialItem {
                    id: r.get(0)?,
                    porcentaje_bp: r.get(1)?,
                    motivo: r.get(2)?,
                    cantidad_productos: r.get(3)?,
                    usuario_id: r.get(4)?,
                    creado_ts: r.get(5)?,
                })
            })?;
            let mut out = Vec::new();
            for r in rows {
                out.push(r?);
            }
            Ok(out)
        })
        .await
        .map_err(RemarcadorError::Db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::create_user;
    use crate::db::catalogo_repo::crear_categoria;
    use crate::domain::catalogo::{normalizar_texto_busqueda, NuevaCategoriaInput, TipoCategoria};
    use tempfile::TempDir;

    #[tokio::test]
    async fn preview_confirmacion_idempotencia_y_conflicto() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("rem.db"), 5000).unwrap();
        let admin_id = create_user(&db, "admin_rem", "Pass#1234", None, Role::Admin)
            .await
            .unwrap();
        let rubro = crear_categoria(
            &db,
            NuevaCategoriaInput {
                nombre: "Medición".to_string(),
                tipo: TipoCategoria::Rubro,
            },
        )
        .await
        .unwrap();

        let pid = db
            .writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO productos (categoria_id, nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, precio_venta_centavos, activo, creado_ts)
                     VALUES (?1, 'Cinta 5m', ?2, 'UN', 0, 1000, 4850, 1, 1700000000)",
                    params![rubro.id, normalizar_texto_busqueda("Cinta 5m")],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .unwrap();

        let filtros = FiltroRemarcacion {
            rubro_id: Some(rubro.id),
            marca_id: None,
            proveedor_id: None,
            solo_activos: true,
        };

        let prev = previsualizar_remarcacion(&db, 1000, filtros.clone())
            .await
            .unwrap();
        assert_eq!(prev.cantidad_productos, 1);
        assert_eq!(prev.items[0].precio_nuevo_centavos, 5300);

        let precio_sin_mutar: i64 = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT precio_venta_centavos FROM productos WHERE id = ?1",
                    [pid],
                    |r| r.get(0),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(precio_sin_mutar, 4850);

        let conf = confirmar_remarcacion(
            &db,
            admin_id,
            ConfirmarRemarcacionInput {
                idempotency_key: "key-rem-1".to_string(),
                porcentaje_bp: 1000,
                filtros: filtros.clone(),
                motivo: "Ajuste lista".to_string(),
            },
        )
        .await
        .unwrap();
        assert!(!conf.reutilizada);
        assert_eq!(conf.items[0].precio_nuevo_centavos, 5300);

        // Reintento idéntico
        let reintento = confirmar_remarcacion(
            &db,
            admin_id,
            ConfirmarRemarcacionInput {
                idempotency_key: "key-rem-1".to_string(),
                porcentaje_bp: 1000,
                filtros: filtros.clone(),
                motivo: "Ajuste lista".to_string(),
            },
        )
        .await
        .unwrap();
        assert!(reintento.reutilizada);
        assert_eq!(reintento.remarcacion_id, conf.remarcacion_id);

        // Conflicto con otro porcentaje
        let conflicto = confirmar_remarcacion(
            &db,
            admin_id,
            ConfirmarRemarcacionInput {
                idempotency_key: "key-rem-1".to_string(),
                porcentaje_bp: 2000,
                filtros,
                motivo: "Ajuste lista".to_string(),
            },
        )
        .await;
        assert!(matches!(conflicto, Err(RemarcadorError::ConflictoIdempotencia)));
    }
}
