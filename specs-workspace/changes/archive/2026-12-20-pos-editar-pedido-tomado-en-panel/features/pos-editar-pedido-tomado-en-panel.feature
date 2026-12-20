Feature: Edición de Pedido POS tomado en panel POS con bloqueo y precios congelados
  Como operador de caja de erp-mini
  Quiero abrir un Pedido POS tomado en el panel POS para ajustar cantidades o agregar ítems antes de cobrar
  Para resolver cambios del cliente en mostrador sin recrear el pedido ni perder precios congelados

  Rule: La edición preserva precios congelados en ítems originales, usa precio vigente en ítems nuevos y no afecta stock

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto
      And un producto activo con stock inicial de 5000 Mili-unidad
      And el precio unitario del producto es 10000 centavos
      And existe un Pedido POS pendiente en la cola de Caja
      And el Pedido POS está tomado en proceso por la terminal A

    Scenario: Editar unidades de un ítem original mantiene su precio congelado y agregar uno nuevo usa precio vigente
      Given el precio de catálogo del producto sube posteriormente a 15000 centavos
      And existe un segundo producto activo con precio vigente de 8000 centavos
      When la terminal A edita el Pedido POS ajustando el ítem original a 2000 Mili-unidad
      And la terminal A suma 1000 Mili-unidad del segundo producto al Pedido POS
      Then el total del Pedido POS queda en 28000 centavos
      And el ítem original del Pedido POS conserva 10000 centavos congelados
      And el nuevo ítem del Pedido POS registra precio unitario de 8000 centavos
      And el stock del producto permanece en 5000 Mili-unidad sin movimientos

    Scenario: Liberar un Pedido POS tras guardar cambios conserva los ítems editados en la cola pendiente
      When la terminal A edita el Pedido POS ajustando el ítem original a 3000 Mili-unidad
      And la terminal A libera voluntariamente el Pedido POS
      Then el Pedido POS vuelve a estado pendiente sin bloqueo de terminal
      And el Pedido POS conserva 3000 Mili-unidad con total de 30000 centavos

    Scenario: Cobrar un Pedido POS editado respeta precios mixtos, descuenta stock y exige idempotency_key único
      Given el precio de catálogo del producto sube posteriormente a 15000 centavos
      And existe un segundo producto activo con precio vigente de 8000 centavos
      When la terminal A edita el Pedido POS ajustando el ítem original a 2000 Mili-unidad
      And la terminal A suma 1000 Mili-unidad del segundo producto al Pedido POS
      And el operador cobra el Pedido POS en efectivo con idempotency_key único
      Then la venta queda confirmada por 28000 centavos
      And el Pedido POS pasa a estado cobrado
      And el stock del producto disminuye a 3000 Mili-unidad con última venta actualizada

  Rule: La edición de un Pedido POS exige titularidad del bloqueo y rechaza estados o datos inválidos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Rechazo de edición desde una terminal ajena al bloqueo vigente
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And existe un Pedido POS pendiente en la cola de Caja
      And el Pedido POS está tomado en proceso por la terminal A
      When la terminal B intenta editar el Pedido POS tomado por la terminal A
      Then la edición del Pedido POS es rechazada por terminal no autorizada

    Scenario: Rechazo de edición sobre un Pedido POS ya cobrado
      Given un Pedido POS ya cobrado mediante un idempotency_key determinado
      When la terminal A intenta editar el Pedido POS ya cobrado
      Then la edición del Pedido POS es rechazada por estado incompatible

    Scenario: Rechazo de edición con cantidad fraccionada no permitida
      Given un producto activo que no admite fraccionamiento
      And existe un Pedido POS pendiente en la cola de Caja
      And el Pedido POS está tomado en proceso por la terminal A
      When la terminal A intenta editar el Pedido POS con 1500 Mili-unidad del producto
      Then la edición del Pedido POS es rechazada por datos inválidos

    Scenario: Rechazo de edición al agregar un nuevo producto activo con precio cero
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And existe un Pedido POS pendiente en la cola de Caja
      And el Pedido POS está tomado en proceso por la terminal A
      And un producto activo con precio de venta cero
      When la terminal A intenta agregar el producto de precio cero al Pedido POS
      Then la edición del Pedido POS es rechazada por datos inválidos

    Scenario: La vista de Mostrador POS expone el modo de edición de pedido y omite unidades internas
      Given un usuario autenticado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      When solicita la vista de "Mostrador POS"
      Then la vista incluye controles para editar un Pedido POS tomado en panel
      And las plantillas omiten unidades internas como Mili-unidad, ctvs o Basis Points
      And los scripts propios omiten unidades internas como Mili-unidad, ctvs o Basis Points
