Feature: Arranque de base SQLite durable y esquema fundacional v1
  Como responsable técnico de erp-mini
  Quiero inicializar SQLite con durabilidad completa, escritor único serializado y esquema v1
  Para garantizar integridad operativa sin UPS desde el primer arranque

  Rule: El arranque exige versión mínima, durabilidad WAL con FULL y migración v1 idempotente

    Scenario: Arranque exitoso en directorio limpio aplicando el esquema fundacional v1
      Given un directorio temporal limpio para la base SQLite
      When inicia el núcleo de persistencia de erp-mini
      Then la base confirma modo WAL con durabilidad completa
      And la integridad referencial permanece habilitada
      And la versión de SQLite es al menos "3.51.3" con soporte FTS5 habilitado
      And el esquema fundacional v1 queda aplicado con todas las tablas de negocio

    Scenario: Reinicio idempotente sobre una base existente
      Given una base SQLite previamente inicializada con el esquema v1
      When reinicia el núcleo de persistencia sobre la misma base
      Then las migraciones permanecen idempotentes sin duplicar registros

    Scenario Outline: Rechazo fail-fast ante incumplimiento de versión o durabilidad
      Given una instancia de SQLite que incumple "<condicion>"
      When intenta iniciar el núcleo de persistencia de erp-mini
      Then el arranque falla de forma inmediata antes de aceptar operaciones

      Examples:
        | condicion                |
        | versión mínima 3.51.3    |
        | modo WAL con FULL        |

  Rule: El escritor único serializado permanece aislado del pool de solo lectura

    Scenario: El pool de solo lectura rechaza cualquier intento de escritura
      Given un núcleo de persistencia iniciado sobre disco real
      When una operación intenta modificar datos desde el pool de solo lectura
      Then el pool de solo lectura rechaza la modificación

    Scenario: El escritor único serializa escrituras concurrentes sin pérdida de datos
      Given un núcleo de persistencia iniciado sobre disco real
      When múltiples solicitudes concurrentes escriben mediante el escritor único
      Then todas las escrituras se serializan sin corrupción de registros

    Scenario: Respuesta recuperable cuando el escritor único supera el tiempo de espera
      Given un núcleo de persistencia iniciado sobre disco real
      And el escritor único permanece ocupado más allá del tiempo límite configurado
      When llega una nueva solicitud de escritura
      Then el sistema devuelve un error temporal recuperable sin degradar la durabilidad
