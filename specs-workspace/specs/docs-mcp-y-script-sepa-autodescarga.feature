Feature: Documentación operativa MCP y script SEPA versionado con autodescarga
  Como administrador de erp-mini
  Quiero contar con documentación operativa del servidor MCP y un script SEPA versionado con descarga automática segura
  Para operar cargas de catálogos de forma reproducible, multiplataforma y sin exponer credenciales

  Rule: La documentación operativa MCP refleja el contrato vigente sin exponer credenciales

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La guía operativa MCP documenta herramientas, flujo en dos pasos y ejemplo sin secretos
      When se revisa la documentación operativa del servidor MCP
      Then la guía describe las 5 herramientas MCP vigentes
      And la guía detalla la autenticación ADMIN con flujo en dos pasos
      And el ejemplo de configuración no incluye tokens ni secretos reales

  Rule: El script de ingesta SEPA versionado soporta ejecución multiplataforma y resguarda archivos locales

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El repositorio versiona el motor SEPA cross-platform y mantiene ignorados los datos locales
      When se inspecciona el directorio de scripts SEPA del repositorio
      Then existen el motor Python sin dependencias externas
      And existen los wrappers multiplataforma junto con la plantilla sin token
      And los datos locales, archivos ZIP y manifiesto MCP permanecen ignorados

  Rule: La autodescarga SEPA obtiene el último ZIP de forma atómica y falla explícitamente ante anomalías

    Scenario: Autodescarga exitosa desde el catálogo CKAN guarda el archivo ZIP válido de forma atómica
      Given una fuente remota SEPA simulada que publica un recurso ZIP válido
      When el script SEPA ejecuta la autodescarga del último dataset
      Then guarda el archivo ZIP validado sin dejar temporales residuales

    Scenario: Autodescarga falla de forma segura ante caída remota o archivo ZIP corrupto
      Given una fuente remota SEPA simulada con respuesta HTTP 503
      When el script SEPA ejecuta la autodescarga del último dataset
      Then finaliza con error explícito indicando usar un archivo local
      And no sobrescribe ningún archivo ZIP previo válido
