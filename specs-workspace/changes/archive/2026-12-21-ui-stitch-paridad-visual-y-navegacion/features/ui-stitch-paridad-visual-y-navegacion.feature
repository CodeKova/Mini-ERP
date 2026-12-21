Feature: Paridad visual Mini-ERP Ledger, navegación RBAC bidireccional y compilación Tailwind offline

  Rule: Un operador ADMIN puede regresar desde el modo CAJA a la Consola Admin sin exponer rutas administrativas a CAJA

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: El usuario ADMIN ve el enlace de regreso a la Consola Admin en vistas de caja y mostrador
      Given un usuario autenticado con rol "ADMIN"
      When el administrador solicita la pantalla administrativa "<ruta>"
      Then la barra lateral de caja expone el enlace de regreso a la Consola Admin
      And el layout incluye los tokens Ledger compilados
      And la pantalla operativa omite referencias a CDNs externos

      Examples:
        | ruta        |
        | /caja/panel |
        | /pos/panel  |

    Scenario Outline: El usuario CAJA jamás visualiza enlaces administrativos en vistas de caja y mostrador
      Given un usuario autenticado con rol "CAJA"
      When el usuario de caja solicita la pantalla operativa "<ruta>"
      Then el App Shell de caja expone exclusivamente módulos operativos
      And la navegación del App Shell oculta enlaces administrativos
      And la barra lateral de caja omite el enlace de regreso a la Consola Admin

      Examples:
        | ruta        |
        | /caja/panel |
        | /pos/panel  |

  Rule: Las cinco vistas residuales migran al layout administrativo Mini-ERP Ledger sin depender de base.html legacy

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario Outline: Las vistas administrativas residuales renderizan sobre el shell Ledger sin plantilla legacy
      When el administrador solicita la pantalla administrativa "<ruta>"
      Then el layout incluye los tokens Ledger compilados
      And la barra lateral administrativa enlaza al módulo de inventario
      And la vista utiliza el layout administrativo Ledger sin plantilla legacy
      And la pantalla operativa omite referencias a CDNs externos

      Examples:
        | ruta                    |
        | /admin/categorias       |
        | /admin/pedidos-papelera |
        | /admin/csv              |
        | /admin/tokens           |

    Scenario: El arqueo administrativo de un Turno de Caja renderiza sobre el shell Ledger con datos de sesión
      When el administrador consulta el arqueo administrativo de un Turno de Caja
      Then el layout incluye los tokens Ledger compilados
      And la barra lateral administrativa enlaza al módulo de inventario
      And la vista utiliza el layout administrativo Ledger sin plantilla legacy
      And la pantalla operativa omite referencias a CDNs externos

    Scenario Outline: Un usuario CAJA recibe acceso denegado en las rutas administrativas migradas
      Given un usuario autenticado con rol "CAJA"
      When el usuario de caja intenta abrir la ruta administrativa "<ruta>"
      Then la respuesta de acceso es denegada por RBAC

      Examples:
        | ruta                    |
        | /admin/categorias       |
        | /admin/pedidos-papelera |
        | /admin/csv              |
        | /admin/tokens           |

  Rule: Las vistas operativas de CAJA y ADMIN aplican markup Mini-ERP Ledger con CSS Tailwind compilado offline

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Las vistas operativas de CAJA aplican superficies tonales Ledger sin CDNs externos
      Given un usuario autenticado con rol "CAJA"
      When el usuario de caja solicita la pantalla operativa "<ruta>"
      Then el layout incluye los tokens Ledger compilados
      And la vista operativa aplica el diseño tonal Mini-ERP Ledger
      And la pantalla operativa omite referencias a CDNs externos

      Examples:
        | ruta                     |
        | /pos/panel               |
        | /caja/panel              |
        | /caja/clientes           |
        | /caja/cuentas-corrientes |
        | /caja/devoluciones       |
        | /caja/arqueo             |

    Scenario Outline: Las vistas administrativas principales aplican superficies tonales Ledger sin CDNs externos
      Given un usuario autenticado con rol "ADMIN"
      When el administrador solicita la pantalla administrativa "<ruta>"
      Then el layout incluye los tokens Ledger compilados
      And la vista operativa aplica el diseño tonal Mini-ERP Ledger
      And la pantalla operativa omite referencias a CDNs externos

      Examples:
        | ruta               |
        | /admin/panel       |
        | /admin/alertas     |
        | /admin/inventario  |
        | /admin/compras     |
        | /admin/proveedores |
        | /admin/remarcador  |
        | /admin/codigos     |
        | /admin/medios-pago |
        | /admin/backups     |
        | /admin/sistema     |

    Scenario: La hoja de estilos Ledger compilada offline incluye utilidades completas sin colisión con app.css
      When un cliente solicita la hoja de estilos principal
      Then la hoja de estilos Ledger compilada responde offline sin CDNs externos
      And la hoja de estilos Ledger compilada incluye utilidades completas de Plano Nocturno y Papel Técnico
      And la hoja de estilos base no pisa las superficies tonales de Plano Nocturno ni Papel Técnico
      And la hoja de estilos respeta la preferencia de movimiento reducido
      And la hoja de estilos garantiza indicador de foco visible para navegación por teclado
