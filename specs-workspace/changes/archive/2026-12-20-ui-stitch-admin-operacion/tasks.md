# Tasks: `ui-stitch-admin-operacion`

## Tasks

- [x] **T1 — Dominio y repositorio de Inventario (`src/domain/inventario.rs`, `src/db/inventario_repo.rs`)**
  - Implementar tipos enteros `i64` (`InventarioResumen`, `ProductoInventarioRow`, `MovimientoStockRow`, `AjusteStockInput`, `AjusteStockResult`, `InventarioError`) sin `f32`/`f64`.
  - Implementar lectura filtrada (`q` case-insensitive Unicode `es-AR`, `categoria_id`, `estado`) en `DbReader` (`query_only = ON`).
  - Implementar ajuste manual atómico (`SAVEPOINT`) en `DbWriter` validando `cantidad_mili != 0`, `motivo` (`3..=240` chars), producto existente, overflow check, `UPDATE productos`, `INSERT stock_movimientos` (`referencia_tipo = 'AJUSTE_MANUAL'`) e `INSERT admin_auditoria` (`INVENTARIO_AJUSTE_MANUAL`).
  - Agregar tests unitarios/integración incluyendo búsqueda no-ASCII `es-AR` (`Ñ`, `Á`, `É`) y verificación `EXPLAIN QUERY PLAN` para la lectura/alertas de stock.
  - Verify: `cargo test inventario`

- [x] **T2 — Rutas web y plantillas MiniJinja (`src/web/inventario_routes.rs`, `src/web/dashboard_routes.rs`, `src/web/templates.rs`, `src/web/mod.rs`, `src/web/routes.rs`)**
  - Registrar `GET /admin/inventario` y `POST /admin/inventario/ajustar` protegidas con `RequireAdmin` (`403` para `CAJA`, no autenticado rechazado), soportando HTML completo, HTMX (`HX-Request: true`) y JSON (`Accept: application/json`).
  - Extender `GET /admin/alertas` con filtro opcional `?tipo=todas|stock|rotacion|margen|backup` devolviendo `admin/_alertas_contenido.html` en HTMX sin romper JSON ni latencia `< 5 ms`.
  - Agregar enlace a `/admin/inventario` en `templates/layouts/admin.html` y registrar las nuevas plantillas en `src/web/templates.rs`.
  - Verify: `cargo test web::`

- [x] **T3 — Plantillas Ledger para las 5 pantallas ADMIN operativas**
  - Actualizar `templates/admin/dashboard.html` y `dashboard_kpis.html` con densidad y tokens **Mini-ERP Ledger**.
  - Migrar `templates/admin/alertas.html` (+ `_alertas_contenido.html`) a `layouts/admin.html` con barra de filtros HTMX y modal `<dialog>` nativo de reactivación.
  - Crear `templates/admin/inventario.html` y `_inventario_tabla.html` extendiendo `layouts/admin.html` con KPIs de stock, filtros HTMX, tabla de movimientos recientes y `<dialog>` de ajuste manual auditado.
  - Migrar `templates/admin/compras.html` y `templates/admin/proveedores.html` a `layouts/admin.html` preservando todos los IDs/atributos de `static/compras.js`, `static/proveedores-hid.js`, atajos `F2/F8/F9/Esc` y comparador de **Costo Aterrizado**.
  - Si se usan clases Tailwind nuevas no presentes en `static/stitch.css`, recompilar `static/stitch.css` offline manteniendo `node_modules/` fuera de git.
  - Verify: `cargo test --test bdd`

- [x] **T4 — Step definitions BDD en `tests/steps/` y verificación completa de invariantes**
  - Implementar los pasos nuevos de `features/ui-stitch-admin-operacion.feature` reutilizando pasos existentes de `web_ui_steps.rs` y `sqlite_steps.rs` sin debilitar aserciones existentes.
  - Ejecutar suite completa de tests, `clippy`, `lint` e invariantes del repositorio.
  - Verify: `npx unchained check-invariants`

## Must-Be-True

1. Las 5 rutas `/admin/panel`, `/admin/alertas`, `/admin/inventario`, `/admin/compras` y `/admin/proveedores` extienden `templates/layouts/admin.html`, incluyen `/static/stitch.css` y `/static/app.css`, y **no** contienen referencias a CDNs externos.
2. Un usuario `CAJA` recibe `403 Forbidden` en las 5 rutas y en `POST /admin/inventario/ajustar`.
3. `POST /admin/inventario/ajustar` actualiza `productos.stock_mili`, inserta en `stock_movimientos` (`referencia_tipo = 'AJUSTE_MANUAL'`) e inserta en `admin_auditoria` dentro de la misma transacción atómica, rechazando `cantidad_mili == 0` y motivo `< 3` caracteres con `422`.
4. La búsqueda HTMX en `/admin/inventario` encuentra `"Caño Ñandú Eléctrico Ávila"` al buscar `"caño ñandú eléctrico ávila"` (case-insensitive Unicode `es-AR`).
5. Los scripts `static/compras.js` y `static/proveedores-hid.js` conservan todos sus contratos DOM y atajos `F2/F8/F9/Esc`.
6. Cero ocurrencias de `f32`/`f64` en `src/domain/**` y `src/db/**`, cero `parseFloat(` en `static/*.js` propios, `cargo clippy --all-targets -- -D warnings` y `cargo test` en verde.
7. `EXPLAIN QUERY PLAN` sobre las consultas de alertas/inventario confirma que no se degrada `INV-PERF-01`.
