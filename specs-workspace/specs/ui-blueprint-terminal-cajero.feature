Feature: Terminal unificada de Cajero Blueprint Técnico

  Rule: Las vistas de la Terminal CAJA aplican el diseño Blueprint Técnico sin exponer datos administrativos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Las vistas operativas de caja se renderizan bajo el App Shell Blueprint sin fuga de datos
      Given un usuario autenticado con rol "CAJA"
      When solicita la vista de "<vista>"
      Then la respuesta HTML incluye el App Shell Blueprint de caja con navegación por atajos
      And la navegación del App Shell oculta enlaces administrativos
      And la vista omite costos de compra
      And la vista omite márgenes de ganancia

      Examples:
        | vista                  |
        | Mostrador POS          |
        | Panel de Caja          |
        | Cuentas Corrientes     |
        | Devoluciones y Cambios |

  Rule: El contrato keyboard-first opera de forma uniforme e inmune a ráfagas del lector USB HID

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Las vistas de la Terminal CAJA exponen el mapa unificado de atajos inmune a HID
      Given un usuario autenticado con rol "CAJA"
      When solicita la vista de "Mostrador POS"
      Then la vista expone el contrato unificado de atajos Blueprint para caja
      And el controlador de atajos descarta ráfagas más rápidas que el umbral USB HID

  Rule: Sin Turno de Caja abierto se rechazan operaciones en efectivo con conflicto atómico y se habilita la apertura

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La vista POS sin Turno de Caja abierto deshabilita el cobro directo y mantiene el envío a cola
      Given un usuario autenticado con rol "CAJA"
      And no tiene un Turno de Caja abierto
      When solicita la vista de "Mostrador POS"
      Then la acción de confirmar cobro permanece deshabilitada con acceso directo a abrir Turno de Caja
      And mantiene habilitado el buscador rápido
      And mantiene habilitado el despacho de Pedido POS hacia la cola

    Scenario: Las operaciones en efectivo sin Turno de Caja abierto son rechazadas con conflicto atómico
      Given un usuario autenticado con rol "CAJA"
      And no tiene un Turno de Caja abierto
      When intenta cobrar una venta en efectivo desde la terminal de caja
      And intenta registrar una Devolución en efectivo sin Turno de Caja abierto
      And intenta revertir en efectivo un movimiento de Cuenta Corriente sin Turno de Caja abierto
      Then todas las operaciones en efectivo sin turno son rechazadas por conflicto de turno requerido

  Rule: Los Pedidos POS respetan el bloqueo por terminal, SSE con Page Visibility y concurrencia

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La toma simultánea de un Pedido POS con bloqueo vigente es rechazada por conflicto
      Given un usuario autenticado con rol "CAJA"
      And el operador posee un Turno de Caja abierto
      And existe un Pedido POS tomado por otra terminal dentro de los últimos 600 segundos
      When otra terminal intenta tomar el mismo Pedido POS
      Then la toma simultánea es rechazada por bloqueo vigente de otra terminal

    Scenario: La cola de Pedidos POS expone SSE controlado por visibilidad y resalta bloqueos vencidos
      Given un usuario autenticado con rol "CAJA"
      And el operador posee un Turno de Caja abierto
      When solicita la vista de "Panel de Caja"
      Then la vista conecta el stream SSE de pedidos controlado por visibilidad de página
      And prepara la acción de retoma para bloqueos vencidos

  Rule: Los diálogos nativos, el Arqueo Ciego y la impresión de Documento Interno cumplen estándares nativos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Los diálogos operativos usan dialog nativo accesible y Arqueo Ciego sin saldo teórico
      Given un usuario autenticado con rol "CAJA"
      And el operador posee un Turno de Caja abierto
      When solicita la vista de "Panel de Caja"
      Then los diálogos operativos usan elemento dialog nativo sin atributos ARIA redundantes
      And el diálogo de Arqueo Ciego permite conteo físico sin exhibir el saldo teórico

    Scenario: La vista imprimible de Documento Interno incluye leyenda legal y reglas de impresión
      Given un usuario autenticado con rol "CAJA"
      And el operador posee un Turno de Caja abierto
      When solicita la vista de "Mostrador POS"
      Then incluye el diálogo imprimible de Documento Interno con leyenda legal obligatoria
      And la hoja de estilos principal define reglas de impresión limpia para comprobantes
