# Propuesta: `pedidos-pos-a-caja`

> **Tier de riesgo:** Tier 2 — Internal / Operational Flow (flujo `Pedido POS` → Caja con bloqueo por terminal `terminal_lock_id` + `locked_at`, *heartbeat* cada 60 s, SSE acotado con `Page Visibility API` y liberación explícita tras 10 minutos sin actividad).

## Why

`erp-mini` ya dispone de turnos de caja, arqueo ciego y ventas atómicas (`caja-turnos-y-ventas`), pero los vendedores de mostrador todavía no pueden enviar pedidos hacia Caja. Habilitar el circuito desacoplado Mostrador POS → Caja sobre LAN permite cargar pedidos en paralelo mientras las cajas cobran sin duplicar cobros ni trabar pedidos abandonados, respetando `INV-DB-01/02/03`, `INV-MONEY-01/02`, `INV-PERF-01` e `INV-SEC-01`.

## What Changes

- **Migración `0003_pedidos_pos_a_caja.sql`:** Índice de cola `pedidos(estado, creado_ts)`, índice único parcial en `ventas(pedido_id) WHERE pedido_id IS NOT NULL` y triggers de integridad en `pedido_items`.
- **Dominio y repositorio `pedidos` (`src/domain/pedidos.rs`, `src/db/pedidos_repo.rs`):**
  - Alta de `Pedido POS` desde Mostrador congelando `precio_unitario_centavos` sin reservar ni descontar stock, validando `permite_fraccion` y `tope_descuento_vendedor_bp`.
  - Toma atómica (`PENDIENTE` → `EN_PROCESO`) con `terminal_lock_id` (UUID por pestaña en `sessionStorage`).
  - *Heartbeat* de la terminal dueña, liberación voluntaria por titular y **"Liberar y retomar"** habilitado para cualquier Caja o `ADMIN` tras `>= 600 s` sin actividad (reloj del servidor).
  - Cancelación (`CANCELADO`) respetando rol y titularidad del bloqueo.
- **Cobro atómico integrado (`src/db/ventas_repo.rs`):** Transacción `BEGIN IMMEDIATE` que verifica `EN_PROCESO` + `terminal_lock_id`, usa `precio_unitario_centavos` congelado, aplica descuentos adicionales con `PIN` `Argon2id`, descuenta stock (`ultima_venta_ts`), emite `Documento Interno`, vincula `ventas.pedido_id` con `idempotency_key` y pasa el pedido a `COBRADO`.
- **Web SSR/HTMX + SSE + Isla JS Vanilla:** Rutas `/pos/panel`, `/pos/pedidos*`, `/caja/pedidos*`, stream SSE `/caja/pedidos/stream` (`tokio::sync::broadcast` + `tokio-stream`) y `/static/pedidos-pos.js` con *heartbeat* cada `60 s` y `Page Visibility API`.

## Non-goals

- Facturas de compra (`compras-precios-y-proveedores`).
- `Boleta de Cuenta Corriente`, `Ledger` CC y `Devolución` (`cuentas-corrientes-y-devoluciones`).
- Búsqueda FTS5 / teclado HID (`busqueda-fts5-y-teclado-hid`) e impresión ESC/POS (`impresion-hibrida-escpos-a4`).
- Reserva blanda de stock al crear un `Pedido POS`.

## Falsified by

1. Dos terminales toman simultáneamente el mismo `Pedido POS` o cobran dos veces el mismo `pedido_id`.
2. Una terminal ajena renueva el *heartbeat*, libera voluntariamente o ejecuta "Liberar y retomar" antes de `600 s` de inactividad.
3. Crear un `Pedido POS` modifica stock o permite al vendedor superar `tope_descuento_vendedor_bp` o fraccionar productos indivisibles.
4. Cobrar un `Pedido POS` ignora el precio congelado en `pedido_items` o duplica ventas/stock ante reintento con igual `idempotency_key`.
5. Un `VENDEDOR` cancela un pedido `EN_PROCESO`/`COBRADO`, o un operador cancela un pedido con bloqueo activo ajeno antes de `600 s`.

## Open Questions

- ¿Conviene parametrizar el TTL de bloqueo vía variable de entorno `ERP_PEDIDO_LOCK_TTL_SECS` (manteniendo `600` por defecto según `source_of_truth.md`) para futuros locales con atención más lenta? (`owner: Operaciones / Tech Lead`, `trigger: Previo a despliegue piloto multi-caja`)
