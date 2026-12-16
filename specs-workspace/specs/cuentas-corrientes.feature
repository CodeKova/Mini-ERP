Feature: Cuentas Corrientes de clientes, Ledger inmutable y Asiento Compensatorio
  Como operador de caja o administrador de erp-mini
  Quiero gestionar ventas en Cuenta Corriente, cobros idempotentes y reversiones con Asiento Compensatorio
  Para controlar el crédito a clientes con trazabilidad contable inmutable sin alterar turnos cerrados

  Rule: Las ventas con Cuenta Corriente validan cliente activo, límite y emiten Boleta de Cuenta Corriente

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Venta combinada con efectivo y Cuenta Corriente crea boleta por la porción fiada
      Given un cliente activo con tope crediticio de 50000 centavos
      And un producto activo con stock inicial de 5000 Mili-unidad
      And el precio unitario del producto es 10000 centavos
      When confirma una venta de 2000 Mili-unidad con idempotency_key único
      And abona 5000 centavos en efectivo más 15000 centavos en cuenta corriente
      Then se crea una Boleta de Cuenta Corriente abierta por 15000 centavos
      And se emite un Documento Interno de venta en cuenta corriente con la leyenda legal obligatoria

    Scenario Outline: Venta en Cuenta Corriente que supera el límite de crédito exige PIN de supervisor válido
      Given un cliente activo con tope crediticio de 10000 centavos
      And un usuario supervisor con PIN configurado
      When intenta confirmar una venta en cuenta corriente por 15000 centavos usando PIN "<validez_pin>"
      Then la venta en cuenta corriente con límite excedido resulta "<resultado_venta>"

      Examples:
        | validez_pin | resultado_venta |
        | correcto    | confirmada      |
        | incorrecto  | rechazada       |

    Scenario: Rechazo de venta en Cuenta Corriente para cliente inactivo
      Given un cliente inactivo registrado en el comercio
      When intenta confirmar una venta en cuenta corriente para el cliente inactivo
      Then la venta en cuenta corriente es rechazada por cliente inactivo

  Rule: Los cobros de Cuenta Corriente son idempotentes e impactan Caja solo en efectivo

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Cobro parcial en efectivo reduce el saldo e incrementa el efectivo teórico del Turno de Caja
      Given una Boleta de Cuenta Corriente abierta con saldo de 20000 centavos
      When registra un cobro de cuenta corriente en efectivo por 8000 centavos con idempotency_key único
      Then la Boleta de Cuenta Corriente permanece abierta con saldo de 12000 centavos
      And el movimiento de cobro queda asentado en el Ledger con impacto en efectivo del Turno de Caja

    Scenario: Cobro total por transferencia cancela la boleta sin alterar el efectivo del Turno de Caja
      Given una Boleta de Cuenta Corriente abierta con saldo de 15000 centavos
      And una cuenta de transferencia activa en el comercio
      When registra un cobro de cuenta corriente por transferencia de 15000 centavos
      Then la Boleta de Cuenta Corriente pasa a estado cancelada con saldo cero
      And se emite un Documento Interno de cancelación de cuenta corriente
      And el efectivo teórico del Turno de Caja no incluye el cobro por transferencia

    Scenario: Reintento de cobro con igual idempotency_key es idempotente y distinto genera conflicto
      Given una Boleta de Cuenta Corriente abierta con saldo de 20000 centavos
      And un cobro de cuenta corriente ya confirmado con un idempotency_key determinado
      When se reintenta el mismo cobro de cuenta corriente con idéntico idempotency_key
      And se intenta otro cobro de cuenta corriente diferente reutilizando el mismo idempotency_key
      Then el reintento devuelve el movimiento original sin duplicar cobros
      And el segundo intento distinto es rechazado por conflicto de idempotencia

    Scenario Outline: Rechazo de cobro de cuenta corriente ante condiciones inválidas
      Given una Boleta de Cuenta Corriente preparada para validar "<condicion_cobro>"
      When intenta registrar el cobro de cuenta corriente bajo "<condicion_cobro>"
      Then el cobro de cuenta corriente es rechazado sin alterar la boleta

      Examples:
        | condicion_cobro                     |
        | monto superior al saldo pendiente   |
        | efectivo sin Turno de Caja abierto  |
        | boleta ya cancelada                 |

  Rule: El Ledger es append-only y toda corrección usa Asiento Compensatorio autorizado

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario supervisor con PIN configurado

    Scenario: Reversión con Asiento Compensatorio reabre la boleta y anula el comprobante
      Given un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto
      And una Boleta de Cuenta Corriente cancelada mediante un cobro en efectivo por 15000 centavos
      When el operador revierte el cobro con Asiento Compensatorio autorizado por PIN con impacto en caja
      Then la Boleta de Cuenta Corriente se reabre con saldo de 15000 centavos
      And el comprobante de cancelación previo queda en estado anulado
      And el Asiento Compensatorio descuenta el efectivo del Turno de Caja abierto

    Scenario: Reversión contable sobre cobro de Turno de Caja cerrado no muta el turno cerrado
      Given un cobro de cuenta corriente en efectivo asentado sobre un Turno de Caja cerrado
      And un usuario autenticado con rol "ADMIN"
      When el administrador emite un Asiento Compensatorio contable sin impacto en caja
      Then el Turno de Caja cerrado conserva intacto su saldo teórico original
      And el Turno de Caja cerrado conserva intacta su diferencia original
      And la Boleta de Cuenta Corriente se reabre sin generar egresos en caja

    Scenario Outline: Bloqueo de mutación directa del Ledger o reversión inválida
      Given un cobro de cuenta corriente asentado en el Ledger
      When intenta ejecutar "<accion_invalida>" sobre el Ledger de cuentas corrientes
      Then la operación sobre el Ledger es rechazada preservando la inmutabilidad

      Examples:
        | accion_invalida                                        |
        | modificación o borrado directo del Ledger              |
        | reversión sin autorización de administrador o PIN válido |
        | segunda reversión sobre el mismo cobro                 |
