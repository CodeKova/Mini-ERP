use rusqlite::{Connection, OptionalExtension};

use crate::auth::password::verify_secret;
use crate::db::DbError;
use crate::domain::ventas::VentaError;

/// Verifica credenciales de supervisor (`username` + `PIN` Argon2id) dentro de una transacción SQLite.
pub fn verificar_pin_supervisor_conn(
    conn: &Connection,
    username: &str,
    pin: &str,
) -> Result<i64, VentaError> {
    let username_trim = username.trim();
    if username_trim.is_empty() || pin.is_empty() {
        return Err(VentaError::PinSupervisorInvalido);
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
        return Err(VentaError::PinSupervisorInvalido);
    };

    if activo != 1 || rol != "ADMIN" {
        return Err(VentaError::PinSupervisorInvalido);
    }

    let Some(pin_hash) = pin_hash_opt else {
        return Err(VentaError::PinSupervisorInvalido);
    };

    let valid = verify_secret(pin, &pin_hash).unwrap_or(false);
    if !valid {
        return Err(VentaError::PinSupervisorInvalido);
    }

    Ok(user_id)
}
