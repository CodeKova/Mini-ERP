use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};

use super::AuthError;

fn argon2_instance() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

/// Genera un hash `Argon2id` con *salt* aleatorio criptográfico.
pub fn hash_secret(secret: &str) -> Result<String, AuthError> {
    let salt = SaltString::generate(&mut OsRng);
    argon2_instance()
        .hash_password(secret.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AuthError::HashError(e.to_string()))
}

/// Verifica un secreto en texto plano contra un hash `Argon2id` almacenado.
pub fn verify_secret(secret: &str, encoded_hash: &str) -> Result<bool, AuthError> {
    let parsed = PasswordHash::new(encoded_hash)
        .map_err(|e| AuthError::HashError(e.to_string()))?;
    Ok(argon2_instance()
        .verify_password(secret.as_bytes(), &parsed)
        .is_ok())
}
