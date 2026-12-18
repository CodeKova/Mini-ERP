use rusqlite::{params, Connection, OptionalExtension};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::auth::rbac::Role;
use crate::auth::supervisor::{verificar_pin_supervisor_conn_base, SupervisorAuthError};
use crate::db::caja_repo::with_savepoint;
use crate::db::{Database, DbError};
use crate::domain::cc::{
    calcular_payload_hash_cobro_cc, calcular_payload_hash_reversion_cc, BoletaCcResumen, CcError,
    ClienteResumen, CobroCcConfirmado, EstadoBoletaCc, EstadoCuentaCliente, MedioCobroCc,
    MovimientoCcRegistro, NuevoClienteInput, NuevoCobroCcInput, ReversionCcConfirmada,
    RevertirCobroCcInput, TipoMovimientoCc,
};
use crate::domain::ventas::{EstadoTransferencia, LEYENDA_DOCUMENTO_INTERNO};

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub(crate) fn cargar_snapshot_comercio(conn: &Connection) -> Result<(String, String), DbError> {
    let (razon_social, nombre_fantasia, cuit, direccion, telefono, leyenda): (
        String,
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        String,
    ) = conn.query_row(
        "SELECT razon_social, nombre_fantasia, cuit, direccion, telefono, leyenda_comprobante
         FROM config_comercio
         WHERE id = 1",
        [],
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
    )?;

    let leyenda_final = if leyenda.trim().is_empty() {
        LEYENDA_DOCUMENTO_INTERNO.to_string()
    } else {
        leyenda
    };

    let snapshot = json!({
        "razon_social": razon_social,
        "nombre_fantasia": nombre_fantasia,
        "cuit": cuit,
        "direccion": direccion,
        "telefono": telefono,
        "leyenda_comprobante": leyenda_final,
    })
    .to_string();

    Ok((snapshot, leyenda_final))
}

pub async fn crear_cliente(
    db: &Database,
    input: NuevoClienteInput,
) -> Result<ClienteResumen, CcError> {
    let nombre = input.nombre.trim().to_string();
    if nombre.is_empty() {
        return Err(CcError::DatosInvalidos(
            "el nombre del cliente es obligatorio".to_string(),
        ));
    }
    if input.limite_credito_centavos < 0 {
        return Err(CcError::DatosInvalidos(
            "el límite de crédito no puede ser negativo".to_string(),
        ));
    }
    let documento = input
        .documento
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let telefono = input
        .telefono
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_crear_cliente", |conn| {
                if let Some(doc) = documento.as_deref() {
                    let exists: bool = conn
                        .query_row(
                            "SELECT EXISTS(SELECT 1 FROM clientes WHERE documento = ?1)",
                            [doc],
                            |r| r.get(0),
                        )
                        .map_err(DbError::from)?;
                    if exists {
                        return Err(CcError::DocumentoDuplicado(doc.to_string()));
                    }
                }

                let ts = now_ts();
                conn.execute(
                    "INSERT INTO clientes (nombre, documento, telefono, limite_credito_centavos, activo, creado_ts)
                     VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                    params![nombre, documento, telefono, input.limite_credito_centavos, ts],
                )
                .map_err(DbError::from)?;
                let id = conn.last_insert_rowid();

                Ok(ClienteResumen {
                    id,
                    nombre,
                    documento,
                    telefono,
                    limite_credito_centavos: input.limite_credito_centavos,
                    activo: true,
                    deuda_abierta_centavos: 0,
                    creado_ts: ts,
                })
            })
        })
        .await?
}

pub async fn listar_clientes(db: &Database) -> Result<Vec<ClienteResumen>, CcError> {
    db.reader()
        .query(|conn| {
            let mut stmt = conn.prepare(
                "SELECT c.id, c.nombre, c.documento, c.telefono, c.limite_credito_centavos, c.activo,
                        COALESCE(SUM(CASE WHEN b.estado = 'ABIERTA' THEN b.saldo_pendiente_centavos ELSE 0 END), 0) AS deuda,
                        c.creado_ts
                 FROM clientes c
                 LEFT JOIN cc_boletas b ON b.cliente_id = c.id
                 GROUP BY c.id
                 ORDER BY c.nombre ASC, c.id ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(ClienteResumen {
                    id: r.get(0)?,
                    nombre: r.get(1)?,
                    documento: r.get(2)?,
                    telefono: r.get(3)?,
                    limite_credito_centavos: r.get(4)?,
                    activo: r.get::<_, i64>(5)? == 1,
                    deuda_abierta_centavos: r.get(6)?,
                    creado_ts: r.get(7)?,
                })
            })?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            Ok(out)
        })
        .await
        .map_err(CcError::Db)
}

pub async fn desactivar_cliente(db: &Database, cliente_id: i64) -> Result<(), CcError> {
    db.writer()
        .execute(move |conn| {
            let changed = conn
                .execute("UPDATE clientes SET activo = 0 WHERE id = ?1", [cliente_id])
                .map_err(DbError::from)?;
            if changed == 0 {
                return Ok(Err(CcError::ClienteNoEncontrado(cliente_id)));
            }
            Ok(Ok(()))
        })
        .await?
}

pub async fn obtener_estado_cuenta_cliente(
    db: &Database,
    cliente_id: i64,
) -> Result<EstadoCuentaCliente, CcError> {
    db.reader()
        .query(move |conn| {
            let cliente_opt: Option<ClienteResumen> = conn
                .query_row(
                    "SELECT c.id, c.nombre, c.documento, c.telefono, c.limite_credito_centavos, c.activo,
                            COALESCE(SUM(CASE WHEN b.estado = 'ABIERTA' THEN b.saldo_pendiente_centavos ELSE 0 END), 0),
                            c.creado_ts
                     FROM clientes c
                     LEFT JOIN cc_boletas b ON b.cliente_id = c.id
                     WHERE c.id = ?1
                     GROUP BY c.id",
                    [cliente_id],
                    |r| {
                        Ok(ClienteResumen {
                            id: r.get(0)?,
                            nombre: r.get(1)?,
                            documento: r.get(2)?,
                            telefono: r.get(3)?,
                            limite_credito_centavos: r.get(4)?,
                            activo: r.get::<_, i64>(5)? == 1,
                            deuda_abierta_centavos: r.get(6)?,
                            creado_ts: r.get(7)?,
                        })
                    },
                )
                .optional()?;

            let Some(cliente) = cliente_opt else {
                return Ok(Err(CcError::ClienteNoEncontrado(cliente_id)));
            };

            let mut stmt_b = conn.prepare(
                "SELECT id, cliente_id, venta_id, monto_original_centavos, saldo_pendiente_centavos, estado, creado_ts
                 FROM cc_boletas
                 WHERE cliente_id = ?1
                 ORDER BY id DESC",
            )?;
            let b_rows = stmt_b.query_map([cliente_id], |r| {
                let est_str: String = r.get(5)?;
                Ok(BoletaCcResumen {
                    id: r.get(0)?,
                    cliente_id: r.get(1)?,
                    venta_id: r.get(2)?,
                    monto_original_centavos: r.get(3)?,
                    saldo_pendiente_centavos: r.get(4)?,
                    estado: EstadoBoletaCc::parse(&est_str).unwrap_or(EstadoBoletaCc::Abierta),
                    creado_ts: r.get(6)?,
                })
            })?;
            let mut boletas = Vec::new();
            for row in b_rows {
                boletas.push(row?);
            }

            let mut stmt_m = conn.prepare(
                "SELECT m.id, m.idempotency_key, m.boleta_id, m.tipo, m.medio, m.monto_centavos,
                        m.turno_id, m.usuario_id, m.autorizado_por_id, m.referencia_movimiento_id,
                        m.cuenta_destino_id, m.estado_transferencia, m.referencia_corta, m.motivo, m.creado_ts
                 FROM cc_movimientos m
                 JOIN cc_boletas b ON b.id = m.boleta_id
                 WHERE b.cliente_id = ?1
                 ORDER BY m.id DESC",
            )?;
            let m_rows = stmt_m.query_map([cliente_id], |r| {
                let tipo_str: String = r.get(3)?;
                let medio_str: String = r.get(4)?;
                let est_tx: Option<String> = r.get(11)?;
                Ok(MovimientoCcRegistro {
                    id: r.get(0)?,
                    idempotency_key: r.get(1)?,
                    boleta_id: r.get(2)?,
                    tipo: TipoMovimientoCc::parse(&tipo_str).unwrap_or(TipoMovimientoCc::Cobro),
                    medio: MedioCobroCc::parse(&medio_str).unwrap_or(MedioCobroCc::Efectivo),
                    monto_centavos: r.get(5)?,
                    turno_id: r.get(6)?,
                    usuario_id: r.get(7)?,
                    autorizado_por_id: r.get(8)?,
                    referencia_movimiento_id: r.get(9)?,
                    cuenta_destino_id: r.get(10)?,
                    estado_transferencia: est_tx.as_deref().and_then(EstadoTransferencia::parse),
                    referencia_corta: r.get(12)?,
                    motivo: r.get(13)?,
                    creado_ts: r.get(14)?,
                })
            })?;
            let mut movimientos = Vec::new();
            for row in m_rows {
                movimientos.push(row?);
            }

            Ok(Ok(EstadoCuentaCliente {
                cliente,
                boletas,
                movimientos,
            }))
        })
        .await
        .map_err(CcError::Db)?
}

pub async fn registrar_cobro_cc(
    db: &Database,
    usuario_id: i64,
    input: NuevoCobroCcInput,
) -> Result<CobroCcConfirmado, CcError> {
    let key = input.idempotency_key.trim().to_string();
    if key.is_empty() {
        return Err(CcError::IdempotencyKeyVacio);
    }
    if input.monto_centavos <= 0 {
        return Err(CcError::DatosInvalidos(
            "el monto del cobro debe ser mayor a cero".to_string(),
        ));
    }

    let payload_hash = calcular_payload_hash_cobro_cc(&input);
    let nombre_tarjeta_trim = input
        .nombre_tarjeta
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let referencia_corta_trim = input
        .referencia_corta
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_cobro_cc", |conn| {
                // 1. Idempotencia
                let existing: Option<(i64, i64, String, i64, Option<i64>, String)> = conn
                    .query_row(
                        "SELECT id, boleta_id, medio, monto_centavos, turno_id, payload_hash
                         FROM cc_movimientos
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
                            ))
                        },
                    )
                    .optional()
                    .map_err(DbError::from)?;

                if let Some((mov_id, b_id, medio_str, monto, turno_id, stored_hash)) = existing {
                    if stored_hash != payload_hash {
                        return Err(CcError::IdempotencyConflict);
                    }
                    let (saldo, est_str): (i64, String) = conn
                        .query_row(
                            "SELECT saldo_pendiente_centavos, estado FROM cc_boletas WHERE id = ?1",
                            [b_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .map_err(DbError::from)?;
                    let comp_id: Option<i64> = conn
                        .query_row(
                            "SELECT id FROM comprobantes
                             WHERE tipo = 'CANCELACION_CC' AND referencia_id = ?1 AND estado = 'EMITIDO'
                             ORDER BY id DESC LIMIT 1",
                            [b_id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(DbError::from)?;
                    return Ok(CobroCcConfirmado {
                        movimiento_id: mov_id,
                        idempotency_key: key,
                        boleta_id: b_id,
                        medio: MedioCobroCc::parse(&medio_str).unwrap_or(input.medio),
                        monto_centavos: monto,
                        turno_id,
                        saldo_restante_centavos: saldo,
                        estado_boleta: EstadoBoletaCc::parse(&est_str)
                            .unwrap_or(EstadoBoletaCc::Abierta),
                        comprobante_cancelacion_id: comp_id,
                        reused: true,
                    });
                }

                // 2. Verificar boleta abierta y saldo suficiente
                let boleta_row: Option<(i64, String)> = conn
                    .query_row(
                        "SELECT saldo_pendiente_centavos, estado FROM cc_boletas WHERE id = ?1",
                        [input.boleta_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let (saldo_actual, estado_actual) =
                    boleta_row.ok_or(CcError::BoletaNoEncontrada(input.boleta_id))?;
                if estado_actual != "ABIERTA" {
                    return Err(CcError::BoletaCancelada(input.boleta_id));
                }
                if input.monto_centavos > saldo_actual {
                    return Err(CcError::MontoSuperaSaldo {
                        monto: input.monto_centavos,
                        saldo: saldo_actual,
                    });
                }

                // 3. Validar medio de cobro
                let mut turno_id: Option<i64> = None;
                let mut cuenta_destino_id: Option<i64> = None;
                let mut estado_transferencia: Option<EstadoTransferencia> = None;

                match input.medio {
                    MedioCobroCc::Efectivo => {
                        let tid: i64 = conn
                            .query_row(
                                "SELECT id FROM caja_turnos WHERE usuario_id = ?1 AND estado = 'ABIERTO'",
                                [usuario_id],
                                |r| r.get(0),
                            )
                            .optional()
                            .map_err(DbError::from)?
                            .ok_or(CcError::SinTurnoAbierto)?;
                        turno_id = Some(tid);
                    }
                    MedioCobroCc::Transferencia => {
                        let cid = input.cuenta_destino_id.ok_or_else(|| {
                            CcError::DatosInvalidos(
                                "cuenta_destino_id es obligatorio para transferencia".to_string(),
                            )
                        })?;
                        let activa: Option<i64> = conn
                            .query_row(
                                "SELECT activa FROM cuentas_transferencia WHERE id = ?1",
                                [cid],
                                |r| r.get(0),
                            )
                            .optional()
                            .map_err(DbError::from)?;
                        if activa != Some(1) {
                            return Err(CcError::CuentaTransferenciaInvalida(cid));
                        }
                        cuenta_destino_id = Some(cid);
                        estado_transferencia = Some(
                            input
                                .estado_transferencia
                                .unwrap_or(EstadoTransferencia::Verificada),
                        );
                    }
                    MedioCobroCc::Tarjeta => {
                        if nombre_tarjeta_trim.is_none() {
                            return Err(CcError::DatosInvalidos(
                                "nombre_tarjeta es obligatorio para cobros con tarjeta".to_string(),
                            ));
                        }
                    }
                }

                let ts = now_ts();
                conn.execute(
                    "INSERT INTO cc_movimientos (
                        idempotency_key, boleta_id, tipo, medio, monto_centavos,
                        turno_id, usuario_id, cuenta_destino_id, estado_transferencia,
                        referencia_corta, payload_hash, creado_ts
                     ) VALUES (?1, ?2, 'COBRO', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        key,
                        input.boleta_id,
                        input.medio.as_str(),
                        input.monto_centavos,
                        turno_id,
                        usuario_id,
                        cuenta_destino_id,
                        estado_transferencia.map(|e| e.as_str()),
                        referencia_corta_trim.or(nombre_tarjeta_trim),
                        payload_hash,
                        ts,
                    ],
                )
                .map_err(DbError::from)?;
                let movimiento_id = conn.last_insert_rowid();

                let nuevo_saldo = saldo_actual - input.monto_centavos;
                let nuevo_estado = if nuevo_saldo == 0 {
                    EstadoBoletaCc::Cancelada
                } else {
                    EstadoBoletaCc::Abierta
                };

                conn.execute(
                    "UPDATE cc_boletas
                     SET saldo_pendiente_centavos = ?1, estado = ?2
                     WHERE id = ?3",
                    params![nuevo_saldo, nuevo_estado.as_str(), input.boleta_id],
                )
                .map_err(DbError::from)?;

                let comprobante_cancelacion_id = if nuevo_saldo == 0 {
                    let (snapshot, leyenda) = cargar_snapshot_comercio(conn)?;
                    conn.execute(
                        "INSERT INTO comprobantes (tipo, referencia_id, estado, snapshot_comercio_json, leyenda, creado_ts)
                         VALUES ('CANCELACION_CC', ?1, 'EMITIDO', ?2, ?3, ?4)",
                        params![input.boleta_id, snapshot, leyenda, ts],
                    )
                    .map_err(DbError::from)?;
                    Some(conn.last_insert_rowid())
                } else {
                    None
                };

                Ok(CobroCcConfirmado {
                    movimiento_id,
                    idempotency_key: key,
                    boleta_id: input.boleta_id,
                    medio: input.medio,
                    monto_centavos: input.monto_centavos,
                    turno_id,
                    saldo_restante_centavos: nuevo_saldo,
                    estado_boleta: nuevo_estado,
                    comprobante_cancelacion_id,
                    reused: false,
                })
            })
        })
        .await?
}

pub async fn revertir_cobro_cc(
    db: &Database,
    usuario_id: i64,
    actor_role: Role,
    movimiento_id: i64,
    input: RevertirCobroCcInput,
) -> Result<ReversionCcConfirmada, CcError> {
    let key = input.idempotency_key.trim().to_string();
    if key.is_empty() {
        return Err(CcError::IdempotencyKeyVacio);
    }
    let motivo_trim = input.motivo.trim().to_string();
    if motivo_trim.is_empty() {
        return Err(CcError::DatosInvalidos(
            "el motivo de la reversión es obligatorio".to_string(),
        ));
    }

    let payload_hash = calcular_payload_hash_reversion_cc(movimiento_id, &input);

    db.writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_reversion_cc", |conn| {
                // 1. Idempotencia
                #[allow(clippy::type_complexity)]
                let existing: Option<(i64, i64, i64, Option<i64>, Option<i64>, String)> = conn
                    .query_row(
                        "SELECT id, boleta_id, monto_centavos, turno_id, autorizado_por_id, payload_hash
                         FROM cc_movimientos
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
                            ))
                        },
                    )
                    .optional()
                    .map_err(DbError::from)?;

                if let Some((rev_id, b_id, monto, turno_id, auth_id, stored_hash)) = existing {
                    if stored_hash != payload_hash {
                        return Err(CcError::IdempotencyConflict);
                    }
                    let (saldo, est_str): (i64, String) = conn
                        .query_row(
                            "SELECT saldo_pendiente_centavos, estado FROM cc_boletas WHERE id = ?1",
                            [b_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .map_err(DbError::from)?;
                    return Ok(ReversionCcConfirmada {
                        movimiento_id: rev_id,
                        referencia_movimiento_id: movimiento_id,
                        idempotency_key: key,
                        boleta_id: b_id,
                        monto_centavos: monto,
                        turno_id,
                        saldo_pendiente_centavos: saldo,
                        estado_boleta: EstadoBoletaCc::parse(&est_str)
                            .unwrap_or(EstadoBoletaCc::Abierta),
                        comprobantes_anulados: 0,
                        autorizado_por_id: auth_id.unwrap_or(usuario_id),
                        reused: true,
                    });
                }

                // 2. Autorización ADMIN o PIN supervisor
                let autorizado_por_id = if actor_role == Role::Admin {
                    usuario_id
                } else {
                    let sup = input
                        .supervisor_auth
                        .as_ref()
                        .ok_or(CcError::AutorizacionSupervisorRequerida)?;
                    verificar_pin_supervisor_conn_base(conn, &sup.username, &sup.pin).map_err(
                        |e| match e {
                            SupervisorAuthError::CredencialesInvalidas => {
                                CcError::PinSupervisorInvalido
                            }
                            SupervisorAuthError::Db(db_e) => CcError::Db(db_e),
                        },
                    )?
                };

                // 3. Verificar movimiento original
                let orig_row: Option<(i64, String, String, i64)> = conn
                    .query_row(
                        "SELECT boleta_id, tipo, medio, monto_centavos
                         FROM cc_movimientos
                         WHERE id = ?1",
                        [movimiento_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()
                    .map_err(DbError::from)?;

                let (boleta_id, orig_tipo, orig_medio_str, orig_monto) =
                    orig_row.ok_or(CcError::MovimientoNoEncontrado(movimiento_id))?;

                if orig_tipo != "COBRO" {
                    return Err(CcError::MovimientoNoRevertible);
                }

                // 4. Bloqueo de doble reversión
                let ya_revertido: bool = conn
                    .query_row(
                        "SELECT EXISTS(
                            SELECT 1 FROM cc_movimientos
                            WHERE tipo = 'REVERSION' AND referencia_movimiento_id = ?1
                         )",
                        [movimiento_id],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;
                if ya_revertido {
                    return Err(CcError::DobleReversion(movimiento_id));
                }

                // 5. Efecto en caja (nunca mutar turnos cerrados)
                let turno_id = if input.impactar_caja {
                    if orig_medio_str != "EFECTIVO" {
                        return Err(CcError::ImpactoCajaSoloEfectivo);
                    }
                    let tid: i64 = conn
                        .query_row(
                            "SELECT id FROM caja_turnos WHERE usuario_id = ?1 AND estado = 'ABIERTO'",
                            [usuario_id],
                            |r| r.get(0),
                        )
                        .optional()
                        .map_err(DbError::from)?
                        .ok_or(CcError::SinTurnoAbierto)?;
                    Some(tid)
                } else {
                    None
                };

                let ts = now_ts();
                conn.execute(
                    "INSERT INTO cc_movimientos (
                        idempotency_key, boleta_id, tipo, medio, monto_centavos,
                        turno_id, usuario_id, autorizado_por_id, referencia_movimiento_id,
                        motivo, payload_hash, creado_ts
                     ) VALUES (?1, ?2, 'REVERSION', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        key,
                        boleta_id,
                        orig_medio_str,
                        orig_monto,
                        turno_id,
                        usuario_id,
                        autorizado_por_id,
                        movimiento_id,
                        motivo_trim,
                        payload_hash,
                        ts,
                    ],
                )
                .map_err(DbError::from)?;
                let rev_id = conn.last_insert_rowid();

                let nuevo_saldo: i64 = conn
                    .query_row(
                        "UPDATE cc_boletas
                         SET saldo_pendiente_centavos = saldo_pendiente_centavos + ?1,
                             estado = 'ABIERTA'
                         WHERE id = ?2
                         RETURNING saldo_pendiente_centavos",
                        params![orig_monto, boleta_id],
                        |r| r.get(0),
                    )
                    .map_err(DbError::from)?;

                let comprobantes_anulados = conn
                    .execute(
                        "UPDATE comprobantes
                         SET estado = 'ANULADO'
                         WHERE tipo = 'CANCELACION_CC' AND referencia_id = ?1 AND estado = 'EMITIDO'",
                        [boleta_id],
                    )
                    .map_err(DbError::from)?;

                Ok(ReversionCcConfirmada {
                    movimiento_id: rev_id,
                    referencia_movimiento_id: movimiento_id,
                    idempotency_key: key,
                    boleta_id,
                    monto_centavos: orig_monto,
                    turno_id,
                    saldo_pendiente_centavos: nuevo_saldo,
                    estado_boleta: EstadoBoletaCc::Abierta,
                    comprobantes_anulados,
                    autorizado_por_id,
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
    use crate::db::ventas_repo::registrar_venta;
    use crate::domain::ventas::{ItemVentaInput, MedioPago, NuevaVentaInput, PagoVentaInput, SupervisorAuthInput};
    use tempfile::TempDir;

    async fn setup_cc_escenario() -> (TempDir, Database, i64, i64, i64, i64, i64) {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("cc_test.db"), 5000).unwrap();
        let caja_id = create_user(&db, "caja_u", "pass123", None, Role::Caja)
            .await
            .unwrap();
        let admin_id = create_user(&db, "admin_u", "pass123", Some("9876"), Role::Admin)
            .await
            .unwrap();

        let (prod_id, cuenta_id): (i64, i64) = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, precio_venta_centavos, costo_neto_centavos, stock_mili, activo, creado_ts)
                     VALUES ('Prod CC', 'prod cc', 10000, 5000, 10000, 1, 100)",
                    [],
                )?;
                let pid = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO cuentas_transferencia (nombre, alias_o_cbu, activa) VALUES ('MP', 'mp.erp', 1)",
                    [],
                )?;
                let cid = conn.last_insert_rowid();
                Ok((pid, cid))
            })
            .await
            .unwrap();

        let cli = crear_cliente(
            &db,
            NuevoClienteInput {
                nombre: "Juan Perez".into(),
                documento: Some("20111222".into()),
                telefono: None,
                limite_credito_centavos: 50_000,
            },
        )
        .await
        .unwrap();

        (dir, db, caja_id, admin_id, prod_id, cuenta_id, cli.id)
    }

    #[tokio::test]
    async fn cobro_reversion_inmutabilidad_y_turno_cerrado() {
        let (_dir, db, caja_id, _admin_id, prod_id, cuenta_id, cli_id) =
            setup_cc_escenario().await;

        let turno1 = abrir_turno(&db, caja_id, 10_000).await.unwrap();

        let venta = registrar_venta(
            &db,
            caja_id,
            Role::Caja,
            NuevaVentaInput {
                idempotency_key: "v-cc-1".into(),
                cliente_id: Some(cli_id),
                descuento_total_bp: 0,
                items: vec![ItemVentaInput {
                    producto_id: prod_id,
                    cantidad_mili: 2000,
                    descuento_bp: 0,
                }],
                pagos: vec![PagoVentaInput {
                    medio: MedioPago::CuentaCorriente,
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
        let boleta_id = venta.boleta_cc_id.unwrap();

        // Cobro parcial en efectivo (8_000)
        let cobro_ef = registrar_cobro_cc(
            &db,
            caja_id,
            NuevoCobroCcInput {
                idempotency_key: "cob-ef-1".into(),
                boleta_id,
                medio: MedioCobroCc::Efectivo,
                monto_centavos: 8_000,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(cobro_ef.saldo_restante_centavos, 12_000);
        assert_eq!(cobro_ef.estado_boleta, EstadoBoletaCc::Abierta);

        // Idempotencia y conflicto
        let rep = registrar_cobro_cc(
            &db,
            caja_id,
            NuevoCobroCcInput {
                idempotency_key: "cob-ef-1".into(),
                boleta_id,
                medio: MedioCobroCc::Efectivo,
                monto_centavos: 8_000,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            },
        )
        .await
        .unwrap();
        assert!(rep.reused);
        assert_eq!(rep.movimiento_id, cobro_ef.movimiento_id);

        let conf = registrar_cobro_cc(
            &db,
            caja_id,
            NuevoCobroCcInput {
                idempotency_key: "cob-ef-1".into(),
                boleta_id,
                medio: MedioCobroCc::Efectivo,
                monto_centavos: 9_000,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            },
        )
        .await;
        assert!(matches!(conf, Err(CcError::IdempotencyConflict)));

        // Cobro restante por transferencia (12_000) -> cancela boleta y emite CANCELACION_CC
        let cobro_tr = registrar_cobro_cc(
            &db,
            caja_id,
            NuevoCobroCcInput {
                idempotency_key: "cob-tr-1".into(),
                boleta_id,
                medio: MedioCobroCc::Transferencia,
                monto_centavos: 12_000,
                nombre_tarjeta: None,
                cuenta_destino_id: Some(cuenta_id),
                estado_transferencia: Some(EstadoTransferencia::Verificada),
                referencia_corta: Some("TR-1".into()),
            },
        )
        .await
        .unwrap();
        assert_eq!(cobro_tr.saldo_restante_centavos, 0);
        assert_eq!(cobro_tr.estado_boleta, EstadoBoletaCc::Cancelada);
        let comp_cancel_id = cobro_tr.comprobante_cancelacion_id.unwrap();

        // Cierre turno1: 10_000 + 8_000 = 18_000 (transferencia no suma)
        cerrar_turno_ciego(&db, turno1.id, caja_id, Role::Caja, 18_000)
            .await
            .unwrap();
        let arq1_antes = obtener_arqueo_admin(&db, turno1.id).await.unwrap();
        assert_eq!(arq1_antes.saldo_teorico_centavos, Some(18_000));

        // Trigger bloquea UPDATE y DELETE en cc_movimientos
        let upd_err = db
            .writer()
            .execute(move |conn| {
                conn.execute(
                    "UPDATE cc_movimientos SET monto_centavos = 1 WHERE id = ?1",
                    [cobro_ef.movimiento_id],
                )
                .map_err(DbError::from)
            })
            .await;
        assert!(upd_err.is_err());

        // Reversión de cobro_tr sin autorización -> AutorizacionSupervisorRequerida
        let err_auth = revertir_cobro_cc(
            &db,
            caja_id,
            Role::Caja,
            cobro_tr.movimiento_id,
            RevertirCobroCcInput {
                idempotency_key: "rev-noauth".into(),
                motivo: "Error".into(),
                impactar_caja: false,
                supervisor_auth: None,
            },
        )
        .await;
        assert!(matches!(err_auth, Err(CcError::AutorizacionSupervisorRequerida)));

        // Reversión con PIN válido sobre cobro_tr -> reabre boleta y anula CANCELACION_CC
        let rev = revertir_cobro_cc(
            &db,
            caja_id,
            Role::Caja,
            cobro_tr.movimiento_id,
            RevertirCobroCcInput {
                idempotency_key: "rev-1".into(),
                motivo: "Transferencia rechazada".into(),
                impactar_caja: false,
                supervisor_auth: Some(SupervisorAuthInput {
                    username: "admin_u".into(),
                    pin: "9876".into(),
                }),
            },
        )
        .await
        .unwrap();
        assert_eq!(rev.estado_boleta, EstadoBoletaCc::Abierta);
        assert_eq!(rev.saldo_pendiente_centavos, 12_000);
        assert_eq!(rev.comprobantes_anulados, 1);

        let est_comp: String = db
            .reader()
            .query(move |conn| {
                Ok(conn.query_row(
                    "SELECT estado FROM comprobantes WHERE id = ?1",
                    [comp_cancel_id],
                    |r| r.get(0),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(est_comp, "ANULADO");

        // Segunda reversión bloqueada
        let rev2 = revertir_cobro_cc(
            &db,
            caja_id,
            Role::Caja,
            cobro_tr.movimiento_id,
            RevertirCobroCcInput {
                idempotency_key: "rev-2".into(),
                motivo: "Otro intento".into(),
                impactar_caja: false,
                supervisor_auth: Some(SupervisorAuthInput {
                    username: "admin_u".into(),
                    pin: "9876".into(),
                }),
            },
        )
        .await;
        assert!(matches!(rev2, Err(CcError::DobleReversion(_))));

        // Turno cerrado conserva intacto su saldo teórico
        let arq1_despues = obtener_arqueo_admin(&db, turno1.id).await.unwrap();
        assert_eq!(arq1_despues.saldo_teorico_centavos, Some(18_000));
        assert_eq!(arq1_despues.diferencia_centavos, Some(0));
    }
}
