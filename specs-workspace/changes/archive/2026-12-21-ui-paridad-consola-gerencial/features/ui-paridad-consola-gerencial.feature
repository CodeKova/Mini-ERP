Feature: Paridad visual y HTML 1:1 en la Consola Gerencial Admin

  Rule: El layout administrativo alinea la navegación a la izquierda y garantiza contraste en la barra superior

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: La vista de Consola Gerencial renderiza el layout administrativo agrupado sin CDNs externos
      When solicita la vista de "Panel Gerencial"
      Then la vista utiliza el layout administrativo Ledger sin plantilla legacy
      And el App Shell incluye el botón para cerrar sesión
      And la barra lateral agrupa los módulos en secciones ADMINISTRACIÓN, OPERACIÓN
      And la barra lateral mantiene los enlaces alineados a la izquierda
      And la barra superior aplica estilo pill a las utilidades
      And la barra superior exhibe contraste legible en el estado del turno
      And la pantalla de Consola Gerencial omite referencias a CDNs externos

  Rule: La Consola Gerencial presenta KPIs con badges tonales y los tres paneles operativos inferiores

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: El panel gerencial muestra los 6 KPIs y los paneles de conciliación, alertas y respaldo 3-2-1
      When solicita la vista de "Panel Gerencial"
      Then el panel gerencial exhibe los seis indicadores con badges tonales
      And el panel gerencial muestra la tabla de Conciliación por medio de pago con acción Exportar CSV
      And el panel gerencial muestra la tarjeta de Alertas accionables con enlace Ver todas
      And el panel gerencial muestra la tarjeta de Respaldo 3-2-1 (GFS)

    Scenario: El filtro temporal actualiza por HTMX el fragmento de indicadores sin duplicar el App Shell
      When solicita los indicadores del Dashboard para el período "7d" con cabecera HTMX
      Then la respuesta devuelve el fragmento de tarjetas KPI sin duplicar el App Shell

  Rule: La exportación CSV de conciliación entrega datos reales del período bajo control de rol ADMIN

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: El administrador exporta en CSV la conciliación del período solicitado
      When el administrador solicita exportar el CSV de conciliación para el período "hoy"
      Then la respuesta HTTP de exportación CSV devuelve estado OK
      And el cuerpo CSV incluye los encabezados de conciliación
