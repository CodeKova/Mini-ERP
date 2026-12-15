# Diseño Técnico: `pedidos-pos-a-caja`

## 1. Contexto y Decisiones Congeladas (`1A–5A`)

Este incremento implementa el flujo desacoplado **Mostrador POS → Caja** sobre el monolito **Rust + Axum + MiniJinja + HTMX + SQLite (`rusqlite`)**, respetando `INV-DB-01/02/03`, `INV-MONEY-01/02`, `INV-PERF-01` e `INV-SEC-01`.

Decisiones cerradas en `/spec-interview`:
1. **Identidad de bloqueo (`1A`):** `terminal_lock_id` es un UUID único por pestaña generado en la Isla JS (`sessionStorage`), enviado en cada request de Caja y validado junto con la sesión autenticada (`RequireCaja`).
2. **Precios y descuentos (`2A`):** Al crear el `Pedido POS` se congela `precio_unitario_centavos` desde `productos.precio_venta_centavos`. En mostrador, el `VENDEDOR` queda sujeto a `tope_descuento_vendedor_bp` (default `0`). Los descuentos adicionales que requieran autorización con `PIN` de supervisor (`Argon2id`) se aplican en Caja al cobrar.
3. **Ciclo de vida del bloqueo (`3A`):** Mientras el pedido está `EN_PROCESO` y no transcurrieron `600 s` desde `locked_at` (reloj del servidor), únicamente la terminal dueña del `terminal_lock_id` puede liberarlo voluntariamente (`EN_PROCESO` → `PENDIENTE`). Cualquier `CAJA` o `ADMIN` debe esperar `>= 600 s` de inactividad para ejecutar **"Liberar y retomar"**.
4. **Stock y cancelación (`4A`):** Crear un `Pedido POS` **no** reserva ni descuenta stock (el stock impacta atómicamente al cobrar en Caja). `VENDEDOR` solo puede cancelar sus propios pedidos en estado `PENDIENTE`. `CAJA` y `ADMIN` pueden cancelar en `PENDIENTE` o en `EN_PROCESO` únicamente si son titulares del `terminal_lock_id` o si el bloqueo venció (`>= 600 s`).
5. **Tiempo real y *heartbeat* (`5A`):** *Heartbeat* cada `60 s` (TTL `600 s`) + SSE `/caja/pedidos/stream` con `tokio::sync::broadcast` (`tokio-stream`) gobernado por `Page Visibility API` (cierra `EventSource` cuando `document.hidden === true` y resincroniza la cola al volver visible).

## 2. Migración SQLite (`0003_pedidos_pos_a_caja.sql`)

Se extiende [src/db/migrations.rs](file:///c:/Users/codek/Documents/Dev/Mini-ERP/src/db/migrations.rs) para registrar `0003_pedidos_pos_a_caja` de forma idempotente:

- Índice de cola para consultas rápidas de Caja/POS:
  - `CREATE INDEX IF NOT EXISTS idx_pedidos_estado_creado ON pedidos(estado, creado_ts);`
- Índice único parcial para impedir doble cobro de un mismo `Pedido POS` a nivel de motor:
  - `CREATE UNIQUE INDEX IF NOT EXISTS idx_ventas_pedido_id_unique ON ventas(pedido_id) WHERE pedido_id IS NOT NULL;`
- Triggers de integridad sobre `pedido_items` (`BEFORE INSERT` y `BEFORE UPDATE`):
  - `cantidad_mili > 0`, `precio_unitario_centavos >= 0`, `descuento_bp BETWEEN 0 AND 10000`.

## 3. Arquitectura de Módulos y Contratos

### 3.1 Dominio (`src/domain/pedidos.rs`)
- Constantes: `LOCK_TTL_SECS: i64 = 600`, `HEARTBEAT_INTERVAL_SECS: u64 = 60`.
- Enum `EstadoPedido` (`Pendiente`, `EnProceso`, `Cobrado`, `Cancelado`) y `TipoEventoPedido` (`Creado`, `Tomado`, `Liberado`, `Retomado`, `Cobrado`, `Cancelado`).
- DTOs: `NuevoPedidoInput`, `ItemPedidoInput`, `PedidoResumen`, `PedidoItemDetalle`, `PedidoDetalle`, `CobrarPedidoInput`, `EventoPedidoSse`.
- Errores tipados `PedidoError` (`thiserror`).

### 3.2 Repositorios SQLite (`src/db/pedidos_repo.rs` y `src/db/ventas_repo.rs`)
- Todas las operaciones de escritura aceptan `now_ts: i64` inyectable (con wrappers que usan el reloj Unix del servidor) para testear con determinismo los umbrales `< 600 s` y `>= 600 s`.
- **`crear_pedido_con_ts`:** Valida ítems no vacíos, productos activos, `cantidad_mili > 0`, `permite_fraccion`, `descuento_bp <= tope_rol` desde `config_comercio`, congela `precio_unitario_centavos` y calcula `total_centavos` sin tocar `productos.stock_mili`.
- **`listar_pedidos_cola` / `obtener_pedido`:** Consultas sobre `DbReader` (`query_only = ON`).
- **`tomar_pedido_con_ts`:** `UPDATE pedidos SET estado = 'EN_PROCESO', terminal_lock_id = ?1, locked_at = ?2 WHERE id = ?3 AND estado = 'PENDIENTE'`; si `changes == 0`, distingue `404` vs `409 Conflict`.
- **`heartbeat_pedido_con_ts`:** `UPDATE pedidos SET locked_at = ?1 WHERE id = ?2 AND estado = 'EN_PROCESO' AND terminal_lock_id = ?3`.
- **`liberar_pedido_voluntario`:** `UPDATE pedidos SET estado = 'PENDIENTE', terminal_lock_id = NULL, locked_at = NULL WHERE id = ?1 AND estado = 'EN_PROCESO' AND terminal_lock_id = ?2`.
- **`liberar_y_retomar_con_ts`:** `UPDATE pedidos SET terminal_lock_id = ?1, locked_at = ?2 WHERE id = ?3 AND estado = 'EN_PROCESO' AND (?2 - locked_at) >= 600`.
- **`cancelar_pedido_con_ts`:** Valida reglas de rol y titularidad/vencimiento del bloqueo (`VENDEDOR` solo sus `PENDIENTE`; `CAJA`/`ADMIN` en `PENDIENTE` o `EN_PROCESO` con lock propio o `>= 600 s`).
- **`cobrar_pedido_con_ts`:** En una única transacción `BEGIN IMMEDIATE` (`with_savepoint`):
  1. Verifica `idempotency_key` + `payload_hash` (que incluye `pedido_id`): si ya existe la venta con igual hash retorna `reused = true` (`200 OK`); si difiere retorna `409 Conflict`.
  2. Verifica que el pedido exista en `EN_PROCESO` con `terminal_lock_id` coincidente (de otro modo `409 Conflict`).
  3. Ejecuta el cobro reutilizando la lógica de `ventas_repo` (turno abierto, pagos combinados, `tarjetas_tasas`, `cuentas_transferencia`, tope/PIN supervisor `Argon2id`, stock en `Mili-unidad`, `ultima_venta_ts`, `stock_movimientos`, `comprobantes` `VENTA_CAJA`), pero tomando como precio unitario el `precio_unitario_centavos` congelado en `pedido_items` y registrando `ventas.pedido_id = Some(pedido_id)`.
  4. Actualiza `pedidos` a `estado = 'COBRADO', terminal_lock_id = NULL, locked_at = NULL`.

### 3.3 Capa Web, SSE e Isla JS (`src/web/pedidos_routes.rs`, `templates/`, `static/`)
- `Cargo.toml` suma `tokio-stream = { version = "0.1", features = ["sync"] }`.
- `AppState` incorpora `pedido_events: tokio::sync::broadcast::Sender<EventoPedidoSse>`.
- Rutas `RequirePos` (`ADMIN`, `CAJA`, `VENDEDOR`):
  - `GET /pos/panel`, `GET /pos/pedidos`, `POST /pos/pedidos`, `POST /pos/pedidos/{id}/cancelar`.
- Rutas `RequireCaja` (`ADMIN`, `CAJA`):
  - `GET /caja/pedidos`, `GET /caja/pedidos/{id}`, `POST /caja/pedidos/{id}/tomar`, `POST /caja/pedidos/{id}/heartbeat`, `POST /caja/pedidos/{id}/liberar`, `POST /caja/pedidos/{id}/liberar-y-retomar`, `POST /caja/pedidos/{id}/cobrar`, `POST /caja/pedidos/{id}/cancelar`, `GET /caja/pedidos/stream` (SSE).
- Estático embebido `GET /static/pedidos-pos.js` con:
  - Generación de `terminal_lock_id` UUID en `sessionStorage`.
  - *Heartbeat* cada `60 s` sobre el pedido tomado.
  - `EventSource('/caja/pedidos/stream')` pausado al ocultarse la pestaña (`visibilitychange` / `document.hidden`) y reconectado con recarga de cola al volver visible.

## 4. Pirámide de Pruebas y Example Mapping

- **Pirámide (`<= 10 %` E2E UI):**
  - Unitarios: validaciones de `PedidoError`, `EstadoPedido`, cálculos de totales de pedido y `payload_hash` con `pedido_id`.
  - Integración (`Database::open` en `TempDir`): concurrencia de toma, *heartbeat*, umbral `< 600 s` vs `>= 600 s`, doble cobro bloqueado, idempotencia y RBAC en endpoints Axum + SSE.
  - BDD (`cucumber-rs` en `specs-workspace/specs/`): 14 escenarios cubriendo creación en POS, bloqueo/heartbeat/liberación, cobro atómico con precio congelado y cancelaciones por rol.
- **Example Mapping resumido:**
  - *Regla:* Un `Pedido POS` en `PENDIENTE` solo puede ser tomado por una terminal; `EN_PROCESO` requiere `terminal_lock_id` dueño o vencimiento `>= 600 s`.
  - *Borde:* Suba de precio en catálogo tras crear el pedido no altera el monto cobrado; `599 s` rechaza "Liberar y retomar" mientras `600 s` lo permite.
