# Diseño Técnico: Panel Admin Catálogo y Códigos en Tiempo Real (`admin-catalogo-codigos-tiempo-real`)

## 1. Arquitectura y Preservación de Invariantes

- **Sin nueva migración SQL requerida:** El esquema actual (`0001_init.sql`, `0006_busqueda_fts5_y_codigos.sql`, `0007_remarcador_y_categorias.sql`) ya provee `productos`, `producto_codigos`, `productos_fts`, `categorias`, `stock_movimientos` y los triggers `trg_productos_fts_*` y `trg_producto_codigos_fts_*` (incluyendo `AFTER UPDATE ON producto_codigos`).
- **`INV-DB-01` / `INV-DB-02`:** Todas las escrituras pasan por `db.writer().execute(...)` dentro de `with_savepoint(...)` atómico (`BEGIN IMMEDIATE`). Las lecturas usan `db.reader().query(...)` (`query_only = ON`).
- **`INV-MONEY-01` / `INV-MONEY-02`:** Cero `f32`/`f64`. El input humano en `$ ARS` (`"1.500,50"` o `"1500.50"`) se parsea con aritmética decimal/entera exacta en Rust (`rust_decimal` / parser entero a `i64` centavos). El stock en `UN` se multiplica por `1000` (`i64` mili-unidades enteras) y en `Por peso g` se almacena `1 g = 1 mili-unidad` (`permite_fraccion = 1`, `unidad_medida = 'KG'`).
- **`INV-SEC-01`:** Todos los endpoints `/admin/codigos` y `/admin/productos*` exigen extractor `RequireAdmin`. Un usuario `CAJA` recibe `403 Forbidden`.

## 2. Dominio y Repositorio (`src/domain/catalogo.rs`, `src/db/catalogo_repo.rs`)

### Modelos nuevos / extendidos
- `ProductoConCodigos`: agregar `stock_minimo_mili: i64`, `rubro_id: Option<i64>`, `rubro_nombre: Option<String>`, `marca_id: Option<i64>`, `marca_nombre: Option<String>` para poder mostrar y editar todas las características en la fila y el modal.
- `CrearProductoRapidoInput`: `nombre`, `precio_venta_centavos: i64`, `permite_fraccion: bool`, `stock_mili: i64`, `stock_minimo_mili: i64`, `rubro_id: Option<i64>`, `marca_id: Option<i64>`, `activo: bool`, `codigo_inicial: Option<NuevoCodigoInput>`.
- `ActualizarProductoCatalogoInput`: `nombre`, `precio_venta_centavos: i64`, `permite_fraccion: bool`, `stock_mili: i64`, `stock_minimo_mili: i64`, `rubro_id: Option<i64>`, `marca_id: Option<i64>`, `activo: bool`, `usuario_id: i64`.
- `EditarCodigoInput`: `codigo: String`, `tipo: TipoCodigo`.

### Reglas de negocio en `catalogo_repo.rs`
1. **Búsqueda en vivo (`listar_productos_con_codigos`):**
   - Si `filtro` está vacío: lista primeros 200 productos ordenados por `activo DESC, nombre ASC`.
   - Si `filtro` tiene texto: prioriza coincidencia exacta en `producto_codigos` y usa `productos_fts MATCH ?` (con `normalizar_texto_busqueda` + `escape_fts5_trigram` reutilizando la lógica de `buscar_productos_fts`) cuando tiene `>= 2` caracteres (fallback `LIKE` para 1 carácter), manteniendo límite 200 y devolviendo también inactivos (porque en Admin sí deben verse y reactivarse productos inactivos).
2. **Alta rápida atómica (`crear_producto_rapido`):**
   - Valida `nombre` no vacío, `precio_venta_centavos >= 0`, `stock_mili >= 0`, `stock_minimo_mili >= 0`.
   - Normaliza `nombre_normalizado` con `normalizar_texto_busqueda`.
   - Determina `unidad_medida`: `"KG"` si `permite_fraccion`, `"UN"` si no.
   - Dentro de `with_savepoint`: inserta en `productos` (el trigger `trg_productos_fts_insert` indexa en `productos_fts`), si `stock_mili > 0` registra `stock_movimientos` (`motivo = 'ALTA_CATALOGO'`), y si hay `codigo_inicial`, valida normalización/unicidad e inserta en `producto_codigos` (el trigger `trg_producto_codigos_fts_insert` actualiza `productos_fts`). Si el código ya existe, retorna `CatalogoError::CodigoDuplicado` haciendo rollback del savepoint.
3. **Edición de producto (`actualizar_producto_catalogo`):**
   - Calcula `delta_stock = input.stock_mili - stock_actual`.
   - Actualiza `productos` (`nombre`, `nombre_normalizado`, `precio_venta_centavos`, `permite_fraccion`, `unidad_medida`, `stock_mili`, `stock_minimo_mili`, `categoria_id`, `marca_id`, `activo`). El trigger `trg_productos_fts_update` actualiza `productos_fts` automáticamente al cambiar `nombre_normalizado`.
   - Si `delta_stock != 0`, inserta en `stock_movimientos` (`cantidad_mili = delta_stock`, `motivo = 'AJUSTE_CATALOGO'`, `usuario_id`).
   - Retorna el `ProductoConCodigos` actualizado para re-renderizar la fila.
4. **Edición de código (`editar_codigo_producto`):**
   - Normaliza y valida el nuevo `codigo` + `tipo`.
   - Verifica pertenencia (`codigo_id` pertenece a `producto_id`) y unicidad en `producto_codigos WHERE codigo = ?1 AND id != ?2`.
   - Ejecuta `UPDATE producto_codigos SET codigo = ?1, tipo = ?2 WHERE id = ?3`. El trigger `trg_producto_codigos_fts_update` sincroniza `productos_fts` atómicamente.

## 3. Endpoints HTTP y Negociación HTMX (`src/web/catalogo_routes.rs`)

| Ruta | Método | Acción | Respuesta HTMX (`HX-Request: true`) | Respuesta JSON (`!HX-Request`) |
| :--- | :--- | :--- | :--- | :--- |
| `/admin/codigos` | `GET` | Listar/buscar | Si `HX-Target == "admin-codigos-tbody"` o `#admin-codigos-resultados`: renderiza parcial `_codigos_tabla.html`. Si navegación normal: página completa `codigos.html`. | N/A (HTML) |
| `/admin/productos` | `POST` | Alta rápida + código | Renderiza fila `<tr id="producto-row-{id}">` + OOB `#admin-codigos-feedback` + `HX-Trigger: erp:close-dialog` | `201 Created` + JSON `ProductoConCodigos` |
| `/admin/productos/{id}/actualizar` | `POST` | Editar producto | Renderiza fila `<tr id="producto-row-{id}">` (`hx-swap="outerHTML"`) + OOB `#admin-codigos-feedback` + `HX-Trigger: erp:close-dialog` | `200 OK` + JSON `ProductoConCodigos` |
| `/admin/productos/{id}/codigos` | `POST` | Asociar código | Renderiza fila `<tr id="producto-row-{id}">` (`hx-swap="outerHTML"`) + OOB `#admin-codigos-feedback` | `201 Created` + JSON `CodigoProductoDetalle` |
| `/admin/productos/{id}/codigos/{cid}/editar` | `POST` | Editar código | Renderiza fila `<tr id="producto-row-{id}">` (`hx-swap="outerHTML"`) + OOB `#admin-codigos-feedback` + `HX-Trigger: erp:close-dialog` | `200 OK` + JSON `CodigoProductoDetalle` |
| `/admin/productos/{id}/codigos/{cid}/eliminar` | `POST`/`DELETE` | Desvincular código | Renderiza fila `<tr id="producto-row-{id}">` (`hx-swap="outerHTML"`) + OOB `#admin-codigos-feedback` + `HX-Trigger: erp:close-dialog` | `200 OK` + `{"ok": true}` |

Errores (`409 Conflict`, `422 Unprocessable Entity`, `404 Not Found`): en modo HTMX devuelven alerta HTML (`role="alert"`) sin cerrar el diálogo (`HX-Retarget: #admin-codigos-feedback` o target inline del diálogo) y sin alterar la fila existente.

## 4. Interfaz Web y Modern Web Guidance (`templates/admin/codigos.html`)

Siguiendo **Modern Web Guidance** (`forms`, `accessibility`, `html`, `responsive-table`):
- `<search>` envolviendo el buscador en vivo con `hx-get="/admin/codigos"`, `hx-trigger="input changed delay:250ms, search, submit"`, `hx-target="#admin-codigos-tbody"` y soporte de atajo `F2`.
- `<dialog>` nativos (`showModal()`, `::backdrop`, `overscroll-behavior: contain`) para:
  - **Alta rápida de producto + código** (`#dlg-alta-producto`).
  - **Edición de características del producto** (`#dlg-editar-producto`) con campos humanos: `Precio ($ ARS)`, selector `Por Unidad (UN)` vs `Por Peso (g · $/kg)`, `Stock (UN o g)`, `Stock mínimo`, `Rubro`, `Marca`, `Activo`.
  - **Edición de código** (`#dlg-editar-codigo`) y **confirmación de desvinculación** (`#dlg-eliminar-codigo`).
- Tabla semántica (`<th scope="col|row">`, `<caption>`, `.num` tabular) con parcial reutilizable `templates/admin/_codigos_row.html` para garantizar idéntico renderizado entre carga inicial y respuestas HTMX de fila única.
- Cero unidades internas (`Mili-unidad`, `ctvs`, `Basis Points`) en HTML o JS. Cero `parseFloat(` en JS.

## 5. `SOURCE_OF_TRUTH_NOTES`

Ninguna. El diseño cumple estrictamente `source_of_truth.md` y `POS_OPERATIVO_V3.md §2 D6` sin requerir enmiendas a `source_of_truth.md`.
