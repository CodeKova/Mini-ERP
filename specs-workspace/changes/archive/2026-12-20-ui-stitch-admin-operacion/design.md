# Design: `ui-stitch-admin-operacion`

## 1. Contexto y decisiones arquitectónicas

Este cambio integra las 5 pantallas operativas de `ADMIN` bajo el shell **Mini-ERP Ledger** (`templates/layouts/admin.html`) sin introducir CDNs externos, dependencias JS nuevas ni migraciones SQLite destructivas.

| Pantalla | Ruta | Plantillas | Backend | JS preservado |
| :--- | :--- | :--- | :--- | :--- |
| Consola Gerencial | `/admin/panel` | `dashboard.html`, `dashboard_kpis.html` | `dashboard_routes.rs` (existente) | `ui-shortcuts.js` |
| Alertas | `/admin/alertas` | `alertas.html`, `_alertas_contenido.html` | `dashboard_routes.rs` (`?tipo=` HTMX) | `ui-shortcuts.js` |
| Inventario y Stock | `/admin/inventario` + `POST /admin/inventario/ajustar` | `inventario.html`, `_inventario_tabla.html` | `inventario_routes.rs` + `inventario_repo.rs` + `domain/inventario.rs` | `ui-shortcuts.js` |
| Compras | `/admin/compras` | `compras.html` | `compras_routes.rs` (existente) | `compras.js` |
| Proveedores | `/admin/proveedores` | `proveedores.html`, `_proveedor_productos_fragment.html`, `comparador_fragment.html` | `compras_routes.rs` (existente) | `proveedores-hid.js` |

## 2. Contrato de Inventario y Stock (`/admin/inventario`)

### Lectura (`DbReader`, `query_only = ON`)
- Consulta `productos` + `LEFT JOIN categorias` + últimos movimientos recientes de `stock_movimientos`.
- Filtros por query string (`?q=&categoria_id=&estado=`):
  - `estado`: `todos` (default), `negativo` (`stock_mili < 0`), `critico` (`activo = 1 AND stock_minimo_mili > 0 AND stock_mili >= 0 AND stock_mili <= stock_minimo_mili`), `normal`, `inactivo`.
  - `q`: búsqueda case-insensitive Unicode `es-AR` (`Ñ`, `Á`, `É`) normalizando en Rust (`.to_lowercase()`) o comparando contra `nombre_normalizado` (reutilizando `normalizar_texto` de `src/domain/busqueda.rs` si existe) para evitar las limitaciones ASCII de `LOWER()` en SQLite.
- Si `HX-Request: true` → devuelve fragmento `admin/_inventario_tabla.html`.
- Si `Accept: application/json` → devuelve payload JSON estructurado (`productos`, `movimientos`, `resumen`).
- De lo contrario → renderiza página completa `admin/inventario.html` extendiendo `layouts/admin.html`.

### Escritura auditada (`POST /admin/inventario/ajustar`, `DbWriter`)
- Protegido estrictamente por `RequireAdmin`.
- Entrada (`AjusteStockInput`, JSON o Form):
  - `producto_id: i64` (> 0)
  - `cantidad_mili: i64` (!= 0; positivo = ingreso/sobrante, negativo = merma/faltante)
  - `motivo: String` (tras `trim()`, `3..=240` caracteres)
- Validaciones previas:
  - `cantidad_mili == 0` o `motivo` fuera de rango → `422 Unprocessable Entity`.
  - Producto inexistente → `404 Not Found`.
- Transacción atómica con `SAVEPOINT` en `DbWriter`:
  1. Verifica existencia del producto y obtiene `stock_mili` actual.
  2. Calcula `stock_nuevo = stock_actual.checked_add(cantidad_mili)` (rechaza overflow).
  3. `UPDATE productos SET stock_mili = ?1 WHERE id = ?2`.
  4. `INSERT INTO stock_movimientos (producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts) VALUES (?1, ?2, ?3, 'AJUSTE_MANUAL', NULL, ?4, ?5)`.
  5. `INSERT INTO admin_auditoria (usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts) VALUES (?1, 'INVENTARIO_AJUSTE_MANUAL', 'producto', ?2, ?3, ?4)`.
- Si `HX-Request: true`, responde con tabla/fragmento actualizado o alerta accesible (`aria-live="polite"` + cabecera `HX-Trigger` para refrescar la tabla y los KPIs).

## 3. Contrato de Alertas (`/admin/alertas`)

- Se agrega query parameter opcional `?tipo=todas|stock|rotacion|margen|backup` en `admin_alertas_handler`.
- Cuando `HX-Request: true`, renderiza `templates/admin/_alertas_contenido.html` con las secciones filtradas sin recargar el documento completo.
- Se mantiene intacta la respuesta JSON existente (`Accept: application/json`) y el presupuesto de latencia `< 5 ms` usando los índices de `0008_dashboard_alertas_y_backups.sql`.

## 4. Reutilización de diseño Ledger y Modern Web Guidance

- Se reutilizan `templates/layouts/admin.html`, `static/app.css` y `static/stitch.css` (`darkMode: 'class'`, **Plano Nocturno** por defecto, **Papel Técnico** vía `#btn-theme`).
- **Modern Web Guidance:** siguiendo las guías `responsive-table` y `dialog`, todas las tablas usan `<div class="table-wrap" tabindex="0" role="region" aria-labelledby="...">`, `<thead>`, `<th scope="col">`, `<tbody>` con `<th scope="row">` cuando aplica, y `tabular-nums` en montos/mili-unidades; los modales usan `<dialog>` nativo con `aria-labelledby`, foco inicial y cierre por `Esc`.
- Se preservan los IDs y selectores de `static/compras.js` (`#compra-factura-form`, `#compra-items-grid`, `#compra-add-item`, `#compra-submit-btn`) y `static/proveedores-hid.js` (`#dlg-proveedor`, `#hid-asignar-form`, `#hid-codigo-input`, `#comparador-form`).
- Si se introducen clases Tailwind nuevas no presentes en `static/stitch.css`, recompilar `static/stitch.css` offline manteniendo `node_modules/` fuera de git.

## 5. Auditoría preventiva DB/SQLite y Seguridad

- Sin `f32`/`f64` en `src/domain/**` ni `src/db/**`; sin `parseFloat(` en `static/*.js` propios.
- Caso no-ASCII `es-AR` (`Caño Ñandú Eléctrico Ávila`) cubierto en BDD y test de repositorio.
- Auditoría de `EXPLAIN QUERY PLAN` sobre la consulta de alertas/inventario para confirmar uso de índices existentes y ausencia de regresiones en `INV-PERF-01`.
- Sin impacto en `source_of_truth.md` (los ajustes manuales auditados en `stock_movimientos` y `admin_auditoria` respetan `INV-DB-01`, `INV-DB-02`, `INV-MONEY-01` y `INV-SEC-01`).
