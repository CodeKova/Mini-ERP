# Diseño Técnico: `pos-editar-pedido-tomado-en-panel`

## 1. Contexto y Restricciones

- **Risk Tier:** Tier 3 (Critical / Business).
- **Invariantes aplicables:**
  - `INV-DB-01` / `INV-DB-02` / `INV-DB-03`: toda mutación en `DbWriter` con `with_savepoint`; cobro con `idempotency_key` UUIDv4 único.
  - `INV-MONEY-01` / `INV-MONEY-02`: aritmética entera estricta en `i64` (`centavos`, `mili-unidades`, `basis points`), cero `f32`/`f64` y cero `parseFloat(`.
  - `INV-SEC-01`: RBAC `RequireCaja` en endpoints de edición; tope de descuento del rol validado en backend.
- **Sin cambios en `source_of_truth.md`:** preserva exactamente la semántica de precios congelados, bloqueo exclusivo de terminal con TTL `600 s` y cobro atómico.
- **Sin migración SQL:** `pedidos` y `pedido_items` ya contienen todas las columnas necesarias y los triggers `trg_pedido_items_validar_insert` / `trg_pedido_items_validar_update`.

## 2. Contratos de Dominio (`src/domain/pedidos.rs`)

- Nuevo struct de entrada:
  ```rust
  #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
  pub struct ActualizarPedidoItemsInput {
      pub terminal_lock_id: String,
      pub items: Vec<ItemPedidoInput>,
  }
  ```
- Nuevo variante en `TipoEventoPedido`: `Actualizado` (`"ACTUALIZADO"`) para notificar por SSE a otras terminales cuando cambian los ítems/total del pedido.
- Nuevo error o reutilización: `PedidoError::PrecioInvalido(i64)` (mapeado a `422 Unprocessable Entity`) cuando un nuevo ítem del catálogo tiene `precio_venta_centavos <= 0`.

## 3. Reglas de Persistencia Atómica (`src/db/pedidos_repo.rs`)

Función `actualizar_items_pedido` / `actualizar_items_pedido_con_ts`:

1. Validar `terminal_lock_id` no vacío (`TerminalLockRequerido` -> `422`) y `input.items` no vacío (`PedidoVacio` -> `422`).
2. Dentro de `db.writer().execute(...)` + `with_savepoint(conn, "sp_actualizar_items_pedido", |tx| ...)`:
   - Consultar `estado, terminal_lock_id, en_papelera` de `pedidos WHERE id = ?1`.
   - Si no existe: `PedidoNoEncontrado` (`404`).
   - Si `en_papelera != 0` o `estado != 'EN_PROCESO'`: `ConflictoEstado` (`409`).
   - Si `terminal_lock_id` no coincide con el titular: `TerminalNoAutorizada` (`409`).
   - Leer `pedido_items` actuales en un `HashMap<i64, i64>` (`producto_id -> precio_unitario_centavos`) para conservar el precio congelado de los ítems originales.
   - Cargar `tope_rol` según `Role`.
   - Para cada ítem en `input.items`:
     - Validar `cantidad_mili > 0` (`CantidadInvalida` -> `422`).
     - Validar `0 <= descuento_bp <= 10_000` y `descuento_bp <= tope_rol` (`TopeDescuentoExcedido` -> `422`).
     - Consultar `permite_fraccion, precio_venta_centavos` de `productos WHERE id = ?1 AND activo = 1`. Si no existe: `ProductoInvalido` (`422`).
     - Si `permite_fraccion == 0 && cantidad_mili % 1000 != 0`: `CantidadInvalida` (`422`).
     - Determinar `precio_unitario_centavos`:
       - Si `producto_id` ya estaba en el pedido original -> usar el precio congelado guardado en `HashMap`.
       - Si es un ítem nuevo -> usar `precio_venta_centavos` vigente del catálogo; si `<= 0` -> `PrecioInvalido` (`422`).
     - Consolidar filas por `producto_id` o validar orden estable (preservando la estrategia de carrito de `pos/panel`, donde cada producto aparece una vez en la tabla de carrito).
     - Calcular `bruto = calcular_importe_neto(cantidad_mili, precio_unitario_centavos)` y `subtotal = aplicar_descuento_bp(bruto, descuento_bp)`.
   - Sumar `total = try_fold(Centavos(0), sumar_centavos)`.
   - Verificar `total.0 > 0` (`PrecioInvalido` / `422` si el total neto resulta cero).
   - `DELETE FROM pedido_items WHERE pedido_id = ?1` e `INSERT` de las filas nuevas.
   - `UPDATE pedidos SET total_centavos = ?1, locked_at = ?2 WHERE id = ?3 AND estado = 'EN_PROCESO' AND terminal_lock_id = ?4`.
   - Retornar `obtener_pedido_en_conn(tx, pedido_id)`.

**Comportamiento al liberar:** `liberar_pedido_voluntario` no revierte `pedido_items` ni `total_centavos`. Por lo tanto, cualquier cambio previamente guardado persiste cuando el pedido vuelve a `PENDIENTE`, mientras que ediciones en el navegador no enviadas a `PUT /caja/pedidos/{id}/items` se descartan.

**Cobro:** `cobrar_pedido` lee `pedido_items` desde DB (`precio_unitario_centavos`), por lo que cobra exactamente los ítems editados (originales con precio congelado y nuevos con precio vigente) con `idempotency_key` UUIDv4 único y descuenta stock una sola vez.

## 4. Rutas HTTP (`src/web/pedidos_routes.rs`)

- `PUT /caja/pedidos/{id}/items` (`RequireCaja`):
  - Body JSON: `ActualizarPedidoItemsInput`.
  - Respuesta `200 OK`: `PedidoDetalle` actualizado + evento SSE `TipoEventoPedido::Actualizado`.
  - Errores: `404`, `409`, `422`.
- En `/pos/panel` (`src/web/routes.rs`): sin cambios obligatorios en la firma de `render_pos_panel` si el JS lee `?pedido_id=` y hace `GET /caja/pedidos/{id}` (con validación de que esté `EN_PROCESO` y coincida `terminal_lock_id`), o pasando `pedido_id: Option<i64>` opcional en contexto para el banner SSR inicial. Se prefiere lectura cliente con estado SSR seguro para minimizar cambios en tests existentes de `TemplateEngine`.

## 5. Flujo UI / JS (`static/pedidos-pos.js`, `static/busqueda-hid.js`, `templates/caja/panel.html`, `templates/pos/panel.html`)

- En `static/pedidos-pos.js` (`/caja/panel`):
  - Botón `Tomar y editar` (`data-action="tomar-editar"`) para pedidos `PENDIENTE`: llama `POST /caja/pedidos/{id}/tomar` y navega a `/pos/panel?pedido_id=${id}`.
  - Botón `Editar en POS` (`data-action="editar"`) para pedidos `EN_PROCESO` con `esMio`: navega a `/pos/panel?pedido_id=${id}`.
- En `/pos/panel?pedido_id={id}`:
  - Al iniciar, `pedidos-pos.js` consulta `GET /caja/pedidos/{id}`.
  - Verifica `estado === "EN_PROCESO"`, `en_papelera === false` y `terminal_lock_id === sessionStorage.erp_terminal_lock_id`. Si no coincide, muestra alerta clara (`role="alert"`) y no activa modo edición.
  - Inicia `startHeartbeat(id)` (cada 60 s).
  - Hidrata `cart` (`loadPedidoItems` / `hydrate`) con los ítems recibidos (preservando `precio_venta_centavos` = `precio_unitario_centavos` congelado y flag `es_original: true`).
  - Muestra banner `#pos-editando-pedido-banner` (`Editando Pedido POS #ID`) con botones `Guardar cambios` (`PUT /caja/pedidos/{id}/items`) y `Liberar pedido` (`POST /caja/pedidos/{id}/liberar`).
  - Al pulsar `Confirmar Cobro (F4)` en modo edición: primero persiste si hubo cambios sucios (`PUT /caja/pedidos/{id}/items`) y luego ejecuta `POST /caja/pedidos/{id}/cobrar` con `idempotency_key` UUIDv4 único y `terminal_lock_id`.
  - Tras cobrar o liberar exitosamente, detiene el heartbeat, limpia el carrito y vuelve `/pos/panel` a modo mostrador normal (`history.replaceState` sin `?pedido_id=`).
- **Unidades humanas:** en UI no se expone `Mili-unidad`, `centavos`/`ctvs` ni `Basis Points`.

## 6. Riesgos y Trade-offs

- **Riesgo de pérdida de bloqueo por pestaña cerrada:** cubierto por el heartbeat de 60 s y la expiración a los 600 s (`pedidos-pos-a-caja`).
- **Riesgo de carrera entre guardar y cobrar en pestañas duplicadas:** ambos validan `terminal_lock_id` y `estado = 'EN_PROCESO'` dentro de `DbWriter`.
- **Simplicidad Lean:** no se usa una tabla separada de borradores ni `PATCH` granular por línea; `PUT /caja/pedidos/{id}/items` reemplaza atómicamente el conjunto de ítems validando contra los precios congelados existentes.
