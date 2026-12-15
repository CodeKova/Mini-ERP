Feature: Carga de facturas de compra, formación de precios en cascada y anulación integral
  Como administrador de erp-mini
  Quiero cargar facturas de compra con fórmula en cascada, Ganancia Objetivo y trazabilidad de costos
  Para proteger el margen comercial y mantener el inventario y los precios consistentes

  Rule: La fórmula en cascada calcula precios con redondeo Half-Up y prioriza la Ganancia Objetivo

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Cálculo en cascada multiplicativa con redondeo Half-Up a la centena
      Given un producto en catálogo con costo neto previo de 8000 centavos
      When se calcula cascada para costo 10000 centavos, flete 0, ganancia 2500 e IVA 1000 Basis Points
      Then el precio de venta calculado resulta 13800 centavos por redondeo Half-Up

    Scenario: Ganancia Objetivo del producto prevalece sobre la ganancia del encabezado de factura
      Given un producto en catálogo con Ganancia Objetivo de 4000 Basis Points
      When el administrador confirma una compra con encabezado 2000 Basis Points sobre costo 10000 centavos
      Then el precio del producto sube a 14000 centavos con indicador de Ganancia Objetivo

    Scenario: Override manual de ganancia en un ítem aplica solo a la factura sin modificar la Ganancia Objetivo
      Given un producto en catálogo con Ganancia Objetivo de 4000 Basis Points
      When el administrador confirma una compra con override manual 2500 Basis Points sobre costo 10000 centavos
      Then el precio de venta del producto se actualiza a 12500 centavos
      And la Ganancia Objetivo del producto permanece en 4000 Basis Points

  Rule: La carga de facturas de compra es atómica, idempotente y separa percepciones del costo unitario

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Confirmación de factura de compra actualiza stock por bultos, costos y precios con percepciones separadas
      Given un proveedor activo registrado en el comercio
      And un producto con stock inicial de 1000 Mili-unidad
      And una Ganancia Objetivo configurada en 3000 Basis Points
      When confirma factura "A" "0001-00000123" (2 bultos de 5, costo 10000, flete 1000, IVA 2100 bp, percep 5000)
      Then el stock del producto aumenta a 11000 Mili-unidad con última compra actualizada
      And el precio de venta del producto se actualiza a 17300 centavos
      And la factura queda con total 126000 centavos sin flete
      And el saldo pendiente de la factura queda en 126000 centavos

    Scenario: Reintento idempotente de carga de factura devuelve la factura original sin duplicar stock
      Given una factura de compra ya confirmada mediante un idempotency_key determinado
      When se reintenta confirmar la misma factura de compra con idéntico idempotency_key
      Then el sistema devuelve la factura original sin duplicar el comprobante ni sumar stock

    Scenario: Reutilizar el mismo idempotency_key con distinta factura de compra genera conflicto
      Given una factura de compra ya confirmada mediante un idempotency_key determinado
      When el administrador intenta confirmar otra factura de compra reutilizando el mismo idempotency_key
      Then la carga de factura es rechazada por conflicto de idempotencia

    Scenario: Rechazo de factura de compra duplicada para el mismo proveedor, tipo y número de comprobante
      Given una factura de compra activa tipo "A" número "0001-00000456" para un proveedor
      When intenta cargar otra factura "A" "0001-00000456" del mismo proveedor con nuevo idempotency_key
      Then la carga de factura es rechazada por comprobante duplicado para el proveedor

  Rule: La anulación integral de facturas restaura stock y precios previos y se bloquea ante ventas o pagos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Anulación integral sin ventas posteriores ni pagos revierte stock y restaura costo y precio previos
      Given un producto con costo previo 8000 centavos, precio previo 11000 centavos, stock 2000 Mili-unidad
      And una factura confirmada que elevó stock a 7000 Mili-unidad, costo 10000, precio 14000 centavos
      When el administrador anula integralmente la factura de compra sin ventas posteriores ni pagos imputados
      Then la factura pasa a estado anulada con saldo pendiente cero
      And el stock del producto regresa a 2000 Mili-unidad con asiento compensatorio
      And el costo neto del producto se restaura a 8000 centavos
      And el precio de venta del producto se restaura a 11000 centavos

    Scenario: Rechazo de recarga del mismo número de comprobante tras anular la factura original
      Given una factura de compra tipo "B" número "0002-00000789" ya anulada para un proveedor
      When el administrador intenta cargar nuevamente la factura tipo "B" número "0002-00000789" para ese proveedor
      Then la carga de factura es rechazada por comprobante duplicado para el proveedor

    Scenario Outline: Bloqueo de anulación de factura de compra ante condiciones impedientes
      Given una factura de compra activa para la cual "<condicion_impediente>"
      When el administrador intenta anular la factura de compra
      Then la anulación de la factura es rechazada manteniendo el stock intacto

      Examples:
        | condicion_impediente                          |
        | existe una venta posterior de uno de sus ítems  |
        | existe un pago parcial imputado a la factura    |
