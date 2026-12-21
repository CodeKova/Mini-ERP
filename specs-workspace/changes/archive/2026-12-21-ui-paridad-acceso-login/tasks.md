# Tareas: `ui-paridad-acceso-login` (`V6-01`)

## Parallel Execution Plan

- **Lane A — Herramienta compartida `scripts/visual/`:** `package.json`, `scripts/visual/preparar-entorno.ps1`, `scripts/visual/capture-ui.mjs`, `scripts/visual/paridad-html.mjs`, `scripts/visual/comparar-agy.ps1`, `README.md`.
- **Lane B — Estilos globales y vista `/login`:** `assets/stitch.input.css`, `static/stitch.css` (`npm run build:css`), `templates/login.html`, `static/ui-shortcuts.js`.
- **Lane C — Verificación BDD y evidencia visual:** `tests/steps/ui_paridad_login_steps.rs`, `specs-workspace/changes/ui-paridad-acceso-login/evidencia/*`.

## Checklist

- [x] **T1 (Lane A):** Agregar `playwright-core` como `devDependency` en `package.json` (sin descargar navegadores; `channel: 'msedge'`) y ejecutar `npm install`.
- [x] **T2 (Lane A):** Implementar `scripts/visual/preparar-entorno.ps1` con `-SourceDb` (fallback automático al repo principal), snapshot consistente, copia local de binario y daemon en `127.0.0.1:<Puerto>`.
- [x] **T3 (Lane A):** Implementar `scripts/visual/capture-ui.mjs`, `scripts/visual/paridad-html.mjs` (excluyendo `.material-symbols-outlined` y con fallback de ruta Stitch) y `scripts/visual/comparar-agy.ps1` (con las 7 secciones forenses y fallback de ruta Stitch).
- [x] **T4 (Lane A):** Documentar el uso de `scripts/visual/` en `README.md`.
- [x] **T5 (Lane B):** Corregir estilos globales `.btn` / `.btn--cobalt`, variantes, pills de topbar y contraste AA de badges tonales en `assets/stitch.input.css` y recompilar `static/stitch.css` con `npm run build:css`.
- [x] **T6 (Lane B):** Refactorizar `templates/login.html` a la tarjeta única centrada de Stitch (sin credenciales precargadas), con topbar de pills, labels/hints, íconos SVG inline offline, toggle de contraseña dentro del input (`data-password-toggle`) y footer en dos extremos.
- [x] **T7 (Lane C):** Implementar `tests/steps/ui_paridad_login_steps.rs` y validar `cargo test` y `cargo clippy --all-targets -- -D warnings`.
- [x] **T8 (Lane C):** Levantar entorno aislado en `:3101` (`preparar-entorno.ps1 -SpecId ui-paridad-acceso-login -Puerto 3101`), capturar `actual-1920x1080.png` (`--anon`), correr `paridad-html.mjs` (`--anon`) y `comparar-agy.ps1 -Carpeta acceso_al_sistema_login`.
- [x] **T9 (Lane C):** Completar `evidencia/paridad.md` con tabla de paridad, resultado HTML y espejo de `actual-1920x1080.png` y `auditoria-visual-agy.md`.
- [x] **T10 (Gatekeeper humano):** Dejar el servidor corriendo en `http://127.0.0.1:3101/login` y esperar confirmación visual explícita del usuario (fecha y texto literal en `evidencia/paridad.md`).
