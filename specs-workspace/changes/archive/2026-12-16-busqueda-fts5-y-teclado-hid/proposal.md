# Propuesta: `busqueda-fts5-y-teclado-hid`

> **Tier de riesgo:** Tier 2 — Internal / Operational Flow (búsqueda FTS5 trigram sin tildes, múltiples códigos en `producto_codigos`, atajos fijos `F2`/`F4`/`F9`/`Esc` y captura global de escáner USB HID).

## Why

Los paneles de Mostrador POS y Caja hoy exigen ingresar manualmente un `producto_id` numérico, lo que frena la atención en mostrador y vuelve inutilizable el lector de código de barras. Habilitar búsqueda instantánea tolerante a errores (`FTS5` trigram sin tildes ni `ñ`), múltiples códigos por producto (`SKU`, `EAN-13`, `OTRO`), atajos de teclado y captura global `USB HID` permite operar el mostrador 100 % sin mouse, respetando `INV-DB-01/02`, `INV-MONEY-01`, `INV-PERF-01` e `INV-SEC-01`.

## What Changes

- **Migración `0006_busqueda_fts5_y_codigos.sql`:** Índice `idx_producto_codigos_producto_id`, triggers SQLite sobre `productos` y `producto_codigos` para mantener 1 fila por producto en `productos_fts` (códigos concatenados) y backfill inicial idempotente.
- **Configuración y dominio (`src/config.rs`, `src/domain/catalogo.rs`):** Variable `ERP_HID_MAX_INTERVAL_MS` (default `65` ms), normalización sin tildes (`áéíóúü -> aeiouu`, `ñ -> n`), validación de `codigo` (`trim` + mayúsculas ASCII, `<= 64` chars, 13 dígitos en `EAN13`) y `CatalogoError`.
- **Repositorio SQLite (`src/db/catalogo_repo.rs`):** Lecturas en `DbReader` (`query_only = ON`) priorizando coincidencia exacta en `producto_codigos`, fallback `LIKE` para `< 3` caracteres y `productos_fts MATCH` escapado para `>= 3` caracteres (solo `activo = 1` en mostrador, `LIMIT 20`, ranking exacto → `bm25` → `nombre ASC`). Altas y bajas de códigos en `DbWriter` (`BEGIN IMMEDIATE`) informando `409 Conflict` con producto dueño ante duplicados.
- **Web SSR/HTMX y diseño (`src/web/catalogo_routes.rs`, `templates/`, `static/app.css`):** Rutas `RequirePos` (`/pos/productos/buscar`, `/pos/productos/codigo/{codigo}`) negociando `HX-Request: true` (fragmento HTML con tokens de `static/app.css`, `aria-live="polite"`, targets `>= 44px`) vs JSON; y rutas `RequireAdmin` (`/admin/codigos*`) para gestionar códigos e inactivos.
- **Isla JS Vanilla (`static/busqueda-hid.js`):** Máquina de estados pura (testeable con `node --test`) con umbral `65 ms` + override `localStorage`, ráfaga `>= 4` chars + `Enter`, atajos `F2`/`F4`/`F9`/`Esc` y carrito en memoria (`+1000` `Mili-unidad` en no fraccionados, foco `F4` en fraccionados).

## Non-goals

- ABM completo de productos, rubros o marcas (`remarcador-masivo-y-csv`).
- Impresión térmica `ESC/POS` o vistas A4 (`impresion-hibrida-escpos-a4`).
- Panel de indicadores o alertas `< 5 ms` (`dashboard-alertas-y-backups`).
- Uso de frameworks frontend o dependencias npm en producción.

## Falsified by

1. Una búsqueda con tildes, `ñ`, `< 3` caracteres o símbolos (`1/2"`, `M8-20`) falla en SQLite o no encuentra el producto activo.
2. El mostrador devuelve productos con `activo = 0` o expone rutas de gestión de códigos a roles distintos de `ADMIN`.
3. Dos productos comparten el mismo `codigo` o se inserta un `EAN-13` inválido sin rechazo `409`/`422`.
4. Un lector `USB HID` con jitter `<= 65 ms` pierde dígitos o ensucia campos de montos/motivos fuera del buscador.

## Open Questions

- ¿Algún lector `USB HID` del comercio piloto viene configurado de fábrica con terminador `Tab` o prefijos especiales además de `Enter`? (`owner: Operaciones / Tech Lead`, `trigger: Durante pruebas con hardware piloto`)
