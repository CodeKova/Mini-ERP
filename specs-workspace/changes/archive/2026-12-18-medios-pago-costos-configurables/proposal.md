# Propuesta: Medios de Pago y Costos Configurables (`medios-pago-costos-configurables`)

**Risk Tier:** Tier 3 (Critical / Business — migración de esquema SQLite, aritmética monetaria `i64` + `rust_decimal` Half-Up, compatibilidad de ventas y panel administrativo RBAC en tiempo real).

## Why

El catálogo de medios de pago actual depende de tasas fijas solo para `TARJETA` (`tarjetas_tasas`) y no permite configurar recargos porcentuales (`%`), descuentos por medio (`-%`) ni costos fijos (`$`) para Efectivo, Transferencia/QR, Débito, Crédito en cuotas o Cuenta Corriente ([POS_OPERATIVO_V3.md §2 D3](../../../POS_OPERATIVO_V3.md)). Sin este catálogo unificado y auditable, el mostrador POS no puede mostrar ni cobrar costos reales por medio de pago ni el administrador puede ajustarlos en vivo.

## What Changes

1. **Migración `0012_medios_pago_costos.sql`:**
   - Crea la tabla `medios_pago` (`codigo`, `nombre`, `tipo_base`, `recargo_bp`, `costo_fijo_centavos`, `cuotas`, `requiere_cuenta_transferencia`, `requiere_cliente`, `activo`, `orden`) con seed idempotente inicial (Efectivo `0 %`, Débito `0 %`, Transferencia/QR `0 %`, Crédito 1 cuota `0 %`, Crédito 3 cuotas, Crédito 6 cuotas, Cuenta Corriente).
   - Agrega columnas de desglose a `ventas` (`subtotal_neto_centavos`, `recargo_total_centavos`) y a `venta_pagos` (`medio_pago_id`, `recargo_bp`, `costo_fijo_centavos`, `recargo_centavos`).
2. **Motor de cálculo exacto en backend (`src/domain/money.rs`, `src/domain/ventas.rs`, `src/db/ventas_repo.rs`):**
   - Soporte de `recargo_bp` con signo (`-10_000..=30_000` bp) + `costo_fijo_centavos >= 0` mediante `i64` y `rust_decimal` (`RoundingStrategy::MidpointAwayFromZero`), sin `f32`/`f64`.
   - Resolución de `medio_pago_id` (opcional en `PagoVentaInput` para mantener compatibilidad con contratos previos y `tarjetas_tasas`), validando `activo = 1`, `requiere_cliente` y `requiere_cuenta_transferencia`.
   - Desglose persistido en `ventas`, `venta_pagos` y `comprobantes`.
3. **Panel Admin en tiempo real (`/admin/medios-pago`):**
   - Vista Blueprint Técnico para `ADMIN` (protegida por RBAC; `403` para `CAJA`) con alta, edición inline HTMX de `recargo_bp` (`%`), `costo_fijo_centavos` (`$`), `cuotas`, flags y estado `activo/inactivo`, advertencia legal explícita en Crédito 1 cuota (`Ley 25.065 Art. 37 inc. c` y `Res. 51/2017`), y endpoint JSON de lectura para integraciones y POS.

## Non-goals

- Rediseño del mostrador `/pos/panel` y cobro directo `F4` (pertenece a `pos-mostrador-operativo-y-cobro-directo`).
- Integraciones API con bancos, Open Finance o terminales POSNET/Mercado Pago externas.
- Facturación electrónica ARCA WSFEv1 o impresión térmica ESC/POS directa.

## Falsified by

- Cualquier uso de `f32`/`f64` o `parseFloat(` en cálculos de recargos, descuentos o costos fijos.
- Inconsistencia entre `ventas.subtotal_neto_centavos + ventas.recargo_total_centavos` y `ventas.total_centavos` o la suma de `venta_pagos.monto_centavos`.
- Mutación exitosa desde rol `CAJA` sobre `/admin/medios-pago` o cobro aceptado con un `medio_pago_id` inactivo.
- Regresión en escenarios BDD existentes de `ventas-y-pagos.feature` o falla en `cargo test` / `cargo clippy --all-targets -- -D warnings`.

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| — | Ninguna (decisiones cerradas en entrevista autónoma `1A 2A 3A 4A 5A`). | Product Owner | N/A |
