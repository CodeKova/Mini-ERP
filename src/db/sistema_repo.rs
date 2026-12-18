use rusqlite::OptionalExtension;
use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

use super::{Database, DbError};

fn now_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize)]
pub struct InvarianteEstado {
    pub codigo: &'static str,
    pub nombre: &'static str,
    pub estado: &'static str,
    pub detalle: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SistemaEstado {
    pub sqlite_version: String,
    pub journal_mode: String,
    pub synchronous: i64,
    pub foreign_keys: i64,
    pub fts5_enabled: bool,
    pub invariantes: Vec<InvarianteEstado>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SesionSistemaRow {
    pub sesion_id: i64,
    pub usuario_id: i64,
    pub username: String,
    pub rol: String,
    pub creado_ts: i64,
    pub expira_ts: i64,
    pub revocada_ts: Option<i64>,
    pub estado: String,
    pub es_actual: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminAuditoriaRow {
    pub id: i64,
    pub usuario_id: i64,
    pub username: String,
    pub accion: String,
    pub objetivo_tipo: String,
    pub objetivo_id: String,
    pub detalle: Option<String>,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsuarioCajaRow {
    pub id: i64,
    pub username: String,
    pub activo: bool,
    pub creado_ts: i64,
    pub sesiones_activas: i64,
}

#[derive(Debug, Error)]
pub enum UsuarioGestionError {
    #[error("username inválido (3 a 32 caracteres alfanuméricos, _, - o .)")]
    UsernameInvalido,
    #[error("ya existe un usuario con ese username")]
    UsernameDuplicado,
    #[error("usuario no encontrado")]
    NoEncontrado,
    #[error("no se permite mutar cuentas administrativas desde el CRUD de operadores CAJA")]
    ObjetivoProtegido,
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

impl From<rusqlite::Error> for UsuarioGestionError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Db(DbError::Sqlite(value))
    }
}

pub fn validar_username_caja(username: &str) -> bool {
    let len = username.len();
    (3..=32).contains(&len)
        && username
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

#[derive(Debug, Error)]
pub enum RevocarSesionError {
    #[error("sesión no encontrada")]
    NoEncontrada,
    #[error("no se permite revocar la propia sesión administrativa actual")]
    AutoRevocacion,
    #[error("la sesión ya fue revocada previamente")]
    YaRevocada,
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

impl From<rusqlite::Error> for RevocarSesionError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Db(DbError::Sqlite(value))
    }
}

/// Consulta read-only de los pragmas SQLite y estado de las invariantes del núcleo.
pub async fn consultar_estado_sistema(db: &Database) -> Result<SistemaEstado, DbError> {
    db.reader()
        .query(|conn| {
            let sqlite_version: String =
                conn.query_row("SELECT sqlite_version();", [], |r| r.get(0))?;
            let journal_mode: String =
                conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0))?;
            let synchronous: i64 =
                conn.query_row("PRAGMA synchronous;", [], |r| r.get(0))?;
            let foreign_keys: i64 =
                conn.query_row("PRAGMA foreign_keys;", [], |r| r.get(0))?;
            let fts5_flag: i64 = conn.query_row(
                "SELECT sqlite_compileoption_used('ENABLE_FTS5');",
                [],
                |r| r.get(0),
            )?;
            let fts5_enabled = fts5_flag == 1;

            let db_01_ok = journal_mode.eq_ignore_ascii_case("wal")
                && synchronous == 2
                && foreign_keys == 1
                && fts5_enabled;

            let invariantes = vec![
                InvarianteEstado {
                    codigo: "INV-DB-01",
                    nombre: "Durabilidad WAL + FULL",
                    estado: if db_01_ok { "ACTIVA" } else { "DEGRADADA" },
                    detalle: format!(
                        "SQLite {sqlite_version} · journal_mode={journal_mode} · synchronous={synchronous} · foreign_keys={foreign_keys}"
                    ),
                },
                InvarianteEstado {
                    codigo: "INV-DB-02",
                    nombre: "Escritor único serializado",
                    estado: "ACTIVA",
                    detalle: "DbWriter dedicado (BEGIN IMMEDIATE) separado de DbReader (query_only=ON)".to_string(),
                },
                InvarianteEstado {
                    codigo: "INV-DB-03",
                    nombre: "Idempotencia monetaria",
                    estado: "ACTIVA",
                    detalle: "idempotency_key UUIDv4 con índice UNIQUE en operaciones monetarias".to_string(),
                },
                InvarianteEstado {
                    codigo: "INV-MONEY-01",
                    nombre: "Aritmética entera exacta",
                    estado: "ACTIVA",
                    detalle: "Centavos, BasisPoints y MiliUnidades en i64 (aritmética entera exacta)".to_string(),
                },
                InvarianteEstado {
                    codigo: "INV-MONEY-02",
                    nombre: "Redondeo Half-Up",
                    estado: "ACTIVA",
                    detalle: "RoundingStrategy::MidpointAwayFromZero en precios de venta".to_string(),
                },
                InvarianteEstado {
                    codigo: "INV-PERF-01",
                    nombre: "Desnormalización transaccional",
                    estado: "ACTIVA",
                    detalle: "Saldos y timestamps atómicos para alertas en < 5 ms".to_string(),
                },
                InvarianteEstado {
                    codigo: "INV-SEC-01",
                    nombre: "RBAC y Argon2id en backend",
                    estado: "ACTIVA",
                    detalle: "Roles cerrados ADMIN/CAJA, Argon2id y sesiones SHA-256 HttpOnly".to_string(),
                },
            ];

            Ok(SistemaEstado {
                sqlite_version,
                journal_mode,
                synchronous,
                foreign_keys,
                fts5_enabled,
                invariantes,
            })
        })
        .await
}

/// Lista sesiones recientes sin exponer `token_hash` ni tokens en claro.
pub async fn listar_sesiones_sistema(
    db: &Database,
    current_token_hash: &str,
) -> Result<Vec<SesionSistemaRow>, DbError> {
    let current_hash = current_token_hash.to_string();
    let now = now_unix_ts();

    db.reader()
        .query(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT s.id, s.usuario_id, u.username, u.rol, s.creado_ts, s.expira_ts, s.revocada_ts,
                        CASE WHEN s.token_hash = ?1 THEN 1 ELSE 0 END AS es_actual
                 FROM sesiones s
                 JOIN usuarios u ON u.id = s.usuario_id
                 ORDER BY s.creado_ts DESC, s.id DESC
                 LIMIT 100",
            )?;
            let rows = stmt
                .query_map([current_hash], |r| {
                    let revocada_ts: Option<i64> = r.get(6)?;
                    let expira_ts: i64 = r.get(5)?;
                    let es_actual: i64 = r.get(7)?;
                    let estado = if revocada_ts.is_some() {
                        "REVOCADA".to_string()
                    } else if expira_ts <= now {
                        "EXPIRADA".to_string()
                    } else {
                        "ACTIVA".to_string()
                    };
                    Ok(SesionSistemaRow {
                        sesion_id: r.get(0)?,
                        usuario_id: r.get(1)?,
                        username: r.get(2)?,
                        rol: r.get(3)?,
                        creado_ts: r.get(4)?,
                        expira_ts,
                        revocada_ts,
                        estado,
                        es_actual: es_actual == 1,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
}

/// Lista eventos recientes de la tabla inmutable `admin_auditoria`.
pub async fn listar_auditoria_admin(
    db: &Database,
    limit: usize,
) -> Result<Vec<AdminAuditoriaRow>, DbError> {
    let lim = limit.clamp(1, 200) as i64;
    db.reader()
        .query(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT a.id, a.usuario_id, u.username, a.accion, a.objetivo_tipo, a.objetivo_id, a.detalle, a.creado_ts
                 FROM admin_auditoria a
                 JOIN usuarios u ON u.id = a.usuario_id
                 ORDER BY a.creado_ts DESC, a.id DESC
                 LIMIT ?1",
            )?;
            let rows = stmt
                .query_map([lim], |r| {
                    Ok(AdminAuditoriaRow {
                        id: r.get(0)?,
                        usuario_id: r.get(1)?,
                        username: r.get(2)?,
                        accion: r.get(3)?,
                        objetivo_tipo: r.get(4)?,
                        objetivo_id: r.get(5)?,
                        detalle: r.get(6)?,
                        creado_ts: r.get(7)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
}

/// Revoca una sesión ajena en transacción `BEGIN IMMEDIATE` y registra el evento en `admin_auditoria`.
pub async fn revocar_sesion_con_auditoria(
    db: &Database,
    actor_user_id: i64,
    current_token_hash: &str,
    target_sesion_id: i64,
    detalle: Option<String>,
) -> Result<(), RevocarSesionError> {
    let current_hash = current_token_hash.to_string();
    let now = now_unix_ts();

    db.writer()
        .execute(move |conn| {
            let row: Option<(i64, String, Option<i64>)> = conn
                .query_row(
                    "SELECT id, token_hash, revocada_ts FROM sesiones WHERE id = ?1",
                    [target_sesion_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;

            let Some((sesion_id, target_hash, revocada_ts)) = row else {
                return Err(DbError::Migration("__NO_ENCONTRADA__".to_string()));
            };

            if target_hash == current_hash {
                return Err(DbError::Migration("__AUTO_REVOCACION__".to_string()));
            }
            if revocada_ts.is_some() {
                return Err(DbError::Migration("__YA_REVOCADA__".to_string()));
            }

            let updated = conn.execute(
                "UPDATE sesiones SET revocada_ts = ?1 WHERE id = ?2 AND revocada_ts IS NULL",
                rusqlite::params![now, sesion_id],
            )?;
            if updated == 0 {
                return Err(DbError::Migration("__YA_REVOCADA__".to_string()));
            }

            conn.execute(
                "INSERT INTO admin_auditoria (usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts)
                 VALUES (?1, 'REVOCAR_SESION', 'sesion', ?2, ?3, ?4)",
                rusqlite::params![
                    actor_user_id,
                    sesion_id.to_string(),
                    detalle,
                    now
                ],
            )?;

            Ok(())
        })
        .await
        .map_err(|err| match &err {
            DbError::Migration(tag) if tag == "__NO_ENCONTRADA__" => {
                RevocarSesionError::NoEncontrada
            }
            DbError::Migration(tag) if tag == "__AUTO_REVOCACION__" => {
                RevocarSesionError::AutoRevocacion
            }
            DbError::Migration(tag) if tag == "__YA_REVOCADA__" => {
                RevocarSesionError::YaRevocada
            }
            _ => RevocarSesionError::Db(err),
        })
}

/// Lista operadores con rol `CAJA` sin exponer hashes de contraseña ni PIN.
pub async fn listar_usuarios_caja(db: &Database) -> Result<Vec<UsuarioCajaRow>, DbError> {
    let now = now_unix_ts();
    db.reader()
        .query(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT u.id, u.username, u.activo, u.creado_ts,
                        (SELECT COUNT(*) FROM sesiones s
                         WHERE s.usuario_id = u.id AND s.revocada_ts IS NULL AND s.expira_ts > ?1) AS sesiones_activas
                 FROM usuarios u
                 WHERE u.rol = 'CAJA'
                 ORDER BY u.username ASC",
            )?;
            let rows = stmt
                .query_map([now], |r| {
                    let activo_int: i64 = r.get(2)?;
                    Ok(UsuarioCajaRow {
                        id: r.get(0)?,
                        username: r.get(1)?,
                        activo: activo_int == 1,
                        creado_ts: r.get(3)?,
                        sesiones_activas: r.get(4)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
}

/// Obtiene `(password_hash, pin_supervisor_hash)` de un `ADMIN` activo para validar rotación de PIN.
pub async fn obtener_credenciales_admin(
    db: &Database,
    admin_user_id: i64,
) -> Result<Option<(String, Option<String>)>, DbError> {
    db.reader()
        .query(move |conn| {
            let row = conn
                .query_row(
                    "SELECT password_hash, pin_supervisor_hash
                     FROM usuarios
                     WHERE id = ?1 AND rol = 'ADMIN' AND activo = 1",
                    [admin_user_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            Ok(row)
        })
        .await
}

/// Crea un operador `CAJA` en transacción `BEGIN IMMEDIATE` y registra `CREAR_USUARIO_CAJA` en `admin_auditoria`.
pub async fn crear_usuario_caja_con_auditoria(
    db: &Database,
    actor_user_id: i64,
    username: &str,
    password_hash: &str,
    detalle: Option<String>,
) -> Result<i64, UsuarioGestionError> {
    let uname = username.trim().to_string();
    if !validar_username_caja(&uname) {
        return Err(UsuarioGestionError::UsernameInvalido);
    }
    let pwd_hash = password_hash.to_string();
    let now = now_unix_ts();

    db.writer()
        .execute(move |conn| {
            match conn.execute(
                "INSERT INTO usuarios (username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
                 VALUES (?1, ?2, NULL, 'CAJA', 1, ?3)",
                rusqlite::params![uname, pwd_hash, now],
            ) {
                Ok(_) => {}
                Err(rusqlite::Error::SqliteFailure(err, _))
                    if err.code == rusqlite::ErrorCode::ConstraintViolation =>
                {
                    return Err(DbError::Migration("__USERNAME_DUPLICADO__".to_string()));
                }
                Err(e) => return Err(DbError::Sqlite(e)),
            }

            let new_id = conn.last_insert_rowid();
            let audit_detalle = detalle.or_else(|| Some(format!("Alta operador CAJA '{uname}'")));
            conn.execute(
                "INSERT INTO admin_auditoria (usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts)
                 VALUES (?1, 'CREAR_USUARIO_CAJA', 'USUARIO', ?2, ?3, ?4)",
                rusqlite::params![actor_user_id, new_id.to_string(), audit_detalle, now],
            )?;
            Ok(new_id)
        })
        .await
        .map_err(|err| match &err {
            DbError::Migration(tag) if tag == "__USERNAME_DUPLICADO__" => {
                UsuarioGestionError::UsernameDuplicado
            }
            _ => UsuarioGestionError::Db(err),
        })
}

/// Activa o desactiva un usuario `CAJA` en `BEGIN IMMEDIATE`; al desactivar revoca sus sesiones activas.
pub async fn cambiar_estado_usuario_caja_con_auditoria(
    db: &Database,
    actor_user_id: i64,
    target_user_id: i64,
    activo: bool,
    detalle: Option<String>,
) -> Result<(), UsuarioGestionError> {
    let now = now_unix_ts();
    let activo_int: i64 = if activo { 1 } else { 0 };
    let accion = if activo {
        "ACTIVAR_USUARIO_CAJA"
    } else {
        "DESACTIVAR_USUARIO_CAJA"
    };

    db.writer()
        .execute(move |conn| {
            let rol: Option<String> = conn
                .query_row(
                    "SELECT rol FROM usuarios WHERE id = ?1",
                    [target_user_id],
                    |r| r.get(0),
                )
                .optional()?;

            let Some(rol) = rol else {
                return Err(DbError::Migration("__NO_ENCONTRADO__".to_string()));
            };
            if rol != "CAJA" {
                return Err(DbError::Migration("__OBJETIVO_PROTEGIDO__".to_string()));
            }

            conn.execute(
                "UPDATE usuarios SET activo = ?1 WHERE id = ?2 AND rol = 'CAJA'",
                rusqlite::params![activo_int, target_user_id],
            )?;

            if !activo {
                conn.execute(
                    "UPDATE sesiones SET revocada_ts = ?1 WHERE usuario_id = ?2 AND revocada_ts IS NULL",
                    rusqlite::params![now, target_user_id],
                )?;
            }

            conn.execute(
                "INSERT INTO admin_auditoria (usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts)
                 VALUES (?1, ?2, 'USUARIO', ?3, ?4, ?5)",
                rusqlite::params![
                    actor_user_id,
                    accion,
                    target_user_id.to_string(),
                    detalle,
                    now
                ],
            )?;

            Ok(())
        })
        .await
        .map_err(|err| match &err {
            DbError::Migration(tag) if tag == "__NO_ENCONTRADO__" => {
                UsuarioGestionError::NoEncontrado
            }
            DbError::Migration(tag) if tag == "__OBJETIVO_PROTEGIDO__" => {
                UsuarioGestionError::ObjetivoProtegido
            }
            _ => UsuarioGestionError::Db(err),
        })
}

/// Resetea la contraseña de un usuario `CAJA` y revoca atómicamente sus sesiones activas.
pub async fn resetear_password_usuario_caja_con_auditoria(
    db: &Database,
    actor_user_id: i64,
    target_user_id: i64,
    new_password_hash: &str,
    detalle: Option<String>,
) -> Result<(), UsuarioGestionError> {
    let now = now_unix_ts();
    let pwd_hash = new_password_hash.to_string();

    db.writer()
        .execute(move |conn| {
            let rol: Option<String> = conn
                .query_row(
                    "SELECT rol FROM usuarios WHERE id = ?1",
                    [target_user_id],
                    |r| r.get(0),
                )
                .optional()?;

            let Some(rol) = rol else {
                return Err(DbError::Migration("__NO_ENCONTRADO__".to_string()));
            };
            if rol != "CAJA" {
                return Err(DbError::Migration("__OBJETIVO_PROTEGIDO__".to_string()));
            }

            conn.execute(
                "UPDATE usuarios SET password_hash = ?1 WHERE id = ?2 AND rol = 'CAJA'",
                rusqlite::params![pwd_hash, target_user_id],
            )?;

            conn.execute(
                "UPDATE sesiones SET revocada_ts = ?1 WHERE usuario_id = ?2 AND revocada_ts IS NULL",
                rusqlite::params![now, target_user_id],
            )?;

            let audit_detalle = detalle.or_else(|| Some("Reset de contraseña operador CAJA".to_string()));
            conn.execute(
                "INSERT INTO admin_auditoria (usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts)
                 VALUES (?1, 'RESETEAR_PASSWORD_CAJA', 'USUARIO', ?2, ?3, ?4)",
                rusqlite::params![actor_user_id, target_user_id.to_string(), audit_detalle, now],
            )?;

            Ok(())
        })
        .await
        .map_err(|err| match &err {
            DbError::Migration(tag) if tag == "__NO_ENCONTRADO__" => {
                UsuarioGestionError::NoEncontrado
            }
            DbError::Migration(tag) if tag == "__OBJETIVO_PROTEGIDO__" => {
                UsuarioGestionError::ObjetivoProtegido
            }
            _ => UsuarioGestionError::Db(err),
        })
}

/// Actualiza `pin_supervisor_hash` del `ADMIN` y registra `ROTAR_PIN_SUPERVISOR` sin exponer secretos.
pub async fn rotar_pin_supervisor_con_auditoria(
    db: &Database,
    actor_user_id: i64,
    new_pin_hash: &str,
) -> Result<(), DbError> {
    let now = now_unix_ts();
    let pin_hash = new_pin_hash.to_string();

    db.writer()
        .execute(move |conn| {
            let updated = conn.execute(
                "UPDATE usuarios SET pin_supervisor_hash = ?1 WHERE id = ?2 AND rol = 'ADMIN' AND activo = 1",
                rusqlite::params![pin_hash, actor_user_id],
            )?;
            if updated == 0 {
                return Err(DbError::Migration("admin no encontrado o inactivo".to_string()));
            }
            conn.execute(
                "INSERT INTO admin_auditoria (usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts)
                 VALUES (?1, 'ROTAR_PIN_SUPERVISOR', 'USUARIO', ?2, ?3, ?4)",
                rusqlite::params![
                    actor_user_id,
                    actor_user_id.to_string(),
                    "Rotación de PIN Supervisor",
                    now
                ],
            )?;
            Ok(())
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::{authenticate_user, create_user, hash_token};
    use tempfile::TempDir;

    async fn setup_db() -> (TempDir, Database) {
        let dir = TempDir::new().expect("tempdir");
        let db_path = dir.path().join("sistema_repo_test.db");
        let db = Database::open(&db_path, 5000).expect("open db");
        (dir, db)
    }

    #[tokio::test]
    async fn consulta_estado_sistema_y_revoca_sesion_con_auditoria() {
        let (_dir, db) = setup_db().await;

        let estado = consultar_estado_sistema(&db)
            .await
            .expect("estado del sistema");
        assert!(estado.journal_mode.eq_ignore_ascii_case("wal"));
        assert_eq!(estado.synchronous, 2);
        assert_eq!(estado.foreign_keys, 1);
        assert!(estado.fts5_enabled);
        assert!(estado.invariantes.len() >= 6);

        let admin_id = create_user(&db, "admin_sys", "Admin#2026", Some("1234"), Role::Admin)
            .await
            .expect("crear admin");
        create_user(&db, "caja_sys", "Caja#2026", None, Role::Caja)
            .await
            .expect("crear caja");

        let (_u_admin, tok_admin) = authenticate_user(&db, "admin_sys", "Admin#2026", 12)
            .await
            .expect("login admin");
        let (_u_caja, _tok_caja) = authenticate_user(&db, "caja_sys", "Caja#2026", 12)
            .await
            .expect("login caja");

        let admin_hash = hash_token(&tok_admin);
        let sesiones = listar_sesiones_sistema(&db, &admin_hash)
            .await
            .expect("listar sesiones");
        assert_eq!(sesiones.len(), 2);

        let sesion_admin = sesiones.iter().find(|s| s.es_actual).expect("sesión actual");
        let sesion_caja = sesiones.iter().find(|s| !s.es_actual).expect("sesión ajena");
        assert_eq!(sesion_caja.estado, "ACTIVA");

        // Auto-revocación rechazada
        let auto_err = revocar_sesion_con_auditoria(
            &db,
            admin_id,
            &admin_hash,
            sesion_admin.sesion_id,
            None,
        )
        .await
        .expect_err("auto-revocación debe fallar");
        assert!(matches!(auto_err, RevocarSesionError::AutoRevocacion));

        // Revocación ajena exitosa + auditoría
        revocar_sesion_con_auditoria(
            &db,
            admin_id,
            &admin_hash,
            sesion_caja.sesion_id,
            Some("Revocación de prueba".to_string()),
        )
        .await
        .expect("revocar sesión ajena");

        let sesiones_post = listar_sesiones_sistema(&db, &admin_hash)
            .await
            .expect("listar post");
        let caja_post = sesiones_post
            .iter()
            .find(|s| s.sesion_id == sesion_caja.sesion_id)
            .expect("sesión caja post");
        assert_eq!(caja_post.estado, "REVOCADA");

        let auditoria = listar_auditoria_admin(&db, 10)
            .await
            .expect("auditoria");
        assert_eq!(auditoria.len(), 1);
        assert_eq!(auditoria[0].accion, "REVOCAR_SESION");
        assert_eq!(auditoria[0].objetivo_id, sesion_caja.sesion_id.to_string());
    }

    #[tokio::test]
    async fn crud_usuarios_caja_y_rotacion_pin_con_auditoria() {
        use crate::auth::password::{hash_secret, verify_secret};
        use crate::auth::session::{validate_session, verify_supervisor_pin};

        let (_dir, db) = setup_db().await;
        let admin_id = create_user(&db, "admin_crud", "Admin#2026", Some("1234"), Role::Admin)
            .await
            .expect("crear admin");

        let hash1 = hash_secret("ClaveCaja#1").expect("hash1");
        let caja_id = crear_usuario_caja_con_auditoria(
            &db,
            admin_id,
            "caja_t2",
            &hash1,
            None,
        )
        .await
        .expect("crear caja");

        // Username duplicado -> UsernameDuplicado
        let dup_err = crear_usuario_caja_con_auditoria(&db, admin_id, "caja_t2", &hash1, None)
            .await
            .expect_err("duplicado debe fallar");
        assert!(matches!(dup_err, UsuarioGestionError::UsernameDuplicado));

        // Login y verificación de sesión activa en listar_usuarios_caja
        let (_u_caja, tok1) = authenticate_user(&db, "caja_t2", "ClaveCaja#1", 12)
            .await
            .expect("login caja");
        let lista = listar_usuarios_caja(&db).await.expect("listar");
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].username, "caja_t2");
        assert!(lista[0].activo);
        assert_eq!(lista[0].sesiones_activas, 1);

        // Protección de ADMIN
        let prot_err =
            cambiar_estado_usuario_caja_con_auditoria(&db, admin_id, admin_id, false, None)
                .await
                .expect_err("no debe mutar ADMIN");
        assert!(matches!(prot_err, UsuarioGestionError::ObjetivoProtegido));

        // Desactivar revoca sesiones
        cambiar_estado_usuario_caja_con_auditoria(
            &db,
            admin_id,
            caja_id,
            false,
            Some("Fin de turno".to_string()),
        )
        .await
        .expect("desactivar");
        assert!(validate_session(&db, &tok1).await.is_err());

        // Reactivar y resetear password revoca nueva sesión
        cambiar_estado_usuario_caja_con_auditoria(&db, admin_id, caja_id, true, None)
            .await
            .expect("reactivar");
        let (_u_caja2, tok2) = authenticate_user(&db, "caja_t2", "ClaveCaja#1", 12)
            .await
            .expect("login caja 2");
        let hash2 = hash_secret("ClaveCaja#2").expect("hash2");
        resetear_password_usuario_caja_con_auditoria(&db, admin_id, caja_id, &hash2, None)
            .await
            .expect("reset password");
        assert!(validate_session(&db, &tok2).await.is_err());
        assert!(authenticate_user(&db, "caja_t2", "ClaveCaja#2", 12)
            .await
            .is_ok());

        // Rotar PIN Supervisor
        let new_pin_hash = hash_secret("5678").expect("pin hash");
        rotar_pin_supervisor_con_auditoria(&db, admin_id, &new_pin_hash)
            .await
            .expect("rotar pin");
        assert!(verify_supervisor_pin(&db, admin_id, "5678").await.unwrap());
        assert!(!verify_supervisor_pin(&db, admin_id, "1234").await.unwrap());

        let (stored_pwd, stored_pin) = obtener_credenciales_admin(&db, admin_id)
            .await
            .unwrap()
            .expect("creds admin");
        assert!(verify_secret("Admin#2026", &stored_pwd).unwrap());
        assert!(stored_pin.is_some());

        let auditoria = listar_auditoria_admin(&db, 20).await.unwrap();
        let acciones: Vec<&str> = auditoria.iter().map(|a| a.accion.as_str()).collect();
        assert!(acciones.contains(&"CREAR_USUARIO_CAJA"));
        assert!(acciones.contains(&"DESACTIVAR_USUARIO_CAJA"));
        assert!(acciones.contains(&"ACTIVAR_USUARIO_CAJA"));
        assert!(acciones.contains(&"RESETEAR_PASSWORD_CAJA"));
        assert!(acciones.contains(&"ROTAR_PIN_SUPERVISOR"));
        assert!(!auditoria
            .iter()
            .any(|a| a.detalle.as_deref().unwrap_or("").contains("5678")));
    }
}
