# Propuesta: `cuentas-corrientes-y-devoluciones`

> **Tier de riesgo:** Tier 3 — Critical / Business (`Ledger` inmutable de Cuentas Corrientes, `Asiento Compensatorio`, anulación automática de `CANCELACION_CC` y `Devolución` con efecto financiero explícito y cambios atómicos).

## Why

`erp-mini` opera turnos de caja, ventas combinadas, `Pedido POS` y compras/proveedores, pero aún rechaza `CUENTA_CORRIENTE` en ventas y carece de cobros fiados, `Ledger` compensatorio y circuito de `Devolución`. Sin este incremento, el comercio no puede fiar mercadería con control de límite ni registrar devoluciones o cambios sin romper la trazabilidad económica de caja y stock.

## What Changes

- **Migración `0005_cuentas_corrientes_y_devoluciones.sql`:**
  - `cc_movimientos`: `medio` (`EFECTIVO`, `TRANSFERENCIA`, `TARJETA`), `cuenta_destino_id`, `estado_transferencia`, `referencia_corta`, `motivo`, `payload_hash`, triggers `BEFORE UPDATE/DELETE` (inmutabilidad append-only) e índice único parcial sobre `referencia_movimiento_id` para impedir doble `REVERSION`.
  - `cc_boletas`: trigger anti-saldo negativo e índices por cliente/estado y venta única.
  - `devoluciones` y `devolucion_items`: `payload_hash`, `boleta_id`, `venta_cambio_id` y detalle por producto en `Mili-unidad`.
- **Ventas y Clientes (`src/domain/ventas.rs`, `src/db/ventas_repo.rs`, `src/db/pedidos_repo.rs`, `src/db/cc_repo.rs`):**
  - ABM de clientes (`clientes`) y habilitación de `MedioPago::CuentaCorriente` (incluso en pagos combinados).
  - Validación de cliente activo y `limite_credito_centavos` (`0` = sin límite; exceso exige PIN supervisor), creación atómica de `Boleta de Cuenta Corriente` (`cc_boletas`) por la porción fiada y emisión de `Documento Interno` `VENTA_CC_BOLETA`.
- **`Ledger` CC y Caja (`src/domain/cc.rs`, `src/db/cc_repo.rs`, `src/db/caja_repo.rs`):**
  - Cobros idempotentes (`COBRO`) en `EFECTIVO`, `TRANSFERENCIA` o `TARJETA`; el arqueo de `Turno de Caja` suma solo `medio = 'EFECTIVO'`. Al saldar en `0`, pasa a `CANCELADA` y emite `CANCELACION_CC`.
  - `Asiento Compensatorio` (`REVERSION`) autorizado por `ADMIN` o PIN supervisor que reabre la boleta, marca `ANULADO` en comprobantes `CANCELACION_CC` previos y permite elegir `impactar_caja` sin mutar jamás turnos cerrados.
- **`Devolución` (`src/domain/devoluciones.rs`, `src/db/devoluciones_repo.rs`):**
  - Registro idempotente con `devolucion_items`, reingreso atómico de stock, tope acumulado contra `venta_items`, autorización `ADMIN`/PIN sin `venta_id`, y destinos `EFECTIVO_CAJA`, `REDUCCION_CC` (sin sobregiro, cancelando boleta en `0`) y `CAMBIO` atómico vinculado a `venta_cambio_id`.
- **Web/HTMX (`src/web/cc_routes.rs`, `src/web/devoluciones_routes.rs`, `templates/caja/`):**
  - Vistas y endpoints bajo `RequireCaja` / `RequireAdmin`.

## Non-goals

- Emisión fiscal ARCA (notas de crédito fiscales) o controladores fiscales.
- Intereses punitorios automáticos en Cuentas Corrientes.
- Constancias opcionales de entrega parcial o exportación por WhatsApp/PDF (`future`).
- Búsqueda FTS5/USB HID, impresión ESC/POS y remarcador CSV (`next`).

## Falsified by

1. Un `UPDATE`, `DELETE` o segunda `REVERSION` muta el `Ledger` `cc_movimientos`.
2. Un cobro CC por transferencia/tarjeta altera el efectivo teórico del `Turno de Caja`, o una `REVERSION` modifica un turno cerrado.
3. Una venta con `CUENTA_CORRIENTE` procede con cliente inactivo o excediendo `limite_credito_centavos > 0` sin PIN supervisor.
4. Una `REVERSION` sobre cobro cancelatorio deja `CANCELACION_CC` en estado `EMITIDO`.
5. Una `Devolución` supera lo vendido acumulado, sobregira una boleta CC o no reingresa stock ni registra su efecto financiero.

## Open Questions

- ¿Qué formato y campos mínimos tendrá el resumen de Cuenta Corriente exportable por WhatsApp/PDF cuando se aborde la capacidad diferida? (`owner: Producto`, `trigger: Antes de promover exportación de resúmenes desde future`)
