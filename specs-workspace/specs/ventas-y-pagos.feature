Feature: Ventas atómicas, pagos combinados, descuentos con PIN y stock
  Como operador de caja de erp-mini
  Quiero registrar ventas atómicas con pagos combinados, idempotencia, descuentos controlados y descuento de stock
  Para operar el mostrador sin trabas ni duplicaciones y emitir Documento Interno válido

  Rule: Toda venta confirmada es atómica, idempotente y emite Documento Interno

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Venta confirmada con pagos combinados descuenta stock, actualiza última venta y emite Documento Interno
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And el precio unitario del producto es 10000 centavos
      When confirma una venta de 2000 Mili-unidad con idempotency_key único
      And abona con pagos combinados en efectivo más transferencia verificada
      Then la venta queda confirmada por el total exacto
      And el stock del producto disminuye a 3000 Mili-unidad con última venta actualizada
      And se emite un Documento Interno de venta con snapshot del comercio
      And el Documento Interno incluye la leyenda legal obligatoria

    Scenario: Reintento con el mismo idempotency_key devuelve la venta original sin duplicar movimientos
      Given una venta previamente confirmada con un idempotency_key determinado
      When se reintenta confirmar la misma venta con idéntico idempotency_key
      Then el sistema devuelve la venta original sin duplicar cobros ni stock

    Scenario: Reintento con el mismo idempotency_key y contenido distinto es rechazado por conflicto
      Given una venta previamente confirmada con un idempotency_key determinado
      When se reintenta confirmar una venta diferente reutilizando el mismo idempotency_key
      Then la operación es rechazada por conflicto de idempotencia

  Rule: Los medios de pago respetan validaciones de tarjetas, transferencias y fronteras del incremento

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Pago con tarjeta en cuotas aplica tasa en Basis Points y mantiene recargo cero en una cuota
      Given una tarjeta con 0 Basis Points en 1 cuota
      And la misma tarjeta configurada con 1500 Basis Points en 3 cuotas
      When confirma una venta con tarjeta en 1 cuota sobre 10000 centavos base
      And confirma una venta con tarjeta en 3 cuotas sobre 10000 centavos base
      Then la venta en 1 cuota mantiene un total de 10000 centavos
      And la venta en 3 cuotas resulta en un total de 11500 centavos

    Scenario: Pago por transferencia pendiente queda registrado y permite verificación posterior sin mutar montos
      Given una cuenta de transferencia activa en el comercio
      When confirma una venta con transferencia en estado pendiente hacia esa cuenta
      And posteriormente un operador de caja verifica la transferencia pendiente
      Then el pago pasa a estado verificada preservando intacto su monto original

    Scenario Outline: Rechazo de venta por pagos inconsistentes o cuenta corriente sin cliente
      When intenta confirmar una venta con "<condicion_pago>"
      Then la venta es rechazada sin alterar stock ni caja

      Examples:
        | condicion_pago                     |
        | suma de pagos inconsistente        |
        | medio cuenta corriente sin cliente |

  Rule: Los descuentos que superan el tope del rol requieren PIN de supervisor

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Descuento dentro del tope del rol se aplica sin autorización adicional
      When confirma una venta aplicando un descuento de 500 Basis Points dentro de su tope
      Then la venta se confirma con el descuento aplicado sin requerir PIN de supervisor

    Scenario Outline: Descuento que supera el tope del rol exige PIN de supervisor válido
      Given un usuario supervisor con PIN configurado
      When intenta confirmar una venta con descuento de 1500 Basis Points usando PIN "<validez_pin>"
      Then la venta con descuento supervisado resulta "<resultado_venta>"

      Examples:
        | validez_pin | resultado_venta |
        | correcto    | confirmada      |
        | incorrecto  | rechazada       |

  Rule: La continuidad de mostrador permite stock negativo alertado y valida productos fraccionables

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Venta que deja stock negativo se confirma con alerta de stock
      Given un producto activo con stock inicial de 1000 Mili-unidad
      And el precio unitario del producto es 10000 centavos
      When confirma una venta de 3000 Mili-unidad en efectivo
      Then la venta queda confirmada por el total exacto
      And el stock del producto queda en -2000 Mili-unidad con alerta de stock negativo

    Scenario: Rechazo de cantidad fraccionada en Mili-unidad para un producto que no admite fracción
      Given un producto activo que no admite fraccionamiento
      When intenta confirmar una venta por 1500 Mili-unidad del producto
      Then la venta es rechazada por cantidad fraccionada no permitida
