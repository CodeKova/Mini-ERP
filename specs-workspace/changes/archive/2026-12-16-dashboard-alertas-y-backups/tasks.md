# Tareas de Implementación: `dashboard-alertas-y-backups`

## Tasks

- [x] 1. **Migración SQLite v8 (`migrations/0008_dashboard_alertas_y_backups.sql`, `src/db/migrations.rs`)**
  - Registrar `0008_dashboard_alertas_y_backups` de forma idempotente en `src/db/migrations.rs`.
  - Agregar `productos.estado` (`ACTIVO`, `SIN_ROTACION`, `INACTIVO`) con backfill y triggers de sincronización invariante con `activo`.
  - Agregar `config_comercio.dias_sin_rotacion` (default `90`) y `desvio_margen_alerta_bp` (default `500`), crear tabla inmutable `backup_historial` (triggers `BEFORE UPDATE`/`BEFORE DELETE`) e índices dedicados para alertas y KPIs `< 5 ms`.
  - Verify: `cargo test --lib db::migrations`

- [x] 2. **Dominio de dashboard, alertas y máquina de estados (`src/domain/dashboard.rs`, `src/domain/mod.rs`)**
  - Definir `PeriodoDashboard` (`Hoy`, `Ultimos7Dias`, `MesActual`), `DashboardResumen` (6 indicadores en `i64` centavos), `AlertaItem`/`AlertasResumen` y `EstadoProducto` (`ACTIVO`, `SIN_ROTACION`, `INACTIVO`).
  - Implementar cálculo de margen bruto estimado y desvío de margen respecto a `ganancia_objetivo_bp` usando `rust_decimal` y `RoundingStrategy::MidpointAwayFromZero` (cero `f32`/`f64`).
  - Verify: `cargo test --lib domain::dashboard`

- [x] 3. **Dominio de backups 3-2-1 y retención GFS (`src/domain/backups.rs`, `src/domain/mod.rs`, `src/config.rs`)**
  - Agregar variables de entorno `ERP_BACKUP_DIR`, `ERP_BACKUP_EXTERNAL_DIR`, `ERP_BACKUP_SCHEDULE_HOUR`, `ERP_BACKUP_RETENTION_DAILY` (`7`), `ERP_BACKUP_RETENTION_WEEKLY` (`4`) y `ERP_BACKUP_RETENTION_MONTHLY` (`12`) en `src/config.rs`.
  - Definir `OrigenBackup`, `EstadoBackup`, `BackupResultado` y algoritmo puro de poda GFS `7d / 4s / 12m`.
  - Verify: `cargo test --lib domain::backups`

- [x] 4. **Repositorio de dashboard, alertas `< 5 ms` y transición de estados (`src/db/dashboard_repo.rs`, `src/db/compras_repo.rs`, `src/db/ventas_repo.rs`, `src/db/mod.rs`)**
  - Implementar en `DbReader` (`query_only = ON`) la consulta de los 6 KPIs por período y la consulta indexada de alertas en `< 5 ms` (stock negativo, stock bajo respetando `stock_minimo = 0`, `SIN_ROTACION`, transferencias `PENDIENTE`, desvío de margen y último estado de backup).
  - Implementar `evaluar_transiciones_estado` y `reactivar_producto_manual` en `DbWriter`, más reactivación automática a `ACTIVO` en `compras_repo.rs` (nueva compra) y `ventas_repo.rs` (venta de artículo `SIN_ROTACION`).
  - Verify: `cargo test --lib db::dashboard_repo`

- [x] 5. **Repositorio de backups `VACUUM INTO`, CLI y scheduler (`src/db/backup_repo.rs`, `src/cli.rs`, `src/main.rs`)**
  - Implementar `BackupCoordinator` con exclusión mutua (`try_lock` -> conflicto de concurrencia), conexión snapshot dedicada en el mismo proceso OS (fuera de `DbWriter`) ejecutando `VACUUM INTO` hacia `.tmp`, validación aislada (`PRAGMA integrity_check;`, `PRAGMA foreign_key_check;`, `COUNT(ventas) >= ultimo_backup_ok`), rename atómico, poda GFS, copia opcional a `ERP_BACKUP_EXTERNAL_DIR` (`COPIA_EXTERNA_PENDIENTE` si falla) y auditoría en `backup_historial` vía `DbWriter`.
  - Agregar subcomando CLI `erp-mini backup` en `src/cli.rs` y tarea scheduler diaria en `erp-mini serve` (`src/main.rs`).
  - Verify: `cargo test --lib db::backup_repo`

- [x] 6. **Rutas HTTP `RequireAdmin` y plantillas MiniJinja `/professional` (`src/web/dashboard_routes.rs`, `src/web/routes.rs`, `src/web/templates.rs`, `templates/admin/*`)**
  - Reemplazar el placeholder de `GET /admin/panel` (con filtro `?periodo=hoy|7d|mes`, soporte `HX-Request` y JSON) y exponer `GET /admin/alertas`, `POST /admin/productos/evaluar-estados`, `POST /admin/productos/{id}/reactivar`, `GET /admin/backups` y `POST /admin/backups/ejecutar` (`409 Conflict` ante concurrencia), todos bajo `RequireAdmin`.
  - Crear `templates/admin/dashboard.html`, `alertas.html` y `backups.html` siguiendo tokens de `static/app.css` (`/professional`, `.num` tabular, contraste AA, targets `44px`).
  - Verify: `cargo test --lib web::`

- [x] 7. **Suite de integración y escenarios BDD (`tests/dashboard_backups_integration.rs`, `tests/steps/dashboard_backups_steps.rs`, `tests/steps/mod.rs`)**
  - Implementar pruebas de integración reales en `TempDir` + Axum *in-process* (6 KPIs, ventanas temporales, latencia `< 5 ms` verificada con catálogo poblado, transiciones de estado + FTS5, `VACUUM INTO` sin bloquear `DbWriter`, falla de integridad/conteo, GFS, concurrencia `409` y RBAC) y conectar todos los pasos en `cucumber-rs`.
  - Verify: `cargo test --test dashboard_backups_integration; cargo test --test bdd`

- [x] 8. **Verificación integral de calidad y compuertas**
  - Confirmar compilación sin warnings, suite Rust completa, ausencia de `f32`/`f64` en `src/domain/**` y `src/db/**`, y compuertas Unchained.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02`: El dashboard y alertas corren exclusivamente en `DbReader` (`query_only = ON`); `VACUUM INTO` corre en conexión snapshot dedicada dentro del mismo proceso OS sin bloquear `DbWriter`, validando `PRAGMA integrity_check;`, `PRAGMA foreign_key_check;` y conteo no decreciente de ventas en conexión aislada, con auditoría *append-only* en `backup_historial`.
- `INV-MONEY-01` / `INV-MONEY-02`: Cero `f32`/`f64` en `src/domain/**` y `src/db/**`; cálculos de KPIs, margen bruto y desvíos en `i64` + `rust_decimal` con `MidpointAwayFromZero`.
- `INV-PERF-01`: Las consultas de alertas operativas utilizan índices dedicados en `0008` y se resuelven en `< 5 ms`.
- `INV-SEC-01`: Todas las rutas `/admin/panel`, `/admin/alertas`, `/admin/productos/*` y `/admin/backups*` exigen `RequireAdmin` (`403` para `CAJA` y `VENDEDOR`).
- `cargo clippy --all-targets -- -D warnings`, `cargo test` y `npx unchained check-invariants` pasan en verde sin tests ignorados.
