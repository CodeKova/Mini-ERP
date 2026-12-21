# Plan de Tareas — `ui-paridad-consola-gerencial` (`V6-02`)

## Parallel Execution Plan

| Wave | Lane | Tasks | Exclusive files | Depends on |
| :--- | :--- | :--- | :--- | :--- |
| 0 | `0` | T1 | `src/domain/dashboard.rs`, `src/web/templates.rs` | none |
| 1 | `A` | T2 | `src/db/dashboard_repo.rs`, `src/web/dashboard_routes.rs` | Lane 0 |
| 1 | `B` | T3 | `templates/layouts/admin.html`, `templates/partials/topbar_turno.html`, `templates/admin/dashboard.html`, `templates/admin/dashboard_kpis.html` | Lane 0 |
| 1 | `C` | T4 | `assets/stitch.input.css`, `static/stitch.css` | none |
| 2 | `D` | T5, T6 | `tests/steps/mod.rs`, `tests/steps/ui_paridad_consola_gerencial_steps.rs`, `specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/actual-1920x1080.png`, `specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/auditoria-visual-agy.md`, `specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/paridad.md` | Lane A, Lane B, Lane C |

Parallelism: 3 lanes — en Wave 1 backend (`Lane A`), plantillas HTML (`Lane B`) y compilación CSS (`Lane C`, único dueño de `static/stitch.css`) son completamente disjuntos; Wave 0 congela contratos y Wave 2 ejecuta pasos BDD + captura/auditoría visual.

## Must-Be-True

- **MBT-01 (`Lane C` / `Lane B`):** `.shell-nav-link` alinea texto junto al ícono SVG a la izquierda (`justify-content: flex-start`), `layouts/admin.html` agrupa `ADMINISTRACIÓN` / `OPERACIÓN`, preserva `"Consola Gerencial"` y `"Cerrar sesión"`, y usa `.topbar-pill` + `.ledger-badge-success`.
- **MBT-02 (`Lane A` / `Lane B`):** Las 6 tarjetas KPI muestran badges tonales en `tabular-nums`, sin wrapper redundante con borde y sin romper el fragmento HTMX (`kpi-grid`, sin `app-shell`).
- **MBT-03 (`Lane A` / `Lane B`):** La sección inferior 7/5 renderiza `Conciliación por medio de pago` real (`i64`, sin `f64`), `Exportar CSV` (`GET /admin/panel/exportar-csv` real con `RequireAdmin`), `Alertas accionables` con enlaces reales y `Respaldo 3-2-1 (GFS)` real.
- **MBT-04 (`Lane 0` / `Lane A`):** El JSON de `GET /admin/panel?periodo=...` con `Accept: application/json` mantiene compatibilidad total con `dashboard_backups_steps.rs`.
- **MBT-05 (`Lane D`):** Evidencia completa en `evidencia/` (`actual-1920x1080.png`, `auditoria-visual-agy.md` de 7 secciones, `paridad.md` con salida `paridad-html.mjs`), servidor vivo en `http://127.0.0.1:3102/admin/panel` y confirmación visual explícita del usuario.

## Tareas

- [x] **T1 — Definir contratos de dominio y firmas de template para Consola Gerencial:**
  - Lane: `0`
  - Files: `src/domain/dashboard.rs`, `src/web/templates.rs`
  - Depends on: none
  - Verify: `cargo check --lib`
  - Detalle: agregar `ConciliacionMedioPagoItem`, `DashboardAlertaAccionable` y `DashboardPanelExtra` (con `Default`) en `src/domain/dashboard.rs` usando únicamente enteros `i64` / `rust_decimal` (sin `f32`/`f64`). Agregar `render_admin_dashboard_panel` y `render_admin_dashboard_kpis_panel` en `src/web/templates.rs`, preservando wrappers existentes para no romper llamadores previos.

- [x] **T2 — Implementar consultas reales de conciliación, metadata de backup y endpoint Exportar CSV:**
  - Lane: `A`
  - Files: `src/db/dashboard_repo.rs`, `src/web/dashboard_routes.rs`
  - Depends on: Lane 0
  - Verify: `cargo test --lib dashboard`
  - Detalle: agregar `consultar_conciliacion_dashboard` y `consultar_panel_extra` en `src/db/dashboard_repo.rs` sobre `DbReader` (`query_only = ON`, enteros `i64`). Conectar `admin_dashboard_handler` a `render_admin_dashboard_panel` / `render_admin_dashboard_kpis_panel` sin alterar la respuesta `wants_json`. Implementar `GET /admin/panel/exportar-csv?periodo=...` protegido por `RequireAdmin`.

- [x] **T3 — Alinear `layouts/admin.html`, `topbar_turno.html`, `dashboard.html` y `dashboard_kpis.html` a Stitch:**
  - Lane: `B`
  - Files: `templates/layouts/admin.html`, `templates/partials/topbar_turno.html`, `templates/admin/dashboard.html`, `templates/admin/dashboard_kpis.html`
  - Depends on: Lane 0
  - Verify: `cargo check --tests`
  - Detalle: agrupar sidebar en `ADMINISTRACIÓN` / `OPERACIÓN`, footer de operador con botón ícono logout (`aria-label="Cerrar sesión"` + `<span class="sr-only">Cerrar sesión</span>`), preservar `"Consola Gerencial"` para `ui_stitch_paridad_steps.rs:93`, aplicar `.topbar-pill` y `.ledger-badge-success`, quitar wrapper externo con borde en `dashboard.html`, agregar badges tonales en los 6 KPIs y grilla inferior 7/5 (`Conciliación por medio de pago` + `Exportar CSV`, `Alertas accionables` + `Ver todas`, `Respaldo 3-2-1 (GFS)`). Sin CDNs externos.

- [x] **T4 — Corregir alineación de sidebar y recompilar `static/stitch.css` offline:**
  - Lane: `C`
  - Files: `assets/stitch.input.css`, `static/stitch.css`
  - Depends on: none
  - Verify: `npm run build:css`
  - Detalle: agregar fuera de `@layer` la regla `.shell-nav-link, .sb-nav-btn { justify-content: flex-start; }`, `.sb-nav-badge { margin-left: auto; }`, y estilos críticos del segmented control/dashboard para evitar purge de Tailwind v3. Recompilar `static/stitch.css` offline sin CDNs.

- [x] **T5 — Implementar step definitions BDD de `V6-02` y verificar escenarios del cambio:**
  - Lane: `D`
  - Files: `tests/steps/mod.rs`, `tests/steps/ui_paridad_consola_gerencial_steps.rs`
  - Depends on: Lane A, Lane B, Lane C
  - Verify: `$env:BDD_FEATURES_PATH='specs-workspace/changes/ui-paridad-consola-gerencial/features'; cargo test --test bdd`
  - Detalle: registrar el módulo de pasos para los nuevos `Then`/`When` de `ui-paridad-consola-gerencial.feature` (sin debilitar ni omitir aserciones existentes).

- [x] **T6 — Captura `1920x1080`, paridad HTML, auditoría forense `agy` y confirmación visual del usuario:**
  - Lane: `D`
  - Files: `specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/actual-1920x1080.png`, `specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/auditoria-visual-agy.md`, `specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/paridad.md`
  - Depends on: T5
  - Verify: `Test-Path specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/actual-1920x1080.png; Test-Path specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/auditoria-visual-agy.md; Test-Path specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/paridad.md`
  - Detalle: ejecutar `scripts/visual/preparar-entorno.ps1 -SpecId ui-paridad-consola-gerencial -Puerto 3102`, `capture-ui.mjs --base http://127.0.0.1:3102 --ruta /admin/panel --out ...`, `paridad-html.mjs --ref ...consola_gerencial_admin/code.html --url http://127.0.0.1:3102/admin/panel --out ...`, y `comparar-agy.ps1 -Carpeta consola_gerencial_admin`. Espejar `actual-1920x1080.png` y `auditoria-visual-agy.md` en `evidencia/` y `stitch_professional_erp_frontend_interface/consola_gerencial_admin/`. Documentar tabla `| Zona | Referencia | Actual | Acción | Estado |`, dejar el servidor corriendo en `http://127.0.0.1:3102/admin/panel` (`admin` / `Paridad-Visual-1920`) y pausar para registrar la confirmación visual explícita del usuario en `evidencia/paridad.md`.
