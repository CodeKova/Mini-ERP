use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::MoneyError;
use crate::domain::ventas::{ItemVentaInput, PagoVentaInput, SupervisorAuthInput, VentaError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DestinoMonetario {
    EfectivoCaja,
    ReduccionCc,
    Cambio,
}

impl DestinoMonetario {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::EfectivoCaja => "EFECTIVO_CAJA",
            Self::ReduccionCc => "REDUCCION_CC",
            Self::Cambio => "CAMBIO",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "EFECTIVO_CAJA" => Some(Self::EfectivoCaja),
            "REDUCCION_CC" => Some(Self::ReduccionCc),
            "CAMBIO" => Some(Self::Cambio),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDevolucionInput {
    pub producto_id: i64,
    pub cantidad_mili: i64,
    #[serde(default)]
    pub precio_unitario_centavos: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CambioVentaInput {
    pub items_nuevos: Vec<ItemVentaInput>,
    #[serde(default)]
    pub descuento_total_bp: i64,
    #[serde(default)]
    pub pagos_diferencia: Vec<PagoVentaInput>,
    #[serde(default)]
    pub cliente_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevaDevolucionInput {
    pub idempotency_key: String,
    #[serde(default)]
    pub venta_id: Option<i64>,
    #[serde(default)]
    pub boleta_id: Option<i64>,
    pub destino_monetario: DestinoMonetario,
    pub motivo: String,
    pub items: Vec<ItemDevolucionInput>,
    #[serde(default)]
    pub cambio_venta: Option<CambioVentaInput>,
    #[serde(default)]
    pub supervisor_auth: Option<SupervisorAuthInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevolucionConfirmada {
    pub devolucion_id: i64,
    pub idempotency_key: String,
    pub venta_id: Option<i64>,
    pub boleta_id: Option<i64>,
    pub venta_cambio_id: Option<i64>,
    pub turno_id: Option<i64>,
    pub destino_monetario: DestinoMonetario,
    pub monto_centavos: i64,
    pub diferencia_cambio_centavos: Option<i64>,
    pub autorizado_por_id: Option<i64>,
    pub comprobante_id: i64,
    pub comprobante_cancelacion_cc_id: Option<i64>,
    pub leyenda_comprobante: String,
    pub reused: bool,
}

/// Resumen operativo de un ticket/venta para búsqueda en `Devoluciones`.
/// No expone costos, márgenes ni ganancias (`INV-SEC-01`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketDevolucionResumen {
    pub venta_id: i64,
    pub creado_ts: i64,
    pub cliente_nombre: Option<String>,
    pub cliente_documento: Option<String>,
    pub medio_principal: String,
    pub total_centavos: i64,
}

#[derive(Debug, Error)]
pub enum DevolucionError {
    #[error("idempotency_key es obligatorio")]
    IdempotencyKeyVacio,
    #[error("el idempotency_key ya fue usado con un payload diferente")]
    IdempotencyConflict,
    #[error("el motivo de la devolución es obligatorio")]
    MotivoVacio,
    #[error("la devolución debe incluir al menos un ítem")]
    ItemsVacios,
    #[error("venta original no encontrada: {0}")]
    VentaNoEncontrada(i64),
    #[error("producto no encontrado o inválido: {0}")]
    ProductoInvalido(i64),
    #[error("cantidad inválida para producto {producto_id}: {motivo}")]
    CantidadInvalida { producto_id: i64, motivo: String },
    #[error(
        "cantidad devuelta acumulada ({acumulada_mili}) supera la vendida ({vendida_mili}) para producto {producto_id}"
    )]
    CantidadExcedeVendida {
        producto_id: i64,
        acumulada_mili: i64,
        vendida_mili: i64,
    },
    #[error("devolución sin venta original requiere autorización de administrador o PIN de supervisor")]
    AutorizacionSupervisorRequerida,
    #[error("credenciales o PIN de supervisor inválidos")]
    PinSupervisorInvalido,
    #[error("no hay un turno de caja abierto para operar en efectivo")]
    SinTurnoAbierto,
    #[error("boleta_id es obligatorio para destino REDUCCION_CC")]
    BoletaRequerida,
    #[error("boleta de cuenta corriente no encontrada: {0}")]
    BoletaNoEncontrada(i64),
    #[error("la boleta {0} ya está cancelada")]
    BoletaCancelada(i64),
    #[error("el monto de devolución ({monto}) supera el saldo pendiente de la boleta ({saldo})")]
    MontoSuperaSaldoBoleta { monto: i64, saldo: i64 },
    #[error("cambio_venta es obligatorio cuando destino_monetario es CAMBIO")]
    CambioVentaRequerido,
    #[error("cambio inválido: {0}")]
    CambioInvalido(String),
    #[error("error en venta vinculada al cambio: {0}")]
    Venta(#[from] VentaError),
    #[error("error monetario: {0}")]
    Money(#[from] MoneyError),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

#[derive(Serialize)]
struct CanonicalDevolucionPayload<'a> {
    venta_id: Option<i64>,
    boleta_id: Option<i64>,
    destino_monetario: DestinoMonetario,
    motivo: &'a str,
    items: &'a [ItemDevolucionInput],
    cambio_venta: &'a Option<CambioVentaInput>,
}

pub fn calcular_payload_hash_devolucion(input: &NuevaDevolucionInput) -> String {
    let canonical = CanonicalDevolucionPayload {
        venta_id: input.venta_id,
        boleta_id: input.boleta_id,
        destino_monetario: input.destino_monetario,
        motivo: input.motivo.trim(),
        items: &input.items,
        cambio_venta: &input.cambio_venta,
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
    fn payload_hash_devolucion_excluye_pin_y_detecta_cambios() {
        let base = NuevaDevolucionInput {
            idempotency_key: "dev-1".to_string(),
            venta_id: None,
            boleta_id: None,
            destino_monetario: DestinoMonetario::EfectivoCaja,
            motivo: "Falla de fábrica".to_string(),
            items: vec![ItemDevolucionInput {
                producto_id: 1,
                cantidad_mili: 1000,
                precio_unitario_centavos: None,
            }],
            cambio_venta: None,
            supervisor_auth: Some(SupervisorAuthInput {
                username: "admin".into(),
                pin: "1234".into(),
            }),
        };

        let mut otro_pin = base.clone();
        otro_pin.supervisor_auth = Some(SupervisorAuthInput {
            username: "admin".into(),
            pin: "9999".into(),
        });
        assert_eq!(
            calcular_payload_hash_devolucion(&base),
            calcular_payload_hash_devolucion(&otro_pin)
        );

        let mut otro_monto = base.clone();
        otro_monto.items[0].cantidad_mili = 2000;
        assert_ne!(
            calcular_payload_hash_devolucion(&base),
            calcular_payload_hash_devolucion(&otro_monto)
        );
    }
}
