# Tareas de Implementación: `compras-precios-y-proveedores`

## Tasks

- [x] 1. **Migración SQLite v4 (`migrations/0004_compras_precios_y_proveedores.sql`, `src/db/migrations.rs`)**
  - Registrar la migración `0004_compras_precios_y_proveedores` de forma idempotente en `src/db/migrations.rs`.
  - Agregar `payload_hash`, `anulada_ts`, `anulada_por_id` y `motivo_anulacion` a `facturas_compra`; snapshots previos (`costo_previo_centavos`, `precio_previo_centavos`, `ultima_compra_prev_ts`) a `factura_compra_items`; e `idempotency_key` (`UNIQUE` parcial no nulo), `payload_hash` y `caja_movimiento_id` a `proveedor_pagos`, junto con índices y triggers de validación.
  - Verify: `cargo test --lib db::migrations`

- [x] 2. **Fórmula en cascada Half-Up, Costo Aterrizado y dominio de compras (`src/domain/money.rs`, `src/domain/compras.rs`)**
  - Implementar `calcular_precio_cascada_half_up`, `calcular_costo_aterrizado` y `calcular_subtotal_proveedor_item` con `rust_decimal` y `RoundingStrategy::MidpointAwayFromZero` sin `f32`/`f64`.
  - Implementar modelos, resolución de `Ganancia Objetivo` vs. encabezado y override local, alerta de variación de costo y cálculo de `payload_hash` SHA-256 en `src/domain/compras.rs`.
  - Verify: `cargo test --lib domain::`

- [x] 3. **Repositorio de proveedores y Ganancia Objetivo (`src/db/proveedores_repo.rs`)**
  - Implementar alta/listado de proveedores y actualización de `productos.ganancia_objetivo_bp`.
  - Verify: `cargo test --lib proveedores`

- [x] 4. **Repositorio de facturas de compra, idempotencia y anulación integral (`src/db/compras_repo.rs`)**
  - Implementar confirmación atómica (`BEGIN IMMEDIATE`) con idempotencia estricta (`idempotency_key` + `payload_hash`), restricción `UNIQUE(proveedor_id, tipo_comp, nro_comp)`, cálculo por bultos enteros, actualización de `stock_mili`, `costo_neto_centavos`, `precio_venta_centavos`, `ultima_compra_ts` y `stock_movimientos`.
  - Implementar anulación integral bloqueada ante ventas posteriores o pagos imputados, restaurando stock y snapshots previos (`costo_previo_centavos`, `precio_previo_centavos`, `ultima_compra_prev_ts`).
  - Verify: `cargo test --lib compras`

- [x] 5. **Pagos a proveedores con impacto opcional en Caja y comparador (`src/db/proveedores_repo.rs`)**
  - Implementar `registrar_pago_proveedor` con `idempotency_key` + `payload_hash`, descuento atómico de `saldo_pendiente_centavos` y `RETIRO` opcional en `Turno de Caja` abierto cuando `descontar_de_caja: true`.
  - Implementar `comparar_proveedores_por_producto` ordenado ascendentemente por `Costo Aterrizado`.
  - Verify: `cargo test --lib proveedores`

- [x] 6. **Rutas Axum `RequireAdmin`, plantillas MiniJinja e Isla JS (`src/web/compras_routes.rs`, `src/web/routes.rs`, `templates/admin/`, `static/compras.js`)**
  - Exponer `/admin/compras`, `/admin/compras/facturas`, `/admin/compras/facturas/{id}/anular`, `/admin/proveedores`, `/admin/proveedores/pagos`, `/admin/productos/{id}/comparador`, `/admin/productos/{id}/ganancia-objetivo` protegidos con `RequireAdmin`, más `/static/compras.js`.
  - Implementar Isla JS `static/compras.js` con persistencia transitoria en `localStorage`, aviso `beforeunload` y limpieza exclusiva tras `COMMIT` exitoso (sin borradores en DB).
  - Verify: `cargo test --lib web::`

- [x] 7. **Tests de integración en disco real (`tests/compras_proveedores_integration.rs`)**
  - Cubrir los escenarios de `compras-y-precios.feature` y `proveedores-y-comparador.feature` sobre `Database::open` en `TempDir` real y router Axum *in-process* (step definitions en `tests/steps/**` diferidos a `spec-verify` por `.apply-lock.json`).
  - Verify: `cargo test --test compras_proveedores_integration`

- [x] 8. **Verificación integral de calidad y linter Rust**
  - Confirmar compilación limpia sin warnings ni regresiones en toda la suite unitaria y de integración/BDD.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02`: Toda escritura de facturas, anulaciones, pagos a proveedores y stock corre serializada en `DbWriter` (`BEGIN IMMEDIATE`, `WAL`, `synchronous = FULL`), separada de `DbReader` (`query_only = ON`).
- `INV-DB-03`: `facturas_compra` y `proveedor_pagos` validan `idempotency_key` + `payload_hash` (`200 OK` vs. `409 Conflict`) y `facturas_compra` mantiene `UNIQUE(proveedor_id, tipo_comp, nro_comp)`.
- `INV-MONEY-01` / `INV-MONEY-02`: Cero `f32`/`f64`; cascada multiplicativa con `rust_decimal` y redondeo Half-Up (`MidpointAwayFromZero`) a la centena; `percepciones_centavos` separado del costo unitario.
- `INV-PERF-01`: `productos.ultima_compra_ts`, `costo_neto_centavos`, `precio_venta_centavos` y `saldo_pendiente_centavos` se actualizan atómicamente dentro de cada transacción.
- `INV-SEC-01`: Acceso exclusivo `ADMIN` (`RequireAdmin`); `CAJA` y `VENDEDOR` reciben `403 Forbidden`.
- Sin borradores en DB: la grilla de compras persiste transitoriamente en `localStorage` con `beforeunload` y se limpia solo tras `COMMIT` confirmado.
- `cargo clippy --all-targets -- -D warnings` y `cargo test` pasan sin errores ni tests ignorados.
