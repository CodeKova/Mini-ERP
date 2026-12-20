# Tareas: `ui-stitch-modulos-caja`

- [x] **T1 — Backend y plantilla dedicada de Arqueo Ciego (`GET /caja/arqueo`)**
  - Agregar `GET /caja/arqueo` (`RequireCaja`) en `src/web/caja_routes.rs` reutilizando datos de `caja_repo` sin exponer `saldo_teorico_centavos`, `diferencia_centavos`, costos, márgenes ni ganancias.
  - Crear `templates/caja/arqueo_ciego.html` extendiendo `templates/layouts/caja.html` (estética Stitch Ledger) y registrar el método de renderizado en `src/web/templates.rs`.
  - Mantener `GET /admin/caja/turnos/{id}/arqueo` (`RequireAdmin`) y `templates/caja/arqueo.html` sin regresiones.
  - Verify: `cargo test web::caja_routes`

- [x] **T2 — Consulta y endpoint HTMX de búsqueda de tickets en Devoluciones (`es-AR` Unicode)**
  - Agregar función de solo lectura en `src/db/devoluciones_repo.rs` (`buscar_tickets_para_devolucion`, `LIMIT 20`, búsqueda por ID exacto o nombre/documento de cliente insensible a mayúsculas con soporte Unicode `es-AR`: `Ñ`, `Á`, `É`, sin exponer costos ni márgenes).
  - Verificar con test unitario o `EXPLAIN QUERY PLAN` que la búsqueda por `venta_id` use índice primario (`SEARCH`) y la búsqueda por cliente devuelva coincidencias exactas para `"Peña Ñandú Ávila"` al buscar `"peña ñandú ávila"`.
  - Agregar `GET /caja/devoluciones/buscar-tickets` (`RequireCaja`) en `src/web/devoluciones_routes.rs` y parcial `templates/caja/_devoluciones_tickets.html`.
  - Verify: `cargo test devoluciones`

- [x] **T3 — Migración de `Mostrador POS`, `Clientes`, `Cuentas Corrientes`, `Devoluciones` y `Caja` a `layouts/caja.html`**
  - Actualizar `templates/pos/panel.html`, `templates/caja/clientes.html`, `templates/caja/cuentas_corrientes.html`, `templates/caja/devoluciones.html` y refinar `templates/caja/panel.html` para extender `layouts/caja.html` con la estructura visual **Mini-ERP Ledger** del export Stitch.
  - Preservar todos los `id`, `name`, `data-shortcut-*`, `data-modal-*`, `aria-live`, `hx-*` y scripts vanilla (`busqueda-hid.js`, `pedidos-pos.js`, `devoluciones.js`, `ui-shortcuts.js`), además de los contenedores accesibles `role="region" tabindex="0"` en tablas (`Modern Web Guidance: responsive-table`) y diálogos nativos `<dialog>` (`dialog`).
  - Reutilizar `static/stitch.css` y `static/app.css` offline (sin CDNs externos ni `node_modules/` en git). Si se agregan clases Tailwind nuevas, recompilar `static/stitch.css` offline.
  - Verify: `cargo check --all-targets`

- [x] **T4 — Step definitions BDD (`tests/steps/`) y verificación de no-regresión**
  - Implementar los nuevos step definitions reutilizando los existentes de `tests/steps/web_ui_steps.rs` (sin borrar ni debilitar aserciones previas).
  - Cubrir: las 6 rutas `CAJA`, RBAC estricto en `/caja/arqueo` y `/admin/caja/turnos/{id}/arqueo`, búsqueda HTMX Unicode `es-AR` (`Ñ`, `Á`, `É`) y ausencia de CDNs/costos/márgenes/ganancias.
  - Verify: `cargo test --test bdd`

- [x] **T5 — Compuertas finales de calidad e invariantes**
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants; npx unchained lint specs-workspace/changes/ui-stitch-modulos-caja --corpus`

## Must-Be-True

- Todas las rutas `CAJA` (`/caja/panel`, `/caja/arqueo`, `/pos/panel`, `/caja/clientes`, `/caja/cuentas-corrientes`, `/caja/devoluciones`) responden `200 OK` para rol `CAJA` y extienden `templates/layouts/caja.html`.
- Ninguna respuesta HTML ni parcial HTMX de `CAJA` (incluyendo `/caja/arqueo` y `/caja/devoluciones/buscar-tickets`) contiene `saldo_teorico`, `diferencia_centavos`, costos, márgenes, ganancias ni enlaces `/admin/*`.
- `GET /admin/caja/turnos/{id}/arqueo` responde `403 Forbidden` a rol `CAJA` y `200 OK` a rol `ADMIN`.
- Búsqueda HTMX en `/caja/devoluciones/buscar-tickets?q=pe%C3%B1a%20%C3%B1and%C3%BA%20%C3%A1vila` encuentra el ticket del cliente `"Peña Ñandú Ávila"` (caso no-ASCII `es-AR`).
- Verificación `EXPLAIN QUERY PLAN` de la consulta de tickets por `id` confirma uso de índice primario (`SEARCH`) sin escaneo completo de tabla.
- Cero ocurrencias de `f32`/`f64` en `src/domain/**` y `src/db/**`, cero `parseFloat(` en `static/*.js`, cero CDNs externos en templates/CSS y `node_modules/` fuera de git.
- Todos los atajos de teclado (`Alt+1..5`, `F2`, `F4`, `F6`, `F8`, `F9`, `?`, `Esc`, `T`) y la captura USB HID permanecen operativos.
