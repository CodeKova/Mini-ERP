use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::{restar_centavos, sumar_centavos, Centavos, MoneyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EstadoTurno {
    Abierto,
    Cerrado,
}

impl EstadoTurno {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Abierto => "ABIERTO",
            Self::Cerrado => "CERRADO",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ABIERTO" => Some(Self::Abierto),
            "CERRADO" => Some(Self::Cerrado),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TipoMovimientoCaja {
    Ingreso,
    Retiro,
}

impl TipoMovimientoCaja {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ingreso => "INGRESO",
            Self::Retiro => "RETIRO",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "INGRESO" => Some(Self::Ingreso),
            "RETIRO" => Some(Self::Retiro),
            _ => None,
        }
    }
}

#[derive(Debug, Error)]
pub enum CajaError {
    #[error("el usuario ya posee un turno de caja abierto")]
    TurnoYaAbierto,
    #[error("turno de caja no encontrado")]
    TurnoNoEncontrado,
    #[error("el turno de caja ya se encuentra cerrado")]
    TurnoCerrado,
    #[error("el monto debe ser válido: {0}")]
    MontoInvalido(String),
    #[error("el motivo del movimiento es obligatorio")]
    MotivoVacio,
    #[error("no tiene permisos para operar sobre este turno")]
    PermisoDenegado,
    #[error("error monetario: {0}")]
    Money(#[from] MoneyError),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TurnoCajaResumen {
    pub id: i64,
    pub usuario_id: i64,
    pub estado: EstadoTurno,
    pub fondo_inicial_centavos: i64,
    pub abierto_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MovimientoCajaRegistro {
    pub id: i64,
    pub turno_id: i64,
    pub tipo: TipoMovimientoCaja,
    pub monto_centavos: i64,
    pub motivo: String,
    pub usuario_id: i64,
    pub creado_ts: i64,
}

/// Respuesta de cierre para operador `CAJA`: oculta `saldo_teorico_centavos` y `diferencia_centavos` (`Arqueo Ciego`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CierreCajaOperador {
    pub turno_id: i64,
    pub estado: EstadoTurno,
    pub conteo_fisico_centavos: i64,
    pub cerrado_ts: i64,
}

/// Detalle completo de arqueo exclusivo para `ADMIN`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DetalleArqueoAdmin {
    pub turno_id: i64,
    pub usuario_id: i64,
    pub username: String,
    pub estado: EstadoTurno,
    pub fondo_inicial_centavos: i64,
    pub total_ingresos_centavos: i64,
    pub total_retiros_centavos: i64,
    pub total_ventas_efectivo_centavos: i64,
    pub total_cobros_cc_efectivo_centavos: i64,
    pub total_devoluciones_efectivo_centavos: i64,
    pub conteo_fisico_centavos: Option<i64>,
    pub saldo_teorico_centavos: Option<i64>,
    pub diferencia_centavos: Option<i64>,
    pub abierto_ts: i64,
    pub cerrado_ts: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComponentesSaldoCaja {
    pub fondo_inicial_centavos: i64,
    pub ingresos_centavos: i64,
    pub retiros_centavos: i64,
    pub ventas_efectivo_centavos: i64,
    pub cobros_cc_efectivo_centavos: i64,
    pub devoluciones_efectivo_centavos: i64,
}

/// Calcula el saldo teórico de efectivo del turno:
/// `fondo_inicial + ingresos + ventas_efectivo + cobros_cc_efectivo - devoluciones_efectivo - retiros`.
pub fn calcular_saldo_teorico(c: ComponentesSaldoCaja) -> Result<i64, MoneyError> {
    let mut saldo = Centavos(c.fondo_inicial_centavos);
    saldo = sumar_centavos(saldo, Centavos(c.ingresos_centavos))?;
    saldo = sumar_centavos(saldo, Centavos(c.ventas_efectivo_centavos))?;
    saldo = sumar_centavos(saldo, Centavos(c.cobros_cc_efectivo_centavos))?;
    saldo = restar_centavos(saldo, Centavos(c.devoluciones_efectivo_centavos))?;
    saldo = restar_centavos(saldo, Centavos(c.retiros_centavos))?;
    Ok(saldo.0)
}

/// Calcula la diferencia de arqueo (`conteo_fisico - saldo_teorico`).
pub fn calcular_diferencia_arqueo(
    conteo_fisico_centavos: i64,
    saldo_teorico_centavos: i64,
) -> Result<i64, MoneyError> {
    restar_centavos(
        Centavos(conteo_fisico_centavos),
        Centavos(saldo_teorico_centavos),
    )
    .map(|c| c.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculo_saldo_teorico_y_diferencia_arqueo() {
        let saldo = calcular_saldo_teorico(ComponentesSaldoCaja {
            fondo_inicial_centavos: 10_000,
            ingresos_centavos: 5_000,
            retiros_centavos: 2_000,
            ventas_efectivo_centavos: 15_500,
            cobros_cc_efectivo_centavos: 1_500,
            devoluciones_efectivo_centavos: 1_000,
        })
        .unwrap();
        assert_eq!(saldo, 29_000);

        // Faltante de $5,00 (500 centavos)
        assert_eq!(calcular_diferencia_arqueo(28_500, saldo).unwrap(), -500);
        // Sobrante de $2,00 (200 centavos)
        assert_eq!(calcular_diferencia_arqueo(29_200, saldo).unwrap(), 200);
    }
}
