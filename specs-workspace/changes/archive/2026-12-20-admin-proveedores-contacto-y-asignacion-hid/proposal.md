# Proposal: `admin-proveedores-contacto-y-asignacion-hid`

- **Risk Tier:** Tier 3 (Critical / Business — migración SQLite, contratos HTTP/JSON de proveedores, relación N:M producto–proveedor y flujo operativo USB HID protegido por RBAC `ADMIN`).
- **Horizon:** `now` (promovido desde `## Next Increment` `[V4-05]`).
- **Origin:** `ROADMAP_V4.md §2.5` (`OQ-V4-05` resuelta con Opción A el `2026-12-20`).

## Why

Actualmente `/admin/proveedores` solo muestra una tabla de lectura (`ID`, `Razón Social`, `CUIT`) y el comparador por `Costo Aterrizado`. El administrador no puede cargar ni editar datos de contacto de un proveedor desde la interfaz ni vincular rápidamente qué productos provee cada proveedor sin cargar una factura de compra previa.

## What Changes

1. **Datos de contacto de proveedores (SQLite + dominio + web):**
   - Migración aditiva `0015_proveedores_contacto_y_asignacion.sql` agregando columnas opcionales (`NULL`) en `proveedores`: `email`, `direccion`, `contacto_nombre`, `notas`.
   - Alta (`POST /admin/proveedores`) y edición (`PUT /admin/proveedores/{id}`) con soporte JSON y HTMX, preservando compatibilidad con `ingesta_repo`, `mcp_repo` y `compras_steps`.
   - Validación en backend: `razon_social` obligatoria; `cuit` único cuando está presente; `email` con formato básico si no está vacío.
   - Búsqueda y listado de proveedores con normalización `es-AR` en Rust para no depender de `LOWER()` ASCII de SQLite (`Ñ`, `Á`, `É`).
2. **Relación N:M `producto_proveedores` y asignación en cadena USB HID:**
   - Nueva tabla `producto_proveedores(producto_id, proveedor_id, creado_ts, PRIMARY KEY (producto_id, proveedor_id))` con índice `idx_producto_proveedores_proveedor_id` y `ON DELETE CASCADE`.
   - Endpoints exclusivos `ADMIN` (`INV-SEC-01`):
     - `GET /admin/proveedores/{id}/productos` (lista de productos asignados).
     - `POST /admin/proveedores/{id}/productos/asignar-codigo` (resuelve código en `producto_codigos`, inserción idempotente; `200 OK` con `ya_asignado: true` si ya existe, `404 Not Found` si no existe o está inactivo).
     - `DELETE /admin/proveedores/{id}/productos/{producto_id}` (desvincula producto del proveedor).
3. **UI Blueprint Técnico + Isla JS USB HID (`static/proveedores-hid.js`):**
   - Formulario/diálogo `<dialog>` nativo de alta y edición de proveedor con datos de contacto en `templates/admin/proveedores.html`.
   - Panel de asignación rápida por proveedor con input de escaneo en cadena USB HID, feedback accesible en `aria-live`, limpieza automática y conservación estricta del foco tras cada escaneo.

## Non-goals

- No modifica `facturas_compra`, `proveedor_pagos` ni el algoritmo del comparador por `Costo Aterrizado`.
- No modifica `productos` ni los triggers de `productos_fts`.
- No habilita acceso al rol `CAJA` (`INV-SEC-01` mantiene `403 Forbidden`).
- No edita `src/db/mcp_repo.rs` (se registra defecto latente fuera de alcance).
- No agrega dependencias externas, CDNs ni polyfills JS.

## Falsified by

- Un usuario con rol `CAJA` logra crear/editar proveedores o asignar/desvincular productos (`!= 403`).
- Al escanear un código ya asignado al mismo proveedor se duplica la fila o se pierde el foco del input HID.
- Al escanear un código inexistente o de un producto inactivo se crea un vínculo o se interrumpe el flujo de escaneo.
- Una búsqueda de proveedores por `"ñandú"` o `"álamo"` no encuentra `"ÑANDÚ S.A."` o `"ÁLAMO DISTRIBUIDORA"`.
- `EXPLAIN QUERY PLAN` de la consulta de productos por proveedor hace full table scan sin usar índice.

## Open Questions

| ID | Estado | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-V4-05` | Resuelto (`Opción A`, 2026-12-20) | Product Owner / Tech Lead | Cerrado en `specs-workspace/roadmap.md`. |
