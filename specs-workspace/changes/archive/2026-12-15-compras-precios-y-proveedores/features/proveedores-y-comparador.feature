Feature: Proveedores, pagos con impacto explícito en Caja y comparador por Costo Aterrizado
  Como administrador de erp-mini
  Quiero gestionar proveedores, registrar pagos idempotentes y comparar costos aterrizados reales
  Para controlar la deuda comercial y elegir al proveedor más conveniente incluyendo el flete

  Rule: El acceso a compras, precios y proveedores es exclusivo del rol administrador

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Rechazo de acceso a compras y proveedores para roles no administradores
      Given un usuario autenticado con rol "<rol>"
      When intenta operar en el área administrativa de compras
      Then el acceso al módulo de compras es denegado

      Examples:
        | rol      |
        | CAJA     |
        | VENDEDOR |

  Rule: Los pagos a proveedores son idempotentes y su impacto en Caja es explícito

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Registro de pago parcial a proveedor sin descontar de Caja reduce el saldo pendiente
      Given una factura de compra activa con saldo pendiente de 100000 centavos
      When el administrador registra un pago de 40000 centavos por transferencia sin descontar de Caja
      Then el saldo pendiente de la factura disminuye a 60000 centavos sin generar movimientos de caja

    Scenario: Registro de pago en efectivo a proveedor descontando de un Turno de Caja abierto genera retiro atómico
      Given el operador posee un Turno de Caja abierto
      And una factura de compra activa con saldo pendiente de 100000 centavos
      When el administrador registra un pago en efectivo de 35000 centavos descontando del Turno de Caja
      Then el saldo pendiente de la factura disminuye a 65000 centavos
      And queda asentado un retiro de efectivo por 35000 centavos en el Turno de Caja

    Scenario: Rechazo de pago a proveedor que supera el saldo pendiente de la factura
      Given una factura de compra activa con saldo pendiente de 50000 centavos
      When el administrador intenta registrar un pago de 60000 centavos sobre esa factura
      Then el pago al proveedor es rechazado por superar el saldo pendiente

    Scenario: Rechazo de pago en efectivo descontando de Caja cuando no existe Turno de Caja abierto
      Given una factura de compra activa con saldo pendiente de 50000 centavos
      And el administrador no posee un Turno de Caja abierto
      When el administrador intenta registrar un pago en efectivo descontando del Turno de Caja
      Then el pago al proveedor es rechazado por ausencia de turno abierto

    Scenario: Reintento idempotente de pago a proveedor devuelve el pago original sin duplicar descuento de saldo
      Given un pago a proveedor de 40000 centavos ya confirmado con un idempotency_key determinado
      When el administrador reintenta el mismo pago a proveedor con idéntico idempotency_key
      Then el sistema devuelve el pago original sin volver a descontar el saldo pendiente

  Rule: El comparador de proveedores ordena por Costo Aterrizado real incluyendo flete e IVA

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Comparador de proveedores prioriza el menor Costo Aterrizado incluyendo flete sobre el menor costo neto
      Given compra al proveedor Alfa: costo neto 10000, flete 1500 Basis Points, IVA 2100 Basis Points
      And compra al proveedor Beta: costo neto 10500, flete 0 Basis Points, IVA 2100 Basis Points
      When el administrador consulta el comparador de proveedores del producto
      Then el comparador prioriza a Beta con Costo Aterrizado 12705 sobre Alfa con 13915 centavos
