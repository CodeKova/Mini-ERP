# Diseño Técnico: `ux-reactividad-htmx-y-unidades-humanas`

## 1. Arquitectura de Negociación HTMX vs JSON (`D1`)

Se adopta una convención uniforme en `src/web/`:
- **Detección:** `is_hx_request(&headers)` verifica `HX-Request: true` (case-insensitive). Si está ausente, todos los endpoints preservan exactamente su contrato `application/json` y códigos HTTP actuales (`200`, `201`, `409`, `422`, `503`).
- **Cabeceras de control HTMX en éxito (`2xx`):**
  - `HX-Trigger: erp:close-dialog` para cerrar cualquier `<dialog[open]>` activo desde `static/ui-shortcuts.js`.
  - `HX-Refresh: true` cuando la mutación transforma el layout completo de la página (ej. abrir/cerrar `Turno de Caja`, crear/revocar tokens, mutaciones de usuarios/PIN/sesiones en `/admin/sistema`, crear/eliminar categorías, reactivar productos en `/admin/alertas` o asociar/eliminar códigos en `/admin/codigos`).
  - En mutaciones con feedback inline sin recarga completa (`/caja/turnos/movimientos`, `/admin/productos/evaluar-estados`), devolver fragmento HTML `.alert-success` (`role="status"`) + `HX-Trigger: erp:close-dialog`.
- **Manejo de errores (`4xx` / `5xx`) en HTMX:**
  - Devolver el status HTTP semántico (`401`, `403`, `409`, `422`, `503`) con cuerpo HTML `<div class="alert alert-danger" role="alert">...</div>` y **sin** `HX-Trigger: erp:close-dialog` ni `HX-Refresh`.
  - En `static/ui-shortcuts.js`, el listener `htmx:beforeSwap` permite intercambiar (`shouldSwap = true`) respuestas `4xx`/`5xx` cuando el servidor entrega un fragmento HTML `.alert-danger` (dirigiéndolo al contenedor `#...-feedback` del formulario/diálogo o al `#caja-feedback` si corresponde), evitando que HTMX descarte silenciosamente el error y manteniendo el `<dialog>` abierto para corrección del operador.

### Mapa de Endpoints Afectados

| Ruta | Handler (`src/web/`) | Comportamiento `HX-Request: true` (Éxito) | Comportamiento `!HX-Request` |
| :--- | :--- | :--- | :--- |
| `POST /caja/turnos/abrir` | `caja_routes::abrir_turno_handler` | `201` HTML + `HX-Refresh: true` + `HX-Trigger: erp:close-dialog` | `201` JSON `TurnoCaja` |
| `POST /caja/turnos/cerrar` | `caja_routes::cerrar_turno_handler` | `200` HTML + `HX-Refresh: true` + `HX-Trigger: erp:close-dialog` | `200` JSON `CierreTurno` |
| `POST /caja/turnos/movimientos` | `caja_routes::registrar_movimiento_handler` | `201` HTML `.alert-success` + `HX-Trigger: erp:close-dialog` | `201` JSON `MovimientoCaja` |
| `POST /admin/tokens` | `tokens_routes::admin_tokens_post` | `201` HTML con token generado + `HX-Trigger: erp:close-dialog` | `201` HTML completo (form clásico) |
| `POST /admin/tokens/{id}/revocar` | `tokens_routes::admin_tokens_revoke` | `200` HTML + `HX-Refresh: true` | `303 See Other` `/admin/tokens` |
| `POST /admin/sistema/*` | `sistema_routes::*` | Verificar que toda mutación HTMX emita `HX-Refresh: true` + `HX-Trigger: erp:close-dialog` en `2xx` y `.alert-danger` en `4xx`/`5xx` | JSON / Redirect existente |
| `POST /admin/productos/{id}/codigos*` | `catalogo_routes::*` | `200`/`201` HTML + `HX-Refresh: true` + `HX-Trigger: erp:close-dialog` | `200`/`201` JSON |
| `POST /admin/categorias*` | `catalogo_routes::*` | `200`/`201` HTML + `HX-Refresh: true` + `HX-Trigger: erp:close-dialog` | `200`/`201` JSON |
| `POST /admin/productos/evaluar-estados` | `dashboard_routes::evaluar_estados_handler` | `200` HTML `.alert-success` (o `HX-Refresh: true` si hubo transiciones) | `200` JSON |
| `POST /admin/productos/{id}/reactivar` | `dashboard_routes::reactivar_producto_handler` | `200` HTML + `HX-Refresh: true` + `HX-Trigger: erp:close-dialog` | `200` JSON |

## 2. Unidades Humanas en UI (`D2`) sin Alterar `INV-MONEY-01`

El dominio Rust y SQLite mantienen intactos `Centavos(i64)`, `MiliUnidades(i64)` y `BasisPoints(i64)`.
En `src/web/templates.rs` se agregan/usan filtros MiniJinja:
- `ars`: `Centavos(i64)` -> `$ 1.250,00` (ya existente).
- `pct_bp`: `BasisPoints(i64)` -> `5 %` / `12,50 %` (ya existente).
- `cantidad_humana(permite_fraccion)` / `unidad_humana(permite_fraccion)`:
  - Si `permite_fraccion == 0`: divide `mili / 1000` (entero) y formatea como `N UN` (ej. `5 UN`, `-2 UN`, nunca `5,000` ni `5000 Mili-unidad`).
  - Si `permite_fraccion == 1`: `1 MiliUnidad = 1 g`, formatea con separador de miles AR y sufijo `g` (ej. `350 g`, `1.500 g`).

### Limpieza de Plantillas y JS

- `templates/admin/dashboard_kpis.html`: reemplazar subtítulos `... centavos` y columna `Monto (centavos)` por `| ars` y `Monto ($)`.
- `templates/admin/alertas.html`: reemplazar `Stock (mili-u)` y `{{ item.stock_mili }}` por `Stock` y formato humano (`UN` / `g` según `permite_fraccion`, o `item.stock_mili` formateado).
- `templates/admin/csv.html`: reemplazar `Decimal (Mili-unidad)` por `Unidades enteras (UN) o gramos (g)`.
- `templates/pos/panel.html` y `templates/pos/buscar_resultados.html`: reemplazar etiquetas `Cantidad (Mili-unidad)` y `Descuento (Basis Points)` por `Cantidad (UN / g)` y `Descuento (%)`, y mostrar stock humano en resultados.
- `static/busqueda-hid.js`, `static/pedidos-pos.js`, `static/ui-shortcuts.js`: eliminar toda cadena visible `Mili-unidad`, `ctvs`, `centavos` y `Basis Points`, usando `ErpUi.formatCentavosArs`, `UN` / `g` y `%` (sin usar `parseFloat(` para cumplir `no-parsefloat-static-js`).

## 3. Estándares Modern Web Guidance Aplicados

- `<dialog>` nativo con `showModal()` y `::backdrop` (`overscroll-behavior: contain` sin `role="dialog"` ni `aria-modal` redundantes).
- Cierre declarativo/por evento únicamente en éxito (`HX-Trigger: erp:close-dialog`), preservando foco y estado ante errores `4xx`/`5xx`.
- Tablas semánticas (`<th scope="col|row">`, `.num` con `tabular-nums`) y regiones `aria-live="polite"` / `role="alert"`.

## 4. Notas sobre `source_of_truth.md`

Ninguna enmienda requerida a `source_of_truth.md`: `INV-DB-*`, `INV-MONEY-*`, `INV-PERF-*` e `INV-SEC-*` permanecen 100% intactas; los cambios son estrictamente de presentación y negociación HTTP HTMX en `src/web/`, `templates/` y `static/`.
