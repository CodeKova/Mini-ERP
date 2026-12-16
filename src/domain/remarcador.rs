use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::{MoneyError, MAX_REMARCACION_BP, MIN_REMARCACION_BP};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FiltroRemarcacion {
    pub rubro_id: Option<i64>,
    pub marca_id: Option<i64>,
    pub proveedor_id: Option<i64>,
    #[serde(default = "default_solo_activos")]
    pub solo_activos: bool,
}

fn default_solo_activos() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemarcacionPreviewItem {
    pub producto_id: i64,
    pub nombre: String,
    pub precio_actual_centavos: i64,
    pub precio_nuevo_centavos: i64,
    pub variacion_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemarcacionPreview {
    pub porcentaje_bp: i64,
    pub filtros: FiltroRemarcacion,
    pub cantidad_productos: usize,
    pub items: Vec<RemarcacionPreviewItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmarRemarcacionInput {
    pub idempotency_key: String,
    pub porcentaje_bp: i64,
    pub filtros: FiltroRemarcacion,
    pub motivo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemarcacionConfirmada {
    pub remarcacion_id: i64,
    pub idempotency_key: String,
    pub reutilizada: bool,
    pub porcentaje_bp: i64,
    pub motivo: String,
    pub cantidad_productos: usize,
    pub items: Vec<RemarcacionPreviewItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemarcacionHistorialItem {
    pub id: i64,
    pub porcentaje_bp: i64,
    pub motivo: String,
    pub cantidad_productos: i64,
    pub usuario_id: i64,
    pub creado_ts: i64,
}

#[derive(Debug, Error)]
pub enum RemarcadorError {
    #[error("porcentaje de remarcación inválido: {0}")]
    PorcentajeInvalido(String),
    #[error("motivo inválido: {0}")]
    MotivoInvalido(String),
    #[error("idempotency_key inválida: {0}")]
    IdempotencyKeyInvalida(String),
    #[error("conflicto de idempotencia: la clave ya fue usada con otro payload")]
    ConflictoIdempotencia,
    #[error("no hay productos que coincidan con los filtros indicados")]
    SinProductosAfectados,
    #[error("error monetario: {0}")]
    Money(#[from] MoneyError),
    #[error("error de persistencia: {0}")]
    Db(#[from] DbError),
}

impl From<rusqlite::Error> for RemarcadorError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Db(DbError::Sqlite(err))
    }
}

pub fn validar_porcentaje_remarcacion(porcentaje_bp: i64) -> Result<(), RemarcadorError> {
    if porcentaje_bp == 0 || !(MIN_REMARCACION_BP..=MAX_REMARCACION_BP).contains(&porcentaje_bp) {
        return Err(RemarcadorError::PorcentajeInvalido(format!(
            "debe estar entre {MIN_REMARCACION_BP} y {MAX_REMARCACION_BP} Basis Points y ser distinto de 0"
        )));
    }
    Ok(())
}

pub fn calcular_payload_hash_remarcacion(
    porcentaje_bp: i64,
    filtros: &FiltroRemarcacion,
    motivo: &str,
) -> String {
    let canonical = serde_json::json!({
        "porcentaje_bp": porcentaje_bp,
        "rubro_id": filtros.rubro_id,
        "marca_id": filtros.marca_id,
        "proveedor_id": filtros.proveedor_id,
        "solo_activos": filtros.solo_activos,
        "motivo": motivo.trim(),
    });
    let mut hasher = Sha256::new();
    hasher.update(canonical.to_string().as_bytes());
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validacion_porcentaje_y_payload_hash_canonico() {
        assert!(validar_porcentaje_remarcacion(1000).is_ok());
        assert!(validar_porcentaje_remarcacion(-5000).is_ok());
        assert!(validar_porcentaje_remarcacion(30000).is_ok());
        assert!(matches!(
            validar_porcentaje_remarcacion(0),
            Err(RemarcadorError::PorcentajeInvalido(_))
        ));
        assert!(matches!(
            validar_porcentaje_remarcacion(-5100),
            Err(RemarcadorError::PorcentajeInvalido(_))
        ));
        assert!(matches!(
            validar_porcentaje_remarcacion(30100),
            Err(RemarcadorError::PorcentajeInvalido(_))
        ));

        let f = FiltroRemarcacion {
            rubro_id: Some(1),
            marca_id: None,
            proveedor_id: None,
            solo_activos: true,
        };
        let h1 = calcular_payload_hash_remarcacion(1000, &f, "Ajuste lista");
        let h2 = calcular_payload_hash_remarcacion(1000, &f, "  Ajuste lista  ");
        let h3 = calcular_payload_hash_remarcacion(2000, &f, "Ajuste lista");
        assert_eq!(h1, h2);
        assert_ne!(h1, h3);
    }
}
