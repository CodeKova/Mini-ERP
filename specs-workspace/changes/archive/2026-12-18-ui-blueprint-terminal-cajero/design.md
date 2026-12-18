# Diseño Técnico: `ui-blueprint-terminal-cajero`

## 1. Decisiones de Entrevista Autónoma (`1A 2A 3A 4A 5A`)

| # | Categoría | Pregunta | Opción Elegida | Justificación |
| :--- | :--- | :--- | :--- | :--- |
| 1 | Arquitectura / UX | ¿Cómo se unifican `/pos/panel`, `/caja/panel`, `/caja/cuentas-corrientes` y `/caja/devoluciones`? | **1A:** Mantener las 4 rutas SSR/HTMX sobre `templates/partials/shell.html` con navegación directa (`Alt + 1..5`) y layout Blueprint (`docs/design/blueprint-caja.html`). | Preserva rutas HTTP y tests BDD existentes sin introducir router SPA ni romper HTMX. |
| 2 | Hardware HID / Contratos | ¿Qué contrato de atajos se adopta entre vistas legacy (`F4` cantidad / `F9` enviar) y `UI.md §4`? | **2A:** Contrato unificado de `UI.md §4` (`F2` buscador, `F4` confirmar cobro, `F6` a cola POS, `F8` turno/arqueo, `F9` limpiar carrito, `Alt+1..5`, `?`, `Esc`) en `static/ui-shortcuts.js` con filtro `< 65 ms`. | Elimina colisiones entre `/pos/panel` y `/caja/panel` y alinea con `blueprint-caja.html`. |
| 3 | Edge Cases / Concurrencia | ¿Cómo responden backend y UI sin Turno de Caja abierto o ante Pedido POS bloqueado (`< 600 s`)? | **3A:** Backend retorna `409 Conflict` atómico; UI deshabilita `F4` con CTA directo a `F8` manteniendo buscador/carrito/`F6`, y resalta locks vencidos (`>= 600 s`) con `:has()` habilitando "Liberar y retomar". | Cumple `UI.md §2.3` e invariantes `INV-DB-02` / `INV-MONEY-01`. |
| 4 | UI Nativa / Rendimiento | ¿Cómo se implementan modales, popovers y actualizaciones SSE? | **4A:** `<dialog>` nativos (`showModal()`, `overscroll-behavior: contain`, `@starting-style`), Popover API (`popover="auto"`) con fallback `@supports not`, y `EventSource` pausado por `Page Visibility`. | Alineado a Google Modern Web Guidance y cero dependencias externas. |
| 5 | Impresión | ¿Cómo se emiten comprobantes imprimibles? | **5A:** Vista/diálogo HTML de Documento Interno con leyenda obligatoria y CSS `@media print` (80mm / A4 vía `window.print()`), sin ESC/POS. | Alineado a `roadmap.md` Non-Goals (`impresion-hibrida-escpos-a4` fuera de alcance). |

## 2. Example Mapping (Reglas, Ejemplos y Casos Negativos)

- **Regla 1 — Terminal Unificada `CAJA` sin fuga de datos `ADMIN`:**
  - *Ejemplo:* Un operador `CAJA` accede a `/pos/panel`, `/caja/panel`, `/caja/cuentas-corrientes` y `/caja/devoluciones` con shell Blueprint, `tabular-nums`, sin costos ni márgenes.
  - *Negativo:* Cualquier intento de acceder a `/admin/*` retorna `403 Forbidden` y los enlaces administrativos no aparecen en el DOM.
- **Regla 2 — Contrato Keyboard-First inmune a USB HID:**
  - *Ejemplo:* Pulsación humana de `F2`, `F4`, `F6`, `F8`, `F9`, `Alt + 1..5`, `?`, `Esc` ejecuta la acción esperada.
  - *Negativo:* Ráfaga HID con intervalo `< 65 ms` (y `Enter` final del escáner) nunca dispara atajos ni cierra `<dialog>` abiertos.
- **Regla 3 — Integridad sin Turno de Caja abierto (`409 Conflict`):**
  - *Ejemplo:* Sin turno abierto, `F4` está deshabilitado con CTA a "Abrir Turno (`F8`)", pero `F2` (buscador) y `F6` (enviar Pedido POS a cola) siguen operativos.
  - *Negativo:* `POST /caja/ventas`, `POST /caja/devoluciones` (`EFECTIVO_CAJA`) o `POST /caja/cuentas-corrientes/movimientos/{id}/revertir` en efectivo sin turno abierto devuelven `409 Conflict` sin mutar stock ni movimientos. (Nota: verificar en `src/web/devoluciones_routes.rs` y `src/web/cc_routes.rs` que `SinTurnoAbierto` mapee exactamente a `409 Conflict` en ambos endpoints).
- **Regla 4 — Concurrencia de Pedidos POS y SSE + Page Visibility:**
  - *Ejemplo:* Tomar un Pedido POS asigna `terminal_lock_id`; al vencer `>= 600 s`, la fila marcada por `:has()` resalta en coral y habilita "Liberar y retomar". El stream `/caja/pedidos/stream` se cierra cuando `document.hidden === true` y se reabre al volver visible.
  - *Negativo:* Dos terminales intentando tomar el mismo Pedido POS dentro de `< 600 s` resulta en `409 Conflict` para la segunda terminal.
- **Regla 5 — `<dialog>` nativos, Arqueo Ciego y `@media print`:**
  - *Ejemplo:* Apertura de turno, Arqueo Ciego (sin mostrar saldo teórico al operador `CAJA`), PIN Supervisor (`Argon2id`) y Documento Interno imprimible (`DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA`) usan `<dialog>` nativo sin `role="dialog"` ni `aria-modal` redundantes, y estilos `@media print` para 80mm / A4.
  - *Negativo:* Un `CAJA` no puede ver el saldo teórico tras cerrar turno ni aplicar descuento `> 5%` sin PIN Supervisor válido.

## 3. Contratos y Archivos Impactados

- **Backend Rust (`src/web/`):**
  - `src/web/devoluciones_routes.rs` y `src/web/cc_routes.rs`: asegurar que `SinTurnoAbierto` retorne `StatusCode::CONFLICT` (`409`), alineado con `caja_routes.rs` / `pedidos_routes.rs` (`VentaError::SinTurnoAbierto -> 409`).
  - `src/web/pedidos_routes.rs`, `src/web/caja_routes.rs`, `src/web/cc_routes.rs`, `src/web/devoluciones_routes.rs`: pasar datos necesarios de contexto Blueprint (`active_nav`, estado de turno, locks con marca temporal/vencimiento, resumen de comprobante para `@media print`).
- **Plantillas (`templates/`):**
  - `templates/pos/panel.html`, `templates/caja/panel.html`, `templates/caja/cuentas_corrientes.html`, `templates/caja/clientes.html`, `templates/caja/devoluciones.html`, `templates/components/macros.html`.
- **CSS & Islas JS (`static/`):**
  - `static/app.css`: agregar reglas específicas de Blueprint Caja (`@media print` para `#dlg-doc`, `:has()` para cuadre `0,00` y locks vencidos, `dialog:modal` + `dialog::backdrop` con `overscroll-behavior: contain` y `@starting-style` con fallback `@supports not`).
  - `static/ui-shortcuts.js`, `static/busqueda-hid.js`, `static/pedidos-pos.js`, `static/devoluciones.js`: contrato de teclas `UI.md §4`, filtro HID `< 65 ms`, SSE + Page Visibility, calculadora de billetes en Arqueo Ciego, y cero `parseFloat(`.

## 4. Impacto sobre `source_of_truth.md`

**Ninguno.** Todas las decisiones respetan `INV-DB-*`, `INV-MONEY-*`, `INV-PERF-*`, `INV-SEC-*` y el alcance de `source_of_truth.md` + `UI.md`. No se requieren enmiendas a `source_of_truth.md`.
