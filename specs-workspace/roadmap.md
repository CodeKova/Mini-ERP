# Roadmap (`erp-mini`)

> Semilla inicial derivada de la Sección 6 de [source_of_truth.md](../source_of_truth.md) (`v0.2-frozen`).

## Active Increment

- `caja-turnos-y-ventas` (Tier 3): Apertura/cierre de `Turno de Caja` con `Arqueo Ciego`, retiros de efectivo con motivo obligatorio, ventas atómicas con `idempotency_key`, pagos combinados (`venta_pagos`), control de transferencias (`VERIFICADA`/`PENDIENTE`), descuentos con PIN supervisor y descuento de stock permitiendo negativo alertado.
- `pedidos-pos-a-caja` (Tier 2): Flujo `Pedido POS` -> Caja con toma atómica, `terminal_lock_id` + `locked_at` (*heartbeat*) y liberación explícita ("Liberar y retomar") tras 10 minutos sin actividad.
- `compras-precios-y-proveedores` (Tier 3): Carga de facturas de compra con Isla JS + `localStorage` (sin borradores en DB), `UNIQUE(proveedor_id, tipo_comp, nro_comp)`, percepciones separadas, fórmula en cascada con redondeo Half-Up (`MidpointAwayFromZero`), bloqueo de anulación con ventas posteriores o pagos imputados y comparador de proveedores por `Costo Aterrizado`.
- `cuentas-corrientes-y-devoluciones` (Tier 3): `Ledger` inmutable de Cuentas Corrientes (`COBRO`/`REVERSION`), anulación automática de comprobantes `CANCELACION_CC` al revertir y circuito de `Devolución` con efecto financiero explícito en Caja o `Boleta de Cuenta Corriente`.

## Next Increment

- `busqueda-fts5-y-teclado-hid` (Tier 2): Tabla virtual FTS5 trigram sin tildes, múltiples códigos (`producto_codigos`), atajos fijos (`F2`, `F4`, `F9`, `Esc`) y captura global de escáner USB HID.
  - Open Question: ¿Cuál es el umbral exacto de milisegundos entre teclas para distinguir escáner HID de tipeo humano en notebooks lentas? (`owner: Tech Lead`, `trigger: Antes de promover a now`)
- `impresion-hibrida-escpos-a4` (Tier 3): Adaptador ESC/POS TCP 9100 / cola raw con corte parcial `GS V` entre ORIGINAL/DUPLICADO y pulso de cajón `ESC p`, más vistas A4 `@media print` con leyenda de `Documento Interno`.
  - Open Question: ¿Qué modelos concretos de impresoras térmicas 58/80 mm (Epson, Hasar, genéricas) se usarán en el piloto para validar tablas de caracteres CP858/CP1252? (`owner: Operaciones / Producto`, `trigger: Antes de iniciar pruebas de integración`)
- `remarcador-masivo-y-csv` (Tier 2): Categorización (rubros/marcas), remarcador masivo porcentual con vista previa/auditoría e importación/exportación CSV (catálogo + puente para estudio contable).
  - Open Question: ¿Qué columnas exactas requiere el estudio contable piloto en el CSV de ventas y compras? (`owner: Producto`, `trigger: Antes de promover a now`)
- `dashboard-alertas-y-backups` (Tier 2): Panel de 6 indicadores (ventas devengadas vs. dinero real), alertas en `< 5 ms` (`ultima_venta_ts`), transición automática de estados de productos y rutina automatizada `VACUUM INTO` + `PRAGMA integrity_check;`.
  - Open Question: ¿Cuál será el destino externo por defecto del backup 3-2-1 en el local piloto (pendrive USB montado vs. carpeta sincronizada externa)? (`owner: Operaciones`, `trigger: Previo a despliegue piloto`)

## Future Possibilities

- Listas de precios diferenciadas (ej. Mostrador / Gremio / Mayorista) sobre el catálogo base.
- Constancia opcional de entrega parcial en Cuentas Corrientes y exportación de resúmenes por WhatsApp/PDF.
- Módulo opcional y desacoplado de facturación electrónica (ARCA WSFEv1) en caso de que el comercio decida abandonar su facturador externo.

## Non-Goals

- Emisión fiscal directa ARCA (WSFEv1/WSAA/CAEA/RG 5614/AGIP 169) o controladores fiscales en v1.
- Contabilidad de partida doble completa, liquidación de sueldos o MRP/producción.
- Integraciones API directas con bancos/Open Finance/POSNET o sincronización con e-commerce (Mercado Libre / Tiendanube).
- Arquitectura multi-sucursal distribuida, microservicios, Docker/Kubernetes o motores experimentales (Limbo/Turso).

## Completed

- [x] core-bootstrap-sqlite (archived 2026-12-15)
