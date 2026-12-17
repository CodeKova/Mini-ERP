# Propuesta: `mcp-carga-agentica-datasets`

> **Tier de riesgo:** Tier 3 — Critical / Business (nuevo endpoint MCP Streamable HTTP `POST /mcp`, control *human-in-the-loop* en dos pasos con `confirmation_token` de un solo uso, introspección read-only sobre `DbReader`, cálculo exacto de impacto en `Basis Points` y actualización aprobada de `source_of_truth.md`).

## Why

`api-ingesta-datos` ya provee la escritura transaccional por lotes (`POST /api/v1/ingesta/lote`), pero los agentes que procesan datasets heterogéneos (CSV, planillas o listas de proveedores) carecen de una interfaz MCP estándar para descubrir el contrato exacto, consultar maestros existentes sin bloquear el escritor SQLite, previsualizar el impacto económico en precios y exigir confirmación humana explícita antes de escribir.

## What Changes

- **Protocolo y ruta MCP (`src/web/mcp_routes.rs`, `src/web/routes.rs`):** Expone `POST /mcp` (Streamable HTTP JSON-RPC 2.0) embebido en `erp-mini serve` y protegido por `RequireAdmin` (`Authorization: Bearer <token>` o cookie `erp_session` `ADMIN`), con métodos `initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call` y tope de `2 MiB` (`413`).
- **Dominio MCP y `McpConfirmationStore` (`src/domain/mcp.rs`, `src/domain/ingesta.rs`, `src/config.rs`):** Define 5 herramientas JSON estructuradas (`ingesta_esquema`, `catalogo_consultar`, `ingesta_simular`, `ingesta_confirmar`, `ingesta_consultar_lote`), cálculo exacto de variaciones de precio en `Basis Points` (`rust_decimal` + `MidpointAwayFromZero`), y store efímero en memoria dentro de `AppState` (TTL 15 min, un solo uso, ligado a `usuario_id`, `token_id`, `idempotency_key`, `modo` y `payload_hash`).
- **Introspección y preview de impacto (`src/db/mcp_repo.rs`, `src/db/ingesta_repo.rs`):** Consultas read-only sobre `DbReader` (`query_only = ON`) para productos, categorías, proveedores y clientes; simulación extendida con `IngestaImpactoPreview` sin adquirir `DbWriter`.
- **Documentación (`source_of_truth.md`, `README.md`, `specs-workspace/roadmap.md`):** Sincronización aprobada de `/mcp` en la Sección 2.1 de `source_of_truth.md` y guía de uso de herramientas MCP en `README.md`.

## Non-goals

- Transporte `stdio` o subcomando `erp-mini mcp` (descartado para garantizar `INV-DB-02` sin segundo proceso ni cliente HTTP).
- Parsing de archivos CSV, XLSX o PDF en el servidor MCP (normalización previa a cargo del agente cliente).
- Persistencia en SQLite de tokens de confirmación o borradores de ingesta.
- Herramientas MCP para ventas, caja, cuentas corrientes o facturas de compra.
- Aceptación de `f32`/`f64` en esquemas o cálculos de variación de precios.

## Falsified by

1. Un operador `CAJA`/`VENDEDOR` o un API token revocado/expirado invoca herramientas MCP en `POST /mcp`.
2. `ingesta_esquema`, `catalogo_consultar`, `ingesta_simular` o `ingesta_consultar_lote` adquieren `DbWriter` o mutan SQLite.
3. `ingesta_confirmar` persiste un lote sin `confirmation_token` válido o acepta un token expirado, reutilizado, de otro administrador o con `payload_hash` alterado.
4. El cálculo de variación de precio en `ingesta_simular` usa `f32`/`f64`, o un reintento post-commit con igual `idempotency_key` y `payload_hash` duplica entidades en lugar de responder idempotente.

## Open Questions

- ¿Se incorporará en v2 un umbral configurable de bloqueo adicional (ej. `> N` filas o variación de precio `> X%` exigiendo PIN supervisor) sobre la confirmación MCP? (`owner: Producto / Operaciones`, `trigger: Tras validar el uso real del MCP en el primer comercio piloto`).
