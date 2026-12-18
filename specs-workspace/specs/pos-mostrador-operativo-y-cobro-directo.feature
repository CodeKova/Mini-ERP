Feature: Mostrador POS operativo, carrito editable en vivo y cobro directo
  Como operador de mostrador y caja de erp-mini
  Quiero escanear, editar cantidades, elegir medios de pago con costos y cobrar directo desde Mostrador POS
  Para atender en hora pico sin cambiar de módulo ni permitir ventas en cero pesos.

  Rule: El Mostrador POS expone buscador HID, carrito editable y cobro directo

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Mostrador POS con turno abierto expone carrito editable, radios de pago y cobro F4
      Given un usuario autenticado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      When solicita la vista de "Mostrador POS"
      Then la respuesta HTML incluye el App Shell Blueprint de caja con navegación por atajos
      And la vista expone la tabla de carrito editable con precio unitario de solo lectura
      And la vista expone los medios de pago activos como opciones radio visibles con su costo
      And la acción de confirmar cobro F4 permanece habilitada
      And la acción de Enviar a Cola F6 permanece como alternativa secundaria

    Scenario: Mostrador POS omite unidades internas en plantilla y scripts
      Given un usuario autenticado con rol "CAJA"
      When solicita la vista de "Mostrador POS"
      Then las plantillas omiten unidades internas como Mili-unidad, ctvs o Basis Points
      And los scripts propios omiten unidades internas como Mili-unidad, ctvs o Basis Points

    Scenario: Mostrador POS incluye modales dialog nativos para turno y movimientos
      Given un usuario autenticado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      When solicita la vista de "Mostrador POS"
      Then la vista incluye diálogos modales nativos de turno y movimientos dentro del POS

    Scenario: Mostrador POS sin turno abierto deshabilita cobro directo y mantiene acceso F8
      Given un usuario autenticado con rol "CAJA"
      And no tiene un Turno de Caja abierto
      When solicita la vista de "Mostrador POS"
      Then la acción de confirmar cobro permanece deshabilitada con acceso directo a abrir Turno de Caja
      And mantiene habilitado el buscador rápido
      And mantiene habilitado el despacho de Pedido POS hacia la cola

  Rule: Bloqueo estricto de productos y carritos con importe cero en UI y backend

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El backend rechaza con 422 una venta directa que incluya un producto con precio cero
      Given un usuario autenticado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      And un producto activo con precio de venta cero
      When intenta confirmar una venta directa por POST /caja/ventas con ese producto
      Then el sistema rechaza la venta con estado 422 sin alterar stock ni caja

    Scenario: El backend rechaza con 422 una venta directa cuyo total neto resulta cero o menor
      Given un usuario autenticado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      And un producto activo con precio de venta de "5000" centavos
      When intenta confirmar una venta directa con descuento total del 100 por ciento
      Then el sistema rechaza la venta con estado 422 sin alterar stock ni caja

  Rule: Cobro directo desde Mostrador POS actualiza stock, turno y costos sin punto flotante

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Cobro directo en efectivo registra la venta y descuenta stock atómicamente
      Given un usuario autenticado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      And un producto activo con precio de venta de "10000" centavos
      And el producto cuenta con 5000 Mili-unidad en stock
      When confirma una venta directa de 2000 Mili-unidad con idempotency_key único en efectivo
      Then la venta queda confirmada por el total exacto de 20000 centavos
      And el stock del producto disminuye a 3000 Mili-unidad con última venta actualizada
      And se emite un Documento Interno de venta con snapshot del comercio
