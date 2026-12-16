# Diseño Técnico: `busqueda-fts5-y-teclado-hid`

## 1. Contexto y Decisiones Congeladas (`1A–10A`)

Este incremento implementa búsqueda rápida `FTS5` trigram, múltiples códigos por producto (`producto_codigos`), atajos de teclado y captura global de lectores `USB HID` sobre **Rust + Axum + MiniJinja + HTMX + Isla JS Vanilla + SQLite (`rusqlite`)**, manteniendo apego estricto a `INV-DB-01/02`, `INV-MONEY-01`, `INV-PERF-01`, `INV-SEC-01` y al sistema de diseño de `static/app.css`.

Decisiones cerradas en `/spec-interview`:
1. **Umbral y heurística `USB HID` (`1A`):** Umbral por defecto `65 ms` entre teclas, configurable en backend vía `ERP_HID_MAX_INTERVAL_MS` (inyectado en HTML mediante `data-hid-max-interval-ms`) y override local por terminal en `localStorage` (`erp_hid_max_interval_ms`). Ráfaga mínima `>= 4` caracteres y terminador `Enter`; captura global activa fuera de campos editables o al detectar ráfaga completa sin contaminar inputs de montos o motivos.
2. **Atajos fijos (`2A`):** `F2` enfoca el buscador de productos; `F4` enfoca la cantidad del ítem activo; `F9` envía el `Pedido POS` (en `/pos/panel`) o confirma el cobro (en `/caja/panel`); `Esc` limpia la búsqueda, cierra sugerencias y cancela la acción/foco activo (`preventDefault()` en `F2`/`F4`/`F9`).
3. **Alcance catálogo/códigos (`3A`):** Búsqueda FTS5/exacta en POS y Caja + gestión de múltiples códigos (`SKU`, `EAN13`, `OTRO`) en `producto_codigos` sobre productos existentes. No incluye ABM de rubros/marcas (diferido a `remarcador-masivo-y-csv`).
4. **Sincronización `FTS5` y normalización (`4A`):** 1 fila en `productos_fts` por producto (`codigo` = concatenación separada por espacios de todos sus códigos), sincronizada por triggers SQLite en `productos` y `producto_codigos` + backfill inicial idempotente en `migrations/0006_busqueda_fts5_y_codigos.sql`. Normalización en Rust puro (`áéíóúü -> aeiouu`, `ñ -> n`, minúsculas ASCII/UTF-8 y colapso de espacios). Lookup exacto en `producto_codigos.codigo` con prioridad; fallback `LIKE` para `< 3` caracteres; `productos_fts MATCH` con tokens escapados para `>= 3` caracteres.
5. **Casos borde y negativos (`5A`):** Mostrador POS/Caja filtra `activo = 1` por defecto. Un código inexistente o de producto inactivo devuelve `404` + alerta accesible (`aria-live="polite"`) sin perder foco ni carrito. Un código duplicado al asociar devuelve `409 Conflict` indicando `producto_id` y `nombre` del propietario actual.
6. **Carrito en memoria en Isla JS (`6A`):** Un escaneo válido o selección con `Enter` agrega `1000` `Mili-unidad` por defecto al carrito en memoria; si el producto ya existe y `permite_fraccion = 0`, incrementa `+1000` `Mili-unidad` y conserva el foco listo para otro escaneo; si `permite_fraccion = 1`, enfoca el campo cantidad (`F4`).
7. **RBAC (`7A`):** Búsqueda y lookup exacto protegidos con `RequirePos` (`ADMIN`, `CAJA`, `VENDEDOR`, siempre `activo = 1`). Vista y gestión (`GET`/`POST`/`DELETE`) de `producto_codigos` (incluyendo productos inactivos) restringidas a `RequireAdmin` (`ADMIN`) bajo `/admin/codigos*`.
8. **Normalización y validación de `codigo` (`8A`):** `trim()` + `to_ascii_uppercase()`, preservando ceros a la izquierda, guiones y barras. Rechaza vacío o `> 64` caracteres (`422`). Cuando `tipo = 'EAN13'`, exige exactamente 13 dígitos numéricos (`0..=9`); `SKU` y `OTRO` admiten formato alfanumérico libre.
9. **Negociación HTMX/JSON y ranking (`9A`):** Mismo endpoint negociado por header `HX-Request: true` (fragmento HTML con tokens y clases de `static/app.css`) vs JSON por defecto. Límite `20` resultados, ordenados por: (1) coincidencia exacta de código, (2) ranking `bm25(productos_fts)` (o prefijo en `< 3` chars), (3) `nombre ASC`.
10. **Estrategia de testing (`10A`):** Máquina de estados pura en `static/busqueda-hid.js` testeada con `node --test` (reloj simulado, cero dependencias npm) + tests de integración Rust/Axum/SQLite + escenarios BDD `cucumber-rs`.

## 2. Migración SQLite (`migrations/0006_busqueda_fts5_y_codigos.sql`)

Se extiende [src/db/migrations.rs](file:///c:/Users/codek/Documents/Dev/Mini-ERP/src/db/migrations.rs) para registrar `0006_busqueda_fts5_y_codigos` de forma idempotente:
- Índice `CREATE INDEX IF NOT EXISTS idx_producto_codigos_producto_id ON producto_codigos(producto_id);` para acelerar `GROUP_CONCAT` y consultas de códigos por producto.
- Triggers sobre `productos` (`AFTER INSERT`, `AFTER UPDATE OF nombre_normalizado`, `AFTER DELETE`) y sobre `producto_codigos` (`AFTER INSERT`, `AFTER UPDATE`, `AFTER DELETE`) que recalculan la fila única en `productos_fts` (`DELETE FROM productos_fts WHERE producto_id = ...` + `INSERT INTO productos_fts(producto_id, nombre_normalizado, codigo) ...` con `COALESCE(GROUP_CONCAT(codigo, ' '), '')`).
- Backfill idempotente inicial: reconstruye `productos_fts` desde `productos` LEFT JOIN `producto_codigos` para garantizar consistencia con cualquier dato previo.

## 3. Arquitectura de Módulos y Contratos

### 3.1 Configuración y Dominio (`src/config.rs`, `src/domain/catalogo.rs`)
- `Config::hid_max_interval_ms: u64` (default `65`, leído desde `ERP_HID_MAX_INTERVAL_MS`, rechazando `0` o texto inválido).
- `normalizar_texto_busqueda(input: &str) -> String`: convierte a minúsculas, mapea `á/à/ä/â -> a`, `é/è/ë/ê -> e`, `í/ì/ï/î -> i`, `ó/ò/ö/ô -> o`, `ú/ù/ü/û -> u`, `ñ -> n`, colapsa espacios múltiples y aplica `trim()`.
- `normalizar_y_validar_codigo(codigo: &str, tipo: TipoCodigo) -> Result<String, CatalogoError>`: `trim()` + `to_ascii_uppercase()`, valida `1..=64` chars y 13 dígitos ASCII si `tipo == TipoCodigo::Ean13`.
- DTOs: `TipoCodigo` (`Sku`, `Ean13`, `Otro`), `ProductoBusquedaItem` (incluye `id`, `nombre`, `precio_venta_centavos`, `stock_mili`, `unidad_medida`, `permite_fraccion`, `codigo_match`, `es_match_exacto`), `CodigoProductoDetalle`, `ProductoConCodigos`, `NuevoCodigoInput`.
- Errores tipados `CatalogoError` (`thiserror`): `ProductoNoEncontrado`, `CodigoNoEncontrado`, `CodigoInvalido(String)`, `CodigoDuplicado { codigo, producto_id, producto_nombre }`, `CodigoNoPertenece`, `Db(DbError)`.

### 3.2 Repositorio SQLite (`src/db/catalogo_repo.rs`)
- **Lecturas en `DbReader` (`query_only = ON`):**
  - `buscar_productos(conn, query, solo_activos, limit)`: normaliza la consulta; si está vacía retorna `[]`.
    - Lookup exacto prioritario contra `producto_codigos.codigo = ?1` (en mayúsculas) unido a `productos`.
    - Si longitud normalizada `< 3`: fallback `LIKE` sobre `productos.nombre_normalizado` y `producto_codigos.codigo` (prefijo/subcadena), evitando repetir el `producto_id` ya hallado por match exacto.
    - Si longitud normalizada `>= 3`: escapa comillas dobles (`"` -> `""`), envuelve cada token no vacío entre comillas (`"tok1" "tok2"`) para neutralizar operadores FTS5 (`-`, `*`, `/`, `"`) y consulta `productos_fts MATCH ?1` ordenado por `bm25(productos_fts)`, `nombre ASC`, `LIMIT <= 20`.
  - `buscar_por_codigo_exacto(conn, codigo, solo_activos)`: normaliza `trim` + `to_ascii_uppercase()` y busca en `producto_codigos` JOIN `productos`.
  - `listar_productos_con_codigos(conn, filtro_opcional)`: listado para Admin (incluye `activo = 0` y `activo = 1`).
- **Escrituras en `DbWriter` (`BEGIN IMMEDIATE`):**
  - `agregar_codigo_producto(conn, producto_id, input)`: valida existencia de producto y `normalizar_y_validar_codigo`; ante conflicto `UNIQUE(codigo)` consulta al propietario actual (`SELECT pc.producto_id, p.nombre ...`) y devuelve `CatalogoError::CodigoDuplicado`.
  - `eliminar_codigo_producto(conn, producto_id, codigo_id)`: elimina verificando pertenencia al `producto_id`.

### 3.3 Capa Web, Plantillas y Diseño (`src/web/catalogo_routes.rs`, `templates/`, `static/app.css`)
- **Rutas `RequirePos` (`ADMIN`, `CAJA`, `VENDEDOR`):**
  - `GET /pos/productos/buscar?q=...`: negocia `HX-Request: true` → renderiza fragmento `pos/buscar_resultados.html` (`200 OK`, usando `.data-table`, `.num`, `.mono`, `.badge`, `.empty-state`, `data-producto-id`, `data-permite-fraccion`); sin `HX-Request` → JSON `{ items: [...] }`.
  - `GET /pos/productos/codigo/{codigo}`: lookup exacto de producto activo; `200 OK` JSON (o HTML si `HX-Request`), `404 Not Found` si no existe o está inactivo (`activo = 0`).
- **Rutas `RequireAdmin` (`ADMIN`):**
  - `GET /admin/codigos`: renderiza `admin/codigos.html` con listado de productos (activos e inactivos) y sus códigos asociados.
  - `POST /admin/productos/{id}/codigos`: asocia nuevo código (`409 Conflict` si duplicado, `422` si inválido, `404` si no existe producto).
  - `DELETE /admin/productos/{id}/codigos/{codigo_id}` (y `POST /admin/productos/{id}/codigos/{codigo_id}/eliminar` para formularios HTML/HTMX simples): quita el código.
- **Integración UI (`templates/pos/panel.html`, `templates/caja/panel.html`, `static/app.css`):**
  - Buscador único accesible con `data-hid-max-interval-ms="{{ hid_max_interval_ms }}"`, leyenda de atajos `<kbd>F2</kbd>`, `<kbd>F4</kbd>`, `<kbd>F9</kbd>`, `<kbd>Esc</kbd>`, lista de sugerencias navegable por teclado (`ArrowUp`/`ArrowDown`/`Enter`), carrito en memoria para `Pedido POS` / Caja y región `aria-live="polite"`.
  - Estilos mínimos en `static/app.css` respetando tokens `#FECE14`/`#000000`, targets `>= 44px` y `:focus-visible`.

### 3.4 Isla JS Vanilla (`static/busqueda-hid.js`)
- Exporta `createHidStateMachine` (compatible con `module.exports` en `node --test` y con el navegador vía `window.ErpBusquedaHid`).
- Máquina de estados pura: recibe `(event, nowMs)`, evalúa `delta = nowMs - lastKeyMs <= maxIntervalMs` (default `65`, override en `localStorage.getItem("erp_hid_max_interval_ms")`), acumula ráfaga y dispara acción `SCAN_COMPLETE(codigo)` solo si `buffer.length >= 4` al recibir `Enter`.
- Gestiona `F2`, `F4`, `F9`, `Esc`, navegación de resultados (`ArrowUp`/`ArrowDown`/`Enter`) y carrito en memoria (`+1000` `Mili-unidad` si `!permite_fraccion`, foco en cantidad si `permite_fraccion`).

## 4. Pirámide de Pruebas (`<= 10 %` E2E UI)

- **Unitarios Rust:** `normalizar_texto_busqueda`, `normalizar_y_validar_codigo`, escape FTS5 y `Config::from_env`.
- **Unitarios JS sin dependencias (`node --test tests/js/busqueda-hid.test.js`):** reloj simulado validando ráfaga `<= 65 ms`, tipeo lento `> 65 ms`, longitud `< 4`, override `localStorage`, protección de inputs y atajos `F2`/`F4`/`F9`/`Esc`.
- **Integración (`Database::open` en `TempDir` + Axum *in-process*):** migración `0006`, triggers FTS5, ranking, `< 3` chars, símbolos especiales, `404` inactivo/inexistente, `409` duplicado, `422` EAN-13 inválido, negociación `HX-Request` vs JSON, `data-hid-max-interval-ms` y RBAC.
- **BDD (`cucumber-rs`):** escenarios declarativos en `specs-workspace/changes/busqueda-fts5-y-teclado-hid/features/busqueda-fts5-y-teclado-hid.feature`.
