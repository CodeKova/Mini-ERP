# Tareas de Implementación: `pos-atajos-cliente-rapido-y-ticket-postcobro`

## Must-Be-True
- `POST /caja/clientes` bajo rol `CAJA` crea clientes con `201 Created` y rechaza documento duplicado (`409`) y nombre vacío (`422`) sin usar punto flotante.
- `/pos/panel` incluye el botón `+ Nuevo cliente` y `<dialog id="modal-pos-nuevo-cliente">` nativo (sin `role="dialog"`/`aria-modal` redundantes, con `<label>` asociados y `aria-live`), preseleccionando el cliente creado en `#pos-cliente-id` sin limpiar el carrito.
- El flujo post-cobro en `/pos/panel` muestra `#pos-post-cobro-card`, puebla `#dlg-doc` con la venta confirmada y la leyenda `DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA`, **no** ejecuta `window.print()` automáticamente, y oculta `#pos-post-cobro-card` al agregar un ítem o iniciar el siguiente escaneo HID.
- Cero `parseFloat(` en `static/*.js` propios y cero `f32`/`f64` en `src/domain/**` y `src/db/**`.

## Tasks

- [x] **T1 — Contrato UI y `<dialog>` de alta rápida de cliente en `/pos/panel`**
  - Agregar botón `+ Nuevo cliente` (`#pos-nuevo-cliente-btn`) dentro de `#pos-cliente-wrap` y `<dialog id="modal-pos-nuevo-cliente">` nativo en `templates/pos/panel.html` siguiendo Modern Web Guidance (`<label>`, `autofocus`, `aria-live`, sin `role="dialog"`/`aria-modal`).
  - Verify: `cargo test --test bdd -- pos-atajos-cliente-rapido-y-ticket-postcobro`

- [x] **T2 — Lógica JS de alta rápida de cliente, resumen post-cobro, `#dlg-doc` y limpieza al siguiente escaneo HID**
  - Implementar en `static/pedidos-pos.js` (y exportar/testear helpers puros en `static/busqueda-hid.js` / `tests/js/busqueda-hid.test.js` si aplica) el submit `POST /caja/clientes`, inserción/preselección en `#pos-cliente-id`, manejo de `409`/`422` en el diálogo sin perder el carrito, población de `#dlg-doc` tras `POST /caja/ventas` (sin `window.print()` automático) y ocultamiento automático de `#pos-post-cobro-card` cuando `erp:pos-cart-updated` tiene ítems > 0.
  - Verify: `node --test tests/js/busqueda-hid.test.js`

- [x] **T3 — Verificación de backend `POST /caja/clientes` y step definitions BDD (`tests/steps/pos_mostrador_steps.rs`)**
  - Confirmar/ajustar manejo de errores `409`/`422` en `src/web/cc_routes.rs` / `src/db/cc_repo.rs` si faltara algún caso y registrar los step definitions BDD para `pos-atajos-cliente-rapido-y-ticket-postcobro.feature`.
  - Verify: `cargo test`

- [x] **T4 — Compuertas de calidad e invariantes**
  - Ejecutar `npx unchained check-invariants`, `cargo clippy --all-targets -- -D warnings` y `npx unchained lint --corpus specs-workspace/changes/pos-atajos-cliente-rapido-y-ticket-postcobro`.
  - Verify: `npx unchained check-invariants`
