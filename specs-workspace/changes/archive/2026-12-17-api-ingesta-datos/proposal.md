# Propuesta: `api-ingesta-datos`

> **Tier de riesgo:** Tier 3 — Critical / Business (nueva API HTTP JSON transaccional, migración SQLite `0009`, extensión de `INV-SEC-01` con API tokens revocables, idempotencia persistente `INV-DB-03` y base para `mcp-carga-agentica-datasets`).

## Why

Hoy la carga masiva en `erp-mini` se limita a `POST /admin/csv/catalogo/importar`, que solo cubre productos básicos, carece de modo simulación (*dry-run*), no soporta `idempotency_key` ni múltiples `EAN-13` por producto, y depende de cookies web `erp_session`. Para habilitar cargas iniciales limpias, integraciones locales automatizadas y el futuro servidor MCP sin violar `INV-DB-02`, se requiere una API HTTP JSON estructurada, idempotente y gobernada por `ADMIN`.

## What Changes

- **Migración `0009_api_ingesta_y_tokens.sql` (`src/db/migrations.rs`):** Crea `api_tokens` (hash SHA-256 por usuario `ADMIN`, expiración opcional y revocación) e `ingesta_lotes` (auditoría *append-only* con `idempotency_key` UUIDv4 `UNIQUE`, `payload_hash` SHA-256 y triggers `BEFORE UPDATE/DELETE`).
- **Autenticación y CLI (`src/auth/tokens.rs`, `src/auth/rbac.rs`, `src/auth/session.rs`, `src/cli.rs`):** Extiende `RequireAdmin` para aceptar `Authorization: Bearer <token>` además de cookie `erp_session`; `erp-mini reset-admin` revoca también `api_tokens` del usuario; agrega `erp-mini token {create|list|revoke}` y panel web `/admin/tokens` (`templates/admin/tokens.html`).
- **Dominio y Repositorio (`src/domain/ingesta.rs`, `src/db/ingesta_repo.rs`):** Valida lotes (`<= 1.000` filas, `<= 2 MiB`, enteros `i64` `*_centavos`, `*_bp`, `*_mili`, cálculo opcional en cascada Half-Up), ejecuta `dry-run` sobre `DbReader` (`query_only = ON`) y persiste en `DbWriter` (`BEGIN IMMEDIATE`) con `modo: "crear_solo" | "upsert"`, preservando `stock_mili` en productos existentes y registrando `stock_movimientos` en altas.
- **Rutas HTTP (`src/web/ingesta_routes.rs`, `src/web/tokens_routes.rs`):** Expone `POST /api/v1/ingesta/lote`, `GET /api/v1/ingesta/lotes/{idempotency_key}` y `/admin/tokens*` bajo `RequireAdmin`, con reporte agregado de hasta 100 errores (`422`/`409`) y `503` ante `WriterBusyTimeout`.

## Non-goals

- Ingesta de facturas de compra (`facturas_compra`) o saldos iniciales de Cuenta Corriente (`cc_boletas`).
- Implementación del servidor MCP (`mcp-carga-agentica-datasets`, permanece en `## Next Increment`).
- Procesamiento parcial *best-effort* de filas válidas cuando el lote contiene errores.
- Sobrescritura de `stock_mili` en productos existentes durante `upsert`.
- Aceptación de `f32`/`f64` JSON para montos, tasas o cantidades.

## Falsified by

1. Un cliente con rol `CAJA`/`VENDEDOR` o un API token revocado/expirado logra ingestar o gestionar tokens, o `erp-mini reset-admin` deja `api_tokens` activos.
2. Un lote inválido en `crear_solo` o `upsert` muta parcialmente SQLite, pisa `stock_mili` de un producto existente o permite usar `f32`/`f64` / cálculo sin redondeo Half-Up a centena.
3. Un `dry-run` adquiere `DbWriter` o modifica tablas, o un lote `> 1.000` filas / `> 2 MiB` es aceptado sin rechazo estructurado.
4. Reintentar con igual `idempotency_key` y payload duplica registros/stock, o reutilizarla con distinto payload no devuelve `409 Conflict`.

## Open Questions

- ¿Se habilitará en v2 la ingesta estructurada de `facturas_compra` históricas sobre esta misma API? (`owner: Producto`, `trigger: Tras validar adopción de ingesta de maestros y MCP v1`).
