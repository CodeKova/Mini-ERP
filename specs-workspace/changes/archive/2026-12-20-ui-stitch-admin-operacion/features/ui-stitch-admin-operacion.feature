Feature: Módulos administrativos operativos con diseño Mini-ERP Ledger y gestión de inventario auditada

  Rule: Las cinco pantallas operativas ADMIN extienden el shell Ledger offline-first con RBAC estricto

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario Outline: Las vistas operativas administrativas usan el layout Ledger sin CDNs externos
      When el administrador solicita la pantalla administrativa "<ruta>"
      Then el layout incluye los tokens Ledger compilados
      And la barra superior muestra el estado real del Turno de Caja
      And la barra superior expone el selector dual de tema Ledger
      And la barra lateral administrativa enlaza al módulo de inventario
      And la pantalla operativa omite referencias a CDNs externos
      And las tablas operativas exponen encabezados semánticos
      And las tablas operativas usan regiones desplazables accesibles

      Examples:
        | ruta               |
        | /admin/panel       |
        | /admin/alertas     |
        | /admin/inventario  |
        | /admin/compras     |
        | /admin/proveedores |

    Scenario Outline: Un usuario CAJA recibe acceso denegado en las rutas administrativas operativas
      Given un usuario autenticado con rol "CAJA"
      When el usuario de caja intenta abrir la ruta administrativa "<ruta>"
      Then la respuesta de acceso es denegada por RBAC

      Examples:
        | ruta               |
        | /admin/panel       |
        | /admin/alertas     |
        | /admin/inventario  |
        | /admin/compras     |
        | /admin/proveedores |

  Rule: La consola de Alertas soporta filtros HTMX por categoría y preserva la evaluación de estados

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: El filtro HTMX de alertas separa stock crítico y desvío de Ganancia Objetivo
      When el administrador filtra alertas administrativas por tipo "stock" con cabecera HTMX
      Then el fragmento HTMX de alertas muestra la sección de stock sin recargar el documento completo
      And la pantalla operativa omite referencias a CDNs externos

  Rule: Inventario y Stock expone lectura real en mili-unidades, búsqueda es-AR y ajustes manuales auditados

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: La búsqueda HTMX en inventario encuentra productos con caracteres es-AR
      Given un producto en inventario llamado "Caño Ñandú Eléctrico Ávila" con 5000 mili-unidades
      When el administrador filtra inventario por texto "caño ñandú eléctrico ávila" con cabecera HTMX
      Then el fragmento HTMX de inventario lista el producto "Caño Ñandú Eléctrico Ávila"

    Scenario: El ajuste manual de inventario actualiza stock, registra movimiento y deja auditoría inmutable
      Given un producto en inventario llamado "Tornillo Acero Inox" con 10000 mili-unidades
      When el administrador aplica un ajuste manual de -2000 mili-unidades con motivo "Conteo físico por merma"
      Then el stock del producto "Tornillo Acero Inox" queda en 8000 mili-unidades
      And existe un registro de movimiento manual en stock_movimientos por -2000 mili-unidades
      And existe una entrada de auditoría administrativa para el ajuste manual de inventario

    Scenario: El ajuste manual rechaza un delta igual a cero
      Given un producto en inventario llamado "Llave Combinada 10mm" con 4000 mili-unidades
      When el administrador intenta aplicar un ajuste manual de 0 mili-unidades con motivo "Ajuste inválido"
      Then el ajuste manual es rechazado por validación de negocio

    Scenario: El ajuste manual rechaza un motivo insuficiente
      Given un producto en inventario llamado "Llave Combinada 10mm" con 4000 mili-unidades
      When el administrador intenta aplicar un ajuste manual de 1000 mili-unidades con motivo "ok"
      Then el ajuste manual es rechazado por validación de negocio

    Scenario: Un usuario CAJA no puede ejecutar ajustes manuales de inventario
      Given un producto en inventario llamado "Llave Combinada 10mm" con 4000 mili-unidades
      And un usuario autenticado con rol "CAJA"
      When el usuario de caja intenta ajustar manualmente el stock del producto "Llave Combinada 10mm"
      Then la respuesta de acceso es denegada por RBAC

  Rule: Compras y Proveedores preservan los contratos operativos existentes bajo el layout Ledger

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Compras preserva la grilla dinámica de facturas y sus atajos
      When el administrador consulta la vista de compras administrativas
      Then la pantalla de compras preserva la grilla dinámica de facturas
      And la pantalla de compras preserva sus atajos de teclado

    Scenario: Proveedores preserva la asignación USB HID y el comparador de Costo Aterrizado
      When el administrador consulta la vista de proveedores administrativos
      Then la pantalla de proveedores preserva la asignación USB HID
      And la pantalla de proveedores preserva el comparador de Costo Aterrizado
