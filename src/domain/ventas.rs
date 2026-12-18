use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::MoneyError;

pub const LEYENDA_DOCUMENTO_INTERNO: &str = "DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MedioPago {
    Efectivo,
    Tarjeta,
    Transferencia,
    CuentaCorriente,
}

impl MedioPago {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Efectivo => "EFECTIVO",
            Self::Tarjeta => "TARJETA",
            Self::Transferencia => "TRANSFERENCIA",
            Self::CuentaCorriente => "CUENTA_CORRIENTE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EstadoTransferencia {
    Verificada,
    Pendiente,
}

impl EstadoTransferencia {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Verificada => "VERIFICADA",
            Self::Pendiente => "PENDIENTE",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "VERIFICADA" => Some(Self::Verificada),
            "PENDIENTE" => Some(Self::Pendiente),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TipoAlertaStock {
    StockNegativo,
    StockBajo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertaStock {
    pub producto_id: i64,
    pub nombre: String,
    pub stock_resultante_mili: i64,
    pub stock_minimo_mili: i64,
    pub tipo: TipoAlertaStock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemVentaInput {
    pub producto_id: i64,
    pub cantidad_mili: i64,
    #[serde(default)]
    pub descuento_bp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagoVentaInput {
    pub medio: MedioPago,
    #[serde(default)]
    pub medio_pago_id: Option<i64>,
    pub monto_centavos: i64,
    #[serde(default)]
    pub cuotas: Option<i64>,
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
pub struct SupervisorAuthInput {
    pub username: String,
    pub pin: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevaVentaInput {
    pub idempotency_key: String,
    #[serde(default)]
    pub cliente_id: Option<i64>,
    #[serde(default)]
    pub descuento_total_bp: i64,
    pub items: Vec<ItemVentaInput>,
    pub pagos: Vec<PagoVentaInput>,
    #[serde(default)]
    pub supervisor_auth: Option<SupervisorAuthInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VentaConfirmada {
    pub venta_id: i64,
    pub idempotency_key: String,
    pub turno_id: i64,
    #[serde(default)]
    pub subtotal_neto_centavos: i64,
    #[serde(default)]
    pub recargo_total_centavos: i64,
    pub total_centavos: i64,
    pub descuento_total_bp: i64,
    pub autorizado_por_id: Option<i64>,
    pub comprobante_id: i64,
    #[serde(default)]
    pub boleta_cc_id: Option<i64>,
    pub leyenda_comprobante: String,
    pub alertas_stock: Vec<AlertaStock>,
    pub reused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferenciaConciliada {
    pub pago_id: i64,
    pub venta_id: i64,
    pub estado: EstadoTransferencia,
    pub monto_centavos: i64,
}

#[derive(Debug, Error)]
pub enum VentaError {
    #[error("idempotency_key es obligatorio")]
    IdempotencyKeyVacio,
    #[error("el idempotency_key ya fue usado con un payload diferente")]
    IdempotencyConflict,
    #[error("no hay un turno de caja abierto para el usuario")]
    SinTurnoAbierto,
    #[error("la venta debe tener al menos un ítem y un pago")]
    VentaVacia,
    #[error("producto no encontrado o inactivo: {0}")]
    ProductoInvalido(i64),
    #[error("el producto {0} no tiene precio de venta cargado")]
    ProductoSinPrecio(i64),
    #[error("el total de la venta debe ser mayor a cero")]
    TotalVentaInvalido,
    #[error("cantidad inválida para producto {producto_id}: {motivo}")]
    CantidadInvalida { producto_id: i64, motivo: String },
    #[error("cliente_id es obligatorio para ventas en CUENTA_CORRIENTE")]
    ClienteRequeridoParaCuentaCorriente,
    #[error("cliente no encontrado o inactivo: {0}")]
    ClienteInvalido(i64),
    #[error("límite de crédito excedido (disponible: {disponible_centavos}, solicitado: {solicitado_centavos})")]
    LimiteCreditoExcedido {
        disponible_centavos: i64,
        solicitado_centavos: i64,
    },
    #[error("pago inválido: {0}")]
    PagoInvalido(String),
    #[error("medio de pago inválido o inactivo: {0}")]
    MedioPagoInvalido(i64),
    #[error("cuotas no ofrecidas para tarjeta '{tarjeta}' ({cuotas} cuotas)")]
    CuotasNoOfrecidas { tarjeta: String, cuotas: i64 },
    #[error("cuenta de transferencia no encontrada o inactiva: {0}")]
    CuentaTransferenciaInvalida(i64),
    #[error("la suma de pagos ({pagos}) no coincide con el total neto de ítems ({total_neto})")]
    TotalPagosNoCoincide { pagos: i64, total_neto: i64 },
    #[error("descuento excede el tope del rol ({tope_bp} bp) y requiere PIN de supervisor")]
    AutorizacionSupervisorRequerida { tope_bp: i64 },
    #[error("credenciales o PIN de supervisor inválidos")]
    PinSupervisorInvalido,
    #[error("pago de transferencia no encontrado o ya verificado")]
    TransferenciaNoConciliable,
    #[error("error monetario: {0}")]
    Money(#[from] MoneyError),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

#[derive(Serialize)]
struct CanonicalPayload<'a> {
    cliente_id: Option<i64>,
    descuento_total_bp: i64,
    items: &'a [ItemVentaInput],
    pagos: &'a [PagoVentaInput],
}

/// Calcula el SHA-256 hex canónico del payload de venta (excluyendo secretos de PIN).
pub fn calcular_payload_hash(input: &NuevaVentaInput) -> String {
    let canonical = CanonicalPayload {
        cliente_id: input.cliente_id,
        descuento_total_bp: input.descuento_total_bp,
        items: &input.items,
        pagos: &input.pagos,
    };
    let json = serde_json::to_string(&canonical).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(json.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// Evalúa si el stock resultante dispara una alerta (`STOCK_NEGATIVO` o `STOCK_BAJO`).
pub fn evaluar_alerta_stock(
    producto_id: i64,
    nombre: String,
    stock_resultante_mili: i64,
    stock_minimo_mili: i64,
) -> Option<AlertaStock> {
    if stock_resultante_mili < 0 {
        Some(AlertaStock {
            producto_id,
            nombre,
            stock_resultante_mili,
            stock_minimo_mili,
            tipo: TipoAlertaStock::StockNegativo,
        })
    } else if stock_minimo_mili > 0 && stock_resultante_mili <= stock_minimo_mili {
        Some(AlertaStock {
            producto_id,
            nombre,
            stock_resultante_mili,
            stock_minimo_mili,
            tipo: TipoAlertaStock::StockBajo,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_hash_detecta_mutaciones() {
        let base = NuevaVentaInput {
            idempotency_key: "k-1".to_string(),
            cliente_id: None,
            descuento_total_bp: 0,
            items: vec![ItemVentaInput {
                producto_id: 1,
                cantidad_mili: 1000,
                descuento_bp: 0,
            }],
            pagos: vec![PagoVentaInput {
                medio: MedioPago::Efectivo,
                medio_pago_id: None,
                monto_centavos: 1000,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: None,
        };

        let mut otro = base.clone();
        otro.pagos[0].monto_centavos = 1100;

        assert_eq!(calcular_payload_hash(&base), calcular_payload_hash(&base));
        assert_ne!(calcular_payload_hash(&base), calcular_payload_hash(&otro));
    }

    #[test]
    fn evalua_alertas_stock_negativo_y_bajo() {
        let neg = evaluar_alerta_stock(1, "Tornillo".into(), -500, 1000).unwrap();
        assert_eq!(neg.tipo, TipoAlertaStock::StockNegativo);

        let bajo = evaluar_alerta_stock(1, "Tornillo".into(), 1000, 1000).unwrap();
        assert_eq!(bajo.tipo, TipoAlertaStock::StockBajo);

        assert!(evaluar_alerta_stock(1, "Tornillo".into(), 2000, 1000).is_none());
    }
}
