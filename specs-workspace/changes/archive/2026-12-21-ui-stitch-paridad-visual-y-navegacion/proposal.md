# Propuesta: `ui-stitch-paridad-visual-y-navegacion`

**Risk Tier:** Tier 3 (Critical / Business — afecta navegación RBAC `ADMIN`/`CAJA`, compilación offline de tokens visuales, todas las vistas operativas `CAJA`/`ADMIN`/`login` y contratos HTMX/WCAG).

## Why

La iteración inicial (`T1`–`T7`) resolvió la navegación bidireccional `ADMIN` ↔ `CAJA`, migró las 5 vistas residuales de `base.html`, inició Tailwind CSS v3 offline y avanzó sobre el markup de `CAJA`. Sin embargo, la auditoría sistemática contra las 15 pantallas de referencia locales en `stitch_professional_erp_frontend_interface/` y `mini_erp_design_system.md` detectó brechas reales de paridad visual:

1. **Vistas `ADMIN` y parciales todavía con markup Blueprint legacy:** las 11 vistas `ADMIN` (`dashboard`, `alertas`, `inventario`, `compras`, `proveedores`, `remarcador`, `codigos`, `medios_pago`, `backups`, `sistema`) conservan solo 1 contenedor tonal externo y `0`–`3` marcas `tabular-nums`, frente a `4`–`18` clases legacy; `dashboard_kpis.html` y `caja/arqueo_ciego.html` tienen `0` utilidades tonales.
2. **Tokens de color incompletos en `tailwind.config.js`:** faltan 25 colores del sistema **Mini-ERP Ledger** (`primary-container`, `secondary-container`, `tertiary*`, `error-container`, `on-success-container`, `on-warning-container`, `surface-dim`, `surface-bright`, `surface-variant`, `inverse-*`).
3. **Vistas `CAJA` y `login` con paridad parcial:** `pos/panel.html` y `caja/panel.html` aún retienen clases legacy (`18` y `7`); `clientes.html`, `cuentas_corrientes.html` y `devoluciones.html` requieren completar grilla `grid-cols-12`, filtros y tablas compactas; `login.html` dista del split técnico de referencia.
4. **Higiene git pendiente:** `/stitch_professional_erp_frontend_interface/` aún no está ignorado en `.gitignore`.

## What Changes

- Agregar `/stitch_professional_erp_frontend_interface/` a `.gitignore` (referencia local de diseño, sin versionar HTMLs con CDN).
- Completar los tokens faltantes de **Plano Nocturno** y **Papel Técnico** (y radios/elevación `1px`) en `tailwind.config.js` y `assets/stitch.input.css`, manteniendo fuentes `.woff2` locales (`Poppins` / `IBM Plex Mono`) y cero CDNs.
- Reabrir y ampliar con tareas `T8`–`T14` (sin borrar ni desmarcar `T1`–`T7`) la alineación visual completa de:
  - `templates/layouts/admin.html` y `templates/layouts/caja.html` (sidebar `220px`, topbar `48px`, bordes `1px`).
  - `templates/login.html` (paridad con `acceso_al_sistema_login/code.html`).
  - Las 11 vistas `ADMIN` + `dashboard_kpis.html` y `admin/categorias.html`, `pedidos_papelera.html`, `csv.html`, `tokens.html`.
  - Las 5 vistas `CAJA` + `caja/arqueo_ciego.html` y `caja/arqueo.html`.
- Corregir `<h1>` duplicados dentro de `<dialog>` (`proveedores.html`, `pos/panel.html`, `arqueo_ciego.html`) pasándolos a `<h2>` por accesibilidad WCAG 2.2 AA.
- Preservar 100% de IDs DOM, `hx-*`, `data-shortcut-*`, `data-hid-*`, offline-first, `i64` `es-AR` y `static/app.css` reconciliado.

## Non-goals

- Modificar `source_of_truth.md`, esquema SQLite, migraciones o lógica Rust/JS de negocio.
- Versionar `stitch_professional_erp_frontend_interface/` o introducir CDNs externos.
- Descargar fuentes externas en tiempo de ejecución.

## Falsified by

- `/stitch_professional_erp_frontend_interface/` no figura en `.gitignore`.
- Alguna de las vistas `ADMIN`, `CAJA`, `arqueo_ciego.html` o `login.html` carece de superficies tonales Ledger y `tabular-nums`, o conserva errores de navegación RBAC.
- `static/stitch.css` carece de los tokens de `mini_erp_design_system.md` o referencia CDNs externos.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` o `npx unchained check-invariants` fallan.

## Open Questions

| ID | Pregunta | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-V5-01`..`03` | Resueltas en entrevista previa (`1A`, `2A`, `3A`). | Tech Lead | Cerrado (2026-12-20). |
| `OQ-V5-04` | **Resuelto autónomamente (`4A`):** Mantener fuentes `.woff2` locales existentes (`Poppins` / `IBM Plex Mono`) hasta contar con archivos locales de `Public Sans`/`Source Sans 3`/`Source Code Pro`, respetando offline-first. | Tech Lead | Cerrado en reapertura (2026-12-20). |
