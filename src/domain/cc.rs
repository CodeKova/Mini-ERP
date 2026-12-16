use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::MoneyError;
use crate::domain::ventas::{EstadoTransferencia, SupervisorAuthInput};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MedioCobroCc {
    Efectivo,
    Transferencia,
    Tarjeta,
}

impl MedioCobroCc {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Efectivo => "EFECTIVO",
            Self::Transferencia => "TRANSFERENCIA",
            Self::Tarjeta => "TARJETA",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "EFECTIVO" => Some(Self::Efectivo),
            "TRANSFERENCIA" => Some(Self::Transferencia),
            "TARJETA" => Some(Self::Tarjeta),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EstadoBoletaCc {
    Abierta,
    Cancelada,
}

impl EstadoBoletaCc {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Abierta => "ABIERTA",
            Self::Cancelada => "CANCELADA",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ABIERTA" => Some(Self::Abierta),
            "CANCELADA" => Some(Self::Cancelada),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TipoMovimientoCc {
    Cobro,
    Reversion,
}

impl TipoMovimientoCc {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Cobro => "COBRO",
            Self::Reversion => "REVERSION",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "COBRO" => Some(Self::Cobro),
            "REVERSION" => Some(Self::Reversion),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoClienteInput {
    pub nombre: String,
    #[serde(default)]
    pub documento: Option<String>,
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(default)]
    pub limite_credito_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClienteResumen {
    pub id: i64,
    pub nombre: String,
    pub documento: Option<String>,
    pub telefono: Option<String>,
    pub limite_credito_centavos: i64,
    pub activo: bool,
    pub deuda_abierta_centavos: i64,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoletaCcResumen {
    pub id: i64,
    pub cliente_id: i64,
    pub venta_id: i64,
    pub monto_original_centavos: i64,
    pub saldo_pendiente_centavos: i64,
    pub estado: EstadoBoletaCc,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovimientoCcRegistro {
    pub id: i64,
    pub idempotency_key: String,
    pub boleta_id: i64,
    pub tipo: TipoMovimientoCc,
    pub medio: MedioCobroCc,
    pub monto_centavos: i64,
    pub turno_id: Option<i64>,
    pub usuario_id: i64,
    pub autorizado_por_id: Option<i64>,
    pub referencia_movimiento_id: Option<i64>,
    pub cuenta_destino_id: Option<i64>,
    pub estado_transferencia: Option<EstadoTransferencia>,
    pub referencia_corta: Option<String>,
    pub motivo: Option<String>,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EstadoCuentaCliente {
    pub cliente: ClienteResumen,
    pub boletas: Vec<BoletaCcResumen>,
    pub movimientos: Vec<MovimientoCcRegistro>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoCobroCcInput {
    pub idempotency_key: String,
    pub boleta_id: i64,
    pub medio: MedioCobroCc,
    pub monto_centavos: i64,
    #[serde(default)]
    pub nombre_tarjeta: Option<String>,
    #[serde(default)]
    pub cuenta_destino_id: Option<i64>,
    #[serde(default)]
    pub estado_transferencia: Option<EstadoTransferencia>,
    #[serde(default)]
    pub referencia_corta: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CobroCcConfirmado {
    pub movimiento_id: i64,
    pub idempotency_key: String,
    pub boleta_id: i64,
    pub medio: MedioCobroCc,
    pub monto_centavos: i64,
    pub turno_id: Option<i64>,
    pub saldo_restante_centavos: i64,
    pub estado_boleta: EstadoBoletaCc,
    pub comprobante_cancelacion_id: Option<i64>,
    pub reused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevertirCobroCcInput {
    pub idempotency_key: String,
    pub motivo: String,
    #[serde(default)]
    pub impactar_caja: bool,
    #[serde(default)]
    pub supervisor_auth: Option<SupervisorAuthInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReversionCcConfirmada {
    pub movimiento_id: i64,
    pub referencia_movimiento_id: i64,
    pub idempotency_key: String,
    pub boleta_id: i64,
    pub monto_centavos: i64,
    pub turno_id: Option<i64>,
    pub saldo_pendiente_centavos: i64,
    pub estado_boleta: EstadoBoletaCc,
    pub comprobantes_anulados: usize,
    pub autorizado_por_id: i64,
    pub reused: bool,
}

#[derive(Debug, Error)]
pub enum CcError {
    #[error("idempotency_key es obligatorio")]
    IdempotencyKeyVacio,
    #[error("el idempotency_key ya fue usado con un payload diferente")]
    IdempotencyConflict,
    #[error("datos inválidos: {0}")]
    DatosInvalidos(String),
    #[error("ya existe un cliente con el documento '{0}'")]
    DocumentoDuplicado(String),
    #[error("cliente no encontrado: {0}")]
    ClienteNoEncontrado(i64),
    #[error("boleta de cuenta corriente no encontrada: {0}")]
    BoletaNoEncontrada(i64),
    #[error("la boleta {0} ya está cancelada")]
    BoletaCancelada(i64),
    #[error("el monto ({monto}) supera el saldo pendiente ({saldo})")]
    MontoSuperaSaldo { monto: i64, saldo: i64 },
    #[error("no hay un turno de caja abierto para operar en efectivo")]
    SinTurnoAbierto,
    #[error("cuenta de transferencia no encontrada o inactiva: {0}")]
    CuentaTransferenciaInvalida(i64),
    #[error("movimiento de cuenta corriente no encontrado: {0}")]
    MovimientoNoEncontrado(i64),
    #[error("solo se pueden revertir movimientos de tipo COBRO")]
    MovimientoNoRevertible,
    #[error("el movimiento {0} ya posee una reversión registrada")]
    DobleReversion(i64),
    #[error("impactar_caja solo es válido cuando el cobro original fue en EFECTIVO")]
    ImpactoCajaSoloEfectivo,
    #[error("la operación requiere autorización de administrador o PIN de supervisor")]
    AutorizacionSupervisorRequerida,
    #[error("credenciales o PIN de supervisor inválidos")]
    PinSupervisorInvalido,
    #[error("error monetario: {0}")]
    Money(#[from] MoneyError),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

#[derive(Serialize)]
struct CanonicalCobroCcPayload<'a> {
    boleta_id: i64,
    medio: MedioCobroCc,
    monto_centavos: i64,
    nombre_tarjeta: Option<&'a str>,
    cuenta_destino_id: Option<i64>,
    estado_transferencia: Option<EstadoTransferencia>,
    referencia_corta: Option<&'a str>,
}

pub fn calcular_payload_hash_cobro_cc(input: &NuevoCobroCcInput) -> String {
    let canonical = CanonicalCobroCcPayload {
        boleta_id: input.boleta_id,
        medio: input.medio,
        monto_centavos: input.monto_centavos,
        nombre_tarjeta: input.nombre_tarjeta.as_deref().map(str::trim),
        cuenta_destino_id: input.cuenta_destino_id,
        estado_transferencia: input.estado_transferencia,
        referencia_corta: input.referencia_corta.as_deref().map(str::trim),
    };
    let json = serde_json::to_string(&canonical).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(json.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Serialize)]
struct CanonicalReversionCcPayload<'a> {
    referencia_movimiento_id: i64,
    motivo: &'a str,
    impactar_caja: bool,
}

pub fn calcular_payload_hash_reversion_cc(
    movimiento_id: i64,
    input: &RevertirCobroCcInput,
) -> String {
    let canonical = CanonicalReversionCcPayload {
        referencia_movimiento_id: movimiento_id,
        motivo: input.motivo.trim(),
        impactar_caja: input.impactar_caja,
    };
    let json = serde_json::to_string(&canonical).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(json.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_hash_cc_detecta_mutaciones_y_excluye_pin() {
        let cobro = NuevoCobroCcInput {
            idempotency_key: "c-1".to_string(),
            boleta_id: 10,
            medio: MedioCobroCc::Efectivo,
            monto_centavos: 5000,
            nombre_tarjeta: None,
            cuenta_destino_id: None,
            estado_transferencia: None,
            referencia_corta: None,
        };
        let mut cobro_diff = cobro.clone();
        cobro_diff.monto_centavos = 6000;
        assert_eq!(
            calcular_payload_hash_cobro_cc(&cobro),
            calcular_payload_hash_cobro_cc(&cobro)
        );
        assert_ne!(
            calcular_payload_hash_cobro_cc(&cobro),
            calcular_payload_hash_cobro_cc(&cobro_diff)
        );

        let rev = RevertirCobroCcInput {
            idempotency_key: "r-1".to_string(),
            motivo: "Error de carga".to_string(),
            impactar_caja: true,
            supervisor_auth: Some(SupervisorAuthInput {
                username: "admin".to_string(),
                pin: "1234".to_string(),
            }),
        };
        let mut rev_otro_pin = rev.clone();
        rev_otro_pin.supervisor_auth = Some(SupervisorAuthInput {
            username: "admin".to_string(),
            pin: "9999".to_string(),
        });
        assert_eq!(
            calcular_payload_hash_reversion_cc(1, &rev),
            calcular_payload_hash_reversion_cc(1, &rev_otro_pin)
        );
        assert_ne!(
            calcular_payload_hash_reversion_cc(1, &rev),
            calcular_payload_hash_reversion_cc(2, &rev)
        );
    }
}
