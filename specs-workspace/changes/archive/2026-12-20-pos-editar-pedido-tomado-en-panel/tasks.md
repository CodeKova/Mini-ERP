# Tareas: `pos-editar-pedido-tomado-en-panel`

- [x] **T1 — Dominio y contratos de edición de ítems (`src/domain/pedidos.rs`)**
  - Agregar `ActualizarPedidoItemsInput`, variante `TipoEventoPedido::Actualizado` y error `PedidoError::PrecioInvalido(i64)` (mapeado a `422`).
  - Tests unitarios cubriendo validación de contrato y transiciones.
  - **Verify:** `cargo test --lib domain::pedidos`

- [x] **T2 — Persistencia atómica en `DbWriter` (`src/db/pedidos_repo.rs`)**
  - Implementar `actualizar_items_pedido` / `actualizar_items_pedido_con_ts` dentro de `with_savepoint` sin migración SQL.
  - Preservar `precio_unitario_centavos` congelado para ítems originales; tomar `precio_venta_centavos` vigente para nuevos ítems (rechazar `<= 0`).
  - Validar `EN_PROCESO`, `en_papelera = 0`, `terminal_lock_id` titular, lista no vacía, cantidades positivas y enteras si `permite_fraccion = 0`, `descuento_bp <= tope_rol`, `total_centavos > 0` en `i64` sin `f32`/`f64`, y renovar `locked_at`.
  - No modificar stock ni `stock_movimientos`.
  - **Verify:** `cargo test --test pedidos_pos_integration`

- [x] **T3 — Ruta HTTP `PUT /caja/pedidos/{id}/items` y evento SSE (`src/web/pedidos_routes.rs`)**
  - Exponer `PUT /caja/pedidos/{id}/items` bajo `RequireCaja`, mapear `PrecioInvalido` -> `422`, y emitir `TipoEventoPedido::Actualizado` por SSE.
  - Test de integración web verificando `200`, `409` (terminal ajena / estado incompatible) y `422` (pedido vacío / precio cero / fracción inválida).
  - **Verify:** `cargo test --lib web::pedidos_routes`

- [x] **T4 — Flujo UI en `/caja/panel` y modo edición en `/pos/panel` (`templates/caja/panel.html`, `templates/pos/panel.html`, `static/pedidos-pos.js`, `static/busqueda-hid.js`)**
  - Agregar botones `Tomar y editar` (`PENDIENTE`) y `Editar en POS` (`EN_PROCESO` propio) en `/caja/panel`.
  - Incorporar banner `#pos-editando-pedido-banner` con botones `Guardar cambios` y `Liberar pedido` en `templates/pos/panel.html` (oculto por defecto cuando no hay `?pedido_id=`).
  - Cargar pedido en carrito desde `?pedido_id=`, verificar bloqueo propio, iniciar `startHeartbeat(id)`, guardar vía `PUT /caja/pedidos/{id}/items`, cobrar vía `/caja/pedidos/{id}/cobrar` con `idempotency_key` UUIDv4 único y limpiar estado al finalizar.
  - Agregar tests unitarios Node para helper de hidratación/detección de cambios de pedido en `tests/js/busqueda-hid.test.js`.
  - **Verify:** `node --test tests/js/*.test.js`

- [x] **T5 — Step definitions BDD y verificación integral (`tests/steps/pedidos_steps.rs`, `tests/steps/mod.rs`)**
  - Implementar solo los nuevos steps de `features/pos-editar-pedido-tomado-en-panel.feature` reutilizando los pasos existentes de `pedidos-pos-a-caja` y `pos-mostrador-operativo-y-cobro-directo`.
  - **Verify:** `cargo test --test bdd`

- [x] **T6 — Compuertas finales de calidad e invariantes**
  - Verificar ausencia de `f32`/`f64`, ausencia de `parseFloat(`, `clippy` limpio y `unchained` en verde.
  - **Verify:** `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

## Must-Be-True

- Un ítem original mantiene su `precio_unitario_centavos` congelado al cambiar unidades aunque suba el precio de catálogo.
- Un ítem nuevo agregado en edición toma el `precio_venta_centavos` vigente del catálogo y se rechaza con `422` si es `<= 0`.
- Editar un `Pedido POS` no descuenta stock ni crea filas en `stock_movimientos` hasta confirmar el cobro.
- Si el operador libera voluntariamente un pedido editado y guardado, el pedido vuelve a `PENDIENTE` sin bloqueo de terminal conservando los ítems y el total guardados.
- Una terminal ajena al bloqueo vigente recibe `409 Conflict` al intentar editar.
- Pedidos en estado `PENDIENTE`, `COBRADO`, `CANCELADO` o en papelera no admiten edición (`409 Conflict`).
- Pedidos con lista vacía, cantidad `<= 0`, fracción inválida en producto no fraccionable o descuento sobre tope del rol son rechazados con `422 Unprocessable Entity`.
- Cobrar el pedido editado exige `idempotency_key` UUIDv4 único, descuenta stock atómicamente y emite `Documento Interno`.
- Las plantillas y scripts propios omiten unidades internas (`Mili-unidad`, `centavos`/`ctvs`, `Basis Points`).
- Cero ocurrencias de `f32`/`f64` en `src/domain/**` y `src/db/**`, y cero `parseFloat(` en `static/*.js` propios.
