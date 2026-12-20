# Propuesta: `ui-stitch-admin-config-y-verificacion`

- **Risk Tier:** `Tier 3` (crítico/multi-módulo: migración de 5 vistas administrativas de configuración y sistema al layout `layouts/admin.html` + verificación integral de RBAC, tema dual, `/health`, estado de turno y cero CDNs en todas las rutas de ambos sidebars).
- **Horizonte:** `now` (`Active Increment`).
- **Rama:** `feat/ui-stitch-admin-config-y-verificacion`.

## Why

Tras completar `ui-stitch-shell-tokens-y-login`, `ui-stitch-modulos-caja` y `ui-stitch-admin-operacion`, las 5 pantallas `ADMIN` de configuración y sistema (`Remarcador`, `Códigos & SKU`, `Medios de Pago`, `Backups 3-2-1` y `Sistema`) todavía extienden `templates/base.html` en lugar de `templates/layouts/admin.html`. Esto impide que compartan el sidebar colapsable unificado `Mini-ERP Ledger`, el badge en vivo de `Turno de Caja` en la topbar y la estética coherente Plano Nocturno / Papel Técnico. Además, falta una verificación integral automatizada sobre **todas** las rutas de ambos sidebars (`ADMIN` y `CAJA`) confirmando RBAC estricto, ausencia de CDNs externos, selector de tema y `/health`.

## What Changes

1. Migrar las 5 plantillas administrativas a `{% extends "layouts/admin.html" %}` conservando intactos sus contratos HTMX, `<dialog>` nativos, atajos y rutas backend:
   - `templates/admin/remarcador.html` (`/admin/remarcador`) — vista previa en vivo en enteros `i64` (`MidpointAwayFromZero`), filtros e historial.
   - `templates/admin/codigos.html` (`/admin/codigos`) — búsqueda en tiempo real y CRUD de códigos EAN-13/SKU.
   - `templates/admin/medios_pago.html` (`/admin/medios-pago`) — alta/edición en basis points y centavos con aviso legal Ley 25.065.
   - `templates/admin/backups.html` (`/admin/backups`) — estado, historial inmutable y disparo manual `VACUUM INTO`.
   - `templates/admin/sistema.html` (`/admin/sistema`) — invariantes read-only, variables `ERP_*` sanitizadas, operadores `CAJA`, sesiones y rotación de PIN `Argon2id`.
2. Asegurar tablas semánticas (`scope="col"`, `<caption>` o región accesible `tabindex="0" role="region"`) y adaptación visual `Mini-ERP Ledger` offline-first usando `static/stitch.css` y `static/app.css`.
3. Añadir cobertura BDD integral en `tests/steps/admin_config_steps.rs` (y/o reutilizando `admin_operacion_steps.rs` / `web_ui_steps.rs`) que verifique las 16 rutas del sidebar `ADMIN` y las 5 rutas del sidebar `CAJA` (`200 OK` autorizado, `403`/redirección no autorizado, `#btn-theme` / `data-theme-toggle`, `/health`, turno en topbar y cero CDNs externos).

## Non-goals

- Modificar `source_of_truth.md` ni las reglas de negocio de backend.
- Exponer restauración destructiva de backups vía HTTP POST en caliente sobre SQLite WAL activo (permanece offline según runbook).
- Migrar `categorias.html`, `csv.html`, `pedidos_papelera.html`, `tokens.html` o `caja/arqueo.html` (registrados como defecto latente para un incremento posterior).
- Incorporar CDNs externos, `f32`/`f64`, `parseFloat(`, o frameworks SPA.

## Falsified by

- Cualquiera de las 5 vistas target sigue extendiendo `base.html` o carece de badge de turno / `stitch.css`.
- Alguna ruta `/admin/*` responde `200 OK` a `CAJA` o a un cliente sin sesión.
- Se detectan referencias a CDNs externos (`http://`/`https://` en `<link>`/`<script>`/`<img>`) en cualquier vista.
- Falla `cargo test`, `cargo clippy --all-targets -- -D warnings`, `npx unchained lint specs-workspace/specs --corpus` o `npx unchained check-invariants`.

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-CFG-01` | ¿Habilitar restauración guiada desde UI en `/admin/backups` con modo mantenimiento/reinicio? | Tech Lead / Ops | Solo si el usuario solicita cambio explícito de arquitectura (`Tier 4`) y aprueba enmienda en `source_of_truth.md`. |
| `OQ-CFG-02` | ¿Migrar en un cambio de seguimiento las 4 vistas residuales (`categorias`, `csv`, `pedidos-papelera`, `tokens`) y `caja/arqueo` de `base.html` a `layouts/*.html`? | Product Owner | Al cerrar este incremento y evaluar el backlog de consistencia visual. |
