Feature: Módulos operativos CAJA con diseño Mini-ERP Ledger y RBAC estricto

  Rule: Todas las vistas del rol CAJA extienden el shell Ledger offline-first con datos reales

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "CAJA"

    Scenario Outline: Las pantallas operativas de CAJA usan el layout Ledger sin CDNs ni enlaces administrativos
      When el operador solicita la pantalla operativa "<ruta>"
      Then el layout incluye los tokens Ledger compilados
      And la barra superior muestra el estado real del Turno de Caja
      And la barra superior expone el selector dual de tema Ledger
      And el App Shell de caja expone exclusivamente módulos operativos
      And la navegación del App Shell oculta enlaces administrativos
      And la pantalla operativa omite referencias a CDNs externos
      And la pantalla operativa omite costos comerciales
      And la pantalla operativa omite márgenes de ganancia

      Examples:
        | ruta                     |
        | /caja/panel              |
        | /caja/arqueo             |
        | /pos/panel               |
        | /caja/clientes           |
        | /caja/cuentas-corrientes |
        | /caja/devoluciones       |

  Rule: El Arqueo Ciego de CAJA oculta estrictamente saldo teórico y diferencia

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "CAJA"

    Scenario: El Arqueo Ciego muestra conteo físico sin revelar saldo teórico ni diferencia
      Given un Turno de Caja abierto con operaciones registradas
      And el turno posee ventas en medios no efectivos
      When el operador solicita la pantalla operativa "/caja/arqueo"
      Then la vista de Arqueo Ciego muestra el formulario de conteo físico en formato monetario argentino
      And la vista de Arqueo Ciego oculta el saldo teórico del turno
      And la vista de Arqueo Ciego oculta la diferencia del turno
      And la pantalla operativa omite costos comerciales
      And la pantalla operativa omite márgenes de ganancia

    Scenario: Un operador CAJA recibe acceso denegado al detalle administrativo de arqueo
      Given un Turno de Caja cerrado registrado en el sistema
      When el operador solicita el detalle administrativo del arqueo
      Then la respuesta de acceso es denegada por RBAC

  Rule: La pantalla de Devoluciones permite buscar tickets por HTMX con soporte Unicode es-AR

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "CAJA"

    Scenario: La búsqueda HTMX de tickets encuentra ventas de clientes es-AR sin exponer datos sensibles
      Given una venta registrada para el cliente "Peña Ñandú Ávila"
      When el operador busca tickets en devoluciones con el término "peña ñandú ávila"
      Then la respuesta HTMX incluye el ticket del cliente "Peña Ñandú Ávila"
      And la respuesta HTMX omite costos comerciales
      And la respuesta HTMX omite márgenes de ganancia

    Scenario: La búsqueda HTMX de tickets sin coincidencias informa resultado vacío de forma segura
      When el operador busca tickets en devoluciones con el término "ZZZ_INEXISTENTE_999"
      Then la respuesta HTMX indica que no se encontraron tickets coincidentes
      And la respuesta HTMX omite costos comerciales
      And la respuesta HTMX omite márgenes de ganancia

  Rule: Los paneles de Mostrador POS, Clientes y Cuentas Corrientes preservan atajos y formato argentino

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "CAJA"

    Scenario: Mostrador POS preserva atajos de teclado, captura USB HID y accesibilidad
      When el operador solicita la pantalla operativa "/pos/panel"
      Then el Mostrador POS preserva el control de búsqueda USB HID
      And el Mostrador POS preserva los atajos operativos de teclado
      And las tablas operativas exponen encabezados semánticos
      And las tablas operativas usan regiones desplazables accesibles

    Scenario: Cuentas Corrientes muestra saldos reales en pesos argentinos
      Given un cliente registrado con límite de crédito asignado
      And el cliente posee deuda abierta en Cuenta Corriente
      When el operador solicita la pantalla operativa "/caja/cuentas-corrientes"
      Then la pantalla muestra los importes monetarios del cliente formateados en pesos argentinos
      And la pantalla operativa omite costos comerciales
      And la pantalla operativa omite márgenes de ganancia
