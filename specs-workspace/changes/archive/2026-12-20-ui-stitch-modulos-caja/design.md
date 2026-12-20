# Diseño Técnico: `ui-stitch-modulos-caja`

## 1. Decisiones Arquitectónicas y Aislamiento RBAC

- **Layout unificado `templates/layouts/caja.html`:** Las 5 plantillas operativas de `CAJA` (`templates/caja/panel.html`, `templates/pos/panel.html`, `templates/caja/clientes.html`, `templates/caja/cuentas_corrientes.html`, `templates/caja/devoluciones.html`) más la nueva vista `templates/caja/arqueo_ciego.html` extienden `templates/layouts/caja.html`.
- **Separación estricta `CAJA` vs `ADMIN` en Arqueo:**
  - `GET /admin/caja/turnos/{id}/arqueo` (`RequireAdmin`) permanece intacto y sigue renderizando `templates/caja/arqueo.html` con `saldo_teorico_centavos` y `diferencia_centavos`.
  - Se agrega `GET /caja/arqueo` (`RequireCaja`), que consulta el `Turno de Caja` activo o el último turno cerrado del propio operador (sin exponer `saldo_teorico_centavos`, `diferencia_centavos`, costos, márgenes, ganancias ni enlaces `/admin/*`) y renderiza `templates/caja/arqueo_ciego.html`.
- **Aritmética y formato monetario (`INV-MONEY-01`/`02`):** Todos los importes se calculan en `i64` (centavos) y `Mili-unidad`, con redondeo `MidpointAwayFromZero` y renderizado vía filtro MiniJinja `ars` (`$ 1.250,00`) y `cantidad_humana`. Prohibido `f32`/`f64` en `src/domain/**` y `src/db/**`, y prohibido `parseFloat(` en `static/*.js`.

## 2. Contrato de Búsqueda HTMX de Tickets (`Devoluciones`)

- **Ruta:** `GET /caja/devoluciones/buscar-tickets?q=<termino>` protegida con `RequireCaja`.
- **Comportamiento:**
  - Consulta de solo lectura sobre el pool `query_only = ON` (`LIMIT 20`, orden descendente por `v.id`).
  - Si `q` es numérico positivo, prioriza coincidencia exacta por `v.id = ?`.
  - Si `q` es texto libre, filtra sobre nombre/documento del cliente o número de comprobante aplicando normalización case-insensitive **Unicode `es-AR`** en Rust o SQLite (sin depender del `LOWER()` ASCII de SQLite para `Ñ`, `Á`, `É`, `Í`, `Ó`, `Ú`, `Ü`), evitando falsos negativos.
  - Devuelve parcial HTML `templates/caja/_devoluciones_tickets.html` con campos estrictamente operativos: `venta_id`, fecha/hora, cliente, medio principal y total formateado en `es-AR`, más botón declarativo para cargar el `venta_id` en el formulario de **Devolución**.
  - **Cero exposición sensible:** Nunca incluye `costo`, `margen`, `ganancia` ni enlaces `/admin/*`.
- **Rendimiento:** Verificar con `EXPLAIN QUERY PLAN` que la consulta por `id` use `SEARCH` por PK y que la búsqueda acotada no introduzca locks sobre el escritor único.

## 3. Estética Mini-ERP Ledger y Modern Web Guidance

Se aplican las guías recuperadas de **Modern Web Guidance** (`responsive-table` y `dialog`):
- **Tablas responsivas y accesibles (`responsive-table`):** Envolver las tablas de carrito POS, clientes, cuentas corrientes y resultados de tickets en `<div class="table-wrap" role="region" tabindex="0" aria-label="...">` con encabezados `<thead>` / `<th scope="col">` y cifras con `tabular-nums`.
- **Diálogos nativos accesibles (`dialog`):** Preservar `<dialog>` nativos (`#modal-arqueo-ciego`, `#modal-confirmar-devolucion`, `#dlg-doc`, modales de POS) con `aria-labelledby`, cierre con `Esc` y retorno de foco.
- **Atajos e islas JS existentes:** Conservar intactos todos los `id`, `name`, `data-shortcut-*`, `data-modal-*`, `aria-live`, `hx-*` y scripts vanilla (`busqueda-hid.js`, `pedidos-pos.js`, `devoluciones.js`, `ui-shortcuts.js`).
- **Offline-first:** Reutilizar `static/stitch.css` y `static/app.css`. Si se requieren utilidades Tailwind adicionales, compilarlas de forma offline hacia `static/stitch.css` manteniendo `node_modules/` fuera de git.

## 4. Cumplimiento de `source_of_truth.md`

- No se requieren enmiendas a `source_of_truth.md`. El diseño refuerza `INV-DB-01/02`, `INV-MONEY-01/02`, `INV-SEC-01` y la regla de **Arqueo Ciego** (§3.2).

## 5. Trade-offs Evaluados

- **Separar `arqueo_ciego.html` vs condicionales en `arqueo.html`:** Se eligió plantilla separada para eliminar por construcción el riesgo de filtrar `saldo_teorico_centavos` o `diferencia_centavos` al rol `CAJA` ante errores de plantilla.
- **Búsqueda HTMX server-side vs filtrado en cliente:** Se eligió HTMX server-side (`LIMIT 20`) para escalar sin precargar cientos de tickets en memoria del navegador y respetar `es-AR` Unicode.
