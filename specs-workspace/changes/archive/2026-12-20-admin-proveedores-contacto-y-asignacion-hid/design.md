# Design: `admin-proveedores-contacto-y-asignacion-hid`

## 1. Decisiones Técnicas y Trade-offs

- **Migración aditiva (`0015_proveedores_contacto_y_asignacion.sql`):**
  - `ALTER TABLE proveedores ADD COLUMN email TEXT;`
  - `ALTER TABLE proveedores ADD COLUMN direccion TEXT;`
  - `ALTER TABLE proveedores ADD COLUMN contacto_nombre TEXT;`
  - `ALTER TABLE proveedores ADD COLUMN notas TEXT;`
  - Nueva tabla N:M:
    ```sql
    CREATE TABLE IF NOT EXISTS producto_proveedores (
        producto_id INTEGER NOT NULL REFERENCES productos(id) ON DELETE CASCADE,
        proveedor_id INTEGER NOT NULL REFERENCES proveedores(id) ON DELETE CASCADE,
        creado_ts INTEGER NOT NULL,
        PRIMARY KEY (producto_id, proveedor_id)
    );
    CREATE INDEX IF NOT EXISTS idx_producto_proveedores_proveedor_id
        ON producto_proveedores(proveedor_id);
    ```
  - **Trade-off:** Se evita agregar `proveedor_id` en `productos` porque un comercio real compra el mismo artículo a múltiples proveedores (coherente con el comparador de `Costo Aterrizado`) y no se alteran triggers de `productos_fts`.
  - **Compatibilidad:** Todas las columnas nuevas son `NULL` por defecto; `ingesta_repo.rs`, `mcp_repo.rs` y `compras_steps.rs` siguen operando sin cambios.

- **Normalización `es-AR` en búsqueda de proveedores:**
  - SQLite `LOWER()` solo pliega ASCII (`A-Z` → `a-z`). En `proveedores_repo::buscar_proveedores` (o filtro en `listar_proveedores`), cuando se recibe texto de búsqueda se aplica normalización Unicode en Rust (`normalizar_texto_busqueda` ya existente en `src/domain/catalogo.rs`) o `to_lowercase()` comparando contra la razón social, CUIT y contacto sin depender de `LOWER()` SQL.

- **Verificación de índice (`EXPLAIN QUERY PLAN`):**
  - La consulta `SELECT ... FROM producto_proveedores pp JOIN productos p ON p.id = pp.producto_id WHERE pp.proveedor_id = ?1 ORDER BY pp.creado_ts DESC, pp.producto_id ASC` debe emplear `idx_producto_proveedores_proveedor_id` (verificado con test unitario en `src/db/proveedores_repo.rs`).
  - La búsqueda de código en `asignar_producto_por_codigo` reutiliza la PK/UNIQUE de `producto_codigos(codigo)` (exact lookup ya indexado).

## 2. Contratos de Dominio (`src/domain/compras.rs`)

- Ampliar `ProveedorResumen`, `NuevoProveedorInput` y agregar `ActualizarProveedorInput` con:
  - `email: Option<String>` (`#[serde(default)]`)
  - `direccion: Option<String>` (`#[serde(default)]`)
  - `contacto_nombre: Option<String>` (`#[serde(default)]`)
  - `notas: Option<String>` (`#[serde(default)]`)
- Nuevo struct `ProveedorProductoItem { producto_id: i64, nombre: String, primer_codigo: Option<String>, precio_venta_centavos: i64, activo: bool, creado_ts: i64 }`.
- Nuevo struct `AsignarCodigoProveedorResponse { proveedor_id: i64, producto_id: i64, nombre: String, codigo: String, ya_asignado: bool }`.
- Validación de `email`: si es `Some` y no vacío tras `trim()`, exigir que contenga `@` con texto antes y después y sin espacios.
- Validación de `cuit`: `trim()`, único en `proveedores` excluyendo el propio `id` en edición (`WHERE cuit = ?1 AND id != ?2`).

## 3. Contratos HTTP / HTMX (`src/web/compras_routes.rs`)

Todas las rutas protegidas por `RequireAdmin` (`INV-SEC-01`, `403 Forbidden` para `CAJA`):

| Método | Ruta | Entrada | Salida |
| :--- | :--- | :--- | :--- |
| `GET` | `/admin/proveedores` | opcional `?q=` | HTML `admin/proveedores.html` o JSON `Vec<ProveedorResumen>` según `Accept` |
| `POST` | `/admin/proveedores` | JSON o Form (`NuevoProveedorInput`) | `201 Created` JSON (o fragmento HTMX si `HX-Request: true`) |
| `PUT` | `/admin/proveedores/{id}` | JSON o Form (`ActualizarProveedorInput`) | `200 OK` JSON (o fragmento HTMX si `HX-Request: true`); `404`/`409`/`422` |
| `GET` | `/admin/proveedores/{id}/productos` | path `id` | `200 OK` JSON o fragmento HTML de lista asignada si `HX-Request: true` |
| `POST` | `/admin/proveedores/{id}/productos/asignar-codigo` | JSON `{ "codigo": "..." }` | `200 OK` (`ya_asignado: false/true`) + fragmento/JSON; `404` si código inexistente o producto inactivo; `422` si código vacío |
| `DELETE` | `/admin/proveedores/{id}/productos/{producto_id}` | path `id`, `producto_id` | `200 OK` JSON o fragmento actualizado si `HX-Request: true` |

## 4. UI e Isla JS USB HID

- `templates/admin/proveedores.html`:
  - Mantiene gramática Blueprint Técnico (`panel`, `tech-table`, `btn`, `ctrl`, `alert-region`, `aria-live="polite"`).
  - Tabla de proveedores ampliada con columnas `Razón Social`, `CUIT`, `Contacto / Teléfono`, `Email`, `Dirección` y acciones (`Editar`, `Asignar productos`).
  - `<dialog id="dlg-proveedor">` nativo reutilizable para alta y edición.
  - Panel/sección de asignación rápida: selector `<select id="hid-proveedor-select">`, input `<input id="hid-codigo-input">` con `autocomplete="off"`, región `<div id="hid-feedback" aria-live="polite">` y tabla de productos asignados `<div id="proveedor-productos-lista">`.
- `static/proveedores-hid.js`:
  - JS vanilla estricto, sin `parseFloat`, sin dependencias externas.
  - Al presionar `Enter` (o submit del form HID), envía `fetch` `POST /admin/proveedores/{id}/productos/asignar-codigo` con `{ codigo }`.
  - Si `200 OK` y `ya_asignado: false`: anuncia `"Asignado: <nombre> (<codigo>)"` y refresca lista vía `htmx.ajax` o actualización del fragmento.
  - Si `200 OK` y `ya_asignado: true`: anuncia `"Ya asignado: <nombre> (<codigo>)"` sin duplicar.
  - Si `404`/`422`: anuncia error claro en `#hid-feedback`.
  - **En todos los casos:** limpia `input.value = ""` y ejecuta `input.focus()` para no interrumpir ráfagas de escaneo USB HID.

## 5. Notas sobre `source_of_truth.md`

- Ninguna regla base ni invariante (`INV-DB-*`, `INV-MONEY-*`, `INV-PERF-*`, `INV-SEC-*`) es contradicha.
- Si el usuario confirma posteriormente actualizar `source_of_truth.md`, se puede agregar `producto_proveedores` en la lista de tablas de Compras (`source_of_truth.md:86`). **No se edita automáticamente.**

## 6. Seguridad y Defecto Latente Detectado

- **RBAC (`INV-SEC-01`):** `RequireAdmin` en todos los endpoints nuevos y existentes de `/admin/proveedores*`.
- **Defecto latente fuera de alcance:** `src/db/mcp_repo.rs:275` usa `LOWER(razon_social) LIKE ?2` en SQLite, lo que no pliega caracteres no-ASCII `es-AR` (`Ñ`, `Á`, `É`). No se modifica en este cambio.
