use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::MoneyError;
use crate::domain::ventas::{PagoVentaInput, SupervisorAuthInput, VentaError};

/// TTL del bloqueo exclusivo por terminal en segundos (10 minutos).
pub const LOCK_TTL_SECS: i64 = 600;

/// Intervalo sugerido de heartbeat desde la terminal dueña en segundos.
pub const HEARTBEAT_INTERVAL_SECS: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EstadoPedido {
    Pendiente,
    EnProceso,
    Cobrado,
    Cancelado,
}

impl EstadoPedido {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pendiente => "PENDIENTE",
            Self::EnProceso => "EN_PROCESO",
            Self::Cobrado => "COBRADO",
            Self::Cancelado => "CANCELADO",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "PENDIENTE" => Some(Self::Pendiente),
            "EN_PROCESO" => Some(Self::EnProceso),
            "COBRADO" => Some(Self::Cobrado),
            "CANCELADO" => Some(Self::Cancelado),
            _ => None,
        }
    }

    pub fn can_transition_to(&self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Pendiente, Self::EnProceso)
                | (Self::Pendiente, Self::Cancelado)
                | (Self::EnProceso, Self::Pendiente)
                | (Self::EnProceso, Self::Cobrado)
                | (Self::EnProceso, Self::Cancelado)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TipoEventoPedido {
    Creado,
    Tomado,
    Liberado,
    Retomado,
    Cobrado,
    Cancelado,
}

impl TipoEventoPedido {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Creado => "CREADO",
            Self::Tomado => "TOMADO",
            Self::Liberado => "LIBERADO",
            Self::Retomado => "RETOMADO",
            Self::Cobrado => "COBRADO",
            Self::Cancelado => "CANCELADO",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemPedidoInput {
    pub producto_id: i64,
    pub cantidad_mili: i64,
    #[serde(default)]
    pub descuento_bp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoPedidoInput {
    pub items: Vec<ItemPedidoInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PedidoResumen {
    pub id: i64,
    pub estado: EstadoPedido,
    pub vendedor_id: i64,
    pub terminal_lock_id: Option<String>,
    pub locked_at: Option<i64>,
    pub total_centavos: i64,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PedidoItemDetalle {
    pub id: i64,
    pub pedido_id: i64,
    pub producto_id: i64,
    pub producto_nombre: String,
    pub cantidad_mili: i64,
    pub precio_unitario_centavos: i64,
    pub descuento_bp: i64,
    pub subtotal_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PedidoDetalle {
    pub pedido: PedidoResumen,
    pub items: Vec<PedidoItemDetalle>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CobrarPedidoInput {
    pub idempotency_key: String,
    pub terminal_lock_id: String,
    #[serde(default)]
    pub cliente_id: Option<i64>,
    #[serde(default)]
    pub descuento_total_bp: i64,
    pub pagos: Vec<PagoVentaInput>,
    #[serde(default)]
    pub supervisor_auth: Option<SupervisorAuthInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventoPedidoSse {
    pub pedido_id: i64,
    pub tipo: TipoEventoPedido,
    pub estado: EstadoPedido,
    pub terminal_lock_id: Option<String>,
    pub timestamp: i64,
}

#[derive(Debug, Error)]
pub enum PedidoError {
    #[error("el pedido debe incluir al menos un ítem")]
    PedidoVacio,
    #[error("producto no encontrado o inactivo: {0}")]
    ProductoInvalido(i64),
    #[error("cantidad inválida para producto {producto_id}: {motivo}")]
    CantidadInvalida { producto_id: i64, motivo: String },
    #[error("descuento de {descuento_bp} bp supera el tope del rol ({tope_bp} bp)")]
    TopeDescuentoExcedido { descuento_bp: i64, tope_bp: i64 },
    #[error("pedido no encontrado: {0}")]
    PedidoNoEncontrado(i64),
    #[error("conflicto de estado en pedido {pedido_id}: actual {estado_actual}")]
    ConflictoEstado {
        pedido_id: i64,
        estado_actual: String,
    },
    #[error("terminal_lock_id inválido o vacío")]
    TerminalLockRequerido,
    #[error("la terminal no es titular del bloqueo sobre el pedido {0}")]
    TerminalNoAutorizada(i64),
    #[error("el bloqueo sobre el pedido {pedido_id} sigue vigente (restan {segundos_restantes} s)")]
    BloqueoVigente {
        pedido_id: i64,
        segundos_restantes: i64,
    },
    #[error("permiso insuficiente para operar el pedido {0}")]
    SinPermiso(i64),
    #[error("idempotency_key es obligatorio")]
    IdempotencyKeyVacio,
    #[error("el idempotency_key ya fue usado con un payload diferente")]
    IdempotencyConflict,
    #[error("error en venta al cobrar pedido: {0}")]
    Venta(#[from] VentaError),
    #[error("error monetario: {0}")]
    Money(#[from] MoneyError),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

#[derive(Serialize)]
struct CanonicalCobroPedidoPayload<'a> {
    pedido_id: i64,
    cliente_id: Option<i64>,
    descuento_total_bp: i64,
    pagos: &'a [PagoVentaInput],
}

/// Calcula el SHA-256 hex canónico del cobro de un Pedido POS (incluye `pedido_id`, excluye secretos de PIN).
pub fn calcular_payload_hash_cobro_pedido(pedido_id: i64, input: &CobrarPedidoInput) -> String {
    let canonical = CanonicalCobroPedidoPayload {
        pedido_id,
        cliente_id: input.cliente_id,
        descuento_total_bp: input.descuento_total_bp,
        pagos: &input.pagos,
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
    use crate::domain::ventas::MedioPago;

    #[test]
    fn transiciones_estado_pedido_respetan_maquina_de_estados() {
        assert!(EstadoPedido::Pendiente.can_transition_to(EstadoPedido::EnProceso));
        assert!(EstadoPedido::Pendiente.can_transition_to(EstadoPedido::Cancelado));
        assert!(!EstadoPedido::Pendiente.can_transition_to(EstadoPedido::Cobrado));

        assert!(EstadoPedido::EnProceso.can_transition_to(EstadoPedido::Pendiente));
        assert!(EstadoPedido::EnProceso.can_transition_to(EstadoPedido::Cobrado));
        assert!(EstadoPedido::EnProceso.can_transition_to(EstadoPedido::Cancelado));

        assert!(!EstadoPedido::Cobrado.can_transition_to(EstadoPedido::Cancelado));
        assert!(!EstadoPedido::Cobrado.can_transition_to(EstadoPedido::Pendiente));
        assert!(!EstadoPedido::Cancelado.can_transition_to(EstadoPedido::Pendiente));
    }

    #[test]
    fn payload_hash_incluye_pedido_id_y_excluye_pin() {
        let base_input = CobrarPedidoInput {
            idempotency_key: "k-1".to_string(),
            terminal_lock_id: "term-a".to_string(),
            cliente_id: None,
            descuento_total_bp: 500,
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 19000,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: Some(SupervisorAuthInput {
                username: "sup".to_string(),
                pin: "1234".to_string(),
            }),
        };

        let mut same_with_other_pin = base_input.clone();
        same_with_other_pin.supervisor_auth = Some(SupervisorAuthInput {
            username: "sup".to_string(),
            pin: "9999".to_string(),
        });

        assert_eq!(
            calcular_payload_hash_cobro_pedido(10, &base_input),
            calcular_payload_hash_cobro_pedido(10, &same_with_other_pin)
        );
        assert_ne!(
            calcular_payload_hash_cobro_pedido(10, &base_input),
            calcular_payload_hash_cobro_pedido(11, &base_input)
        );
    }
}
