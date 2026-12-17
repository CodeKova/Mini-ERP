Feature: Servidor MCP Streamable HTTP para carga agéntica de datasets de maestros
  Como administrador de erp-mini
  Quiero exponer herramientas MCP autenticadas con simulación previa y confirmación en dos pasos
  Para que un agente normalice e ingeste datasets de maestros sin violar la integridad de SQLite ni del catálogo

  Rule: El servidor MCP embebido exige autenticación ADMIN y opera sobre el único proceso escritor

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Inicialización MCP y descubrimiento de herramientas con API token ADMIN
      Given un usuario autenticado con rol "ADMIN"
      And el administrador posee un API token activo llamado "agente-mcp"
      When un cliente MCP se inicializa y solicita el catálogo de herramientas con ese API token
      Then la sesión MCP responde con las 5 herramientas de introspección e ingesta de maestros

    Scenario Outline: Rechazo de invocaciones MCP con API token inválido
      Given un API token de administrador en estado "<estado_token>"
      When un cliente MCP intenta descubrir herramientas autenticado con ese Bearer token
      Then la petición MCP es rechazada por autenticación inválida

      Examples:
        | estado_token |
        | revocado     |
        | expirado     |

    Scenario Outline: Roles operativos tienen denegado el acceso al servidor MCP
      Given un usuario autenticado con rol "<rol>"
      When el operador intenta invocar el servidor MCP administrativo
      Then el acceso administrativo es denegado por falta de permisos RBAC

      Examples:
        | rol      |
        | CAJA     |
        | VENDEDOR |

  Rule: Las herramientas de introspección consultan esquema y maestros existentes exclusivamente en modo solo lectura

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Consulta de esquema de ingesta informa contrato entero exacto, límites y flujo en dos pasos
      When un cliente MCP consulta el esquema estructurado de ingesta
      Then obtiene la definición de entidades, campos enteros exactos, límites de lote y confirmación en dos pasos

    Scenario: Consulta de maestros existentes devuelve catálogo sin escribir en SQLite
      Given un producto activo "Cable 2.5mm" código SKU "CAB-25" con stock 8000 Mili-unidad y precio 15000 centavos
      When un cliente MCP consulta los maestros existentes buscando "CAB-25"
      Then obtiene el detalle actual del producto "Cable 2.5mm" con su código SKU y precio sin modificar SQLite

  Rule: La simulación previa genera reporte de impacto económico y un token de confirmación efímero de un solo uso

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Simulación MCP upsert calcula variación de precio en Basis Points y emite token sin mutar SQLite
      Given un producto activo "Cable 2.5mm" código SKU "CAB-25" con stock 8000 Mili-unidad y precio 15000 centavos
      When un cliente MCP simula un lote upsert para SKU "CAB-25" con precio 19500 centavos y stock 99000
      Then la simulación MCP informa variación de 3000 Basis Points y stock preservado sin mutar SQLite
      And la simulación MCP emite un token de confirmación efímero ligado al lote simulado

    Scenario: Simulación MCP con errores de validación rechaza el lote sin emitir token de confirmación
      When un cliente MCP simula un lote con monto negativo en "costo_neto_centavos"
      Then la simulación MCP devuelve errores agregados señalando "costo_neto_centavos" sin emitir token de confirmación

    Scenario: Confirmación MCP exitosa con token vigente aplica el lote atómicamente y audita en tabla inmutable
      When un cliente MCP simula y confirma un lote crear_solo para "Taladro Percutor" SKU "TAL-01" con stock 5000
      Then el producto "Taladro Percutor" queda persistido con stock 5000 Mili-unidad y búsqueda FTS5 activa
      And el lote confirmado queda registrado en la auditoría inmutable de ingesta

  Rule: La política human-in-the-loop rechaza confirmaciones sin simulación válida preservando idempotencia

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Rechazo de confirmación MCP cuando se intenta commitear sin simulación previa
      When un cliente MCP intenta confirmar un lote con un token de confirmación desconocido
      Then la confirmación MCP es rechazada por token de confirmación inválido sin mutar SQLite

    Scenario: Rechazo de confirmación MCP cuando el payload difiere del simulado
      Given un lote simulado por MCP con un token de confirmación vigente para SKU "TAL-01"
      When el cliente MCP intenta confirmar usando ese token con un precio distinto al simulado
      Then la confirmación MCP es rechazada por alteración de payload sin mutar SQLite

    Scenario Outline: Rechazo de confirmación MCP ante token expirado, ya consumido o de otro administrador
      Given un token de confirmación MCP en condición "<condicion_token>"
      When el cliente MCP intenta confirmar el lote con ese token
      Then la confirmación MCP es rechazada por "<motivo_esperado>" sin mutar SQLite

      Examples:
        | condicion_token                   | motivo_esperado |
        | expirado                          | expiración      |
        | ya consumido                      | reutilización   |
        | emitido para otro administrador   | autor distinto  |

    Scenario: Reintento de confirmación MCP tras commit exitoso responde idempotente y permite auditar el lote
      Given un lote de ingesta confirmado previamente mediante MCP con un idempotency_key determinado
      When el cliente MCP reintenta confirmar el mismo lote con idéntico idempotency_key y consulta su auditoría
      Then la confirmación devuelve el resultado idempotente original sin duplicar entidades ni stock
      And la consulta MCP de auditoría devuelve el resumen inmutable del lote
