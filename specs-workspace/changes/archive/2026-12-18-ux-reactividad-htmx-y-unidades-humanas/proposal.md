# Propuesta: `ux-reactividad-htmx-y-unidades-humanas`

- **Risk Tier:** `Tier 3` (Multi-módulo: handlers Axum en `src/web/*`, plantillas MiniJinja en `templates/**`, islas JS en `static/*.js` y contratos HTMX vs JSON).
- **Horizonte:** `now` (Active Increment #1 — Ref: `POS_OPERATIVO_V3.md §2 D1-D2`).

## Why

Actualmente la interfaz web de `erp-mini` presenta dos fricciones críticas detectadas en operación real:
1. Varios formularios y botones HTMX (`/caja/turnos/*`, `/admin/tokens*`, `/admin/sistema/*`, `/admin/codigos/*`, `/admin/alertas/*`, `/admin/categorias/*`) devuelven JSON crudo o redirigen sin actualizar de forma reactiva la vista ni cerrar los `<dialog>` nativos tras confirmar.
2. Múltiples vistas y scripts (`templates/pos/panel.html`, `templates/admin/alertas.html`, `templates/admin/dashboard_kpis.html`, `templates/admin/csv.html`, `static/busqueda-hid.js`, `static/pedidos-pos.js`) exponen unidades internas de backend (`Mili-unidad`, `mili-u`, `ctvs`, `centavos`, `Basis Points`), dificultando la lectura del operador.

## What Changes

1. **Negociación HTMX vs JSON (`D1`):** Todo endpoint mutador de UI inspecciona `HX-Request: true`:
   - Si proviene de HTMX (`HX-Request: true`), devuelve HTML semántico (fragmento actualizado / `hx-swap-oob` o `HX-Refresh: true` cuando cambia el layout completo como abrir/cerrar `Turno de Caja`) más `HX-Trigger: erp:close-dialog` en éxito `2xx`, y fragmento `.alert-danger` en errores `4xx`/`5xx` manteniendo abierto el `<dialog>`.
   - Si proviene de API (`!HX-Request`), preserva intacto el contrato `application/json` existente.
2. **Cierre automático y accesible de `<dialog>`:** `static/ui-shortcuts.js` escucha `erp:close-dialog` para cerrar el `<dialog[open]>` activo en éxito y permite swap controlado de alertas de error en `4xx`/`5xx`.
3. **Unidades humanas en toda la UI (`D2`):** Se incorporan filtros MiniJinja deterministas para cantidades según `permite_fraccion` (`UN` enteras si `0`, gramos `g` si `1`) y se reemplaza toda mención visible a `Mili-unidad`, `mili-u`, `ctvs`, `centavos` y `Basis Points` en `templates/**` y `static/*.js` propios por `UN`, `g`, `$` ARS y `%`, manteniendo intacto `INV-MONEY-01` en Rust y SQLite.

## Non-goals

- No se modifica el esquema SQLite ni los tipos `Centavos(i64)`, `MiliUnidades(i64)` y `BasisPoints(i64)` del dominio (`INV-MONEY-01`).
- No se implementa en este cambio el catálogo `medios_pago` (`medios-pago-costos-configurables`), el rediseño completo del mostrador `/pos/panel` (`pos-mostrador-operativo-y-cobro-directo`) ni el CRUD completo de `/admin/codigos` (`admin-catalogo-codigos-tiempo-real`).

## Falsified by

- Cualquier endpoint mutador UI listado que devuelva JSON crudo ante `HX-Request: true`, o que rompa su respuesta JSON ante `!HX-Request`.
- Cualquier ocurrencia de `Mili-unidad`, `mili-u`, `ctvs`, `centavos` (como texto visible en UI) o `Basis Points` en `templates/**` o islas JS propias bajo `static/*.js`.
- Cualquier `<dialog>` que permanezca abierto tras confirmación HTMX `2xx` o que se cierre ante un error `4xx`/`5xx`.

## Open Questions

Ninguna — decisiones `1A, 2A, 3A, 4A, 5A` cerradas en entrevista autónoma y alineadas con `POS_OPERATIVO_V3.md §2 D1-D2`.
