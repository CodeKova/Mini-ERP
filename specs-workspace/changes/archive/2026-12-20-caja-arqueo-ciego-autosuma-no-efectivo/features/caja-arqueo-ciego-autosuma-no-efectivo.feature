Feature: Autosuma de medios no efectivos en Arqueo Ciego
  Como operador de caja o administrador de erp-mini
  Quiero que el cierre de Turno de Caja sume automáticamente los medios no efectivos
  Para contar solo el efectivo físico mientras Admin audita el desglose completo

  Rule: Al cerrar el turno el backend autosuma medios no efectivos sin revelar el saldo teórico

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Cierre de turno con medios no efectivos oculta saldo teórico
      Given existen pagos con tarjeta en el turno
      And existen transferencias verificadas en el turno
      And existen transferencias pendientes en el turno
      When cierra el Turno de Caja declarando un conteo físico de 100000 centavos
      Then el Turno de Caja queda cerrado de forma inmutable
      And la respuesta para el operador omite el saldo teórico
      And la respuesta para el operador omite la diferencia de arqueo
      And el operador recibe la autosuma no efectiva con transferencias desglosadas

    Scenario: Cierre de turno sin pagos no efectivos informa autosuma en cero
      When cierra el Turno de Caja declarando un conteo físico de 100000 centavos
      Then el Turno de Caja queda cerrado de forma inmutable
      And la respuesta para el operador omite el saldo teórico
      And la respuesta para el operador omite la diferencia de arqueo
      And la autosuma de medios no efectivos del turno es cero

    Scenario: Cierre de turno vía HTMX muestra autosuma en pesos sin saldo teórico
      Given existen pagos con tarjeta en el turno
      And existen transferencias pendientes en el turno
      When cierra el Turno de Caja por HTMX declarando el conteo físico en pesos
      Then la respuesta HTMX confirma la autosuma no efectiva en pesos
      And la respuesta HTMX omite el saldo teórico del turno

  Rule: El administrador visualiza el desglose completo del Arqueo Ciego

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Admin audita medios no efectivos y cobros de cuenta corriente netos
      Given existen pagos mixtos no efectivos con cobro CC revertido en el turno
      And el operador cierra el Turno de Caja declarando un conteo físico de 105000 centavos
      And un usuario autenticado con rol "ADMIN"
      When el administrador consulta el detalle del Arqueo Ciego del turno cerrado
      Then visualiza el desglose de medios no efectivos del turno
      And visualiza el total recaudado exacto del turno
      And la vista HTML del arqueo advierte sobre transferencias pendientes

  Rule: El cierre preserva RBAC e inmutabilidad

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema

    Scenario: Operador de caja tiene denegado consultar el arqueo administrativo
      Given el operador posee un Turno de Caja abierto
      When el operador intenta consultar el detalle administrativo del Arqueo Ciego
      Then el acceso administrativo es denegado por falta de permisos

    Scenario: Segundo cierre sobre turno cerrado es rechazado por inmutabilidad
      Given un Turno de Caja cerrado tras un Arqueo Ciego con diferencia registrada
      When el operador intenta volver a cerrar el turno cerrado
      Then el segundo cierre del turno es rechazado por inmutabilidad
