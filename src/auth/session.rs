use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::RngCore;
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::db::{Database, DbError};

use super::password::{hash_secret, verify_secret};
use super::rbac::{AuthenticatedUser, Role};
use super::AuthError;

pub const SESSION_COOKIE_NAME: &str = "erp_session";

pub fn now_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn generate_token() -> String {
    let mut bytes = [0_u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

/// Autentica un usuario contra `usuarios` (con `Argon2id`) y emite una sesión en `sesiones`.
pub async fn authenticate_user(
    db: &Database,
    username: &str,
    password: &str,
    ttl_hours: u64,
) -> Result<(AuthenticatedUser, String), AuthError> {
    let pwd = password.to_string();
    let uname = username.to_string();
    let row: Option<(i64, String, String, String, i64)> = db
        .reader()
        .query(move |conn| {
            let res = conn
                .query_row(
                    "SELECT id, username, password_hash, rol, activo FROM usuarios WHERE username = ?1",
                    [uname],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
                )
                .optional()?;
            Ok(res)
        })
        .await?;

    let (user_id, db_username, password_hash, rol_str, activo) =
        row.ok_or(AuthError::InvalidCredentials)?;

    if activo != 1 {
        return Err(AuthError::InvalidCredentials);
    }

    let valid = tokio::task::spawn_blocking(move || verify_secret(&pwd, &password_hash))
        .await
        .map_err(|e| AuthError::HashError(e.to_string()))??;
    if !valid {
        return Err(AuthError::InvalidCredentials);
    }

    let rol = Role::parse(&rol_str).ok_or(AuthError::InvalidCredentials)?;
    let raw_token = generate_token();
    let token_hash = hash_token(&raw_token);
    let creado_ts = now_unix_ts();
    let expira_ts = creado_ts + (ttl_hours as i64) * 3600;

    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO sesiones (usuario_id, token_hash, creado_ts, expira_ts, revocada_ts)
                 VALUES (?1, ?2, ?3, ?4, NULL)",
                rusqlite::params![user_id, token_hash, creado_ts, expira_ts],
            )?;
            Ok(())
        })
        .await?;

    Ok((
        AuthenticatedUser {
            user_id,
            username: db_username,
            rol,
        },
        raw_token,
    ))
}

/// Valida una sesión en servidor por existencia, vigencia y estado activo del usuario.
pub async fn validate_session(db: &Database, token: &str) -> Result<AuthenticatedUser, AuthError> {
    let token_hash = hash_token(token);
    let now = now_unix_ts();

    let row: Option<(i64, String, String, i64, i64, Option<i64>)> = db
        .reader()
        .query(move |conn| {
            let res = conn
                .query_row(
                    "SELECT u.id, u.username, u.rol, u.activo, s.expira_ts, s.revocada_ts
                     FROM sesiones s
                     JOIN usuarios u ON u.id = s.usuario_id
                     WHERE s.token_hash = ?1",
                    [token_hash],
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
                .optional()?;
            Ok(res)
        })
        .await?;

    let (user_id, username, rol_str, activo, expira_ts, revocada_ts) =
        row.ok_or(AuthError::Unauthorized)?;

    if activo != 1 || revocada_ts.is_some() || expira_ts <= now {
        return Err(AuthError::Unauthorized);
    }

    let rol = Role::parse(&rol_str).ok_or(AuthError::Unauthorized)?;
    Ok(AuthenticatedUser {
        user_id,
        username,
        rol,
    })
}

/// Revoca una sesión específica por token.
pub async fn revoke_session(db: &Database, token: &str) -> Result<(), AuthError> {
    let token_hash = hash_token(token);
    let now = now_unix_ts();
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE sesiones SET revocada_ts = ?1 WHERE token_hash = ?2 AND revocada_ts IS NULL",
                rusqlite::params![now, token_hash],
            )?;
            Ok(())
        })
        .await?;
    Ok(())
}

/// Crea o resetea el usuario `ADMIN` localmente con `Argon2id` y revoca todas sus sesiones previas.
pub fn reset_admin(db: &Database, username: &str, new_password: &str) -> Result<(), AuthError> {
    let password_hash = hash_secret(new_password)?;
    let uname = username.to_string();
    let now = now_unix_ts();

    db.writer().execute_blocking(move |conn| {
        let existing_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM usuarios WHERE username = ?1",
                [&uname],
                |r| r.get(0),
            )
            .optional()?;

        let user_id = match existing_id {
            Some(id) => {
                conn.execute(
                    "UPDATE usuarios SET password_hash = ?1, rol = 'ADMIN', activo = 1 WHERE id = ?2",
                    rusqlite::params![password_hash, id],
                )?;
                id
            }
            None => {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
                     VALUES (?1, ?2, NULL, 'ADMIN', 1, ?3)",
                    rusqlite::params![uname, password_hash, now],
                )?;
                conn.last_insert_rowid()
            }
        };

        conn.execute(
            "UPDATE sesiones SET revocada_ts = ?1 WHERE usuario_id = ?2 AND revocada_ts IS NULL",
            rusqlite::params![now, user_id],
        )?;
        conn.execute(
            "UPDATE api_tokens SET revocada_ts = ?1 WHERE usuario_id = ?2 AND revocada_ts IS NULL",
            rusqlite::params![now, user_id],
        )?;
        Ok(())
    })?;

    Ok(())
}

/// Verifica el `PIN` de supervisor almacenado con `Argon2id`.
pub async fn verify_supervisor_pin(
    db: &Database,
    user_id: i64,
    pin: &str,
) -> Result<bool, AuthError> {
    let pin_hash: Option<String> = db
        .reader()
        .query(move |conn| {
            let res = conn
                .query_row(
                    "SELECT pin_supervisor_hash FROM usuarios WHERE id = ?1 AND activo = 1",
                    [user_id],
                    |r| r.get::<_, Option<String>>(0),
                )
                .optional()?
                .flatten();
            Ok(res)
        })
        .await?;

    match pin_hash {
        Some(hash) => {
            let pin_owned = pin.to_string();
            tokio::task::spawn_blocking(move || verify_secret(&pin_owned, &hash))
                .await
                .map_err(|e| AuthError::HashError(e.to_string()))?
        }
        None => Ok(false),
    }
}

/// Crea un usuario operativo (para administración y pruebas).
pub async fn create_user(
    db: &Database,
    username: &str,
    password: &str,
    pin_supervisor: Option<&str>,
    rol: Role,
) -> Result<i64, AuthError> {
    let pwd = password.to_string();
    let pin_owned = pin_supervisor.map(str::to_string);
    let (password_hash, pin_hash) = tokio::task::spawn_blocking(move || -> Result<_, AuthError> {
        let ph = hash_secret(&pwd)?;
        let pinh = match pin_owned {
            Some(p) => Some(hash_secret(&p)?),
            None => None,
        };
        Ok((ph, pinh))
    })
    .await
    .map_err(|e| AuthError::HashError(e.to_string()))??;
    let uname = username.to_string();
    let rol_str = rol.as_str().to_string();
    let now = now_unix_ts();

    let id = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO usuarios (username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
                 VALUES (?1, ?2, ?3, ?4, 1, ?5)",
                rusqlite::params![uname, password_hash, pin_hash, rol_str, now],
            )
            .map_err(DbError::Sqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await?;

    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn instalacion_limpia_rechaza_credenciales_por_defecto() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("clean.db"), 5000).unwrap();

        let res = authenticate_user(&db, "admin", "admin", 12).await;
        assert!(matches!(res, Err(AuthError::InvalidCredentials)));
    }

    #[tokio::test]
    async fn reset_admin_crea_admin_y_revoca_sesiones_previas() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("reset.db"), 5000).unwrap();

        reset_admin(&db, "admin", "clave-inicial-123").unwrap();
        let (_user, token1) = authenticate_user(&db, "admin", "clave-inicial-123", 12)
            .await
            .unwrap();
        assert!(validate_session(&db, &token1).await.is_ok());

        reset_admin(&db, "admin", "clave-nueva-456").unwrap();
        assert!(matches!(
            validate_session(&db, &token1).await,
            Err(AuthError::Unauthorized)
        ));

        let (user2, token2) = authenticate_user(&db, "admin", "clave-nueva-456", 12)
            .await
            .unwrap();
        assert_eq!(user2.rol, Role::Admin);
        assert!(validate_session(&db, &token2).await.is_ok());
    }

    #[tokio::test]
    async fn pin_supervisor_y_matriz_rbac() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("rbac.db"), 5000).unwrap();

        let uid = create_user(&db, "sup1", "pass123", Some("9876"), Role::Caja)
            .await
            .unwrap();

        assert!(verify_supervisor_pin(&db, uid, "9876").await.unwrap());
        assert!(!verify_supervisor_pin(&db, uid, "0000").await.unwrap());

        assert!(Role::Admin.can_access(super::super::rbac::Area::Admin));
        assert!(Role::Admin.can_access(super::super::rbac::Area::Caja));
        assert!(Role::Admin.can_access(super::super::rbac::Area::Pos));

        assert!(!Role::Caja.can_access(super::super::rbac::Area::Admin));
        assert!(Role::Caja.can_access(super::super::rbac::Area::Caja));
        assert!(Role::Caja.can_access(super::super::rbac::Area::Pos));

        assert!(!Role::Vendedor.can_access(super::super::rbac::Area::Admin));
        assert!(!Role::Vendedor.can_access(super::super::rbac::Area::Caja));
        assert!(Role::Vendedor.can_access(super::super::rbac::Area::Pos));
    }
}
