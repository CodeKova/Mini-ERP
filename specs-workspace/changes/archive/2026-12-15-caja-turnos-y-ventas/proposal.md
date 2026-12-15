# Propuesta: `caja-turnos-y-ventas`

> **Tier de riesgo:** Tier 3 — Critical / Business (ciclo operativo de `Turno de Caja`, `Arqueo Ciego`, ventas atómicas idempotentes, pagos combinados y descuentos con autorización).

## Why

`erp-mini` ya cuenta con el núcleo SQLite durable, aritmética monetaria exacta y RBAC (`core-bootstrap-sqlite`), pero todavía no permite cobrar en mostrador ni controlar el efectivo real del local. Habilitar `Turno de Caja` con `Arqueo Ciego` y ventas atómicas idempotentes sobre el monolito Rust + Axum + MiniJinja + HTMX protege el cuadrar de caja, resguarda el margen mediante topes de descuento con `PIN` de supervisor y garantiza continuidad de mostrador sin bloquear ventas por stock negativo.

## What Changes

- **Migración `0002_caja_turnos_y_ventas.sql`:**
  - Índice único parcial para garantizar máximo 1 `Turno de Caja` `ABIERTO` por usuario.
  - Columnas `descuento_total_bp`, `autorizado_por_id` y `payload_hash` en `ventas` para auditoría e idempotencia estricta.
  - Topes de descuento configurables por rol en `config_comercio` (defaults: `VENDEDOR = 0`, `CAJA = 500`, `ADMIN = 10000` `Basis Points`) y fila semilla `id = 1`.
  - Restricciones `CHECK` en `caja_movimientos` (`monto_centavos > 0` y motivo no vacío).
- **Turnos de Caja y `Arqueo Ciego`:** Apertura con `fondo_inicial_centavos`, registro de `caja_movimientos` (`INGRESO`/`RETIRO` con motivo obligatorio) y cierre inmutable por titular o `ADMIN` donde `CAJA` recibe confirmación sin ver `saldo_teorico_centavos` ni `diferencia_centavos` (visibles solo para `ADMIN`).
- **Ventas atómicas e idempotentes (`idempotency_key`):** Reintento con igual `idempotency_key` y mismo payload devuelve la venta original (`200 OK`) sin duplicar ni descontar stock; payload distinto devuelve conflicto (`409`).
- **Pagos combinados 1:N (`venta_pagos`):** Soporte para `EFECTIVO`, `TARJETA` (validado contra `tarjetas_tasas`, `1` cuota `0 bp`, recargo en `Basis Points` sumado al tramo y a `ventas.total_centavos`) y `TRANSFERENCIA` (cuenta activa, estado `PENDIENTE`/`VERIFICADA` y transición auditada `PENDIENTE -> VERIFICADA` por `CAJA`/`ADMIN`). Rechazo explícito de `CUENTA_CORRIENTE` hasta su incremento dedicado.
- **Descuentos y stock:** Tope por rol validado en backend; superarlo exige `supervisor_username + PIN` (`Argon2id`) auditado en `autorizado_por_id`. Descuento de stock en `Mili-unidad` permitiendo negativo alertado, actualización atómica de `productos.ultima_venta_ts` (`INV-PERF-01`), rechazo de fracciones si `permite_fraccion = 0` y emisión de `comprobantes` (`VENTA_CAJA` con `snapshot_comercio_json` y leyenda de `Documento Interno`).
- **Web SSR/HTMX:** Rutas y plantillas MiniJinja bajo `/caja/*` y `/admin/caja/*` protegidas por `RequireCaja` / `RequireAdmin`.

## Non-goals

- `Pedido POS` con `terminal_lock_id` / `heartbeat` (`pedidos-pos-a-caja`).
- `Boleta de Cuenta Corriente`, `Ledger` CC y `Devolución` (`cuentas-corrientes-y-devoluciones`).
- Carga de facturas de compra (`compras-precios-y-proveedores`), búsqueda FTS5/HID e impresión ESC/POS.

## Falsified by

1. Un mismo usuario logra abrir dos `Turno de Caja` simultáneos o se registra una venta sin turno abierto.
2. Un operador `CAJA` visualiza `saldo_teorico_centavos` o `diferencia_centavos` al cerrar, o un turno `CERRADO` admite modificaciones.
3. Un reintento con el mismo `idempotency_key` duplica ventas/stock o acepta un payload diferente sin conflicto.
4. Se aplica un descuento superior al tope del rol sin `PIN` de supervisor válido auditado en `autorizado_por_id`.
5. Se bloquea una venta por stock negativo o se acepta una cantidad no múltiplo de `1000` `Mili-unidad` cuando `permite_fraccion = 0`.

## Open Questions

- ¿Cuándo se actualizará `source_of_truth.md` para reflejar el stack Rust + Axum + MiniJinja + HTMX vigente en reemplazo del borrador `v0.3-frozen` (Next.js/React)? (`owner: Tech Lead`, `trigger: Antes de iniciar el siguiente incremento del roadmap`)
