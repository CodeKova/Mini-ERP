# Tareas de Implementación: `ui-blueprint-terminal-cajero`

## Must-Be-True

- Las 4 rutas de `CAJA` (`/pos/panel`, `/caja/panel`, `/caja/cuentas-corrientes`, `/caja/devoluciones`) y `/caja/clientes` renderizan la gramática Blueprint Técnico (`docs/design/blueprint-caja.html`) sobre `templates/partials/shell.html`, sin exponer costos, `ganancia_objetivo_bp`, márgenes ni enlaces `/admin/*`.
- El contrato de atajos en `static/ui-shortcuts.js` y `static/busqueda-hid.js` implementa `F2`, `F4`, `F6`, `F8`, `F9`, `Alt + 1..5`, `?` y `Esc` con filtro estricto de ráfagas `< ERP_HID_MAX_INTERVAL_MS` (`65 ms`) y cero `parseFloat(`.
- Sin Turno de Caja abierto, `POST /caja/ventas`, `POST /caja/devoluciones` (`EFECTIVO_CAJA`) y `POST /caja/cuentas-corrientes/movimientos/{id}/revertir` (efectivo) responden `409 Conflict` atómico sin mutar stock ni caja; la UI deshabilita `F4` con CTA directo a `F8` manteniendo `F2` y `F6` activos.
- La toma simultánea de Pedido POS con lock `< 600 s` responde `409 Conflict`; locks vencidos (`>= 600 s`) se resaltan con `:has()` y habilitan "Liberar y retomar".
- El stream SSE `/caja/pedidos/stream` en `static/pedidos-pos.js` se pausa cuando `document.hidden === true` y se reanuda al volver visible.
- Todos los diálogos (Apertura, Arqueo Ciego con calculadora de billetes sin saldo teórico, Movimiento, PIN Supervisor, Confirmación de Devolución, Documento Interno) usan `<dialog>` nativo (`showModal()`, `overscroll-behavior: contain`) y vistas `@media print` (80mm / A4) con leyenda `DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA`.

## Checklist de Tareas (ATDD)

1. **Unificar respuestas `409 Conflict` ante ausencia de Turno de Caja abierto**
   - Ajustar `src/web/devoluciones_routes.rs` (`DevolucionError::SinTurnoAbierto`) y `src/web/cc_routes.rs` (`CcError::SinTurnoAbierto`) para responder `StatusCode::CONFLICT` (`409`), alineado con `src/web/caja_routes.rs` y `src/web/pedidos_routes.rs`.
   - Verify: `cargo test`

2. **Actualizar `static/app.css` con reglas Blueprint `CAJA`, `<dialog>` Modern Web Guidance y `@media print`**
   - Agregar estilos de `:has()` (cuadre `$ 0,00`, locks vencidos `>= 600 s`, stock negativo), `dialog:modal` + `dialog::backdrop` (`overscroll-behavior: contain`), `@starting-style` con fallback `@supports not`, y bloque `@media print` para `#dlg-doc` (80mm / A4, `.no-print`).
   - Verify: `npx unchained check-invariants`

3. **Unificar contrato keyboard-first HID-immune y SSE + Page Visibility en islas JS**
   - Actualizar `static/ui-shortcuts.js` (`F2`, `F4`, `F6`, `F8`, `F9`, `Alt + 1..5`, `?`, `Esc`, filtro `< 65 ms`), `static/pedidos-pos.js` (SSE + `visibilitychange`, lock vencido `>= 600 s`, heartbeat), `static/busqueda-hid.js` y `static/devoluciones.js` sin `parseFloat(`.
   - Verify: `node --test tests/js/busqueda-hid.test.js; npx unchained check-invariants`

4. **Migrar plantillas `CAJA` al diseño Blueprint Técnico (`docs/design/blueprint-caja.html`)**
   - Rediseñar `templates/pos/panel.html`, `templates/caja/panel.html`, `templates/caja/cuentas_corrientes.html`, `templates/caja/clientes.html`, `templates/caja/devoluciones.html` y macros en `templates/components/macros.html` / `templates/partials/shell.html` con `<dialog>` nativos, popover `?` / SSE y diálogo imprimible de Documento Interno.
   - Verify: `cargo test web_ui`

5. **Implementar step definitions BDD y validar compuertas completas**
   - Implementar los pasos declarativos nuevos en `tests/steps/web_ui_steps.rs` (reutilizando pasos existentes sin duplicación) y ejecutar la suite completa más smoke test en navegador embebido (`OQ-CAJA-01`).
   - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; node --test tests/js/busqueda-hid.test.js; npx unchained check-invariants`
