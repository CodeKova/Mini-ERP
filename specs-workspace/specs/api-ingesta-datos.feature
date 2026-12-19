Feature: API HTTP JSON de ingesta estructurada de maestros y gestión de API tokens ADMIN
  Como administrador de erp-mini
  Quiero autenticar integraciones locales con API tokens revocables e ingestar maestros por lotes JSON
  Para inicializar o actualizar catálogo, proveedores y clientes con atomicidad, dry-run e idempotencia

  Rule: La API de ingesta y la gestión de API tokens exigen rol ADMIN y revocación estricta

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Emisión de API token para administrador habilita la ingesta Bearer exponiendo el secreto una única vez
      Given un usuario autenticado con rol "ADMIN"
      When el administrador genera un API token llamado "sync-proveedor"
      Then el secreto del API token se expone una única vez
      And el API token queda almacenado como hash SHA-256
      And la ingesta mediante Bearer con ese API token queda autorizada

    Scenario Outline: Rechazo de acceso a ingesta con API token inválido
      Given un API token de administrador en estado "<estado_token>"
      When se envía un lote de ingesta autenticado con ese Bearer token
      Then la petición de ingesta es rechazada por autenticación inválida

      Examples:
        | estado_token |
        | revocado     |
        | expirado     |

    Scenario: La recuperación local del administrador revoca los API tokens activos junto con sus sesiones
      Given un usuario autenticado con rol "ADMIN"
      And el administrador posee un API token activo llamado "agente-local"
      When se ejecuta la recuperación local del administrador con una nueva clave
      Then el API token "agente-local" queda revocado
      And el API token revocado no puede autenticar nuevas ingestas

    Scenario Outline: Roles operativos tienen denegada la ingesta estructurada y la gestión de tokens
      Given un usuario autenticado con rol "<rol>"
      When el operador intenta enviar un lote de ingesta administrativa
      Then el acceso administrativo es denegado por falta de permisos RBAC

      Examples:
        | rol  |
        | CAJA |

  Rule: La ingesta de maestros opera de forma atómica en modos crear_solo y upsert preservando el stock existente

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Alta unificada en modo crear_solo persiste maestros, múltiples EAN-13, stock inicial e índice FTS5
      When envía un lote crear_solo con maestros para "Taladro Percutor" SKU "TAL-01" y stock 5000 Mili-unidad
      Then todas las entidades maestras quedan persistidas atómicamente con stock 5000 Mili-unidad
      And el producto "Taladro Percutor" resulta buscable por FTS5 tanto por SKU como por EAN-13

    Scenario: Modo upsert actualiza metadatos y agrega códigos EAN-13 preservando el stock existente
      Given un producto activo "Cable 2.5mm" código SKU "CAB-25" con stock 8000 Mili-unidad y precio 15000 centavos
      When envía un lote upsert para SKU "CAB-25" con precio 19500 centavos, EAN-13 "7798887776665" y stock 99000
      Then el producto "Cable 2.5mm" actualiza su precio a 19500 centavos
      And el producto "Cable 2.5mm" asocia el código EAN-13 secundario "7798887776665"
      And el stock vigente de "Cable 2.5mm" permanece intacto en 8000 Mili-unidad

    Scenario: Conflicto de clave existente en modo crear_solo revierte atómicamente todo el lote
      Given un producto activo "Cable 2.5mm" código SKU "CAB-25" con stock 8000 Mili-unidad y precio 15000 centavos
      When envía un lote crear_solo con un proveedor nuevo junto al código duplicado "CAB-25"
      Then el lote es rechazado por conflicto sin persistir el proveedor nuevo ni modificar "CAB-25"

    Scenario: Rechazo atómico en modo upsert cuando un código secundario pertenece a otro producto o falta clave natural
      Given un producto activo "Amoladora 115mm" código SKU "AMO-115"
      And un producto activo "Lija al Agua 180" código SKU "LIJ-180"
      When envía un lote upsert asignando "LIJ-180" como código secundario de "AMO-115" con proveedor sin CUIT
      Then el lote es rechazado atómicamente con detalle de conflicto por código cruzado
      And el detalle de rechazo incluye el campo CUIT faltante

  Rule: Los valores monetarios y de stock usan enteros exactos con cálculo opcional en cascada Half-Up

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Cálculo opcional desde costo aplica cascada y redondeo Half-Up a la centena
      When envía un lote calculando precio desde costo 3000 con flete 500, ganancia 3000 e IVA 2100 Basis Points
      Then el producto queda registrado con precio de venta redondeado Half-Up a 5000 centavos

    Scenario Outline: Rechazo por montos o cantidades negativas en el lote de ingesta
      When envía un lote de ingesta con el campo "<campo>" en valor negativo "-100"
      Then el lote es rechazado por validación estructurada señalando "<campo>" sin mutar la base

      Examples:
        | campo               |
        | costo_neto_centavos |
        | ganancia_objetivo_bp|
        | stock_inicial_mili  |

  Rule: La simulación dry-run valida sobre el pool de lectura con reporte agregado de errores y límites estrictos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Simulación dry-run valida sin escribir en SQLite y reporta múltiples errores agregados
      When solicita una simulación dry-run de un lote con errores múltiples en varias entidades
      Then la respuesta informa los errores agregados por entidad, índice y campo sin modificar SQLite

    Scenario: Rechazo de lotes que exceden el tope de filas o el tamaño máximo de payload
      When intenta enviar un lote que supera las 1000 filas permitidas
      Then el servidor rechaza la ingesta protegiendo la disponibilidad del escritor único

  Rule: La idempotencia por lote es persistente, auditable e inmutable ante reintentos y mutaciones

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Reintento de ingesta con idéntico idempotency_key y payload devuelve el resultado original sin duplicar
      Given un lote de ingesta confirmado previamente con un idempotency_key determinado
      When reintenta exactamente el mismo lote con idéntico idempotency_key
      Then el servidor devuelve el resumen original marcando respuesta idempotente sin duplicar el producto ni su stock

    Scenario: Reutilizar un idempotency_key con distinto payload genera conflicto sin mutar datos
      Given un lote de ingesta confirmado previamente con un idempotency_key determinado
      When envía un lote diferente reutilizando el mismo idempotency_key
      Then la ingesta es rechazada por conflicto de idempotencia sin aplicar el segundo lote

    Scenario: Consulta de auditoría por idempotency_key devuelve el resumen persistido en tabla inmutable
      Given un lote de ingesta confirmado previamente con un idempotency_key determinado
      When consulta el estado del lote por su idempotency_key
      Then obtiene el resumen auditado del lote desde la tabla inmutable
      And la tabla de lotes rechaza modificaciones físicas

  Rule: La ingesta masiva de lotes consecutivos mantiene sincronía FTS5 y resolución consistente de categorías

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Ingesta de lotes consecutivos con categorías repetidas mantiene índice FTS5 alineado y buscable
      When envía múltiples lotes consecutivos de ingesta con categorías compartidas en distinta capitalización
      Then todos los productos ingresados quedan indexados en FTS5 sin duplicados ni desalineación
      And el catálogo ubica productos de los distintos lotes tanto por código EAN-13 como por nombre

    Scenario: La migración de optimización FTS5 preserva la búsqueda de productos preexistentes y nuevos
      Given una base SQLite con productos previos a la optimización del índice FTS5
      When se aplica la migración de optimización FTS5 y se incorpora un nuevo producto
      Then el índice FTS5 mantiene correspondencia exacta para productos preexistentes y nuevos
      And la consulta de categorías sin distinción de mayúsculas utiliza el índice dedicado
