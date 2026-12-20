# Diseño Técnico: `caja-arqueo-ciego-autosuma-no-efectivo`

## 1. Decisiones de Arquitectura (Entrevista Autónoma `1A 2A 3A 4A 5A`)

1. **Visibilidad en `Arqueo Ciego` (`OQ-V4-03` — Opción A):**
   - El operador `CAJA` solo cuenta billetes e ingresa el efectivo físico (`conteo_fisico_centavos` / `conteo_fisico_pesos`) en `/caja/panel` y en el modal `#modal-pos-turno` de `/pos/panel`.
   - Al confirmar el cierre (`POST /caja/turnos/cerrar`), el backend autosuma en `i64` los medios no efectivos del turno y los devuelve en `CierreCajaOperador.no_efectivo` (JSON) o en el fragmento HTMX de confirmación (en pesos `$`), manteniendo **estrictamente omitidos** `saldo_teorico_centavos` y `diferencia_centavos`.
   - `ADMIN` consulta `GET /admin/caja/turnos/{id}/arqueo` y visualiza el desglose completo de efectivo (con saldo teórico, conteo físico y diferencia) + no efectivos + `total_recaudado_centavos`.
2. **Transferencias `VERIFICADA` vs `PENDIENTE` (Opción A):**
   - Se acumulan en campos separados: `transferencias_verificadas_centavos` y `transferencias_pendientes_centavos`.
   - Ambas se suman en `total_no_efectivo_centavos` para cuadrar la facturación no efectiva del turno.
   - Si `transferencias_pendientes_centavos > 0`, `templates/caja/arqueo.html` exhibe una advertencia visual (`badge` de atención) para que `ADMIN` revise la conciliación.
   - Nota: las transferencias con `estado_transferencia IS NULL` (datos legados si existieran) se tratan como `PENDIENTE` mediante `COALESCE(vp.estado_transferencia, 'PENDIENTE') = 'PENDIENTE'` o explícitamente separando `= 'VERIFICADA'` vs `!= 'VERIFICADA'`, evitando pérdida silenciosa de montos.
3. **Sin migración SQL (Opción A):**
   - Los registros de `venta_pagos` y `cc_movimientos` asociados a un `turno_id` son inmutables (y `cc_movimientos` tiene triggers `no_update` / `no_delete`).
   - Por simplicidad Lean y `100%` retrocompatibilidad con turnos históricos, `sumar_componentes_no_efectivos` calcula los totales en `i64` directamente sobre `venta_pagos JOIN ventas` y `cc_movimientos`.
4. **Cobertura de medios no efectivos (Opción A):**
   - `venta_pagos` del turno:
     - `medio = 'TARJETA'` → `ventas_tarjeta_centavos`
     - `medio = 'TRANSFERENCIA'` y `estado_transferencia = 'VERIFICADA'` → `transferencias_verificadas_centavos`
     - `medio = 'TRANSFERENCIA'` y `COALESCE(estado_transferencia, 'PENDIENTE') != 'VERIFICADA'` → `transferencias_pendientes_centavos`
     - `medio = 'CUENTA_CORRIENTE'` → `ventas_cuenta_corriente_centavos`
   - `cc_movimientos` del turno (netos de `REVERSION`: `COBRO` suma, `REVERSION` resta):
     - `medio = 'TARJETA'` → `cobros_cc_tarjeta_centavos`
     - `medio = 'TRANSFERENCIA'` → `cobros_cc_transferencia_centavos`
   - `EFECTIVO` **nunca** entra en `ResumenNoEfectivoTurno`.
   - `total_no_efectivo_centavos` = suma exacta de los 6 componentes con `sumar_centavos` (`i64`, `INV-MONEY-01`).
   - En `DetalleArqueoAdmin`, `total_recaudado_centavos = conteo_fisico.map(|c| sumar_centavos(c, total_no_efectivo))`.
5. **Validaciones y casos negativos (Opción A):**
   - Turno sin pagos no efectivos → todos los campos en `0`.
   - `conteo_fisico_centavos < 0` → `422 Unprocessable Entity`.
   - Segundo cierre sobre turno `CERRADO` → `409 Conflict`.
   - `CAJA` consultando `/admin/caja/turnos/{id}/arqueo` → `403 Forbidden`.

## 2. Contrato de Datos

### `ResumenNoEfectivoTurno` (`src/domain/caja.rs`)
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct ResumenNoEfectivoTurno {
    pub ventas_tarjeta_centavos: i64,
    pub transferencias_verificadas_centavos: i64,
    pub transferencias_pendientes_centavos: i64,
    pub ventas_cuenta_corriente_centavos: i64,
    pub cobros_cc_tarjeta_centavos: i64,
    pub cobros_cc_transferencia_centavos: i64,
    pub total_no_efectivo_centavos: i64,
}
```

### `CierreCajaOperador` (JSON para `CAJA`)
Mantiene `turno_id`, `estado`, `conteo_fisico_centavos`, `cerrado_ts` y agrega `no_efectivo: ResumenNoEfectivoTurno`. **No** contiene `saldo_teorico_centavos` ni `diferencia_centavos`.

### `DetalleArqueoAdmin` (JSON para `ADMIN`)
Mantiene todos los campos existentes y agrega `no_efectivo: ResumenNoEfectivoTurno` y `total_recaudado_centavos: Option<i64>`.

## 3. UI / UX y Unidades Humanas

- `templates/caja/panel.html` y `templates/pos/panel.html`: texto aclaratorio conciso indicando que los pagos no efectivos se suman automáticamente al cerrar y el operador solo debe contar e ingresar el efectivo físico.
- `src/web/caja_routes.rs` (`cerrar_turno_handler`, rama HTMX): incluye en `#caja-feedback` / `#pos-turno-feedback` el total no efectivo en pesos (`$`) y el desglose básico (tarjetas, transferencias verificadas/pendientes, CC), sin filtrar saldo teórico ni diferencia.
- `templates/caja/arqueo.html` (`ADMIN`):
  - Mantiene las 4 KPI cards de efectivo + agrega KPI de `Total no efectivo` y `Total recaudado`.
  - Agrega en la tabla de efectivo las filas faltantes de `Cobros CC en efectivo` y `Devoluciones en efectivo` (defecto latente detectado durante exploración).
  - Agrega sección/tabla de `Medios no efectivos (autosuma)` con badge de advertencia si `transferencias_pendientes_centavos > 0`.
  - Formato con filtro `| ars` y `tabular-nums`, sin exponer términos internos (`centavos`, `Mili-unidad`, `Basis Points`).

## 4. Performance SQLite

- Las consultas en `sumar_componentes_no_efectivos` se ejecutan por `turno_id` único en `ventas` y `cc_movimientos`, reutilizando las conexiones existentes (`writer` al cerrar, `reader` en `/admin/caja/turnos/{id}/arqueo`).
- Durante `/spec-apply` se verificará `EXPLAIN QUERY PLAN` de ambas consultas sobre disco real en tests unitarios/integración de `caja_repo`.

## 5. Nota sobre `source_of_truth.md`

- **Prohibido modificar `source_of_truth.md` sin confirmación humana.**
- El cambio **respeta** íntegramente `source_of_truth.md` §3.2 (`Arqueo Ciego` mantiene ocultos el saldo teórico de efectivo y la diferencia para `CAJA`).
- En `SOURCE_OF_TRUTH_NOTES` se sugiere, opcionalmente para revisión humana futura, mencionar en §3.2 que la autosuma de medios no efectivos (con desglose `VERIFICADA` / `PENDIENTE` en transferencias) se expone al cerrar el turno sin revelar el saldo teórico de efectivo.
