# Plan de Implementación: `admin-catalogo-codigos-tiempo-real`

## Tareas

1. **Dominio y parseo de unidades humanas para catálogo (`src/domain/catalogo.rs`)**
   - Definir `CrearProductoRapidoInput`, `ActualizarProductoCatalogoInput`, `EditarCodigoInput` y extender `ProductoConCodigos` con `stock_minimo_mili`, `rubro_id`, `rubro_nombre`, `marca_id`, `marca_nombre`.
   - Implementar parseo exacto sin floats (`rust_decimal` / `i64`) de precio en `$ ARS` y stock en `UN` (`* 1000`) o `g` (`1:1`).
   - **Verify:** `cargo test --lib domain::catalogo`

2. **Repositorio transaccional y búsqueda FTS5 en Admin (`src/db/catalogo_repo.rs`)**
   - Actualizar `listar_productos_con_codigos` para usar `productos_fts` (trigram) + coincidencia exacta en `producto_codigos`, devolviendo categorías y productos activos e inactivos (límite 200).
   - Implementar `crear_producto_rapido` (transacción atómica con `with_savepoint`, movimiento `ALTA_CATALOGO` y código inicial opcional), `actualizar_producto_catalogo` (registro de `AJUSTE_CATALOGO` en `stock_movimientos` ante delta de stock) y `editar_codigo_producto` (normalización, unicidad y disparo automático de `trg_producto_codigos_fts_update`).
   - **Verify:** `cargo test --lib db::catalogo_repo`

3. **Handlers HTTP, negociación HTMX vs JSON y render parcial (`src/web/catalogo_routes.rs`, `src/web/templates.rs`)**
   - Agregar rutas `POST /admin/productos`, `POST /admin/productos/{id}/actualizar`, `POST /admin/productos/{id}/codigos/{cid}/editar` bajo `RequireAdmin`.
   - Actualizar `admin_codigos_handler`, `agregar_codigo_handler` y `eliminar_codigo_handler` para negociar `HX-Request`: devolver parcial `_codigos_tabla.html` en búsqueda en vivo y `_codigos_row.html` + alerta OOB `#admin-codigos-feedback` + `HX-Trigger` en mutaciones, preservando JSON cuando no es HTMX.
   - **Verify:** `cargo test --lib web::catalogo_routes`

4. **Plantillas Blueprint Técnico y UX Modern Web Guidance (`templates/admin/codigos.html`, `_codigos_tabla.html`, `_codigos_row.html`, `static/`)**
   - Rediseñar `templates/admin/codigos.html` con `<search>` debounced (`hx-get`), `<dialog>` nativos para alta rápida de producto + código, edición en vivo de características (`nombre`, `precio`, `UN` vs `Por peso g`, `stock`, `stock_minimo`, `rubro`/`marca`, `activo`) y edición/desvinculación de códigos.
   - Verificar ausencia de `Mili-unidad`, `ctvs`, `Basis Points` y `parseFloat(`.
   - **Verify:** `npx unchained check-invariants`

5. **Escenarios BDD de aceptación y suite completa (`tests/steps/`)**
   - Implementar los step definitions BDD para `admin-catalogo-codigos-tiempo-real.feature` sobre SQLite real en `TempDir`.
   - **Verify:** `cargo test --test bdd`

## Must-Be-True

- `cargo clippy --all-targets -- -D warnings` pasa sin errores ni advertencias.
- `cargo test` pasa al 100% incluyendo todos los escenarios BDD nuevos y existentes.
- `npx unchained check-invariants` pasa en verde (`no-float-domain-db` y `no-parsefloat-static-js`).
- Ninguna mutación HTMX desde `/admin/codigos` devuelve JSON crudo ni emite `HX-Refresh: true` cuando corresponde re-render de fila/tabla.
- Toda creación, edición o desvinculación de producto/código mantiene `productos_fts` sincronizado atómicamente.
