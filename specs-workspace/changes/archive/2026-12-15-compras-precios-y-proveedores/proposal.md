# Propuesta: `compras-precios-y-proveedores`

> **Tier de riesgo:** Tier 3 — Critical / Business (precios en cascada Half-Up, facturas de compra idempotentes, anulación con snapshots, pagos a proveedores y comparador por `Costo Aterrizado`).

## Why

`erp-mini` opera turnos de caja, ventas y `Pedido POS`, pero carece del circuito de abastecimiento y formación de precios. Sin carga estructurada de facturas, prioridad de `Ganancia Objetivo` ni `Costo Aterrizado`, el comercio arriesga desfasajes de costos, pérdida de margen por redondeo y comparaciones engañosas sin flete.

## What Changes

- **Migración `0004_compras_precios_y_proveedores.sql`:**
  - `facturas_compra`: `payload_hash`, `anulada_ts`, `anulada_por_id`, `motivo_anulacion`.
  - `factura_compra_items`: snapshots previos (`costo_previo_centavos`, `precio_previo_centavos`, `ultima_compra_prev_ts`).
  - `proveedor_pagos`: `idempotency_key` (`UNIQUE` parcial), `payload_hash`, `caja_movimiento_id`, índices y triggers.
- **Dominio (`src/domain/money.rs`, `src/domain/compras.rs`):**
  - Cascada `C_neto × (1 + Flete) × (1 + Ganancia) × (1 + IVA)` con `rust_decimal` y redondeo Half-Up (`MidpointAwayFromZero`) a la centena.
  - `Costo Aterrizado`: `C_neto × (1 + Flete) × (1 + IVA)`.
  - `total_centavos = ∑(C_neto × unidades × (1 + IVA)) + percepciones_centavos` (sin flete).
  - Prioridad de `productos.ganancia_objetivo_bp` sobre encabezado; override manual acotado a la factura.
- **Facturas y anulación (`src/db/compras_repo.rs`):**
  - Alta idempotente (`idempotency_key` + `payload_hash`), `UNIQUE(proveedor_id, tipo_comp, nro_comp)` estricto y cálculo por bultos enteros (`stock_mili = bultos × unid_por_bulto × 1000`).
  - Actualización atómica de `stock_mili`, `costo_neto_centavos`, `precio_venta_centavos`, `ultima_compra_ts` y `stock_movimientos`.
  - Anulación bloqueada ante ventas posteriores o pagos imputados; si procede, revierte stock y restaura snapshots previos.
- **Proveedores y comparador (`src/db/proveedores_repo.rs`):**
  - ABM de proveedores y pagos idempotentes desacoplados por defecto de Caja; flag `descontar_de_caja: true` exige `Turno de Caja` abierto y asienta `RETIRO` en `caja_movimientos`.
  - Comparador por producto ordenado por menor `Costo Aterrizado`.
- **Web e Isla JS (`src/web/compras_routes.rs`, `static/compras.js`):**
  - Rutas `/admin/compras/*`, `/admin/proveedores/*` y `/admin/productos/{id}/*` bajo `RequireAdmin`.
  - Isla JS con `localStorage` + `beforeunload`, sin borradores en DB.

## Non-goals

- Cuentas Corrientes y `Devolución` (`cuentas-corrientes-y-devoluciones`).
- Búsqueda FTS5/USB HID, remarcador masivo/CSV, ESC/POS y emisión fiscal ARCA.
- Compras fraccionadas por `Mili-unidad` directa.

## Falsified by

1. La cascada o Half-Up desvía el precio, o `percepciones_centavos` contamina `costo_neto_centavos` o el `Costo Aterrizado`.
2. Se duplica una factura con igual `idempotency_key` o se recarga un `(proveedor_id, tipo_comp, nro_comp)` ya usado o anulado.
3. Se anula una factura con ventas posteriores o pagos imputados, o no restaura costo, precio y `ultima_compra_ts`.
4. Un pago con `descontar_de_caja: true` procede sin `Turno de Caja` abierto o sin `RETIRO` atómico.
5. `CAJA` o `VENDEDOR` acceden al módulo, o el comparador ordena por costo neto en vez de `Costo Aterrizado`.

## Open Questions

- ¿En `remarcador-masivo-y-csv` el estudio contable requerirá `percepciones_centavos` discriminado por jurisdicción (IIBB/IVA) o como total único? (`owner: Producto`, `trigger: Antes de promover remarcador-masivo-y-csv a now`)
