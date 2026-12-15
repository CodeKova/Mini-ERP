# Diseño Técnico: `caja-turnos-y-ventas`

## 1. Contexto y Decisiones Congeladas (`1A–5A`)

Este incremento implementa el ciclo operativo de `Turno de Caja` y ventas en mostrador sobre el monolito **Rust + Axum + MiniJinja + HTMX + SQLite (`rusqlite`)**, respetando los invariantes `INV-DB-01/02/03`, `INV-MONEY-01/02`, `INV-PERF-01` e `INV-SEC-01`.

Decisiones cerradas en `/spec-interview`:
1. **Unicidad y visibilidad de turno (`1A`):** Máximo **1 `Turno de Caja` `ABIERTO` por usuario** (soporta múltiples terminales en LAN). Cierra el titular o `ADMIN`. Al cerrar mediante `Arqueo Ciego`, el operador `CAJA` solo recibe confirmación de cierre; `saldo_teorico_centavos` y `diferencia_centavos` quedan visibles exclusivamente para `ADMIN`. El saldo teórico contempla `INGRESO` y `RETIRO`.
2. **Descuentos y autorización (`2A`):** Topes de descuento configurables en `config_comercio` (defaults: `VENDEDOR = 0 bp`, `CAJA = 500 bp`, `ADMIN = 10000 bp`), más `descuento_total_bp`, `autorizado_por_id` y `payload_hash` en `ventas`. Superar el tope exige `supervisor_username + PIN` verificado con `Argon2id` en backend.
3. **Medios de pago y fronteras (`3A`):** `TARJETA` consulta `tarjetas_tasas` (`1` cuota = `0 bp`; `NULL` = cuotas no ofrecidas) y suma el recargo en `Basis Points` tanto al tramo en `venta_pagos` como a `ventas.total_centavos` (`SUM(venta_pagos) == total_centavos`). `CUENTA_CORRIENTE` se rechaza explícitamente en este incremento hasta implementar `cuentas-corrientes-y-devoluciones`.
4. **Comprobantes y transferencias (`4A`):** Cada venta emite atómicamente una fila en `comprobantes` (`VENTA_CAJA`, `snapshot_comercio_json` desde `config_comercio` semilla `id = 1`, leyenda `DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA`). Se incluye acción auditada (`CAJA`/`ADMIN`) para conciliar transferencias de `PENDIENTE` a `VERIFICADA` sin mutar montos.
5. **Idempotencia, stock negativo y fraccionamiento (`5A`):** Reintento con mismo `idempotency_key` y mismo `payload_hash` devuelve idempotentemente la venta original (`200 OK`); con `payload_hash` distinto devuelve `409 Conflict`. Se permite stock negativo alertado (`stock_mili < 0` o `stock_minimo_mili > 0 && stock_mili <= stock_minimo_mili`). Si `permite_fraccion = 0`, toda cantidad en `Mili-unidad` no múltiplo de `1000` se rechaza.

## 2. Migración SQLite (`0002_caja_turnos_y_ventas.sql`)

Se extiende [src/db/migrations.rs](file:///c:/Users/codek/Documents/Dev/Mini-ERP/src/db/migrations.rs) para ejecutar migraciones ordenadas (`0001_init`, `0002_caja_turnos_y_ventas`) de forma idempotente dentro de `DbWriter`:

- `CREATE UNIQUE INDEX IF NOT EXISTS idx_caja_turnos_usuario_abierto ON caja_turnos(usuario_id) WHERE estado = 'ABIERTO';`
- `ALTER TABLE config_comercio` agregando:
  - `tope_descuento_vendedor_bp INTEGER NOT NULL DEFAULT 0`
  - `tope_descuento_caja_bp INTEGER NOT NULL DEFAULT 500`
  - `tope_descuento_admin_bp INTEGER NOT NULL DEFAULT 10000`
- `INSERT OR IGNORE INTO config_comercio (id, razon_social, nombre_fantasia, leyenda_comprobante, actualizado_ts) VALUES (1, 'Comercio Local', 'ERP Mini', 'DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA', strftime('%s','now'));`
- `ALTER TABLE ventas` agregando:
  - `descuento_total_bp INTEGER NOT NULL DEFAULT 0`
  - `autorizado_por_id INTEGER REFERENCES usuarios(id)`
  - `payload_hash TEXT NOT NULL DEFAULT ''`
- Vista/índice o trigger/recreación de `caja_movimientos`: como SQLite no permite `ALTER TABLE ADD CONSTRAINT CHECK` sobre tabla existente sin recrearla, la validación `monto_centavos > 0` y `length(trim(motivo)) > 0` se refuerza con `CHECK` en una recreación segura vacía o triggers `BEFORE INSERT ON caja_movimientos` (`RAISE(ABORT, ...)`), evitando pérdida de datos si hubiera filas previas.

## 3. Arquitectura de Módulos y Contratos

### 3.1 Dominio (`src/domain/`)
- **`src/domain/money.rs` (extensión):**
  - `calcular_descuento_bp(base: Centavos, descuento: BasisPoints) -> Result<Centavos, MoneyError>` (valida `0 <= descuento <= 10_000`, redondeo `MidpointAwayFromZero`).
  - `aplicar_descuento_bp(base: Centavos, descuento: BasisPoints) -> Result<Centavos, MoneyError>`.
  - `sumar_centavos` / `restar_centavos` con `checked_add` / `checked_sub` retornando `MoneyError::Overflow`.
- **`src/domain/caja.rs`:**
  - Estados `EstadoTurno` (`Abierto`, `Cerrado`), `TipoMovimientoCaja` (`Ingreso`, `Retiro`), `CajaError`.
  - Cálculo puro del saldo teórico al cierre:
    $$\text{saldo\_teorico} = \text{fondo\_inicial} + \sum \text{INGRESO} + \sum \text{ventas\_efectivo} + \sum \text{cobros\_cc\_efectivo} - \sum \text{devoluciones\_efectivo} - \sum \text{RETIRO}$$
  - `diferencia_centavos = conteo_fisico_centavos - saldo_teorico_centavos`.
  - DTO diferenciado: `CierreCajaOperador` (sin `saldo_teorico_centavos` ni `diferencia_centavos`) vs. `DetalleArqueoAdmin` (solo accesible para `RequireAdmin`).
- **`src/domain/ventas.rs`:**
  - Structs de entrada/salida (`NuevaVentaInput`, `ItemVentaInput`, `PagoVentaInput`, `MedioPago`, `EstadoTransferencia`, `AlertaStock`, `VentaConfirmada`).
  - `calcular_payload_hash(input)`: serialización canónica + SHA-256 hex para detectar mutación de payload ante reintentos de `idempotency_key`.
  - Regla de alerta de stock: `stock_resultante < 0` (`STOCK_NEGATIVO`) o (`stock_minimo > 0 && stock_resultante <= stock_minimo`, `STOCK_BAJO`).

### 3.2 Repositorios SQLite (`src/db/`)
- **`src/db/caja_repo.rs`:**
  - `abrir_turno(db, usuario_id, fondo_inicial)`: transacción `BEGIN IMMEDIATE`; falla con conflicto si ya existe turno `ABIERTO` para `usuario_id`.
  - `registrar_movimiento(db, turno_id, usuario_id, tipo, monto, motivo)`: valida turno `ABIERTO`, `monto > 0`, `motivo` no vacío tras `trim()`.
  - `cerrar_turno_ciego(db, turno_id, actor_user_id, actor_role, conteo_fisico)`: valida titularidad o `Role::Admin`, estado `ABIERTO`, calcula `saldo_teorico` y `diferencia`, sella `estado = 'CERRADO'` y `cerrado_ts` del servidor.
  - `obtener_arqueo_admin(db, turno_id)`: lectura en `DbReader`.
- **`src/db/ventas_repo.rs`:**
  - `registrar_venta(db, actor, input)`: todo en una única transacción `BEGIN IMMEDIATE`:
    1. Verificar `idempotency_key` en `ventas`: si existe y `payload_hash` coincide, retornar `VentaConfirmada` existente (`reused = true`); si `payload_hash` difiere, retornar `VentaError::IdempotencyConflict`.
    2. Verificar `caja_turnos` `ABIERTO` del usuario.
    3. Validar productos activos, `permite_fraccion` (`cantidad_mili > 0`, y si `permite_fraccion == 0`, `cantidad_mili % 1000 == 0`).
    4. Calcular subtotales por ítem, descuento por ítem, descuento total y verificar tope del rol contra `config_comercio`; si supera el tope, exigir `supervisor_username + pin` validado contra `usuarios.pin_supervisor_hash` (`Argon2id`) y registrar `autorizado_por_id`.
    5. Validar medios de pago (`CUENTA_CORRIENTE` rechazado en este incremento):
       - `TARJETA`: consultar `tarjetas_tasas(nombre_tarjeta, cuotas)`; si `cuotas == 1` y no hay fila o es `0`, tasa `0 bp`; si `tasa_bp IS NULL`, rechazar cuotas no ofrecidas; sumar recargo al tramo y a `total_centavos`.
       - `TRANSFERENCIA`: validar `cuenta_destino_id` existente y activa, estado inicial `VERIFICADA` o `PENDIENTE`.
       - Verificar `SUM(venta_pagos.monto_centavos) == total_centavos`.
    6. Insertar `ventas`, `venta_items` (con `costo_unitario_snapshot_centavos`), `venta_pagos`, descontar `productos.stock_mili`, actualizar `productos.ultima_venta_ts` (`INV-PERF-01`), insertar `stock_movimientos` y generar `comprobantes` (`VENTA_CAJA` con `snapshot_comercio_json`).
  - `verificar_transferencia(db, pago_id, actor)`: actualiza `estado_transferencia` de `PENDIENTE` a `VERIFICADA` en `venta_pagos` sin mutar `monto_centavos` ni `venta_id`.

### 3.3 Capa Web (`src/web/caja_routes.rs` y `templates/caja/`)
- Rutas protegidas por `RequireCaja` (`ADMIN` o `CAJA`):
  - `GET /caja/panel`, `GET /caja/turno`, `POST /caja/turnos/abrir`, `POST /caja/turnos/movimientos`, `POST /caja/turnos/cerrar`.
  - `POST /caja/ventas`, `POST /caja/transferencias/{id}/verificar`.
- Rutas protegidas por `RequireAdmin` (`ADMIN`):
  - `GET /admin/caja/turnos/{id}/arqueo`.
- Mapeo HTTP: `200 OK` (venta/idempotencia repetida), `201 Created` (nueva operación), `400/422` (validación de dominio/fracción/monto), `403 Forbidden` (RBAC o PIN inválido), `409 Conflict` (turno duplicado/cerrado o `idempotency_key` con distinto payload), `503 Service Unavailable` (`WriterBusyTimeout`).

## 4. Pirámide de Pruebas y Example Mapping

- **Pirámide (`<= 10 %` E2E UI):**
  - Unitarios (`src/domain/money.rs`, `caja.rs`, `ventas.rs`): cálculos de descuentos, recargos en cuotas, saldo teórico, `payload_hash` y alertas.
  - Integración (`src/db/caja_repo.rs`, `ventas_repo.rs`): concurrencia sobre `Database::open` en `TempDir` real, rollback atómico y restricciones SQLite.
  - BDD (`cucumber-rs` sobre Axum *in-process* y `TempDir`): 18 escenarios cubriendo `caja-turnos.feature` y `ventas-y-pagos.feature`.
- **Example Mapping resumido:**
  - *Regla:* Un solo turno `ABIERTO` por usuario; cierre oculta saldo teórico a `CAJA`.
  - *Regla:* `idempotency_key` repetido con igual payload es idempotente; con payload distinto falla por conflicto.
  - *Borde:* `permite_fraccion = 0` con `1500` `Mili-unidad` rechazado; `stock_mili` negativo permitido con alerta; `1` cuota de tarjeta mantiene `0 bp`.
