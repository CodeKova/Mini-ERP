Feature: API HTTP JSON de ingesta estructurada de maestros y gestión de API tokens ADMIN
  Como administrador de erp-mini
  Quiero autenticar integraciones locales con API tokens revocables e ingestar maestros por lotes JSON
  Para inicializar o actualizar catálogo, proveedores y clientes con atomicidad, dry-run e idempotencia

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
