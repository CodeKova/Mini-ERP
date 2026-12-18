use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::{
    formatear_bp_ar, formatear_bp_porcentaje, formatear_centavos_ars, formatear_centavos_decimal,
    BasisPoints, Centavos, MAX_RECARGO_MEDIO_BP, MIN_RECARGO_MEDIO_BP,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TipoBaseMedioPago {
    Efectivo,
    Tarjeta,
    Transferencia,
    CuentaCorriente,
}

impl TipoBaseMedioPago {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Efectivo => "EFECTIVO",
            Self::Tarjeta => "TARJETA",
            Self::Transferencia => "TRANSFERENCIA",
            Self::CuentaCorriente => "CUENTA_CORRIENTE",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, MedioPagoError> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "EFECTIVO" => Ok(Self::Efectivo),
            "TARJETA" => Ok(Self::Tarjeta),
            "TRANSFERENCIA" => Ok(Self::Transferencia),
            "CUENTA_CORRIENTE" => Ok(Self::CuentaCorriente),
            other => Err(MedioPagoError::Validacion(format!(
                "tipo_base inválido: '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MedioPagoConfig {
    pub id: i64,
    pub codigo: String,
    pub nombre: String,
    pub tipo_base: TipoBaseMedioPago,
    pub recargo_bp: i64,
    pub costo_fijo_centavos: i64,
    pub cuotas: Option<i64>,
    pub requiere_cuenta_transferencia: bool,
    pub requiere_cliente: bool,
    pub activo: bool,
    pub orden: i64,
}

impl MedioPagoConfig {
    /// Ley 25.065 Art. 37 inc. c / Res. 51/2017: advierte si tarjeta en 1 cuota tiene recargo != 0.
    pub fn requiere_advertencia_legal(&self) -> bool {
        self.tipo_base == TipoBaseMedioPago::Tarjeta
            && self.cuotas == Some(1)
            && self.recargo_bp != 0
    }

    pub fn recargo_humano_ar(&self) -> String {
        formatear_bp_ar(BasisPoints(self.recargo_bp))
    }

    pub fn costo_fijo_humano_ar(&self) -> String {
        formatear_centavos_ars(Centavos(self.costo_fijo_centavos))
    }

    pub fn recargo_input_decimal(&self) -> String {
        formatear_bp_porcentaje(BasisPoints(self.recargo_bp)).replace('.', ",")
    }

    pub fn costo_fijo_input_decimal(&self) -> String {
        formatear_centavos_decimal(Centavos(self.costo_fijo_centavos)).replace('.', ",")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CrearMedioPagoInput {
    pub codigo: String,
    pub nombre: String,
    pub tipo_base: TipoBaseMedioPago,
    #[serde(default)]
    pub recargo_bp: i64,
    #[serde(default)]
    pub costo_fijo_centavos: i64,
    #[serde(default)]
    pub cuotas: Option<i64>,
    #[serde(default)]
    pub requiere_cuenta_transferencia: bool,
    #[serde(default)]
    pub requiere_cliente: bool,
    #[serde(default = "default_activo_true")]
    pub activo: bool,
    #[serde(default = "default_orden_100")]
    pub orden: i64,
}

fn default_activo_true() -> bool {
    true
}

fn default_orden_100() -> i64 {
    100
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ActualizarMedioPagoInput {
    pub nombre: String,
    pub recargo_bp: i64,
    pub costo_fijo_centavos: i64,
    #[serde(default)]
    pub cuotas: Option<i64>,
    #[serde(default)]
    pub requiere_cuenta_transferencia: bool,
    #[serde(default)]
    pub requiere_cliente: bool,
    pub activo: bool,
    #[serde(default)]
    pub orden: Option<i64>,
}

#[derive(Debug, Error)]
pub enum MedioPagoError {
    #[error("medio de pago no encontrado: {0}")]
    NoEncontrado(String),
    #[error("ya existe un medio de pago con código '{0}'")]
    CodigoDuplicado(String),
    #[error("validación de medio de pago: {0}")]
    Validacion(String),
    #[error("debe permanecer al menos un medio de pago EFECTIVO activo")]
    UltimoEfectivoActivo,
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

pub fn normalizar_codigo(raw: &str) -> Result<String, MedioPagoError> {
    let trimmed = raw.trim().to_ascii_uppercase();
    if trimmed.is_empty() || trimmed.len() > 40 {
        return Err(MedioPagoError::Validacion(
            "el código debe tener entre 1 y 40 caracteres".to_string(),
        ));
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(MedioPagoError::Validacion(
            "el código solo puede contener letras ASCII, números, '_' o '-'".to_string(),
        ));
    }
    Ok(trimmed)
}

pub fn validar_campos_medio_pago(
    nombre: &str,
    recargo_bp: i64,
    costo_fijo_centavos: i64,
    cuotas: Option<i64>,
) -> Result<String, MedioPagoError> {
    let nombre_trim = nombre.trim();
    if nombre_trim.is_empty() || nombre_trim.len() > 80 {
        return Err(MedioPagoError::Validacion(
            "el nombre debe tener entre 1 y 80 caracteres".to_string(),
        ));
    }
    if !(MIN_RECARGO_MEDIO_BP..=MAX_RECARGO_MEDIO_BP).contains(&recargo_bp) {
        return Err(MedioPagoError::Validacion(format!(
            "el recargo en basis points debe estar entre {MIN_RECARGO_MEDIO_BP} y {MAX_RECARGO_MEDIO_BP}"
        )));
    }
    if costo_fijo_centavos < 0 {
        return Err(MedioPagoError::Validacion(
            "el costo fijo en centavos no puede ser negativo".to_string(),
        ));
    }
    if let Some(c) = cuotas {
        if c < 1 {
            return Err(MedioPagoError::Validacion(
                "la cantidad de cuotas debe ser mayor o igual a 1".to_string(),
            ));
        }
    }
    Ok(nombre_trim.to_string())
}
