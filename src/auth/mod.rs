pub mod password;
pub mod rbac;
pub mod session;
pub mod supervisor;
pub mod tokens;

use crate::db::DbError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error("credenciales inválidas")]
    InvalidCredentials,
    #[error("sesión inválida o expirada")]
    Unauthorized,
    #[error("acceso denegado para el rol actual")]
    Forbidden,
    #[error("datos inválidos: {0}")]
    InvalidInput(String),
    #[error("error de hash Argon2id: {0}")]
    HashError(String),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}
