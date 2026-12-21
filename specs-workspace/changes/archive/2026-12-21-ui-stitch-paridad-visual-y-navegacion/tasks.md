# Tareas de Implementación: `ui-stitch-paridad-visual-y-navegacion`

> **Orden ATDD:** `T1`–`T7` ya fueron completadas en la primera iteración (NO borrar ni desmarcar). `T8`–`T14` amplían el cambio para cerrar las brechas reales de paridad visual contra las 15 pantallas de `stitch_professional_erp_frontend_interface/` y `mini_erp_design_system.md`.

- [x] **T1 — Step definitions BDD de paridad visual y navegación RBAC:** Crear `tests/steps/ui_stitch_paridad_steps.rs` (y registrar en `tests/steps/mod.rs` si corresponde) cubriendo los pasos nuevos de `features/ui-stitch-paridad-visual-y-navegacion.feature` (enlace de regreso a `/admin/panel` solo para `ADMIN`, ausencia en `CAJA`, verificación de 5 vistas migradas sin `base.html`, arqueo administrativo con `turno_id` real, surfaces tonales en vistas `CAJA`, utilidades completas en `static/stitch.css` sin colisión de `static/app.css`).
  - Verify: `cargo test --no-run`

- [x] **T2 — Compilación Tailwind CSS v3 offline-first y reconciliación de `static/app.css`:**
  - Crear `package.json` (`devDependencies: { "tailwindcss": "^3.4.17" }`), `tailwind.config.js` con los tokens exactos de **Plano Nocturno** (`#081425`, `#040E1F`, `#111C2D`, `#152031`, `#1F2A3C`, `#2A3548`, `#3A485C`, `#B4C5FF`, `#93CCFF`, `#D8E3FB`) y **Papel Técnico** (`#FFF8F5`, `#FFFFFF`, `#FAF2EE`, `#F4ECE8`, `#760009`, `#1D4ED8`, `#1E1B19`, `#E1BFBB`), `assets/stitch.input.css` (incluyendo keyframes, `prefers-reduced-motion`, tokens `:root` y `scrollbar-color` con fallback `@supports not`) y agregar `/node_modules/` a `.gitignore`.
  - Instalar Tailwind localmente y compilar `static/stitch.css` escaneando `templates/**/*.html` y `static/**/*.js` sin CDNs externos.
  - Reconciliar `static/app.css` envolviendo/acotando sus overrides de superficies para que no pisen las utilidades tonales de `static/stitch.css`, manteniendo `@media print`, `@supports not`, `:focus-visible` y cero `color-mix(in oklch)`.
  - Verify: `npm run build:css` (o `npx tailwindcss -i assets/stitch.input.css -o static/stitch.css --minify`) y `npx unchained check-invariants`

- [x] **T3 — Navegación RBAC bidireccional en `templates/layouts/caja.html`:**
  - Mostrar enlace **"← Volver a Consola Admin"** (`/admin/panel`) en el sidebar (y acceso rápido opcional en topbar) únicamente cuando `(rol | default("") | lower) == "admin"`.
  - Confirmar que cuando `rol == "CAJA"` no exista ningún enlace ni referencia `/admin/*` en el HTML renderizado.
  - Verify: `cargo test --test bdd -- --name "Consola Admin"`

- [x] **T4 — Migrar las 5 vistas residuales de `base.html` a `layouts/admin.html`:**
  - Migrar `templates/admin/categorias.html`, `templates/admin/pedidos_papelera.html`, `templates/admin/csv.html`, `templates/admin/tokens.html` y `templates/caja/arqueo.html` a `{% extends "layouts/admin.html" %}` con markup **Mini-ERP Ledger**.
  - Actualizar `render_arqueo_admin` en `src/web/templates.rs` y su caller en `src/web/caja_routes.rs` para pasar `username`, `rol` y `active_nav: "caja"` desde `RequireAdmin(user)`.
  - Verify: `cargo test --test bdd -- --name "residuales"` y `cargo test --test bdd -- --name "arqueo administrativo"`

- [x] **T5 — Rediseñar el markup de las 5 vistas `CAJA` según Stitch:**
  - Rediseñar `templates/pos/panel.html` (layout split asimétrico `1.55fr / 1fr`, buscador HID + carrito + resumen cobro directo), `templates/caja/panel.html` (KPIs tonales, buscador HID, tabla compacta cola POS), `templates/caja/clientes.html`, `templates/caja/cuentas_corrientes.html` y `templates/caja/devoluciones.html`.
  - Preservar 100% de IDs DOM, atributos `hx-*`, `data-shortcut-*`, `data-hid-*`, scripts JS y formato `i64` `es-AR` (`tabular-nums`).
  - Recompilar `static/stitch.css` tras finalizar los cambios de markup.
  - Verify: `npm run build:css` y `cargo test --test bdd -- --name "vistas operativas de CAJA"`

- [x] **T6 — Alinear vistas `ADMIN` residuales al diseño tonal Stitch:**
  - Revisar y alinear contenedores, encabezados, tablas compactas y tipografía `tabular-nums` en `templates/admin/*.html` (`dashboard.html`, `dashboard_kpis.html`, `alertas.html`, `inventario.html`, `compras.html`, `proveedores.html`, `remarcador.html`, `codigos.html`, `medios_pago.html`, `backups.html`, `sistema.html` y parciales `_*.html`).
  - Recompilar `static/stitch.css` para incluir todas las utilidades escaneadas.
  - Verify: `npm run build:css`

- [x] **T7 — Verificación integral de regresiones, clippy e invariantes:**
  - Verificar `cargo clippy --all-targets -- -D warnings`, `cargo test` y `npx unchained check-invariants` (incluyendo `no-float-domain-db` y `no-parsefloat-static-js`).
  - Confirmar en `tests/steps/web_ui_steps.rs` cero violaciones WCAG AA y cero CDNs externos.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

- [x] **T8 — Higiene `.gitignore` y paridad completa de tokens en `tailwind.config.js` / `assets/stitch.input.css`:**
  - Agregar `/stitch_professional_erp_frontend_interface/` a `.gitignore`.
  - Completar en `tailwind.config.js` los 25 colores faltantes de `mini_erp_design_system.md` (`primary-container`, `secondary-container`, `tertiary*`, `error-container`, `on-success-container`, `on-warning-container`, `surface-dim`, `surface-bright`, `surface-variant`, `inverse-*`) y la escala de radios (`xs: 4px`, `sm: 6px`, `DEFAULT: 8px`, `md: 10px`, `lg: 12px`).
  - Verificar en `assets/stitch.input.css` las utilidades de badge semántico, densidad de tabla (`32px`–`36px` por fila), bordes finos `1px` y `role="region"` scrollable. Mantener fuentes `.woff2` locales existentes (cero CDNs).
  - Verify: `npm run build:css` y `git status --ignored -s stitch_professional_erp_frontend_interface/`

- [x] **T9 — Paridad de shells (`layouts/admin.html`, `layouts/caja.html`) y `templates/login.html`:**
  - Ajustar `templates/layouts/admin.html` y `templates/layouts/caja.html` (sidebar `220px`, topbar `48px`, bordes `1px`, estado activo con **Cian Acero** / **Azul Tinta**, enlaces y accesos rápidos sin exponer `/admin/*` a `CAJA`).
  - Alinear `templates/login.html` con `acceso_al_sistema_login/code.html` (split técnico de branding + tarjeta Ledger, badges de estado, `tabular-nums`, cero CDNs).
  - Verify: `npm run build:css` y `cargo test --test bdd -- --name "Consola Admin"`

- [x] **T10 — Paridad visual completa de Consola Gerencial, Alertas, Inventario y Extras `ADMIN`:**
  - Alinear `templates/admin/dashboard.html` + `templates/admin/dashboard_kpis.html` (grilla `grid-cols-12`, KPIs tonales diferenciando dinero real vs devengado, tabla compacta `tabular-nums`), `templates/admin/alertas.html` (badges de severidad y lista/tabla compacta Ledger), `templates/admin/inventario.html` (barra `<search>`, filtros `grid-cols-3`, tabla densa con `Mili-unidad`), y pulir `categorias.html`, `pedidos_papelera.html`, `csv.html` y `tokens.html` eliminando clases legacy residuales.
  - Preservar 100% de IDs, `hx-*`, `data-shortcut-*`, `data-hid-*`.
  - Verify: `npm run build:css`

- [x] **T11 — Paridad visual completa de Compras, Proveedores, Remarcador y Códigos SKU:**
  - Alinear `templates/admin/compras.html` (`grid-cols-12`, `Costo Aterrizado` `tabular-nums`), `templates/admin/proveedores.html` (`<search>`, tabla compacta, **corregir `<h1>` duplicado en `<dialog>` a `<h2>`**), `templates/admin/remarcador.html` (`grid-cols-12` + tabla preview `tabular-nums`) y `templates/admin/codigos.html` (buscador HID, tabla densa SKU/EAN-13 monoespaciada `tabular-nums`, 4 `<dialog>` tonales).
  - Preservar 100% de IDs, `hx-*`, `data-shortcut-*`, `data-hid-*`.
  - Verify: `npm run build:css`

- [x] **T12 — Paridad visual completa de Medios de Pago, Backups 3-2-1 y Sistema/Usuarios:**
  - Alinear `templates/admin/medios_pago.html` (tabla compacta `Basis Points` `tabular-nums`), `templates/admin/backups.html` (tarjetas KPI `grid-cols-3`, tabla de snapshots `tabular-nums`) y `templates/admin/sistema.html` (grilla `grid-cols-12` de métricas/invariantes, tablas tonales de usuarios/RBAC/PIN/sesiones, `<dialog>` tonales).
  - Verify: `npm run build:css` y `cargo test --test bdd -- --name "vistas administrativas"`

- [x] **T13 — Paridad visual completa de vistas `CAJA` y `caja/arqueo_ciego.html`:**
  - Migrar `templates/caja/arqueo_ciego.html` completamente al markup tonal **Mini-ERP Ledger** (`tabular-nums`, tarjetas de conteo, **corregir `<h1>` duplicado en `<dialog>` a `<h2>`**).
  - Eliminar clases legacy residuales y completar paridad visual en `templates/pos/panel.html` (**corregir `<h1>` duplicado en `<dialog>` a `<h2>`**), `templates/caja/panel.html`, `templates/caja/arqueo.html`, `templates/caja/clientes.html`, `templates/caja/cuentas_corrientes.html` y `templates/caja/devoluciones.html` (tablas con `role="region"` + `tabindex="0"` + `overflow-x-auto` + `aria-label`).
  - Reconciliar cualquier selector residual en `static/app.css` y recompilar `static/stitch.css`.
  - Verify: `npm run build:css` y `cargo test --test bdd -- --name "vistas operativas de CAJA"`

- [x] **T14 — Verificación final integral (paridad, WCAG, clippy, suite BDD e invariantes):**
  - Ejecutar `npm run build:css`, `cargo clippy --all-targets -- -D warnings`, `cargo test` y `npx unchained check-invariants`.
  - Confirmar cero `<h1>` duplicados en `templates/`, cero CDNs externos y cero regresiones de `static/app.css`.
  - Verify: `npm run build:css; cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

## Must-Be-True

- `/stitch_professional_erp_frontend_interface/` está ignorado en `.gitignore` y no se agrega ningún archivo HTML con CDN al repositorio.
- `ADMIN` en `/caja/panel` y `/pos/panel` visualiza un enlace funcional **"← Volver a Consola Admin"** hacia `/admin/panel`; `CAJA` jamás ve ningún enlace `/admin/*` en el App Shell ni en la topbar.
- Ninguna de las 5 vistas migradas (`admin/categorias.html`, `admin/pedidos_papelera.html`, `admin/csv.html`, `admin/tokens.html`, `caja/arqueo.html`) extiende `base.html`; todas renderizan sobre `layouts/admin.html` con `stitch.css`.
- Todas las vistas `ADMIN` (`dashboard`, `alertas`, `inventario`, `compras`, `proveedores`, `remarcador`, `codigos`, `medios_pago`, `backups`, `sistema`), `caja/arqueo_ciego.html` y las 5 vistas `CAJA` (`pos/panel`, `caja/panel`, `clientes`, `cuentas_corrientes`, `devoluciones`) aplican superficies tonales **Mini-ERP Ledger** (`dark:bg-dark-surface-container*`, `bg-light-surface-container*`) y `tabular-nums`, preservando 100% de IDs DOM, `hx-*`, `data-shortcut-*`, `data-hid-*` y aritmética entera `i64`.
- Ninguna plantilla (`proveedores.html`, `pos/panel.html`, `arqueo_ciego.html`) tiene más de un `<h1>`; los títulos de `<dialog>` usan `<h2>`.
- `tailwind.config.js` y `static/stitch.css` incluyen los tokens completos de **Plano Nocturno** y **Papel Técnico** de `mini_erp_design_system.md` sin URLs de CDNs externos ni pisado por `static/app.css`.
- `node_modules/` está ignorado en `.gitignore` y no se agrega ningún `f32`/`f64` en Rust ni `parseFloat(` en JS propio.
