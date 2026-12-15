Feature: Turnos de Caja, movimientos de efectivo y Arqueo Ciego
  Como operador de caja o administrador de erp-mini
  Quiero gestionar la apertura, los movimientos de efectivo y el cierre por Arqueo Ciego de cada Turno de Caja
  Para controlar el efectivo real del comercio con trazabilidad e inmutabilidad

  Rule: Solo se permite operar caja con un Turno de Caja abierto único por usuario

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema

    Scenario: Apertura exitosa de un Turno de Caja con fondo inicial
      When abre un Turno de Caja con un fondo inicial de 100000 centavos
      Then el Turno de Caja queda abierto con fondo inicial de 100000 centavos

    Scenario: Rechazo de apertura duplicada cuando el usuario ya tiene un Turno de Caja abierto
      Given el operador posee un Turno de Caja abierto
      When intenta abrir otro Turno de Caja con un fondo inicial de 50000 centavos
      Then la apertura del Turno de Caja es rechazada por turno ya abierto

    Scenario: Rechazo de cobro de venta sin un Turno de Caja abierto
      When intenta confirmar una venta en efectivo por 15000 centavos
      Then la venta es rechazada por ausencia de Turno de Caja abierto

  Rule: Los movimientos manuales de efectivo exigen turno abierto y motivo obligatorio

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario Outline: Registro de movimientos manuales de efectivo sobre un Turno de Caja abierto
      When registra un movimiento manual "<tipo_movimiento>" por <monto_centavos> centavos con motivo "<motivo>"
      Then el movimiento de efectivo queda asentado en el Turno de Caja

      Examples:
        | tipo_movimiento | monto_centavos | motivo               |
        | INGRESO         | 25000          | Refuerzo de cambio   |
        | RETIRO          | 15000          | Pago a proveedor gas |

    Scenario: Rechazo de movimiento manual sin motivo o con monto no positivo
      When intenta registrar un retiro de efectivo sin motivo válido
      Then el movimiento de efectivo es rechazado por datos inválidos

  Rule: El cierre aplica Arqueo Ciego inmutable con visibilidad restringida a administración

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema

    Scenario: Cierre de Turno de Caja con Arqueo Ciego oculta saldo teórico y diferencia al operador de caja
      Given el operador posee un Turno de Caja abierto
      And existen movimientos de efectivo registrados en el turno
      When cierra el Turno de Caja declarando un conteo físico de 118000 centavos
      Then el Turno de Caja queda cerrado de forma inmutable
      And la respuesta para el operador omite el saldo teórico
      And la respuesta para el operador omite la diferencia de arqueo

    Scenario: Un administrador consulta el saldo teórico y la diferencia de un Turno de Caja cerrado
      Given un Turno de Caja cerrado tras un Arqueo Ciego con diferencia registrada
      And un usuario autenticado con rol "ADMIN"
      When el administrador consulta el detalle del Arqueo Ciego del turno cerrado
      Then visualiza el saldo teórico calculado
      And visualiza la diferencia resultante del arqueo

    Scenario: Un Turno de Caja cerrado rechaza nuevos movimientos y un segundo cierre
      Given un Turno de Caja cerrado tras un Arqueo Ciego con diferencia registrada
      When el operador intenta registrar un retiro sobre el turno cerrado
      And el operador intenta volver a cerrar el turno cerrado
      Then la operación sobre el turno cerrado es rechazada por inmutabilidad
