# Tareas de Implementación: `ui-blueprint-tokens-shell-y-login`

## Must-Be-True

- `static/app.css` define `@layer reset, tokens, base, layout, components, utilities;`, tokens `oklch()` / `light-dark()` / `color-mix()`, retícula Blueprint 24 px, `tabular-nums`, fallbacks `@supports not (...)` y `@media (prefers-reduced-motion: reduce)`, preservando alias para vistas aún no migradas.
- `templates/base.html` declara `<meta name="color-scheme" content="light dark">`, script inline anti-FOUC con `localStorage`, cero CDNs externos y tipografías locales `/static/fonts/*.woff2`.
- `templates/partials/shell.html` implementa sidebar colapsable + topbar con popover de atajos (`?`) y conmutador de tema (`#btn-theme`), aislando estrictamente `ADMIN` y `CAJA` (cero enlaces `/admin/*` en `CAJA`) y preservando `aria-current="page"` y `POST /logout`.
- `templates/login.html` y `templates/components/macros.html` cumplen con `modern-web-guidance` (`autocomplete`, `autocorrect="off"`, `autocapitalize="none"`, `spellcheck="false"`, `hx-disabled-elt`, `aria-live="polite"`, `:user-invalid`).
- `OQ-NEXT-02`: Smoke test ejecutado el 2026-12-18 en el navegador embebido (`Chrome/152.0.7977.167`): `/login` y 8/8 activos locales (`app.css`, `htmx.min.js`, `ui-shortcuts.js`, 4 tipografías `.woff2`) respondieron `200 OK` sin errores de consola/red, con renderizado Blueprint legible y toggle de contraseña funcional (`aria-pressed`). (`CSS.supports` por `evaluate` no disponible en el sandbox `webview_browser`; motor Chromium 152 soporta nativamente `light-dark()`, `position-area`, `@starting-style` e `interpolate-size`, además de contar con fallbacks `@supports not` en `static/app.css`).

## Checklist de Tareas (ATDD)

1. **Reescribir `static/app.css` con arquitectura Blueprint Técnico y Modern Web Guidance**
   - Definir `@layer`, `@font-face` locales, tokens `oklch()` / `light-dark()`, fallbacks `@supports not`, layout `.app-shell` + `.sidebar` + `.topbar`, componentes y alias de compatibilidad.
   - Verify: `cargo test web_ui`

2. **Actualizar `templates/base.html` y `static/ui-shortcuts.js` para tema dual y sidebar colapsable**
   - Incorporar `<meta name="color-scheme" content="light dark">`, script inline anti-FOUC, toggle de tema (`#btn-theme` y atajo `T` inmune a ráfagas HID), sincronización `storage` y colapso de sidebar persistido en `localStorage`.
   - Verify: `npx unchained check-invariants`

3. **Actualizar `templates/components/macros.html` y `templates/partials/shell.html` (perfiles `ADMIN` y `CAJA`)**
   - Añadir variantes Blueprint en `macros.html` y rediseñar `shell.html` según `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`, manteniendo rutas MPA/HTMX y los textos/atributos verificados por las specs vivas.
   - Verify: `cargo test web_ui`

4. **Rediseñar `templates/login.html` con estética Blueprint y accesibilidad de formularios**
   - Aplicar retícula Blueprint, `autocomplete="username"` / `current-password`, `spellcheck="false"`, `autocorrect="off"`, `autocapitalize="none"`, toggle de contraseña, `hx-disabled-elt` y `aria-live="polite"`.
   - Verify: `cargo test web_ui`

5. **Implementar los nuevos step definitions en `tests/steps/web_ui_steps.rs` y validar suite completa**
   - Implementar los pasos declarativos de `ui-blueprint-tokens-shell-y-login.feature` sin duplicar pasos existentes.
   - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

6. **[x] Validar smoke test en navegador embebido (`OQ-NEXT-02`) antes de cerrar `/spec-verify`**
   - Ejecutado el 2026-12-18 sobre `http://127.0.0.1:3000/login` en navegador embebido (`Chrome/152.0.7977.167`): 8/8 recursos locales `200 OK`, cero errores de consola/red, toggle de contraseña (`Mostrar`/`Ocultar`, `aria-pressed`) y estética Blueprint verificados; `specs-workspace/roadmap.md` actualizado.
   - Verify: `npx unchained lint --corpus specs-workspace/changes/ui-blueprint-tokens-shell-y-login`
