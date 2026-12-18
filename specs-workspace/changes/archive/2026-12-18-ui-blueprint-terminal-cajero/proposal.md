# Propuesta: `ui-blueprint-terminal-cajero`

**Risk Tier:** Tier 3 (Critical / Business — lógica monetaria, concurrencia de locks, RBAC `CAJA`, atajos HID y múltiples módulos UI/backend).
**Horizonte:** `now` (depende de `ui-blueprint-tokens-shell-y-login` archivado).
**Decisiones de Entrevista Autónoma:** `1A 2A 3A 4A 5A` (alineadas a `UI.md`, `.unchained/invariants.yaml` y Modern Web Guidance).

## Why

La Terminal de Cajero (`/pos/panel`, `/caja/panel`, `/caja/cuentas-corrientes`, `/caja/devoluciones`) aún renderiza plantillas legadas previas al lenguaje **Blueprint Técnico** (`docs/design/blueprint-caja.html`) y mantiene atajos divergentes (`F4` cantidad / `F9` enviar) respecto del contrato unificado de `UI.md §4`. Además, requiere manejo explícito de casos límite (`409 Conflict` sin Turno de Caja abierto y ante toma simultánea de Pedido POS `< 600 s`), diálogos nativos `<dialog>` accesibles, stream SSE controlado por Page Visibility y vistas imprimibles `@media print` (80mm / A4) sin ESC/POS.

## What Changes

- **Vistas Blueprint `CAJA`:** Migrar `templates/pos/panel.html`, `templates/caja/panel.html`, `templates/caja/cuentas_corrientes.html`, `templates/caja/clientes.html` y `templates/caja/devoluciones.html` (más macros/estilos en `templates/components/macros.html` y `static/app.css`) al diseño de `docs/design/blueprint-caja.html`, manteniendo las rutas SSR/HTMX y navegación `Alt + 1..5` (Decisión `1A`).
- **Contrato Keyboard-First Inmune a HID:** Unificar en `static/ui-shortcuts.js` y `static/busqueda-hid.js` el mapa `F2` (buscador), `F4` (confirmar cobro), `F6` (a cola POS), `F8` (abrir/cerrar turno y Arqueo Ciego), `F9` (limpiar carrito), `Alt + 1..5`, `?` y `Esc`, filtrando ráfagas `< ERP_HID_MAX_INTERVAL_MS` (`65 ms`) (Decisión `2A`).
- **Concurrencia y Casos Límite (`409 Conflict`):** Garantizar `409 Conflict` atómico en backend cuando falte Turno de Caja abierto (cobros, devoluciones en efectivo, reversiones CC en efectivo) o cuando otro terminal tome un Pedido POS con lock vigente (`< 600 s`); en UI, deshabilitar `F4` con CTA a `F8` (sin bloquear buscador/carrito/`F6`) y resaltar locks vencidos (`>= 600 s`) con `:has()` habilitando "Liberar y retomar" (Decisión `3A`).
- **Nativos `<dialog>`, Popovers y SSE + Page Visibility:** Usar `<dialog>` nativos (`showModal()`, `overscroll-behavior: contain`, `@starting-style`), Popover API (`?`, SSE) y `EventSource` en `/caja/pedidos/stream` pausado/reanudado según `document.visibilityState` (Decisión `4A`).
- **Impresión `@media print`:** Incorporar vista HTML de Documento Interno con leyenda legal obligatoria y estilos `@media print` (80mm / A4 vía diálogo del navegador, ocultando `.no-print`) (Decisión `5A`).

## Non-goals

- Impresión térmica directa ESC/POS por backend (TCP 9100, corte `GS V`, pulso `ESC p`).
- Consola `ADMIN` (`/admin/panel`, `/admin/alertas`, `/admin/backups`, `/admin/codigos`, `/admin/sistema`), cubierta por `ui-blueprint-consola-administrador`.
- CRUD de usuarios `CAJA`, rotación de PIN Supervisor (`OQ-NEXT-01`) o listas de precios diferenciadas.
- Modificación de `source_of_truth.md` o introducción de `f32`/`f64`, `parseFloat(`, polyfills JS o CDNs externos.

## Falsified by

- Cualquier cobro, devolución en efectivo o reversión CC en efectivo sin Turno de Caja abierto que mute stock o caja en lugar de responder `409 Conflict`.
- Cualquier toma simultánea de Pedido POS con lock `< 600 s` que sobrescriba el lock vigente en lugar de responder `409 Conflict`.
- Ráfaga USB HID (`< 65 ms`) que dispare atajos (`F2`, `F4`, `F6`, `F8`, `F9`, `Esc`) o cierre modales.
- Exposición de costos de compra, `ganancia_objetivo_bp` o márgenes al rol `CAJA`, o cálculo de saldo teórico al cerrar Arqueo Ciego.
- Falla de `cargo test`, `cargo clippy --all-targets -- -D warnings`, `node --test tests/js/*.test.js` o `npx unchained check-invariants`.

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-CAJA-01` | Verificación visual de contraste y `@media print` en navegador real de la PC del comercio (sin ESC/POS). | Tech Lead | Durante `/spec-verify` de `ui-blueprint-terminal-cajero` antes de archivar. |
