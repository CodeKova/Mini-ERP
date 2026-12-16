Feature: Design System offline-first y App Shell de la Web UI

  Rule: El App Shell filtra la navegación según el rol autenticado y expone el cierre de sesión global

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Un vendedor autenticado visualiza solo su módulo operativo y el cierre de sesión
      Given un usuario autenticado con rol "vendedor"
      When solicita la vista principal de su área web
      Then la respuesta HTML incluye el App Shell con enlace al módulo POS
      And la navegación del App Shell oculta enlaces administrativos
      And el App Shell incluye el botón para cerrar sesión

    Scenario: Un administrador autenticado visualiza la navegación gerencial completa con indicador activo
      Given un usuario autenticado con rol "admin"
      When solicita la vista de "Panel Gerencial"
      Then la respuesta HTML incluye el App Shell con navegación gerencial completa:
        | enlace      |
        | Dashboard   |
        | Alertas     |
        | Backups     |
      And el enlace del módulo actual marca estado activo accesible

  Rule: El formulario de ingreso web soporta HTMX por rol sin romper el contrato JSON existente

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: El ingreso desde HTMX redirige al panel inicial según el rol del operador
      Given un operador registrado con rol "<rol>"
      When envía el formulario de ingreso con cabecera HTMX
      Then la respuesta incluye la cabecera de redirección HTMX hacia "<destino>"
      And establece la cookie de sesión HttpOnly

      Examples:
        | rol      | destino      |
        | admin    | /admin/panel |
        | vendedor | /pos/panel   |

    Scenario: El ingreso sin cabecera HTMX mantiene la respuesta JSON para clientes API
      Given un operador registrado con rol "vendedor"
      When envía las credenciales sin cabecera HTMX
      Then la respuesta devuelve estado exitoso con cuerpo JSON del operador autenticado

  Rule: Los activos visuales del Design System se sirven offline-first con contraste WCAG 2.2 AA

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El servidor entrega la hoja de estilos y las tipografías locales embebidas sin dependencias externas
      When un cliente solicita la hoja de estilos principal
      And solicita las tipografías locales embebidas
      Then los activos responden con estado exitoso
      And las tipografías locales incluyen cabecera de caché inmutable
      And los templates base omiten enlaces a CDNs externos

  Rule: Las vistas gerenciales usan componentes consistentes y tablas responsivas sobre el App Shell

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El Dashboard gerencial actualiza indicadores por período mediante HTMX
      Given un usuario autenticado con rol "admin"
      When solicita los indicadores del Dashboard para el período "7d" con cabecera HTMX
      Then la respuesta devuelve el fragmento de tarjetas KPI sin duplicar el App Shell

    Scenario: El historial de Backups 3-2-1 se renderiza dentro de un contenedor tabular responsivo
      Given un usuario autenticado con rol "admin"
      When solicita la vista de "Backups 3-2-1"
      Then la tabla de historial se renderiza dentro de un contenedor responsivo en el App Shell
