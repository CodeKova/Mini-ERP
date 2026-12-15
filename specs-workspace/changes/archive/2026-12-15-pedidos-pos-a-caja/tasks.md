# Tareas de Implementación: `pedidos-pos-a-caja`

## Tasks

- [x] 1. **Migración SQLite v3 (`migrations/0003_pedidos_pos_a_caja.sql`, `src/db/migrations.rs`)**
  - Registrar la migración `0003_pedidos_pos_a_caja` de forma idempotente en `src/db/migrations.rs`.
  - Crear índice de cola `idx_pedidos_estado_creado ON pedidos(estado, creado_ts)`, índice único parcial `idx_ventas_pedido_id_unique ON ventas(pedido_id) WHERE pedido_id IS NOT NULL` y triggers de integridad (`cantidad_mili > 0`, `precio_unitario_centavos >= 0`, `descuento_bp BETWEEN 0 AND 10000`) en `pedido_items`.
  - Verify: `cargo test --lib db::migrations`

- [x] 2. **Dominio de `Pedido POS` y errores (`src/domain/pedidos.rs`, `src/domain/mod.rs`)**
  - Definir `LOCK_TTL_SECS = 600`, `HEARTBEAT_INTERVAL_SECS = 60`, `EstadoPedido`, `TipoEventoPedido`, DTOs de entrada/salida (`NuevoPedidoInput`, `ItemPedidoInput`, `PedidoResumen`, `PedidoItemDetalle`, `PedidoDetalle`, `CobrarPedidoInput`, `EventoPedidoSse`) y `PedidoError`.
  - Agregar tests unitarios de transiciones de estado y `payload_hash` incluyendo `pedido_id`.
  - Verify: `cargo test --lib domain::pedidos`

- [x] 3. **Repositorio de `Pedido POS`: alta, cola, toma atómica, *heartbeat*, liberación y cancelación (`src/db/pedidos_repo.rs`, `src/db/mod.rs`)**
  - Implementar `crear_pedido_con_ts` congelando `precio_unitario_centavos` sin descontar stock, validando `permite_fraccion` y `tope_descuento_vendedor_bp`.
  - Implementar `listar_pedidos_cola` y `obtener_pedido` sobre `DbReader`, y operaciones atómicas sobre `DbWriter` (`BEGIN IMMEDIATE`): `tomar_pedido_con_ts`, `heartbeat_pedido_con_ts`, `liberar_pedido_voluntario`, `liberar_y_retomar_con_ts` (`>= 600 s`) y `cancelar_pedido_con_ts` respetando roles y titularidad del bloqueo.
  - Verify: `cargo test --lib db::pedidos_repo`

- [x] 4. **Integración transaccional de cobro de `Pedido POS` con `ventas_repo` (`src/db/ventas_repo.rs`, `src/domain/ventas.rs`, `src/db/pedidos_repo.rs`)**
  - Implementar `cobrar_pedido_con_ts` en una única transacción `BEGIN IMMEDIATE`: verificación de `idempotency_key` + `payload_hash`, validación `EN_PROCESO` + `terminal_lock_id`, reutilización de lógica de pagos combinados, `PIN` supervisor `Argon2id`, stock negativo alertado, `ultima_venta_ts`, emisión de `Documento Interno`, vinculación `ventas.pedido_id` y transición atómica a `COBRADO`.
  - Garantizar que se use el `precio_unitario_centavos` congelado en `pedido_items` aunque cambie el precio en `productos`.
  - Verify: `cargo test --lib pedidos`

- [x] 5. **Canal SSE (`tokio-stream`), rutas HTTP `/pos/*` y `/caja/pedidos/*` (`Cargo.toml`, `src/web/pedidos_routes.rs`, `src/web/routes.rs`, `src/web/mod.rs`)**
  - Agregar `tokio-stream` (`features = ["sync"]`) y canal `tokio::sync::broadcast::Sender<EventoPedidoSse>` en `AppState`.
  - Exponer endpoints protegidos por `RequirePos` (`/pos/panel`, `/pos/pedidos`, `/pos/pedidos/{id}/cancelar`) y `RequireCaja` (`/caja/pedidos*`, `/caja/pedidos/{id}/tomar`, `/heartbeat`, `/liberar`, `/liberar-y-retomar`, `/cobrar`, `/cancelar` y SSE `/caja/pedidos/stream`), mapeando errores de concurrencia a `409 Conflict` y `WriterBusyTimeout` a `503`.
  - Verify: `cargo test --lib web::`

- [x] 6. **Plantillas MiniJinja e Isla JS Vanilla con *heartbeat* y `Page Visibility API` (`templates/pos/panel.html`, `templates/caja/panel.html`, `src/web/templates.rs`, `static/pedidos-pos.js`)**
  - Implementar panel de Mostrador POS y sección de cola de `Pedido POS` en Caja con botones de toma, liberación voluntaria, "Liberar y retomar" y cobro.
  - Servir `/static/pedidos-pos.js` con `terminal_lock_id` en `sessionStorage`, *heartbeat* cada `60 s` y `EventSource` gobernado por `Page Visibility API` (cierre en `document.hidden` y resincronización al volver visible).
  - Verify: `cargo test --lib web::`

- [x] 7. **Suite de integración y escenarios BDD sobre disco real (`tests/pedidos_pos_integration.rs` y/o `tests/steps/pedidos_steps.rs`)**
  - Cubrir los 14 escenarios de `pedidos-pos-a-caja.feature` sobre `Database::open` en `TempDir` real y router Axum *in-process* (respetando `.unchained/.apply-lock.json` durante `/spec-apply`).
  - Verify: `cargo test --test pedidos_pos_integration`

- [x] 8. **Verificación integral de calidad y linter Rust**
  - Confirmar compilación limpia sin warnings ni regresiones en toda la suite unitaria, de integración y BDD.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02`: Toda escritura de `Pedido POS`, bloqueos, *heartbeats*, cancelaciones y cobros corre serializada en `DbWriter` (`BEGIN IMMEDIATE`, `WAL`, `synchronous = FULL`), separada de `DbReader` (`query_only = ON`).
- `INV-DB-03`: Cobrar un `Pedido POS` valida `idempotency_key` + `payload_hash` y cuenta con índice único parcial en `ventas(pedido_id)` para impedir cobros duplicados.
- `INV-MONEY-01` / `INV-MONEY-02`: Precios congelados en centavos `i64`, tasas y descuentos en `Basis Points`, cantidades en `Mili-unidad`, redondeo `MidpointAwayFromZero`, cero `f32`/`f64`.
- `INV-PERF-01`: El cobro de `Pedido POS` actualiza `productos.ultima_venta_ts` atómicamente y emite `comprobantes` (`VENTA_CAJA`).
- `INV-SEC-01`: `terminal_lock_id` + `locked_at` evaluado con reloj del servidor (`600 s` de TTL), `PIN` supervisor (`Argon2id`) y RBAC (`RequirePos` / `RequireCaja`) validados en backend.
- SSE `/caja/pedidos/stream` con `Page Visibility API` y *heartbeat* cada `60 s` en Isla JS Vanilla sin frameworks externos.
- `cargo clippy --all-targets -- -D warnings` y `cargo test` pasan sin errores ni tests ignorados.
