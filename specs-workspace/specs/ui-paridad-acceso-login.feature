Feature: Paridad visual y HTML 1:1 en la pantalla de Acceso al Sistema

  Rule: Los estilos globales Ledger preservan botones, pills y badges sin colisión con Tailwind Preflight

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La hoja de estilos Ledger restaura botones, pills y contraste de badges offline
      When un cliente solicita la hoja de estilos principal
      Then la hoja de estilos Ledger compilada responde offline sin CDNs externos
      And la hoja de estilos Ledger compilada preserva los estilos de botón principal y variantes
      And la hoja de estilos Ledger compilada incluye estilos de pill para topbar y badges con contraste legible

  Rule: La pantalla de acceso presenta una tarjeta única centrada fiel a Stitch sin precargar credenciales

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La pantalla de acceso muestra la tarjeta única centrada y controles accesibles sin precarga
      When un operador abre la pantalla pública de acceso al sistema
      Then la pantalla de acceso presenta una tarjeta única centrada con el título Iniciar sesión
      And la pantalla de acceso muestra los campos Usuario o legajo y Contraseña o PIN con indicación de sesión local
      And la pantalla de acceso incluye el control de visibilidad integrado en el campo de contraseña
      And la pantalla de acceso no precarga credenciales de ningún usuario
      And la pantalla de acceso omite referencias a CDNs externos

    Scenario: La pantalla de acceso exhibe barra de utilidades y pie en dos extremos
      When un operador abre la pantalla pública de acceso al sistema
      Then la barra superior incluye indicador de salud local y selector de tema Plano Nocturno
      And el pie de página muestra la información de persistencia y respaldo en dos extremos

  Rule: El repositorio provee herramientas compartidas de verificación visual reutilizables en paralelo

    Scenario: Las herramientas compartidas de captura, paridad HTML y comparación agy están disponibles
      When un desarrollador inspecciona la herramienta compartida de verificación visual
      Then existen los scripts de entorno aislado, captura, paridad HTML y auditoría forense agy
      And la configuración de paquetes incluye playwright-core como dependencia de desarrollo
