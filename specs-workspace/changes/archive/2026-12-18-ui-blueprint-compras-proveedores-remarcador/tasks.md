# Tareas: `ui-blueprint-compras-proveedores-remarcador`

## Must-Be-True

- `/admin/compras`, `/admin/proveedores`, `/admin/remarcador` y `/admin/csv` renderizan bajo el App Shell `ADMIN` con gramática Blueprint Técnico (`.panel`, `.panel-head`, `.table-wrap` con `tabindex="0"` y `role="region"`, `.tech-table` con `scope="col"`, `.num` tabular y badges semánticos).
- `remarcador.html` y `csv.html` protegen la ejecución masiva con `<dialog id="dlg-confirmar-remarcador">` y `<dialog id="dlg-confirmar-csv">` con `aria-labelledby` y `hx-disabled-elt="this"`, sin `onsubmit` inline.
- `GET /admin/productos/{id}/comparador` mantiene respuesta JSON por defecto y devuelve un fragmento parcial Blueprint `.tech-table` ordenado por Costo Aterrizado cuando recibe `HX-Request: true`.
- `static/compras.js` mantiene aritmética entera sin `parseFloat(` (`no-parsefloat-static-js`) y borrador en `localStorage`.
- El rol `CAJA` recibe `403 Forbidden` en todas las rutas administrativas del módulo.
- `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npx unchained check-invariants` y `npx unchained lint specs-workspace/specs --corpus` pasan en verde.

## Checklist de Tareas (ATDD)

- [x] 1. **Migración Blueprint de `/admin/compras` y `static/compras.js` (`templates/admin/compras.html`, `static/compras.js`)**
  - Migrar encabezado, formulario de factura, leyenda de atajos y tabla de facturas a `.panel`, `.panel-head`, `.panel-body`, `.table-wrap` accesible, `.tech-table`, `.num` y macros `badge(...)`.
  - Alinear `renderGrid()` en `static/compras.js` con clases Blueprint sin introducir `parseFloat(`.
  - Verify: `cargo test rbac_compras_solo_admin_y_static_compras_js; npx unchained check-invariants`

- [x] 2. **Migración Blueprint de `/admin/proveedores` y comparador HTMX por Costo Aterrizado (`templates/admin/proveedores.html`, `templates/admin/comparador_fragment.html`, `src/web/compras_routes.rs`, `src/web/templates.rs`)**
  - Migrar `proveedores.html` a gramática Blueprint Técnico e incluir panel selector HTMX del comparador por Costo Aterrizado.
  - Extender `comparador_proveedores_handler` para responder fragmento HTML Blueprint ante `HX-Request: true` preservando JSON por defecto.
  - Verify: `cargo test compras`

- [x] 3. **Migración Blueprint de `/admin/remarcador` y `/admin/csv` con `<dialog>` nativo (`templates/admin/remarcador.html`, `templates/admin/remarcador_preview.html`, `templates/admin/csv.html`)**
  - Migrar tablas, formularios (`:user-valid`/`:user-invalid`) y badges a gramática Blueprint Técnico.
  - Unificar los modales a `<dialog id="dlg-confirmar-remarcador">` y `<dialog id="dlg-confirmar-csv">` con `aria-labelledby` y `hx-disabled-elt="this"`, removiendo `onsubmit` inline.
  - Verify: `cargo clippy --all-targets -- -D warnings`

- [x] 4. **Step definitions BDD y verificación integral (`tests/steps/web_ui_steps.rs`, `tests/steps/admin_sistema_steps.rs`)**
  - Agregar `"Proveedores"` en `web_ui_steps.rs`, los IDs `dlg-confirmar-remarcador` / `dlg-confirmar-csv` en `admin_sistema_steps.rs` y los pasos del comparador HTMX y RBAC de rutas.
  - Verify: `cargo test; npx unchained check-invariants; npx unchained lint specs-workspace/specs --corpus`
