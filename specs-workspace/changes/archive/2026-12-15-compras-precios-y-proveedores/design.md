# Diseño Técnico: `compras-precios-y-proveedores`

## 1. Contexto y Decisiones Congeladas (`1A–5A`)

Este incremento implementa la carga de facturas de compra, formación de precios en cascada con redondeo Half-Up, anulación integral con snapshots, pagos a proveedores y comparador por `Costo Aterrizado` sobre el monolito **Rust + Axum + MiniJinja + HTMX + Isla JS Vanilla + SQLite (`rusqlite`)**, respetando `INV-DB-01/02/03`, `INV-MONEY-01/02`, `INV-PERF-01` e `INV-SEC-01`.

Decisiones cerradas en `/spec-interview`:
1. **Composición del total de factura (`1A`):** `facturas_compra.total_centavos` (y `saldo_pendiente_centavos`) se calcula como `∑(costo_neto_centavos × unidades × (1 + iva_bp)) + percepciones_centavos` (sin flete). `flete_bp` interviene en la fórmula en cascada del precio de venta y en el `Costo Aterrizado` del comparador de proveedores.
2. **Pagos a proveedores vs. `Turno de Caja` (`2A`):** `proveedor_pagos` opera desacoplado de `caja_turnos` por defecto. Si se envía `descontar_de_caja: true`, exige `medio = 'EFECTIVO'` y un `Turno de Caja` `ABIERTO` del administrador, asentando atómicamente un `RETIRO` en `caja_movimientos` y vinculando `caja_movimiento_id`.
3. **Unicidad de comprobante (`3A`):** Se mantiene intacta la restricción `UNIQUE(proveedor_id, tipo_comp, nro_comp)` de `0001_init.sql`, bloqueando la recarga del mismo número incluso tras anular la factura original.
4. **Restauración al anular (`4A`):** Al confirmar una factura se guardan `costo_previo_centavos`, `precio_previo_centavos` y `ultima_compra_prev_ts` en `factura_compra_items`. Al anularla (sin ventas posteriores ni pagos imputados), se revierte `stock_mili` con un asiento compensatorio en `stock_movimientos` y se restauran costo, precio y `ultima_compra_ts` previos.
5. **RBAC, bultos y `Ganancia Objetivo` (`5A`):** Todas las rutas y operaciones pertenecen exclusivamente al rol `ADMIN` (`RequireAdmin`). Las compras ingresan por bultos/unidades enteros (`stock_mili = cantidad_bultos × unidades_por_bulto × 1000`). `productos.ganancia_objetivo_bp > 0` prevalece sobre el encabezado de la factura; un override manual en el ítem aplica solo a esa factura sin mutar `productos.ganancia_objetivo_bp`.

## 2. Migración SQLite (`migrations/0004_compras_precios_y_proveedores.sql`)

Se registra `("0004_compras_precios_y_proveedores", include_str!("../../migrations/0004_compras_precios_y_proveedores.sql"))` en `src/db/migrations.rs`:

- `ALTER TABLE facturas_compra` agregando:
  - `payload_hash TEXT NOT NULL DEFAULT ''`
  - `anulada_ts INTEGER`
  - `anulada_por_id INTEGER REFERENCES usuarios(id)`
  - `motivo_anulacion TEXT`
- `ALTER TABLE factura_compra_items` agregando:
  - `costo_previo_centavos INTEGER NOT NULL DEFAULT 0`
  - `precio_previo_centavos INTEGER NOT NULL DEFAULT 0`
  - `ultima_compra_prev_ts INTEGER`
- `ALTER TABLE proveedor_pagos` agregando:
  - `idempotency_key TEXT`
  - `payload_hash TEXT NOT NULL DEFAULT ''`
  - `caja_movimiento_id INTEGER REFERENCES caja_movimientos(id)`
- Índices:
  - `CREATE UNIQUE INDEX IF NOT EXISTS idx_proveedor_pagos_idempotency_key ON proveedor_pagos(idempotency_key) WHERE idempotency_key IS NOT NULL;`
  - `CREATE INDEX IF NOT EXISTS idx_venta_items_producto_id ON venta_items(producto_id);`
  - `CREATE INDEX IF NOT EXISTS idx_factura_compra_items_producto_id ON factura_compra_items(producto_id);`
  - `CREATE INDEX IF NOT EXISTS idx_facturas_compra_proveedor_estado ON facturas_compra(proveedor_id, estado);`
  - `CREATE INDEX IF NOT EXISTS idx_proveedor_pagos_factura_id ON proveedor_pagos(factura_id);`
- Triggers de integridad:
  - `trg_factura_compra_items_validar_insert`: valida `cantidad_bultos > 0`, `unidades_por_bulto > 0`, `costo_neto_centavos >= 0`, `iva_bp >= 0`, `flete_bp >= 0`, `ganancia_bp >= 0`, `precio_final_centavos >= 0`.
  - `trg_proveedor_pagos_validar_insert`: valida `monto_centavos > 0`, `idempotency_key IS NOT NULL AND length(trim(idempotency_key)) > 0`, `medio IN ('EFECTIVO', 'TRANSFERENCIA', 'CHEQUE', 'OTRO')`.

## 3. Arquitectura de Módulos y Contratos

### 3.1 Dominio (`src/domain/`)
- **`src/domain/money.rs` (extensión):**
  - `calcular_precio_cascada_half_up(costo_neto: Centavos, flete: BasisPoints, ganancia: BasisPoints, iva: BasisPoints) -> Result<Centavos, MoneyError>`: opera en `rust_decimal` continuo multiplicando `costo_neto * (1 + flete/10_000) * (1 + ganancia/10_000) * (1 + iva/10_000)` sin `f32`/`f64`, aplicando `redondear_centena_half_up` (`RoundingStrategy::MidpointAwayFromZero`) al final.
  - `calcular_costo_aterrizado(costo_neto: Centavos, flete: BasisPoints, iva: BasisPoints) -> Result<Centavos, MoneyError>`: calcula `costo_neto * (1 + flete/10_000) * (1 + iva/10_000)` redondeado al centavo (`MidpointAwayFromZero`).
  - `calcular_subtotal_proveedor_item(costo_neto: Centavos, unidades: i64, iva: BasisPoints) -> Result<Centavos, MoneyError>`: calcula `costo_neto * unidades * (1 + iva/10_000)` redondeado al centavo (`MidpointAwayFromZero`), sin flete.
- **`src/domain/compras.rs`:**
  - Tipos `TipoComprobanteCompra` (`A`, `B`, `C`, `REMITO`), `MedioPagoProveedor` (`EFECTIVO`, `TRANSFERENCIA`, `CHEQUE`, `OTRO`), `EstadoFacturaCompra` (`ACTIVA`, `ANULADA`), `NuevaFacturaCompraInput`, `ItemFacturaCompraInput`, `FacturaCompraConfirmada`, `AnulacionFacturaCompraResult`, `NuevoPagoProveedorInput`, `PagoProveedorConfirmado`, `ComparativaProveedorItem`, `ComprasError`.
  - Resolución de ganancia efectiva:
    1. Si `item.ganancia_override_bp` es `Some(bp)` -> usa `bp` (`ganancia_desde_objetivo = false`).
    2. Else si `producto.ganancia_objetivo_bp > 0` -> usa `producto.ganancia_objetivo_bp` (`ganancia_desde_objetivo = true`).
    3. Else -> usa `input.ganancia_encabezado_bp` (`ganancia_desde_objetivo = false`).
  - Alerta de variación de costo: si `costo_previo_centavos > 0 && nuevo_costo_neto != costo_previo_centavos`, calcula variación porcentual en `BasisPoints`.
  - `calcular_payload_hash_factura` y `calcular_payload_hash_pago_proveedor` (SHA-256 canónico).

### 3.2 Repositorios SQLite (`src/db/`)
- **`src/db/proveedores_repo.rs`:**
  - `crear_proveedor(db, razon_social, cuit, telefono)`: `BEGIN IMMEDIATE`, valida `razon_social` no vacía y `cuit` único si se provee.
  - `listar_proveedores(db)`: lectura en `DbReader` (`query_only = ON`).
  - `actualizar_ganancia_objetivo_producto(db, producto_id, ganancia_objetivo_bp)`: `BEGIN IMMEDIATE`, valida `ganancia_objetivo_bp >= 0`.
  - `registrar_pago_proveedor(db, actor_user_id, input)`: `BEGIN IMMEDIATE`:
    1. Valida `idempotency_key` no vacío; si existe en `proveedor_pagos` con igual `payload_hash`, retorna `reused = true` (`200 OK`), si difiere retorna `ComprasError::IdempotencyConflict` (`409`).
    2. Valida factura `ACTIVA` y `0 < monto_centavos <= saldo_pendiente_centavos`.
    3. Si `descontar_de_caja`: exige `medio == EFECTIVO`, busca `caja_turnos` `ABIERTO` del `actor_user_id` (si no hay, error `TurnoCajaRequerido`), inserta `RETIRO` en `caja_movimientos` con motivo `"Pago factura proveedor #{nro_comp}"`.
    4. Inserta `proveedor_pagos` y decrementa atómicamente `facturas_compra.saldo_pendiente_centavos`.
  - `comparar_proveedores_por_producto(db, producto_id)`: `DbReader`, obtiene la última fila `ACTIVA` por proveedor para `producto_id`, calcula `costo_aterrizado_centavos` y ordena ascendentemente por `costo_aterrizado_centavos` (desempate por `creado_ts DESC`).
- **`src/db/compras_repo.rs`:**
  - `registrar_factura_compra(db, actor_user_id, input)`: `BEGIN IMMEDIATE`:
    1. Verifica `idempotency_key` + `payload_hash` (`reused = true` vs `409 Conflict`).
    2. Valida proveedor activo, `items` no vacío, `percepciones_centavos >= 0`, y unicidad `(proveedor_id, tipo_comp, nro_comp)`.
    3. Para cada ítem: lee producto activo y guarda snapshot previo (`costo_previo_centavos`, `precio_previo_centavos`, `ultima_compra_prev_ts`), resuelve ganancia efectiva, calcula `precio_final_centavos` (cascada Half-Up) y subtotal proveedor, actualiza `productos` (`stock_mili += unidades * 1000`, `costo_neto_centavos`, `precio_venta_centavos`, `ultima_compra_ts = now_ts`) e inserta `stock_movimientos` (`COMPRA`).
    4. Inserta `facturas_compra` (`total_centavos = suma_subtotales + percepciones_centavos`, `saldo_pendiente_centavos = total_centavos`, `estado = 'ACTIVA'`) y `factura_compra_items`.
  - `anular_factura_compra(db, factura_id, actor_user_id, motivo)`: `BEGIN IMMEDIATE`:
    1. Verifica factura existente y `estado == 'ACTIVA'` (`409` si ya `ANULADA`).
    2. Verifica `COUNT(*) == 0` en `proveedor_pagos WHERE factura_id = ?1` (`409` si tiene pagos imputados).
    3. Verifica que ningún producto de la factura tenga ventas posteriores (`EXISTS(SELECT 1 FROM venta_items vi JOIN ventas v ON v.id = vi.venta_id WHERE vi.producto_id IN (...) AND v.creado_ts >= factura.creado_ts)`) → `409` si existen.
    4. Revierte `stock_mili` con asiento compensatorio negativo en `stock_movimientos` (`ANULACION_FACTURA_COMPRA`), restaura `costo_neto_centavos = costo_previo_centavos`, `precio_venta_centavos = precio_previo_centavos`, `ultima_compra_ts = ultima_compra_prev_ts` en `productos`, y actualiza `facturas_compra` (`estado = 'ANULADA'`, `saldo_pendiente_centavos = 0`, `anulada_ts`, `anulada_por_id`, `motivo_anulacion`).

### 3.3 Capa Web e Isla JS (`src/web/compras_routes.rs`, `static/compras.js`)
- Rutas protegidas por `RequireAdmin` (`ADMIN` únicamente; `CAJA` y `VENDEDOR` reciben `403 Forbidden`):
  - `GET /admin/compras`, `POST /admin/compras/facturas`, `POST /admin/compras/facturas/{id}/anular`.
  - `GET /admin/proveedores`, `POST /admin/proveedores`, `POST /admin/proveedores/pagos`.
  - `GET /admin/productos/{id}/comparador`, `POST /admin/productos/{id}/ganancia-objetivo`.
  - `GET /static/compras.js` (embebido con `include_str!`).
- **Isla JS Vanilla (`static/compras.js`):**
  - Persiste la grilla de carga en `localStorage` (`erp_mini_compra_draft_v1`) junto con el `idempotency_key` (UUIDv4 generado por borrador).
  - Registra `beforeunload` si hay ítems sin confirmar en el borrador.
  - Limpia `localStorage` **únicamente** cuando el servidor responde `200 OK` o `201 Created` tras `COMMIT` exitoso. Cero borradores en SQLite.

## 4. Pirámide de Pruebas y Example Mapping

- **Pirámide (`<= 10 %` E2E UI):**
  - Unitarios (`src/domain/money.rs`, `src/domain/compras.rs`): cascada Half-Up, `Costo Aterrizado`, prioridad de `Ganancia Objetivo`, override local, `payload_hash` y overflow.
  - Integración (`src/db/compras_repo.rs`, `src/db/proveedores_repo.rs`, `tests/compras_proveedores_integration.rs`): persistencia en `TempDir` real, rollback, concurrencia, pagos con/sin Caja, anulación y comparador.
  - BDD (`cucumber-rs`): 18 escenarios en `compras-y-precios.feature` (11) y `proveedores-y-comparador.feature` (7).
- **Example Mapping resumido:**
  - *Regla:* Cascada `10000` + `1000 bp` flete + `3000 bp` ganancia + `2100 bp` IVA = `17303` → Half-Up `17300`; `10000` + `0` + `2500 bp` + `1000 bp` = `13750` → Half-Up `13800`.
  - *Regla:* `total_centavos = ∑(C_neto × unidades × (1 + IVA)) + percepciones_centavos` (sin flete).
  - *Borde:* Anulación bloqueada ante venta posterior o pago imputado; `UNIQUE(proveedor_id, tipo_comp, nro_comp)` bloquea recarga tras anulación; pago con `descontar_de_caja: true` sin turno abierto falla.
