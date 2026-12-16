# Diseño Técnico: `remarcador-masivo-y-csv`

## 1. Contexto y Decisiones Congeladas (`1A–5A`)

Este incremento implementa la gestión de categorías (**Rubro** y **Marca**), el **remarcador masivo porcentual** con vista previa y auditoría *append-only*, y el puente **CSV** (importación/exportación de catálogo y exportación contable de ventas y compras) sobre **Rust + Axum + MiniJinja + HTMX + SQLite (`rusqlite`)**, cumpliendo `INV-DB-01/02/03`, `INV-MONEY-01/02`, `INV-PERF-01` e `INV-SEC-01`.

Decisiones cerradas en `/spec-interview`:
1. **Rubro y Marca (`1A`):** Migración `0007_remarcador_y_categorias.sql` aditiva que incorpora `productos.marca_id INTEGER REFERENCES categorias(id)` manteniendo `productos.categoria_id` como Rubro. Triggers SQLite validan `tipo = 'RUBRO'` para `categoria_id`, `tipo = 'MARCA'` para `marca_id`, e impiden `DELETE` sobre `categorias` si algún producto la referencia.
2. **Remarcador Masivo (`2A`):** Opera en `BasisPoints` dentro de `[-5000, 30000]` excluyendo `0` (`-50 %` a `+300 %`) sobre `productos.precio_venta_centavos`, aplicando `rust_decimal` con redondeo Half-Up a la centena (`MidpointAwayFromZero`) y garantizando resultado `>= 0`. Soporta filtros combinables por `rubro_id`, `marca_id`, `proveedor_id` (facturas `ACTIVA`) y `solo_activos`. Persiste auditoría inmutable por operación e ítem.
3. **Importación CSV de Catálogo (`3A`):** *Upsert* por código (`SKU`/`EAN13`/`OTRO`) dentro de una única transacción `BEGIN IMMEDIATE` (**todo-o-nada**). Reporta errores estructurados por número de fila (`1`-based de datos o línea CSV) y rechaza códigos repetidos dentro del mismo archivo. Auto-detecta delimitador `,` o `;` y remueve BOM UTF-8 si está presente. Parsea precios, porcentajes y cantidades con `rust_decimal` (cero `f32`/`f64`). **Nunca sobrescribe `stock_mili` en productos existentes**; `stock_inicial` solo aplica en altas creando asiento en `stock_movimientos` (`motivo = 'IMPORTACION_CSV'`).
4. **Exportación CSV Catálogo y Puente Contable v1 (`4A`):** Emite archivos UTF-8 con BOM (`\u{FEFF}` / `\xEF\xBB\xBF`), delimitador `;`, montos decimales exactos formateados desde `rust_decimal` con 2 decimales y sanitización anti-*CSV Formula Injection* (antepone `'` a celdas textuales que comiencen con `=`, `+`, `-`, `@`, `\t`, `\r`). Soporta filtro opcional de rango de fechas (`desde`, `hasta` en formato `YYYY-MM-DD`) en ventas y compras.
5. **Concurrencia, Idempotencia y RBAC (`5A`):** La vista previa del remarcador corre en `DbReader` (`query_only = ON`) sin mutar estado. La confirmación corre en `DbWriter` (`BEGIN IMMEDIATE`) exigiendo `idempotency_key` (UUIDv4) + `payload_hash` (SHA-256 canónico): reintento idéntico devuelve el resultado original; distinto payload con igual clave devuelve `409 Conflict`. Las tablas de auditoría prohíben `UPDATE`/`DELETE` mediante triggers; toda corrección se realiza con una nueva remarcación compensatoria. Todas las rutas exigen `RequireAdmin`.

---

## 2. Migración SQLite (`migrations/0007_remarcador_y_categorias.sql`)

Se registra `0007_remarcador_y_categorias` en `src/db/migrations.rs`:
- **Columna e índices en `productos` y `categorias`:**
  - `ALTER TABLE productos ADD COLUMN marca_id INTEGER REFERENCES categorias(id);`
  - `CREATE INDEX IF NOT EXISTS idx_categorias_tipo ON categorias(tipo);`
  - `CREATE INDEX IF NOT EXISTS idx_productos_categoria_id ON productos(categoria_id);`
  - `CREATE INDEX IF NOT EXISTS idx_productos_marca_id ON productos(marca_id);`
- **Triggers de integridad en `productos` y `categorias`:**
  - `trg_productos_validar_categorias_insert` y `trg_productos_validar_categorias_update`: verifican que si `NEW.categoria_id IS NOT NULL`, su categoría exista con `tipo = 'RUBRO'`; y si `NEW.marca_id IS NOT NULL`, exista con `tipo = 'MARCA'`.
  - `trg_categorias_no_delete_en_uso`: `BEFORE DELETE ON categorias` aborta si existe al menos un producto con `categoria_id = OLD.id OR marca_id = OLD.id`.
- **Tablas de auditoría *append-only* del remarcador:**
  - `remarcaciones`: `id`, `idempotency_key TEXT NOT NULL UNIQUE`, `payload_hash TEXT NOT NULL`, `porcentaje_bp INTEGER NOT NULL`, `filtros_json TEXT NOT NULL`, `motivo TEXT NOT NULL`, `cantidad_productos INTEGER NOT NULL`, `usuario_id INTEGER NOT NULL REFERENCES usuarios(id)`, `creado_ts INTEGER NOT NULL`.
  - `remarcacion_items`: `id`, `remarcacion_id INTEGER NOT NULL REFERENCES remarcaciones(id)`, `producto_id INTEGER NOT NULL REFERENCES productos(id)`, `precio_anterior_centavos INTEGER NOT NULL`, `precio_nuevo_centavos INTEGER NOT NULL`.
  - Triggers `BEFORE UPDATE` y `BEFORE DELETE` en `remarcaciones` y `remarcacion_items` para garantizar inmutabilidad absoluta.

---

## 3. Contratos de Dominio y Repositorios

### 3.1 Aritmética Monetaria (`src/domain/money.rs`)
- `aplicar_remarcacion_bp_half_up(precio: Centavos, porcentaje: BasisPoints) -> Result<Centavos, MoneyError>`:
  - Valida `precio.0 >= 0`, `porcentaje.0 != 0` y `(-5000..=30000).contains(&porcentaje.0)`.
  - Calcula `precio * (1 + porcentaje / 10_000)` en `rust_decimal` y aplica redondeo a la centena más cercana con `RoundingStrategy::MidpointAwayFromZero`.
  - Rechaza cualquier resultado `< 0`.
- `parsear_decimal_a_centavos(raw: &str) -> Result<Centavos, MoneyError>` y `parsear_decimal_a_mili(raw: &str) -> Result<MiliUnidades, MoneyError>` usando `Decimal::from_str` (normalizando `,` decimal cuando corresponda sin usar `f32`/`f64`).

### 3.2 Categorías (`src/domain/catalogo.rs`, `src/db/catalogo_repo.rs`)
- `TipoCategoria` (`Rubro`, `Marca`), `CategoriaItem`, `NuevaCategoriaInput`, errores `CategoriaDuplicada`, `CategoriaEnUso`, `CategoriaTipoIncompatible`, `CategoriaNoEncontrada`.
- Operaciones en `DbReader` (`listar_categorias`) y `DbWriter` (`crear_categoria`, `eliminar_categoria`, `asignar_categorias_producto`).

### 3.3 Remarcador Masivo (`src/domain/remarcador.rs`, `src/db/remarcador_repo.rs`)
- `FiltroRemarcacion`: `rubro_id: Option<i64>`, `marca_id: Option<i64>`, `proveedor_id: Option<i64>`, `solo_activos: bool`.
- `previsualizar_remarcacion` (`DbReader`): selecciona productos coincidentes (incluyendo `EXISTS` en `factura_compra_items` + `facturas_compra.estado = 'ACTIVA'` si se filtra por `proveedor_id`), calcula `precio_nuevo_centavos` con `aplicar_remarcacion_bp_half_up` y retorna vista previa con `variacion_centavos`.
- `confirmar_remarcacion` (`DbWriter` con `BEGIN IMMEDIATE`): verifica `idempotency_key` + `payload_hash`; si es nuevo, inserta cabecera en `remarcaciones`, actualiza `productos.precio_venta_centavos` e inserta cada fila en `remarcacion_items`.

### 3.4 Puente CSV (`src/domain/csv_bridge.rs`, `src/db/csv_repo.rs`)
- **Importación (`importar_catalogo_csv`):**
  - Dependencia `csv = "1"`. Remueve BOM `\u{FEFF}`, detecta delimitador (`;` vs `,`) inspeccionando la cabecera.
  - Columnas esperadas: `codigo`, `tipo_codigo` (`SKU`/`EAN13`/`OTRO`), `nombre`, `rubro`, `marca`, `unidad_medida`, `permite_fraccion`, `costo_neto`, `ganancia_objetivo_pct`, `precio_venta`, `stock_inicial`, `activo`.
  - Valida todas las filas acumulando errores por fila (`fila`, `campo`, `mensaje`) y detectando códigos duplicados dentro del CSV antes o durante la transacción; si hay al menos 1 error, hace `ROLLBACK` total (nada se persiste).
  - Crea automáticamente rubros/marcas inexistentes (respetando su `tipo`), actualiza/inserta `productos` (manteniendo `nombre_normalizado` actualizado para disparar triggers `FTS5` de `0006`) y `producto_codigos`. En productos existentes **no** toca `stock_mili`; en altas con `stock_inicial > 0`, inserta movimiento en `stock_movimientos`.
- **Exportación (`exportar_catalogo_csv`, `exportar_ventas_csv`, `exportar_compras_csv`):**
  - Corre sobre `DbReader` (`query_only = ON`).
  - Cabeceras exactas:
    - **Catálogo:** `codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock;activo`
    - **Ventas:** `fecha;venta_id;cliente;documento;total;medios_pago;requiere_factura_fiscal;nro_comprobante_fiscal`
    - **Compras:** `fecha;factura_id;estado;proveedor;cuit;tipo_comp;nro_comp;percepciones;total`
  - Sanitización `sanitizar_celda_csv`: si el valor comienza con `=`, `+`, `-`, `@`, `\t` o `\r`, antepone `'`.

---

## 4. Capa Web y Plantillas (`RequireAdmin`)

- **Categorías:**
  - `GET /admin/categorias` (HTML `admin/categorias.html` o JSON si no `Accept: text/html` / negociación estándar).
  - `POST /admin/categorias` (alta de rubro/marca).
  - `DELETE /admin/categorias/{id}` y `POST /admin/categorias/{id}/eliminar` (`409 Conflict` si está en uso).
- **Remarcador:**
  - `GET /admin/remarcador` (HTML `admin/remarcador.html` con filtros, historial reciente y formulario).
  - `POST /admin/remarcador/preview` (HTMX fragmento `admin/remarcador_preview.html` o JSON).
  - `POST /admin/remarcador/confirmar` (`idempotency_key`, `200 OK` en idempotencia/éxito, `409 Conflict` si difiere payload, `422` si porcentaje inválido).
- **CSV:**
  - `GET /admin/csv` (HTML `admin/csv.html` con formularios de importación y descarga).
  - `POST /admin/csv/catalogo/importar` (acepta `multipart/form-data` con campo `archivo` o cuerpo `text/csv`, retorna resumen o `422` con lista de errores por fila).
  - `GET /admin/csv/catalogo/exportar`, `GET /admin/csv/ventas/exportar?desde=&hasta=`, `GET /admin/csv/compras/exportar?desde=&hasta=` (`Content-Type: text/csv; charset=utf-8` + `Content-Disposition: attachment`).

---

## 5. Pirámide de Pruebas (`<= 10 %` UI E2E)

- **Unitarios Rust (`src/domain/`):** `aplicar_remarcacion_bp_half_up` (positivos, negativos, `0`, fuera de rango, Half-Up a centena), parseo decimal sin floats, detección `,`/`;`, BOM y sanitización anti-*Formula Injection*.
- **Integración (`tests/remarcador_csv_integration.rs`):** Migración `0007`, triggers de tipo y bloqueo de borrado en `categorias`, flujo completo preview → confirm → idempotencia → conflicto `409`, upsert CSV todo-o-nada preservando stock, sincronización `FTS5`, exportaciones CSV con BOM y RBAC `RequireAdmin`.
- **BDD (`cucumber-rs`):** Escenarios declarativos en `specs-workspace/changes/remarcador-masivo-y-csv/features/remarcador-masivo-y-csv.feature`.
