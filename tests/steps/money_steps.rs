use cucumber::{given, then, when};
use erp_mini::domain::money::{
    calcular_importe_neto, calcular_recargo_bp, multiplicar_seguro, redondear_centena_half_up,
    BasisPoints, Centavos, MiliUnidades, MoneyError,
};

use super::ErpWorld;

#[given(expr = "un monto base de {int} centavos")]
fn given_base_amount(world: &mut ErpWorld, monto: i64) {
    world.monto_base = Some(Centavos(monto));
}

#[when("se aplica el redondeo comercial a la centena")]
fn when_apply_half_up_rounding(world: &mut ErpWorld) {
    let base = world.monto_base.expect("monto_base definido");
    world.monto_redondeado = Some(redondear_centena_half_up(base).expect("redondeo válido"));
}

#[then(expr = "el monto redondeado resulta {int} centavos")]
fn then_rounded_amount_is(world: &mut ErpWorld, esperado: i64) {
    assert_eq!(world.monto_redondeado, Some(Centavos(esperado)));
}

#[given(expr = "una cantidad fraccionada de {int} Mili-unidad")]
fn given_mili_quantity(world: &mut ErpWorld, cantidad: i64) {
    world.cantidad_mili = Some(MiliUnidades(cantidad));
}

#[given(expr = "un precio unitario de {int} centavos")]
fn given_unit_price(world: &mut ErpWorld, precio: i64) {
    world.precio_unitario = Some(Centavos(precio));
}

#[given(expr = "una tasa impositiva de {int} Basis Points")]
fn given_tax_rate_bp(world: &mut ErpWorld, tasa: i64) {
    world.tasa_bp = Some(BasisPoints(tasa));
}

#[when("se calcula el importe neto con su recargo impositivo")]
fn when_calculate_net_and_tax(world: &mut ErpWorld) {
    let cant = world.cantidad_mili.expect("cantidad_mili");
    let precio = world.precio_unitario.expect("precio_unitario");
    let tasa = world.tasa_bp.expect("tasa_bp");

    let neto = calcular_importe_neto(cant, precio).expect("cálculo neto");
    let recargo = calcular_recargo_bp(neto, tasa).expect("cálculo recargo");
    world.importe_neto = Some(neto);
    world.recargo_impositivo = Some(recargo);
}

#[then(expr = "el importe neto resulta {int} centavos")]
fn then_net_amount_is(world: &mut ErpWorld, esperado: i64) {
    assert_eq!(world.importe_neto, Some(Centavos(esperado)));
}

#[then(expr = "el recargo impositivo resulta {int} centavos")]
fn then_tax_amount_is(world: &mut ErpWorld, esperado: i64) {
    assert_eq!(world.recargo_impositivo, Some(Centavos(esperado)));
}

#[given("una cantidad en el límite máximo representable")]
fn given_max_representable(world: &mut ErpWorld) {
    world.monto_base = Some(Centavos(i64::MAX));
}

#[when("se intenta multiplicar por un factor que supera el rango seguro")]
fn when_multiply_overflow(world: &mut ErpWorld) {
    let base = world.monto_base.expect("monto_base");
    world.money_error = multiplicar_seguro(base, 2).err();
}

#[then("la operación falla con error explícito de desbordamiento")]
fn then_overflow_error(world: &mut ErpWorld) {
    assert_eq!(world.money_error, Some(MoneyError::Overflow));
}
