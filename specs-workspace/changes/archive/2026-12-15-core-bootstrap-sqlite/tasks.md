# Tareas de Implementación: `core-bootstrap-sqlite`

## Tasks

- [x] 1. **Bootstrap de `Cargo.toml` y configuración base (`src/config.rs`, `src/cli.rs`, `src/main.rs`)**
  - Inicializar el proyecto Rust `erp-mini` con dependencias (`axum`, `tokio`, `minijinja`, `rusqlite` `bundled` + `fts5`, `r2d2`, `r2d2_sqlite`, `rust_decimal`, `argon2`, `sha2`, `rand`, `base64`, `clap`, `thiserror`, `tracing`, y dev-dependencies `cucumber`, `tempfile`, `tower`, `http-body-util`).
  - Implementar `Config` (`ERP_DB_PATH`, `ERP_BIND_ADDR`, `ERP_COOKIE_SECURE`, `ERP_BUSY_TIMEOUT_MS`, `ERP_SESSION_TTL_HOURS`) y parsing CLI (`serve`, `reset-admin`).
  - Verify: `cargo check --all-targets`

- [x] 2. **Módulo de aritmética monetaria y de stock (`src/domain/money.rs`)**
  - Definir `Centavos(i64)`, `BasisPoints(i64)`, `MiliUnidades(i64)` y `redondear_centena_half_up` usando `rust_decimal` (`RoundingStrategy::MidpointAwayFromZero`) sin ningún `f32`/`f64`.
  - Agregar tests unitarios de redondeo Half-Up (`4850 -> 4900`, `4849 -> 4800`), cálculos con `Mili-unidad` + `Basis Points` y rechazo de *overflow*.
  - Verify: `cargo test --lib domain::money`

- [x] 3. **Capa SQLite con escritor único serializado y pool de lectura (`src/db/mod.rs`, `writer.rs`, `reader.rs`)**
  - Validar en arranque `sqlite_version() >= 3.51.3` y soporte `FTS5` (*fail-fast*).
  - Configurar y re-verificar `PRAGMA journal_mode = WAL;`, `PRAGMA synchronous = FULL;`, `PRAGMA foreign_keys = ON;` y `PRAGMA busy_timeout`.
  - Implementar actor escritor único (`BEGIN IMMEDIATE`) con timeout mapeado a `DbError::WriterBusyTimeout` y pool de lectura separado (`PRAGMA query_only = ON`).
  - Verify: `cargo test --lib db::`

- [x] 4. **Migración fundacional v1 (`migrations/0001_init.sql`, `src/db/migrations.rs`)**
  - Escribir `0001_init.sql` con `schema_migrations` y todas las tablas de §4 de `source_of_truth.md` (FKs, `UNIQUE`, `idempotency_key`, `productos_fts` FTS5 trigram).
  - Implementar ejecutor idempotente dentro del escritor único.
  - Verify: `cargo test --lib db::migrations`

- [x] 5. **Seguridad `Argon2id`, sesiones, RBAC y CLI `reset-admin` (`src/auth/`, `src/cli.rs`)**
  - Implementar hashing/verificación `Argon2id` para contraseñas y `pin_supervisor_hash`.
  - Implementar emisión, validación por reloj del servidor y revocación de sesiones en `sesiones`, más políticas RBAC (`ADMIN`, `CAJA`, `VENDEDOR`).
  - Implementar subcomando `erp-mini reset-admin` para alta/reseteo del `ADMIN` con revocación de sesiones previas.
  - Verify: `cargo test --lib auth::`

- [x] 6. **Servidor Axum, MiniJinja y HTMX local (`src/web/`, `templates/`, `static/htmx.min.js`)**
  - Incorporar `htmx.min.js` local (sin CDN externo) y plantillas MiniJinja (`base.html`, `login.html`, `dashboard_placeholder.html`).
  - Exponer rutas `/health`, `/login`, `/logout`, `/admin/*`, `/caja/*`, `/pos/*` con middleware RBAC, cookie `HttpOnly` + `SameSite=Lax` + `ERP_COOKIE_SECURE` y mapeo `503` para `WriterBusyTimeout`.
  - Verify: `cargo test --lib web::`

- [x] 7. **Harness BDD `cucumber-rs` sobre disco temporal (`tests/bdd.rs`, `tests/steps/**/*.rs`)**
  - Implementar pasos en `tests/steps/` ejecutando los 3 `.feature` contra Axum *in-process* (`tower::ServiceExt`) y `tempfile::TempDir` real (sin `:memory:`).
  - Verify: `cargo test --test bdd`

- [x] 8. **Verificación integral de calidad y linter Rust**
  - Verificar compilación limpia sin warnings ni código muerto en todo el workspace.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test`

## Must-Be-True

- `INV-DB-01`: Todo arranque confirma `sqlite_version() >= 3.51.3`, `FTS5` habilitado, `PRAGMA journal_mode = WAL;` y `PRAGMA synchronous = FULL;` (*fail-fast* si no se cumplen).
- `INV-DB-02`: Todas las escrituras pasan por el escritor único serializado (`BEGIN IMMEDIATE`) y el pool de lectura opera con `PRAGMA query_only = ON;` rechazando cualquier mutación.
- `INV-DB-03`: El esquema `0001_init.sql` define índices `UNIQUE` en `idempotency_key` para tablas monetarias (`ventas`, `devoluciones`, `cc_movimientos`, `facturas_compra`).
- `INV-MONEY-01` / `INV-MONEY-02`: Cero tipos `f32`/`f64` en `src/domain/money.rs`; redondeo a la centena usa `RoundingStrategy::MidpointAwayFromZero` (`4850 -> 4900`).
- `INV-SEC-01`: Instalación limpia sin credenciales por defecto; contraseñas y `PIN` hasheados con `Argon2id`; RBAC (`ADMIN`, `CAJA`, `VENDEDOR`) y expiración de sesión validados en backend.
- Los escenarios BDD corren sobre archivos SQLite reales en `tempfile::TempDir` (nunca `:memory:`).
- `cargo clippy --all-targets -- -D warnings` y `cargo test` pasan sin errores ni tests ignorados.
