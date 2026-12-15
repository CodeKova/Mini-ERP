Feature: Aritmética monetaria exacta y redondeo Half-Up
  Como responsable comercial de erp-mini
  Quiero operar dinero, tasas y cantidades con tipos enteros exactos y redondeo Half-Up
  Para evitar desvíos de centavos o errores de coma flotante en precios y stock

  Rule: El redondeo de precios a la centena aplica siempre Half-Up

    Scenario Outline: Redondeo tradicional a la centena más cercana
      Given un monto base de <monto_base> centavos
      When se aplica el redondeo comercial a la centena
      Then el monto redondeado resulta <monto_esperado> centavos

      Examples:
        | monto_base | monto_esperado |
        | 4850       | 4900           |
        | 4849       | 4800           |
        | 4950       | 5000           |
        | 0          | 0              |
        | 100        | 100            |

  Rule: Los cálculos de cantidades fraccionadas y tasas preservan exactitud entera

    Scenario: Cálculo exacto usando Mili-unidad y Basis Points sin punto flotante
      Given una cantidad fraccionada de 1500 Mili-unidad
      And un precio unitario de 10000 centavos
      And una tasa impositiva de 2100 Basis Points
      When se calcula el importe neto con su recargo impositivo
      Then el importe neto resulta 15000 centavos
      And el recargo impositivo resulta 3150 centavos

    Scenario: Rechazo explícito ante desbordamiento aritmético
      Given una cantidad en el límite máximo representable
      When se intenta multiplicar por un factor que supera el rango seguro
      Then la operación falla con error explícito de desbordamiento
