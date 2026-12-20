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
    Papelera,
    Actualizado,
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
            Self::Papelera => "PAPELERA",
            Self::Actualizado => "ACTUALIZADO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EstadoRevisionPapelera {
    PendienteRevision,
    Revisado,
    Restaurado,
}

impl EstadoRevisionPapelera {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PendienteRevision => "PENDIENTE_REVISION",
            Self::Revisado => "REVISADO",
            Self::Restaurado => "RESTAURADO",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "PENDIENTE_REVISION" => Some(Self::PendienteRevision),
            "REVISADO" => Some(Self::Revisado),
            "RESTAURADO" => Some(Self::Restaurado),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnviarPedidoPapeleraInput {
    pub motivo: String,
    #[serde(default)]
    pub terminal_lock_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GestionPapeleraInput {
    #[serde(default)]
    pub nota_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PedidoPapeleraRegistro {
    pub id: i64,
    pub pedido_id: i64,
    pub estado_anterior: String,
    pub motivo: String,
    pub enviado_por_id: i64,
    pub enviado_por_username: String,
    pub terminal_lock_id: Option<String>,
    pub enviado_ts: i64,
    pub estado_revision: EstadoRevisionPapelera,
    pub revisado_por_id: Option<i64>,
    pub revisado_por_username: Option<String>,
    pub revisado_ts: Option<i64>,
    pub nota_revision: Option<String>,
    pub total_centavos: i64,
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
pub struct ActualizarPedidoItemsInput {
    pub terminal_lock_id: String,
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
    #[serde(default)]
    pub en_papelera: bool,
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
    #[error("precio inválido ({0} centavos): debe ser mayor a cero")]
    PrecioInvalido(i64),
    #[error("descuento de {descuento_bp} bp supera el tope del rol ({tope_bp} bp)")]
    TopeDescuentoExcedido { descuento_bp: i64, tope_bp: i64 },
    #[error("pedido no encontrado: {0}")]
    PedidoNoEncontrado(i64),
    #[error("registro de papelera no encontrado: {0}")]
    PapeleraNoEncontrada(i64),
    #[error("el motivo de envío a papelera debe tener entre 3 y 240 caracteres")]
    MotivoPapeleraInvalido,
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

/// Valida y recorta el motivo obligatorio de envío a papelera (`3..=240` caracteres Unicode).
pub fn validar_motivo_papelera(raw: &str) -> Result<String, PedidoError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if !(3..=240).contains(&len) {
        return Err(PedidoError::MotivoPapeleraInvalido);
    }
    Ok(trimmed.to_string())
}

/// Normaliza texto en `es-AR` para búsqueda case-insensitive sin distinguir acentos ni `Ñ`/`ñ`.
pub fn normalizar_texto_busqueda_es_ar(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.trim().chars().flat_map(|c| c.to_lowercase()) {
        match ch {
            'á' | 'à' | 'ä' | 'â' => out.push('a'),
            'é' | 'è' | 'ë' | 'ê' => out.push('e'),
            'í' | 'ì' | 'ï' | 'î' => out.push('i'),
            'ó' | 'ò' | 'ö' | 'ô' => out.push('o'),
            'ú' | 'ù' | 'ü' | 'û' => out.push('u'),
            'ñ' => out.push('n'),
            _ => out.push(ch),
        }
    }
    out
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

    #[test]
    fn normalizacion_es_ar_y_validacion_motivo_papelera() {
        assert_eq!(
            normalizar_texto_busqueda_es_ar("SEÑA DE ÁLVARO EN CAÑERÍA"),
            "sena de alvaro en caneria"
        );
        assert_eq!(
            normalizar_texto_busqueda_es_ar("  Ñandú Épico Útil Óptimo  "),
            "nandu epico util optimo"
        );
        assert!(validar_motivo_papelera("   ").is_err());
        assert!(validar_motivo_papelera("ab").is_err());
        assert_eq!(validar_motivo_papelera("  Motivo válido  ").unwrap(), "Motivo válido");
        let largo = "a".repeat(241);
        assert!(validar_motivo_papelera(&largo).is_err());
    }

    #[test]
    fn contrato_actualizar_items_y_evento_actualizado() {
        assert_eq!(TipoEventoPedido::Actualizado.as_str(), "ACTUALIZADO");
        let input = ActualizarPedidoItemsInput {
            terminal_lock_id: "term-a".to_string(),
            items: vec![ItemPedidoInput {
                producto_id: 10,
                cantidad_mili: 2000,
                descuento_bp: 0,
            }],
        };
        let json = serde_json::to_string(&input).unwrap();
        let parsed: ActualizarPedidoItemsInput = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, input);
        let err = PedidoError::PrecioInvalido(0);
        assert!(err.to_string().contains("0 centavos"));
    }
}
