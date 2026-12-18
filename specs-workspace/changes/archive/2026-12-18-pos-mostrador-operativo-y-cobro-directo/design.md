# Diseño Técnico: Mostrador POS Operativo y Cobro Directo

## 1. Arquitectura y Flujo de Datos

### 1.1 Carga inicial de `/pos/panel` (`src/web/routes.rs` + `src/web/templates.rs`)
- `pos_panel_handler` consulta:
  - `turno`: turno abierto del operador (`caja_repo::obtener_turno_abierto_usuario`).
  - `medios_pago`: catálogo activo ordenado (`medios_pago_repo::listar_medios_pago(&state.db, true)`).
  - `clientes`: lista resumida de clientes activos para habilitar selección cuando el medio elegido tenga `requiere_cliente = 1` (Cuenta Corriente).
  - `cuentas_transferencia`: cuentas activas cuando `requiere_cuenta_transferencia = 1` (si aplica).
- Los datos iniciales se renderizan en HTML semántico dentro de `templates/pos/panel.html` (incluyendo atributos `data-*` enteros en centavos y basis points en cada `<input type="radio">` de medio de pago).

### 1.2 Carrito Editable y Preservación en `sessionStorage` (`static/busqueda-hid.js`)
- `createCartState()` mantiene ítems con: `producto_id`, `nombre`, `precio_venta_centavos` (inmutable en UI), `permite_fraccion`, `cantidad_mili`, `descuento_bp`.
- Nuevos métodos en `createCartState()`:
  - `incrementBy(productoId, deltaMili)`: suma/resta `1000` (1 UN) o `100` (100 g) sin bajar de `1000` (UN) o `1` (g).
  - `removeItem(productoId)`: elimina la fila del carrito.
  - `setDiscountBp(bp)` / `serialize()` / `hydrate(raw)`: persistencia automática en `window.sessionStorage` bajo clave por operador (`erp_pos_cart_v1`).
- **Regla de bloqueo `$ 0` en UI:**
  - `addOrIncrement(producto)` verifica `Number(producto.precio_venta_centavos) > 0`. Si es `<= 0`, retorna `{ rejectedZeroPrice: true }` sin modificar el carrito y dispara `announceAlert("Producto sin precio cargado — asignar precio en Catálogo antes de vender")`.
  - Si el total del carrito es `<= 0` o está vacío, `#pos-cobrar-directo-btn` y `#pos-submit-btn` permanecen deshabilitados (`disabled`, `aria-disabled="true"`).

### 1.3 Cálculo Entero en JavaScript (Cero `parseFloat`)
- Cumpliendo `no-parsefloat-static-js` e `INV-MONEY-01`:
  - `parsePesosToCentavos(str)` y `parsePorcentajeToBp(str)` procesan dígitos y separador decimal (`,` o `.`) usando manipulación de strings + `Number.parseInt(..., 10)` y aritmética entera.
  - Cálculo por ítem: `subtotal_item = Math.round((precio_venta_centavos * cantidad_mili) / 1000)` (Half-Up para enteros positivos en JS, idéntico a la estimación previa al backend).
  - Descuento global: `descuento_centavos = Math.round((subtotal_bruto * descuento_bp) / 10000)`.
  - Recargo/descuento del medio de pago: `recargo_centavos = Math.round((monto_base * recargo_bp) / 10000) + costo_fijo_centavos`.
  - Vuelto en efectivo: `Math.max(0, paga_con_centavos - total_a_cobrar_centavos)`.
  - El backend siempre recalcula e impone los montos autoritativos en `ventas_repo::registrar_venta`.

### 1.4 Cobro Directo `POST /caja/ventas` (`static/pedidos-pos.js`)
- Al presionar `Confirmar Cobro (F4)` o hacer clic en `#pos-cobrar-directo-btn`:
  1. Valida que haya turno abierto, carrito no vacío y `total_centavos > 0`.
  2. Genera `idempotency_key = crypto.randomUUID()`.
  3. Construye `NuevaVentaInput` con `items`, `descuento_total_bp`, `pagos` (uno o múltiples si se activó `+ Combinar otro medio de pago`, incluyendo `medio_pago_id`, `medio`, `cuotas`, `monto_centavos`) y `cliente_id` si corresponde.
  4. Envía `POST /caja/ventas` (`application/json`).
  5. En `201 Created` / `200 OK`: limpia el carrito y `sessionStorage`, muestra resumen post-cobro con vuelto y botón `Imprimir comprobante` (`window.print()`), actualiza el `<dialog>` de comprobante `@media print` y devuelve el foco al buscador (`F2`).
  6. En `403 Forbidden` (si requiere autorización de supervisor por descuento sobre tope): muestra campos de supervisor o error claro en `#pos-feedback`.
  7. En `409` / `422` / `503`: muestra mensaje claro en `aria-live="assertive"` sin perder el carrito.

### 1.5 Bloqueo `$ 0` en Backend (`src/db/ventas_repo.rs` / `src/domain/ventas.rs`)
- En `ventas_repo::registrar_venta`, al validar cada producto consultado de `productos`:
  - Si `precio_venta_centavos <= 0`, retornar `VentaError::ProductoInvalido(item.producto_id)` (o error `422 Unprocessable Entity` explícito: `"el producto no tiene precio de venta cargado"`).
  - Si `total_centavos <= 0` tras descuentos/recargos, retornar `422 Unprocessable Entity` (`"el total de la venta debe ser mayor a cero"`).
- Esto garantiza la doble barrera (UI + dominio/DB) exigida por `POS_OPERATIVO_V3.md §2 D5`.

### 1.6 Modales `<dialog>` de Turno y Movimientos sin Perder Carrito
- Se incorporan dos `<dialog>` nativos en `templates/pos/panel.html`:
  - `#modal-pos-turno`: permite Abrir Turno (`POST /caja/turnos/abrir` vía HTMX) si no hay turno, o Cerrar Turno con Arqueo Ciego (`POST /caja/turnos/cerrar` vía HTMX) si hay turno abierto.
  - `#modal-pos-movimiento`: permite registrar `INGRESO` / `RETIRO` (`POST /caja/turnos/movimientos` vía HTMX).
- Cuando HTMX ejecuta `HX-Refresh: true` tras abrir/cerrar turno, el carrito guardado en `sessionStorage` se rehidrata automáticamente en `DOMContentLoaded`.

## 2. Estándares Modern Web Guidance Aplicados
- **`<search>`:** Envuelve el formulario de búsqueda HID/manual en `/pos/panel`.
- **`<dialog>` nativo:** Abierto con `showModal()`, `aria-labelledby`, sin `role="dialog"` ni `aria-modal` redundantes, `autofocus` en el campo principal (o en `Cancelar` para el cierre destructivo de turno), y CSS `dialog:modal { overscroll-behavior: contain; }` + `dialog::backdrop { overflow: hidden; overscroll-behavior: contain; }`.
- **`<fieldset>` + `<legend>` + `<input type="radio">`:** Medios de pago visibles para escaneo sin clics extra.
- **Tablas semánticas:** `<table class="pos-cart-table">` con `<caption>`, `<th scope="col">` y clase `.num` (`font-variant-numeric: tabular-nums`).
- **Regiones `aria-live`:** `polite` para totales/estado del carrito y `assertive` (`role="alert"`) para bloqueo `$ 0` y errores de cobro.

## 3. Impacto en `source_of_truth.md`
- Ninguno: respeta todas las invariantes (`INV-DB-01..03`, `INV-MONEY-01..02`, `INV-PERF-01`, `INV-SEC-01`) y el stack definido en `source_of_truth.md`.
