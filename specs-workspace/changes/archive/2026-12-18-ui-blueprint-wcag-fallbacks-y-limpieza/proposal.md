# Propuesta: `ui-blueprint-wcag-fallbacks-y-limpieza`

**Risk Tier:** Tier 2 (Endurecimiento técnico de UI/CSS, accesibilidad WCAG 2.2 AA, fallbacks declarativos y limpieza de deuda visual sobre el diseño Blueprint Técnico congelado en `UI.md`, sin cambios de esquema SQLite, aritmética monetaria ni reglas de negocio).

## Why

Tras completar la migración de `ADMIN` y `CAJA` al sistema de diseño **Blueprint Técnico**, resta cerrar el último ítem del horizonte `now`: verificar el cumplimiento objetivo **WCAG 2.2 AA** en ambos temas (`Papel Técnico` y `Plano Nocturno`), endurecer los fallbacks `@supports not (...)` y `@media (forced-colors: active)` sin polyfills JS, y eliminar activos obsoletos heredados de la etapa pre-Blueprint. Asimismo, se resuelve `OQ-NEXT-04` definiendo un procedimiento de auditoría 100% offline y reproducible en CI local.

## What Changes

- **Auditoría y contraste WCAG 2.2 AA (`static/app.css`):**
  - Verificación determinista offline de ratios de contraste (`>= 4.5:1` en texto normal y `>= 3:1` en texto grande, bordes e iconos) para todos los tokens `light-dark(oklch(...))` y sus fallbacks hexadecimales en ambos temas (`Papel Técnico` y `Plano Nocturno`), ajustando cualquier token que no alcance el umbral.
  - Sustitución de `color-mix(in oklch, ...)` con neutros por `color-mix(in oklab, ...)` según **Modern Web Guidance** para evitar tintes cromáticos no deseados en Chromium.
  - Incorporación de `@media (forced-colors: active)` con palabras clave del sistema (`Canvas`, `CanvasText`, `Highlight`, `ButtonText`) y verificación de `:focus-visible`, `@media (prefers-reduced-motion: reduce)` y landmarks/etiquetas en `templates/`.
- **Fallbacks declarativos (`@supports not (...)`):**
  - Verificación y completitud de `@supports not (color: light-dark(white, black))`, `@supports not (position-area: bottom)`, `@supports not (transition-behavior: allow-discrete)`, `interpolate-size` y `subgrid` sin polyfills JS ni CDNs.
- **Limpieza de deuda visual:**
  - Eliminación de `templates/dashboard_placeholder.html` y su referencia muerta en `src/web/templates.rs`, además de depurar estilos huérfanos o duplicados en `static/app.css`.
- **Cobertura BDD y cierre de `OQ-NEXT-04`:**
  - Nuevos escenarios declarativos en `ui-blueprint-wcag-fallbacks-y-limpieza.feature` y verificaciones automatizadas en `tests/steps/web_ui_steps.rs`.

## Non-goals

- Modificar reglas de negocio, esquema SQLite, aritmética `i64` o permisos RBAC (`ADMIN`/`CAJA`).
- Introducir `axe-core`/Chromium headless en `package.json`, polyfills JS o CDNs externos.
- Rediseñar vistas operativas ya aprobadas en `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`.

## Falsified by

- Cualquier par token/fondo en `Papel Técnico` o `Plano Nocturno` (o su fallback hex) con contraste `< 4.5:1` para texto normal o `< 3:1` para bordes/iconos.
- Ausencia de `@media (forced-colors: active)`, `:focus-visible` o fallbacks `@supports not (...)` en `static/app.css`.
- Permanencia de `templates/dashboard_placeholder.html` o referencias muertas en `src/web/templates.rs`.
- Regresión en `cargo test`, `cargo clippy --all-targets -- -D warnings` o `npx unchained check-invariants`.

## Open Questions

| ID | Pregunta | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-NEXT-04` | **Resuelto en entrevista autónoma (`Opción A`):** Auditoría offline dual mediante cálculo determinista de contraste WCAG 2.2 AA + aserciones estructurales en `cargo test` y smoke test manual de teclado (`Tab`/`Esc`/`F2..F9`), con umbral de `0` violaciones AA bloqueantes en ambos temas. | Tech Lead | Cerrado previo a `/spec-apply`. |
