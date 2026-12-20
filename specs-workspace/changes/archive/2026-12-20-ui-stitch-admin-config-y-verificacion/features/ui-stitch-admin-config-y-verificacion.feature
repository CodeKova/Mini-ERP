Feature: Módulos administrativos de configuración y sistema con diseño Mini-ERP Ledger y verificación integral

  Rule: Las cinco pantallas de configuración y sistema ADMIN extienden el shell Ledger offline-first con RBAC estricto

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario Outline: Las vistas de configuración y sistema usan el layout Ledger sin CDNs externos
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
        | /admin/remarcador  |
        | /admin/codigos     |
        | /admin/medios-pago |
        | /admin/backups     |
        | /admin/sistema     |

    Scenario Outline: Un usuario CAJA recibe acceso denegado en las rutas administrativas de configuración y sistema
      Given un usuario autenticado con rol "CAJA"
      When el usuario de caja intenta abrir la ruta administrativa "<ruta>"
      Then la respuesta de acceso es denegada por RBAC

      Examples:
        | ruta               |
        | /admin/remarcador  |
        | /admin/codigos     |
        | /admin/medios-pago |
        | /admin/backups     |
        | /admin/sistema     |

  Rule: Las pantallas de configuración preservan sus contratos HTMX, aritmética entera y controles de seguridad

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Remarcador preserva la vista previa en enteros sin parseFloat ni punto flotante
      When el administrador solicita la pantalla administrativa "/admin/remarcador"
      Then la pantalla administrativa preserva el formulario de vista previa del remarcador
      And la pantalla operativa omite referencias a CDNs externos

    Scenario: Códigos y SKU preserva el filtro en tiempo real y los diálogos de gestión de catálogo
      When el administrador solicita la pantalla administrativa "/admin/codigos"
      Then la pantalla administrativa preserva el filtro de códigos en tiempo real
      And la pantalla administrativa preserva el alta rápida de productos
      And la pantalla operativa omite referencias a CDNs externos

    Scenario: Medios de Pago preserva el alta y edición de recargos en basis points y centavos
      When el administrador solicita la pantalla administrativa "/admin/medios-pago"
      Then la pantalla administrativa preserva la gestión de medios de pago
      And la pantalla administrativa preserva el aviso legal de recargos
      And la pantalla operativa omite referencias a CDNs externos

    Scenario: Backups 3-2-1 preserva la ejecución manual VACUUM INTO auditada con diálogo de confirmación
      When el administrador solicita la pantalla administrativa "/admin/backups"
      Then la pantalla administrativa preserva el disparo manual de backup 3-2-1
      And la pantalla operativa omite referencias a CDNs externos

    Scenario: Sistema preserva la auditoría read-only, operadores CAJA, sesiones y rotación de PIN Supervisor
      When el administrador solicita la pantalla administrativa "/admin/sistema"
      Then la pantalla administrativa preserva la gestión de operadores CAJA
      And la pantalla administrativa preserva la rotación de PIN Supervisor
      And la pantalla operativa omite referencias a CDNs externos

  Rule: Todas las rutas de ambos sidebars cumplen RBAC, tema dual, salud y ausencia de CDNs externos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Todas las rutas del sidebar ADMIN responden 200 OK con controles transversales y cero CDNs
      Given un usuario autenticado con rol "ADMIN"
      When el administrador recorre todas las rutas del sidebar administrativo
      Then todas las rutas recorridas responden 200 OK con tema dual
      And todas las rutas recorridas exponen el control de salud
      And todas las rutas recorridas omiten CDNs externos

    Scenario: Todas las rutas exclusivas ADMIN rechazan a un usuario CAJA
      Given un usuario autenticado con rol "CAJA"
      When el usuario de caja recorre todas las rutas exclusivas del sidebar administrativo
      Then todas las rutas exclusivas administrativas deniegan acceso por RBAC

    Scenario: Todas las rutas del sidebar CAJA responden 200 OK con controles transversales y cero CDNs
      Given un usuario autenticado con rol "CAJA"
      When el usuario de caja recorre todas las rutas del sidebar de caja
      Then todas las rutas recorridas responden 200 OK con tema dual
      And todas las rutas recorridas exponen el control de salud
      And todas las rutas recorridas omiten CDNs externos
