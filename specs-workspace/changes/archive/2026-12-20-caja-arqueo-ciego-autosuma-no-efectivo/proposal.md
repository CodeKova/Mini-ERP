# Propuesta: Autosuma de medios no efectivos en Arqueo Ciego (`caja-arqueo-ciego-autosuma-no-efectivo`)

- **Risk Tier:** Tier 3 (Crítico / Negocio — cálculo monetario entero en cierre de `Turno de Caja`, visibilidad RBAC en `Arqueo Ciego` y actualización de UI HTMX/MiniJinja).
- **Horizonte:** `now` (promovido desde `## Next Increment` en `specs-workspace/roadmap.md`, `V4-03`).
- **Dependencias:** `caja-turnos-y-ventas`, `medios-pago-costos-configurables`.

## Why

Hoy el cierre de `Turno de Caja` con `Arqueo Ciego` solo suma movimientos de efectivo (`caja_movimientos`, `venta_pagos` en `EFECTIVO`, `cc_movimientos` en `EFECTIVO` y `devoluciones` en efectivo). El operador y `ADMIN` no obtienen una autosuma de medios de pago no efectivos (tarjetas, transferencias verificadas/pendientes y cuenta corriente). Agregar esta autosuma en backend con aritmética `i64` permite que el empleado solo cuente billetes e ingrese el efectivo físico mientras el sistema consolida los cobros electrónicos y preserva oculto el saldo teórico de efectivo para `CAJA`.

## What Changes

1. **Dominio (`src/domain/caja.rs`):**
   - Nuevo struct `ResumenNoEfectivoTurno` (`i64`): `ventas_tarjeta_centavos`, `transferencias_verificadas_centavos`, `transferencias_pendientes_centavos`, `ventas_cuenta_corriente_centavos`, `cobros_cc_tarjeta_centavos`, `cobros_cc_transferencia_centavos`, `total_no_efectivo_centavos`.
   - Función pura `calcular_total_no_efectivo` con `sumar_centavos` (`INV-MONEY-01`).
   - Campos aditivos `no_efectivo: ResumenNoEfectivoTurno` en `CierreCajaOperador` y `DetalleArqueoAdmin`, más `total_recaudado_centavos: Option<i64>` (`conteo_fisico + total_no_efectivo`) en `DetalleArqueoAdmin`.
   - `CierreCajaOperador` **mantiene omitidos** `saldo_teorico_centavos` y `diferencia_centavos` (`Arqueo Ciego`).
2. **Persistencia (`src/db/caja_repo.rs`):**
   - Helper `sumar_componentes_no_efectivos(conn, turno_id)` consultando `venta_pagos` (`TARJETA`, `TRANSFERENCIA` separada por `estado_transferencia`, `CUENTA_CORRIENTE`) y `cc_movimientos` (`TARJETA`, `TRANSFERENCIA` netos de `REVERSION`).
   - Sin migración SQL destructiva: cálculo determinístico sobre registros inmutables del turno.
3. **Web / UI (`src/web/caja_routes.rs`, `templates/caja/panel.html`, `templates/pos/panel.html`, `templates/caja/arqueo.html`):**
   - En cierre HTMX de `CAJA`, el mensaje de confirmación incluye la autosuma de medios no efectivos (sin revelar saldo teórico ni diferencia) y recuerda que solo se cuenta efectivo físico.
   - En `/admin/caja/turnos/{id}/arqueo`, se muestra el desglose completo de efectivo (incluyendo cobros CC y devoluciones en efectivo) y medios no efectivos (advirtiendo si existen transferencias `PENDIENTE > $ 0`).
   - En UI solo se exponen montos en `$` (sin `centavos`/`ctvs`, `Mili-unidad` ni `Basis Points`).

## Non-goals

- No se modifica `source_of_truth.md` (matiz documentado en `design.md` para revisión humana).
- No se agrega migración SQL ni columnas nuevas a `caja_turnos`.
- No se revela `saldo_teorico_centavos` ni `diferencia_centavos` al rol `CAJA`.
- No se integran APIs bancarias/POSNET para conciliar automáticamente transferencias.
- No se aplican *squircles* negros a montos (`V4-04` anulado).

## Falsified by

- Cualquier respuesta JSON o HTML del cierre para `CAJA` que incluya `saldo_teorico_centavos` o `diferencia_centavos`.
- Cualquier uso de `f32`/`f64`/`parseFloat` en el cálculo de totales no efectivos.
- Discrepancia entre `total_no_efectivo_centavos` y la suma entera de `TARJETA` + `TRANSFERENCIA` (`VERIFICADA` + `PENDIENTE`) + `CUENTA_CORRIENTE` + cobros CC no efectivos netos de `REVERSION`.
- Modificación del contrato de inmutabilidad (`409 Conflict` al re-cerrar turno o `403 Forbidden` si `CAJA` consulta `/admin/caja/turnos/{id}/arqueo`).

## Open Questions

- *Ninguna abierta:* `OQ-V4-03` fue resuelta el `2026-12-20` con la Opción A en `specs-workspace/roadmap.md`.
