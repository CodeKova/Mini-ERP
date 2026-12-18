# Propuesta: `ui-blueprint-tokens-shell-y-login`

- **Risk Tier:** Tier 2 (evolución visual y estructural del Design System, App Shell y Login; sin cambios de esquema SQLite ni reglas monetarias).
- **Horizonte:** `now` (depende de `rbac-solo-admin-y-caja`, ya archivado).

## Why

Tras consolidar los roles en `ADMIN` y `CAJA` (`rbac-solo-admin-y-caja`) y definir los prototipos canónicos `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`, la interfaz actual aún usa la paleta amarilla/negra legada en `static/app.css` y un App Shell plano sin soporte de tema dual ni las primitivas modernas de CSS/HTML. Es necesario establecer la base visual **Blueprint Técnico** antes de migrar los módulos operativos de `CAJA` y `ADMIN`.

## What Changes

1. **Reescritura de `static/app.css`:** Arquitectura con `@layer reset, tokens, base, layout, components, utilities;`, tokens perceptuales `oklch()`, `color-mix()` y `light-dark()`, retícula Blueprint de 24 px, tipografías offline `Poppins` e `IBM Plex Mono` con `tabular-nums`, soporte para `<dialog>` (`@starting-style`), Popover API + Anchor Positioning, `:has()`, `:user-valid`/`:user-invalid`, `content-visibility: auto`, `@media (prefers-reduced-motion: reduce)` y fallbacks declarativos `@supports not (...)`, manteniendo alias de compatibilidad para vistas aún no migradas.
2. **Base y Tema Dual (`templates/base.html`, `static/ui-shortcuts.js`):** `<meta name="color-scheme" content="light dark">`, script inline mínimo anti-FOUC con persistencia en `localStorage` por terminal, conmutación entre *Papel Técnico* y *Plano Nocturno* (atajo `T` fuera de inputs y botón en topbar) y sincronización entre pestañas.
3. **App Shell Dual (`templates/partials/shell.html`):** Sidebar colapsable + topbar con breadcrumb, popover de atajos (`?`) y conmutador de tema, con separación estricta entre perfil `ADMIN` y perfil `CAJA` (cero enlaces administrativos en `CAJA`) preservando compatibilidad con las rutas MPA/HTMX y las pruebas vivas.
4. **Macros y Login (`templates/components/macros.html`, `templates/login.html`):** Variantes Blueprint (`cobalt`, `emerald`, `amber`, `coral`, `ghost`, `sm`), login accesible con `autocomplete="username"` / `current-password`, `spellcheck="false"`, `autocorrect="off"`, `autocapitalize="none"`, botón mostrar/ocultar contraseña, `hx-disabled-elt` y `aria-live="polite"`.

## Non-goals

- Migrar el contenido interno de `/pos/panel`, `/caja/*` ni `/admin/*` (corresponden a `ui-blueprint-terminal-cajero` y `ui-blueprint-consola-administrador`).
- Agregar polyfills JS, CDNs externos o frameworks SPA.
- Modificar contratos JSON de `/login`, migraciones SQLite o reglas de negocio monetarias.

## Falsified by

- Cualquier enlace a CDN externo o falla al servir `/static/app.css` y `/static/fonts/*.woff2` offline.
- Presencia de enlaces `/admin/*` en el App Shell renderizado para el rol `CAJA`.
- Regresión en `cargo test`, `cargo clippy --all-targets -- -D warnings` o en los contratos de `web-ui-design-system-y-shell.feature`.

## Open Questions

- `OQ-NEXT-02` (Owner: **Tech Lead**, Trigger: **Antes de cerrar `/spec-verify` de `ui-blueprint-tokens-shell-y-login`**): Ejecutar smoke test acotado de `light-dark()`, Anchor Positioning, `@starting-style` e `interpolate-size` en el navegador real de la PC del comercio.
