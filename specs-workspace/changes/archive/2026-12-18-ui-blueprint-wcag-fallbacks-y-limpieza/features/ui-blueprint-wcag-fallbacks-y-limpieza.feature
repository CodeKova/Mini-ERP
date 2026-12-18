Feature: Auditoría WCAG 2.2 AA, fallbacks declarativos y limpieza visual Blueprint

  Rule: Los tokens de color y fallbacks cumplen contraste WCAG 2.2 AA en ambos temas

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Todos los tokens y fallbacks de ambos temas alcanzan contraste WCAG 2.2 AA
      When un cliente solicita la hoja de estilos principal
      Then todos los tokens de texto alcanzan contraste mínimo de 4.5 a 1 en ambos temas
      And los tokens de estado alcanzan contraste mínimo de 3 a 1 para elementos visuales
      And los bordes de interfaz alcanzan contraste mínimo de 3 a 1 en ambos temas
      And las mezclas cromáticas con neutros evitan interpolación oklch inestable

    Scenario: La hoja de estilos declara fallbacks progresivos y modo de alto contraste
      When un cliente solicita la hoja de estilos principal
      Then la hoja de estilos principal incluye respaldos declarativos sin dependencias
      And la hoja de estilos declara soporte para modo de colores forzados
      And la hoja de estilos respeta la preferencia de movimiento reducido
      And la hoja de estilos garantiza indicador de foco visible para navegación por teclado

  Rule: Las vistas Blueprint mantienen estructura accesible y eliminan deuda visual legada

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Las vistas autenticadas exponen landmarks, idioma y diálogos accesibles
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "Panel Gerencial"
      Then la vista expone idioma declarado con enlace para saltar contenido
      And la vista expone región principal enfocable
      And el enlace del módulo actual marca estado activo accesible

    Scenario: La base de plantillas elimina artefactos placeholder obsoletos sin uso
      When un cliente solicita la hoja de estilos principal
      Then el catálogo de plantillas omite vistas placeholder heredadas de la etapa previa a Blueprint
      And los templates base omiten enlaces a CDNs externos
