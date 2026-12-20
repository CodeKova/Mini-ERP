# Propuesta: Edición de Pedido POS tomado en `/pos/panel` (`pos-editar-pedido-tomado-en-panel`)

**Risk Tier:** Tier 3 (Critical / Business — flujo de `Pedido POS`, precios congelados, bloqueo por terminal con heartbeat y cobro atómico).
**Horizonte:** `now` (promovido desde `next`, ref.: `ROADMAP_V4.md §2.2`, `OQ-V4-02` Opción A).

## Why

Hoy `CAJA` toma un `Pedido POS` pendiente y solo puede cobrarlo o enviarlo a papelera desde `/caja/panel`. Si el cliente pide sumar un producto o cambiar cantidades antes de pagar, el operador debe recrear el pedido. Abrirlo en `/pos/panel` evita retrabajo, conserva exclusividad por terminal y respeta precios congelados.

## What Changes

- **Dominio y persistencia (`src/domain/pedidos.rs`, `src/db/pedidos_repo.rs`):**
  - Comando `actualizar_items_pedido` (`ActualizarPedidoItemsInput`) en `DbWriter` con `with_savepoint`, sin migración SQL.
  - Exige `EN_PROCESO`, `en_papelera = 0` y titularidad `terminal_lock_id`; ante violación responde `409 Conflict`.
  - Ítems originales conservan `precio_unitario_centavos` congelado; nuevos ítems usan `precio_venta_centavos` vigente (rechaza `<= 0`).
  - Valida lista no vacía, cantidades positivas enteras si `permite_fraccion = 0` y `descuento_bp` dentro del tope del rol. Recalcula `total_centavos` en `i64`, renueva `locked_at` y no toca stock.
  - Al liberar tras guardar cambios, estos persisten en `PENDIENTE`.
- **Rutas HTTP (`src/web/pedidos_routes.rs`):**
  - `PUT /caja/pedidos/{id}/items` (`RequireCaja`) con evento SSE `ACTUALIZADO`.
- **UI y JS (`templates/pos/panel.html`, `static/pedidos-pos.js`, `static/busqueda-hid.js`):**
  - En `/caja/panel`, botones **Tomar y editar** (`PENDIENTE`) y **Editar en POS** (`EN_PROCESO` propio).
  - En `/pos/panel?pedido_id={id}`, carga el pedido, muestra banner `Editando Pedido POS #ID` (`Guardar cambios`, `Confirmar Cobro (F4)`, `Liberar pedido`), mantiene heartbeat y cobra con `idempotency_key` UUIDv4 único.

## Non-goals

- Sin migraciones SQL ni tablas de borrador.
- Sin edición sobre pedidos `PENDIENTE`, `COBRADO`, `CANCELADO` o en papelera.
- Sin descuento de stock antes de cobrar.
- Sin cambios en `source_of_truth.md`.

## Falsified by

- Un ítem original cambia de precio congelado al subir el catálogo.
- Un ítem nuevo entra con precio `<= 0` o desactualizado.
- Una terminal ajena edita un pedido con bloqueo vigente.
- Una edición deja el pedido vacío, fracciona un no fraccionable o altera stock.
- El cobro omite `idempotency_key` o duplica ventas/descuentos.

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-V4-02` | **Resuelta (`Opción A`, 2026-12-20):** Ítems originales mantienen precio congelado; nuevos usan vigente; guardado atómico persiste al liberar. | Product Owner | Cerrada previo a `/spec-propose`. |
