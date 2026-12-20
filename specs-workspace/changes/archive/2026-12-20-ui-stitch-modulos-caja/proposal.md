# Propuesta: `ui-stitch-modulos-caja`

- **Risk Tier:** Tier 3 (Critical / Business)
- **Horizonte:** `now` (`Active Increment`)
- **Depende de:** `ui-stitch-shell-tokens-y-login` (archivado)

## Why

El shell **Mini-ERP Ledger** (`templates/layouts/caja.html`, `static/stitch.css`, `static/app.css`) ya está operativo en producción local, pero cuatro vistas clave del rol `CAJA` (`pos/panel.html`, `caja/clientes.html`, `caja/cuentas_corrientes.html`, `caja/devoluciones.html`) todavía extienden `base.html`, no existe una ruta segura `GET /caja/arqueo` separada del detalle `ADMIN`, y `/caja/devoluciones` carece de búsqueda HTMX de tickets por cliente o número.

## What Changes

1. **Migración visual y estructural a `layouts/caja.html`:** Integrar la estética **Mini-ERP Ledger** (export Stitch `caja_y_arqueo_ciego_caja`, `mostrador_pos_caja`, `cuentas_corrientes_y_clientes_caja`, `devoluciones_caja`) en `/caja/panel`, `/pos/panel`, `/caja/clientes`, `/caja/cuentas-corrientes` y `/caja/devoluciones`, preservando **Plano Nocturno** por defecto, **Papel Técnico** vía `#btn-theme` y cero CDNs externos.
2. **Ruta segura `GET /caja/arqueo` (`RequireCaja`):** Crear una vista de **Arqueo Ciego** dedicada para `CAJA` extendiendo `layouts/caja.html` con el conteo físico y la autosuma no efectiva, manteniendo ocultos `saldo_teorico_centavos` y `diferencia_centavos` (reservados exclusivamente a `GET /admin/caja/turnos/{id}/arqueo`).
3. **Búsqueda HTMX de tickets en Devoluciones:** Agregar `GET /caja/devoluciones/buscar-tickets?q=...` (`RequireCaja`) con consulta SQLite de solo lectura (`LIMIT 20`, búsqueda por ID de venta o nombre de cliente insensible a mayúsculas con soporte Unicode `es-AR`: `Ñ`, `Á`, `É`) que devuelve un parcial HTML para seleccionar la venta sin exponer costos ni márgenes.
4. **Aritmética real y preservación operativa:** Reemplazar los datos de ejemplo de Stitch por contextos reales SQLite en enteros `i64` formateados en `es-AR` (`$ 1.250,00`), preservando atajos de teclado (`Alt+1..5`, `F2`, `F4`, `F6`, `F8`, `F9`, `?`, `Esc`, `T`), captura USB HID e islas JS existentes.

## Non-goals

- Modificar `source_of_truth.md` o las pantallas `/admin/*` (cubiertas por `ui-stitch-admin-operacion` y `ui-stitch-admin-config-y-verificacion`).
- Reescribir las islas JS vanilla existentes (`busqueda-hid.js`, `pedidos-pos.js`, `devoluciones.js`) ni cambiar contratos JSON de escritura.
- Introducir CDNs externos, `f64`/`parseFloat` o `node_modules/` en el repositorio git.
- Modificar `GET /admin/caja/turnos/{id}/arqueo` (conserva su acceso exclusivo `ADMIN`).

## Falsified by

- Cualquier respuesta HTML o parcial HTMX de rutas `CAJA` que exponga costos, márgenes, ganancias, `saldo_teorico_centavos`, `diferencia_centavos` o enlaces `/admin/*`.
- Referencias a CDNs externos o fallos de contraste/navegación por teclado en ambos temas (`Plano Nocturno` / `Papel Técnico`).
- Ruptura de atajos operativos (`Alt+1..5`, `F2`, `F4`, `F6`, `F8`, `F9`, `?`, `Esc`, `T`), captura USB HID o tests BDD existentes.
- Falso negativo en búsqueda de tickets para clientes con caracteres `es-AR` (`Ñ`, `Á`, `É`).

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-CAJA-01` | Ninguna incógnita bloqueante; todas las decisiones fueron resueltas en entrevista autónoma (`1A 2A 3A 4A 5A`). | Tech Lead | Revisión únicamente si se requiere recompilar `static/stitch.css` por nuevas utilidades Tailwind. |
