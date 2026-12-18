# Propuesta: Panel Admin Interactivo de Catálogo y Códigos en Tiempo Real (`admin-catalogo-codigos-tiempo-real`)

- **Risk Tier:** Tier 3 (Critical / Business)
- **Horizonte:** `now` (Active Increment — [POS_OPERATIVO_V3.md §2 D6](../../../POS_OPERATIVO_V3.md))
- **Depende de:** `ux-reactividad-htmx-y-unidades-humanas` (archivado)

## Why

Hoy `/admin/codigos` solo permite listar productos con límite fijo, recargar la página completa para filtrar y asociar o eliminar códigos disparando `HX-Refresh: true`. No permite dar de alta productos nuevos desde la consola, ni editar en vivo nombre, precio, modalidad (`UN` vs `Por peso g`), stock, categoría o estado activo, ni modificar un código existente sin recargar toda la tabla. Esto frena la carga y corrección diaria de catálogo en un comercio con 47.592 ítems.

## What Changes

1. **Búsqueda en vivo en `/admin/codigos`:** `<search>` con `hx-get="/admin/codigos"` debounced (`250 ms`) y soporte de lector USB HID (`Enter` / `F2`), consultando `productos_fts` (trigram sin tildes) y coincidencia exacta en `producto_codigos`, devolviendo solo el fragmento parcial de la tabla cuando la petición apunta al contenedor HTMX.
2. **Alta rápida atómica de producto + código inicial:** `<dialog>` nativo con formulario de alta (`nombre`, `precio` en `$ ARS`, modalidad `UN` vs `Por peso g`, `stock` inicial, `stock_minimo`, `rubro`/`marca`, `activo` y `codigo` + `tipo` opcional). Toda la operación corre en un único `with_savepoint` sobre `DbWriter` (si falla código duplicado o EAN-13 inválido, hace rollback completo y responde `409`/`422` sin cerrar el diálogo).
3. **Edición en tiempo real de características:** edición inline/modal de `nombre`, `precio_venta` (`$ ARS`), modalidad (`UN` vs `Por peso g` actualizando `permite_fraccion` y `unidad_medida`), `stock` (registrando movimiento `AJUSTE_CATALOGO` en `stock_movimientos`), `stock_minimo`, `rubro_id`/`marca_id` y `activo`, re-renderizando únicamente la fila `<tr>` afectada + alerta OOB `aria-live`.
4. **Gestión en vivo de códigos múltiples (`SKU`/`EAN13`/`OTRO`):** asociar, editar y desvincular códigos en tiempo real con normalización, control de unicidad (`409`), sincronización atómica de `productos_fts` y re-render inmediato de la fila.
5. **Negociación HTMX vs JSON y RBAC:** peticiones con `HX-Request: true` reciben HTML semántico + `HX-Trigger` para cerrar diálogos; peticiones JSON conservan contrato API. Acceso restringido estrictamente a rol `ADMIN` (`403` para `CAJA`).

## Non-goals

- Parseo automático de etiquetas EAN-13 de balanza (`2x...`, planificado en `pos-codigos-balanza-ean13`).
- Listas de precios diferenciadas, importación masiva CSV (ya cubierta en `/admin/csv`) o eliminación física de productos con histórico.
- Modificación de `source_of_truth.md` ni introducción de frameworks JS externos.

## Falsified by

- Cualquier mutación HTMX desde `/admin/codigos` que devuelva JSON crudo o recargue toda la página en lugar de actualizar la fila/tabla.
- Código editado, asociado o desvinculado que no quede reflejado inmediatamente en `productos_fts` o que permita duplicados entre productos.
- Uso de `f32`/`f64` en dominio/DB, `parseFloat(` en islas JS propias, o exposición de `Mili-unidad`/`ctvs`/`Basis Points` en la vista.
- Acceso o mutación exitosa por un usuario con rol `CAJA`.

## Open Questions

Ninguna. Todas las decisiones funcionales y técnicas fueron cerradas en la entrevista autónoma (`1A 2A 3A 4A 5A`), alineadas con `POS_OPERATIVO_V3.md §2 D6` y `source_of_truth.md`.
