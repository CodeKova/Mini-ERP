# Diseño Técnico y Guía `/professional`: Módulos Operativos (`web-ui-modulos-operativos`)

## 1. Guía de Diseño `/professional`

### Contexto y objetivos
Unificar los cinco módulos operativos (`POS + FTS5/HID`, `Caja/Turnos/Arqueo Ciego`, `Compras/Proveedores`, `Cuentas Corrientes/Devoluciones` y `Remarcador Masivo/CSV`) bajo una interfaz compacta, legible en moneda argentina, operable `keyboard-first` sin colisionar con lectores USB HID y protegida mediante confirmaciones accesibles.

### Tokens de diseño y fundamentos
- **Marca (Electronics shop):** reutiliza `static/app.css` sin valores crudos ad-hoc:
  - Colores semánticos: `--color-primary: #FECE14`, `--color-secondary: #000000`, `--color-success: #16A34A`, `--color-warning: #D97706`, `--color-danger: #DC2626`, `--color-surface: #FFFFFF`, `--color-text: #111827`.
  - Tipografía: `Poppins` para interfaz y títulos; `IBM Plex Mono` con `font-variant-numeric: tabular-nums` (`.num`, `.mono`) para precios, códigos, cantidades e IDs.
  - Escala de espaciado: `4px / 8px / 12px / 16px / 24px / 32px`.

### Reglas a nivel de componente
- **Tablas compactas (`.data-table--compact`):** padding vertical reducido (`6px 10px`), encabezados en mayúsculas sutiles o peso `600`, alineación derecha en columnas `.num`, uso obligatorio de `.table-wrap` para scroll horizontal seguro y estado vacío explícito (`.empty-state`).
- **Layout POS Split (`.pos-split`):** grilla de 2 columnas en desktop (`minmax(0, 1.4fr) minmax(320px, 1fr)`), apilada a 1 columna en `< 960px`; izquierda para buscador HID + resultados compactos + carrito editable; derecha fija/prioritaria para resumen del `Pedido POS`, total en ARS y botón primario (`F9`).
- **Panel de Caja condicional:** con turno cerrado solo renderiza la tarjeta de *Abrir Turno*; con turno abierto renderiza `kpi_card` de resumen del turno, *Cola de Pedidos POS*, *Movimiento de Caja* (con `turno_id` oculto pre-cargado) y *Arqueo Ciego* protegido por `<dialog class="modal">`.
- **Modales accesibles (`modal_dialog`):** `<dialog class="modal" aria-labelledby="...">` con foco inicial en botón seguro (`Cancelar`), cierre con `Esc`, confirmación explícita con `data-modal-confirm` y estados `default`, `hover`, `focus-visible`, `active`, `disabled`, `loading` (`.htmx-request` / `hx-disabled-elt`) y `error` (`aria-invalid="true"` + `.field-error`).
- **Leyenda de atajos (`.kbd-legend`):** barra compacta visible en cada módulo operativo mostrando solo los atajos activos del contexto (`F2`, `F4`, `F8`, `F9`, `Esc`).

### Requisitos de accesibilidad y criterios verificables
- Contraste mínimo **WCAG 2.2 AA (`>= 4.5:1`)** en texto, badges semánticos y botones.
- Todo control interactivo debe exhibir anillo `:focus-visible` visible de alto contraste.
- Regiones de respuesta asíncrona (`#pos-feedback`, `#caja-feedback`, `#compra-feedback`, `#devolucion-feedback`, `#remarcador-preview-resultado`) deben incluir `aria-live="polite"`.
- Navegación `keyboard-first` completa con `Tab` + `F2`/`F4`/`F8`/`F9`/`Esc` sin trampas de foco.

### Estándares de contenido y tono
- Tono `es-AR` conciso, directo y libre de jerga técnica interna:
  - Etiqueta preferida: `Monto ($)` en lugar de `Monto (centavos)`; `Porcentaje (%)` en lugar de `Basis Points`; `Cantidad` en lugar de `Mili-unidad`.
  - Error claro: `"Formato numérico inválido: usá punto o coma decimal, no ambos."`
  - Confirmación crítica: `"Confirmar Arqueo Ciego"` / `"¿Confirmás cerrar el turno #12 con el conteo físico ingresado? Esta acción es definitiva."`

### Antipatrones e implementaciones prohibidas
- **Regla (`must`):** Los módulos deben mostrar importes en pesos (`$ 1.250,00`) y porcentajes (`10,50 %`) formateados desde `i64`. **Prohibido:** renderizar `125000 centavos` o `1050 bp` crudos en tablas operativas.
- **Regla (`must`):** Los atajos globales deben usar teclas de función sin modificadores (`F2`, `F4`, `F8`, `F9`, `Esc`). **Prohibido:** usar atajos de una letra (`/`, `n`, `c`) que puedan dispararse durante una ráfaga HID.
- **Regla (`must`):** Todo parseo decimal en servidor debe usar `rust_decimal` (`src/domain/money.rs`). **Prohibido:** `f32`, `f64`, `parse::<f64>()` o `parseFloat()` para calcular importes a persistir.
- **Regla (`must`):** Las operaciones destructivas o masivas (*Arqueo Ciego*, *Devolución*, *Remarcador Masivo*, *Importación CSV*) deben exigir confirmación en `modal_dialog`. **Prohibido:** enviar el formulario directamente al primer `Enter` o clic.

### Checklist de QA
- [ ] Cero referencias externas (CDNs) y cero reglas CSS duplicadas.
- [ ] Tablas operativas dentro de `.table-wrap` con `.data-table--compact` y `.num` alineado.
- [ ] Filtros MiniJinja `ars`, `pct_bp`, `mili` aplicados en todas las vistas operativas.
- [ ] Contratos JSON existentes (`*_centavos`, `*_bp`, `*_mili`) 100% retrocompatibles.
- [ ] Contraste `>= 4.5:1`, `aria-live="polite"`, `aria-invalid` y cierre modal con `Esc`.

---

## 2. Arquitectura Técnica y Contratos

### Formateo y Parseo Monetario (`src/domain/money.rs` + `src/web/templates.rs`)
- **Nuevos formateadores puros en `src/domain/money.rs` (sin `float`):**
  - `formatear_centavos_ars(Centavos) -> String`: formatea con separador de miles `.` y decimal `,` (ej. `125050 -> "$ 1.250,50"`, `-500 -> "-$ 5,00"`).
  - `formatear_bp_ar(BasisPoints) -> String`: ej. `1050 -> "10,50 %"`, `-500 -> "-5,00 %"`.
  - `formatear_mili_ar(MiliUnidades) -> String`: ej. `1500 -> "1,500"`.
- **Filtros MiniJinja en `TemplateEngine::new()`:** `ars`, `pct_bp`, `mili` operando sobre enteros `i64`.
- **Compatibilidad dual en el borde HTTP (`caja_routes.rs`, `remarcador_routes.rs`):**
  - `AbrirTurnoRequest`, `MovimientoCajaRequest`, `CerrarTurnoRequest` aceptan `*_centavos: Option<i64>` o `*_pesos: Option<String>` (parseado con `parsear_decimal_a_centavos`).
  - `PreviewRemarcadorPayload` y `ConfirmarRemarcadorPayload` aceptan `porcentaje_bp: Option<i64>` o `porcentaje_pct: Option<String>` (parseado con `parsear_porcentaje_a_bp`).
  - Si faltan ambos campos o el string decimal es inválido/ambiguo (ej. `"1.250,50"`), responder `422 UNPROCESSABLE_ENTITY` con mensaje claro sin tocar la base.
  - En JS (`compras.js`, `devoluciones.js`, `pedidos-pos.js`), el usuario ingresa decimales en pesos/unidades y un helper entero puro (por manipulación de string sin `parseFloat`) convierte a centavos/mili-unidades/bp antes de enviar JSON al endpoint existente.

### Controlador Unificado de Atajos y Modales (`static/ui-shortcuts.js`)
- Registrado en `src/web/routes.rs` (`/static/ui-shortcuts.js`) e incluido en `templates/base.html`.
- Lee atributos declarativos en el DOM (`data-shortcut-f2`, `data-shortcut-f4`, `data-shortcut-f8`, `data-shortcut-f9`) y gestiona `<dialog class="modal">` (`data-modal-open`, `data-modal-close`, `data-modal-confirm`).
- Coordina con `static/busqueda-hid.js` mediante bandera compartida (`window.__erpHidCapturing`): si una ráfaga HID está activa, suprime `F9`/submit accidental.

### Rediseño por Módulo
1. **POS (`templates/pos/panel.html`, `pos/buscar_resultados.html`, `static/pedidos-pos.js`):** layout `.pos-split`, tabla compacta de resultados con precio ARS y stock formateado, carrito tabular editable con total en ARS y envío `F9`.
2. **Caja y Arqueo (`templates/caja/panel.html`, `caja/arqueo.html`):** vista condicional por `{% if turno %}`, `kpi_card` de turno/arqueo, tabla de cola POS con totales ARS, `turno_id` pre-cargado y modal de confirmación para *Arqueo Ciego*.
3. **Compras y Catálogo (`templates/admin/compras.html`, `proveedores.html`, `categorias.html`, `codigos.html`, `static/compras.js`):** tabla compacta de facturas con badges por estado (`PENDIENTE`, `PAGADA`, `ANULADA`), inputs en pesos/% con parseo entero exacto en string, leyenda `F2`/`F8`/`F9`/`Esc`.
4. **Cuentas Corrientes y Devoluciones (`templates/caja/cuentas_corrientes.html`, `clientes.html`, `devoluciones.html`, `static/devoluciones.js`):** importes ARS y badge de utilización de crédito; formulario completo en `devoluciones.html` para `EFECTIVO_CAJA`, `REDUCCION_CC` y `CAMBIO` conectado a `POST /caja/devoluciones` con `idempotency_key` UUIDv4, PIN supervisor condicional y `modal_dialog`.
5. **Remarcador Masivo y CSV (`templates/admin/remarcador.html`, `remarcador_preview.html`, `csv.html`):** input en `%` (`porcentaje_pct`), tabla preview compacta en ARS, aplicación con `modal_dialog` + `hx-disabled-elt`, y `modal_dialog` previo a importar catálogo CSV.

---

## 3. Example Mapping (Tier 3)

| Regla | Ejemplo Positivo | Caso Límite / Negativo |
|---|---|---|
| Formato y parseo exacto (`INV-MONEY-01/02`) | `"1250,50"` -> `125050` centavos (`"$ 1.250,50"`). | `"1.250,50"` (mixto punto+coma) o `""` -> `422` sin persistir. |
| Jerarquía POS y Caja condicional | Sin turno: solo *Abrir Turno*; con turno: KPIs + Cola + Movimientos + Cierre. | Intentar enviar `Movimiento` sin turno abierto sigue rechazado en backend. |
| Atajos `keyboard-first` inmunes a HID | Ráfaga EAN13 rápida (`<65ms`) captura código sin disparar atajos. | Si `capturing === true`, `F9` no envía el formulario prematuramente. |
| Devoluciones completas (`POST /caja/devoluciones`) | Modalidad `CAMBIO` con ítems devueltos + reemplazo + confirmación modal. | `REDUCCION_CC` sin `boleta_id` o `CAMBIO` sin ítems de reemplazo muestra error accesible. |
| Confirmación modal y anti-doble envío | Remarcador Masivo abre `modal_dialog` resumen antes de confirmar. | Botón submit deshabilitado durante vuelo HTMX/`fetch` evita envíos duplicados. |
