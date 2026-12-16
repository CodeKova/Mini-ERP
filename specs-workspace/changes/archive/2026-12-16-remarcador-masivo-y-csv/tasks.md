# Tareas de Implementación: `remarcador-masivo-y-csv`

## Tasks

- [x] 1. **Migración SQLite v7 (`migrations/0007_remarcador_y_categorias.sql`, `src/db/migrations.rs`)**
  - Registrar `0007_remarcador_y_categorias` de forma idempotente en `src/db/migrations.rs`.
  - Agregar `productos.marca_id`, índices en `categorias(tipo)`, `productos(categoria_id)`, `productos(marca_id)`, triggers de validación `RUBRO`/`MARCA` y bloqueo `BEFORE DELETE ON categorias`, más tablas inmutables `remarcaciones` y `remarcacion_items`.
  - Verify: `cargo test --lib db::migrations`

- [x] 2. **Dominio monetario, categorías y remarcador (`src/domain/money.rs`, `src/domain/catalogo.rs`, `src/domain/remarcador.rs`, `src/domain/mod.rs`)**
  - Implementar `aplicar_remarcacion_bp_half_up`, `parsear_decimal_a_centavos` y `parsear_decimal_a_mili` con `rust_decimal` (cero `f32`/`f64`, rango `-5000..=30000` excluyendo `0`, Half-Up a centena).
  - Definir DTOs y errores tipados para `TipoCategoria`, asignación Rubro/Marca, `FiltroRemarcacion`, `RemarcacionPreview` y `RemarcacionConfirmada`.
  - Verify: `cargo test --lib domain::`

- [x] 3. **Dominio CSV (`Cargo.toml`, `src/domain/csv_bridge.rs`, `src/domain/mod.rs`)**
  - Agregar crate `csv = "1"` y feature `multipart` en `axum` dentro de `Cargo.toml`.
  - Implementar parser CSV con eliminación de BOM UTF-8, auto-detección `,`/`;`, validación por fila sin floats, detección de códigos duplicados en lote y sanitización anti-*CSV Formula Injection* (`sanitizar_celda_csv`).
  - Verify: `cargo test --lib domain::csv_bridge`

- [x] 4. **Repositorios de categorías y remarcador (`src/db/catalogo_repo.rs`, `src/db/remarcador_repo.rs`, `src/db/mod.rs`)**
  - Implementar `listar_categorias`, `crear_categoria`, `eliminar_categoria` (mapeando `CategoriaEnUso`) y `asignar_categorias_producto` (`CategoriaTipoIncompatible`).
  - Implementar `previsualizar_remarcacion` en `DbReader` (`query_only = ON`) con filtros combinables (`rubro_id`, `marca_id`, `proveedor_id`, `solo_activos`) y `confirmar_remarcacion` en `DbWriter` (`BEGIN IMMEDIATE`) con `idempotency_key` + `payload_hash`.
  - Verify: `cargo test --lib db::`

- [x] 5. **Repositorio de importación y exportación CSV (`src/db/csv_repo.rs`, `src/db/mod.rs`)**
  - Implementar `importar_catalogo_csv` en `DbWriter` (`BEGIN IMMEDIATE` todo-o-nada): upsert por código, creación de rubros/marcas faltantes, sincronización FTS5 vía `nombre_normalizado`, sin pisar `stock_mili` en existentes y registrando `stock_movimientos` en altas.
  - Implementar `exportar_catalogo_csv`, `exportar_ventas_csv` y `exportar_compras_csv` en `DbReader` con BOM UTF-8, `;` y filtros de fecha.
  - Verify: `cargo test --lib db::csv_repo`

- [x] 6. **Rutas HTTP `RequireAdmin` y plantillas MiniJinja (`src/web/catalogo_routes.rs`, `src/web/remarcador_routes.rs`, `src/web/csv_routes.rs`, `src/web/routes.rs`, `src/web/templates.rs`, `templates/admin/*`)**
  - Exponer endpoints `/admin/categorias*`, `/admin/remarcador*` (negociando `HX-Request` vs JSON) y `/admin/csv*` (subida `multipart`/`text/csv` y descargas `text/csv; charset=utf-8`) bajo `RequireAdmin`.
  - Crear vistas `templates/admin/categorias.html`, `remarcador.html`, `remarcador_preview.html` y `csv.html` usando tokens de `static/app.css`.
  - Verify: `cargo test --lib web::`

- [x] 7. **Suite de integración y escenarios BDD (`tests/remarcador_csv_integration.rs`, `tests/steps/remarcador_csv_steps.rs`, `tests/steps/mod.rs`)**
  - Cubrir la migración `0007`, flujo completo de categorías, remarcador masivo (preview/confirm/idempotencia/409/rango), importación CSV todo-o-nada, exportaciones CSV y RBAC en `TempDir` + Axum *in-process* y `cucumber-rs`.
  - Verify: `cargo test --test remarcador_csv_integration; cargo test --test bdd`

- [x] 8. **Verificación integral de calidad y compuertas**
  - Confirmar compilación limpia sin warnings, suite Rust completa, ausencia de `f32`/`f64` en `src/domain`/`src/db` y compuertas Unchained.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02` / `INV-DB-03`: Categorías, vista previa del remarcador y exportaciones CSV corren en `DbReader` (`query_only = ON`); confirmación del remarcador (con `idempotency_key` + `payload_hash`) e importación CSV corren serializadas en `DbWriter` (`BEGIN IMMEDIATE`, `WAL + FULL`).
- `INV-MONEY-01` / `INV-MONEY-02`: Cero `f32`/`f64` en `src/domain/**` y `src/db/**`; remarcación en `BasisPoints` (`-5000..=30000`, `!= 0`) con `rust_decimal` y redondeo Half-Up a centena (`MidpointAwayFromZero`).
- `INV-PERF-01`: Auditoría `remarcaciones`/`remarcacion_items` inmutable (*append-only*) y sincronización `FTS5` preservada en importación CSV.
- `INV-SEC-01`: Todas las rutas bajo `/admin/categorias*`, `/admin/remarcador*` y `/admin/csv*` protegidas por `RequireAdmin` (`403` para `CAJA`/`VENDEDOR`) y exportación CSV sanitizada contra *Formula Injection*.
- `cargo clippy --all-targets -- -D warnings`, `cargo test` y `npx unchained check-invariants` pasan sin errores ni tests ignorados.
