Feature: Flujo de Pedidos POS a Caja con bloqueo por terminal y heartbeat
  Como vendedor de mostrador u operador de caja de erp-mini
  Quiero crear Pedidos POS y gestionarlos en Caja con bloqueo exclusivo, heartbeat y liberación tras diez minutos
  Para atender en paralelo sobre LAN sin duplicar cobros ni dejar pedidos trabados

  Rule: El Mostrador POS crea Pedidos POS congelando precios sin reservar stock y respetando topes del vendedor

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "VENDEDOR"

    Scenario: Creación de Pedido POS congela el precio unitario sin descontar stock
      Given un producto activo con stock inicial de 5000 Mili-unidad
      And el precio unitario del producto es 10000 centavos
      When el vendedor crea un Pedido POS por 2000 Mili-unidad del producto
      Then el Pedido POS queda en estado pendiente con precio unitario congelado de 10000 centavos
      And el stock del producto permanece en 5000 Mili-unidad sin movimientos

    Scenario: Rechazo de Pedido POS cuando el vendedor supera su tope de descuento
      Given un producto activo con stock inicial de 5000 Mili-unidad
      When el vendedor intenta crear un Pedido POS aplicando un descuento superior a su tope
      Then la creación del Pedido POS es rechazada por superar el tope de descuento del rol

    Scenario: Rechazo de cantidad fraccionada en Pedido POS para un producto que no admite fracción
      Given un producto activo que no admite fraccionamiento
      When el vendedor intenta crear un Pedido POS por 1500 Mili-unidad del producto
      Then la creación del Pedido POS es rechazada por cantidad fraccionada no permitida

  Rule: La toma en Caja, el heartbeat y la liberación tras diez minutos garantizan exclusividad atómica

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And existe un Pedido POS pendiente en la cola de Caja

    Scenario: Toma atómica de Pedido POS pendiente bloquea el pedido para una sola terminal
      When dos terminales de Caja intentan tomar simultáneamente el mismo Pedido POS
      Then solo una terminal obtiene el bloqueo del Pedido POS en estado en proceso
      And la otra terminal recibe un rechazo por pedido ya tomado

    Scenario: El heartbeat de la terminal dueña renueva el bloqueo e impide que otra terminal lo retome
      Given el Pedido POS está tomado en proceso por la terminal A
      When la terminal A envía un heartbeat válido antes de cumplirse diez minutos
      And otra terminal intenta retomar el Pedido POS antes de diez minutos sin actividad
      Then el intento de retoma es rechazado por bloqueo vigente

    Scenario: La terminal dueña puede liberar voluntariamente un Pedido POS en proceso
      Given el Pedido POS está tomado en proceso por la terminal A
      When la terminal A libera voluntariamente el Pedido POS
      Then el Pedido POS vuelve a estado pendiente sin bloqueo de terminal

    Scenario: Cualquier Caja puede liberar y retomar un Pedido POS tras diez minutos sin actividad
      Given el Pedido POS está tomado en proceso por la terminal A
      When transcurren diez minutos sin heartbeat
      And la terminal B ejecuta retomar el Pedido POS vencido
      Then el Pedido POS continúa en proceso ahora bloqueado para la terminal B

    Scenario: Rechazo de heartbeat y liberación voluntaria desde una terminal ajena al bloqueo
      Given el Pedido POS está tomado en proceso por la terminal A
      When la terminal B intenta enviar heartbeat sobre el Pedido POS
      And la terminal B intenta liberar voluntariamente el Pedido POS
      Then la operación sobre el bloqueo ajeno es rechazada por conflicto de terminal

  Rule: El cobro de un Pedido POS es atómico, respeta precios congelados e impide cobros duplicados

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un operador de caja autenticado en el sistema
      And el operador posee un Turno de Caja abierto

    Scenario: Cobro de Pedido POS respeta el precio congelado, descuenta stock y emite Documento Interno
      Given un Pedido POS tomado por 2000 Mili-unidad a precio congelado de 10000 centavos con stock inicial de 5000
      And el precio de catálogo del producto sube posteriormente a 15000 centavos
      When el operador cobra el Pedido POS en efectivo con idempotency_key único
      Then la venta queda confirmada por 20000 centavos
      And el Pedido POS pasa a estado cobrado
      And el stock del producto disminuye a 3000 Mili-unidad con última venta actualizada
      And se emite un Documento Interno de venta con snapshot del comercio

    Scenario: Reintento idempotente de cobro sobre Pedido POS devuelve la venta original
      Given un Pedido POS ya cobrado mediante un idempotency_key determinado
      When se reintenta cobrar el mismo Pedido POS con idéntico idempotency_key
      Then el sistema devuelve la venta original sin duplicar cobros ni stock

    Scenario: Segundo cobro sobre Pedido POS ya cobrado con distinto idempotency_key es rechazado
      Given un Pedido POS ya cobrado mediante un idempotency_key determinado
      When otra terminal intenta cobrar el mismo Pedido POS con un idempotency_key diferente
      Then el segundo cobro del Pedido POS es rechazado por conflicto

    Scenario: Cobro de Pedido POS con descuento adicional en Caja exige PIN de supervisor válido
      Given un Pedido POS tomado en proceso por 10000 centavos base
      And un usuario supervisor con PIN configurado
      When el operador cobra el Pedido POS aplicando un descuento adicional de 1500 Basis Points con PIN correcto
      Then la venta del Pedido POS queda confirmada con el descuento autorizado registrado

  Rule: La cancelación de Pedidos POS respeta roles y titularidad del bloqueo

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Un vendedor puede cancelar su propio Pedido POS mientras permanece pendiente
      Given un usuario autenticado con rol "VENDEDOR"
      And un Pedido POS pendiente creado por ese vendedor
      When el vendedor cancela su Pedido POS pendiente
      Then el Pedido POS pasa a estado cancelado sin afectar stock

    Scenario Outline: Rechazo de cancelación de Pedido POS según estado del pedido y titularidad del bloqueo
      Given un Pedido POS en estado "<estado_pedido>"
      When un "<actor>" intenta cancelar ese Pedido POS
      Then la cancelación del Pedido POS es rechazada

      Examples:
        | estado_pedido               | actor                  |
        | tomado en proceso por caja  | vendedor dueño         |
        | tomado en proceso vigente   | otra terminal de caja  |
        | ya cobrado                  | operador de caja       |

    Scenario: Un operador de caja cancela un Pedido POS abandonado tras diez minutos sin actividad
      Given un operador de caja autenticado en el sistema
      And un Pedido POS tomado en proceso por otra terminal con diez minutos sin actividad
      When el operador de caja cancela el Pedido POS abandonado
      Then el Pedido POS pasa a estado cancelado sin bloqueo activo
