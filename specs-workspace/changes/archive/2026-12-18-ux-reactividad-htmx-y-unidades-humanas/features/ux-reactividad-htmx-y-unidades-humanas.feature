Feature: Reactividad HTMX en mutaciones UI y unidades humanas
  Como operador de caja o administrador de erp-mini
  Quiero que toda mutación desde la web actualice la vista sin exponer JSON ni unidades internas
  Para operar con fluidez y lectura humana en pesos, porcentajes, unidades enteras y gramos.

  Rule: Negociación HTMX vs JSON en mutaciones UI de Caja y Administración

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Abrir Turno de Caja con cabecera HTMX responde con refresco sin JSON crudo
      Given un operador registrado con rol "CAJA"
      And no tiene un Turno de Caja abierto
      When envía la apertura de Turno de Caja por HTMX con importe "1500,50"
      Then la respuesta HTML omite JSON crudo
      And la respuesta emite cabecera de refresco HTMX
      And el turno se registra con un fondo inicial exacto de 150050 centavos

    Scenario: Registrar movimiento de caja con cabecera HTMX devuelve fragmento HTML y cierre
      Given un operador registrado con rol "CAJA"
      And ya tiene un Turno de Caja abierto con fondo inicial de 100000 centavos
      When registra un movimiento manual de caja por "500,00" pesos con cabecera HTMX
      Then la respuesta devuelve un fragmento HTML de éxito
      And la respuesta emite el evento de cierre de diálogo

    Scenario: Error de validación con cabecera HTMX devuelve alerta HTML sin cerrar el diálogo
      Given un operador registrado con rol "CAJA"
      And no tiene un Turno de Caja abierto
      When envía la apertura de Turno de Caja por HTMX con importe "abc"
      Then la respuesta devuelve estado de validación 422 con alerta HTML
      And la respuesta omite el evento de cierre de diálogo

    Scenario: Mutaciones API sin cabecera HTMX conservan contrato JSON intacto
      Given un operador registrado con rol "CAJA"
      And no tiene un Turno de Caja abierto
      When solicita abrir Turno de Caja por JSON sin cabecera HTMX por 150050 centavos
      Then la respuesta devuelve estado 201 con cuerpo JSON del Turno de Caja

    Scenario: Mutaciones administrativas de tokens, categorías y alertas negocian HTMX
      Given un usuario autenticado con rol "ADMIN"
      When ejecuta mutaciones administrativas con cabecera HTMX sobre tokens, categorías y alertas
      Then las respuestas administrativas devuelven HTML semántico sin JSON crudo

  Rule: Eliminación total de unidades internas en plantillas y scripts de interfaz

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Las vistas web y scripts propios omiten Mili-unidad, ctvs y Basis Points
      Given un usuario autenticado con rol "ADMIN"
      When solicita las vistas operativas principales de administración
      Then las plantillas omiten unidades internas como Mili-unidad, ctvs o Basis Points
      And los scripts propios omiten unidades internas como Mili-unidad, ctvs o Basis Points
      And muestra los importes formateados en pesos argentinos
