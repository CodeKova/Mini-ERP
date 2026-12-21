# Propuesta: Paridad Visual y HTML 1:1 — Consola Gerencial (`ui-paridad-consola-gerencial`)

- **Índice:** `V6-02` · **Horizonte:** `now` · **Risk Tier:** `Tier 3`
- **Carpeta Stitch:** `consola_gerencial_admin` · **Ruta:** `/admin/panel` · **Puerto:** `3102` · **Rol:** `ADMIN`
- **Dependencias:** `ui-paridad-acceso-login` (archivado)

## Why

La auditoría baseline de `V6-02` ([HALLAZGOS_BASELINE.md](../../../docs/design/stitch-referencias/HALLAZGOS_BASELINE.md)) registró paridad **Parcial** (`12/37`, `32.4%` crudo) con tres brechas de severidad Alta:

1. En `layouts/admin.html`, `.shell-nav-link` hereda `justify-content: space-between` de `static/app.css`, empujando los labels a la derecha lejos del ícono SVG; faltan las secciones `ADMINISTRACIÓN` / `OPERACIÓN` y el footer de sesión con botón ícono logout.
2. En la topbar, `Turno #1 Abierto` tiene bajo contraste sobre fondo oscuro y los controles (`Estado /health`, `Atajos ?`, `Plano Nocturno`) no usan `.topbar-pill`.
3. En `/admin/panel`, el contenido está envuelto en un contenedor redundante con borde, las 6 tarjetas KPI carecen de badges tonales y falta la grilla inferior 2 columnas de Stitch (`Conciliación por medio de pago` + `Exportar CSV`, `Alertas accionables` + `Ver todas` y `Respaldo 3-2-1 (GFS)`).

## What Changes

- **Shell transversal (`templates/layouts/admin.html`, `templates/partials/topbar_turno.html`, `assets/stitch.input.css` → `static/stitch.css`):**
  - Sobrescribir `.shell-nav-link` fuera de `@layer` a `justify-content: flex-start` para alinear ítems junto a su ícono SVG (badges con `ml-auto`).
  - Agrupar navegación en `ADMINISTRACIÓN` y `OPERACIÓN`, preservando los enlaces reales de `erp-mini` y las marcas exigidas por tests existentes (`"Consola Gerencial"`, `"Cerrar sesión"`).
  - Aplicar `.ledger-badge-success` al badge de turno y `.topbar-pill` a los controles de la barra superior.
- **Dashboard (`templates/admin/dashboard.html`, `templates/admin/dashboard_kpis.html`):**
  - Remover wrapper redundante con borde y usar segmented control temporal (`Hoy`, `Últimos 7 días`, `Mes actual`).
  - Agregar badges tonales (`Facturado`, `Acreditado`, `Conciliar`, `%`, `clientes`, `Venc. 48h`) en las 6 tarjetas KPI (`tabular-nums`).
  - Incorporar grilla inferior 7/5: `Conciliación por medio de pago` (con enlace/botón `Exportar CSV`), `Alertas accionables` (enlaces reales + `Ver todas`) y `Respaldo 3-2-1 (GFS)` real.
- **Backend (`src/domain/dashboard.rs`, `src/db/dashboard_repo.rs`, `src/web/dashboard_routes.rs`, `src/web/templates.rs`):**
  - Agregar consulta `i64` (sin `f64`) de conciliación por medio de pago y conteo de clientes CC, manteniendo intacto el JSON de `DashboardResumen`.
  - Agregar endpoint real `GET /admin/panel/exportar-csv?periodo=...` (`RequireAdmin`).
- **Evidencia visual (`evidencia/`):**
  - Captura `1920x1080` en `127.0.0.1:3102/admin/panel`, reporte `paridad-html.mjs` y auditoría forense `comparar-agy.ps1 -Carpeta consola_gerencial_admin`, más confirmación explícita del usuario.

## Non-goals

- No modificar `data/erp-mini.db`, `source_of_truth.md` ni agregar CDNs externos.
- No remediar otras pantallas (`V6-03`..`V6-15`) ni la latencia de `/admin/alertas` (`131 ms` observados en 80k productos).
- No crear datos mock ni botones sin respaldo funcional real.

## Falsified by

- Cualquier ítem del sidebar alineado a la derecha, badge de turno ilegible o presencia de CDNs externos.
- Ausencia de `Conciliación por medio de pago`, `Alertas accionables`, `Respaldo 3-2-1 (GFS)` o respuesta HTML sin `kpi-grid` / con `app-shell` en peticiones HTMX.
- Ruptura de contratos JSON/HTML verificados por `dashboard_backups_steps.rs`, `ui_stitch_paridad_steps.rs` o `web_ui_steps.rs`.
- Falta de confirmación visual del usuario en `evidencia/paridad.md`.

## Open Questions

| ID | Pregunta | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-V6-02-01` | Sin incógnitas abiertas; `OQ-V6-01..06` resueltas en `specs-workspace/roadmap.md`. Confirmación visual humana pendiente al cierre de `/spec-apply`. | Product Owner | Revisión en `http://127.0.0.1:3102/admin/panel` |
