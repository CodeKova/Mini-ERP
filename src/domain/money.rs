use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use std::str::FromStr;
use thiserror::Error;

pub const MIN_REMARCACION_BP: i64 = -5_000;
pub const MAX_REMARCACION_BP: i64 = 30_000;
pub const MIN_RECARGO_MEDIO_BP: i64 = -10_000;
pub const MAX_RECARGO_MEDIO_BP: i64 = 30_000;

/// Monto expresado en centavos enteros (`i64`). Prohibido `f32`/`f64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Centavos(pub i64);

/// Tasa o porcentaje expresado en basis points (`i64`, donde `2100` = `21,00 %`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BasisPoints(pub i64);

/// Cantidad o stock expresado en mili-unidades (`i64`, donde `1000` = `1,000` unidad/kg/m).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MiliUnidades(pub i64);

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MoneyError {
    #[error("desbordamiento aritmético en operación monetaria")]
    Overflow,
    #[error("entrada monetaria inválida: {0}")]
    InvalidInput(String),
}

fn decimal_to_centavos(value: Decimal) -> Result<Centavos, MoneyError> {
    value
        .to_i64()
        .map(Centavos)
        .ok_or(MoneyError::Overflow)
}

/// Redondea un monto en centavos a la centena más cercana usando Half-Up (`MidpointAwayFromZero`).
pub fn redondear_centena_half_up(monto: Centavos) -> Result<Centavos, MoneyError> {
    let cien = Decimal::from(100_i64);
    let en_pesos = Decimal::from(monto.0)
        .checked_div(cien)
        .ok_or(MoneyError::Overflow)?;
    let redondeado = en_pesos
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .checked_mul(cien)
        .ok_or(MoneyError::Overflow)?;
    decimal_to_centavos(redondeado)
}

/// Calcula el importe neto en centavos para una cantidad en `MiliUnidades` y precio unitario en `Centavos`.
pub fn calcular_importe_neto(
    cantidad: MiliUnidades,
    precio_unitario: Centavos,
) -> Result<Centavos, MoneyError> {
    if cantidad.0 < 0 || precio_unitario.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "cantidad y precio unitario deben ser no negativos".to_string(),
        ));
    }
    let producto = Decimal::from(cantidad.0)
        .checked_mul(Decimal::from(precio_unitario.0))
        .ok_or(MoneyError::Overflow)?;
    let neto = producto
        .checked_div(Decimal::from(1000_i64))
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    decimal_to_centavos(neto)
}

/// Calcula el recargo en centavos aplicando una tasa en `BasisPoints` sobre una base en `Centavos`.
pub fn calcular_recargo_bp(base: Centavos, tasa: BasisPoints) -> Result<Centavos, MoneyError> {
    if tasa.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "la tasa en basis points no puede ser negativa".to_string(),
        ));
    }
    let producto = Decimal::from(base.0)
        .checked_mul(Decimal::from(tasa.0))
        .ok_or(MoneyError::Overflow)?;
    let recargo = producto
        .checked_div(Decimal::from(10_000_i64))
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    decimal_to_centavos(recargo)
}

/// Calcula el ajuste (recargo o descuento porcentual con signo + costo fijo en centavos)
/// aplicable a un pago según la configuración del medio de pago, con redondeo Half-Up (`MidpointAwayFromZero`).
pub fn calcular_ajuste_medio_pago(
    base: Centavos,
    recargo_bp: BasisPoints,
    costo_fijo: Centavos,
) -> Result<Centavos, MoneyError> {
    if base.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "la base del pago no puede ser negativa".to_string(),
        ));
    }
    if !(MIN_RECARGO_MEDIO_BP..=MAX_RECARGO_MEDIO_BP).contains(&recargo_bp.0) {
        return Err(MoneyError::InvalidInput(format!(
            "el recargo en basis points debe estar entre {MIN_RECARGO_MEDIO_BP} y {MAX_RECARGO_MEDIO_BP}"
        )));
    }
    if costo_fijo.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "el costo fijo no puede ser negativo".to_string(),
        ));
    }
    let producto = Decimal::from(base.0)
        .checked_mul(Decimal::from(recargo_bp.0))
        .ok_or(MoneyError::Overflow)?;
    let porcentual = producto
        .checked_div(Decimal::from(10_000_i64))
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    let porcentual_centavos = decimal_to_centavos(porcentual)?;
    sumar_centavos(porcentual_centavos, costo_fijo)
}

/// Multiplica un monto en `Centavos` por un factor entero con verificación explícita de desbordamiento.
pub fn multiplicar_seguro(monto: Centavos, factor: i64) -> Result<Centavos, MoneyError> {
    monto
        .0
        .checked_mul(factor)
        .map(Centavos)
        .ok_or(MoneyError::Overflow)
}

/// Suma dos montos en `Centavos` con verificación explícita de desbordamiento.
pub fn sumar_centavos(a: Centavos, b: Centavos) -> Result<Centavos, MoneyError> {
    a.0.checked_add(b.0)
        .map(Centavos)
        .ok_or(MoneyError::Overflow)
}

/// Resta dos montos en `Centavos` con verificación explícita de desbordamiento.
pub fn restar_centavos(a: Centavos, b: Centavos) -> Result<Centavos, MoneyError> {
    a.0.checked_sub(b.0)
        .map(Centavos)
        .ok_or(MoneyError::Overflow)
}

/// Calcula el descuento en centavos aplicando `descuento` en `BasisPoints` (`0..=10_000`)
/// sobre una `base` no negativa con redondeo `MidpointAwayFromZero`.
pub fn calcular_descuento_bp(
    base: Centavos,
    descuento: BasisPoints,
) -> Result<Centavos, MoneyError> {
    if base.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "la base del descuento no puede ser negativa".to_string(),
        ));
    }
    if !(0..=10_000).contains(&descuento.0) {
        return Err(MoneyError::InvalidInput(
            "el descuento en basis points debe estar entre 0 y 10000".to_string(),
        ));
    }
    calcular_recargo_bp(base, descuento)
}

/// Aplica un descuento en `BasisPoints` (`0..=10_000`) sobre `base` retornando el neto resultante.
pub fn aplicar_descuento_bp(
    base: Centavos,
    descuento: BasisPoints,
) -> Result<Centavos, MoneyError> {
    let monto_descuento = calcular_descuento_bp(base, descuento)?;
    restar_centavos(base, monto_descuento)
}

fn factor_desde_bp(bp: BasisPoints) -> Result<Decimal, MoneyError> {
    if bp.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "la tasa en basis points no puede ser negativa".to_string(),
        ));
    }
    let fraccion = Decimal::from(bp.0)
        .checked_div(Decimal::from(10_000_i64))
        .ok_or(MoneyError::Overflow)?;
    Decimal::ONE
        .checked_add(fraccion)
        .ok_or(MoneyError::Overflow)
}

/// Calcula el precio de venta en cascada multiplicativa continua:
/// `costo_neto * (1 + flete) * (1 + ganancia) * (1 + iva)`,
/// redondeando al final a la centena más cercana con Half-Up (`MidpointAwayFromZero`).
pub fn calcular_precio_cascada_half_up(
    costo_neto: Centavos,
    flete: BasisPoints,
    ganancia: BasisPoints,
    iva: BasisPoints,
) -> Result<Centavos, MoneyError> {
    if costo_neto.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "el costo neto no puede ser negativo".to_string(),
        ));
    }
    let f_flete = factor_desde_bp(flete)?;
    let f_ganancia = factor_desde_bp(ganancia)?;
    let f_iva = factor_desde_bp(iva)?;

    let continuo = Decimal::from(costo_neto.0)
        .checked_mul(f_flete)
        .ok_or(MoneyError::Overflow)?
        .checked_mul(f_ganancia)
        .ok_or(MoneyError::Overflow)?
        .checked_mul(f_iva)
        .ok_or(MoneyError::Overflow)?;

    let cien = Decimal::from(100_i64);
    let redondeado = continuo
        .checked_div(cien)
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .checked_mul(cien)
        .ok_or(MoneyError::Overflow)?;
    decimal_to_centavos(redondeado)
}

/// Calcula el `Costo Aterrizado` unitario en centavos: `costo_neto * (1 + flete) * (1 + iva)`,
/// redondeado al centavo (`MidpointAwayFromZero`).
pub fn calcular_costo_aterrizado(
    costo_neto: Centavos,
    flete: BasisPoints,
    iva: BasisPoints,
) -> Result<Centavos, MoneyError> {
    if costo_neto.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "el costo neto no puede ser negativo".to_string(),
        ));
    }
    let f_flete = factor_desde_bp(flete)?;
    let f_iva = factor_desde_bp(iva)?;

    let aterrizado = Decimal::from(costo_neto.0)
        .checked_mul(f_flete)
        .ok_or(MoneyError::Overflow)?
        .checked_mul(f_iva)
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    decimal_to_centavos(aterrizado)
}

/// Calcula el subtotal facturado por el proveedor para un ítem (sin flete):
/// `costo_neto * unidades * (1 + iva)`, redondeado al centavo (`MidpointAwayFromZero`).
pub fn calcular_subtotal_proveedor_item(
    costo_neto: Centavos,
    unidades: i64,
    iva: BasisPoints,
) -> Result<Centavos, MoneyError> {
    if costo_neto.0 < 0 || unidades <= 0 {
        return Err(MoneyError::InvalidInput(
            "el costo neto debe ser no negativo y las unidades mayores a cero".to_string(),
        ));
    }
    let f_iva = factor_desde_bp(iva)?;
    let subtotal = Decimal::from(costo_neto.0)
        .checked_mul(Decimal::from(unidades))
        .ok_or(MoneyError::Overflow)?
        .checked_mul(f_iva)
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    decimal_to_centavos(subtotal)
}

/// Aplica un porcentaje de remarcación en `BasisPoints` (`-5000..=30000`, distinto de `0`)
/// sobre un precio en `Centavos` y redondea a la centena más cercana con Half-Up (`MidpointAwayFromZero`).
pub fn aplicar_remarcacion_bp_half_up(
    precio: Centavos,
    porcentaje: BasisPoints,
) -> Result<Centavos, MoneyError> {
    if precio.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "el precio no puede ser negativo".to_string(),
        ));
    }
    if porcentaje.0 == 0 || !(MIN_REMARCACION_BP..=MAX_REMARCACION_BP).contains(&porcentaje.0) {
        return Err(MoneyError::InvalidInput(format!(
            "el porcentaje en basis points debe estar entre {MIN_REMARCACION_BP} y {MAX_REMARCACION_BP} y ser distinto de 0"
        )));
    }

    let fraccion = Decimal::from(porcentaje.0)
        .checked_div(Decimal::from(10_000_i64))
        .ok_or(MoneyError::Overflow)?;
    let factor = Decimal::ONE
        .checked_add(fraccion)
        .ok_or(MoneyError::Overflow)?;
    let bruto = Decimal::from(precio.0)
        .checked_mul(factor)
        .ok_or(MoneyError::Overflow)?;

    let cien = Decimal::from(100_i64);
    let redondeado = bruto
        .checked_div(cien)
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .checked_mul(cien)
        .ok_or(MoneyError::Overflow)?;

    let centavos = decimal_to_centavos(redondeado)?;
    if centavos.0 < 0 {
        return Err(MoneyError::InvalidInput(
            "el precio remarcado no puede ser negativo".to_string(),
        ));
    }
    Ok(centavos)
}

fn parsear_decimal_normalizado(raw: &str) -> Result<Decimal, MoneyError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(MoneyError::InvalidInput("valor decimal vacío".to_string()));
    }
    let has_dot = trimmed.contains('.');
    let has_comma = trimmed.contains(',');
    if has_dot && has_comma {
        return Err(MoneyError::InvalidInput(format!(
            "formato decimal ambiguo: '{trimmed}'"
        )));
    }
    let normalized = if has_comma {
        trimmed.replace(',', ".")
    } else {
        trimmed.to_string()
    };
    Decimal::from_str(&normalized)
        .map_err(|_| MoneyError::InvalidInput(format!("número decimal inválido: '{trimmed}'")))
}

/// Parsea una cadena decimal exacta (ej. `"2540.50"` o `"2540,50"`) a `Centavos` (`i64`) sin usar floats.
pub fn parsear_decimal_a_centavos(raw: &str) -> Result<Centavos, MoneyError> {
    let dec = parsear_decimal_normalizado(raw)?;
    let scaled = dec
        .checked_mul(Decimal::from(100_i64))
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    decimal_to_centavos(scaled)
}

/// Parsea una cadena decimal exacta (ej. `"12"` o `"1.500"`) a `MiliUnidades` (`i64`) sin usar floats.
pub fn parsear_decimal_a_mili(raw: &str) -> Result<MiliUnidades, MoneyError> {
    let dec = parsear_decimal_normalizado(raw)?;
    let scaled = dec
        .checked_mul(Decimal::from(1000_i64))
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    scaled
        .to_i64()
        .map(MiliUnidades)
        .ok_or(MoneyError::Overflow)
}

/// Parsea un porcentaje decimal (ej. `"30.5"` o `"30,5"`) a `BasisPoints` (`i64`) sin usar floats.
pub fn parsear_porcentaje_a_bp(raw: &str) -> Result<BasisPoints, MoneyError> {
    let dec = parsear_decimal_normalizado(raw)?;
    let scaled = dec
        .checked_mul(Decimal::from(100_i64))
        .ok_or(MoneyError::Overflow)?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    scaled
        .to_i64()
        .map(BasisPoints)
        .ok_or(MoneyError::Overflow)
}

/// Formatea `Centavos` como string decimal con exactamente 2 decimales (`1234` -> `"12.34"`).
pub fn formatear_centavos_decimal(monto: Centavos) -> String {
    let d = Decimal::from(monto.0)
        .checked_div(Decimal::from(100_i64))
        .unwrap_or(Decimal::ZERO);
    format!("{d:.2}")
}

/// Formatea `MiliUnidades` como string decimal con exactamente 3 decimales (`1500` -> `"1.500"`).
pub fn formatear_mili_decimal(cant: MiliUnidades) -> String {
    let d = Decimal::from(cant.0)
        .checked_div(Decimal::from(1000_i64))
        .unwrap_or(Decimal::ZERO);
    format!("{d:.3}")
}

/// Formatea `BasisPoints` como porcentaje decimal con exactamente 2 decimales (`3050` -> `"30.50"`).
pub fn formatear_bp_porcentaje(bp: BasisPoints) -> String {
    let d = Decimal::from(bp.0)
        .checked_div(Decimal::from(100_i64))
        .unwrap_or(Decimal::ZERO);
    format!("{d:.2}")
}

fn agrupar_miles_es(entero: u64) -> String {
    let s = entero.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

/// Formatea `Centavos` en moneda argentina sin usar floats (`125050` -> `"$ 1.250,50"`, `-500` -> `"-$ 5,00"`).
pub fn formatear_centavos_ars(monto: Centavos) -> String {
    let signo = if monto.0 < 0 { "-" } else { "" };
    let abs = monto.0.unsigned_abs();
    let ent = agrupar_miles_es(abs / 100);
    let dec = abs % 100;
    format!("{signo}$ {ent},{dec:02}")
}

/// Formatea `BasisPoints` en porcentaje argentino sin usar floats (`1050` -> `"10,50 %"`, `-500` -> `"-5,00 %"`).
pub fn formatear_bp_ar(bp: BasisPoints) -> String {
    let signo = if bp.0 < 0 { "-" } else { "" };
    let abs = bp.0.unsigned_abs();
    let ent = agrupar_miles_es(abs / 100);
    let dec = abs % 100;
    format!("{signo}{ent},{dec:02} %")
}

/// Formatea `MiliUnidades` en formato argentino sin usar floats (`1500` -> `"1,500"`).
pub fn formatear_mili_ar(cant: MiliUnidades) -> String {
    let signo = if cant.0 < 0 { "-" } else { "" };
    let abs = cant.0.unsigned_abs();
    let ent = agrupar_miles_es(abs / 1000);
    let dec = abs % 1000;
    format!("{signo}{ent},{dec:03}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redondeo_centena_half_up_casos_especificados() {
        assert_eq!(redondear_centena_half_up(Centavos(4850)).unwrap(), Centavos(4900));
        assert_eq!(redondear_centena_half_up(Centavos(4849)).unwrap(), Centavos(4800));
        assert_eq!(redondear_centena_half_up(Centavos(4950)).unwrap(), Centavos(5000));
        assert_eq!(redondear_centena_half_up(Centavos(0)).unwrap(), Centavos(0));
        assert_eq!(redondear_centena_half_up(Centavos(100)).unwrap(), Centavos(100));
    }

    #[test]
    fn calculo_exacto_mili_unidad_y_basis_points() {
        let neto = calcular_importe_neto(MiliUnidades(1500), Centavos(10_000)).unwrap();
        assert_eq!(neto, Centavos(15_000));

        let recargo = calcular_recargo_bp(neto, BasisPoints(2100)).unwrap();
        assert_eq!(recargo, Centavos(3150));
    }

    #[test]
    fn rechazo_explicito_por_desbordamiento() {
        assert_eq!(
            multiplicar_seguro(Centavos(i64::MAX), 2),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            calcular_recargo_bp(Centavos(i64::MAX), BasisPoints(i64::MAX)),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            sumar_centavos(Centavos(i64::MAX), Centavos(1)),
            Err(MoneyError::Overflow)
        );
        assert_eq!(
            restar_centavos(Centavos(i64::MIN), Centavos(1)),
            Err(MoneyError::Overflow)
        );
    }

    #[test]
    fn descuentos_bp_y_recargo_cuotas_con_redondeo_half_up() {
        // 500 bp = 5,00 % sobre $100,00 (10_000 centavos) => $5,00 (500 centavos)
        let desc = calcular_descuento_bp(Centavos(10_000), BasisPoints(500)).unwrap();
        assert_eq!(desc, Centavos(500));
        let neto = aplicar_descuento_bp(Centavos(10_000), BasisPoints(500)).unwrap();
        assert_eq!(neto, Centavos(9_500));

        // Redondeo Half-Up: 500 bp sobre 10 centavos = 0.5 -> 1 centavo
        assert_eq!(
            calcular_descuento_bp(Centavos(10), BasisPoints(500)).unwrap(),
            Centavos(1)
        );

        // Descuento fuera de rango [0, 10000] rechazado
        assert!(matches!(
            calcular_descuento_bp(Centavos(1000), BasisPoints(-1)),
            Err(MoneyError::InvalidInput(_))
        ));
        assert!(matches!(
            calcular_descuento_bp(Centavos(1000), BasisPoints(10_001)),
            Err(MoneyError::InvalidInput(_))
        ));

        // Recargo 1500 bp (15%) sobre 10_000 centavos = 1_500; total = 11_500
        let recargo = calcular_recargo_bp(Centavos(10_000), BasisPoints(1500)).unwrap();
        assert_eq!(
            sumar_centavos(Centavos(10_000), recargo).unwrap(),
            Centavos(11_500)
        );
    }

    #[test]
    fn cascada_half_up_costo_aterrizado_y_subtotal_proveedor() {
        // 10000 * 1.10 * 1.30 * 1.21 = 17303 -> Half-Up centena = 17300
        assert_eq!(
            calcular_precio_cascada_half_up(
                Centavos(10_000),
                BasisPoints(1000),
                BasisPoints(3000),
                BasisPoints(2100),
            )
            .unwrap(),
            Centavos(17_300)
        );

        // 10000 * 1.00 * 1.25 * 1.10 = 13750 -> Half-Up centena = 13800
        assert_eq!(
            calcular_precio_cascada_half_up(
                Centavos(10_000),
                BasisPoints(0),
                BasisPoints(2500),
                BasisPoints(1000),
            )
            .unwrap(),
            Centavos(13_800)
        );

        // Costo aterrizado Alfa: 10000 * 1.15 * 1.21 = 13915
        assert_eq!(
            calcular_costo_aterrizado(Centavos(10_000), BasisPoints(1500), BasisPoints(2100))
                .unwrap(),
            Centavos(13_915)
        );
        // Costo aterrizado Beta: 10500 * 1.00 * 1.21 = 12705
        assert_eq!(
            calcular_costo_aterrizado(Centavos(10_500), BasisPoints(0), BasisPoints(2100))
                .unwrap(),
            Centavos(12_705)
        );

        // Subtotal proveedor (sin flete): 10000 * 10 * 1.21 = 121000
        assert_eq!(
            calcular_subtotal_proveedor_item(Centavos(10_000), 10, BasisPoints(2100)).unwrap(),
            Centavos(121_000)
        );

        assert!(matches!(
            calcular_precio_cascada_half_up(
                Centavos(-1),
                BasisPoints(0),
                BasisPoints(0),
                BasisPoints(0)
            ),
            Err(MoneyError::InvalidInput(_))
        ));
        assert!(matches!(
            calcular_subtotal_proveedor_item(Centavos(100), 0, BasisPoints(0)),
            Err(MoneyError::InvalidInput(_))
        ));
    }

    #[test]
    fn remarcacion_bp_half_up_y_parseo_decimal_exacto() {
        // 4850 * 1.10 = 5335 -> centena Half-Up = 5300
        assert_eq!(
            aplicar_remarcacion_bp_half_up(Centavos(4850), BasisPoints(1000)).unwrap(),
            Centavos(5300)
        );
        // 4950 * 1.00? Probamos 5000 * 1.05 = 5250 -> centena Half-Up = 5300
        assert_eq!(
            aplicar_remarcacion_bp_half_up(Centavos(5000), BasisPoints(500)).unwrap(),
            Centavos(5300)
        );
        // Negativo -15% sobre 10000 = 8500
        assert_eq!(
            aplicar_remarcacion_bp_half_up(Centavos(10_000), BasisPoints(-1500)).unwrap(),
            Centavos(8500)
        );
        // Límites válidos -5000 y 30000
        assert_eq!(
            aplicar_remarcacion_bp_half_up(Centavos(10_000), BasisPoints(-5000)).unwrap(),
            Centavos(5000)
        );
        assert_eq!(
            aplicar_remarcacion_bp_half_up(Centavos(10_000), BasisPoints(30_000)).unwrap(),
            Centavos(40_000)
        );
        // Rechazos de rango y 0
        for bad in [0, -5001, -5100, 30_001, 30_100] {
            assert!(matches!(
                aplicar_remarcacion_bp_half_up(Centavos(1000), BasisPoints(bad)),
                Err(MoneyError::InvalidInput(_))
            ));
        }

        // Parseo decimal sin floats
        assert_eq!(parsear_decimal_a_centavos("2540.50").unwrap(), Centavos(254_050));
        assert_eq!(parsear_decimal_a_centavos("2540,50").unwrap(), Centavos(254_050));
        assert_eq!(parsear_decimal_a_mili("12").unwrap(), MiliUnidades(12_000));
        assert_eq!(parsear_decimal_a_mili("1,250").unwrap(), MiliUnidades(1_250));
        assert_eq!(parsear_porcentaje_a_bp("30.5").unwrap(), BasisPoints(3050));
        assert!(parsear_decimal_a_centavos("1.234,56").is_err());
        assert!(parsear_decimal_a_centavos("").is_err());

        assert_eq!(formatear_centavos_decimal(Centavos(254_050)), "2540.50");
        assert_eq!(formatear_mili_decimal(MiliUnidades(12_000)), "12.000");
        assert_eq!(formatear_bp_porcentaje(BasisPoints(3050)), "30.50");
    }

    #[test]
    fn formateadores_argentinos_exactos() {
        assert_eq!(formatear_centavos_ars(Centavos(0)), "$ 0,00");
        assert_eq!(formatear_centavos_ars(Centavos(125_050)), "$ 1.250,50");
        assert_eq!(formatear_centavos_ars(Centavos(123_456_789)), "$ 1.234.567,89");
        assert_eq!(formatear_centavos_ars(Centavos(-500)), "-$ 5,00");
        assert_eq!(formatear_centavos_ars(Centavos(-125_050)), "-$ 1.250,50");

        assert_eq!(formatear_bp_ar(BasisPoints(0)), "0,00 %");
        assert_eq!(formatear_bp_ar(BasisPoints(1050)), "10,50 %");
        assert_eq!(formatear_bp_ar(BasisPoints(-500)), "-5,00 %");

        assert_eq!(formatear_mili_ar(MiliUnidades(0)), "0,000");
        assert_eq!(formatear_mili_ar(MiliUnidades(1500)), "1,500");
        assert_eq!(formatear_mili_ar(MiliUnidades(1_234_500)), "1.234,500");
        assert_eq!(formatear_mili_ar(MiliUnidades(-250)), "-0,250");
    }

    #[test]
    fn ajuste_medio_pago_con_signo_y_costo_fijo_half_up() {
        // 10000 * 1255 bp + 250 = 1255 + 250 = 1505
        assert_eq!(
            calcular_ajuste_medio_pago(Centavos(10_000), BasisPoints(1255), Centavos(250)).unwrap(),
            Centavos(1505)
        );
        // Descuento negativo con mitad exacta: 10010 * -500 bp = -500.5 -> -501
        assert_eq!(
            calcular_ajuste_medio_pago(Centavos(10_010), BasisPoints(-500), Centavos(0)).unwrap(),
            Centavos(-501)
        );
        // Combinado negativo + costo fijo
        assert_eq!(
            calcular_ajuste_medio_pago(Centavos(10_000), BasisPoints(-1000), Centavos(150)).unwrap(),
            Centavos(-850)
        );
        // Límites válidos
        assert_eq!(
            calcular_ajuste_medio_pago(Centavos(10_000), BasisPoints(-10_000), Centavos(0)).unwrap(),
            Centavos(-10_000)
        );
        assert_eq!(
            calcular_ajuste_medio_pago(Centavos(10_000), BasisPoints(30_000), Centavos(0)).unwrap(),
            Centavos(30_000)
        );
        // Inválidos
        assert!(calcular_ajuste_medio_pago(Centavos(-1), BasisPoints(0), Centavos(0)).is_err());
        assert!(calcular_ajuste_medio_pago(Centavos(100), BasisPoints(-10_001), Centavos(0)).is_err());
        assert!(calcular_ajuste_medio_pago(Centavos(100), BasisPoints(30_001), Centavos(0)).is_err());
        assert!(calcular_ajuste_medio_pago(Centavos(100), BasisPoints(0), Centavos(-1)).is_err());
    }
}
