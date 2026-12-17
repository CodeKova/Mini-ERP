# Tareas de Implementación: `api-ingesta-datos`

## Tasks

- [x] 1. **Migración SQLite v9 (`migrations/0009_api_ingesta_y_tokens.sql`, `src/db/migrations.rs`)**
  - Registrar `"0009_api_ingesta_y_tokens"` de forma idempotente en `src/db/migrations.rs`.
  - Crear `api_tokens` (con `token_hash UNIQUE` e índice `idx_api_tokens_usuario_id`) e `ingesta_lotes` (con `idempotency_key UNIQUE`, `payload_hash`, `resumen_json`, índice `idx_ingesta_lotes_creado_ts` y triggers *append-only* `BEFORE UPDATE`/`BEFORE DELETE`).
  - Verify: `cargo test --lib db::migrations`

- [x] 2. **API Tokens `ADMIN`, `RequireAdmin` dual y CLI (`src/auth/tokens.rs`, `src/auth/rbac.rs`, `src/auth/session.rs`, `src/auth/mod.rs`, `src/cli.rs`, `src/main.rs`)**
  - Implementar emisión, listado, validación (`Bearer` SHA-256) y revocación de `api_tokens` solo para usuarios `ADMIN` activos.
  - Extender `RequireAdmin` para aceptar `Authorization: Bearer <token>` o cookie `erp_session` `ADMIN` (manteniendo `RequireCaja` y `RequirePos` cerrados a cookies).
  - Actualizar `reset_admin` para revocar también `api_tokens` activos del usuario y agregar subcomando CLI `erp-mini token {create|list|revoke}`.
  - Verify: `cargo test --lib auth::`

- [x] 3. **Dominio de ingesta estructurada (`src/domain/ingesta.rs`, `src/domain/mod.rs`)**
  - Definir DTOs con enteros exactos `i64` (`*_centavos`, `*_bp`, `*_mili`), `ModoIngesta` (`CrearSolo`, `Upsert`), validación UUIDv4 de `idempotency_key`, límite `1..=1000` filas, cálculo opcional `calcular_precio_cascada_half_up` (`INV-MONEY-02`), normalización de códigos/CUIT/documento, detección intra-lote y acumulador de hasta 100 `IngestaErrorItem`.
  - Verify: `cargo test --lib domain::ingesta`

- [x] 4. **Repositorio `dry-run` y commit atómico (`src/db/ingesta_repo.rs`, `src/db/mod.rs`)**
  - Implementar `simular_lote_ingesta` sobre `DbReader` (`query_only = ON`) sin adquirir `DbWriter`.
  - Implementar `ejecutar_lote_ingesta` sobre `DbWriter` (`BEGIN IMMEDIATE` + `with_savepoint`): verificación de `ingesta_lotes` (`idempotency_key` + `payload_hash`), procesamiento ordenado `categorias` → `proveedores` → `clientes` → `productos` + `producto_codigos` + `stock_movimientos` (sin pisar `stock_mili` en existentes), y consulta `obtener_lote_ingesta` sobre `DbReader`.
  - Verify: `cargo test --lib db::ingesta_repo`

- [x] 5. **Rutas HTTP JSON y Panel `/admin/tokens` (`src/web/ingesta_routes.rs`, `src/web/tokens_routes.rs`, `src/web/mod.rs`, `src/web/routes.rs`, `src/web/templates.rs`, `templates/admin/tokens.html`)**
  - Exponer `POST /api/v1/ingesta/lote` (límite `2 MiB` -> `413`, consistencia header `Idempotency-Key`, mapeo `200`/`201`/`409`/`422`/`503`) y `GET /api/v1/ingesta/lotes/{idempotency_key}` bajo `RequireAdmin`.
  - Exponer `/admin/tokens` (`GET`, `POST`, `POST /admin/tokens/{id}/revocar`) bajo `RequireAdmin` usando `templates/admin/tokens.html` alineado al design system.
  - Verify: `cargo test --lib web::`

- [x] 6. **Suite de integración y escenarios BDD (`tests/api_ingesta_integration.rs`, `tests/steps/api_ingesta_steps.rs`, `tests/steps/mod.rs`)**
  - Cubrir autenticación Bearer/`erp_session`, revocación en `reset-admin`, RBAC `CAJA`/`VENDEDOR`, `crear_solo`/`upsert`, múltiples `EAN-13`, preservación de `stock_mili`, cascada Half-Up, `dry-run` sobre `DbReader`, tope `1000` filas / `2 MiB`, errores agregados e idempotencia `ingesta_lotes` en `TempDir` + Axum *in-process* y `cucumber-rs`.
  - Verify: `cargo test --test api_ingesta_integration; cargo test --test bdd`

- [x] 7. **Verificación integral de calidad y compuertas**
  - Confirmar compilación limpia sin warnings, suite Rust completa, ausencia de `f32`/`f64` en `src/domain`/`src/db` y compuertas Unchained.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02` / `INV-DB-03`: Toda simulación `dry-run` y consulta de auditoría corre en `DbReader` (`query_only = ON`); toda escritura y commit de lote corre serializada en `DbWriter` (`BEGIN IMMEDIATE`, `WAL + FULL`), con tabla *append-only* `ingesta_lotes` (`idempotency_key` UUIDv4 `UNIQUE` + `payload_hash` SHA-256).
- `INV-MONEY-01` / `INV-MONEY-02`: Cero `f32`/`f64` en `src/domain/**`, `src/db/**` y contratos JSON de ingesta; cálculo opcional desde costo con `calcular_precio_cascada_half_up` (`MidpointAwayFromZero`).
- `INV-PERF-01`: Límites estrictos (`<= 1.000` filas / `<= 2 MiB`) y preservación de triggers `FTS5` y `estado`/`activo` en SQLite.
- `INV-SEC-01`: Endpoints `/api/v1/ingesta/*` y `/admin/tokens*` restringidos a `RequireAdmin` (`403` para `CAJA`/`VENDEDOR`), tokens persistidos como SHA-256 y revocados automáticamente por `erp-mini reset-admin`.
- Pirámide de tests: `<= 10%` UI E2E; cobertura principal en tests unitarios, de integración HTTP/DB y escenarios BDD `cucumber-rs`.
- `cargo clippy --all-targets -- -D warnings`, `cargo test` y `npx unchained check-invariants` pasan sin errores ni tests ignorados.
