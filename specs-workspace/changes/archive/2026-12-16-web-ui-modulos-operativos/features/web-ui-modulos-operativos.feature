Feature: Rediseño operativo de la Web UI sobre el Design System

  Rule: Las vistas operativas aplican tablas compactas y formato monetario argentino sin perder precisión entera

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Las tablas de Compras muestran densidad compacta, importes en pesos argentinos y badges semánticos
      Given un usuario autenticado con rol "admin"
      And una factura de compra registrada por un total de 125050 centavos
      When solicita la vista de "Compras y Precios"
      Then la tabla de facturas aplica densidad compacta sobre el App Shell
      And muestra los importes formateados en pesos argentinos
      And exhibe un badge semántico acorde al estado de la factura

    Scenario: Los formularios operativos convierten importes decimales en pesos con aritmética entera
      Given un usuario autenticado con rol "cajero"
      When solicita abrir un Turno de Caja desde la Web UI ingresando "1500,50" pesos
      Then el turno se registra con un fondo inicial exacto de 150050 centavos

    Scenario: Una entrada decimal ambigua o inválida en formularios operativos es rechazada sin persistir cambios
      Given un usuario autenticado con rol "cajero"
      When solicita abrir un Turno de Caja desde la Web UI ingresando "1.500,50" pesos
      Then la solicitud es rechazada por formato numérico ambiguo sin abrir ningún turno

  Rule: El Mostrador POS y el Panel de Caja organizan su jerarquía visual según el flujo operativo

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El Mostrador POS presenta diseño dividido en dos columnas
      Given un usuario autenticado con rol "vendedor"
      When solicita la vista de "Mostrador POS"
      Then la vista organiza el buscador en la columna principal del diseño dividido
      And ubica el resumen del Pedido POS en la columna secundaria

    Scenario: El Panel de Caja oculta movimientos y Arqueo Ciego cuando no existe un Turno de Caja abierto
      Given un usuario autenticado con rol "cajero"
      And no tiene un Turno de Caja abierto
      When solicita la vista de "Panel de Caja"
      Then el panel presenta únicamente la acción de apertura de Turno de Caja
      And omite el formulario de Arqueo Ciego

    Scenario: El Panel de Caja muestra resumen completo cuando existe un Turno de Caja abierto
      Given un usuario autenticado con rol "cajero"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      When solicita la vista de "Panel de Caja"
      Then el panel muestra las tarjetas resumen del turno en pesos argentinos
      And habilita los movimientos de caja
      And habilita la cola de Pedidos POS
      And habilita el formulario de Arqueo Ciego

  Rule: El mapa de atajos keyboard-first opera de forma uniforme sin colisionar con el lector USB HID

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Los módulos operativos exponen la leyenda unificada de teclas de función compatibles con el lector USB HID
      Given un usuario autenticado con rol "admin"
      When solicita la vista de "Compras y Precios"
      Then la vista expone el controlador unificado de atajos con teclas de función
      And incluye la leyenda visible de atajos sin letras simples que colisionen con el lector HID

  Rule: El módulo de Devoluciones y Cambios ofrece un formulario operativo completo conectado al backend

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La pantalla de Devoluciones permite operar todas las modalidades con confirmación accesible
      Given un usuario autenticado con rol "cajero"
      When solicita la vista de "Devoluciones y Cambios"
      Then la vista renderiza el formulario interactivo para efectivo en caja
      And permite seleccionar reducción de Boleta de Cuenta Corriente
      And permite seleccionar cambio por otro artículo
      And incluye el diálogo modal de confirmación accesible antes de registrar la Devolución

  Rule: Las operaciones críticas y masivas requieren confirmación accesible y protegen contra doble envío

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Las pantallas de impacto masivo exigen confirmación modal y bloqueo de doble envío
      Given un usuario autenticado con rol "admin"
      When solicita la vista de "<modulo>"
      Then la pantalla exige confirmación en diálogo modal accesible antes de ejecutar la operación masiva
      And deshabilita el botón de envío mientras la solicitud está en curso

      Examples:
        | modulo            |
        | Remarcador Masivo |
        | Puente CSV        |
