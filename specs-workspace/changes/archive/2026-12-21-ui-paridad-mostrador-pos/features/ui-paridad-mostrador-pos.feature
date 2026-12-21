Feature: Paridad visual y HTML 1:1 en Mostrador POS

  Rule: Los estilos globales Ledger respetan el atributo hidden y estilizan chips de efectivo offline

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La hoja de estilos Ledger oculta elementos con hidden y provee chips de efectivo offline
      When un cliente solicita la hoja de estilos principal
      Then la hoja de estilos Ledger compilada responde offline sin CDNs externos
      And la hoja de estilos Ledger compilada hace respetar el atributo hidden sobre banners flexibles
      And la hoja de estilos Ledger compilada incluye estilos para los chips rápidos de efectivo

  Rule: El shell de caja alinea la navegación, las pills de topbar y el badge de turno legible

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El shell de caja alinea sidebar, pills de topbar, badge de turno y cierre de sesión
      Given un operador autenticado con rol ADMIN en la sesión
      When abre la pantalla de Mostrador POS
      Then la barra lateral agrupa cada ícono junto a su etiqueta dejando el atajo a la derecha
      And la barra superior exhibe utilidades con estilo pill
      And la barra superior muestra el badge de Turno de Caja legible en Plano Nocturno
      And el pie de la barra lateral muestra el botón ícono de cierre de sesión accesible

  Rule: Mostrador POS presenta layout split fiel a Stitch sin banners fantasmas ni CDNs externos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Mostrador POS oculta el banner de edición y ofrece chips rápidos con CTAs full-width
      Given un operador autenticado con rol ADMIN en la sesión
      When abre la pantalla de Mostrador POS
      Then el banner de edición de Pedido POS permanece oculto inicialmente en el DOM
      And el buscador rápido exhibe el ícono de escáner integrado junto al atajo F2 sin CDNs externos
      And el panel de cobro directo presenta los medios de pago en lista vertical limpia
      And el panel de cobro directo ofrece los chips rápidos Exacto, $ 30k, $ 40k, $ 50k
      And la acción Confirmar Cobro ocupa todo el ancho del panel derecho
      And la acción Enviar a Cola POS ocupa todo el ancho del panel derecho
