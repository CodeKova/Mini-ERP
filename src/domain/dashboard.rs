use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::money::{calcular_importe_neto, Centavos, MiliUnidades, MoneyError};

#[derive(Debug, Error)]
pub enum DashboardError {
    #[error("producto no encontrado: {0}")]
    ProductoNoEncontrado(i64),
    #[error("error monetario: {0}")]
    Money(#[from] MoneyError),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeriodoDashboard {
    Hoy,
    Ultimos7Dias,
    MesActual,
}

impl PeriodoDashboard {
    pub fn from_query(raw: Option<&str>) -> Self {
        match raw.map(str::trim).map(str::to_ascii_lowercase).as_deref() {
            Some("7d") | Some("ultimos_7_dias") | Some("semana") => Self::Ultimos7Dias,
            Some("mes") | Some("mes_actual") => Self::MesActual,
            _ => Self::Hoy,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Hoy => "hoy",
            Self::Ultimos7Dias => "7d",
            Self::MesActual => "mes",
        }
    }

    pub fn etiqueta(&self) -> &'static str {
        match self {
            Self::Hoy => "Hoy",
            Self::Ultimos7Dias => "Últimos 7 días",
            Self::MesActual => "Mes actual",
        }
    }

    /// Calcula el rango `[desde_ts, hasta_ts]` en segundos UNIX UTC.
    pub fn rango_ts(&self, ahora_ts: i64) -> (i64, i64) {
        let days = ahora_ts.div_euclid(86_400);
        let (y, m, d) = civil_from_days(days);
        let desde = match self {
            Self::Hoy => days_from_civil(y, m as i64, d as i64) * 86_400,
            Self::Ultimos7Dias => ahora_ts.saturating_sub(7 * 86_400),
            Self::MesActual => days_from_civil(y, m as i64, 1) * 86_400,
        };
        (desde, ahora_ts)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EstadoProducto {
    Activo,
    SinRotacion,
    Inactivo,
}

impl EstadoProducto {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Activo => "ACTIVO",
            Self::SinRotacion => "SIN_ROTACION",
            Self::Inactivo => "INACTIVO",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "ACTIVO" => Some(Self::Activo),
            "SIN_ROTACION" => Some(Self::SinRotacion),
            "INACTIVO" => Some(Self::Inactivo),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardResumen {
    pub periodo: String,
    pub periodo_etiqueta: String,
    pub desde_ts: i64,
    pub hasta_ts: i64,
    pub ventas_devengadas_centavos: i64,
    pub dinero_real_centavos: i64,
    pub transferencias_pendientes_centavos: i64,
    pub transferencias_pendientes_cantidad: i64,
    pub margen_bruto_centavos: i64,
    pub deuda_cc_centavos: i64,
    pub deuda_proveedores_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConciliacionMedioPagoItem {
    pub medio_label: String,
    pub operaciones: i64,
    pub estado_label: String,
    pub estado_tone: String, // "success" | "warning" | "neutral"
    pub monto_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardAlertaAccionable {
    pub titulo: String,
    pub detalle: String,
    pub severidad: String,    // "error" | "warning" | "info"
    pub accion_label: String, // "Reponer" | "Ordenar" | "Pagar" | "Conciliar"
    pub accion_href: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardPanelExtra {
    pub margen_bp_str: String, // ej. "30,9 %"
    pub clientes_cc_cantidad: i64,
    pub conciliacion: Vec<ConciliacionMedioPagoItem>,
    pub alertas_activas_total: usize,
    pub alertas_items: Vec<DashboardAlertaAccionable>,
    pub backup: AlertaBackupEstado,
    pub backup_fecha_str: Option<String>,
    pub backup_tamano_str: Option<String>,
}

impl Default for DashboardPanelExtra {
    fn default() -> Self {
        Self {
            margen_bp_str: "0,0 %".to_string(),
            clientes_cc_cantidad: 0,
            conciliacion: Vec::new(),
            alertas_activas_total: 0,
            alertas_items: Vec::new(),
            backup: AlertaBackupEstado {
                severidad: "info".to_string(),
                estado: "SIN_BACKUPS".to_string(),
                mensaje: "Sin backups registrados".to_string(),
                creado_ts: None,
                detalle_error: None,
            },
            backup_fecha_str: None,
            backup_tamano_str: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertaStockItem {
    pub producto_id: i64,
    pub nombre: String,
    pub stock_mili: i64,
    pub stock_minimo_mili: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertaSinRotacionItem {
    pub producto_id: i64,
    pub nombre: String,
    pub stock_mili: i64,
    pub ultima_venta_ts: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertaTransferenciaItem {
    pub origen: String,
    pub referencia_id: i64,
    pub monto_centavos: i64,
    pub referencia_corta: Option<String>,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertaMargenItem {
    pub producto_id: i64,
    pub nombre: String,
    pub costo_neto_centavos: i64,
    pub precio_venta_centavos: i64,
    pub ganancia_objetivo_bp: i64,
    pub margen_real_bp: i64,
    pub desvio_bp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertaBackupEstado {
    pub severidad: String,
    pub estado: String,
    pub mensaje: String,
    pub creado_ts: Option<i64>,
    pub detalle_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlertasResumen {
    pub latencia_ms: u64,
    pub latencia_us: u64,
    pub stock_negativo: Vec<AlertaStockItem>,
    pub stock_bajo: Vec<AlertaStockItem>,
    pub sin_rotacion: Vec<AlertaSinRotacionItem>,
    pub transferencias_pendientes: Vec<AlertaTransferenciaItem>,
    pub desvio_margen: Vec<AlertaMargenItem>,
    pub ultimo_backup: AlertaBackupEstado,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluacionEstadosResumen {
    pub pasados_a_sin_rotacion: usize,
    pub pasados_a_inactivo: usize,
    pub dias_sin_rotacion: i64,
    pub evaluado_ts: i64,
}

/// Calcula el margen bruto estimado de un ítem vendido:
/// `subtotal_centavos - round_half_up(costo_unitario_centavos * cantidad_mili / 1000)`.
pub fn calcular_margen_bruto_item(
    subtotal_centavos: i64,
    costo_unitario_centavos: i64,
    cantidad_mili: i64,
) -> Result<i64, MoneyError> {
    if costo_unitario_centavos <= 0 || cantidad_mili <= 0 {
        return Ok(subtotal_centavos);
    }
    let costo_total = calcular_importe_neto(
        MiliUnidades(cantidad_mili),
        Centavos(costo_unitario_centavos),
    )?;
    subtotal_centavos
        .checked_sub(costo_total.0)
        .ok_or(MoneyError::Overflow)
}

/// Calcula `(margen_real_bp, desvio_bp)` para un producto con `costo_neto > 0` y `ganancia_objetivo_bp > 0`.
pub fn calcular_desvio_margen_bp(
    costo_neto_centavos: i64,
    precio_venta_centavos: i64,
    ganancia_objetivo_bp: i64,
) -> Option<(i64, i64)> {
    if costo_neto_centavos <= 0 || ganancia_objetivo_bp <= 0 {
        return None;
    }
    let margen = Decimal::from(precio_venta_centavos - costo_neto_centavos)
        .checked_mul(Decimal::from(10_000_i64))?
        .checked_div(Decimal::from(costo_neto_centavos))?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()?;
    let desvio = ganancia_objetivo_bp.checked_sub(margen)?;
    Some((margen, desvio))
}

/// Algoritmo de Howard Hinnant para convertir fecha civil a días desde 1970-01-01.
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Algoritmo de Howard Hinnant para convertir días desde 1970-01-01 a `(año, mes, día)`.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn margen_bruto_half_up_exacto_sin_float() {
        // 1500 mili-unidades * 3333 centavos / 1000 = 4999.5 -> 5000 centavos
        // subtotal 10000 - 5000 = 5000 centavos
        let margen = calcular_margen_bruto_item(10_000, 3_333, 1_500).unwrap();
        assert_eq!(margen, 5_000);
    }

    #[test]
    fn desvio_margen_calcula_basis_points_con_half_up() {
        // Costo 1000, precio 1200 -> 2000 bp; objetivo 3000 bp -> desvío 1000 bp
        let (real_bp, desvio_bp) = calcular_desvio_margen_bp(1_000, 1_200, 3_000).unwrap();
        assert_eq!(real_bp, 2_000);
        assert_eq!(desvio_bp, 1_000);
        assert!(calcular_desvio_margen_bp(0, 1_200, 3_000).is_none());
        assert!(calcular_desvio_margen_bp(1_000, 1_200, 0).is_none());
    }

    #[test]
    fn periodos_dashboard_separan_hoy_7d_y_mes() {
        // 2026-06-15 14:30:00 UTC
        let mid_month = days_from_civil(2026, 6, 15) * 86_400 + 14 * 3600 + 30 * 60;
        let (d_hoy, h_hoy) = PeriodoDashboard::Hoy.rango_ts(mid_month);
        let (d_7d, _) = PeriodoDashboard::Ultimos7Dias.rango_ts(mid_month);
        let (d_mes, _) = PeriodoDashboard::MesActual.rango_ts(mid_month);

        assert_eq!(h_hoy, mid_month);
        assert_eq!(d_hoy, days_from_civil(2026, 6, 15) * 86_400);
        assert_eq!(d_7d, mid_month - 7 * 86_400);
        assert_eq!(d_mes, days_from_civil(2026, 6, 1) * 86_400);
    }
}
