# Diseño Técnico: `ui-blueprint-tokens-shell-y-login`

## 1. Arquitectura CSS (`static/app.css`) y Modern Web Guidance

Siguiendo las guías recuperadas de `modern-web-guidance` (`css`, `dark-mode`, `dark-mode-toggle`, `forms`, `accessibility`, `autofill-sign-in-form`) y los prototipos canónicos `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`:

- **Capas explícitas:** `@layer reset, tokens, base, layout, components, utilities;` declaradas en la línea 1 (después de los `@font-face` locales). Sin resets globales `* { margin: 0 }` fuera de `box-sizing: border-box` sobre elementos específicos.
- **Tokens perceptuales y tema dual:**
  - `:root` declara `color-scheme: light dark;` y adapta automáticamente mediante `:has(> head > meta[name="color-scheme"][content="dark"])` y `:has(> head > meta[name="color-scheme"][content="light"])`, además de `html[data-theme="dark"|"light"]` para compatibilidad con los prototipos.
  - Tokens en `oklch()`, `light-dark()` y `color-mix(in oklch, ...)`: `--bg-canvas`, `--bg-surface`, `--bg-subtle`, `--bg-hover`, `--grid-line`, `--ink-primary`, `--ink-secondary`, `--ink-muted`, `--border-subtle`, `--border-strong`, y semánticos `--cobalt`, `--emerald`, `--amber`, `--coral` con sus variantes `-fg`, `-soft`, `-border`.
  - **Fallback declarativo:** `@media (prefers-color-scheme: dark)` + `@supports not (color: light-dark(white, black))` redefinen los tokens principales usando los valores oscuros/claros equivalentes sin requerir polyfills JS.
  - **Anchor Positioning & Popover:** `[popover]` con `@starting-style` y fallback `@supports not (position-area: bottom)` centrado en viewport.
  - **Accesibilidad y rendimiento:** `focus-visible` con anillo de alto contraste, `font-variant-numeric: tabular-nums` en `.num` y `.mono`, `content-visibility: auto` en tablas densas, `:user-valid` / `:user-invalid` en formularios y `@media (prefers-reduced-motion: reduce)` anulando transiciones.
- **Alias de compatibilidad temporal:** Las clases actuales usadas por vistas aún no migradas (`.card`, `.btn-primary`, `.btn-secondary`, `.btn-danger`, `.btn-ghost`, `.badge`, `.alert`, `.kpi-card`, `.field`, `.table-wrap`, `.modal`, `.row-between`) se remapean a los nuevos tokens Blueprint para evitar roturas visuales hasta `ui-blueprint-terminal-cajero` y `ui-blueprint-consola-administrador`.

## 2. Prevención de FOUC y Persistencia de Tema (`templates/base.html` + `static/ui-shortcuts.js`)

- En `templates/base.html`:
  - `<meta name="color-scheme" content="light dark">` seguido inmediatamente por un `<script>` inline mínimo (`try/catch`) que lee `localStorage.getItem("erp-color-scheme")` (`"light"` o `"dark"`), actualiza el `content` del `<meta>` y sincroniza `document.documentElement.dataset.theme`.
- En `static/ui-shortcuts.js`:
  - Controlador de tema de 2 estados visibles (*Papel Técnico* / *Plano Nocturno*) con reversión a sistema cuando coincide con `matchMedia("(prefers-color-scheme: dark)")` (según `dark-mode-toggle`), usando `document.startViewTransition` si está disponible y no hay `prefers-reduced-motion: reduce`.
  - Escucha `window.addEventListener("storage", ...)` para sincronizar pestañas abiertas.
  - Atajo `T` (solo fuera de inputs y fuera de ráfagas HID `< ERP_HID_MAX_INTERVAL_MS`) y clic en `#btn-theme`.
  - Persistencia de sidebar colapsado (`data-collapsed`) en `localStorage` (`erp-sidebar-collapsed`).

## 3. App Shell Dual (`templates/partials/shell.html`)

- Estructura Grid `.app-shell` con `<aside class="sidebar">` colapsable y columna principal (`.main-col`) conteniendo `<header class="topbar">` + `<main id="main-content" class="app-main" tabindex="-1">`.
- **Perfil `ADMIN`:** Enlaces MPA/HTMX preservando los textos verificados por `web-ui-design-system-y-shell.feature` (`Dashboard`, `Alertas`, `Backups 3-2-1`, `API Tokens`, `Remarcador`, `CSV`, `Compras`, `Proveedores`, `Categorías`, `Códigos`, `Caja`, `Mostrador POS`) con `aria-current="page"` en el activo.
- **Perfil `CAJA`:** Exclusivamente `Caja` (`/caja/panel`), `Mostrador POS` (`/pos/panel`), `Clientes` (`/caja/clientes`), `Cuentas Corrientes` (`/caja/cuentas-corrientes`) y `Devoluciones` (`/caja/devoluciones`). Cero enlaces `/admin/*`.
- **Controles globales:** Topbar con breadcrumb de módulo, botón `Atajos ?` (`popovertarget="pop-shortcuts"`), botón `Papel Técnico / Plano Nocturno` (`#btn-theme`) y formulario `POST /logout` con `"Cerrar sesión"`.

## 4. Login Accesible (`templates/login.html`) y Macros (`templates/components/macros.html`)

- `login.html`: Layout centrado sobre retícula Blueprint 24 px, `<form method="post" action="/login" hx-post="/login" hx-target="#login-status" hx-swap="innerHTML" hx-disabled-elt="find button[type='submit']">`.
- Campo usuario: `<label for="username">`, `type="text"`, `autocomplete="username"`, `autocorrect="off"`, `autocapitalize="none"`, `spellcheck="false"`, `enterkeyhint="next"`, `required`.
- Campo contraseña: `<label for="password">`, `type="password"`, `autocomplete="current-password"`, `enterkeyhint="done"`, `required`, con botón accesible `type="button"` para alternar visibilidad (`aria-pressed`).
- Contenedor `#login-status` con `aria-live="polite"` para errores HTMX sin recargar ni perder foco.
- `macros.html`: Soporte de variantes `cobalt`, `emerald`, `amber`, `coral`, `secondary`, `ghost`, `danger`, `sm`, y atributos de accesibilidad en `field_input` y `modal_dialog`.

## 5. Impacto en `source_of_truth.md`

Ninguna divergencia con `source_of_truth.md`. Se mantiene intacto el stack (Rust + Axum + MiniJinja + HTMX 2.0.4 local + JS Vanilla), cero CDNs y cero polyfills.
