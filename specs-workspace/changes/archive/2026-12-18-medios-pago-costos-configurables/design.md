# Diseño Técnico: Medios de Pago y Costos Configurables (`medios-pago-costos-configurables`)

## 1. Decisiones de Entrevista Autónoma

| # | Decisión | Elección | Justificación |
| :--- | :--- | :--- | :--- |
| 1 | Ubicación del panel Admin | **1A:** Ruta dedicada `/admin/medios-pago` en el menú `ADMIN` | Mantiene `/admin/sistema` enfocado en usuarios/sesiones/PIN y replica el patrón modular de `/admin/categorias` y `/admin/codigos`. |
| 2 | Compatibilidad `POST /caja/ventas` | **2A:** `medio_pago_id: Option<i64>` opcional en `PagoVentaInput` | Preserva 100 % de compatibilidad con `ventas-y-pagos.feature` y clientes API existentes, resolviendo el catálogo `medios_pago` cuando se envía `medio_pago_id`. |
| 3 | Fórmula de cálculo por pago | **3A:** `recargo_bp` con signo + `costo_fijo_centavos` sobre el monto base del pago (`Half-Up`) | Aplica `MidpointAwayFromZero` sobre el tramo imputado a cada medio y garantiza que `subtotal_neto_centavos + recargo_total_centavos == total_centavos`. |
| 4 | Regla legal 1 cuota y RBAC | **4A:** Advertencia legal visible en UI si `TARJETA` 1 cuota tiene `recargo_bp != 0`; edición solo `ADMIN`; bloqueo al desactivar último `EFECTIVO` activo | Cumple Ley 25.065 Art. 37 inc. c / Res. 51/2017 con `0 %` en seed, sin impedir configuraciones comerciales excepcionales. |
| 5 | Cobertura de bordes/negativos | **5A:** Descuento negativo (`-500` bp), `% + $` combinado, medio inactivo (`422`), RBAC `CAJA` (`403`), idempotencia de `0012` | Cubre invariantes `INV-MONEY-01/02`, `INV-DB-01/02/03` e `INV-SEC-01`. |

## 2. Esquema SQLite (`migrations/0012_medios_pago_costos.sql`)

```sql
CREATE TABLE IF NOT EXISTS medios_pago (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    codigo TEXT NOT NULL UNIQUE,
    nombre TEXT NOT NULL,
    tipo_base TEXT NOT NULL CHECK (tipo_base IN ('EFECTIVO', 'TARJETA', 'TRANSFERENCIA', 'CUENTA_CORRIENTE')),
    recargo_bp INTEGER NOT NULL DEFAULT 0 CHECK (recargo_bp BETWEEN -10000 AND 30000),
    costo_fijo_centavos INTEGER NOT NULL DEFAULT 0 CHECK (costo_fijo_centavos >= 0),
    cuotas INTEGER CHECK (cuotas IS NULL OR cuotas >= 1),
    requiere_cuenta_transferencia INTEGER NOT NULL DEFAULT 0 CHECK (requiere_cuenta_transferencia IN (0, 1)),
    requiere_cliente INTEGER NOT NULL DEFAULT 0 CHECK (requiere_cliente IN (0, 1)),
    activo INTEGER NOT NULL DEFAULT 1 CHECK (activo IN (0, 1)),
    orden INTEGER NOT NULL DEFAULT 0
);

ALTER TABLE ventas ADD COLUMN subtotal_neto_centavos INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ventas ADD COLUMN recargo_total_centavos INTEGER NOT NULL DEFAULT 0;

ALTER TABLE venta_pagos ADD COLUMN medio_pago_id INTEGER REFERENCES medios_pago(id);
ALTER TABLE venta_pagos ADD COLUMN recargo_bp INTEGER NOT NULL DEFAULT 0;
ALTER TABLE venta_pagos ADD COLUMN costo_fijo_centavos INTEGER NOT NULL DEFAULT 0;
ALTER TABLE venta_pagos ADD COLUMN recargo_centavos INTEGER NOT NULL DEFAULT 0;
```

- **Backfill seguro en migración:** Para ventas preexistentes en disco, `UPDATE ventas SET subtotal_neto_centavos = total_centavos, recargo_total_centavos = 0 WHERE subtotal_neto_centavos = 0 AND total_centavos != 0;` (sin mutar `total_centavos`).
- **Seed idempotente (`INSERT OR IGNORE` por `codigo`):**
  - `EFECTIVO` (`EFECTIVO`, `0` bp, `0` ctvs, `orden = 10`)
  - `DEBITO` (`TARJETA`, `0` bp, `0` ctvs, `cuotas = 1`, `orden = 20`)
  - `TRANSFERENCIA_QR` (`TRANSFERENCIA`, `0` bp, `0` ctvs, `requiere_cuenta_transferencia = 1`, `orden = 30`)
  - `CREDITO_1` (`TARJETA`, `0` bp, `0` ctvs, `cuotas = 1`, `orden = 40`)
  - `CREDITO_3` (`TARJETA`, `0` bp, `0` ctvs, `cuotas = 3`, `orden = 50`)
  - `CREDITO_6` (`TARJETA`, `0` bp, `0` ctvs, `cuotas = 6`, `orden = 60`)
  - `CUENTA_CORRIENTE` (`CUENTA_CORRIENTE`, `0` bp, `0` ctvs, `requiere_cliente = 1`, `orden = 70`)

## 3. Contrato Monetario (`src/domain/money.rs` y `src/db/ventas_repo.rs`)

- Nueva función `calcular_ajuste_medio_pago(base: Centavos, recargo_bp: BasisPoints, costo_fijo: Centavos) -> Result<Centavos, MoneyError>`:
  - Valida `base.0 >= 0`, `recargo_bp.0` en `-10_000..=30_000` y `costo_fijo.0 >= 0`.
  - Calcula `porcentual = (Decimal::from(base.0) * Decimal::from(recargo_bp.0) / Decimal::from(10_000_i64)).round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)`.
  - Retorna `Centavos(porcentual + costo_fijo.0)` con `checked_add`.
- En `ventas_repo::registrar_venta`:
  - Cuando `PagoVentaInput.medio_pago_id` es `Some(id)`: carga el registro de `medios_pago`, exige `activo == 1` (`422` si inactivo o inexistente), verifica compatibilidad con `pago.medio` (o toma `tipo_base`), exige `cliente_id` si `requiere_cliente == 1`, exige `cuenta_destino_id` si `requiere_cuenta_transferencia == 1`, y usa `cuotas` del medio si no se sobreescribe.
  - Calcula `recargo_centavos = calcular_ajuste_medio_pago(base, recargo_bp, costo_fijo)` y `monto_final_pago = base + recargo_centavos` (exigiendo `monto_final_pago > 0`).
  - Suma `subtotal_neto_centavos` (neto de ítems tras descuentos de ítem/venta), `recargo_total_centavos = sum(recargo_centavos)` y `total_centavos = subtotal_neto_centavos + recargo_total_centavos`.
  - Persiste `medio_pago_id`, `recargo_bp`, `costo_fijo_centavos`, `recargo_centavos` y `monto_centavos = monto_final_pago` en `venta_pagos`, e incluye el desglose en `VentaConfirmada` y en el JSON/HTML del `comprobantes`.
  - Cuando `medio_pago_id` es `None`: conserva exactamente el flujo actual (`tarjetas_tasas` para `TARJETA`, `0` recargo para el resto) y asigna `subtotal_neto_centavos`, `recargo_total_centavos` y `recargo_centavos` de manera consistente.

## 4. API y UI Admin (`/admin/medios-pago`) — Modern Web Guidance

- **Rutas HTTP (`src/web/medios_pago_routes.rs`):**
  - `GET /admin/medios-pago`: HTML Blueprint Técnico (solo `ADMIN`) o JSON si `Accept: application/json` (`ADMIN` y `CAJA` pueden consultar `GET /api/medios-pago` o `GET /admin/medios-pago` con `Accept: application/json`? Mantenemos `GET /admin/medios-pago` para `ADMIN` y agregamos `GET /caja/medios-pago` JSON para terminales `CAJA`/`ADMIN` activas).
  - `POST /admin/medios-pago`: alta de nuevo medio (`ADMIN`), responde fragmento HTMX `<tr>` o lista + `HX-Trigger: erp:close-dialog` + `aria-live`, o JSON `201`.
  - `POST /admin/medios-pago/{id}`: actualización inline de `nombre`, `recargo_bp` (o `recargo_porcentaje` humano `%`), `costo_fijo_centavos` (o `costo_fijo_pesos` humano `$`), `cuotas`, flags y `activo` (`ADMIN`), devolviendo fila `<tr>` actualizada + alerta OOB `aria-live` o JSON `200`.
- **Principios Modern Web Guidance aplicados:**
  - Tabla semántica (`<caption>`, `<th scope="col|row">`, clase `tabular-nums` en `%` y `$`).
  - Inputs en unidades humanas: porcentaje `%` (ej. `15,00` o `-5,00`) y pesos `$` (ej. `250,00`), convertidos en backend con `parsear_decimal_a_centavos` / `parsear_porcentaje_a_bp` sin `parseFloat(` en JS.
  - `<dialog>` nativo para alta rápida sin `role="dialog"`/`aria-modal` redundantes y `<label for>` explícitos.
  - Aviso legal visible en rojo/ámbar accesible (`role="note"`) cuando un medio `TARJETA` de `1` cuota posee `recargo_bp != 0`.

## 5. Impacto en `source_of_truth.md`

- Ninguna divergencia: `source_of_truth.md §3.2` y `POS_OPERATIVO_V3.md §2 D3` ya contemplan `medios_pago`, `recargo_bp`, `costo_fijo_centavos`, `subtotal_neto_centavos` y `recargo_total_centavos`. No requiere edición de `source_of_truth.md`.
