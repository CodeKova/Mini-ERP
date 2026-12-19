# Diseño Técnico: `pos-atajos-cliente-rapido-y-ticket-postcobro`

## 1. Arquitectura y Contratos

### 1.1 Alta Rápida de Cliente en `/pos/panel` (`POST /caja/clientes`)
- **Backend (`src/web/cc_routes.rs`):**
  - El endpoint `POST /caja/clientes` ya existe bajo `RequireCaja` y acepta `NuevoClienteInput` (`nombre`, `documento`, `telefono`, `limite_credito_centavos`).
  - Se valida en `cc_repo::crear_cliente` que `nombre` no sea vacío (`422 Unprocessable Entity`), `limite_credito_centavos >= 0` (`422`), y que `documento` no esté duplicado (`409 Conflict` con mensaje legible).
  - Si `POST /caja/clientes` recibe `Accept: application/json`, devuelve `201 Created` con `ClienteResumen` en JSON (`id`, `nombre`, `documento`, `telefono`, `limite_credito_centavos`).
  - Se mantiene intacta la compatibilidad para callers JSON y tests existentes.
- **UI (`templates/pos/panel.html`) y Modern Web Guidance:**
  - Dentro de `#pos-cliente-wrap`, junto a `<select id="pos-cliente-id">`, se agrega `<button type="button" id="pos-nuevo-cliente-btn" class="btn btn--sm btn-secondary" data-modal-open="modal-pos-nuevo-cliente">+ Nuevo cliente</button>`.
  - Se añade `<dialog id="modal-pos-nuevo-cliente" class="modal" aria-labelledby="modal-pos-nuevo-cliente-title">` nativo (sin `role="dialog"` ni `aria-modal` redundantes, `overscroll-behavior: contain` heredado de `app.css`).
  - Formulario `#pos-nuevo-cliente-form` con `<label>` explícitos (`for`/`id`), `required` en `#pos-cli-nombre` con `autofocus`, `#pos-cli-documento` (opcional), `#pos-cli-telefono` (opcional) y `#pos-cli-limite-pesos` (`inputmode="decimal"`, convertido con `parsePesosToCentavos` a `i64` sin `parseFloat`).
  - Región `#pos-nuevo-cliente-feedback` con `role="alert" aria-live="assertive"` para errores (`409`/`422`) y `aria-invalid="true"` en campos inválidos.
- **Isla JS (`static/pedidos-pos.js`):**
  - Al enviar `#pos-nuevo-cliente-form`, realiza `fetch("/caja/clientes", { method: "POST", headers: { "Content-Type": "application/json", "Accept": "application/json" }, body: ... })`.
  - En `201 Created`: agrega `<option value="${cli.id}">` a `#pos-cliente-id`, lo selecciona (`clienteSelect.value = String(cli.id)`), resetea el formulario, cierra `#modal-pos-nuevo-cliente`, anuncia el alta en `#pos-feedback` y devuelve foco al flujo de cobro sin tocar el carrito.
  - En `!resp.ok` (`409`/`422`): mantiene abierto el `<dialog>`, muestra el mensaje exacto del backend en `#pos-nuevo-cliente-feedback` y marca `aria-invalid="true"` si corresponde.

### 1.2 Resumen Post-Cobro y Documento Interno (`#dlg-doc`)
- Al recibir `200 OK` / `201 Created` de `POST /caja/ventas` en `static/pedidos-pos.js`:
  - Se conserva una instantánea en memoria de la venta confirmada (`venta_id`, `total_centavos`, `medio_nombre`, `vuelto_centavos`, `cliente_nombre`, `items[]` con cantidades humanizadas en `UN` o `g`).
  - `#pos-post-cobro-card` se muestra (`hidden = false`) con el resumen completo (sin llamar a `window.print()` automáticamente).
  - Se actualiza el contenido de `#dlg-doc-body` con la leyenda obligatoria `DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA`, número de venta, operador, cliente (si aplica), tabla semántica de ítems y total en ARS, de modo que el botón `Imprimir comprobante` (`data-print-doc`) abra `#dlg-doc` listo para `@media print` (80mm / A4).

### 1.3 Cierre Automático al Siguiente Escaneo HID
- En `static/busqueda-hid.js` / `static/pedidos-pos.js`:
  - Cuando se agrega o incrementa un producto en el carrito (evento `erp:pos-cart-updated` con `cart.getItems().length > 0`, o nuevo evento `erp:pos-hid-scan-accepted`), se oculta y limpia automáticamente `#pos-post-cobro-card` (`postCobroCard.hidden = true`).
  - Si un escaneo HID es rechazado (producto inexistente o precio `$ 0`), no se limpia ni se corrompe el carrito y se anuncia la alerta en `aria-live`.

## 2. Invariantes y Cumplimiento

- `INV-MONEY-01` / `INV-MONEY-02`: cero `f32`/`f64` en Rust y cero `parseFloat(` en JS (`no-parsefloat-static-js`). El límite de crédito en pesos se convierte con `parsePesosToCentavos` entero.
- `INV-DB-01` / `INV-DB-02`: `cc_repo::crear_cliente` opera sobre `DbWriter` serializado.
- **Modern Web Guidance:** `<dialog>` nativo con `showModal()` y `autofocus`, `<label>` asociados, `aria-invalid` + `aria-live`, sin `window.print()` intrusivo.
- **SOURCE_OF_TRUTH_NOTES:** Ninguna divergencia con `source_of_truth.md` ni `POS_OPERATIVO_V3.md`.
