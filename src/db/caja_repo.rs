use rusqlite::{params, Connection, OptionalExtension};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::auth::rbac::Role;
use crate::db::{Database, DbError};
use crate::domain::caja::{
    calcular_diferencia_arqueo, calcular_saldo_teorico, CajaError, CierreCajaOperador,
    ComponentesSaldoCaja, DetalleArqueoAdmin, EstadoTurno, MovimientoCajaRegistro,
    TipoMovimientoCaja, TurnoCajaResumen,
};

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Ejecuta una función dentro de un `SAVEPOINT` para garantizar rollback ante errores de dominio.
pub(crate) fn with_savepoint<T, E, F>(conn: &Connection, name: &str, f: F) -> Result<Result<T, E>, DbError>
where
    F: FnOnce(&Connection) -> Result<T, E>,
{
    conn.execute_batch(&format!("SAVEPOINT {name};"))?;
    match f(conn) {
        Ok(val) => {
            conn.execute_batch(&format!("RELEASE SAVEPOINT {name};"))?;
            Ok(Ok(val))
        }
        Err(err) => {
            conn.execute_batch(&format!("ROLLBACK TO SAVEPOINT {name}; RELEASE SAVEPOINT {name};"))?;
            Ok(Err(err))
        }
    }
}

pub async fn abrir_turno(
    db: &Database,
    usuario_id: i64,
    fondo_inicial_centavos: i64,
) -> Result<TurnoCajaResumen, CajaError> {
    if fondo_inicial_centavos < 0 {
        return Err(CajaError::MontoInvalido(
            "el fondo inicial no puede ser negativo".to_string(),
        ));
    }

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_abrir_turno", |conn| {
                let existe_abierto: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM caja_turnos WHERE usuario_id = ?1 AND estado = 'ABIERTO')",
                        [usuario_id],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;

                if existe_abierto {
                    return Err(CajaError::TurnoYaAbierto);
                }

                let ts = now_ts();
                conn.execute(
                    "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                     VALUES (?1, 'ABIERTO', ?2, ?3)",
                    params![usuario_id, fondo_inicial_centavos, ts],
                )
                .map_err(DbError::from)?;

                let id = conn.last_insert_rowid();
                Ok(TurnoCajaResumen {
                    id,
                    usuario_id,
                    estado: EstadoTurno::Abierto,
                    fondo_inicial_centavos,
                    abierto_ts: ts,
                })
            })
        })
        .await?
}

pub async fn registrar_movimiento(
    db: &Database,
    turno_id: i64,
    usuario_id: i64,
    actor_role: Role,
    tipo: TipoMovimientoCaja,
    monto_centavos: i64,
    motivo: String,
) -> Result<MovimientoCajaRegistro, CajaError> {
    if monto_centavos <= 0 {
        return Err(CajaError::MontoInvalido(
            "el monto del movimiento debe ser mayor a cero".to_string(),
        ));
    }
    let motivo_trim = motivo.trim().to_string();
    if motivo_trim.is_empty() {
        return Err(CajaError::MotivoVacio);
    }

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_mov_caja", |conn| {
                let row: Option<(i64, String)> = conn
                    .query_row(
                        "SELECT usuario_id, estado FROM caja_turnos WHERE id = ?1",
                        [turno_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let (owner_id, estado_str) = row.ok_or(CajaError::TurnoNoEncontrado)?;
                if estado_str != "ABIERTO" {
                    return Err(CajaError::TurnoCerrado);
                }
                if owner_id != usuario_id && actor_role != Role::Admin {
                    return Err(CajaError::PermisoDenegado);
                }

                let ts = now_ts();
                conn.execute(
                    "INSERT INTO caja_movimientos (turno_id, tipo, monto_centavos, motivo, usuario_id, creado_ts)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![turno_id, tipo.as_str(), monto_centavos, motivo_trim, usuario_id, ts],
                )
                .map_err(DbError::from)?;

                let id = conn.last_insert_rowid();
                Ok(MovimientoCajaRegistro {
                    id,
                    turno_id,
                    tipo,
                    monto_centavos,
                    motivo: motivo_trim,
                    usuario_id,
                    creado_ts: ts,
                })
            })
        })
        .await?
}

fn sumar_componentes_turno(
    conn: &Connection,
    turno_id: i64,
    fondo_inicial_centavos: i64,
) -> Result<ComponentesSaldoCaja, DbError> {
    let ingresos_centavos: i64 = conn.query_row(
        "SELECT COALESCE(SUM(monto_centavos), 0) FROM caja_movimientos WHERE turno_id = ?1 AND tipo = 'INGRESO'",
        [turno_id],
        |r| r.get(0),
    )?;
    let retiros_centavos: i64 = conn.query_row(
        "SELECT COALESCE(SUM(monto_centavos), 0) FROM caja_movimientos WHERE turno_id = ?1 AND tipo = 'RETIRO'",
        [turno_id],
        |r| r.get(0),
    )?;
    let ventas_efectivo_centavos: i64 = conn.query_row(
        "SELECT COALESCE(SUM(vp.monto_centavos), 0)
         FROM venta_pagos vp
         JOIN ventas v ON v.id = vp.venta_id
         WHERE v.turno_id = ?1 AND vp.medio = 'EFECTIVO'",
        [turno_id],
        |r| r.get(0),
    )?;
    let cobros_cc_efectivo_centavos: i64 = conn.query_row(
        "SELECT COALESCE(SUM(CASE WHEN tipo = 'COBRO' THEN monto_centavos WHEN tipo = 'REVERSION' THEN -monto_centavos ELSE 0 END), 0)
         FROM cc_movimientos
         WHERE turno_id = ?1 AND medio = 'EFECTIVO'",
        [turno_id],
        |r| r.get(0),
    )?;
    let devoluciones_efectivo_centavos: i64 = conn.query_row(
        "SELECT COALESCE(SUM(monto_centavos), 0)
         FROM devoluciones
         WHERE turno_id = ?1 AND destino_monetario = 'EFECTIVO_CAJA'",
        [turno_id],
        |r| r.get(0),
    )?;

    Ok(ComponentesSaldoCaja {
        fondo_inicial_centavos,
        ingresos_centavos,
        retiros_centavos,
        ventas_efectivo_centavos,
        cobros_cc_efectivo_centavos,
        devoluciones_efectivo_centavos,
    })
}

pub async fn cerrar_turno_ciego(
    db: &Database,
    turno_id: i64,
    actor_user_id: i64,
    actor_role: Role,
    conteo_fisico_centavos: i64,
) -> Result<CierreCajaOperador, CajaError> {
    if conteo_fisico_centavos < 0 {
        return Err(CajaError::MontoInvalido(
            "el conteo físico no puede ser negativo".to_string(),
        ));
    }

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_cerrar_turno", |conn| {
                let row: Option<(i64, String, i64)> = conn
                    .query_row(
                        "SELECT usuario_id, estado, fondo_inicial_centavos FROM caja_turnos WHERE id = ?1",
                        [turno_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let (owner_id, estado_str, fondo_inicial) = row.ok_or(CajaError::TurnoNoEncontrado)?;
                if estado_str != "ABIERTO" {
                    return Err(CajaError::TurnoCerrado);
                }
                if owner_id != actor_user_id && actor_role != Role::Admin {
                    return Err(CajaError::PermisoDenegado);
                }

                let comp = sumar_componentes_turno(conn, turno_id, fondo_inicial)
                    .map_err(CajaError::from)?;
                let saldo_teorico = calcular_saldo_teorico(comp)?;
                let diferencia = calcular_diferencia_arqueo(conteo_fisico_centavos, saldo_teorico)?;
                let cerrado_ts = now_ts();

                conn.execute(
                    "UPDATE caja_turnos
                     SET estado = 'CERRADO',
                         conteo_fisico_centavos = ?1,
                         saldo_teorico_centavos = ?2,
                         diferencia_centavos = ?3,
                         cerrado_ts = ?4
                     WHERE id = ?5",
                    params![
                        conteo_fisico_centavos,
                        saldo_teorico,
                        diferencia,
                        cerrado_ts,
                        turno_id
                    ],
                )
                .map_err(DbError::from)?;

                Ok(CierreCajaOperador {
                    turno_id,
                    estado: EstadoTurno::Cerrado,
                    conteo_fisico_centavos,
                    cerrado_ts,
                })
            })
        })
        .await?
}

pub async fn obtener_turno_abierto_usuario(
    db: &Database,
    usuario_id: i64,
) -> Result<Option<TurnoCajaResumen>, CajaError> {
    let res = db
        .reader()
        .query(move |conn| {
            let row = conn
                .query_row(
                    "SELECT id, usuario_id, estado, fondo_inicial_centavos, abierto_ts
                     FROM caja_turnos
                     WHERE usuario_id = ?1 AND estado = 'ABIERTO'",
                    [usuario_id],
                    |r| {
                        Ok(TurnoCajaResumen {
                            id: r.get(0)?,
                            usuario_id: r.get(1)?,
                            estado: EstadoTurno::parse(&r.get::<_, String>(2)?)
                                .unwrap_or(EstadoTurno::Abierto),
                            fondo_inicial_centavos: r.get(3)?,
                            abierto_ts: r.get(4)?,
                        })
                    },
                )
                .optional()?;
            Ok(row)
        })
        .await?;
    Ok(res)
}

pub async fn obtener_arqueo_admin(
    db: &Database,
    turno_id: i64,
) -> Result<DetalleArqueoAdmin, CajaError> {
    let opt = db
        .reader()
        .query(move |conn| {
            let row = conn
                .query_row(
                    "SELECT ct.id, ct.usuario_id, u.username, ct.estado, ct.fondo_inicial_centavos,
                            ct.conteo_fisico_centavos, ct.saldo_teorico_centavos, ct.diferencia_centavos,
                            ct.abierto_ts, ct.cerrado_ts
                     FROM caja_turnos ct
                     JOIN usuarios u ON u.id = ct.usuario_id
                     WHERE ct.id = ?1",
                    [turno_id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, i64>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, String>(3)?,
                            r.get::<_, i64>(4)?,
                            r.get::<_, Option<i64>>(5)?,
                            r.get::<_, Option<i64>>(6)?,
                            r.get::<_, Option<i64>>(7)?,
                            r.get::<_, i64>(8)?,
                            r.get::<_, Option<i64>>(9)?,
                        ))
                    },
                )
                .optional()?;

            let Some((
                id,
                usuario_id,
                username,
                estado_str,
                fondo_inicial,
                conteo_fisico,
                saldo_teorico,
                diferencia,
                abierto_ts,
                cerrado_ts,
            )) = row
            else {
                return Ok(None);
            };

            let comp = sumar_componentes_turno(conn, id, fondo_inicial)?;
            Ok(Some(DetalleArqueoAdmin {
                turno_id: id,
                usuario_id,
                username,
                estado: EstadoTurno::parse(&estado_str).unwrap_or(EstadoTurno::Abierto),
                fondo_inicial_centavos: fondo_inicial,
                total_ingresos_centavos: comp.ingresos_centavos,
                total_retiros_centavos: comp.retiros_centavos,
                total_ventas_efectivo_centavos: comp.ventas_efectivo_centavos,
                total_cobros_cc_efectivo_centavos: comp.cobros_cc_efectivo_centavos,
                total_devoluciones_efectivo_centavos: comp.devoluciones_efectivo_centavos,
                conteo_fisico_centavos: conteo_fisico,
                saldo_teorico_centavos: saldo_teorico,
                diferencia_centavos: diferencia,
                abierto_ts,
                cerrado_ts,
            }))
        })
        .await?;

    opt.ok_or(CajaError::TurnoNoEncontrado)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::password::hash_secret;
    use tempfile::TempDir;

    async fn crear_usuario(db: &Database, username: &str, rol: &str) -> i64 {
        let hash = hash_secret("pass123").unwrap();
        let username = username.to_string();
        let rol = rol.to_string();
        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES (?1, ?2, ?3, 1, 1000)",
                    params![username, hash, rol],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn ciclo_completo_turno_movimientos_y_arqueo_ciego() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("caja.db"), 5000).unwrap();

        let caja_id = crear_usuario(&db, "cajero1", "CAJA").await;
        let caja2_id = crear_usuario(&db, "cajero2", "CAJA").await;

        let turno = abrir_turno(&db, caja_id, 10_000).await.unwrap();
        assert_eq!(turno.estado, EstadoTurno::Abierto);

        // No permite segundo turno abierto para el mismo usuario
        assert!(matches!(
            abrir_turno(&db, caja_id, 5_000).await,
            Err(CajaError::TurnoYaAbierto)
        ));

        // Otro usuario sí puede abrir su propio turno
        let turno2 = abrir_turno(&db, caja2_id, 2_000).await.unwrap();
        assert_ne!(turno.id, turno2.id);

        // Movimientos válidos e inválidos
        assert!(matches!(
            registrar_movimiento(
                &db,
                turno.id,
                caja_id,
                Role::Caja,
                TipoMovimientoCaja::Ingreso,
                0,
                "Cambio".to_string()
            )
            .await,
            Err(CajaError::MontoInvalido(_))
        ));
        assert!(matches!(
            registrar_movimiento(
                &db,
                turno.id,
                caja_id,
                Role::Caja,
                TipoMovimientoCaja::Retiro,
                1_000,
                "   ".to_string()
            )
            .await,
            Err(CajaError::MotivoVacio)
        ));

        registrar_movimiento(
            &db,
            turno.id,
            caja_id,
            Role::Caja,
            TipoMovimientoCaja::Ingreso,
            5_000,
            "Cambio inicial".to_string(),
        )
        .await
        .unwrap();

        registrar_movimiento(
            &db,
            turno.id,
            caja_id,
            Role::Caja,
            TipoMovimientoCaja::Retiro,
            2_000,
            "Pago flete".to_string(),
        )
        .await
        .unwrap();

        // Cierre ciego por titular
        let cierre = cerrar_turno_ciego(&db, turno.id, caja_id, Role::Caja, 12_500)
            .await
            .unwrap();
        assert_eq!(cierre.estado, EstadoTurno::Cerrado);
        assert_eq!(cierre.conteo_fisico_centavos, 12_500);

        // Cierre ya cerrado es rechazado
        assert!(matches!(
            cerrar_turno_ciego(&db, turno.id, caja_id, Role::Caja, 12_500).await,
            Err(CajaError::TurnoCerrado)
        ));

        // Detalle para ADMIN muestra teórico y diferencia (10_000 + 5_000 - 2_000 = 13_000 -> diff = -500)
        let arqueo = obtener_arqueo_admin(&db, turno.id).await.unwrap();
        assert_eq!(arqueo.saldo_teorico_centavos, Some(13_000));
        assert_eq!(arqueo.diferencia_centavos, Some(-500));
    }

    #[tokio::test]
    async fn arqueo_cc_filtra_solo_efectivo() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("caja_cc_filtro.db"), 5000).unwrap();
        let caja_id = crate::auth::session::create_user(&db, "caja_cc", "pass123", Some("1234"), Role::Admin)
            .await
            .unwrap();
        let turno = abrir_turno(&db, caja_id, 10_000).await.unwrap();

        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO clientes (nombre, limite_credito_centavos, activo, creado_ts) VALUES ('Cli', 0, 1, 100)",
                    [],
                )?;
                let cli_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, cliente_id, total_centavos, creado_ts)
                     VALUES ('v-cc-f', ?1, ?2, ?3, 10000, 100)",
                    params![turno.id, caja_id, cli_id],
                )?;
                let v_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO cc_boletas (cliente_id, venta_id, monto_original_centavos, saldo_pendiente_centavos, estado, creado_ts)
                     VALUES (?1, ?2, 10000, 10000, 'ABIERTA', 100)",
                    params![cli_id, v_id],
                )?;
                let b_id = conn.last_insert_rowid();
                // Cobro en efectivo (+4000)
                conn.execute(
                    "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, medio, monto_centavos, turno_id, usuario_id, creado_ts)
                     VALUES ('m-ef', ?1, 'COBRO', 'EFECTIVO', 4000, ?2, ?3, 101)",
                    params![b_id, turno.id, caja_id],
                )?;
                let cobro_ef_id = conn.last_insert_rowid();
                // Cobro en transferencia con turno_id accidental no debe sumar al efectivo
                conn.execute(
                    "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, medio, monto_centavos, turno_id, usuario_id, creado_ts)
                     VALUES ('m-tr', ?1, 'COBRO', 'TRANSFERENCIA', 3000, ?2, ?3, 102)",
                    params![b_id, turno.id, caja_id],
                )?;
                // Reversión en efectivo (-1500)
                conn.execute(
                    "INSERT INTO cc_movimientos (idempotency_key, boleta_id, tipo, medio, monto_centavos, turno_id, usuario_id, autorizado_por_id, referencia_movimiento_id, motivo, creado_ts)
                     VALUES ('m-rev', ?1, 'REVERSION', 'EFECTIVO', 1500, ?2, ?3, ?3, ?4, 'ajuste', 103)",
                    params![b_id, turno.id, caja_id, cobro_ef_id],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let cierre = cerrar_turno_ciego(&db, turno.id, caja_id, Role::Admin, 12_500)
            .await
            .unwrap();
        let arqueo = obtener_arqueo_admin(&db, cierre.turno_id).await.unwrap();
        // 10_000 + 4_000 - 1_500 = 12_500 (la transferencia de 3_000 queda excluida)
        assert_eq!(arqueo.saldo_teorico_centavos, Some(12_500));
        assert_eq!(arqueo.diferencia_centavos, Some(0));
    }
}
