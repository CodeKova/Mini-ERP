# Tareas: Design System y App Shell Web UI (`web-ui-design-system-y-shell`)

## Must-Be-True

- `static/app.css` define tokens `/professional` sin selectores `.badge-*` duplicados, cumple contraste WCAG 2.2 AA (`>= 4.5:1`) e incluye estados explícitos (`default`, `hover`, `focus-visible`, `active`, `disabled`, `loading`, `error`).
- Las fuentes locales `.woff2` (`Poppins` e `IBM Plex Mono`) se sirven desde `/static/fonts/*` mediante `include_bytes!` con `Cache-Control: public, max-age=31536000, immutable` y cero referencias a CDNs externos.
- `templates/base.html`, `templates/partials/shell.html` y `templates/components/macros.html` proveen un App Shell responsivo con navegación filtrada por rol (`vendedor`, `cajero`, `encargado`, `admin`), `aria-current="page"` y botón global `Cerrar sesión`.
- `POST /login` mantiene respuesta `200 OK` JSON para clientes API y emite `HX-Redirect` hacia la vista del rol cuando `HX-Request: true` está presente.
- `templates/login.html`, `templates/admin/dashboard.html`, `templates/admin/dashboard_kpis.html`, `templates/admin/alertas.html` y `templates/admin/backups.html` operan sobre el App Shell y las macros reutilizables (incluyendo `.table-wrap` en Backups).

## Tasks

- [x] **1. Empaquetar fuentes locales `.woff2` y consolidar `static/app.css`**
  - Incorporar archivos `.woff2` (subset latin) en `static/fonts/` para `Poppins` (400, 600, 700) e `IBM Plex Mono` (400, 600).
  - Registrar rutas `/static/fonts/*` en `src/web/routes.rs` con `include_bytes!`, `Content-Type: font/woff2` y `Cache-Control: public, max-age=31536000, immutable`.
  - Consolidar `static/app.css`: `@font-face` locales, eliminar `.badge-*` duplicados, ajustar contraste WCAG 2.2 AA en `.badge-warning` / `.alert-*`, agregar estados `.htmx-request`, `[aria-invalid="true"]`, `.field-error`, layout `.app-shell` responsivo y estilos `<dialog class="modal">`.
  - Verify: `cargo test web::routes::tests`

- [x] **2. Crear macros MiniJinja reutilizables y App Shell por rol**
  - Crear `templates/components/macros.html` (macros `btn`, `badge`, `alert`, `kpi_card`, `field_input`, `modal_dialog`).
  - Crear `templates/partials/shell.html` con navegación filtrada por rol (`vendedor`, `cajero`, `encargado`, `admin`), indicador `aria-current="page"` (`active_nav`) y formulario `POST /logout`.
  - Actualizar `templates/base.html` y `src/web/templates.rs` para registrar los nuevos templates/macros y propagar `active_nav`.
  - Verify: `cargo test web::templates`

- [x] **3. Actualizar flujo HTMX de Login/Logout y rediseñar `templates/login.html`**
  - En `src/web/routes.rs`, mantener `200 OK` JSON en `POST /login` y emitir `HX-Redirect` al panel del rol cuando llegue `HX-Request: true` (y fragmento HTML `.alert-danger` en error `401` si `HX-Request: true`).
  - Actualizar `POST /logout` para emitir `HX-Redirect: /login` (si `HX-Request: true`) o redirección `303` cuando corresponda sin romper tests existentes.
  - Rediseñar `templates/login.html` usando las macros y tokens `/professional`.
  - Verify: `cargo test auth`

- [x] **4. Migrar vistas gerenciales al App Shell y componentes base**
  - Actualizar `templates/admin/dashboard.html`, `templates/admin/dashboard_kpis.html`, `templates/admin/alertas.html` y `templates/admin/backups.html` eliminando headers/navs ad-hoc, usando el App Shell, macros y `.table-wrap` en la tabla de backups.
  - Verificar que las respuestas HTMX parciales (`GET /admin/panel?periodo=...` con `HX-Request: true`) devuelvan solo el fragmento `#kpi-container`.
  - Verify: `cargo test dashboard`

- [x] **5. Implementar tests BDD/integración y auditoría `/web-design-guidelines`**
  - Cablear los pasos Gherkin de `web-ui-design-system-y-shell.feature` en `tests/steps/` y verificar el corpus completo.
  - Ejecutar suite completa, `clippy` y compuertas Unchained.
  - Verify: `cargo test && cargo clippy --all-targets -- -D warnings && npx unchained check-invariants`
