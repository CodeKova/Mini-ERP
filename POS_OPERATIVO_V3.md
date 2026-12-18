# POS Operativo v3.0 — Fuente de Verdad Funcional, UX y Técnica (`POS_OPERATIVO_V3.md`)

> **Documento Fuente de Verdad (Pre-Roadmap & Referencia Viva v3.0)**\
> **Proyecto:** Mini-ERP (`erp-mini`) — Evolución Operativa sobre v2.0 Blueprint Técnico\
> **Estado:** Decisiones congeladas tras entrevista (`1A`, `2` por análisis de `catalogo.csv`, `3A`, `4A`, `5A`, `6A`)\
> **Metodología:** Unchained (`/spec-roadmap` → `/spec-propose` → `/spec-apply` → `/spec-verify`) · **Modern Web Guidance**

---

## 1. Propósito, Diagnóstico Auditado y Alcance

Este documento consolida el rediseño operativo integral de **Mini-ERP** para eliminar fricciones reales detectadas en mostrador y administración, preservando intactas las invariantes del núcleo (`INV-DB-*`, `INV-MONEY-*`, `INV-PERF-*`, `INV-SEC-*`) y el stack **Rust + Axum + MiniJinja + HTMX 2.0.4 local + Islas JS Vanilla** sobre LAN offline-first.

### 1.1 Diagnóstico Auditado sobre Código y Catálogo Real

1. **Mutaciones UI que no actualizan la página:**
   - [templates/caja/panel.html](templates/caja/panel.html) (`abrir`, `cerrar`, `movimientos`) apunta con HTMX a `#caja-feedback`, pero [src/web/caja_routes.rs](src/web/caja_routes.rs) devuelve JSON crudo en lugar de actualizar el estado del turno o emitir `HX-Refresh: true` / fragmentos OOB.
   - [templates/admin/tokens.html](templates/admin/tokens.html) y [src/web/tokens_routes.rs](src/web/tokens_routes.rs) mezclan `POST` tradicional sin actualización reactiva uniforme.
   - [templates/admin/sistema.html](templates/admin/sistema.html), [templates/admin/codigos.html](templates/admin/codigos.html) y [templates/admin/categorias.html](templates/admin/categorias.html) tienen acciones cuyos formularios o `<dialog>` devuelven JSON o redirigen sin refrescar de forma reactiva la fila/tabla afectada ni cerrar el diálogo tras confirmar.
2. **Fuga de unidades internas de backend (`Mili-unidad`, `ctvs`, `Basis Points`):**
   - [templates/pos/panel.html](templates/pos/panel.html), [static/busqueda-hid.js](static/busqueda-hid.js), [templates/admin/alertas.html](templates/admin/alertas.html), [templates/admin/dashboard_kpis.html](templates/admin/dashboard_kpis.html) y [templates/admin/csv.html](templates/admin/csv.html) exponen términos y escalas internas (`1000 Mili-unidad`, `739000 ctvs`, `Stock (mili-u)`, `Monto (centavos)`, `Descuento (Basis Points)`).
3. **Mostrador POS inutilizable en hora pico:**
   - El panel derecho de [templates/pos/panel.html](templates/pos/panel.html) exige ingresar manualmente `Producto ID`, `Cantidad (Mili-unidad)` y `Descuento (Basis Points)`.
   - El carrito (`#pos-carrito-lista`) es una lista plana no editable.
   - `Confirmar Cobro (F4)` (`#pos-cobrar-directo-btn`) no tiene manejador conectado a `POST /caja/ventas`; solo funciona el envío a cola `POST /pos/pedidos`.
   - No existe selector de medio de pago con cálculo de recargos/descuentos ni cálculo de vuelto.
4. **Hallazgos verificados en el catálogo real (`catalogo.csv`, 47.592 filas, delimitador `;`):**
   - Distribución de `unidad_medida` (todas importadas inicialmente con `permite_fraccion = 0`): `UN` (30.120), `GR` (7.509 — artículos envasados cuyo peso figura en el nombre), `ML` (6.223), `KG` (2.468 — mezcla de productos pesables a granel como `1804 LONG CALAB x KG` o `ACELGA GRANEL` junto con bolsas cerradas), `LT` (966), `PACK` (243), `MT` (63).
   - **592 productos tienen `precio_venta == 0.00`**, causa directa de los errores con carritos en `$ 0`.
   - **1.722 filas usan códigos EAN-13 con prefijo `2x...`** (etiquetas de balanza / PLU), cuyo parseo automático de peso/importe se planifica en `next`.

---

## 2. Decisiones Congeladas (`D1`–`D6`)

### `D1` — Reactividad SSR/HTMX en Toda la Interfaz (Cero JSON Crudo en Pantalla)

* **Regla única de negociación:** Todo endpoint mutador llamado desde la UI inspecciona `HX-Request: true` (y/o `Accept: text/html`):
  * **Si es petición HTMX (`HX-Request: true`):** devuelve HTML semántico (fragmento actualizado + `hx-swap-oob` para tablas/badges/KPIs afectados) o cabecera `HX-Refresh: true` cuando cambia el layout completo de la vista (ej. abrir o cerrar `Turno de Caja` en `/caja/panel` y `/pos/panel`), junto con cabecera `HX-Trigger` para cerrar `<dialog>` activos y anunciar feedback en `aria-live`.
  * **Si es petición API (`!HX-Request`):** conserva intacto su contrato `application/json` y códigos HTTP (`200`/`201`/`409`/`422`/`503`).
* **Cobertura obligatoria:** `/caja/turnos/abrir`, `/caja/turnos/cerrar`, `/caja/turnos/movimientos`, `/admin/tokens`, `/admin/tokens/{id}/revocar`, `/admin/sistema/*`, `/admin/codigos/*`, `/admin/productos/*`, `/admin/alertas/*`, `/admin/categorias/*`.

### `D2` — Unidades Humanas en Toda la UI (Cero `Mili-unidad`, `ctvs`, `Basis Points`)

El dominio Rust y SQLite conserva `INV-MONEY-01` sin cambios (`Centavos(i64)`, `BasisPoints(i64)`, `MiliUnidades(i64)`). En **toda** la capa de presentación (templates MiniJinja, JS Vanilla, alertas y comprobantes):

| Concepto | Almacenamiento Interno | Visualización y Entrada en UI |
| :--- | :--- | :--- |
| **Producto por unidad (`permite_fraccion = 0`)** | `MiliUnidades(i64)` (`1000` = `1`) | **Unidades enteras (`UN`)** (`mili / 1000`, ej. `1 UN`, `3 UN`, nunca `1,000` ni `1000 Mili-unidad`). |
| **Producto por peso (`permite_fraccion = 1`)** | `MiliUnidades(i64)` (`1` = `1 g`, `1000` = `1 kg`), precio `$/kg` | **Gramos (`g`)** en buscador, carrito, stock, alertas y comprobante (ej. `350 g` sobre `$ 4.000,00/kg` = `$ 1.400,00`). Aprovecha `1 MiliUnidad = 1 gramo` sin alterar `calcular_importe_neto`. |
| **Dinero** | `Centavos(i64)` | **Pesos ARS (`$ 1.250,00`)** vía filtro `| ars` y `ErpUi.formatCentavosArs`. Nunca centavos crudos ni `ctvs`. |
| **Porcentajes / Tasas** | `BasisPoints(i64)` (`500` = `5 %`) | **Porcentaje (`%`)** con coma decimal (ej. `5 %`, `12,50 %`). Nunca `Basis Points`. |

### `D3` — Catálogo Configurable de Medios de Pago y Costos (`%` + `$` Fijo) — Decisión `1A`

* **Tabla `medios_pago` (`migrations/0012_medios_pago_costos.sql`):**
  * `id INTEGER PRIMARY KEY`
  * `codigo TEXT NOT NULL UNIQUE`
  * `nombre TEXT NOT NULL`
  * `tipo_base TEXT NOT NULL CHECK (tipo_base IN ('EFECTIVO', 'TARJETA', 'TRANSFERENCIA', 'CUENTA_CORRIENTE'))`
  * `recargo_bp INTEGER NOT NULL DEFAULT 0` (permite valores positivos para recargo y negativos para descuento por medio, ej. `-500` = `-5 %`)
  * `costo_fijo_centavos INTEGER NOT NULL DEFAULT 0 CHECK (costo_fijo_centavos >= 0)`
  * `cuotas INTEGER CHECK (cuotas IS NULL OR cuotas >= 1)`
  * `requiere_cuenta_transferencia INTEGER NOT NULL DEFAULT 0 CHECK (requiere_cuenta_transferencia IN (0, 1))`
  * `requiere_cliente INTEGER NOT NULL DEFAULT 0 CHECK (requiere_cliente IN (0, 1))`
  * `activo INTEGER NOT NULL DEFAULT 1 CHECK (activo IN (0, 1))`
  * `orden INTEGER NOT NULL DEFAULT 0`
* **Seed idempotente inicial:** Efectivo (`0 %`), Débito (`0 %`), Transferencia/QR (`0 %`), Crédito 1 cuota (`0 %` por defecto con advertencia legal Ley 25.065 Art. 37 inc. c y Res. 51/2017), Crédito 3 cuotas, Crédito 6 cuotas, Cuenta Corriente.
* **Cálculo y persistencia inmutable (`INV-MONEY-01` / `INV-MONEY-02`):**
  * En cada línea de `venta_pagos` se persiste `medio_pago_id`, `recargo_bp`, `costo_fijo_centavos` y `recargo_centavos` calculados exclusivamente en backend con `i64` + `rust_decimal` (`RoundingStrategy::MidpointAwayFromZero`).
  * En `ventas` se registra el desglose: `subtotal_neto_centavos`, `recargo_total_centavos` y `total_centavos` (`subtotal_neto + recargo_total`).
  * Todo costo/recargo (`%` y/o `$` fijo) del medio elegido se muestra en tiempo real en el resumen del POS, suma al **Total a cobrar** y queda impreso en el comprobante.

### `D4` — Rediseño Integral del Mostrador POS (`/pos/panel`) — Decisión `3A`

Terminal operativa pensada para un cajero en hora pico que **no puede cambiar de módulo** mientras escanea y cobra:

```text
+-------------------------------------------------------------------------------------------+
| MOSTRADOR POS   [● Turno #3 Abierto]  [Abrir/Cerrar Turno F8 (<dialog>)]  [+ Mov. Caja]   |
+---------------------------------------------------+---------------------------------------+
| 1. BUSCADOR / ESCÁNER USB HID (Foco fijo · F2)    | 3. RESUMEN Y COBRO DIRECTO            |
| <search> [ Escanear código o escribir nombre... ] |                                       |
| (Resultados: Nombre | Precio $ | Stock UN o g)    |  Subtotal carrito        $ 18.324,00  |
| Enter / clic agrega directo al carrito            |  Descuento (%) [ 0 ] %      -$  0,00  |
+---------------------------------------------------+---------------------------------------+
| 2. CARRITO EN VIVO (2 ítems)        [Vaciar F9]   |  MEDIO DE PAGO (radios visibles):     |
| ------------------------------------------------- |  (•) Efectivo          (sin costo)    |
| Producto         | Cant. (UN/g) | P.Unit | Subt.  |  ( ) Débito            (+0 %)         |
| Raid 360cc       | [-] [ 1 ] [+] | $7.390 | $7.390|  ( ) Transferencia/QR  (+X % / +$...) |
| Old Spice 50g    | [-] [ 2 ] [+] |$10.934 |$21.868|  ( ) Crédito 1/3/6 c.  (+X % / +$...) |
| Pan lactal (peso)| [ 350 ] g     |$4.000/kg|$1.400|  ( ) Cuenta Corriente (cliente)       |
|  * Precio unitario bloqueado (solo lectura)       |  [+ Combinar otro medio de pago]      |
|  * Botón [×] por fila para quitar ítem            | ------------------------------------- |
|  * Re-escaneo: +1 UN (o enfoca g si es por peso)  |  Costo medio (% + $)       +$ ...    |
|                                                   |  TOTAL A COBRAR           $ XX.XXX,XX |
|                                                   |  [Paga con: $____] → Vuelto: $ ...    |
|                                                   |                                       |
|                                                   |  [ CONFIRMAR COBRO (F4) — Venta ya ]  |
|                                                   |  [Enviar a Cola (F6)] (secundario)    |
+---------------------------------------------------+---------------------------------------+
```

* **Operación sin salir de `/pos/panel`:** Abrir/Cerrar Turno (`F8`, con Arqueo Ciego) y Movimiento rápido de Caja abren en `<dialog>` nativos sobre el POS y actualizan el estado del turno sin borrar el carrito en memoria.
* **Carrito editable en vivo (precio bloqueado):** El cajero puede modificar cantidades (`[-]` / input numérico / `[+]` en `UN` o en `g` para pesables) y eliminar filas (`[×]`), nunca modificar el precio unitario.
* **Cobro directo en 1 clic / `F4`:** Seleccionar un medio de pago con `<input type="radio">` visible (o atajo) actualiza inmediatamente el costo `%` + `$` fijo y el **Total a cobrar**. `Confirmar Cobro (F4)` ejecuta `POST /caja/ventas` con `idempotency_key` UUIDv4, limpia el carrito, muestra vuelto + opción de comprobante `@media print`, y devuelve el foco al escáner (`F2`).
* **Cola POS (`F6`) secundaria:** Permanece disponible en un botón secundario discreto para comercios con mostrador + caja separados.

### `D5` — Bloqueo Estricto de Carritos y Artículos en `$ 0` — Decisión `4A`

* **Carrito vacío o total `<= $ 0`:** El botón `Confirmar Cobro (F4)` permanece deshabilitado y el backend rechaza `POST /caja/ventas` con `422 Unprocessable Entity`.
* **Producto con `precio_venta_centavos <= 0`:** Al intentar escanearlo o seleccionarlo en el POS, no se habilita el cobro ni se corrompe el carrito: se muestra alerta clara en la región `aria-live` (*"Producto sin precio cargado — asignar precio en Catálogo antes de vender"*).

### `D6` — Panel Admin Interactivo de Catálogo + Códigos en Tiempo Real (`/admin/codigos`) — Decisión `5A`

* **Actualización en vivo vía HTMX (sin recargar página):**
  * **Búsqueda en vivo** (`hx-get` debounced + soporte lector USB HID).
  * **Alta rápida de producto + código inicial** desde `<dialog>` o formulario inline en `/admin/codigos`.
  * **Edición en tiempo real de características del producto:** `nombre`, `precio_venta` (`$`), modalidad **`Por Unidad (UN)`** vs **`Por Peso (g · precio $/kg)`** (actualiza `permite_fraccion` y `unidad_medida`), `stock` (en `UN` o `g`), `stock_minimo`, `categoría` (rubro/marca) y estado `Activo/Inactivo`.
  * **Gestión de códigos múltiples por producto:** asociar nuevos `SKU`/`EAN13`/`OTRO`, editar o desvincular códigos existentes con actualización atómica de `productos_fts` y re-render inmediato de la fila.
  * **Administración de Medios de Pago:** panel/sección en Admin para crear, activar/desactivar y ajustar `recargo_bp` (`%`) y `costo_fijo_centavos` (`$`) de cada medio de pago en tiempo real.

---

## 3. Estándares Modern Web Guidance y Preservación de Invariantes

* **Modern Web Guidance aplicados:**
  * `<search>` para buscadores en `/pos/panel` y `/admin/codigos`.
  * `<dialog>` nativo con `showModal()`, `::backdrop`, `overscroll-behavior: contain`, sin `role="dialog"`/`aria-modal` redundantes y con cierre automático por evento HTMX en éxito.
  * `<input type="radio">` visibles dentro de `<fieldset>`/`<legend>` para selección de medios de pago (`2–6` opciones frecuentes).
  * Tablas semánticas (`<th scope="col|row">`, `<caption>`, `tabular-nums`) para el carrito editable y el catálogo Admin.
  * Regiones `aria-live` centralizadas (`polite` para estado/totales, `assertive` / `role="alert"` para errores bloqueantes o precio `$ 0`).
* **Invariantes intactas:**
  * `INV-DB-01` / `INV-DB-02` / `INV-DB-03`: SQLite WAL + `synchronous = FULL`, `DbWriter` único con `BEGIN IMMEDIATE`, `idempotency_key` UUIDv4 único.
  * `INV-MONEY-01` / `INV-MONEY-02`: cero `f32`/`f64`, enteros `i64` + `rust_decimal` con `MidpointAwayFromZero`.
  * `INV-PERF-01` / `INV-SEC-01`: desnormalización atómica, RBAC `ADMIN`/`CAJA`, topes de descuento y PIN Supervisor `Argon2id` validados siempre en backend.

---

## 4. Secuencia de Roadmap v3.0 (Horizontes Unchained)

### Horizonte `now` (Incremento Activo — Alcance Cerrado)

1. **`ux-reactividad-htmx-y-unidades-humanas`** *(Sin dependencias)*
   * Negociación HTMX vs JSON en todas las mutaciones UI (`caja_routes`, `tokens_routes`, `sistema_routes`, `catalogo_routes`) + cierre de `<dialog>` y refresh parcial/OOB.
   * Eliminación total de `Mili-unidad`, `centavos`/`ctvs` y `Basis Points` en UI: `UN` enteras para `permite_fraccion = 0`, `g` para `permite_fraccion = 1`, `$` ARS y `%`.
2. **`medios-pago-costos-configurables`** *(Depende de: `ux-reactividad-htmx-y-unidades-humanas`)*
   * Migración `0012_medios_pago_costos.sql` (`medios_pago` + columnas de desglose en `ventas`/`venta_pagos`).
   * Motor de cálculo entero/Half-Up en `domain/ventas.rs` + CRUD en vivo para `ADMIN`.
3. **`pos-mostrador-operativo-y-cobro-directo`** *(Depende de: `ux-reactividad-htmx-y-unidades-humanas`, `medios-pago-costos-configurables`)*
   * Rediseño completo de `/pos/panel` + `busqueda-hid.js` + `pedidos-pos.js`: carrito editable en vivo (precio bloqueado), medios de pago visibles con costos en vivo, vuelto, `Confirmar Cobro (F4)` directo a `POST /caja/ventas`, bloqueo `$ 0` y modales de turno/movimientos sin perder carrito.
4. **`admin-catalogo-codigos-tiempo-real`** *(Depende de: `ux-reactividad-htmx-y-unidades-humanas`)*
   * Rediseño interactivo de `/admin/codigos` con alta rápida, edición en tiempo real de producto (`nombre`, `precio`, `UN`/`g`, `stock`, `categoría`, `activo`) y gestión en vivo de códigos con sincronización atómica de `productos_fts`.

### Horizonte `next` (Próximo Incremento — Con `Open Questions`)

5. **`pos-codigos-balanza-ean13`**
   * Parseo automático de códigos EAN-13 de balanza (`2x...`, 1.722 filas detectadas en `catalogo.csv`) para extraer PLU y peso/importe en el lector HID.
   * `OQ-V3-01`: Formato exacto configurado en la balanza del comercio (`20PPPPIIIIIIV` por importe vs `20PPPPGGGGGGV` por gramos).
6. **`pos-atajos-cliente-rapido-y-ticket-postcobro`**
   * Alta rápida de cliente CC desde el modal de cobro POS y cierre automático del resumen post-cobro al iniciar un nuevo escaneo HID.
   * `OQ-V3-02`: Confirmar si el ticket post-cobro debe auto-abrir diálogo de impresión o requerir atajo explícito.

### Horizonte `future` (Solo Intención — Prohibido Especificar `.feature`)

* Listas de precios diferenciadas, exportación de resúmenes CC por WhatsApp/PDF, facturación electrónica desacoplada ARCA WSFEv1 y telemetría LAN multi-terminal.

---

## 5. Criterios de Aceptación y Definition of Done (v3.0)

1. **Backend & BDD:** `cargo test` en verde (sobre disco real en `TempDir`) y `cargo clippy --all-targets -- -D warnings` sin advertencias.
2. **Islas JS & Hardware HID:** `node --test tests/js/*.test.js` cubriendo carrito editable, formato `UN`/`g`, bloqueo `$ 0` y cálculos de medios de pago.
3. **Gobernanza Unchained:** `npx unchained check-invariants`, `npx unchained lint specs-workspace/specs --corpus` y `npx unchained doctor` en verde.
4. **Calidad UX & Modern Web Guidance:** Cero cadenas `Mili-unidad`, `ctvs` o `Basis Points` en vistas HTML/JS, cero respuestas JSON crudas en acciones HTMX de usuario, contraste WCAG 2.2 AA y operación completa del POS por teclado/escáner.
