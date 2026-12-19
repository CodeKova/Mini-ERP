# Propuesta: Alta Rápida de Cliente CC y Ticket Post-Cobro en Mostrador POS

**Change ID:** `pos-atajos-cliente-rapido-y-ticket-postcobro`  
**Risk Tier:** `Tier 3` (Crítico / Negocio — flujo de cobro en mostrador, alta de clientes de Cuenta Corriente y comprobante post-cobro)  
**Horizonte:** `now` (promovido desde `## Next Increment`)

## Why

En hora pico de mostrador (`/pos/panel`), cuando un cliente nuevo solicita pagar con **Cuenta Corriente**, el cajero no tiene forma de darlo de alta sin abandonar el POS y perder el carrito activo. Además, tras confirmar un cobro directo, el resumen post-cobro (`#pos-post-cobro-card`) queda visible indefinidamente y el botón `Imprimir comprobante` abre el diálogo genérico `#dlg-doc` sin poblar los datos reales de la venta recién cobrada ni limpiarse al comenzar la siguiente atención.

## What Changes

1. **Alta rápida de cliente de Cuenta Corriente desde `/pos/panel`:**
   - Junto al selector `#pos-cliente-id` se incorpora el botón `+ Nuevo cliente` (visible cuando el medio requiere cliente).
   - Abre un `<dialog>` nativo (`#modal-pos-nuevo-cliente`) sin recargar la página ni perder el carrito.
   - Envía `POST /caja/clientes` (con nombre obligatorio, documento opcional único, teléfono opcional y límite de crédito en pesos humanizados convertido en backend/JS entero a centavos `i64` sin `parseFloat`).
   - Ante `201 Created`, agrega el `<option>` al selector `#pos-cliente-id`, lo preselecciona automáticamente, cierra el diálogo y anuncia el alta en `aria-live`.
   - Ante `409 Conflict` (documento duplicado) o `422 Unprocessable Entity` (nombre vacío/inválido), mantiene abierto el diálogo mostrando el error en su región `aria-live` sin alterar el carrito.
2. **Resumen post-cobro y Documento Interno en `@media print`:**
   - Al confirmar un cobro directo (`POST /caja/ventas`), `#pos-post-cobro-card` muestra venta `#id`, total en ARS, medio de pago, vuelto (si aplica) y cliente (si es CC), y sincroniza el detalle en `#dlg-doc` con la leyenda `DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA`.
   - No dispara `window.print()` automáticamente (`OQ-V3-02` Opción A); espera clic o atajo explícito en `Imprimir comprobante`.
3. **Limpieza automática al siguiente escaneo HID:**
   - Al iniciar el siguiente escaneo USB HID válido o agregar/modificar un ítem del carrito, `#pos-post-cobro-card` se oculta y limpia automáticamente para la nueva venta. Si el escaneo falla (precio `$ 0` o inexistente), se muestra la alerta correspondiente sin corromper el carrito.

## Non-goals

- Edición o baja de clientes desde el POS (permanece en `/caja/cuentas-corrientes`).
- Impresión térmica directa ESC/POS desde el backend (solo HTML `@media print`).
- Disparo automático de `window.print()` sin acción explícita del cajero.

## Falsified by

- Un cajero que al intentar dar de alta un cliente nuevo en Cuenta Corriente pierde el carrito activo o cambia de ruta.
- Un cliente creado con documento duplicado que retorna `500` o cierra el modal ocultando el error.
- Un resumen post-cobro que dispara `window.print()` solo, imprime datos genéricos en `#dlg-doc` o persiste en pantalla tras iniciar una nueva venta por escaneo HID.

## Open Questions

| ID | Pregunta | Estado / Decisión | Owner | Trigger |
| :--- | :--- | :--- | :--- | :--- |
| `OQ-V3-02` | ¿El resumen post-cobro en `/pos/panel` debe abrir automáticamente `@media print` o esperar atajo/clic explícito del cajero antes de limpiar al siguiente escaneo? | **Resuelto (`Opción A`, 2026-12-18):** Espera clic/atajo explícito (`Imprimir comprobante` / `#dlg-doc` poblado con la venta) y se limpia automáticamente al siguiente escaneo HID o agregado al carrito. | Product Owner | Cerrado previo a `/spec-propose`. |
