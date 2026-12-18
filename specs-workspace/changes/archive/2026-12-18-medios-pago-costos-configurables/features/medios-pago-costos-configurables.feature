Feature: Catálogo configurable de medios de pago, costos en backend y panel Admin
  Como administrador y operador de caja de erp-mini
  Quiero configurar medios de pago con recargos o descuentos porcentuales y costos fijos en pesos
  Para calcular totales exactos en el backend sin punto flotante y auditar el desglose en cada venta

  Rule: La migración 0012 crea el catálogo de medios de pago con seed inicial sin alterar ventas históricas

    Scenario: Migración 0012 inicializa medios de pago por defecto y preserva ventas previas
      Given una base de datos iniciada hasta la migración previa a 0012 con una venta histórica confirmada
      When se aplica la migración 0012 del catálogo de pagos
      Then existen los medios de pago semilla activos con sus configuraciones iniciales
      And la venta histórica conserva intacto su total original con recargo cero

  Rule: El administrador gestiona medios de pago y costos en tiempo real bajo control RBAC

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Administrador visualiza y actualiza un medio de pago con recargo porcentual y costo fijo vía HTMX
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "Medios de Pago"
      And actualiza por HTMX el medio "TRANSFERENCIA_QR" con recargo "2,50" % más costo fijo "150,00" $
      Then la respuesta HTMX devuelve el fragmento actualizado de la fila sin JSON crudo
      And el medio "TRANSFERENCIA_QR" persiste con 250 Basis Points más 15000 centavos fijos

    Scenario: Administrador crea un nuevo medio de pago con advertencia legal en 1 cuota
      Given un usuario autenticado con rol "ADMIN"
      When crea el medio de pago "CREDITO_PROMO" tipo "TARJETA" en 1 cuota con recargo "5,00" %
      Then el medio "CREDITO_PROMO" queda registrado activo en el catálogo
      And la vista advierte el cumplimiento legal para tarjeta en 1 cuota con recargo distinto de cero

    Scenario: Operador de caja tiene denegado modificar el catálogo de medios de pago
      Given un usuario autenticado con rol "CAJA"
      When intenta modificar un medio de pago en el panel administrativo
      Then el acceso administrativo es denegado por falta de permisos

    Scenario: El sistema impide desactivar el último medio de pago efectivo activo
      Given un usuario autenticado con rol "ADMIN"
      When intenta desactivar el único medio de pago de tipo "EFECTIVO" activo
      Then la operación sobre medios de pago es rechazada manteniendo al menos un efectivo activo

  Rule: El backend calcula recargos, descuentos y costos fijos con aritmética exacta Half-Up

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Venta con medio de pago con recargo porcentual y costo fijo aplica Half-Up
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And el precio unitario del producto es 10000 centavos
      And un medio activo "TARJETA_3C" tipo "TARJETA" con 1255 Basis Points más 250 centavos fijos en 3 cuotas
      When confirma una venta de 1000 Mili-unidad usando el medio configurado "TARJETA_3C"
      Then la venta registra subtotal neto 10000 centavos, recargo 1505 centavos, total 11505 centavos
      And el pago persiste medio_pago_id, recargo_bp 1255, costo_fijo_centavos 250, recargo_centavos 1505

    Scenario: Venta con medio de pago con descuento porcentual negativo aplica Half-Up exacto
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And el precio unitario del producto es 10010 centavos
      And un medio activo "EFECTIVO_DESC" tipo "EFECTIVO" con -500 Basis Points más 0 centavos fijos
      When confirma una venta de 1000 Mili-unidad usando el medio configurado "EFECTIVO_DESC"
      Then la venta registra subtotal neto 10010 centavos, recargo -501 centavos, total 9509 centavos

    Scenario: Venta con pagos combinados suma los costos independientes de cada medio
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And el precio unitario del producto es 20000 centavos
      And un medio activo "EFECTIVO" tipo "EFECTIVO" con 0 Basis Points más 0 centavos fijos
      And un medio activo "QR_COSTO" tipo "TRANSFERENCIA" con 200 Basis Points más 100 centavos fijos
      And una cuenta de transferencia activa en el comercio
      When confirma una venta combinada de 10000 centavos en "EFECTIVO" más 10000 centavos en "QR_COSTO"
      Then la venta registra subtotal neto 20000 centavos, recargo 300 centavos, total 20300 centavos

    Scenario Outline: Rechazo de venta cuando el medio configurado está inactivo o faltan requisitos
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And el precio unitario del producto es 10000 centavos
      When intenta confirmar una venta usando un medio de pago configurado con "<condicion_invalida>"
      Then la venta es rechazada sin alterar stock ni caja

      Examples:
        | condicion_invalida               |
        | medio inactivo                   |
        | requiere cliente sin cliente_id  |
        | requiere cuenta sin destino      |
