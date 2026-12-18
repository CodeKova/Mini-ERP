# Propuesta: Mostrador POS Operativo y Cobro Directo (`pos-mostrador-operativo-y-cobro-directo`)

**Risk Tier:** Tier 3 (Critical / Business — flujo principal de mostrador y cobro en hora pico, reglas monetarias y bloqueo `$ 0`).
**Fuente de referencia:** [POS_OPERATIVO_V3.md §2 D4-D5](../../../POS_OPERATIVO_V3.md)

## Why

El mostrador actual (`/pos/panel`) exige ingresar `Producto ID` y `Cantidad` manuales en un formulario separado de un carrito plano no editable, no conecta `Confirmar Cobro (F4)` a `POST /caja/ventas`, carece de selector de medios de pago con costos y vuelto en vivo, obliga a salir a `/caja/panel` para abrir/cerrar turno o registrar movimientos (perdiendo el carrito), y no bloquea productos o carritos con importe `$ 0`.

## What Changes

- **Mostrador `/pos/panel` y `templates/pos/panel.html`:**
  - Buscador `<search>` USB HID (`F2`) con resultados en unidades humanas (`$`, `UN` o `g`).
  - Tabla de carrito editable en vivo (`UN` para `permite_fraccion = 0`, `g` para `permite_fraccion = 1`) con controles `[-]` / input numérico / `[+]` y botón quitar `[×]`, manteniendo el **precio unitario estrictamente bloqueado (solo lectura)**.
  - Panel derecho de resumen y cobro directo: descuento porcentual, `<fieldset>`/`<legend>` con `<input type="radio">` visibles de medios de pago activos (mostrando costo `%` y/o `$` fijo), cálculo en vivo de recargo/descuento y **Total a cobrar**, campo `Paga con ($)` con vuelto automático para efectivo, opción `+ Combinar otro medio de pago`, botón primario `Confirmar Cobro (F4)` conectado a `POST /caja/ventas` (con `idempotency_key` UUIDv4) y botón secundario `Enviar a Cola (F6)`.
  - Modales `<dialog>` nativos (`F8` Turno/Arqueo Ciego y `+ Mov. Caja`) directamente en `/pos/panel` preservando el carrito en `sessionStorage`.
- **Bloqueo estricto `$ 0` (Frontend + Backend):**
  - La UI impide agregar productos con `precio_venta_centavos <= 0` anunciando alerta en `aria-live="assertive"` y deshabilita `Confirmar Cobro (F4)` cuando el carrito está vacío o su total es `<= $ 0`.
  - El backend (`ventas_repo::registrar_venta`) rechaza con `422 Unprocessable Entity` cualquier venta con ítem de precio `<= 0` o total `<= 0`.
- **Islas JS (`static/busqueda-hid.js`, `static/pedidos-pos.js`) y `static/app.css`:**
  - Aritmética 100 % entera en JS (cero `parseFloat(`), re-escaneo inteligente (`+1 UN` o foco en `g`), preservación de carrito en `sessionStorage`, ticket post-cobro imprimible (`@media print`) y devolución automática de foco a `F2`.

## Non-goals

- Parseo de códigos EAN-13 de balanza (`2x...`) — diferido a `pos-codigos-balanza-ean13` (`next`).
- Alta rápida de cliente de Cuenta Corriente desde el modal de cobro — diferido a `pos-atajos-cliente-rapido-y-ticket-postcobro` (`next`).
- Impresión térmica ESC/POS directa o cambios en `source_of_truth.md`.

## Falsified by

- El cajero puede editar manualmente el precio unitario en el carrito o cobrar un carrito/artículo en `$ 0` por UI o `POST /caja/ventas`.
- Abrir/cerrar turno o registrar un movimiento desde `/pos/panel` descarta los ítems cargados en el carrito.
- `static/*.js` propios contienen `parseFloat(` o exponen `Mili-unidad`, `ctvs` o `Basis Points`.

## Open Questions

Ninguna (todas resueltas en `POS_OPERATIVO_V3.md` y entrevista autónoma `1A 2A 3A 4A 5A`).
