# Diseño Técnico — `ui-paridad-consola-gerencial` (`V6-02`)

## 1. Decisiones de Entrevista Autónoma

Aplicadas según `ROADMAP_V6_PARIDAD_VISUAL.md` (§1, §2.2), `source_of_truth.md` y `.unchained/invariants.yaml` (`Opción A`):

1. **Contrato backend aditivo (sin romper JSON):** `DashboardResumen` conserva exactamente sus campos actuales para no romper `tests/steps/dashboard_backups_steps.rs`. Los datos nuevos de Stitch se exponen mediante estructuras dedicadas (`ConciliacionMedioPagoItem`, `DashboardPanelExtra`) pasadas al contexto MiniJinja.
2. **Exportación CSV real:** `GET /admin/panel/exportar-csv?periodo=hoy|7d|mes` protegido por `RequireAdmin`, devuelve `text/csv; charset=utf-8` con cabecera `Content-Disposition: attachment; filename="conciliacion-<periodo>.csv"` y columnas `medio_de_pago,operaciones,estado,monto_centavos,monto_ars`.
3. **Sidebar agrupado y compatible con tests:** `layouts/admin.html` agrupa los enlaces en `ADMINISTRACIÓN` y `OPERACIÓN` conservando todas las rutas reales (`Categorías`, `CSV`, `Papelera POS`, `API Tokens`). Para preservar `tests/steps/ui_stitch_paridad_steps.rs:93` (`html.contains("Consola Gerencial")`) y `tests/steps/web_ui_steps.rs:81` (`html.contains("Cerrar sesión")`):
   - `nav` o encabezado accesible conserva el texto `"Consola Gerencial"` (ej. `span.sr-only` o subtítulo de marca).
   - El botón ícono logout en el footer del operador incluye `aria-label="Cerrar sesión"` y `<span class="sr-only">Cerrar sesión</span>`.
4. **Alertas accionables reales:** `admin_dashboard_handler` consulta `consultar_alertas(&state.db)` y renderiza hasta 3 ítems reales (priorizando `stock_negativo`, `stock_bajo`, `transferencias_pendientes`, `desvio_margen`) con enlaces reales (`Reponer` → `/admin/inventario`, `Ordenar` → `/admin/compras`, `Pagar` → `/admin/compras`, `Conciliar` → `/admin/alertas`) y botón `Ver todas` → `/admin/alertas`. Cero estado efímero simulado.
5. **Respaldo 3-2-1 real:** se alimenta desde `alertas.ultimo_backup` (`backup_historial`), mostrando estado (`Verificado` / `Pendiente` / `Sin backups` / `Fallido`), fecha/método (`VACUUM INTO`) y mensaje real.

## 2. Guía UI/UX (`modern-web-guidance`)

Se aplicó la guía `responsive-table` de **Modern Web Guidance**:
- La tabla `Conciliación por medio de pago` usa `<table>` semántico con `<caption>`, `<thead>`, `<th scope="col">`, `<tbody>`, `tabular-nums` en columnas numéricas y wrapper `.ledger-table-wrap` con `tabindex="0"` y `role="region" aria-labelledby="..."`.
- Los paneles usan CSS Grid (`grid-cols-1 lg:grid-cols-12`) con `items-start` y sin bordes redundantes externos.
- El filtro temporal usa `role="group"` con `aria-pressed` / estado activo visual diferenciado en segmented control.

## 3. Contratos de Dominio y Base de Datos

### `src/domain/dashboard.rs` (Wave 0)
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConciliacionMedioPagoItem {
    pub medio_label: String,
    pub operaciones: i64,
    pub estado_label: String,
    pub estado_tone: String, // "success" | "warning" | "neutral"
    pub monto_centavos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardPanelExtra {
    pub margen_bp_str: String,          // ej. "30,9 %"
    pub clientes_cc_cantidad: i64,
    pub conciliacion: Vec<ConciliacionMedioPagoItem>,
    pub alertas_activas_total: usize,
    pub alertas_items: Vec<DashboardAlertaAccionable>,
    pub backup: AlertaBackupEstado,
    pub backup_fecha_str: Option<String>,
    pub backup_tamano_str: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DashboardAlertaAccionable {
    pub titulo: String,
    pub detalle: String,
    pub severidad: String, // "error" | "warning" | "info"
    pub accion_label: String, // "Reponer" | "Ordenar" | "Pagar" | "Conciliar"
    pub accion_href: String,
}
```
- Prohibido `f32`/`f64`: el porcentaje `margen_bp_str` se calcula con enteros `i64` / `rust_decimal` (`RoundingStrategy::MidpointAwayFromZero`) y formato `es-AR` con coma decimal.

### `src/db/dashboard_repo.rs` (Wave 1, Lane A)
- Nueva función `consultar_conciliacion_dashboard(db: &Database, periodo: PeriodoDashboard, ahora_ts: Option<i64>) -> Result<Vec<ConciliacionMedioPagoItem>, DashboardError>` sobre `DbReader` (`query_only = ON`) que agrupa `venta_pagos` en `[desde_ts, hasta_ts]` para:
  - `EFECTIVO` → `"Efectivo"` (`En caja`, `success`)
  - `TARJETA` → `"Débito / Tarjeta"` (`Acreditado`, `success`)
  - `TRANSFERENCIA` (`VERIFICADA`) → `"Transferencias verificadas"` (`Liquidado`, `success`)
  - `TRANSFERENCIA` (`PENDIENTE`) → `"Transferencias bancarias"` (`Por conciliar`, `warning`)
  - `CUENTA_CORRIENTE` → `"Cuenta Corriente"` (`A cobrar`, `neutral`)
- Conteo `clientes_cc_cantidad`: `SELECT COUNT(DISTINCT cliente_id) FROM cc_boletas WHERE estado = 'ABIERTA'`.
- Metadata del último backup: consulta opcional a `backup_historial` (`creado_ts`, `tamano_bytes`, `estado`).
- Todo con enteros `i64`.

### `src/web/templates.rs` (Wave 0)
- Agregar firmas compilables:
  - `render_admin_dashboard_panel(&self, username: &str, rol: &str, resumen: &DashboardResumen, extra: &DashboardPanelExtra, turno: Option<&TurnoCajaResumen>)`
  - `render_admin_dashboard_kpis_panel(&self, resumen: &DashboardResumen, extra: &DashboardPanelExtra)`
- Mantener `render_admin_dashboard`, `render_admin_dashboard_con_turno` y `render_admin_dashboard_kpis` delegando o pasando `DashboardPanelExtra::default()` para compatibilidad de firma.

### `src/web/dashboard_routes.rs` (Wave 1, Lane A)
- `admin_dashboard_handler`:
  - `wants_json(&headers)` → devuelve `Json(resumen)` sin cambios.
  - `is_htmx(&headers)` → devuelve `render_admin_dashboard_kpis_panel(&resumen, &extra)`.
  - HTML completo → devuelve `render_admin_dashboard_panel(..., &resumen, &extra, turno.as_ref())`.
- Nuevo handler `GET /admin/panel/exportar-csv` (`RequireAdmin`) que genera CSV real del período.

## 4. Cambios de UI y CSS

### `assets/stitch.input.css` → `static/stitch.css` (Wave 1, Lane C)
- Fuera de `@layer` (para prevalecer sobre `static/app.css` y evitar purge de Tailwind v3):
  - `.shell-nav-link, .sb-nav-btn { justify-content: flex-start; }`
  - `.sb-nav-badge { margin-left: auto; }`
  - Estilos para segmented control activo (`.period-btn--active`) y utilidades críticas usadas en `dashboard.html` / `dashboard_kpis.html` si Tailwind v3 no las emite.
- Recompilar con `npm run build:css`.

### `templates/layouts/admin.html` y `templates/partials/topbar_turno.html` (Wave 1, Lane B)
- Sidebar:
  - Brand header con `ME`, `Mini-ERP`, `LAN`, badge `ADMIN` (y botón colapso).
  - Dos secciones: `ADMINISTRACIÓN` (Dashboard/Panel Gerencial, Alertas, Inventario y Stock, Compras, Proveedores, Remarcador, Códigos & SKU, Categorías, CSV, Medios de Pago, Papelera POS, Backups 3-2-1, API Tokens, Sistema) y `OPERACIÓN` (Caja & Turnos, Mostrador POS).
  - Footer del operador con `username`, `Sesión local` y botón ícono logout (`aria-label="Cerrar sesión"` + `<span class="sr-only">Cerrar sesión</span>`).
  - Preservar literal `"Consola Gerencial"` en `aria-label` o `sr-only` del `<nav>`/`aside` (para `ui_stitch_paridad_steps.rs:93`).
- Topbar:
  - Badge de turno usando `.ledger-badge-success` / `.ledger-badge-neutral` (alto contraste en Plano Nocturno).
  - Botones `Estado /health`, `Atajos ?`, `Plano Nocturno T` con clase `.topbar-pill`.

### `templates/admin/dashboard.html` y `templates/admin/dashboard_kpis.html` (Wave 1, Lane B)
- Sin wrapper externo con borde redundante (`w-full max-w-7xl space-y-5`).
- Cabecera con `<h1>Consola Gerencial</h1>`, subtítulo y segmented control (`Hoy`, `Últimos 7 días`, `Mes actual`).
- En `dashboard_kpis.html` (mantiene `kpi-grid` y excluye `app-shell`/`<!DOCTYPE html>`):
  - 6 tarjetas KPI `tabular-nums` con badges tonales (`Facturado`, `Acreditado`, `Conciliar`, `%`, `clientes`, `Venc. 48h`).
  - Grilla inferior `grid-cols-1 lg:grid-cols-12 gap-4 items-start`:
    - `lg:col-span-7`: `Conciliación por medio de pago` + `<a href="/admin/panel/exportar-csv?periodo={{ resumen.periodo }}">Exportar CSV</a>` + tabla (`MEDIO DE PAGO`, `OPS.`, `ESTADO`, `MONTO ($)`).
    - `lg:col-span-5`: tarjeta `Alertas accionables` (conteo, items reales con `Reponer`/`Ordenar`/`Pagar`/`Conciliar`, botón/link `Ver todas`) + tarjeta `Respaldo 3-2-1 (GFS)` con estado real.

## 5. Estrategia de Tests y Evidencia Visual

- Reutilizar pasos existentes de `tests/steps/web_ui_steps.rs` y `tests/steps/ui_stitch_paridad_steps.rs` (sin romper `dashboard_backups_steps.rs`).
- Agregar pasos específicos de V6-02 en `tests/steps/ui_paridad_consola_gerencial_steps.rs` (registrado en `tests/steps/mod.rs` en Wave 2).
- Evidencia obligatoria en `specs-workspace/changes/ui-paridad-consola-gerencial/evidencia/`:
  - `actual-1920x1080.png`
  - `auditoria-visual-agy.md` (7 secciones forenses generadas por `scripts/visual/comparar-agy.ps1 -Carpeta consola_gerencial_admin`)
  - `paridad.md` (tabla `| Zona | Referencia | Actual | Acción | Estado |`, salida `paridad-html.mjs` y registro literal de confirmación visual humana).
