Feature: Alta rápida de cliente de Cuenta Corriente y resumen post-cobro en Mostrador POS
  Como operador de mostrador y caja de erp-mini
  Quiero dar de alta clientes de Cuenta Corriente desde el POS y gestionar el ticket post-cobro
  Para cobrar ventas fiadas en hora pico sin perder el carrito ni bloquear la terminal.

  Rule: El Mostrador POS permite alta rápida de clientes de Cuenta Corriente sin perder el carrito

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Mostrador POS expone el botón y diálogo modal nativo para alta rápida de cliente
      Given un usuario autenticado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      When solicita la vista de "Mostrador POS"
      Then la vista expone el acceso de alta rápida de cliente dentro del bloque de Cuenta Corriente
      And la vista incluye un diálogo modal nativo para crear cliente sin salir del POS

    Scenario: Alta rápida de cliente válido vía POST /caja/clientes devuelve 201 y queda disponible en Cuenta Corriente
      Given un usuario autenticado con rol "CAJA"
      When registra un cliente rápido con nombre "Ferretería Sur" con documento "30-71234567-9"
      Then el alta rápida responde con estado 201
      And el cliente "Ferretería Sur" queda disponible en el selector de clientes del Mostrador POS

    Scenario: Alta rápida rechaza documento duplicado con 409
      Given un usuario autenticado con rol "CAJA"
      And ya existe un cliente registrado con documento "20-33445566-7"
      When intenta registrar un cliente rápido con documento duplicado "20-33445566-7"
      Then el alta rápida es rechazada con estado 409 por documento duplicado

    Scenario: Alta rápida rechaza nombre vacío con 422
      Given un usuario autenticado con rol "CAJA"
      When intenta registrar un cliente rápido sin nombre
      Then el alta rápida es rechazada con estado 422 por datos inválidos

  Rule: El resumen post-cobro muestra el comprobante sin auto-impresión y se limpia al siguiente escaneo HID

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El comprobante post-cobro espera impresión explícita y se limpia al iniciar nueva venta
      Given un usuario autenticado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      When solicita la vista de "Mostrador POS"
      Then el flujo post-cobro evita disparar window.print automáticamente tras confirmar cobro
      And la vista vincula el resumen post-cobro con el Documento Interno imprimible de la venta
      And el resumen post-cobro se oculta automáticamente al agregar un producto al carrito
