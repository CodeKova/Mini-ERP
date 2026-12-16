# Diseño Técnico: `cuentas-corrientes-y-devoluciones`

## 1. Contexto y Decisiones Congeladas (`1A–5A`)

Este incremento implementa el circuito completo de Cuentas Corrientes (`Boleta de Cuenta Corriente`, `Ledger` inmutable `COBRO`/`REVERSION`, anulación automática de `CANCELACION_CC`) y el circuito de `Devolución` con efecto financiero explícito (`EFECTIVO_CAJA`, `REDUCCION_CC`, `CAMBIO`) sobre el monolito **Rust + Axum + MiniJinja + HTMX + SQLite (`rusqlite`)**, respetando `INV-DB-01/02/03`, `INV-MONEY-01/02`, `INV-PERF-01` e `INV-SEC-01`.

Decisiones cerradas en `/spec-interview`:
1. **Medios de cobro en CC e impacto en Caja (`1A`):** `cc_movimientos` admite `EFECTIVO`, `TRANSFERENCIA` y `TARJETA` mediante la columna `medio`. Solo `medio = 'EFECTIVO'` exige un `Turno de Caja` abierto y se computa en `sumar_componentes_turno` de `src/db/caja_repo.rs`.
2. **`REVERSION` sobre cobros de turnos cerrados (`2A`):** Nunca se muta un `Turno de Caja` cerrado (`estado = 'CERRADO'`). Al emitir un `Asiento Compensatorio` (`REVERSION`), el `ADMIN` o supervisor elige explícitamente `impactar_caja`: si `true` (solo válido cuando el cobro original fue `EFECTIVO`), exige un turno abierto actual y descuenta efectivo en ese turno; si `false`, registra corrección contable sin movimiento de caja (`turno_id = NULL`).
3. **Límite de crédito y pagos combinados con `CUENTA_CORRIENTE` (`3A`):** `clientes.limite_credito_centavos = 0` significa sin límite; si es `> 0` y `(saldo_abierto_cliente + monto_cc_nuevo) > limite_credito_centavos`, exige autorización con PIN de supervisor. Se permiten pagos combinados (ej. `EFECTIVO` + `CUENTA_CORRIENTE`), creando `cc_boletas` únicamente por la porción fiada y emitiendo `VENTA_CC_BOLETA`.
4. **Mecánica de `CAMBIO` y devoluciones sin `venta_id` (`4A`):** `CAMBIO` se ejecuta en una única transacción atómica: reingresa los ítems devueltos (`devolucion_items`), crea la nueva venta vinculada (`venta_cambio_id`) descontando los productos nuevos y cobra (o reintegra en efectivo) únicamente la diferencia neta. Cuando `venta_id` es `None`, la `Devolución` exige rol `ADMIN` o PIN de supervisor y detalle obligatorio en `devolucion_items`.
5. **Defensas estrictas de integridad (`5A`):**
   - Tope acumulado por producto en devoluciones vinculadas a `venta_id` `<= cantidad_mili` vendida en `venta_items`.
   - `REDUCCION_CC <= saldo_pendiente_centavos` (prohibido sobregiro; si llega a `0`, cancela `cc_boletas` y emite `CANCELACION_CC`).
   - Índice único parcial sobre `referencia_movimiento_id` en `cc_movimientos` para impedir doble `REVERSION`, más triggers `BEFORE UPDATE/DELETE` que blindan el `Ledger`.

## 2. Migración SQLite (`migrations/0005_cuentas_corrientes_y_devoluciones.sql`)

Se registra `("0005_cuentas_corrientes_y_devoluciones", include_str!("../../migrations/0005_cuentas_corrientes_y_devoluciones.sql"))` en `src/db/migrations.rs`:

- `ALTER TABLE cc_movimientos` agregando:
  - `medio TEXT NOT NULL DEFAULT 'EFECTIVO' CHECK (medio IN ('EFECTIVO', 'TRANSFERENCIA', 'TARJETA'))`
  - `cuenta_destino_id INTEGER REFERENCES cuentas_transferencia(id)`
  - `estado_transferencia TEXT CHECK (estado_transferencia IN ('VERIFICADA', 'PENDIENTE'))`
  - `referencia_corta TEXT`
  - `motivo TEXT`
  - `payload_hash TEXT NOT NULL DEFAULT ''`
- `ALTER TABLE devoluciones` agregando:
  - `payload_hash TEXT NOT NULL DEFAULT ''`
  - `boleta_id INTEGER REFERENCES cc_boletas(id)`
  - `venta_cambio_id INTEGER REFERENCES ventas(id)`
- Nueva tabla `devolucion_items`:
  - `id INTEGER PRIMARY KEY AUTOINCREMENT`
  - `devolucion_id INTEGER NOT NULL REFERENCES devoluciones(id) ON DELETE CASCADE`
  - `producto_id INTEGER NOT NULL REFERENCES productos(id)`
  - `cantidad_mili INTEGER NOT NULL`
  - `precio_unitario_centavos INTEGER NOT NULL`
  - `subtotal_centavos INTEGER NOT NULL`
- Índices:
  - `idx_cc_boletas_cliente_estado ON cc_boletas(cliente_id, estado)`
  - `UNIQUE INDEX idx_cc_boletas_venta_unique ON cc_boletas(venta_id)`
  - `idx_cc_movimientos_boleta_id ON cc_movimientos(boleta_id)`
  - `UNIQUE INDEX idx_cc_movimientos_reversion_unica ON cc_movimientos(referencia_movimiento_id) WHERE tipo = 'REVERSION' AND referencia_movimiento_id IS NOT NULL`
  - `idx_devoluciones_venta_id ON devoluciones(venta_id)`
  - `idx_devolucion_items_devolucion_id ON devolucion_items(devolucion_id)`
  - `idx_comprobantes_tipo_ref ON comprobantes(tipo, referencia_id)`
- Triggers de integridad:
  - `trg_cc_movimientos_no_update`: `BEFORE UPDATE ON cc_movimientos` → `RAISE(ABORT, 'cc_movimientos es inmutable')`
  - `trg_cc_movimientos_no_delete`: `BEFORE DELETE ON cc_movimientos` → `RAISE(ABORT, 'cc_movimientos es inmutable')`
  - `trg_cc_movimientos_validar_insert`: valida `monto_centavos > 0`, `idempotency_key` no vacío, `medio IN ('EFECTIVO', 'TRANSFERENCIA', 'TARJETA')`, y cuando `tipo = 'REVERSION'` exige `referencia_movimiento_id IS NOT NULL`, `autorizado_por_id IS NOT NULL` y `motivo` no vacío.
  - `trg_cc_boletas_no_negativo`: `BEFORE UPDATE ON cc_boletas` → `WHEN NEW.saldo_pendiente_centavos < 0 THEN RAISE(ABORT, 'saldo_pendiente_centavos no puede ser negativo')`.
  - `trg_devolucion_items_validar_insert`: valida `cantidad_mili > 0`, `precio_unitario_centavos >= 0`, `subtotal_centavos >= 0`.

## 3. Arquitectura de Módulos y Contratos

### 3.1 Autorización Supervisor y Caja
- **`src/auth/supervisor.rs`:**
  - Introducir `SupervisorAuthError` (`CredencialesInvalidas`, `Db(DbError)`) y función `verificar_pin_supervisor_conn_base(conn, username, pin) -> Result<i64, SupervisorAuthError>`. Mantener `verificar_pin_supervisor_conn` como adaptador para `VentaError`.
- **`src/db/caja_repo.rs`:**
  - En `sumar_componentes_turno`, actualizar la consulta de `cobros_cc_efectivo_centavos` a:
    `WHERE turno_id = ?1 AND medio = 'EFECTIVO'` para que cobros/reversiones por transferencia o tarjeta nunca alteren el efectivo teórico del turno.

### 3.2 Ventas y Pedidos con `CUENTA_CORRIENTE`
- **`src/domain/ventas.rs` y `src/domain/pedidos.rs`:**
  - Agregar `cliente_id: Option<i64>` a `NuevaVentaInput` y `CobrarPedidoInput` (incluido en `calcular_payload_hash` y `calcular_payload_hash_cobro_pedido`).
  - Agregar `boleta_cc_id: Option<i64>` a `VentaConfirmada`.
  - Reemplazar `CuentaCorrienteNoSoportada` por errores explícitos: `ClienteRequeridoParaCuentaCorriente`, `ClienteInvalido(i64)`, `LimiteCreditoExcedido { disponible_centavos: i64, solicitado_centavos: i64 }`.
- **`src/db/ventas_repo.rs` y `src/db/pedidos_repo.rs`:**
  - Cuando existe al menos un pago `MedioPago::CuentaCorriente`:
    1. Exigir `cliente_id: Some(cid)` y verificar en `clientes` que `activo = 1`.
    2. Sumar la porción `CUENTA_CORRIENTE` (`monto_cc_centavos`).
    3. Calcular deuda abierta actual: `SELECT COALESCE(SUM(saldo_pendiente_centavos), 0) FROM cc_boletas WHERE cliente_id = ?1 AND estado = 'ABIERTA'`.
    4. Si `limite_credito_centavos > 0` y `deuda_abierta + monto_cc_centavos > limite_credito_centavos`, exigir `supervisor_auth` válido (o retornar `AutorizacionSupervisorRequerida` / `PinSupervisorInvalido`).
    5. Insertar `ventas.cliente_id = Some(cid)`, crear `cc_boletas` con `monto_original_centavos = monto_cc_centavos`, `saldo_pendiente_centavos = monto_cc_centavos`, `estado = 'ABIERTA'`.
    6. Emitir comprobante `VENTA_CC_BOLETA` (`referencia_id = boleta_id`, `snapshot_comercio_json`, `leyenda`). Si la venta no tiene pagos CC, mantener `VENTA_CAJA` (`referencia_id = venta_id`).

### 3.3 Cuentas Corrientes y `Ledger` Inmutable (`src/domain/cc.rs`, `src/db/cc_repo.rs`)
- **Clientes:** `crear_cliente` (`nombre` no vacío, `documento` único si se provee, `limite_credito_centavos >= 0`), `listar_clientes` (con deuda abierta agregada), `obtener_estado_cuenta_cliente` (boletas abiertas/canceladas y movimientos).
- **Cobro (`registrar_cobro_cc`):**
  1. Valida `idempotency_key` no vacío y `monto_centavos > 0`. Busca idempotencia en `cc_movimientos` por `idempotency_key` + `payload_hash` (`reused = true` vs `IdempotencyConflict`).
  2. Verifica `cc_boletas` en estado `ABIERTA` y `monto_centavos <= saldo_pendiente_centavos`.
  3. Valida `medio`:
     - `EFECTIVO`: exige `Turno de Caja` `ABIERTO` del operador (`turno_id = Some(id)`).
     - `TRANSFERENCIA`: valida `cuenta_destino_id` activa en `cuentas_transferencia` (`turno_id = None`).
     - `TARJETA`: valida `nombre_tarjeta` (`turno_id = None`).
  4. Inserta `cc_movimientos` (`tipo = 'COBRO'`), decrementa `cc_boletas.saldo_pendiente_centavos`. Si llega a `0`, actualiza `estado = 'CANCELADA'` y emite comprobante `CANCELACION_CC` (`referencia_id = boleta_id`).
- **Reversión (`revertir_cobro_cc`):**
  1. Valida `idempotency_key` no vacío y `motivo` no vacío. Verifica idempotencia por `idempotency_key` + `payload_hash`.
  2. Autorización: si `actor_role == Role::Admin`, `autorizado_por_id = actor_user_id`; si es `Role::Caja`, exige `supervisor_auth` válido.
  3. Verifica que el movimiento referenciado exista, sea `tipo = 'COBRO'` y no tenga ya una `REVERSION` previa (`idx_cc_movimientos_reversion_unica`).
  4. Efecto en Caja (`impactar_caja: bool`):
     - Si `impactar_caja == true`: exige que el cobro original haya sido `EFECTIVO` y que exista un `Turno de Caja` `ABIERTO` actual del operador (nunca el turno cerrado original); vincula `turno_id = Some(turno_abierto_id)`.
     - Si `impactar_caja == false`: registra `turno_id = None` (corrección contable sin movimiento de efectivo).
  5. Inserta `cc_movimientos` (`tipo = 'REVERSION'`, `referencia_movimiento_id = cobro_id`), suma `monto_centavos` a `cc_boletas.saldo_pendiente_centavos`, fuerza `estado = 'ABIERTA'` y actualiza `comprobantes` a `estado = 'ANULADO'` para `tipo = 'CANCELACION_CC' AND referencia_id = boleta_id AND estado = 'EMITIDO'`.

### 3.4 Devoluciones (`src/domain/devoluciones.rs`, `src/db/devoluciones_repo.rs`)
- **`registrar_devolucion(db, usuario_id, actor_role, input)`:**
  1. Valida `idempotency_key` no vacío, `motivo` no vacío e `items` no vacío (`cantidad_mili > 0`, `permite_fraccion` respetado). Busca idempotencia en `devoluciones` por `idempotency_key` + `payload_hash`.
  2. **Origen:**
     - Con `venta_id = Some(vid)`: verifica que la venta exista y que para cada producto `(devuelto_acumulado_previo + nuevo) <= vendido_en_venta_items`. El monto total de la devolución se calcula exactamente con `calcular_importe_neto` (centavos `i64`) sobre `precio_unitario_centavos` de `venta_items` (con su `descuento_bp`).
     - Sin `venta_id` (`None`): exige `actor_role == Role::Admin` o `supervisor_auth` válido (`autorizado_por_id = Some(admin_id)`), y toma `precio_venta_centavos` actual del catálogo (o `precio_unitario_centavos` validado `>= 0`).
  3. **Reingreso de stock:** incrementa `productos.stock_mili += item.cantidad_mili` e inserta `stock_movimientos` (`motivo = 'DEVOLUCION'`, `referencia_tipo = 'DEVOLUCION'`).
  4. **Destino monetario (`DestinoMonetario`):**
     - `EFECTIVO_CAJA`: exige `Turno de Caja` `ABIERTO` del operador (`turno_id = Some(tid)`).
     - `REDUCCION_CC`: exige `boleta_id = Some(bid)` en estado `ABIERTA` y `monto_devolucion <= saldo_pendiente_centavos`. Decrementa `saldo_pendiente_centavos`; si llega a `0`, pasa a `CANCELADA` y emite `CANCELACION_CC`.
     - `CAMBIO`: exige `cambio_venta: Some(CambioVentaInput)` con `items_nuevos` no vacío y `pagos_diferencia` (si `total_nuevo > monto_devuelto`, los pagos deben sumar exactamente `total_nuevo - monto_devuelto`; si `total_nuevo < monto_devuelto`, exige turno abierto para reintegrar diferencia en efectivo; si `total_nuevo == monto_devuelto`, `pagos_diferencia` vacío). Ejecuta `ejecutar_venta_en_conn` dentro del mismo `SAVEPOINT` creando `venta_cambio_id = Some(nueva_venta_id)`.
  5. Inserta `devoluciones`, `devolucion_items` y comprobante `DEVOLUCION` (`referencia_id = devolucion_id`, `snapshot_comercio_json`, `LEYENDA_DOCUMENTO_INTERNO`).

### 3.5 Capa Web/HTMX (`src/web/cc_routes.rs`, `src/web/devoluciones_routes.rs`)
- Rutas protegidas con `RequireCaja` (permite `CAJA` y `ADMIN`):
  - `GET /caja/clientes` y `POST /caja/clientes`
  - `GET /caja/cuentas-corrientes` y `GET /caja/cuentas-corrientes/clientes/{id}`
  - `POST /caja/cuentas-corrientes/cobros`
  - `POST /caja/cuentas-corrientes/movimientos/{id}/revertir`
  - `GET /caja/devoluciones` y `POST /caja/devoluciones`
- Mapeo HTTP uniforme: `409 Conflict` (`IdempotencyConflict`, `BoletaCancelada`, `DobleReversion`), `403 Forbidden` (`AutorizacionSupervisorRequerida`, `PinSupervisorInvalido`), `404 Not Found` (`ClienteNoEncontrado`, `BoletaNoEncontrada`, `MovimientoNoEncontrado`, `VentaNoEncontrada`), `422 Unprocessable Entity` (validaciones de monto, límite, cantidad excedida, turno faltante), `503 Service Unavailable` (`WriterBusyTimeout`).

## 4. Pirámide de Pruebas y Example Mapping

- **Pirámide (`<= 10 %` UI E2E):**
  - Unitarios (`src/domain/cc.rs`, `src/domain/devoluciones.rs`, `src/domain/ventas.rs`): `payload_hash`, cálculo de monto de devolución y diferencia de `CAMBIO` sin `f32`/`f64`.
  - Integración (`tests/cuentas_corrientes_devoluciones_integration.rs`): disco real `TempDir`, triggers de inmutabilidad en SQLite, concurrencia en `DbWriter`, rutas Axum *in-process*.
  - BDD (`cucumber-rs`): 16 escenarios nuevos (`cuentas-corrientes.feature` + `devoluciones.feature`) y delta quirúrgico en `ventas-y-pagos.feature`.
- **Example Mapping:**
  - *Regla:* Venta combinada `20000` (`5000` efectivo + `15000` CC) → `cc_boletas.monto_original_centavos = 15000`, `VENTA_CC_BOLETA`.
  - *Regla:* Cobro `15000` en transferencia → `cc_boletas.estado = 'CANCELADA'`, `CANCELACION_CC` emitido, arqueo efectivo sin cambios.
  - *Borde:* `REVERSION` sobre ese cobro → `cc_boletas.estado = 'ABIERTA'`, `saldo = 15000`, `CANCELACION_CC` pasa a `ANULADO`, segunda `REVERSION` aborta.
  - *Borde:* Devolución de `2000` mili-unidades sobre venta de `1000` mili-unidades → rechazada (`422`).
