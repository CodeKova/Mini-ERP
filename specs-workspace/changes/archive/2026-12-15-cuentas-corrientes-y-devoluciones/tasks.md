# Tareas de Implementación: `cuentas-corrientes-y-devoluciones`

## Tasks

- [x] 1. **Migración SQLite v5 (`migrations/0005_cuentas_corrientes_y_devoluciones.sql`, `src/db/migrations.rs`)**
  - Registrar la migración `0005_cuentas_corrientes_y_devoluciones` de forma idempotente en `src/db/migrations.rs`.
  - Agregar `medio`, `cuenta_destino_id`, `estado_transferencia`, `referencia_corta`, `motivo` y `payload_hash` a `cc_movimientos`; `payload_hash`, `boleta_id` y `venta_cambio_id` a `devoluciones`; crear tabla `devolucion_items` e índices/triggers de inmutabilidad (`trg_cc_movimientos_no_update`, `trg_cc_movimientos_no_delete`, `trg_cc_movimientos_validar_insert`, `idx_cc_movimientos_reversion_unica`, `trg_cc_boletas_no_negativo`, `trg_devolucion_items_validar_insert`).
  - Verify: `cargo test --lib db::migrations`

- [x] 2. **Autorización supervisor desacoplada y filtro de efectivo en Caja (`src/auth/supervisor.rs`, `src/db/caja_repo.rs`)**
  - Extraer `verificar_pin_supervisor_conn_base` con `SupervisorAuthError` en `src/auth/supervisor.rs` para reutilizarlo en Ventas, CC y Devoluciones.
  - Actualizar `sumar_componentes_turno` en `src/db/caja_repo.rs` filtrando `cc_movimientos` por `medio = 'EFECTIVO'`.
  - Verify: `cargo test --lib caja_repo`

- [x] 3. **Ventas y Pedidos con `CUENTA_CORRIENTE`, clientes y `VENTA_CC_BOLETA` (`src/domain/ventas.rs`, `src/domain/pedidos.rs`, `src/domain/cc.rs`, `src/db/ventas_repo.rs`, `src/db/pedidos_repo.rs`, `src/db/cc_repo.rs`)**
  - Implementar ABM de clientes (`crear_cliente`, `listar_clientes`), agregar `cliente_id: Option<i64>` en `NuevaVentaInput` y `CobrarPedidoInput`, habilitar `MedioPago::CuentaCorriente` (solo o combinado), validar cliente activo y `limite_credito_centavos` (`0` = sin límite; exceso exige PIN supervisor), crear `cc_boletas` y emitir `VENTA_CC_BOLETA`.
  - Verify: `cargo test --lib ventas`

- [x] 4. **`Ledger` inmutable de Cuentas Corrientes (`COBRO` y `REVERSION`) (`src/domain/cc.rs`, `src/db/cc_repo.rs`)**
  - Implementar `registrar_cobro_cc` (idempotente `idempotency_key` + `payload_hash`, medios `EFECTIVO`/`TRANSFERENCIA`/`TARJETA`, turno abierto solo en `EFECTIVO`, cancelación automática + `CANCELACION_CC` al llegar a `0`).
  - Implementar `revertir_cobro_cc` (`Asiento Compensatorio` autorizado por `ADMIN` o PIN supervisor, bloqueo de doble reversión, reapertura de boleta, anulación automática de `CANCELACION_CC` a `ANULADO` y `impactar_caja` sin mutar turnos cerrados).
  - Verify: `cargo test --lib cc`

- [x] 5. **Dominio y repositorio de `Devolución` (`src/domain/devoluciones.rs`, `src/db/devoluciones_repo.rs`)**
  - Implementar `registrar_devolucion` con `idempotency_key` + `payload_hash`, `devolucion_items`, reingreso atómico de stock + `stock_movimientos`, tope acumulado contra `venta_items`, autorización `ADMIN`/PIN sin `venta_id`, y destinos `EFECTIVO_CAJA`, `REDUCCION_CC` (sin sobregiro, cancelando boleta en `0`) y `CAMBIO` atómico vinculado a `venta_cambio_id`.
  - Verify: `cargo test --lib devoluciones`

- [x] 6. **Rutas Axum y vistas HTMX/MiniJinja (`src/web/cc_routes.rs`, `src/web/devoluciones_routes.rs`, `src/web/routes.rs`, `src/web/templates.rs`, `templates/caja/`)**
  - Exponer `/caja/clientes`, `/caja/cuentas-corrientes`, `/caja/cuentas-corrientes/clientes/{id}`, `/caja/cuentas-corrientes/cobros`, `/caja/cuentas-corrientes/movimientos/{id}/revertir` y `/caja/devoluciones` bajo `RequireCaja` (y validación `ADMIN`/PIN donde corresponda).
  - Verify: `cargo test --lib web::`

- [x] 7. **Tests de integración en disco real (`tests/cuentas_corrientes_devoluciones_integration.rs`)**
  - Cubrir todos los escenarios de `cuentas-corrientes.feature`, `devoluciones.feature` y el delta de `ventas-y-pagos.feature` sobre `Database::open` en `TempDir` real y router Axum *in-process* (step definitions en `tests/steps/**` diferidos a `/spec-verify` por `.apply-lock.json`).
  - Verify: `cargo test --test cuentas_corrientes_devoluciones_integration`

- [x] 8. **Verificación de invariantes estáticas y suite completa Rust**
  - Confirmar compilación limpia sin warnings ni regresiones y cero `f32`/`f64` en `src/domain/**` y `src/db/**`.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test`

- [x] 9. **Compuertas Unchained**
  - Ejecutar todas las invariantes registradas en `.unchained/invariants.yaml`.
  - Verify: `npx unchained check-invariants`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02`: Toda escritura de clientes, boletas CC, `Ledger`, devoluciones y cambios corre serializada en `DbWriter` (`BEGIN IMMEDIATE`, `WAL`, `synchronous = FULL`), separada de `DbReader` (`query_only = ON`).
- `INV-DB-03`: `ventas`, `cc_movimientos` y `devoluciones` garantizan idempotencia estricta mediante `idempotency_key` + `payload_hash` (`200 OK` vs. `409 Conflict`).
- `INV-MONEY-01` / `INV-MONEY-02`: Cero `f32`/`f64` en `src/domain/**` y `src/db/**`; aritmética entera exacta en centavos, `Basis Points` y `Mili-unidad`.
- `INV-PERF-01`: `cc_boletas.saldo_pendiente_centavos` y `productos.stock_mili` se actualizan atómicamente dentro de cada transacción.
- `INV-SEC-01`: `REVERSION` de CC, devolución sin `venta_id` y exceso de `limite_credito_centavos` exigen `ADMIN` o PIN supervisor Argon2id validado en backend; `cc_movimientos` rechaza `UPDATE`/`DELETE` por trigger SQLite y el arqueo de caja filtra `medio = 'EFECTIVO'`.
- `cargo clippy --all-targets -- -D warnings`, `cargo test` y `npx unchained check-invariants` pasan en verde.
