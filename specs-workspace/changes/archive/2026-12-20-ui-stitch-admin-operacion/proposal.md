# Proposal: `ui-stitch-admin-operacion`

**Risk Tier:** Tier 3 — Critical / Business (múltiples módulos Rust + MiniJinja + HTMX + escritura auditada de stock en SQLite `stock_movimientos` y `admin_auditoria` bajo RBAC `ADMIN` estricto).

## Why

El incremento anterior (`ui-stitch-shell-tokens-y-login` y `ui-stitch-modulos-caja`) dejó operativo el sistema de diseño **Mini-ERP Ledger** offline-first y los módulos `CAJA`. Sin embargo, las vistas operativas de `ADMIN` (`alertas.html`, `compras.html`, `proveedores.html`) aún extienden `base.html`, carecen de navegación hacia un módulo dedicado de **Inventario y Stock** y no ofrecen ajustes manuales auditados en SQLite.

## What Changes

1. **Shell unificado `layouts/admin.html`:** agregar enlace activo a `/admin/inventario` y migrar `alertas.html`, `compras.html` y `proveedores.html` desde `base.html` a `layouts/admin.html`, aplicando tokens Ledger (`static/stitch.css` + `static/app.css`, cero CDNs externos, selector dual `#btn-theme`).
2. **Consola Gerencial (`/admin/panel`):** refinar la presentación Ledger de KPIs (`dashboard.html`, `dashboard_kpis.html`) con importes `i64` formateados en `es-AR` (`$ 1.250,00`) y filtros HTMX por período.
3. **Alertas Operativas (`/admin/alertas`):** incorporar filtros HTMX por categoría (`todas`, `stock`, `rotacion`, `margen`, `backup`) manteniendo latencia `< 5 ms` y la reactivación manual de productos sin rotación.
4. **Inventario y Stock (`/admin/inventario` — nueva ruta):**
   - Lectura real sobre `DbReader` (`query_only = ON`) de `productos`, `categorias`, `stock_movimientos` y alertas de stock negativo/crítico.
   - Filtros HTMX por texto (con soporte case-insensitive Unicode `es-AR`: `Ñ`, `Á`, `É`), categoría y estado de stock.
   - Ajuste manual auditado (`POST /admin/inventario/ajustar`) en `DbWriter` (`SAVEPOINT` atómico) usando `cantidad_mili: i64` (`!= 0`), motivo obligatorio (`3..=240` caracteres), actualización de `productos.stock_mili`, inserción en `stock_movimientos` (`AJUSTE_MANUAL`) y entrada inmutable en `admin_auditoria`.
5. **Compras (`/admin/compras`) y Proveedores (`/admin/proveedores`):** alinear al estilo Ledger preservando intactos `static/compras.js`, `static/proveedores-hid.js`, atajos `F2/F8/F9/Esc` y el comparador de **Costo Aterrizado**.
6. **RBAC y aritmética exacta:** todas las rutas `/admin/*` exigen `RequireAdmin` (`403` para `CAJA`, no autenticado rechazado); prohibido `f32`/`f64` y `parseFloat(`.

## Non-goals

- Las 5 pantallas `ADMIN` de configuración (`remarcador`, `codigos`, `medios-pago`, `backups`, `sistema`), reservadas para `ui-stitch-admin-config-y-verificacion`.
- Nuevas migraciones de esquema destructivas o tablas adicionales (se reutilizan `productos`, `categorias`, `stock_movimientos` y `admin_auditoria`).
- Conteos cíclicos masivos multi-paso o integración con hardware de balanza en inventario.
- Modificar `source_of_truth.md` ni copiar archivos del export Stitch al repositorio.

## Falsified by

- Cualquier ruta `/admin/{panel,alertas,inventario,compras,proveedores}` accesible para `CAJA` o que omita `static/stitch.css` / contenga CDNs externos.
- Un ajuste manual que no actualice atómicamente `productos.stock_mili`, `stock_movimientos` y `admin_auditoria`, o que acepte `cantidad_mili == 0` / motivo `< 3` caracteres.
- Una búsqueda HTMX en `/admin/inventario` que falle con caracteres `es-AR` (`Ñ`, `Á`, `É`).
- Uso de `f32`/`f64` en `src/domain/**` o `src/db/**`, o ruptura de `static/compras.js` / `static/proveedores-hid.js`.

## Open Questions

Ninguna incógnita bloqueante en el horizonte `now` (decisiones cerradas en entrevista autónoma Opción A alineadas con el prompt del usuario).
