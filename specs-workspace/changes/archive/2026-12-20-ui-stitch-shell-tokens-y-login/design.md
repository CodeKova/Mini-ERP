# Diseño Técnico: `ui-stitch-shell-tokens-y-login`

- **Risk Tier:** `Tier 3`
- **Referencia de diseño:** Export Stitch (`mini_erp_design_system.md`, `acceso_al_sistema_login/code.html`, `consola_gerencial_admin/code.html`, `mostrador_pos_caja/code.html`).
- **Apego a `source_of_truth.md`:** 100% compatible; no requiere enmiendas a `source_of_truth.md`.

## 1. Decisiones de Entrevista (`--fully-autonomous`, Política Dual -> Opción A)

| # | Categoría | Decisión adoptada (Opción A) | Justificación |
| :--- | :--- | :--- | :--- |
| 1 | CSS / Offline-first | Compilar Tailwind CSS estáticamente a `static/stitch.css` embebido vía `include_str!` en `src/web/routes.rs`, manteniendo `static/app.css` intacto en sus contratos `oklch`/`light-dark()`/`@supports not`/`forced-colors`. | Cero CDNs, cero `node_modules/` en git, 0 regresiones en `ui-blueprint-wcag-fallbacks-y-limpieza.feature`. |
| 2 | Tema Dual / FOUC | Sincronizar `#theme-toggle` (Stitch) y alias `#btn-theme` (Blueprint/atajos) en `static/ui-shortcuts.js`, actualizando simultáneamente `<meta name="color-scheme">`, clase `html.dark`, `data-theme`, `localStorage["erp-color-scheme"]` y listener `storage`. | Cumple Modern Web Guidance (`dark-mode-toggle`), previene FOUC y mantiene retrocompatibilidad con tests existentes. |
| 3 | Topbar / Datos Reales | Consultar `/health` vía HTMX/estado servidor y el estado real del **Turno de Caja** desde SQLite WAL (`query_only = ON`) sin bloquear el escritor único. | Cumple `INV-DB-02` y elimina placeholders estáticos del export Stitch. |
| 4 | Login & Seguridad | Usar el layout visual Stitch conectado a `POST /login` con HTMX, omitiendo los chips de acceso rápido con contraseñas precargadas (`caja2026`). | Cumple `INV-SEC-01` y evita exposición de credenciales en HTML. |
| 5 | Tipografías & Íconos | Reutilizar las 5 fuentes locales `woff2` ya embebidas en `static/fonts/` (`Cache-Control: immutable`) e íconos SVG inline (`aria-hidden="true"`). | Binario liviano, 100% offline-first y animaciones respetan `prefers-reduced-motion: reduce`. |

## 2. Arquitectura de Estilos (`static/stitch.css`)

- Se agrega `static/stitch.css` compilado estáticamente con Tailwind (CLI temporal sin versionar `node_modules/`) configurando `darkMode: 'class'` y todos los tokens de `mini_erp_design_system.md`:
  - **Plano Nocturno (oscuro por defecto cuando no hay preferencia guardada o es `dark`):** `#081425` (`dark-background`/`dark-surface`), `#040E1F` (`dark-surface-container-lowest`), `#111C2D` (`dark-surface-container-low`), `#152031` (`dark-surface-container`), `#1F2A3C` (`dark-surface-container-high`), `#B4C5FF` (`dark-primary`), `#93CCFF` (`dark-secondary`), `#D8E3FB` (`dark-on-surface`), `#3A485C` (`dark-outline-variant`).
  - **Papel Técnico (claro):** `#FFF8F5` (`light-background`/`light-surface`), `#FFFFFF` (`light-surface-container-lowest`), `#FAF2EE` (`light-surface-container-low`), `#760009` (`light-primary`), `#1D4ED8` (`light-secondary`), `#1E1B19` (`light-on-surface`), `#E1BFBB` (`light-outline-variant`).
  - **Semánticos:** `success` (`#15803D`), `warning` (`#B45309`), `error` (`#BA1A1A` / `#FFB4AB`).
  - **Keyframes y utilidades de movimiento:** `panelEnter` (`180ms cubic-bezier(0.2, 0, 0, 1)`), `ledgerFlash` (`420ms ease-out`), `cardEnter` (`200ms`), `shakeX` (`240ms`), desactivados bajo `@media (prefers-reduced-motion: reduce)`.
- Se registra `/static/stitch.css` en `src/web/routes.rs` con `include_str!("../../static/stitch.css")` y `Content-Type: text/css; charset=utf-8`.
- `static/app.css` conserva intactas sus capas `@layer reset, tokens, base, layout, components, utilities`, `oklch`, `light-dark()`, `@supports not (color: light-dark(white, black))`, `color-mix(in oklab, ...)` y `@media (forced-colors: active)`.

## 3. Tema Dual y Prevención FOUC (Modern Web Guidance)

En el `<head>` de `templates/base.html`, `templates/layouts/admin.html` y `templates/layouts/caja.html`:

```html
<meta name="color-scheme" content="dark light">
<script>
(function(){try{var m=document.querySelector('meta[name="color-scheme"]');var v=localStorage.getItem("erp-color-scheme");var t=(v==="light"||v==="dark")?v:"dark";if(m)m.content=v||"light dark";document.documentElement.dataset.theme=t;document.documentElement.classList.toggle("dark",t==="dark");}catch(_){document.documentElement.classList.add("dark");}})();
</script>
```

> Nota: Por defecto visual de **Mini-ERP Ledger**, si no existe `erp-color-scheme` en `localStorage`, se inicia con **Plano Nocturno** (`html.dark` activo), manteniendo `<meta name="color-scheme" content="light dark">` en el HTML estático del servidor (o actualizado por el script inline) para compatibilidad con Modern Web Guidance y tests BDD (`el documento declara soporte dual de esquema de color`).

En `static/ui-shortcuts.js`:
- Escuchar clic en `#btn-theme, #theme-toggle`.
- Al cambiar tema, actualizar `<meta name="color-scheme">`, `document.documentElement.dataset.theme`, `document.documentElement.classList.toggle("dark", ...)`, etiqueta `#theme-label` / `[data-theme-label]` (`Plano Nocturno` / `Papel Técnico`), `aria-pressed` e ícono SVG.
- Persistir en `localStorage["erp-color-scheme"]` y escuchar `window.addEventListener("storage", ...)` para sincronizar pestañas abiertas.

## 4. Plantillas Base (`templates/layouts/admin.html` y `templates/layouts/caja.html`)

- Ambos layouts comparten:
  - `lang="es-AR"`, `skip-link` hacia `#main-content`, `<main id="main-content" class="app-main" tabindex="-1">`.
  - `#app-shell` con `data-collapsed="false"` y botón colapsable `#btn-collapse`.
  - Carga de `/static/app.css`, `/static/stitch.css`, `/static/htmx.min.js`, `/static/ui-shortcuts.js`.
  - **Topbar (`header.topbar`)** con:
    - Indicador real de salud: botón/badge `#btn-health-pop` con `popovertarget="pop-health"` y `hx-get="/health"` + `hx-trigger="load, click"` que muestra estado real (`OK · WAL` o error).
    - Indicador real de **Turno de Caja**: consulta en lectura `query_only = ON` (ej. parcial `/partials/topbar-turno` con `hx-get="/caja/turno-badge"` o dato `turno_topbar` en el contexto de renderizado), mostrando `Turno #ID Abierto` o `Sin turno abierto`.
    - Selector de tema `#theme-toggle` (con `data-theme-toggle` y compatibilidad `#btn-theme` donde corresponda) + popover de atajos `pop-shortcuts` (`?`).
  - **Sidebar `ADMIN` (`templates/layouts/admin.html`):** Panel Gerencial (`/admin/panel`), Alertas (`/admin/alertas`), Inventario y Stock (`/admin/inventario` — marcado próximamente o enlace reservado sin romper 200 OK si aplica), Compras (`/admin/compras`), Proveedores (`/admin/proveedores`), Remarcador (`/admin/remarcador`), Códigos & SKU (`/admin/codigos`), Medios de Pago (`/admin/medios-pago`), Backups 3-2-1 (`/admin/backups`), Sistema (`/admin/sistema`), Caja (`/caja/panel`), Mostrador POS (`/pos/panel`), más botón `Cerrar sesión` (`POST /logout`).
  - **Sidebar `CAJA` (`templates/layouts/caja.html`):** estrictamente operativo con `data-shortcut-alt="1..5"`: Caja (`/caja/panel`, `Alt+1`), Mostrador POS (`/pos/panel`, `Alt+2`), Clientes (`/caja/clientes`, `Alt+3`), Cuentas Ctes. (`/caja/cuentas-corrientes`, `Alt+4`), Devoluciones (`/caja/devoluciones`, `Alt+5`). Prohibido incluir cualquier enlace `/admin/*`.

## 5. Pantalla `Login` (`templates/login.html`)

- Estética `Mini-ERP Ledger` basada en `acceso_al_sistema_login/code.html`.
- Topbar pública con marca `ME Mini-ERP`, indicador real `/health` (`hx-get="/health" hx-trigger="load"` o texto inicial + verificación) y botón `#theme-toggle`.
- Tarjeta de ingreso centrada con `<h1 id="login-title">Iniciar sesión</h1>`, `<form method="post" action="/login" hx-post="/login" hx-target="#login-status" hx-swap="innerHTML" hx-disabled-elt="find button[type='submit']">`.
- Campos con `<label for="username">` y `<label for="password">`, `autocomplete="username"` / `"current-password"`, `spellcheck="false"`, `autocorrect="off"`, `autocapitalize="none"`, botón `data-password-toggle="password"` accesible y contenedor `#login-status` con `aria-live="polite"`.
- Sin chips de acceso rápido ni contraseñas precargadas.

## 6. Estrategia de Verificación

- Reutilizar escenarios y pasos de `tests/steps/web_ui_steps.rs`.
- Agregar pasos mínimos y aditivos para:
  1. `GET /static/stitch.css` -> `200 OK`, `text/css`, contiene tokens Ledger (`#081425`, `#FFF8F5`, `panelEnter`, `ledgerFlash`, `prefers-reduced-motion`) y cero URLs externas.
  2. `GET /login` -> contiene `#theme-toggle`, topbar `/health`, omite `caja2026` y `cdn.tailwindcss.com`.
  3. `GET /admin/panel` y `GET /caja/panel` -> exponen tokens/layouts Ledger, estado real de Turno de Caja (abierto/cerrado desde SQLite WAL), selector dual de tema y atajos `Alt+1..5` en `CAJA` sin enlaces `/admin/*`.
- Compuertas finales: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `npx unchained lint specs-workspace/changes/ui-stitch-shell-tokens-y-login`, `npx unchained archive ui-stitch-shell-tokens-y-login --dry-run`.
