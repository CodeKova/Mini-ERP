use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use thiserror::Error;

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

/// Multiplica un monto en `Centavos` por un factor entero con verificación explícita de desbordamiento.
pub fn multiplicar_seguro(monto: Centavos, factor: i64) -> Result<Centavos, MoneyError> {
    monto
        .0
        .checked_mul(factor)
        .map(Centavos)
        .ok_or(MoneyError::Overflow)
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
    }
}
