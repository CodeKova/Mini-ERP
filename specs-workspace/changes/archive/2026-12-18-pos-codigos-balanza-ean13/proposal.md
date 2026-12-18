# Propuesta: Parseo automático de códigos EAN-13 de balanza (`pos-codigos-balanza-ean13`)

**Risk Tier:** Tier 3 (Lógica de negocio crítica en mostrador POS, parseo de códigos de balanza `2x...` con 1.722 filas en `catalogo.csv`, aritmética entera `INV-MONEY-01`, validación de dígito verificador y múltiples módulos JS + Rust/BDD).

## Why

En `catalogo.csv` se detectaron 1.722 productos vinculados a códigos de balanza (`2x...`). Actualmente, al escanear una etiqueta emitida por balanza en `/pos/panel` con el lector USB HID, `lookupExactCode` consulta literalmente los 13 dígitos completos y falla con `404` porque la etiqueta codifica dinámicamente el PLU y el peso en gramos o el importe. El cajero debe buscar el producto a mano e ingresar los gramos manualmente en hora pico.

## What Changes

1. **Parser determinista EAN-13 de balanza en dominio Rust y en isla JS (`static/busqueda-hid.js`):**
   - Valida longitud de 13 dígitos numéricos, prefijo de balanza (`20`–`29`) y dígito verificador EAN-13 (módulo 10).
   - Extrae `plu` (4 dígitos `PPPP`, con lookup tolerante a ceros a la izquierda) y valor de 6 dígitos (`GGGGGG` o `IIIIII`).
   - Estructura por defecto (`OQ-V3-01` Opción A): prefijo `20` en modo **gramos** (`20PPPPGGGGGGV`, donde `GGGGGG` equivale directamente a gramos = `cantidad_mili` en `i64`), con soporte configurable en terminal (`localStorage` / `data-balanza-modo`) para modo **importe** (`21PPPPIIIIIIV` o override explícito en `20`), calculando `cantidad_mili` entera con redondeo `MidpointAwayFromZero` sin punto flotante.
2. **Resolución segura en Mostrador POS (`/pos/panel`):**
   - Antes de interpretar como etiqueta de balanza, consulta el código completo en `/pos/productos/codigo/{codigo}` (respetando códigos EAN-13 `2x...` cargados literalmente).
   - Si no existe coincidencia literal y es un EAN-13 de balanza válido, resuelve el producto por su PLU y agrega la cantidad calculada al carrito sin solicitar foco manual en cantidad; si el producto tiene precio `$ 0` o el checksum/valor es `0`, rechaza con alerta en `aria-live`.
3. **Pruebas unitarias JS y BDD Rust (`tests/js/busqueda-hid.test.js` + `cargo test`):**
   - Cobertura de parseo por gramos, por importe, lookup exacto previo, dígito verificador inválido y cantidad/importe cero.

## Non-goals

- Balanzas conectadas por puerto serie RS-232/USB directo al navegador (solo lectura de etiquetas impresas vía lector USB HID).
- Etiquetas de 12 dígitos UPC-A o formatos propietarios no EAN-13.
- Emisión o reimpresión de etiquetas de balanza desde Mini-ERP.

## Falsified by

- Un código EAN-13 de balanza válido `20PPPPGGGGGGV` no agrega el producto por su PLU con los gramos exactos al carrito POS.
- Un EAN-13 de balanza con dígito verificador inválido o valor `000000` se agrega al carrito en lugar de ser rechazado.
- Uso de `f32`, `f64` o `parseFloat(` en el cálculo de gramos o importes.

## Open Questions

- `OQ-V3-01`: **Resuelto en entrevista autónoma (`Opción A`, 2026-12-18)** — Owner: Operaciones / Producto; Trigger: cerrado previo a `/spec-propose`. Ver `specs-workspace/roadmap.md`.
