Feature: Tokens Blueprint Técnico, App Shell dual y Login accesible offline-first

  Rule: Los tokens Blueprint Técnico se entregan offline-first con tema dual y respaldos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La hoja de estilos Blueprint usa capas CSS, tokens oklch y respaldos offline
      When un cliente solicita la hoja de estilos principal
      And solicita las tipografías locales embebidas
      Then los activos responden con estado exitoso
      And las tipografías locales incluyen cabecera de caché inmutable
      And la hoja de estilos principal define capas de cascada con tokens perceptuales
      And la hoja de estilos principal incluye respaldos declarativos sin dependencias
      And los templates base omiten enlaces a CDNs externos

    Scenario: El documento base declara soporte de esquema dual y prevención de destello
      When un cliente solicita la página de ingreso web
      Then el documento declara soporte dual de esquema de color
      And el documento incluye prevención temprana de destello de tema

  Rule: El App Shell Blueprint separa estrictamente la navegación de ADMIN y CAJA

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El App Shell de administrador expone navegación gerencial y controles Blueprint
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "Panel Gerencial"
      Then el App Shell de administrador expone barra lateral colapsable
      And el App Shell incluye cabecera superior con conmutador de tema
      And el enlace del módulo actual marca estado activo accesible
      And el App Shell incluye el botón para cerrar sesión

    Scenario: El App Shell de caja oculta módulos administrativos y expone conmutador de tema
      Given un usuario autenticado con rol "CAJA"
      When solicita la vista principal de su área web
      Then la respuesta HTML incluye el App Shell con enlace al módulo POS
      And el App Shell de caja expone exclusivamente módulos operativos
      And el App Shell incluye cabecera superior con conmutador de tema
      And la navegación del App Shell oculta enlaces administrativos
      And el App Shell incluye el botón para cerrar sesión

  Rule: El formulario de ingreso aplica accesibilidad, autocompletado y bloqueo de envío

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La página de ingreso expone campos accesibles y prevención de doble envío
      When un cliente solicita la página de ingreso web
      Then el formulario de ingreso expone etiquetas accesibles
      And el formulario de ingreso incluye autocompletado estándar
      And el formulario de ingreso previene envíos duplicados en curso

    Scenario Outline: El ingreso HTMX redirige al panel Blueprint según el rol cerrado
      Given un operador registrado con rol "<rol>"
      When envía el formulario de ingreso con cabecera HTMX
      Then la respuesta incluye la cabecera de redirección HTMX hacia "<destino>"
      And establece la cookie de sesión HttpOnly

      Examples:
        | rol   | destino      |
        | ADMIN | /admin/panel |
        | CAJA  | /caja/panel  |
