use rusqlite::{Connection, OptionalExtension};
use thiserror::Error;

use crate::auth::password::verify_secret;
use crate::db::DbError;
use crate::domain::ventas::VentaError;

#[derive(Debug, Error)]
pub enum SupervisorAuthError {
    #[error("credenciales o PIN de supervisor inválidos")]
    CredencialesInvalidas,
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

/// Verifica credenciales de supervisor (`username` + `PIN` Argon2id) dentro de una transacción SQLite.
pub fn verificar_pin_supervisor_conn_base(
    conn: &Connection,
    username: &str,
    pin: &str,
) -> Result<i64, SupervisorAuthError> {
    let username_trim = username.trim();
    if username_trim.is_empty() || pin.is_empty() {
        return Err(SupervisorAuthError::CredencialesInvalidas);
    }

    let row: Option<(i64, Option<String>, String, i64)> = conn
        .query_row(
            "SELECT id, pin_supervisor_hash, rol, activo FROM usuarios WHERE username = ?1",
            [username_trim],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()
        .map_err(DbError::from)?;

    let Some((user_id, pin_hash_opt, rol, activo)) = row else {
        return Err(SupervisorAuthError::CredencialesInvalidas);
    };

    if activo != 1 || rol != "ADMIN" {
        return Err(SupervisorAuthError::CredencialesInvalidas);
    }

    let Some(pin_hash) = pin_hash_opt else {
        return Err(SupervisorAuthError::CredencialesInvalidas);
    };

    let valid = verify_secret(pin, &pin_hash).unwrap_or(false);
    if !valid {
        return Err(SupervisorAuthError::CredencialesInvalidas);
    }

    Ok(user_id)
}

/// Adaptador de verificación de supervisor para operaciones de venta.
pub fn verificar_pin_supervisor_conn(
    conn: &Connection,
    username: &str,
    pin: &str,
) -> Result<i64, VentaError> {
    verificar_pin_supervisor_conn_base(conn, username, pin).map_err(|err| match err {
        SupervisorAuthError::CredencialesInvalidas => VentaError::PinSupervisorInvalido,
        SupervisorAuthError::Db(db_err) => VentaError::Db(db_err),
    })
}
