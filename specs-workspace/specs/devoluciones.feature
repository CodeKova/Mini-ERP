Feature: Devoluciones con reingreso de stock, efecto financiero explícito y cambios
  Como operador de caja o administrador de erp-mini
  Quiero registrar devoluciones y cambios con efecto financiero explícito y reingreso de stock
  Para resolver reclamos manteniendo consistencia entre inventario, caja y Cuentas Corrientes

  Rule: Las devoluciones con venta original reingresan stock y emiten Documento Interno

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Devolución en efectivo reingresa stock, descuenta de caja y emite Documento Interno
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And una venta confirmada de 2000 Mili-unidad a 10000 centavos por unidad
      When registra una Devolución de 1000 Mili-unidad con destino en efectivo de caja
      Then el stock del producto aumenta a 4000 Mili-unidad con asiento de devolución
      And el Turno de Caja abierto registra el reintegro de 10000 centavos en el saldo teórico
      And se emite un Documento Interno de devolución con la leyenda legal obligatoria

    Scenario: Devolución con reducción de Boleta de Cuenta Corriente cancela la boleta al llegar a cero
      Given una venta en cuenta corriente con Boleta de Cuenta Corriente abierta por 10000 centavos
      When registra una Devolución total por 10000 centavos aplicada a reducir la Boleta de Cuenta Corriente
      Then la Boleta de Cuenta Corriente pasa a estado cancelada con saldo cero
      And se emite un Documento Interno de cancelación de cuenta corriente

    Scenario: Reintento idempotente de Devolución es idempotente y distinto genera conflicto
      Given una Devolución ya confirmada con un idempotency_key determinado
      When se reintenta confirmar la misma Devolución con idéntico idempotency_key
      And se intenta otra Devolución diferente reutilizando el mismo idempotency_key
      Then el reintento devuelve la Devolución original sin duplicar stock
      And la segunda Devolución distinta es rechazada por conflicto de idempotencia

  Rule: Los cambios vinculan la Devolución con una nueva venta y sin ticket exigen autorización

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Cambio atómico por producto mayor reingresa devuelto, descuenta nuevo y cobra diferencia
      Given una venta confirmada de un artículo de 10000 centavos
      And otro producto activo de reemplazo con precio unitario de 15000 centavos
      When registra una Devolución con destino cambio abonando la diferencia de 5000 centavos en efectivo
      Then el artículo devuelto reingresa al stock del catálogo
      And el nuevo producto de reemplazo descuenta su stock vendido
      And la nueva venta vinculada al cambio registra diferencia cobrada de 5000 centavos

    Scenario Outline: Devolución sin venta original exige autorización de administrador o PIN de supervisor
      Given un producto activo registrado en el catálogo
      And un usuario supervisor con PIN configurado
      When intenta registrar una Devolución sin venta original usando PIN "<validez_pin>"
      Then la Devolución sin venta original resulta "<resultado_devolucion>"

      Examples:
        | validez_pin | resultado_devolucion |
        | correcto    | confirmada           |
        | incorrecto  | rechazada            |

  Rule: Las devoluciones bloquean excesos de cantidad, sobregiro de boleta y falta de turno abierto

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema

    Scenario Outline: Rechazo de Devolución ante condiciones inválidas o excedentes
      Given un contexto preparado para validar "<condicion_devolucion>"
      When intenta registrar la Devolución bajo "<condicion_devolucion>"
      Then la Devolución es rechazada sin alterar stock, caja ni boletas

      Examples:
        | condicion_devolucion                                |
        | cantidad acumulada superior a la vendida            |
        | reducción superior al saldo pendiente de la boleta  |
        | reintegro en efectivo sin Turno de Caja abierto     |
        | motivo vacío o sin ítems                            |
