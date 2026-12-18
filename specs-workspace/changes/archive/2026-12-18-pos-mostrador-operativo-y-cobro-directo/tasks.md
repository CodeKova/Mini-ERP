# Tareas: Mostrador POS Operativo y Cobro Directo

## Must-Be-True
- `cargo clippy --all-targets -- -D warnings` sin warnings.
- `cargo test` en verde (unitarios, integración web y escenarios BDD `cucumber-rs`).
- `node --test tests/js/*.test.js` en verde cubriendo carrito editable, unidades humanas `UN`/`g`, bloqueo `$ 0`, cálculo de medios de pago y vuelto sin `parseFloat`.
- Cero `f32`/`f64` en `src/domain/**` y `src/db/**`, y cero `parseFloat(` en `static/*.js` propios.
- Cero apariciones de `Mili-unidad`, `ctvs` o `Basis Points` en `templates/pos/panel.html`, `static/busqueda-hid.js` y `static/pedidos-pos.js`.

## Lista de Tareas

1. **Bloqueo estricto `$ 0` en dominio/repositorio de ventas (`src/db/ventas_repo.rs`, `src/web/caja_routes.rs`)**
   - Rechazar en `ventas_repo::registrar_venta` cualquier producto con `precio_venta_centavos <= 0` y cualquier venta cuyo `total_centavos <= 0` retornando `422 Unprocessable Entity`.
   - Agregar test unitario/integración en `src/web/caja_routes.rs` y `src/db/ventas_repo.rs`.
   - `Verify: cargo test ventas`

2. **Datos iniciales de `/pos/panel` y `<dialog>` de Turno/Movimientos (`src/web/routes.rs`, `src/web/templates.rs`, `templates/pos/panel.html`, `static/app.css`)**
   - Pasar `medios_pago` activos y `clientes` activos a `render_pos_panel`.
   - Rediseñar `templates/pos/panel.html` siguiendo Modern Web Guidance: `<search>` para buscador HID, tabla semántica de carrito editable (`UN`/`g`, precio unitario bloqueado), `<fieldset>`/`<legend>` con `<input type="radio">` visibles para medios de pago, campo `Paga con ($)` + vuelto, `+ Combinar otro medio de pago`, `Confirmar Cobro (F4)` primario, `Enviar a Cola (F6)` secundario, y `<dialog>` nativos para Turno (`F8`) y Movimiento de Caja.
   - Agregar estilos de tabla de carrito, radios de pago y `dialog:modal` / `dialog::backdrop` (`overscroll-behavior: contain`) en `static/app.css`.
   - `Verify: cargo test pos_panel`

3. **Lógica de carrito editable, `sessionStorage`, cálculos enteros y cobro directo (`static/busqueda-hid.js`, `static/pedidos-pos.js`, `tests/js/busqueda-hid.test.js`)**
   - Extender `createCartState` con edición `+/-` e input en `UN`/`g`, eliminación `[×]`, bloqueo de productos con `precio_venta_centavos <= 0`, serialización/hidratación en `sessionStorage` y re-escaneo inteligente (`+1 UN` / foco en `g`).
   - Implementar cálculo entero de subtotales, descuento `%`, recargo/costo fijo del medio elegido, vuelto en efectivo y envío directo `POST /caja/ventas` con `idempotency_key` UUIDv4 en `Confirmar Cobro (F4)` (dejando `F6` para `POST /pos/pedidos`).
   - Agregar tests unitarios en `tests/js/busqueda-hid.test.js` y verificar `no-parsefloat-static-js`.
   - `Verify: node --test tests/js/*.test.js`

4. **Step definitions BDD y verificación integral (`tests/steps/`)**
   - Implementar los pasos nuevos de `pos-mostrador-operativo-y-cobro-directo.feature` reutilizando pasos existentes de `tests/steps/`.
   - Ejecutar la suite completa de compuertas.
   - `Verify: npx unchained check-invariants`
