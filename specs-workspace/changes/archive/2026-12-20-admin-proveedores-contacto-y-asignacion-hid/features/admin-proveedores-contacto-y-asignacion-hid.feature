Feature: Gestión de proveedores con datos de contacto y asignación rápida USB HID
  Como administrador del comercio
  Quiero registrar los datos de contacto de los proveedores y asignarles productos con lector USB HID
  Para mantener actualizada la nómina comercial y agilizar el vínculo producto-proveedor

  Rule: Alta y edición de proveedores con datos de contacto y RBAC exclusivo de administrador

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Alta de un proveedor con datos de contacto completos
      When el administrador crea el proveedor "Distribuidora Ñandú SA" con contacto completo
      Then el proveedor queda registrado con sus datos de contacto en la nómina

    Scenario: Edición de datos de contacto de un proveedor existente
      Given un proveedor existente "Distribuidora Ñandú SA" con CUIT "30-71234567-8"
      When el administrador edita sus datos de contacto del proveedor existente
      Then los datos de contacto actualizados persisten sin alterar el CUIT

    Scenario: Rechazo de CUIT duplicado en alta de proveedor
      Given un proveedor existente "Mayorista Norte" con CUIT "30-70001122-3"
      When el administrador intenta crear otro proveedor con CUIT "30-70001122-3"
      Then la operación de proveedor es rechazada por CUIT duplicado

    Scenario: Rechazo de email inválido en alta de proveedor
      When el administrador intenta crear un proveedor con email inválido "correo-sin-arroba"
      Then la operación de proveedor es rechazada por formato de email inválido

    Scenario: Búsqueda case-insensitive de proveedores con caracteres no-ASCII es-AR
      Given un proveedor existente "ÑANDÚ ÁLAMO S.R.L." con CUIT "30-72223334-5"
      When el administrador busca proveedores por el término "ñandú"
      Then la búsqueda devuelve el proveedor "ÑANDÚ ÁLAMO S.R.L."

    Scenario: Operador de caja no puede gestionar proveedores ni asignar productos
      Given un proveedor activo registrado en el comercio
      And un operador de caja autenticado en el sistema
      When el operador de caja intenta crear un proveedor
      Then la solicitud de proveedor es rechazada por falta de permisos
      But el operador de caja tampoco puede editar proveedores ni asignar códigos

  Rule: Asignación rápida N:M de productos a proveedor mediante escaneo en cadena USB HID

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"
      And un proveedor activo registrado en el comercio

    Scenario: Asignación en cadena de múltiples productos activos
      Given un producto activo "Cable 2.5mm" con código SKU "CAB-25"
      And un producto activo "Tornillo 8mm" con código EAN-13 "7790000000111"
      When el administrador escanea en cadena los códigos del lote para el proveedor seleccionado
      Then ambos productos quedan asignados al proveedor sin duplicados

    Scenario: Desvinculación de un producto previamente asignado al proveedor
      Given un producto activo "Cable 2.5mm" asignado al proveedor seleccionado
      When el administrador desvincula el producto "Cable 2.5mm" del proveedor
      Then el producto deja de figurar asignado al proveedor

    Scenario: Re-escaneo idempotente de un código ya asignado al proveedor
      Given un producto activo "Tornillo 8mm" con código EAN-13 "7790000000111" ya asignado al proveedor
      When el administrador escanea nuevamente el código "7790000000111" para el proveedor seleccionado
      Then la respuesta informa que el producto ya estaba asignado sin duplicar el vínculo

    Scenario: Rechazo de código inexistente o producto inactivo al escanear
      Given un producto inactivo "Adhesivo Viejo" con código SKU "OLD-99"
      When el administrador escanea el código inexistente "INEXISTENTE-404" para el proveedor seleccionado
      Then la asignación es rechazada por código no disponible

    Scenario: Un mismo producto puede asignarse a múltiples proveedores en relación N:M
      Given un segundo proveedor activo "Distribuidora Sur"
      And un producto activo "Tornillo 8mm" con código EAN-13 "7790000000111"
      When el administrador escanea el código "7790000000111" para ambos proveedores
      Then el producto queda vinculado simultáneamente a los dos proveedores
