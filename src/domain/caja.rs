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

/// Resumen de medios de pago no efectivos asociados a un `Turno de Caja` (enteros en centavos).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct ResumenNoEfectivoTurno {
    pub ventas_tarjeta_centavos: i64,
    pub transferencias_verificadas_centavos: i64,
    pub transferencias_pendientes_centavos: i64,
    pub ventas_cuenta_corriente_centavos: i64,
    pub cobros_cc_tarjeta_centavos: i64,
    pub cobros_cc_transferencia_centavos: i64,
    pub total_no_efectivo_centavos: i64,
}

/// Suma exacta en `i64` de los 6 componentes no efectivos del turno (`INV-MONEY-01`).
pub fn calcular_total_no_efectivo(r: ResumenNoEfectivoTurno) -> Result<i64, MoneyError> {
    let mut total = Centavos(r.ventas_tarjeta_centavos);
    total = sumar_centavos(total, Centavos(r.transferencias_verificadas_centavos))?;
    total = sumar_centavos(total, Centavos(r.transferencias_pendientes_centavos))?;
    total = sumar_centavos(total, Centavos(r.ventas_cuenta_corriente_centavos))?;
    total = sumar_centavos(total, Centavos(r.cobros_cc_tarjeta_centavos))?;
    total = sumar_centavos(total, Centavos(r.cobros_cc_transferencia_centavos))?;
    Ok(total.0)
}

/// Respuesta de cierre para operador `CAJA`: oculta `saldo_teorico_centavos` y `diferencia_centavos` (`Arqueo Ciego`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CierreCajaOperador {
    pub turno_id: i64,
    pub estado: EstadoTurno,
    pub conteo_fisico_centavos: i64,
    pub cerrado_ts: i64,
    pub no_efectivo: ResumenNoEfectivoTurno,
}

/// Vista operativa de `Arqueo Ciego` para rol `CAJA`: excluye por construcción
/// `saldo_teorico_centavos` y `diferencia_centavos`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ArqueoCiegoOperador {
    pub turno: Option<TurnoCajaResumen>,
    pub no_efectivo: ResumenNoEfectivoTurno,
    pub ultimo_cierre: Option<CierreCajaOperador>,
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
    pub no_efectivo: ResumenNoEfectivoTurno,
    pub total_recaudado_centavos: Option<i64>,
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

    #[test]
    fn calculo_total_no_efectivo_y_turno_en_cero() {
        let vacio = ResumenNoEfectivoTurno::default();
        assert_eq!(calcular_total_no_efectivo(vacio).unwrap(), 0);

        let mixto = ResumenNoEfectivoTurno {
            ventas_tarjeta_centavos: 12_500,
            transferencias_verificadas_centavos: 8_000,
            transferencias_pendientes_centavos: 4_500,
            ventas_cuenta_corriente_centavos: 15_000,
            cobros_cc_tarjeta_centavos: 3_000,
            cobros_cc_transferencia_centavos: 2_000,
            total_no_efectivo_centavos: 0,
        };
        assert_eq!(calcular_total_no_efectivo(mixto).unwrap(), 45_000);
    }

    #[test]
    fn cierre_caja_operador_no_serializa_saldo_teorico_ni_diferencia() {
        let cierre = CierreCajaOperador {
            turno_id: 7,
            estado: EstadoTurno::Cerrado,
            conteo_fisico_centavos: 100_000,
            cerrado_ts: 1_700_000_000,
            no_efectivo: ResumenNoEfectivoTurno {
                ventas_tarjeta_centavos: 10_000,
                transferencias_verificadas_centavos: 5_000,
                transferencias_pendientes_centavos: 2_500,
                ventas_cuenta_corriente_centavos: 0,
                cobros_cc_tarjeta_centavos: 0,
                cobros_cc_transferencia_centavos: 0,
                total_no_efectivo_centavos: 17_500,
            },
        };
        let json = serde_json::to_value(&cierre).unwrap();
        assert!(json.get("saldo_teorico_centavos").is_none());
        assert!(json.get("diferencia_centavos").is_none());
        assert_eq!(json["no_efectivo"]["total_no_efectivo_centavos"], 17_500);
        assert_eq!(json["no_efectivo"]["transferencias_verificadas_centavos"], 5_000);
        assert_eq!(json["no_efectivo"]["transferencias_pendientes_centavos"], 2_500);
    }
}
