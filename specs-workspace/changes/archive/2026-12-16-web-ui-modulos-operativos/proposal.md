# Propuesta: Rediseño de Módulos Operativos Web UI (`web-ui-modulos-operativos`)

**Tier de Riesgo:** Tier 3 (Rediseño multi-módulo sobre 5 áreas operativas, parseo monetario decimal en el borde HTTP bajo `INV-MONEY-01`/`INV-MONEY-02`, mapa `keyboard-first` inmune al lector HID, formulario completo de Devoluciones y confirmaciones modales WCAG 2.2 AA).

## Why

Aunque `web-ui-design-system-y-shell` estableció los tokens `/professional`, las macros MiniJinja y el App Shell por rol, las cinco áreas operativas (`POS + FTS5/HID`, `Caja/Turnos/Arqueo Ciego`, `Compras/Proveedores`, `Cuentas Corrientes/Devoluciones` y `Remarcador Masivo/CSV`) siguen operando con layouts verticales apilados, tablas e inputs que exponen centavos, `Basis Points` y `Mili-unidad` crudos, Panel de Caja sin jerarquía condicional según turno abierto, un placeholder estático en `templates/caja/devoluciones.html`, ausencia de confirmación modal para acciones masivas/críticas y atajos de teclado limitados solo a POS y Caja.

## What Changes

1. **Densidad compacta y jerarquía operativa (`/professional`):** aplicar tablas compactas por defecto (`tabular-nums`, badges semánticos), layout split de dos columnas en Mostrador POS (búsqueda + carrito / resumen del `Pedido POS`) y Panel de Caja condicional (sin turno: solo *Abrir Turno*; con turno abierto: KPIs del turno, *Cola de Pedidos POS*, *Movimientos* con turno pre-cargado y *Arqueo Ciego*).
2. **Formato legible y parseo entero exacto (`INV-MONEY-01`/`INV-MONEY-02`):** agregar formateadores argentinos (`$ 1.250,00`, `10,50 %`, `1,500`) con filtros MiniJinja (`ars`, `pct_bp`, `mili`) sobre `i64`; aceptar en formularios web entradas decimales en pesos/porcentaje/unidades parseadas con `rust_decimal` en backend, preservando compatibilidad total con payloads enteros (`*_centavos`, `*_bp`, `*_mili`) en APIs JSON y tests existentes.
3. **Mapa `keyboard-first` inmune al lector HID:** estandarizar teclas de función sin modificadores (`F2` Buscar/Filtrar, `F4` Cantidad/Ítem, `F8` Acción secundaria, `F9` Confirmar operación primaria, `Esc` Limpiar/Cerrar modal) mediante un controlador compartido (`static/ui-shortcuts.js`) coordinado con `static/busqueda-hid.js`.
4. **Módulo completo de Devoluciones y Cambios:** reemplazar el placeholder `templates/caja/devoluciones.html` por un formulario interactivo conectado a `POST /caja/devoluciones` para `EFECTIVO_CAJA`, `REDUCCION_CC` y `CAMBIO`, con autorización de supervisor y confirmación modal.
5. **Confirmaciones accesibles y protección contra doble envío:** exigir `modal_dialog` en acciones críticas/masivas (*Arqueo Ciego*, *Devolución*, *Remarcador Masivo*, *Importación CSV*), deshabilitar botones en vuelo (`hx-disabled-elt`) y bloquear envíos accidentales mientras el lector HID captura una ráfaga.

## Non-goals

- Incorporar bundlers, Node.js en runtime, React, Tailwind o CDNs externos.
- Alterar `source_of_truth.md` o las invariantes `INV-DB-*`, `INV-MONEY-*` e `INV-SEC-*`.
- Implementar impresión térmica ESC/POS o vistas A4 `@media print`.

## Falsified by

- Fallo de tests HTTP/BDD existentes por regresión en payloads JSON enteros (`*_centavos`, `*_bp`, `*_mili`).
- Uso de `f32`/`f64` o `parseFloat` en cálculos/parseo monetario, o aceptación silenciosa de decimales ambiguos.
- Colisión de atajos de teclado con ráfagas del lector USB HID o ejecución de *Arqueo Ciego*, *Devolución*, *Remarcador* o *CSV* sin confirmación modal.

## Open Questions

- Ninguna bloqueante para `now`; si durante `/spec-apply` surge una nueva regla visual no cubierta, registrar `owner` y `trigger` o escalar a `/spec-interview`.
