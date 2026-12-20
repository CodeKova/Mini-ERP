Feature: Tokens Mini-ERP Ledger offline-first, layouts base por rol y Login seguro

  Rule: Los activos Tailwind compilados y las fuentes locales se entregan offline-first sin CDNs externos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La hoja de estilos Ledger compilada y las fuentes locales responden offline con compatibilidad Blueprint
      When un cliente solicita la hoja de estilos principal
      And solicita las tipografías locales embebidas
      Then los activos responden con estado exitoso
      And las tipografías locales incluyen cabecera de caché inmutable
      And la hoja de estilos principal define capas de cascada con tokens perceptuales
      And la hoja de estilos principal incluye respaldos declarativos sin dependencias
      And la hoja de estilos Ledger compilada responde offline sin CDNs externos
      And la hoja de estilos respeta la preferencia de movimiento reducido
      And la hoja de estilos garantiza indicador de foco visible para navegación por teclado

    Scenario: El documento base declara soporte dual de esquema de color y prevención de destello
      When un cliente solicita la página de ingreso web
      Then el documento declara soporte dual de esquema de color
      And el documento incluye prevención temprana de destello de tema
      And los templates base omiten enlaces a CDNs externos

  Rule: Los layouts ADMIN y CAJA separan la navegación por rol con estado real en la barra superior

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El layout base de administrador expone tokens Ledger y estado real del turno
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "Panel Gerencial"
      Then el layout incluye los tokens Ledger compilados
      And la barra superior muestra el estado real del Turno de Caja
      And la barra superior expone el selector dual de tema Ledger
      And el enlace del módulo actual marca estado activo accesible
      And el App Shell incluye el botón para cerrar sesión

    Scenario: El layout base de caja oculta rutas administrativas y preserva atajos operativos
      Given un usuario autenticado con rol "CAJA"
      When solicita la vista principal de su área web
      Then el layout incluye los tokens Ledger compilados
      And la barra superior muestra el estado real del Turno de Caja
      And la barra superior expone el selector dual de tema Ledger
      And el App Shell de caja expone exclusivamente módulos operativos
      And la navegación del App Shell oculta enlaces administrativos
      And el App Shell incluye el botón para cerrar sesión

  Rule: La pantalla de ingreso Ledger es accesible, segura y redirige por HTMX según el rol

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La pantalla de ingreso Ledger omite credenciales precargadas y cumple accesibilidad
      When un cliente solicita la página de ingreso web
      Then la pantalla de ingreso omite credenciales precargadas
      And la barra superior pública incluye indicador de salud del sistema
      And la barra superior expone el selector dual de tema Ledger
      And el formulario de ingreso expone etiquetas accesibles
      And el formulario de ingreso incluye autocompletado estándar
      And el formulario de ingreso previene envíos duplicados en curso

    Scenario Outline: El ingreso HTMX redirige al panel correspondiente según el rol
      Given un operador registrado con rol "<rol>"
      When envía el formulario de ingreso con cabecera HTMX
      Then la respuesta incluye la cabecera de redirección HTMX hacia "<destino>"
      And establece la cookie de sesión HttpOnly

      Examples:
        | rol   | destino      |
        | ADMIN | /admin/panel |
        | CAJA  | /caja/panel  |
