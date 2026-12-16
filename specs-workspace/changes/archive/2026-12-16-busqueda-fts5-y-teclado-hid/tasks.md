# Tareas de Implementación: `busqueda-fts5-y-teclado-hid`

## Tasks

- [x] 1. **Migración SQLite v6 (`migrations/0006_busqueda_fts5_y_codigos.sql`, `src/db/migrations.rs`)**
  - Registrar la migración `0006_busqueda_fts5_y_codigos` de forma idempotente en `src/db/migrations.rs`.
  - Crear índice `idx_producto_codigos_producto_id ON producto_codigos(producto_id)`, triggers de sincronización sobre `productos` y `producto_codigos` para mantener 1 fila por producto en `productos_fts`, y backfill inicial.
  - Verify: `cargo test --lib db::migrations`

- [x] 2. **Configuración HID y dominio de catálogo (`src/config.rs`, `src/domain/catalogo.rs`, `src/domain/mod.rs`)**
  - Agregar `hid_max_interval_ms` (default `65`, env `ERP_HID_MAX_INTERVAL_MS`) en `Config`.
  - Implementar `normalizar_texto_busqueda` (sin tildes y `ñ -> n`), `normalizar_y_validar_codigo` (`trim` + mayúsculas, `<= 64`, `EAN13` de 13 dígitos), DTOs y `CatalogoError`.
  - Verify: `cargo test --lib domain::catalogo`

- [x] 3. **Repositorio de búsqueda FTS5 y códigos (`src/db/catalogo_repo.rs`, `src/db/mod.rs`)**
  - Implementar en `DbReader` (`query_only = ON`) `buscar_productos` (match exacto prioritario, fallback `LIKE` para `< 3` chars, `productos_fts MATCH` con escape seguro de tokens y ranking `bm25`), `buscar_por_codigo_exacto` (filtrando `activo = 1`) y `listar_productos_con_codigos`.
  - Implementar en `DbWriter` (`BEGIN IMMEDIATE`) `agregar_codigo_producto` (retornando `CodigoDuplicado` con dueño ante conflicto `UNIQUE`) y `eliminar_codigo_producto`.
  - Verify: `cargo test --lib db::catalogo_repo`

- [x] 4. **Rutas HTTP, negociación HTMX/JSON y RBAC (`src/web/catalogo_routes.rs`, `src/web/routes.rs`, `src/web/mod.rs`)**
  - Exponer `GET /pos/productos/buscar` y `GET /pos/productos/codigo/{codigo}` bajo `RequirePos` negociando `HX-Request: true` vs JSON.
  - Exponer `GET /admin/codigos`, `POST /admin/productos/{id}/codigos` y `DELETE /admin/productos/{id}/codigos/{codigo_id}` bajo `RequireAdmin`, mapeando `404`, `409`, `422` y `503`.
  - Verify: `cargo test --lib web::`

- [x] 5. **Plantillas MiniJinja y sistema de diseño (`templates/pos/buscar_resultados.html`, `templates/admin/codigos.html`, `templates/pos/panel.html`, `templates/caja/panel.html`, `src/web/templates.rs`, `static/app.css`)**
  - Agregar fragmentos y vistas siguiendo tokens de `static/app.css` (`#FECE14`/`#000000`, `.data-table`, `.num`, `.mono`, `.badge`, `.alert`, targets `>= 44px`, `aria-live="polite"`), leyenda `<kbd>` y atributo `data-hid-max-interval-ms`.
  - Verify: `cargo test --lib web::`

- [x] 6. **Isla JS Vanilla HID/atajos y tests deterministas Node (`static/busqueda-hid.js`, `static/pedidos-pos.js`, `tests/js/busqueda-hid.test.js`)**
  - Implementar máquina de estados pura `createHidStateMachine` (`65 ms` configurable + `localStorage`, ráfaga `>= 4` + `Enter`, protección de inputs, atajos `F2`/`F4`/`F9`/`Esc`) y carrito en memoria (`+1000` `Mili-unidad` en no fraccionados, foco `F4` en fraccionados).
  - Cubrir la máquina de estados con `node --test` usando reloj simulado sin dependencias externas.
  - Verify: `node --test tests/js/busqueda-hid.test.js`

- [x] 7. **Suite de integración y escenarios BDD (`tests/busqueda_hid_integration.rs`, `tests/steps/catalogo_steps.rs`, `tests/steps/mod.rs`)**
  - Cubrir los escenarios de `busqueda-fts5-y-teclado-hid.feature` sobre `Database::open` en `TempDir` real y router Axum *in-process*.
  - Verify: `cargo test --test busqueda_hid_integration`

- [x] 8. **Verificación integral de calidad y compuertas**
  - Confirmar compilación limpia sin warnings, suite Rust completa, tests JS y compuertas Unchained.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; node --test tests/js/busqueda-hid.test.js`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02`: Toda lectura de búsqueda y lookup corre en `DbReader` (`query_only = ON`) y toda mutación de `producto_codigos` corre serializada en `DbWriter` (`BEGIN IMMEDIATE`, `WAL`, `synchronous = FULL`).
- `INV-MONEY-01`: Precios en centavos `i64` y cantidades/stock en `Mili-unidad` (`1000` por unidad base), cero `f32`/`f64`.
- `INV-PERF-01`: Búsqueda limitada a `20` resultados, 1 fila en `productos_fts` por producto mantenida por triggers y sin frameworks JS pesados en el cliente.
- `INV-SEC-01`: Mostrador (`RequirePos`) filtra `activo = 1`; gestión de `producto_codigos` e inactivos restringida a `RequireAdmin` (`ADMIN`) en backend.
- Sistema de diseño `static/app.css`: Fragmentos HTML y controles con targets `>= 44px`, `:focus-visible`, `aria-live="polite"` y `.num`/`.mono`.
- `cargo clippy --all-targets -- -D warnings`, `cargo test` y `node --test tests/js/busqueda-hid.test.js` pasan sin errores ni tests ignorados.
