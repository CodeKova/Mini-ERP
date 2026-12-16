# Tareas: Rediseño de Módulos Operativos Web UI (`web-ui-modulos-operativos`)

## Must-Be-True

- `src/domain/money.rs` y `src/web/templates.rs` formatean `Centavos`, `BasisPoints` y `MiliUnidades` en formato argentino (`ars`, `pct_bp`, `mili`) y parsean entradas decimales usando exclusivamente `rust_decimal` (sin `f32`/`f64`), preservando 100% de compatibilidad con campos enteros (`*_centavos`, `*_bp`, `*_mili`) en APIs JSON y formularios existentes.
- `static/app.css` y `static/ui-shortcuts.js` aplican tablas compactas (`.data-table--compact`), layout `.pos-split`, contraste WCAG 2.2 AA (`>= 4.5:1`) y atajos `F2`/`F4`/`F8`/`F9`/`Esc` inmunes a ráfagas del lector USB HID (`static/busqueda-hid.js`).
- `templates/pos/panel.html` organiza el mostrador en dos columnas (`pos-split`) y `templates/caja/panel.html` muestra jerarquía condicional según exista o no un `Turno de Caja` abierto (ocultando movimientos y `Arqueo Ciego` si está cerrado).
- `templates/caja/devoluciones.html` y `static/devoluciones.js` proveen un formulario operativo completo para `EFECTIVO_CAJA`, `REDUCCION_CC` y `CAMBIO` conectado a `POST /caja/devoluciones` con `idempotency_key` UUIDv4.
- Toda operación crítica o masiva (`Arqueo Ciego`, `Devolución`, `Remarcador Masivo`, `Puente CSV`) exige confirmación vía `modal_dialog` accesible y deshabilita el botón de envío durante la petición en vuelo.

## Tasks

- [x] **1. Formateadores argentinos, filtros MiniJinja y parseo dual en el borde HTTP**
  - Agregar `formatear_centavos_ars`, `formatear_bp_ar` y `formatear_mili_ar` en `src/domain/money.rs` con pruebas unitarias (negativos, miles, decimales).
  - Registrar filtros `ars`, `pct_bp` y `mili` en `src/web/templates.rs`.
  - Extender `src/web/caja_routes.rs` (`AbrirTurnoRequest`, `MovimientoCajaRequest`, `CerrarTurnoRequest`) y `src/web/remarcador_routes.rs` (`PreviewRemarcadorPayload`, `ConfirmarRemarcadorPayload`) para aceptar `*_pesos` / `*_pct` además de `*_centavos` / `*_bp`, rechazando formatos ambiguos con `422`.
  - Verify: `cargo test domain::money && cargo test web::templates`

- [x] **2. Estilos `/professional` de densidad compacta y controlador unificado `ui-shortcuts.js`**
  - Agregar en `static/app.css` estilos para `.data-table--compact`, `.pos-split`, `.kbd-legend`, `.card-header-actions` y estados `hx-disabled-elt` / `:disabled`.
  - Crear `static/ui-shortcuts.js` con manejo unificado de `F2`/`F4`/`F8`/`F9`/`Esc`, gestión accesible de `<dialog class="modal">` (`data-modal-open`, `data-modal-close`, `data-modal-confirm`) y coordinación con `static/busqueda-hid.js` (`window.__erpHidCapturing`) para bloquear envíos accidentales durante escaneos HID.
  - Registrar `/static/ui-shortcuts.js` en `src/web/routes.rs` e incluirlo en `templates/base.html`.
  - Verify: `node --test tests/js/busqueda-hid.test.js && cargo test web::routes::tests`

- [x] **3. Rediseñar Mostrador POS (`pos/`) y Panel de Caja + Arqueo (`caja/panel.html`, `caja/arqueo.html`)**
  - Actualizar `templates/pos/panel.html`, `templates/pos/buscar_resultados.html` y `static/pedidos-pos.js` con diseño `.pos-split` en dos columnas, tabla compacta, importes ARS y envío con `F9`.
  - Actualizar `templates/caja/panel.html` con renderizado condicional (`{% if turno %}`), `kpi_card` de turno, `turno_id` pre-cargado en movimientos, cola de `Pedido POS` con totales ARS y confirmación `modal_dialog` para `Arqueo Ciego`.
  - Actualizar `templates/caja/arqueo.html` con `kpi_card` semánticos y tabla compacta en ARS.
  - Verify: `cargo test caja && cargo test pedidos_pos`

- [x] **4. Rediseñar Compras, Proveedores y Catálogo (`admin/compras.html`, `proveedores.html`, `categorias.html`, `codigos.html`)**
  - Migrar tablas a `.data-table--compact`, formatear importes en ARS y porcentajes con `pct_bp`, y aplicar badges semánticos por estado de factura.
  - Actualizar `static/compras.js` para ingresar montos en pesos y porcentajes en `%` convirtiendo con helper entero de string (sin `parseFloat`) antes de enviar JSON, agregando atajos `F2`/`F8`/`F9`/`Esc` y protección anti-doble envío.
  - Verify: `cargo test compras`

- [x] **5. Rediseñar Cuentas Corrientes, Devoluciones completas, Remarcador Masivo y CSV**
  - Actualizar `templates/caja/cuentas_corrientes.html` y `templates/caja/clientes.html` con `.data-table--compact`, importes ARS y badge de utilización de límite.
  - Reemplazar el placeholder `templates/caja/devoluciones.html` y crear `static/devoluciones.js` (servido en `src/web/routes.rs`) con formulario completo para `EFECTIVO_CAJA`, `REDUCCION_CC` y `CAMBIO`, PIN supervisor condicional, `modal_dialog` y feedback `aria-live="polite"`.
  - Actualizar `templates/admin/remarcador.html`, `templates/admin/remarcador_preview.html` y `templates/admin/csv.html` con entrada porcentual legible (`porcentaje_pct`), tabla preview en ARS, confirmación `modal_dialog` y `hx-disabled-elt`.
  - Verify: `cargo test cuentas_corrientes && cargo test remarcador_csv`

- [x] **6. Cablear pasos BDD, ejecutar auditoría `/web-design-guidelines` y validar corpus**
  - Implementar los nuevos pasos Gherkin en `tests/steps/web_ui_steps.rs` y validar todos los escenarios de `web-ui-modulos-operativos.feature`.
  - Ejecutar auditoría `/web-design-guidelines` sobre las vistas operativas modificadas (contraste `>= 4.5:1`, foco visible, etiquetas, `aria-live`, estados vacíos/error).
  - Verify: `cargo test && cargo clippy --all-targets -- -D warnings && npx unchained check-invariants`
