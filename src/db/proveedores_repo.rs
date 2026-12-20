use rusqlite::{params, OptionalExtension};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::db::caja_repo::with_savepoint;
use crate::db::{Database, DbError};
use crate::domain::catalogo::normalizar_texto_busqueda;
use crate::domain::compras::{
    calcular_payload_hash_pago_proveedor, normalizar_campo_opcional, validar_email_opcional,
    ActualizarProveedorInput, AsignarCodigoProveedorResponse, ComparativaProveedorItem,
    ComprasError, EstadoFacturaCompra, MedioPagoProveedor, NuevoPagoProveedorInput,
    NuevoProveedorInput, PagoProveedorConfirmado, ProveedorProductoItem, ProveedorResumen,
    TipoComprobanteCompra,
};
use crate::domain::money::{calcular_costo_aterrizado, BasisPoints, Centavos};

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn row_to_proveedor(r: &rusqlite::Row<'_>) -> rusqlite::Result<ProveedorResumen> {
    Ok(ProveedorResumen {
        id: r.get(0)?,
        razon_social: r.get(1)?,
        cuit: r.get(2)?,
        telefono: r.get(3)?,
        email: r.get(4)?,
        direccion: r.get(5)?,
        contacto_nombre: r.get(6)?,
        notas: r.get(7)?,
        activo: r.get::<_, i64>(8)? == 1,
        creado_ts: r.get(9)?,
    })
}

pub async fn crear_proveedor(
    db: &Database,
    input: NuevoProveedorInput,
) -> Result<ProveedorResumen, ComprasError> {
    let razon_social = input.razon_social.trim().to_string();
    if razon_social.is_empty() {
        return Err(ComprasError::ProveedorInvalido(
            "la razón social es obligatoria".to_string(),
        ));
    }
    let cuit = normalizar_campo_opcional(input.cuit);
    let telefono = normalizar_campo_opcional(input.telefono);
    let email = validar_email_opcional(input.email)?;
    let direccion = normalizar_campo_opcional(input.direccion);
    let contacto_nombre = normalizar_campo_opcional(input.contacto_nombre);
    let notas = normalizar_campo_opcional(input.notas);

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_crear_proveedor", |conn| {
                if let Some(ref c) = cuit {
                    let exists: bool = conn
                        .query_row(
                            "SELECT EXISTS(SELECT 1 FROM proveedores WHERE cuit = ?1)",
                            [c],
                            |r| r.get(0),
                        )
                        .map_err(DbError::from)?;
                    if exists {
                        return Err(ComprasError::CuitDuplicado(c.clone()));
                    }
                }

                let ts = now_ts();
                conn.execute(
                    "INSERT INTO proveedores (razon_social, cuit, telefono, email, direccion, contacto_nombre, notas, activo, creado_ts)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)",
                    params![razon_social, cuit, telefono, email, direccion, contacto_nombre, notas, ts],
                )
                .map_err(DbError::from)?;

                let id = conn.last_insert_rowid();
                Ok(ProveedorResumen {
                    id,
                    razon_social,
                    cuit,
                    telefono,
                    email,
                    direccion,
                    contacto_nombre,
                    notas,
                    activo: true,
                    creado_ts: ts,
                })
            })
        })
        .await?
}

pub async fn editar_proveedor(
    db: &Database,
    proveedor_id: i64,
    input: ActualizarProveedorInput,
) -> Result<ProveedorResumen, ComprasError> {
    let razon_social = input.razon_social.trim().to_string();
    if razon_social.is_empty() {
        return Err(ComprasError::ProveedorInvalido(
            "la razón social es obligatoria".to_string(),
        ));
    }
    let cuit = normalizar_campo_opcional(input.cuit);
    let telefono = normalizar_campo_opcional(input.telefono);
    let email = validar_email_opcional(input.email)?;
    let direccion = normalizar_campo_opcional(input.direccion);
    let contacto_nombre = normalizar_campo_opcional(input.contacto_nombre);
    let notas = normalizar_campo_opcional(input.notas);

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_editar_proveedor", |conn| {
                let meta: Option<(bool, i64)> = conn
                    .query_row(
                        "SELECT activo = 1, creado_ts FROM proveedores WHERE id = ?1",
                        [proveedor_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;
                let Some((activo, creado_ts)) = meta else {
                    return Err(ComprasError::ProveedorNoEncontrado(proveedor_id));
                };

                if let Some(ref c) = cuit {
                    let exists: bool = conn
                        .query_row(
                            "SELECT EXISTS(SELECT 1 FROM proveedores WHERE cuit = ?1 AND id != ?2)",
                            params![c, proveedor_id],
                            |r| r.get(0),
                        )
                        .map_err(DbError::from)?;
                    if exists {
                        return Err(ComprasError::CuitDuplicado(c.clone()));
                    }
                }

                conn.execute(
                    "UPDATE proveedores
                     SET razon_social = ?1, cuit = ?2, telefono = ?3, email = ?4,
                         direccion = ?5, contacto_nombre = ?6, notas = ?7
                     WHERE id = ?8",
                    params![
                        razon_social,
                        cuit,
                        telefono,
                        email,
                        direccion,
                        contacto_nombre,
                        notas,
                        proveedor_id
                    ],
                )
                .map_err(DbError::from)?;

                Ok(ProveedorResumen {
                    id: proveedor_id,
                    razon_social,
                    cuit,
                    telefono,
                    email,
                    direccion,
                    contacto_nombre,
                    notas,
                    activo,
                    creado_ts,
                })
            })
        })
        .await?
}

pub async fn listar_proveedores(db: &Database) -> Result<Vec<ProveedorResumen>, ComprasError> {
    listar_proveedores_filtrado(db, None).await
}

/// Lista proveedores con filtro opcional `q` normalizado en Rust para `es-AR` (`Ñ`, `Á`, `É`).
pub async fn listar_proveedores_filtrado(
    db: &Database,
    filtro: Option<&str>,
) -> Result<Vec<ProveedorResumen>, ComprasError> {
    let q_norm = filtro
        .map(normalizar_texto_busqueda)
        .filter(|s| !s.is_empty());

    db.reader()
        .query(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, razon_social, cuit, telefono, email, direccion, contacto_nombre, notas, activo, creado_ts
                 FROM proveedores
                 ORDER BY razon_social ASC, id ASC",
            )?;
            let rows = stmt
                .query_map([], row_to_proveedor)?
                .collect::<Result<Vec<_>, _>>()?;

            let Some(ref q) = q_norm else {
                return Ok(rows);
            };
            let filtered = rows
                .into_iter()
                .filter(|p| {
                    normalizar_texto_busqueda(&p.razon_social).contains(q)
                        || p.cuit
                            .as_deref()
                            .map(|c| normalizar_texto_busqueda(c).contains(q))
                            .unwrap_or(false)
                        || p.contacto_nombre
                            .as_deref()
                            .map(|c| normalizar_texto_busqueda(c).contains(q))
                            .unwrap_or(false)
                        || p.email
                            .as_deref()
                            .map(|e| normalizar_texto_busqueda(e).contains(q))
                            .unwrap_or(false)
                })
                .collect();
            Ok(filtered)
        })
        .await
        .map_err(ComprasError::from)
}

pub async fn listar_productos_por_proveedor(
    db: &Database,
    proveedor_id: i64,
) -> Result<Vec<ProveedorProductoItem>, ComprasError> {
    db.reader()
        .query(move |conn| {
            let existe: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM proveedores WHERE id = ?1)",
                [proveedor_id],
                |r| r.get(0),
            )?;
            if !existe {
                return Ok(Err(ComprasError::ProveedorNoEncontrado(proveedor_id)));
            }

            let mut stmt = conn.prepare(
                "SELECT p.id,
                        p.nombre,
                        (SELECT pc.codigo FROM producto_codigos pc WHERE pc.producto_id = p.id ORDER BY pc.codigo ASC LIMIT 1),
                        p.precio_venta_centavos,
                        p.activo,
                        pp.creado_ts
                 FROM producto_proveedores pp
                 JOIN productos p ON p.id = pp.producto_id
                 WHERE pp.proveedor_id = ?1
                 ORDER BY pp.creado_ts DESC, pp.producto_id ASC",
            )?;
            let rows = stmt
                .query_map([proveedor_id], |r| {
                    Ok(ProveedorProductoItem {
                        producto_id: r.get(0)?,
                        nombre: r.get(1)?,
                        primer_codigo: r.get(2)?,
                        precio_venta_centavos: r.get(3)?,
                        activo: r.get::<_, i64>(4)? == 1,
                        creado_ts: r.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(Ok(rows))
        })
        .await?
}

/// Asigna de forma idempotente un producto (resuelto por código exacto) a un proveedor.
pub async fn asignar_producto_por_codigo(
    db: &Database,
    proveedor_id: i64,
    codigo_raw: &str,
) -> Result<AsignarCodigoProveedorResponse, ComprasError> {
    let codigo = codigo_raw.trim().to_string();
    if codigo.is_empty() {
        return Err(ComprasError::DatosInvalidos(
            "el código a escanear es obligatorio".to_string(),
        ));
    }

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_asignar_prod_proveedor", |conn| {
                let prov_existe: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM proveedores WHERE id = ?1 AND activo = 1)",
                        [proveedor_id],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                if !prov_existe {
                    return Err(ComprasError::ProveedorNoEncontrado(proveedor_id));
                }

                let prod_row: Option<(i64, String, String)> = conn
                    .query_row(
                        "SELECT p.id, p.nombre, pc.codigo
                         FROM producto_codigos pc
                         JOIN productos p ON p.id = pc.producto_id
                         WHERE UPPER(pc.codigo) = UPPER(?1) AND p.activo = 1
                         LIMIT 1",
                        [&codigo],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let Some((producto_id, nombre, codigo_canonico)) = prod_row else {
                    return Err(ComprasError::CodigoNoDisponible(codigo));
                };

                let ya_asignado: bool = conn
                    .query_row(
                        "SELECT EXISTS(
                            SELECT 1 FROM producto_proveedores
                            WHERE producto_id = ?1 AND proveedor_id = ?2
                        )",
                        params![producto_id, proveedor_id],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;

                if !ya_asignado {
                    conn.execute(
                        "INSERT INTO producto_proveedores (producto_id, proveedor_id, creado_ts)
                         VALUES (?1, ?2, ?3)",
                        params![producto_id, proveedor_id, now_ts()],
                    )
                    .map_err(DbError::from)?;
                }

                Ok(AsignarCodigoProveedorResponse {
                    proveedor_id,
                    producto_id,
                    nombre,
                    codigo: codigo_canonico,
                    ya_asignado,
                })
            })
        })
        .await?
}

pub async fn desvincular_producto_proveedor(
    db: &Database,
    proveedor_id: i64,
    producto_id: i64,
) -> Result<bool, ComprasError> {
    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_desvincular_prod_proveedor", |conn| {
                let prov_existe: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM proveedores WHERE id = ?1)",
                        [proveedor_id],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                if !prov_existe {
                    return Err(ComprasError::ProveedorNoEncontrado(proveedor_id));
                }

                let deleted = conn
                    .execute(
                        "DELETE FROM producto_proveedores
                         WHERE proveedor_id = ?1 AND producto_id = ?2",
                        params![proveedor_id, producto_id],
                    )
                    .map_err(DbError::from)?;
                Ok(deleted > 0)
            })
        })
        .await?
}

pub async fn actualizar_ganancia_objetivo_producto(
    db: &Database,
    producto_id: i64,
    ganancia_objetivo_bp: i64,
) -> Result<(), ComprasError> {
    if ganancia_objetivo_bp < 0 {
        return Err(ComprasError::DatosInvalidos(
            "ganancia_objetivo_bp no puede ser negativo".to_string(),
        ));
    }

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_ganancia_objetivo", |conn| {
                let updated = conn
                    .execute(
                        "UPDATE productos SET ganancia_objetivo_bp = ?1 WHERE id = ?2 AND activo = 1",
                        params![ganancia_objetivo_bp, producto_id],
                    )
                    .map_err(DbError::from)?;
                if updated == 0 {
                    return Err(ComprasError::ProductoNoEncontrado(producto_id));
                }
                Ok(())
            })
        })
        .await?
}

/// Registra un pago idempotente a proveedor, con impacto opcional en `Turno de Caja` abierto.
pub async fn registrar_pago_proveedor(
    db: &Database,
    actor_user_id: i64,
    input: NuevoPagoProveedorInput,
) -> Result<PagoProveedorConfirmado, ComprasError> {
    let idempotency_key = input.idempotency_key.trim().to_string();
    if idempotency_key.is_empty() {
        return Err(ComprasError::IdempotencyKeyVacio);
    }
    if input.monto_centavos <= 0 {
        return Err(ComprasError::DatosInvalidos(
            "el monto del pago debe ser mayor a cero".to_string(),
        ));
    }

    let payload_hash = calcular_payload_hash_pago_proveedor(&input);

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_pago_proveedor", |conn| {
                // 1. Verificar idempotencia
                let existing: Option<(i64, i64, i64, String, String, Option<i64>)> = conn
                    .query_row(
                        "SELECT id, factura_id, monto_centavos, medio, payload_hash, caja_movimiento_id
                         FROM proveedor_pagos
                         WHERE idempotency_key = ?1",
                        [&idempotency_key],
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

                if let Some((
                    pago_id,
                    factura_id,
                    monto_centavos,
                    medio_str,
                    existing_hash,
                    caja_movimiento_id,
                )) = existing
                {
                    if existing_hash != payload_hash {
                        return Err(ComprasError::IdempotencyConflict);
                    }
                    let saldo_restante: i64 = conn
                        .query_row(
                            "SELECT saldo_pendiente_centavos FROM facturas_compra WHERE id = ?1",
                            [factura_id],
                            |r| r.get(0),
                        )
                        .map_err(DbError::from)?;
                    let medio = MedioPagoProveedor::parse(&medio_str).ok_or_else(|| {
                        ComprasError::DatosInvalidos(format!("medio inválido en DB: {medio_str}"))
                    })?;
                    return Ok(PagoProveedorConfirmado {
                        pago_id,
                        factura_id,
                        idempotency_key,
                        monto_centavos,
                        medio,
                        saldo_pendiente_restante_centavos: saldo_restante,
                        caja_movimiento_id,
                        reused: true,
                    });
                }

                // 2. Validar factura activa y saldo
                let factura_row: Option<(String, i64, String)> = conn
                    .query_row(
                        "SELECT estado, saldo_pendiente_centavos, nro_comp
                         FROM facturas_compra
                         WHERE id = ?1",
                        [input.factura_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let (estado_str, saldo_pendiente, nro_comp) =
                    factura_row.ok_or(ComprasError::FacturaNoEncontrada(input.factura_id))?;

                if EstadoFacturaCompra::parse(&estado_str) != Some(EstadoFacturaCompra::Activa) {
                    return Err(ComprasError::FacturaYaAnulada(input.factura_id));
                }

                if input.monto_centavos > saldo_pendiente {
                    return Err(ComprasError::MontoSuperaSaldo {
                        monto: input.monto_centavos,
                        saldo: saldo_pendiente,
                    });
                }

                let ts = now_ts();

                // 3. Impacto opcional en Turno de Caja abierto
                let caja_movimiento_id = if input.descontar_de_caja {
                    if input.medio != MedioPagoProveedor::Efectivo {
                        return Err(ComprasError::DescuentoCajaRequiereEfectivo);
                    }
                    let turno_id: Option<i64> = conn
                        .query_row(
                            "SELECT id FROM caja_turnos WHERE usuario_id = ?1 AND estado = 'ABIERTO'",
                            [actor_user_id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(DbError::from)?;
                    let turno_id = turno_id.ok_or(ComprasError::TurnoCajaRequerido)?;
                    let motivo = format!("Pago factura proveedor #{nro_comp}");
                    conn.execute(
                        "INSERT INTO caja_movimientos (turno_id, tipo, monto_centavos, motivo, usuario_id, creado_ts)
                         VALUES (?1, 'RETIRO', ?2, ?3, ?4, ?5)",
                        params![turno_id, input.monto_centavos, motivo, actor_user_id, ts],
                    )
                    .map_err(DbError::from)?;
                    Some(conn.last_insert_rowid())
                } else {
                    None
                };

                // 4. Insertar pago y descontar saldo pendiente atómicamente
                conn.execute(
                    "INSERT INTO proveedor_pagos (
                        factura_id, monto_centavos, medio, usuario_id, creado_ts,
                        idempotency_key, payload_hash, caja_movimiento_id
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        input.factura_id,
                        input.monto_centavos,
                        input.medio.as_str(),
                        actor_user_id,
                        ts,
                        idempotency_key,
                        payload_hash,
                        caja_movimiento_id
                    ],
                )
                .map_err(DbError::from)?;
                let pago_id = conn.last_insert_rowid();

                conn.execute(
                    "UPDATE facturas_compra
                     SET saldo_pendiente_centavos = saldo_pendiente_centavos - ?1
                     WHERE id = ?2",
                    params![input.monto_centavos, input.factura_id],
                )
                .map_err(DbError::from)?;

                let saldo_restante = saldo_pendiente - input.monto_centavos;
                Ok(PagoProveedorConfirmado {
                    pago_id,
                    factura_id: input.factura_id,
                    idempotency_key,
                    monto_centavos: input.monto_centavos,
                    medio: input.medio,
                    saldo_pendiente_restante_centavos: saldo_restante,
                    caja_movimiento_id,
                    reused: false,
                })
            })
        })
        .await?
}

/// Compara proveedores para un producto ordenando ascendentemente por `Costo Aterrizado`.
pub async fn comparar_proveedores_por_producto(
    db: &Database,
    producto_id: i64,
) -> Result<Vec<ComparativaProveedorItem>, ComprasError> {
    db.reader()
        .query(move |conn| {
            let existe_producto: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM productos WHERE id = ?1 AND activo = 1)",
                [producto_id],
                |r| r.get(0),
            )?;
            if !existe_producto {
                return Ok(Err(ComprasError::ProductoNoEncontrado(producto_id)));
            }

            let mut stmt = conn.prepare(
                "SELECT p.id, p.razon_social, fc.id, fc.tipo_comp, fc.nro_comp,
                        fci.costo_neto_centavos, fci.flete_bp, fci.iva_bp, fc.creado_ts
                 FROM factura_compra_items fci
                 JOIN facturas_compra fc ON fc.id = fci.factura_id
                 JOIN proveedores p ON p.id = fc.proveedor_id
                 WHERE fci.producto_id = ?1 AND fc.estado = 'ACTIVA'
                 ORDER BY fc.creado_ts DESC, fc.id DESC, fci.id DESC",
            )?;

            let mut vistos = HashSet::new();
            let mut items = Vec::new();
            let mut rows = stmt.query([producto_id])?;
            while let Some(r) = rows.next()? {
                let proveedor_id: i64 = r.get(0)?;
                if !vistos.insert(proveedor_id) {
                    continue;
                }
                let razon_social: String = r.get(1)?;
                let factura_id: i64 = r.get(2)?;
                let tipo_str: String = r.get(3)?;
                let nro_comp: String = r.get(4)?;
                let costo_neto_centavos: i64 = r.get(5)?;
                let flete_bp: i64 = r.get(6)?;
                let iva_bp: i64 = r.get(7)?;
                let ultima_compra_ts: i64 = r.get(8)?;

                let tipo_comp = match TipoComprobanteCompra::parse(&tipo_str) {
                    Some(t) => t,
                    None => {
                        return Ok(Err(ComprasError::DatosInvalidos(format!(
                            "tipo_comp inválido en DB: {tipo_str}"
                        ))));
                    }
                };
                let costo_aterrizado = match calcular_costo_aterrizado(
                    Centavos(costo_neto_centavos),
                    BasisPoints(flete_bp),
                    BasisPoints(iva_bp),
                ) {
                    Ok(c) => c.0,
                    Err(e) => return Ok(Err(ComprasError::Money(e))),
                };

                items.push(ComparativaProveedorItem {
                    proveedor_id,
                    razon_social,
                    factura_id,
                    tipo_comp,
                    nro_comp,
                    costo_neto_centavos,
                    flete_bp,
                    iva_bp,
                    costo_aterrizado_centavos: costo_aterrizado,
                    ultima_compra_ts,
                });
            }

            items.sort_by(|a, b| {
                a.costo_aterrizado_centavos
                    .cmp(&b.costo_aterrizado_centavos)
                    .then_with(|| b.ultima_compra_ts.cmp(&a.ultima_compra_ts))
            });

            Ok(Ok(items))
        })
        .await?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::create_user;
    use crate::db::caja_repo::abrir_turno;
    use crate::db::Database;
    use tempfile::TempDir;

    async fn setup_db() -> (TempDir, Database, i64, i64) {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("prov.db"), 5000).unwrap();
        let admin_id = create_user(&db, "admin_p", "secret123", None, Role::Admin)
            .await
            .unwrap();
        let prod_id = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, costo_neto_centavos, precio_venta_centavos, creado_ts)
                     VALUES ('Tornillo', 'tornillo', 1000, 8000, 10000, 1000)",
                    [],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .unwrap();
        (dir, db, admin_id, prod_id)
    }

    #[tokio::test]
    async fn alta_listado_proveedores_y_ganancia_objetivo() {
        let (_dir, db, _admin_id, prod_id) = setup_db().await;

        let prov = crear_proveedor(
            &db,
            NuevoProveedorInput {
                razon_social: "Distribuidora Alfa".to_string(),
                cuit: Some("30-11111111-1".to_string()),
                telefono: Some("11-4000-0000".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(prov.razon_social, "Distribuidora Alfa");

        let dup = crear_proveedor(
            &db,
            NuevoProveedorInput {
                razon_social: "Otra".to_string(),
                cuit: Some("30-11111111-1".to_string()),
                ..Default::default()
            },
        )
        .await;
        assert!(matches!(dup, Err(ComprasError::CuitDuplicado(_))));

        let lista = listar_proveedores(&db).await.unwrap();
        assert_eq!(lista.len(), 1);

        actualizar_ganancia_objetivo_producto(&db, prod_id, 3500)
            .await
            .unwrap();
        let bp: i64 = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT ganancia_objetivo_bp FROM productos WHERE id = ?1",
                    [prod_id],
                    |r| r.get(0),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(bp, 3500);
    }

    #[tokio::test]
    async fn pagos_proveedor_con_y_sin_caja_idempotencia_y_comparador() {
        let (_dir, db, admin_id, prod_id) = setup_db().await;

        let alfa = crear_proveedor(
            &db,
            NuevoProveedorInput {
                razon_social: "Alfa".to_string(),
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let beta = crear_proveedor(
            &db,
            NuevoProveedorInput {
                razon_social: "Beta".to_string(),
                ..Default::default()
            },
        )
        .await
        .unwrap();

        let factura_id = db
            .writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO facturas_compra (idempotency_key, proveedor_id, tipo_comp, nro_comp, percepciones_centavos, total_centavos, saldo_pendiente_centavos, estado, usuario_id, creado_ts, payload_hash)
                     VALUES ('f-1', ?1, 'A', '0001-00000001', 0, 100000, 100000, 'ACTIVA', ?2, 1000, 'h1')",
                    params![alfa.id, admin_id],
                )?;
                let f1 = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO factura_compra_items (factura_id, producto_id, cantidad_bultos, unidades_por_bulto, costo_neto_centavos, iva_bp, flete_bp, ganancia_bp, precio_final_centavos)
                     VALUES (?1, ?2, 1, 1, 10000, 2100, 1500, 3000, 18100)",
                    params![f1, prod_id],
                )?;

                conn.execute(
                    "INSERT INTO facturas_compra (idempotency_key, proveedor_id, tipo_comp, nro_comp, percepciones_centavos, total_centavos, saldo_pendiente_centavos, estado, usuario_id, creado_ts, payload_hash)
                     VALUES ('f-2', ?1, 'A', '0001-00000002', 0, 100000, 100000, 'ACTIVA', ?2, 1001, 'h2')",
                    params![beta.id, admin_id],
                )?;
                let f2 = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO factura_compra_items (factura_id, producto_id, cantidad_bultos, unidades_por_bulto, costo_neto_centavos, iva_bp, flete_bp, ganancia_bp, precio_final_centavos)
                     VALUES (?1, ?2, 1, 1, 10500, 2100, 0, 3000, 16500)",
                    params![f2, prod_id],
                )?;
                Ok(f1)
            })
            .await
            .unwrap();

        // Comparador: Beta (12705) antes que Alfa (13915)
        let comp = comparar_proveedores_por_producto(&db, prod_id).await.unwrap();
        assert_eq!(comp.len(), 2);
        assert_eq!(comp[0].razon_social, "Beta");
        assert_eq!(comp[0].costo_aterrizado_centavos, 12705);
        assert_eq!(comp[1].razon_social, "Alfa");
        assert_eq!(comp[1].costo_aterrizado_centavos, 13915);

        // Pago sin descontar de caja
        let p1 = registrar_pago_proveedor(
            &db,
            admin_id,
            NuevoPagoProveedorInput {
                idempotency_key: "pago-1".to_string(),
                factura_id,
                monto_centavos: 40_000,
                medio: MedioPagoProveedor::Transferencia,
                descontar_de_caja: false,
            },
        )
        .await
        .unwrap();
        assert_eq!(p1.saldo_pendiente_restante_centavos, 60_000);
        assert!(p1.caja_movimiento_id.is_none());

        // Reintento idempotente
        let p1_rep = registrar_pago_proveedor(
            &db,
            admin_id,
            NuevoPagoProveedorInput {
                idempotency_key: "pago-1".to_string(),
                factura_id,
                monto_centavos: 40_000,
                medio: MedioPagoProveedor::Transferencia,
                descontar_de_caja: false,
            },
        )
        .await
        .unwrap();
        assert!(p1_rep.reused);
        assert_eq!(p1_rep.saldo_pendiente_restante_centavos, 60_000);

        // Pago descontando de caja sin turno -> TurnoCajaRequerido
        let sin_turno = registrar_pago_proveedor(
            &db,
            admin_id,
            NuevoPagoProveedorInput {
                idempotency_key: "pago-2".to_string(),
                factura_id,
                monto_centavos: 20_000,
                medio: MedioPagoProveedor::Efectivo,
                descontar_de_caja: true,
            },
        )
        .await;
        assert!(matches!(sin_turno, Err(ComprasError::TurnoCajaRequerido)));

        // Abrir turno y pagar en efectivo descontando de caja
        abrir_turno(&db, admin_id, 50_000).await.unwrap();
        let p2 = registrar_pago_proveedor(
            &db,
            admin_id,
            NuevoPagoProveedorInput {
                idempotency_key: "pago-2".to_string(),
                factura_id,
                monto_centavos: 20_000,
                medio: MedioPagoProveedor::Efectivo,
                descontar_de_caja: true,
            },
        )
        .await
        .unwrap();
        assert_eq!(p2.saldo_pendiente_restante_centavos, 40_000);
        assert!(p2.caja_movimiento_id.is_some());

        // Sobrepago rechazado
        let sobre = registrar_pago_proveedor(
            &db,
            admin_id,
            NuevoPagoProveedorInput {
                idempotency_key: "pago-3".to_string(),
                factura_id,
                monto_centavos: 50_000,
                medio: MedioPagoProveedor::Transferencia,
                descontar_de_caja: false,
            },
        )
        .await;
        assert!(matches!(sobre, Err(ComprasError::MontoSuperaSaldo { .. })));
    }

    #[tokio::test]
    async fn contacto_edicion_busqueda_es_ar_y_asignacion_nm_con_indice() {
        let (_dir, db, _admin_id, prod_id) = setup_db().await;

        // Cargar código para el producto semilla
        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, 'CAB-25', 'SKU')",
                    [prod_id],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let p = crear_proveedor(
            &db,
            NuevoProveedorInput {
                razon_social: "ÑANDÚ ÁLAMO S.R.L.".to_string(),
                cuit: Some("30-72223334-5".to_string()),
                telefono: Some("11-5555-1234".to_string()),
                email: Some("ventas@nandu.com.ar".to_string()),
                direccion: Some("Av. Corrientes 1234".to_string()),
                contacto_nombre: Some("María Pérez".to_string()),
                notas: Some("Entrega martes y jueves".to_string()),
            },
        )
        .await
        .unwrap();
        assert_eq!(p.email.as_deref(), Some("ventas@nandu.com.ar"));

        // Búsqueda no-ASCII es-AR
        let hits = listar_proveedores_filtrado(&db, Some("ñandú")).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, p.id);

        let hits_alamo = listar_proveedores_filtrado(&db, Some("alamo")).await.unwrap();
        assert_eq!(hits_alamo.len(), 1);

        // Edición preserva CUIT y actualiza contacto
        let editado = editar_proveedor(
            &db,
            p.id,
            ActualizarProveedorInput {
                razon_social: "ÑANDÚ ÁLAMO S.R.L.".to_string(),
                cuit: Some("30-72223334-5".to_string()),
                telefono: Some("11-6666-9999".to_string()),
                email: Some("compras@nandu.com.ar".to_string()),
                direccion: Some("Av. Santa Fe 500".to_string()),
                contacto_nombre: Some("José Gómez".to_string()),
                notas: Some("Sin cargo".to_string()),
            },
        )
        .await
        .unwrap();
        assert_eq!(editado.cuit.as_deref(), Some("30-72223334-5"));
        assert_eq!(editado.email.as_deref(), Some("compras@nandu.com.ar"));

        // Asignación idempotente por código
        let a1 = asignar_producto_por_codigo(&db, p.id, "CAB-25").await.unwrap();
        assert!(!a1.ya_asignado);
        let a2 = asignar_producto_por_codigo(&db, p.id, "cab-25").await.unwrap();
        assert!(a2.ya_asignado);

        let asignados = listar_productos_por_proveedor(&db, p.id).await.unwrap();
        assert_eq!(asignados.len(), 1);

        // Verificar EXPLAIN QUERY PLAN usando idx_producto_proveedores_proveedor_id
        let prov_id = p.id;
        let plans: Vec<String> = db
            .reader()
            .query(move |conn| {
                let mut stmt = conn.prepare(
                    "EXPLAIN QUERY PLAN
                     SELECT p.id, p.nombre, p.precio_venta_centavos, p.activo, pp.creado_ts
                     FROM producto_proveedores pp
                     JOIN productos p ON p.id = pp.producto_id
                     WHERE pp.proveedor_id = ?1
                     ORDER BY pp.creado_ts DESC, pp.producto_id ASC",
                )?;
                let rows = stmt
                    .query_map([prov_id], |r| r.get::<_, String>(3))?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
            .await
            .unwrap();
        assert!(
            plans.iter().any(|s| s.contains("idx_producto_proveedores_proveedor_id")),
            "EXPLAIN QUERY PLAN debe usar idx_producto_proveedores_proveedor_id, obtenido: {plans:?}"
        );

        // Desvincular
        let removed = desvincular_producto_proveedor(&db, p.id, prod_id).await.unwrap();
        assert!(removed);
        assert!(listar_productos_por_proveedor(&db, p.id).await.unwrap().is_empty());
    }
}
