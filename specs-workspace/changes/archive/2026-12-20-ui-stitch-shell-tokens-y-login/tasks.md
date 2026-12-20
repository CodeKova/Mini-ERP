# Tareas: `ui-stitch-shell-tokens-y-login`

## Tasks

- [x] **T1 — Compilación estática Tailwind CSS (`static/stitch.css`) y ruta embebida**
  - Crear configuración/entrada CSS temporal para compilar Tailwind CSS v3/v4 (CLI temporal sin dejar `node_modules/` trackeado en git) con `darkMode: 'class'` y todos los tokens **Mini-ERP Ledger** (`Plano Nocturno` `#081425`, `Papel Técnico` `#FFF8F5`, semánticos `success`/`warning`/`error`, tipografías locales, `panelEnter`, `ledgerFlash`, `prefers-reduced-motion: reduce`).
  - Generar `static/stitch.css` y registrarlo vía `include_str!("../../static/stitch.css")` en `src/web/routes.rs` bajo `/static/stitch.css` con `Content-Type: text/css; charset=utf-8`.
  - Mantener `static/app.css` intacto en sus contratos `@layer`, `oklch`, `light-dark()`, `@supports not` y `forced-colors`.
  - Verify: `node -e "const fs=require('fs');const css=fs.readFileSync('static/stitch.css','utf8');for(const t of ['#081425','#fff8f5','panelEnter','ledgerFlash','prefers-reduced-motion']){if(!css.toLowerCase().includes(t.toLowerCase())){console.error('falta '+t);process.exit(1);}}for(const bad of ['cdn.tailwindcss.com','fonts.googleapis.com','fonts.gstatic.com']){if(css.includes(bad)){console.error('CDN '+bad);process.exit(1);}}console.log('OK stitch.css');"`

- [x] **T2 — Controlador de tema dual (`#theme-toggle` + `#btn-theme`) y prevención FOUC**
  - Actualizar `static/ui-shortcuts.js` para manejar `#theme-toggle` y `#btn-theme` indistintamente, sincronizando `<meta name="color-scheme">`, clase `html.dark`, `data-theme`, `localStorage["erp-color-scheme"]`, `[data-theme-label]` / `#theme-label`, `aria-pressed` y evento `storage` entre pestañas.
  - Preservar todos los atajos de teclado existentes (`Alt+1..5`, `F2`, `F4`, `F6`, `F8`, `F9`, `?`, `Esc`, `T`) y filtrado de ráfagas USB HID (`DEFAULT_HID_BURST_MS = 65`).
  - Verify: `cargo test --test bdd ui_blueprint_tokens_shell_y_login`

- [x] **T3 — Plantillas base `templates/layouts/admin.html`, `templates/layouts/caja.html` y compatibilidad `templates/base.html`**
  - Crear `templates/layouts/admin.html` y `templates/layouts/caja.html` (extrayendo head, FOUC inline no diferido, topbar con indicador real `/health` y estado real de Turno de Caja desde SQLite WAL `query_only = ON`, `#theme-toggle`, popover de atajos `pop-shortcuts` y sidebars con íconos SVG diferenciados por rol `ADMIN`/`CAJA`).
  - Garantizar que `templates/layouts/caja.html` no exponga enlaces `/admin/*` y conserve `data-shortcut-alt="1..5"`.
  - Registrar las plantillas en `src/web/templates.rs` y mantener `templates/base.html` retrocompatible (incluyendo `/static/stitch.css`, `html.dark` sync en script FOUC y soporte de `#theme-toggle`).
  - Exponer un helper de estado de Turno de Caja en `src/web/` (o endpoint ligero `GET /caja/turno-badge` / `turno_topbar` en el contexto de renderizado de `admin`/`caja`) leyendo en modo `query_only = ON` para mostrar estado real en topbar.
  - Verify: `cargo clippy --all-targets -- -D warnings`

- [x] **T4 — Rediseño seguro de `templates/login.html` (Mini-ERP Ledger)**
  - Adaptar `templates/login.html` al diseño `acceso_al_sistema_login/code.html` (topbar pública con `/health` y `#theme-toggle`, tarjeta Ledger centrada, íconos SVG inline).
  - Conectar el formulario a `POST /login` con HTMX (`hx-post="/login"`, `hx-target="#login-status"`, `hx-disabled-elt="find button[type='submit']"`), etiquetas `<label for="username">` / `<label for="password">`, `autocomplete` estándar, toggle `data-password-toggle="password"` y `aria-live="polite"`.
  - Omitir por completo los chips de acceso rápido con contraseñas precargadas (`caja2026`, `l.gomez`).
  - Verify: `node -e "const fs=require('fs');const h=fs.readFileSync('templates/login.html','utf8');for(const bad of ['caja2026','l.gomez','cdn.tailwindcss.com','fonts.googleapis.com']){if(h.includes(bad)){console.error('Prohibido: '+bad);process.exit(1);}}console.log('OK login.html');"`

- [x] **T5 — Steps BDD mínimos/aditivos en `tests/steps/web_ui_steps.rs` y verificación integral**
  - Agregar únicamente los 6 step definitions atómicos y aditivos para `ui-stitch-shell-tokens-y-login.feature` sin debilitar ni modificar ninguna aserción existente.
  - Verificar ausencia de `node_modules/` trackeado en git.
  - Verify: `cargo test; cargo clippy --all-targets -- -D warnings`

## Must-Be-True

- `GET /static/stitch.css` responde `200 OK` con `Content-Type: text/css` e incluye los tokens `Plano Nocturno` (`#081425`), `Papel Técnico` (`#FFF8F5`), keyframes `panelEnter` / `ledgerFlash` y `@media (prefers-reduced-motion: reduce)`.
- Ningún template ni CSS servido contiene referencias a CDNs externos (`cdn.tailwindcss.com`, `fonts.googleapis.com`, `fonts.gstatic.com`, `unpkg.com`, `cdn.jsdelivr.net`).
- `templates/layouts/admin.html` y `templates/layouts/caja.html` incluyen `<meta name="color-scheme">`, script inline no diferido de prevención FOUC, estado real de `/health` y Turno de Caja desde SQLite WAL, selector `#theme-toggle` sincronizado con `localStorage` y evento `storage`.
- `templates/layouts/caja.html` oculta estrictamente cualquier ruta `/admin/*` y conserva `data-shortcut-alt="1..5"`.
- `templates/login.html` omite credenciales precargadas (`caja2026`, `l.gomez`), conserva accesibilidad (`<label>`, `autocomplete`, `data-password-toggle`, `aria-live="polite"`) y `hx-disabled-elt`.
- `static/app.css` y todas las pruebas BDD preexistentes (`ui-blueprint-*.feature`) pasan sin regresiones.
- `git status` no deja `node_modules/` ni archivos temporales de build trackeados.
