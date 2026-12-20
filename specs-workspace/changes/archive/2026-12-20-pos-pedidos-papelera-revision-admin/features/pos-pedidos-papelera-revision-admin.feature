Feature: Papelera de Pedidos POS con revisión y disposición de ADMIN
  Como operador de caja o administrador de erp-mini
  Quiero enviar un Pedido POS descartado a una papelera de auditoría con motivo obligatorio
  Para que el administrador revise el historial, marque revisiones y restaure pedidos sin alterar stock

  Rule: El envío a papelera exige motivo válido, respeta el bloqueo por terminal y no afecta stock ni ventas

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto
      And un producto activo con stock inicial de 5000 Mili-unidad

    Scenario: Un operador envía un Pedido POS pendiente a la papelera con motivo válido
      Given existe un Pedido POS pendiente en la cola de Caja
      When el operador envía el Pedido POS a la papelera con motivo "Cliente se retiró sin retirar la mercadería"
      Then el Pedido POS queda en papelera pendiente de revisión con trazabilidad completa
      And el stock del producto permanece en 5000 Mili-unidad sin movimientos

    Scenario: Rechazo de envío a papelera cuando el motivo está vacío o es demasiado corto
      Given existe un Pedido POS pendiente en la cola de Caja
      When el operador intenta enviar el Pedido POS a la papelera con motivo "  "
      Then el envío del Pedido POS a la papelera es rechazado por motivo inválido
      And el Pedido POS permanece en estado pendiente en la cola de Caja

    Scenario: Un operador titular envía a papelera su Pedido POS en proceso
      Given existe un Pedido POS pendiente en la cola de Caja
      And el Pedido POS está tomado en proceso por la terminal A
      When la terminal A envía el Pedido POS a la papelera con motivo "Error de carga en mostrador"
      Then el Pedido POS queda en papelera pendiente de revisión sin bloqueo de terminal

    Scenario: Rechazo de envío a papelera desde una terminal ajena con bloqueo vigente
      Given existe un Pedido POS pendiente en la cola de Caja
      And el Pedido POS está tomado en proceso por la terminal A
      When la terminal B intenta enviar el Pedido POS a la papelera con motivo "Pedido abandonado"
      Then el envío del Pedido POS a la papelera es rechazado por bloqueo vigente

    Scenario: Un operador envía a papelera un Pedido POS abandonado tras diez minutos sin actividad
      Given existe un Pedido POS pendiente en la cola de Caja
      And el Pedido POS está tomado en proceso por la terminal A
      When transcurren diez minutos sin heartbeat
      And la terminal B envía el Pedido POS a la papelera con motivo "Abandono tras diez minutos sin actividad"
      Then el Pedido POS queda en papelera pendiente de revisión sin bloqueo de terminal

    Scenario: Rechazo de envío a papelera de un Pedido POS ya cobrado
      Given un Pedido POS ya cobrado mediante un idempotency_key determinado
      When el operador intenta enviar el Pedido POS a la papelera con motivo "Intento de anular cobrado"
      Then el envío del Pedido POS a la papelera es rechazado por estado incompatible

  Rule: Solo el administrador revisa, busca y restaura pedidos en la papelera con auditoría inmutable

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: El administrador marca como revisado un pedido en papelera y registra auditoría
      Given existe un Pedido POS en papelera pendiente de revisión con motivo "Seña sin confirmar"
      When el administrador marca el pedido en papelera como revisado con nota "Verificado con encargado"
      Then el registro en papelera queda en estado revisado con nota guardada
      And existe una entrada en admin_auditoria para la acción "PEDIDO_PAPELERA_REVISADO"

    Scenario: El administrador restaura un pedido en papelera a la cola pendiente con auditoría
      Given existe un Pedido POS en papelera pendiente de revisión con motivo "Cortó la luz en caja"
      When el administrador restaura el pedido en papelera con nota "Cliente regresó a pagar"
      Then el Pedido POS vuelve a estado pendiente sin bloqueo de terminal en la cola de Caja
      And el registro en papelera queda en estado restaurado conservando el motivo original
      And existe una entrada en admin_auditoria para la acción "PEDIDO_PAPELERA_RESTAURADO"

    Scenario: La búsqueda en la bandeja de papelera coincide sin distinguir mayúsculas ni acentos es-AR
      Given existe un Pedido POS en papelera pendiente de revisión con motivo "SEÑA DE ÁLVARO EN CAÑERÍA"
      When el administrador filtra la bandeja de papelera con el texto "sena de alvaro en caneria"
      Then la bandeja de papelera muestra el pedido con motivo "SEÑA DE ÁLVARO EN CAÑERÍA"

    Scenario: Un operador con rol CAJA no puede acceder ni operar sobre la bandeja de papelera de ADMIN
      Given un usuario autenticado con rol "CAJA"
      And existe un Pedido POS en papelera pendiente de revisión con motivo "Motivo interno"
      When el operador con rol "CAJA" intenta consultar la bandeja de papelera de administrador
      Then la operación administrativa es rechazada por autorización insuficiente
