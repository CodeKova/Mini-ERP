# Tareas de Implementación: `caja-turnos-y-ventas`

## Tasks

- [x] 1. **Migración SQLite v2 (`migrations/0002_caja_turnos_y_ventas.sql`, `src/db/migrations.rs`)**
  - Extender `src/db/migrations.rs` para aplicar migraciones ordenadas (`0001_init`, `0002_caja_turnos_y_ventas`) de forma idempotente.
  - Agregar índice único parcial `idx_caja_turnos_usuario_abierto` (`WHERE estado = 'ABIERTO'`), columnas `descuento_total_bp`, `autorizado_por_id` y `payload_hash` en `ventas`, topes de descuento en `config_comercio` (`0`/`500`/`10000` `Basis Points`) con fila semilla `id = 1`, y validación de `monto_centavos > 0` / `motivo` no vacío en `caja_movimientos`.
  - Verify: `cargo test --lib db::migrations`

- [x] 2. **Extensión de aritmética monetaria (`src/domain/money.rs`)**
  - Implementar `calcular_descuento_bp`, `aplicar_descuento_bp` y operaciones seguras `sumar_centavos` / `restar_centavos` con `rust_decimal` (`RoundingStrategy::MidpointAwayFromZero`) y `checked_add`/`checked_sub`, sin `f32`/`f64`.
  - Agregar tests unitarios de descuentos, recargos en cuotas y desbordamiento.
  - Verify: `cargo test --lib domain::money`

- [x] 3. **Dominio y persistencia de Turnos de Caja y Arqueo Ciego (`src/domain/caja.rs`, `src/db/caja_repo.rs`)**
  - Implementar apertura de `Turno de Caja` único por usuario, registro de `caja_movimientos` (`INGRESO`/`RETIRO` con motivo obligatorio y monto positivo) y cierre inmutable por `Arqueo Ciego`.
  - Calcular `saldo_teorico_centavos` y `diferencia_centavos` en transacción `BEGIN IMMEDIATE`, exponiendo DTO restringido para `CAJA` y detalle completo solo para `ADMIN`.
  - Verify: `cargo test --lib caja`

- [x] 4. **Dominio y persistencia de Ventas, Pagos Combinados, Transferencias y Stock (`src/domain/ventas.rs`, `src/db/ventas_repo.rs`)**
  - Implementar registro atómico de ventas con `idempotency_key` + `payload_hash` (idempotencia `200 OK` vs. conflicto `409`), pagos combinados 1:N (`EFECTIVO`, `TARJETA` consultando `tarjetas_tasas` con `1` cuota = `0 bp`, `TRANSFERENCIA` con cuenta activa y verificación posterior `PENDIENTE -> VERIFICADA`), rechazo explícito de `CUENTA_CORRIENTE`.
  - Implementar descuento de stock en `Mili-unidad` permitiendo negativo alertado, validación de `permite_fraccion`, actualización de `productos.ultima_venta_ts`, inserción en `stock_movimientos` y emisión de `comprobantes` (`VENTA_CAJA` con `snapshot_comercio_json` y leyenda de `Documento Interno`).
  - Verify: `cargo test --lib ventas`

- [x] 5. **Autorización de descuentos con tope por rol y PIN de supervisor (`src/auth/`, `src/db/ventas_repo.rs`)**
  - Validar tope de descuento contra `config_comercio` según el rol del operador en backend.
  - Exigir `supervisor_username + PIN` (`Argon2id`) cuando se supere el tope y auditar el resultado en `ventas.autorizado_por_id`.
  - Verify: `cargo test --lib ventas`

- [x] 6. **Rutas Axum y plantillas MiniJinja/HTMX (`src/web/caja_routes.rs`, `src/web/routes.rs`, `templates/caja/`)**
  - Exponer endpoints `/caja/panel`, `/caja/turno`, `/caja/turnos/abrir`, `/caja/turnos/movimientos`, `/caja/turnos/cerrar`, `/caja/ventas`, `/caja/transferencias/{id}/verificar` (`RequireCaja`) y `/admin/caja/turnos/{id}/arqueo` (`RequireAdmin`).
  - Renderizar vistas HTMX/MiniJinja para apertura/cierre ciego, movimientos, cobro combinado y conciliación de transferencias, mapeando `WriterBusyTimeout` a `503`.
  - Verify: `cargo test --lib web::`

- [x] 7. **Escenarios BDD `cucumber-rs` sobre disco real (`tests/steps/caja_steps.rs`, `tests/steps/ventas_steps.rs`)**
  - Cubiertos durante `spec-apply` en `tests/caja_ventas_integration.rs` (Opción A, sin tocar `tests/steps/**` bloqueado por `.apply-lock.json`; step definitions diferidos a `spec-verify`).
  - Verify: `cargo test --test caja_ventas_integration`

- [x] 8. **Verificación integral de calidad y linter Rust**
  - Confirmar compilación limpia sin warnings ni regresiones en toda la suite unitaria y BDD.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02`: Toda escritura de turnos, movimientos, ventas, transferencias y stock corre serializada en `DbWriter` (`BEGIN IMMEDIATE`, `WAL`, `synchronous = FULL`), separada de `DbReader` (`query_only = ON`).
- `INV-DB-03`: Reintentar una venta con igual `idempotency_key` e igual payload devuelve la venta original sin duplicar filas ni descontar stock; reutilizar `idempotency_key` con payload distinto falla con conflicto.
- `INV-MONEY-01` / `INV-MONEY-02`: Cero `f32`/`f64`; montos en centavos `i64`, tasas en `Basis Points`, cantidades en `Mili-unidad`, redondeo Half-Up (`MidpointAwayFromZero`).
- `INV-PERF-01`: `productos.ultima_venta_ts` se actualiza atómicamente dentro de la transacción de venta.
- `INV-SEC-01`: Máximo 1 `Turno de Caja` `ABIERTO` por usuario; `Arqueo Ciego` oculta `saldo_teorico_centavos` y `diferencia_centavos` a `CAJA`; topes de descuento y `PIN` de supervisor (`Argon2id`) se validan exclusivamente en backend.
- Continuidad de mostrador: stock negativo permitido con alerta; productos con `permite_fraccion = 0` rechazan `Mili-unidad` no múltiplos de `1000`; `CUENTA_CORRIENTE` rechazado en este incremento.
- `cargo clippy --all-targets -- -D warnings` y `cargo test` pasan sin errores ni tests ignorados.
