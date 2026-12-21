# Evidencia de Paridad Visual y HTML — `ui-paridad-consola-gerencial` (`V6-02`)

- **Ruta evaluada:** `http://127.0.0.1:3102/admin/panel`
- **Resolución:** `1920x1080` (**Plano Nocturno**) — recaptura post-remediación visual (`Lane B` + `Lane C`)
- **Referencia Stitch:** `stitch_professional_erp_frontend_interface/consola_gerencial_admin/` (`code.html` + `referencia-1920x1080.png`)
- **Captura actual:** [actual-1920x1080.png](actual-1920x1080.png) (`175947` B)
- **Auditoría forense `agy`:** [auditoria-visual-agy.md](auditoria-visual-agy.md) (`43842` B, 7 secciones obligatorias validadas)
- **Base de datos:** copia aislada en `data/visual/ui-paridad-consola-gerencial/erp-mini.db` (origen `c:\Users\codek\Documents\Dev\Mini-ERP\data\erp-mini.db` sin modificar).
- **Credenciales de entorno visual:** `admin` / `Paridad-Visual-1920`

## Tabla de Paridad por Zona (Post-Remediación)

| Zona | Referencia | Actual | Acción | Estado |
| :--- | :--- | :--- | :--- | :--- |
| Topbar — SVGs `/health` y tema `Plano Nocturno` | Íconos acotados (`~14–16px`), texto completo visible | SVGs acotados (`14×14px` / `16×16px`), texto `Plano Nocturno` íntegro, sin desbordamientos | Resuelto en remediación `Lane B` + `Lane C` | **OK** |
| Topbar — Contenedor `48px` y utilidades | Barra `48px`, `#0d131f`, borde `1px solid #1e293b`, pill y contraste legible | `.topbar.app-topbar` `48px` delimitada; conserva `Estado /health`, `Atajos ?` y badge de turno real (extra respecto a ref. estática) | Funcional / diferencia intencional de producto | **OK (detalles menores `agy` #5)** |
| Sidebar — Agrupación y alineación | `ADMINISTRACIÓN` / `OPERACIÓN`, enlaces SVG alineados a la izquierda | Secciones `ADMINISTRACIÓN` (14 módulos reales vs. 10 mock) y `OPERACIÓN`; `.shell-nav-link` con `justify-content: flex-start` y `text-align: left` | Menor: quiebre `Mini- / ERP` por botón `⇄` (`~74px` vs `50px`) y badge numérico de alertas | **OK con menores (`agy` #1, #6, #12)** |
| Tarjetas KPI (×6) | 6 cards elevadas (`#121a29`, borde `#243044`, `radius: 8px`, `padding`), valor `26–28px`, badges tonales | 6 `.ledger-kpi` con superficie `#121a29`, borde, padding, `.kpi-value` `26px` bold `tabular-nums` y badges tonales | Menor: color semántico en montos warning/danger y unificar badges sólidos vs. translúcidos | **OK con menores (`agy` #4, #7, #8)** |
| Layout inferior `7/5` (`1.4fr / 1fr`) | Grid 2 columnas: `Conciliación por medio de pago` izquierda + stack `Alertas accionables` / `Respaldo 3-2-1 (GFS)` derecha | `.dashboard-lower-grid` renderiza 2 columnas reales con `.dashboard-aside-stack` y `.ledger-card` | Menor: wrapper con borde sobre cabecera de tabla, eje vertical `~14px`, padding de filas | **OK con menores (`agy` #2, #3, #11)** |
| Exportar CSV de conciliación | Acción `Exportar CSV` junto a tabla | Enlace real `GET /admin/panel/exportar-csv?periodo=...` con `RequireAdmin` y headers CSV | Verificado por BDD (`T5`) | **OK** |
| Alertas accionables y Respaldo 3-2-1 (GFS) | Tarjetas con enlace `Ver todas` y trazabilidad de backup | Renderizados dentro de `.ledger-card`; sin alertas en DB aislada (`Sin alertas activas en este momento.`); fecha ISO en backup | Menor: localización `es-AR` de fecha backup (`agy` #10) | **OK con menores (`agy` #9, #10)** |
| CDNs externos | Sin dependencias externas | `0` referencias a CDNs externos en `/admin/panel` | Verificado por BDD (`T5`) | **OK** |

## Salida de `paridad-html.mjs`

- Archivo: `target/unchained-swarm/ui-paridad-consola-gerencial/paridad.json`
- Cobertura estructural: **`31/36 (86.1%)`**
- Presentes (31): `Panel Gerencial`, `Inventario y Stock`, `Compras`, `Proveedores`, `Remarcador`, `Códigos & SKU`, `Medios de Pago`, `Backups 3-2-1`, `Sistema`, `Caja & Turnos`, `Mostrador POS`, `Plano Nocturno`, `Consola Gerencial`, `Hoy`, `Últimos 7 días`, `Mes actual`, `Indicadores — Hoy`, `Ventas devengadas`, `Dinero real percibido`, `Margen bruto estimado`, `Deuda CC a cobrar`, `Deuda a proveedores`, `Conciliación por medio de pago`, `Exportar CSV`, `Medio de pago`, `Ops.`, `Estado`, `Monto ($)`, `Alertas accionables`, `Ver todas`, `Respaldo 3-2-1 (GFS)`.
- Faltantes (5) — **excepciones justificadas (datos mock/dinámicos de la referencia estática):**
  1. `Alertas 4` — contador dinámico; la DB aislada actual tiene `0` alertas activas.
  2. `Transferencias (3)` — contador dinámico; en la vista real se renderiza `Transferencias (0)` según DB real.
  3. `Reponer` — acción por fila de alerta de stock bajo (solo visible con alertas activas).
  4. `Ordenar` — acción por fila de alerta de reposición (solo visible con alertas activas).
  5. `Pagar` — acción por fila de alerta de vencimiento de proveedor (solo visible con alertas activas).

## Resumen de `auditoria-visual-agy.md` (Post-Remediación)

El reporte forense (`43.842` B, 7 secciones obligatorias validadas) confirma la **resolución total de las brechas críticas** de la captura inicial:
- **Resueltos:** desbordamiento SVG en `/health` y `Plano Nocturno`; tarjetas `.ledger-kpi` (×6) y `.ledger-card` visibles con superficie `#121a29`, borde y padding; grilla inferior `7/5` (`1.4fr / 1fr`) en 2 columnas reales; `.topbar.app-topbar` `48px` delimitada.
- **Menores / funcionales remanentes:** quiebre `Mini- / ERP` por botón `⇄` (`~74px` vs `50px` en cabecera sidebar), eje vertical `~14px` entre título y contenido anidado, wrapper con borde sobre cabecera de tabla `Conciliación por medio de pago`, mezcla de badges translúcidos vs. sólidos, color semántico en montos KPI warning/danger, 14 módulos reales vs. 10 mock en sidebar y fecha ISO vs. `DD/MM/YYYY HH:MM UTC` en `Respaldo 3-2-1 (GFS)`.

## Confirmación del usuario

- **Estado:** **APROBADA**
- **Fecha:** `2026-12-21T06:15:28-03:00`
- **Entorno revisado:** `http://127.0.0.1:3102/admin/panel` (usuario: `admin` / contraseña temporal de prueba: `123` sobre la copia aislada `data/visual/ui-paridad-consola-gerencial/erp-mini.db`).
- **Texto literal:** `"lo veo bien, confirmacion humana aprobada"`
