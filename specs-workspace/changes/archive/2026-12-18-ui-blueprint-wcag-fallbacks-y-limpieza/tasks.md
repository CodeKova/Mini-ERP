# Tareas de Implementación: `ui-blueprint-wcag-fallbacks-y-limpieza`

## Must-Be-True

- Todos los pares de texto/fondo en `static/app.css` (tanto en `light-dark(oklch(...))` como en los fallbacks hexadecimales de `@supports not (color: light-dark(white, black))`) alcanzan contraste WCAG 2.2 AA (`>= 4.5:1` texto normal; `>= 3:1` texto grande, bordes y estados semánticos) en ambos temas (`Papel Técnico` y `Plano Nocturno`).
- `static/app.css` usa `color-mix(in oklab, ...)` en mezclas con neutros, declara `@media (forced-colors: active)`, `@media (prefers-reduced-motion: reduce)`, `:focus-visible` y mantiene fallbacks declarativos `@supports not (...)` sin polyfills JS ni CDNs.
- `templates/dashboard_placeholder.html` y su registro/método sin uso en `src/web/templates.rs` quedan eliminados, junto con cualquier clase legada huérfana en `static/app.css` que no sea requerida por vistas o tests activos.
- `OQ-NEXT-04` queda verificada de forma 100% offline mediante cálculo determinista de contraste + aserciones estructurales de accesibilidad en `cargo test` (`tests/steps/web_ui_steps.rs`) y smoke test manual de teclado (`Tab`/`Esc`/`F2..F9`).

## Checklist de Tareas (ATDD)

1. **Auditar y ajustar contraste WCAG 2.2 AA en `static/app.css` para ambos temas y fallbacks hex**
   - Calcular programáticamente el ratio de contraste de cada par token/fondo en `Papel Técnico`, `Plano Nocturno` y `@supports not (color: light-dark(white, black))` y ajustar `--ink-muted`, `--amber`, `--emerald`, `--cobalt`, `--coral` o bordes si alguno queda por debajo de `4.5:1` (texto) o `3:1` (UI/bordes).
   - Cambiar `color-mix(in oklch, ...)` con neutros a `color-mix(in oklab, ...)` según **Modern Web Guidance**.
   - Verify: `cargo test web_ui`

2. **Completar `@media (forced-colors: active)` y verificar fallbacks `@supports not (...)` en `static/app.css`**
   - Agregar reglas `@media (forced-colors: active)` para botones, inputs, badges, `.sidebar-link[aria-current="page"]`, `<dialog>` y `[popover]` usando system colors (`Canvas`, `CanvasText`, `Highlight`, `ButtonText`).
   - Verificar fallbacks de `light-dark()`, `position-area: bottom`, `transition-behavior: allow-discrete`, `interpolate-size` y `subgrid`.
   - Verify: `npx unchained check-invariants`

3. **Limpiar deuda visual y plantillas placeholder obsoletas**
   - Eliminar `templates/dashboard_placeholder.html` y la entrada/método muerto `render_dashboard_placeholder` en `src/web/templates.rs`.
   - Revisar `static/app.css` y `templates/` para remover estilos huérfanos no referenciados sin romper compatibilidad activa.
   - Verify: `cargo clippy --all-targets -- -D warnings`

4. **Implementar step definitions WCAG/fallbacks/limpieza en `tests/steps/web_ui_steps.rs` y validar suite completa**
   - Añadir las definiciones de pasos de `ui-blueprint-wcag-fallbacks-y-limpieza.feature` incluyendo cálculo de luminancia relativa/contraste WCAG 2.2 AA en Rust sobre `static/app.css` (sin dependencias externas).
   - Ejecutar smoke test manual de teclado (`Tab`/`Esc`/`F2..F9`) y verificar `0` violaciones AA.
   - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`
