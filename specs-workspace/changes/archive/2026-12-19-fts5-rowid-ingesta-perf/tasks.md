# Tareas de Reconciliación: `fts5-rowid-ingesta-perf`

## Tasks

- [x] 1. **Migración SQLite v13 (`migrations/0013_fts5_rowid_y_categorias_lower_idx.sql`, `src/db/migrations.rs`)**
  - Recrear los 6 triggers de `productos_fts` para operar por `rowid = producto_id`, ejecutar re-backfill idempotente sobre filas preexistentes y crear `idx_categorias_nombre_lower` sobre `categorias(LOWER(nombre))`.
  - Registrar la migración v13 en `src/db/migrations.rs` con test unitario de verificación de `rowid == producto_id`, uso de `idx_categorias_nombre_lower` en `EXPLAIN QUERY PLAN` y búsqueda FTS5 funcional.
  - Verify: `cargo test --lib db::migrations::tests::migracion_0013_usa_rowid_en_fts5_e_indice_lower_en_categorias`

- [x] 2. **Caché por transacción de categorías y regresión de ingesta (`src/db/ingesta_repo.rs`, `tests/api_ingesta_integration.rs`)**
  - Incorporar `cat_cache` en `ejecutar_en_tx` / `resolve_or_create_categoria` para evitar consultas repetidas sobre categorías ya resueltas dentro del mismo lote preservando la validación de tipo.
  - Agregar test de integración `ingesta_lotes_consecutivos_mantiene_fts5_y_rendimiento_estable` sobre 3 lotes consecutivos (1200 productos).
  - Verify: `cargo test --test api_ingesta_integration ingesta_lotes_consecutivos_mantiene_fts5_y_rendimiento_estable`

- [x] 3. **Especificación BDD reconciliada y validación de compuertas (`specs-workspace/changes/fts5-rowid-ingesta-perf/`, `tests/steps/api_ingesta_steps.rs`)**
  - Documentar los escenarios declarativos en `features/api-ingesta-datos.feature`, su `delta.yaml` v2 sobre `specs-workspace/specs/api-ingesta-datos.feature` y los step definitions correspondientes en `tests/steps/api_ingesta_steps.rs`.
  - Verify: `npx unchained lint --corpus specs-workspace/changes/fts5-rowid-ingesta-perf; npx unchained archive fts5-rowid-ingesta-perf --dry-run; npx unchained check-invariants`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02`: La migración v13 preserva `WAL + FULL`, mantiene `rowid == producto_id` en `productos_fts` para filas preexistentes y nuevas, y utiliza `idx_categorias_nombre_lower` en consultas `LOWER(nombre)`.
- `INV-PERF-01`: `cat_cache` reduce consultas redundantes por transacción en `ingesta_repo.rs` manteniendo el rechazo ante conflicto de tipo de categoría.
- `INV-MONEY-01`: Cero `f32`/`f64` en `src/domain/**` y `src/db/**`.
- Compuertas Unchained y suites Rust/BDD (`cargo clippy --all-targets -- -D warnings`, `cargo test`, `npx unchained lint --corpus`, `npx unchained archive fts5-rowid-ingesta-perf --dry-run`, `npx unchained check-invariants`) pasan en verde sin tests omitidos.
