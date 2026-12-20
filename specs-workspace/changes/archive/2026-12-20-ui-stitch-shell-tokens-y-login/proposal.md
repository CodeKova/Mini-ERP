# Propuesta: `ui-stitch-shell-tokens-y-login`

- **Risk Tier:** `Tier 3` (Critical / Business — layouts base multi-módulo, seguridad en `/login`, RBAC estricto en sidebars y estado real SQLite WAL en topbar)
- **Horizonte:** `now` (`Active Increment`)
- **Rama:** `feat/ui-stitch-shell-tokens-y-login`

## Why

La interfaz actual (`Blueprint Técnico`) necesita evolucionar al sistema de diseño **Mini-ERP Ledger** derivado del export Stitch (15 pantallas), estableciendo una base única, offline-first y sin duplicación de markup para los tres incrementos siguientes (`ui-stitch-modulos-caja`, `ui-stitch-admin-operacion` y `ui-stitch-admin-config-y-verificacion`). Al mismo tiempo, debemos mantener retrocompatibilidad con `templates/base.html`, los atajos de teclado existentes y la suite BDD viva.

## What Changes

1. **CSS estático offline-first (`static/stitch.css`):** Compilar Tailwind CSS estáticamente con los tokens semánticos **Mini-ERP Ledger** (`Plano Nocturno` `#081425` por defecto con `html.dark` y `Papel Técnico` `#FFF8F5`), animaciones `panelEnter` / `ledgerFlash` con `prefers-reduced-motion: reduce`, reutilizando las tipografías locales `woff2` embebidas (`Cache-Control: immutable`) e íconos SVG inline. Sin CDNs externos y sin `node_modules/` trackeado en git. Embeber `static/stitch.css` con `include_str!` en `src/web/routes.rs`.
2. **Layouts base por rol:** Crear `templates/layouts/admin.html` y `templates/layouts/caja.html` con:
   - `<meta name="color-scheme" content="light dark">` + script inline no diferido de prevención FOUC (`localStorage` clave `erp-color-scheme`), sincronizado con `html.dark`, `data-theme`, `#theme-toggle` (manteniendo compatibilidad con `#btn-theme` / tecla `T`) y evento `storage` entre pestañas.
   - Barra superior (`topbar`) con indicador real `/health` y estado real del **Turno de Caja** leído desde SQLite WAL (`query_only = ON`).
   - Sidebars diferenciados por rol (`ADMIN` y `CAJA`, ocultando cualquier ruta `/admin/*` a `CAJA`) con íconos SVG y preservación de atajos (`Alt+1..5`, `F2`, `F4`, `F6`, `F8`, `F9`, `?`, `Esc`, `T`).
3. **Pantalla `Login` (`templates/login.html`):** Rediseñar según `acceso_al_sistema_login/code.html` conectado a `POST /login` con HTMX (`hx-post="/login"`, `hx-disabled-elt`, `aria-live="polite"`), etiquetas accesibles, `autocomplete` estándar, toggle de contraseña y **cero credenciales precargadas**.
4. **Retrocompatibilidad:** Preservar `templates/base.html` y las invariantes CSS de `static/app.css` (`@layer`, `oklch`, `light-dark()`, `@supports not`, `forced-colors`).

## Non-goals

- Migrar las pantallas internas de módulos `CAJA` o `ADMIN` (se abordan en incrementos 2, 3 y 4).
- Crear la ruta `/admin/inventario` o modificar migraciones SQLite.
- Incluir chips de acceso rápido con usuarios/contraseñas hardcodeadas en `templates/login.html`.
- Modificar `source_of_truth.md` o introducir dependencias JS en runtime / CDNs externos.

## Falsified by

- Cualquier referencia a `cdn.tailwindcss.com`, `fonts.googleapis.com` o `fonts.gstatic.com` en templates o CSS servido.
- FOUC al recargar en modo claro/oscuro o desincronización de `#theme-toggle` entre pestañas.
- Estado hardcodeado de Turno de Caja (ej. `Turno #42`) o `/health` en la barra superior.
- Credenciales embebidas (`caja2026`, `l.gomez`) en `templates/login.html`.
- Regresión en `tests/steps/web_ui_steps.rs` o en las 35 especificaciones vivas bajo `specs-workspace/specs/`.

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-STITCH-01` | Evaluar en incrementos posteriores si conviene incorporar `Public Sans` / `Source Code Pro` en `.woff2` locales o mantener `Poppins` / `IBM Plex Mono` ya embebidas. | Tech Lead / Diseño | Al cerrar `ui-stitch-admin-config-y-verificacion`. |
