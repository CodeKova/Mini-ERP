use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::{BasisPoints, Centavos, MoneyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TipoComprobanteCompra {
    A,
    B,
    C,
    Remito,
}

impl TipoComprobanteCompra {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::Remito => "REMITO",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "A" => Some(Self::A),
            "B" => Some(Self::B),
            "C" => Some(Self::C),
            "REMITO" => Some(Self::Remito),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MedioPagoProveedor {
    Efectivo,
    Transferencia,
    Cheque,
    Otro,
}

impl MedioPagoProveedor {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Efectivo => "EFECTIVO",
            Self::Transferencia => "TRANSFERENCIA",
            Self::Cheque => "CHEQUE",
            Self::Otro => "OTRO",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "EFECTIVO" => Some(Self::Efectivo),
            "TRANSFERENCIA" => Some(Self::Transferencia),
            "CHEQUE" => Some(Self::Cheque),
            "OTRO" => Some(Self::Otro),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EstadoFacturaCompra {
    Activa,
    Anulada,
}

impl EstadoFacturaCompra {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Activa => "ACTIVA",
            Self::Anulada => "ANULADA",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "ACTIVA" => Some(Self::Activa),
            "ANULADA" => Some(Self::Anulada),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProveedorResumen {
    pub id: i64,
    pub razon_social: String,
    pub cuit: Option<String>,
    pub telefono: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub direccion: Option<String>,
    #[serde(default)]
    pub contacto_nombre: Option<String>,
    #[serde(default)]
    pub notas: Option<String>,
    pub activo: bool,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoProveedorInput {
    pub razon_social: String,
    #[serde(default)]
    pub cuit: Option<String>,
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub direccion: Option<String>,
    #[serde(default)]
    pub contacto_nombre: Option<String>,
    #[serde(default)]
    pub notas: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActualizarProveedorInput {
    pub razon_social: String,
    #[serde(default)]
    pub cuit: Option<String>,
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub direccion: Option<String>,
    #[serde(default)]
    pub contacto_nombre: Option<String>,
    #[serde(default)]
    pub notas: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProveedorProductoItem {
    pub producto_id: i64,
    pub nombre: String,
    pub primer_codigo: Option<String>,
    pub precio_venta_centavos: i64,
    pub activo: bool,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsignarCodigoProveedorResponse {
    pub proveedor_id: i64,
    pub producto_id: i64,
    pub nombre: String,
    pub codigo: String,
    pub ya_asignado: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemFacturaCompraInput {
    pub producto_id: i64,
    pub cantidad_bultos: i64,
    pub unidades_por_bulto: i64,
    pub costo_neto_centavos: i64,
    #[serde(default)]
    pub iva_bp: i64,
    #[serde(default)]
    pub flete_bp: i64,
    #[serde(default)]
    pub ganancia_override_bp: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevaFacturaCompraInput {
    pub idempotency_key: String,
    pub proveedor_id: i64,
    pub tipo_comp: TipoComprobanteCompra,
    pub nro_comp: String,
    #[serde(default)]
    pub ganancia_encabezado_bp: i64,
    #[serde(default)]
    pub percepciones_centavos: i64,
    pub items: Vec<ItemFacturaCompraInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertaVariacionCosto {
    pub producto_id: i64,
    pub costo_previo_centavos: i64,
    pub costo_nuevo_centavos: i64,
    pub variacion_bp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemFacturaCompraConfirmado {
    pub producto_id: i64,
    pub cantidad_bultos: i64,
    pub unidades_por_bulto: i64,
    pub unidades_totales: i64,
    pub costo_neto_centavos: i64,
    pub iva_bp: i64,
    pub flete_bp: i64,
    pub ganancia_aplicada_bp: i64,
    pub ganancia_desde_objetivo: bool,
    pub precio_final_centavos: i64,
    pub subtotal_proveedor_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FacturaCompraConfirmada {
    pub factura_id: i64,
    pub idempotency_key: String,
    pub proveedor_id: i64,
    pub tipo_comp: TipoComprobanteCompra,
    pub nro_comp: String,
    pub percepciones_centavos: i64,
    pub total_centavos: i64,
    pub saldo_pendiente_centavos: i64,
    pub estado: EstadoFacturaCompra,
    pub reused: bool,
    pub items: Vec<ItemFacturaCompraConfirmado>,
    pub alertas_variacion_costo: Vec<AlertaVariacionCosto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FacturaCompraResumen {
    pub id: i64,
    pub proveedor_id: i64,
    pub proveedor_razon_social: String,
    pub tipo_comp: TipoComprobanteCompra,
    pub nro_comp: String,
    pub total_centavos: i64,
    pub saldo_pendiente_centavos: i64,
    pub estado: EstadoFacturaCompra,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnulacionFacturaCompraResult {
    pub factura_id: i64,
    pub estado: EstadoFacturaCompra,
    pub saldo_pendiente_centavos: i64,
    pub anulada_ts: i64,
    pub items_revertidos: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoPagoProveedorInput {
    pub idempotency_key: String,
    pub factura_id: i64,
    pub monto_centavos: i64,
    pub medio: MedioPagoProveedor,
    #[serde(default)]
    pub descontar_de_caja: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PagoProveedorConfirmado {
    pub pago_id: i64,
    pub factura_id: i64,
    pub idempotency_key: String,
    pub monto_centavos: i64,
    pub medio: MedioPagoProveedor,
    pub saldo_pendiente_restante_centavos: i64,
    pub caja_movimiento_id: Option<i64>,
    pub reused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparativaProveedorItem {
    pub proveedor_id: i64,
    pub razon_social: String,
    pub factura_id: i64,
    pub tipo_comp: TipoComprobanteCompra,
    pub nro_comp: String,
    pub costo_neto_centavos: i64,
    pub flete_bp: i64,
    pub iva_bp: i64,
    pub costo_aterrizado_centavos: i64,
    pub ultima_compra_ts: i64,
}

#[derive(Debug, Error)]
pub enum ComprasError {
    #[error("idempotency_key es obligatorio y no puede estar vacío")]
    IdempotencyKeyVacio,
    #[error("conflicto de idempotencia: el mismo idempotency_key fue usado con otro payload")]
    IdempotencyConflict,
    #[error("comprobante duplicado para el mismo proveedor, tipo y número")]
    ComprobanteDuplicado,
    #[error("proveedor {0} no encontrado o inactivo")]
    ProveedorNoEncontrado(i64),
    #[error("datos de proveedor inválidos: {0}")]
    ProveedorInvalido(String),
    #[error("ya existe un proveedor registrado con CUIT {0}")]
    CuitDuplicado(String),
    #[error("producto {0} no encontrado o inactivo")]
    ProductoNoEncontrado(i64),
    #[error("código {0} no encontrado o producto inactivo")]
    CodigoNoDisponible(String),
    #[error("factura de compra {0} no encontrada")]
    FacturaNoEncontrada(i64),
    #[error("la factura de compra {0} ya se encuentra anulada")]
    FacturaYaAnulada(i64),
    #[error("la factura de compra {0} posee pagos imputados y no puede anularse")]
    FacturaConPagosImputados(i64),
    #[error("la factura de compra {0} posee ventas posteriores de sus ítems y no puede anularse")]
    FacturaConVentasPosteriores(i64),
    #[error("la factura de compra debe contener al menos un ítem")]
    FacturaSinItems,
    #[error("datos inválidos: {0}")]
    DatosInvalidos(String),
    #[error("el monto del pago ({monto}) supera el saldo pendiente ({saldo})")]
    MontoSuperaSaldo { monto: i64, saldo: i64 },
    #[error("descontar de caja requiere medio de pago EFECTIVO")]
    DescuentoCajaRequiereEfectivo,
    #[error("se requiere un Turno de Caja abierto para descontar el pago en efectivo")]
    TurnoCajaRequerido,
    #[error("error monetario: {0}")]
    Money(#[from] MoneyError),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

/// Normaliza un campo de texto opcional: `trim()` y convierte vacío en `None`.
pub fn normalizar_campo_opcional(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// Valida un email opcional: si está presente y no vacío tras `trim()`,
/// exige que contenga exactamente una `@` con texto antes y después y sin espacios.
pub fn validar_email_opcional(raw: Option<String>) -> Result<Option<String>, ComprasError> {
    let Some(email) = normalizar_campo_opcional(raw) else {
        return Ok(None);
    };
    if email.chars().any(|c| c.is_whitespace()) {
        return Err(ComprasError::ProveedorInvalido(format!(
            "formato de email inválido: {email}"
        )));
    }
    let mut parts = email.split('@');
    let local = parts.next().unwrap_or("");
    let domain = parts.next().unwrap_or("");
    let extra = parts.next();
    if local.is_empty() || domain.is_empty() || extra.is_some() {
        return Err(ComprasError::ProveedorInvalido(format!(
            "formato de email inválido: {email}"
        )));
    }
    Ok(Some(email))
}

/// Resuelve la ganancia efectiva en Basis Points siguiendo la prioridad:
/// 1. `ganancia_override_bp` (si `Some`, acotado a la factura, `desde_objetivo = false`)
/// 2. `ganancia_objetivo_producto_bp` (si `> 0`, `desde_objetivo = true`)
/// 3. `ganancia_encabezado_bp` (`desde_objetivo = false`)
pub fn resolver_ganancia_efectiva(
    ganancia_objetivo_producto_bp: i64,
    ganancia_encabezado_bp: i64,
    ganancia_override_bp: Option<i64>,
) -> Result<(BasisPoints, bool), ComprasError> {
    if ganancia_objetivo_producto_bp < 0 || ganancia_encabezado_bp < 0 {
        return Err(ComprasError::DatosInvalidos(
            "la ganancia en basis points no puede ser negativa".to_string(),
        ));
    }
    if let Some(override_bp) = ganancia_override_bp {
        if override_bp < 0 {
            return Err(ComprasError::DatosInvalidos(
                "el override de ganancia no puede ser negativo".to_string(),
            ));
        }
        return Ok((BasisPoints(override_bp), false));
    }
    if ganancia_objetivo_producto_bp > 0 {
        return Ok((BasisPoints(ganancia_objetivo_producto_bp), true));
    }
    Ok((BasisPoints(ganancia_encabezado_bp), false))
}

/// Calcula la variación porcentual de costo neto en `BasisPoints` respecto al costo previo.
/// Retorna `None` si el costo previo es `<= 0` o no hubo cambio.
pub fn calcular_variacion_costo_bp(
    costo_previo: Centavos,
    costo_nuevo: Centavos,
) -> Option<BasisPoints> {
    if costo_previo.0 <= 0 || costo_nuevo.0 == costo_previo.0 {
        return None;
    }
    let delta = Decimal::from(costo_nuevo.0 - costo_previo.0);
    let bp = delta
        .checked_mul(Decimal::from(10_000_i64))?
        .checked_div(Decimal::from(costo_previo.0))?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()?;
    Some(BasisPoints(bp))
}

#[derive(Serialize)]
struct CanonicalFacturaPayload<'a> {
    proveedor_id: i64,
    tipo_comp: &'static str,
    nro_comp: &'a str,
    ganancia_encabezado_bp: i64,
    percepciones_centavos: i64,
    items: &'a [ItemFacturaCompraInput],
}

pub fn calcular_payload_hash_factura(input: &NuevaFacturaCompraInput) -> String {
    let canonical = CanonicalFacturaPayload {
        proveedor_id: input.proveedor_id,
        tipo_comp: input.tipo_comp.as_str(),
        nro_comp: input.nro_comp.trim(),
        ganancia_encabezado_bp: input.ganancia_encabezado_bp,
        percepciones_centavos: input.percepciones_centavos,
        items: &input.items,
    };
    sha256_hex(&canonical)
}

#[derive(Serialize)]
struct CanonicalPagoProveedorPayload {
    factura_id: i64,
    monto_centavos: i64,
    medio: &'static str,
    descontar_de_caja: bool,
}

pub fn calcular_payload_hash_pago_proveedor(input: &NuevoPagoProveedorInput) -> String {
    let canonical = CanonicalPagoProveedorPayload {
        factura_id: input.factura_id,
        monto_centavos: input.monto_centavos,
        medio: input.medio.as_str(),
        descontar_de_caja: input.descontar_de_caja,
    };
    sha256_hex(&canonical)
}

fn sha256_hex<T: Serialize>(value: &T) -> String {
    let json = serde_json::to_string(value).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(json.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prioridad_ganancia_objetivo_y_override_local() {
        // Sin override, con ganancia objetivo > 0 -> prevalece objetivo
        assert_eq!(
            resolver_ganancia_efectiva(4000, 2000, None).unwrap(),
            (BasisPoints(4000), true)
        );
        // Con override manual -> aplica override sin usar objetivo
        assert_eq!(
            resolver_ganancia_efectiva(4000, 2000, Some(2500)).unwrap(),
            (BasisPoints(2500), false)
        );
        // Sin ganancia objetivo (0) y sin override -> usa encabezado
        assert_eq!(
            resolver_ganancia_efectiva(0, 2000, None).unwrap(),
            (BasisPoints(2000), false)
        );
    }

    #[test]
    fn validacion_email_opcional_proveedores() {
        assert_eq!(validar_email_opcional(None).unwrap(), None);
        assert_eq!(validar_email_opcional(Some("   ".to_string())).unwrap(), None);
        assert_eq!(
            validar_email_opcional(Some("  ventas@nandu.com.ar ".to_string())).unwrap(),
            Some("ventas@nandu.com.ar".to_string())
        );
        assert!(matches!(
            validar_email_opcional(Some("correo-sin-arroba".to_string())),
            Err(ComprasError::ProveedorInvalido(_))
        ));
        assert!(matches!(
            validar_email_opcional(Some("@dominio.com".to_string())),
            Err(ComprasError::ProveedorInvalido(_))
        ));
        assert!(matches!(
            validar_email_opcional(Some("a b@dominio.com".to_string())),
            Err(ComprasError::ProveedorInvalido(_))
        ));
    }

    #[test]
    fn variacion_costo_y_payload_hash_determinista() {
        assert_eq!(
            calcular_variacion_costo_bp(Centavos(8000), Centavos(10_000)),
            Some(BasisPoints(2500))
        );
        assert_eq!(
            calcular_variacion_costo_bp(Centavos(0), Centavos(10_000)),
            None
        );

        let f1 = NuevaFacturaCompraInput {
            idempotency_key: "k1".to_string(),
            proveedor_id: 1,
            tipo_comp: TipoComprobanteCompra::A,
            nro_comp: "0001-00000123".to_string(),
            ganancia_encabezado_bp: 2000,
            percepciones_centavos: 5000,
            items: vec![ItemFacturaCompraInput {
                producto_id: 10,
                cantidad_bultos: 2,
                unidades_por_bulto: 5,
                costo_neto_centavos: 10_000,
                iva_bp: 2100,
                flete_bp: 1000,
                ganancia_override_bp: None,
            }],
        };
        let mut f2 = f1.clone();
        f2.idempotency_key = "k2".to_string();
        assert_eq!(
            calcular_payload_hash_factura(&f1),
            calcular_payload_hash_factura(&f2)
        );
    }
}
