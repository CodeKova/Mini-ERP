# Tareas: `ui-stitch-admin-config-y-verificacion`

## Tareas de Implementación y Verificación

- [x] **T1 — Migrar `remarcador.html` a `layouts/admin.html` y adaptar estética Ledger**
  - Cambiar `{% extends "base.html" %}` por `{% extends "layouts/admin.html" %}` en `templates/admin/remarcador.html` y preservar el formulario `hx-post="/admin/remarcador/preview"`, historial y `<dialog id="dlg-confirmar-remarcador">` con aritmética `i64` (`pct_bp`, `ars`) sin `parseFloat(`.
  - **Verify:** `cargo test --test bdd ui-stitch-admin-config-y-verificacion` (o `Select-String templates/admin/remarcador.html -Pattern 'layouts/admin.html'`)
  - **Must-Be-True:** `templates/admin/remarcador.html` extiende `layouts/admin.html`, expone el selector de tema `#btn-theme` / `data-theme-toggle`, badge de turno en topbar y cero CDNs externos.

- [x] **T2 — Migrar `codigos.html` a `layouts/admin.html` y adaptar estética Ledger**
  - Cambiar `{% extends "base.html" %}` por `{% extends "layouts/admin.html" %}` en `templates/admin/codigos.html`, asegurando regiones accesibles en la tabla de productos y preservando `#admin-codigos-filtro`, `catalogo-admin.js` y los 4 diálogos `<dialog>` de alta/edición/desvinculación.
  - **Verify:** `Select-String templates/admin/codigos.html -Pattern 'layouts/admin.html'`
  - **Must-Be-True:** `templates/admin/codigos.html` extiende `layouts/admin.html`, mantiene búsqueda en tiempo real y CRUD de códigos EAN-13/SKU bajo RBAC `ADMIN`.

- [x] **T3 — Migrar `medios_pago.html` a `layouts/admin.html` y asegurar accesibilidad de tabla**
  - Cambiar `{% extends "base.html" %}` por `{% extends "layouts/admin.html" %}` en `templates/admin/medios_pago.html`, agregar `tabindex="0" role="region" aria-labelledby="..."` (o `aria-label`) al `.table-wrap`, y preservar `hx-post="/admin/medios-pago"`, edición por fila en `medios_pago_row.html` y aviso legal Ley 25.065.
  - **Verify:** `Select-String templates/admin/medios_pago.html -Pattern 'layouts/admin.html','role="region"'`
  - **Must-Be-True:** `templates/admin/medios_pago.html` extiende `layouts/admin.html`, tiene región desplazable accesible y conserva recargos en basis points y centavos.

- [x] **T4 — Migrar `backups.html` a `layouts/admin.html` y preservar ejecución manual `VACUUM INTO`**
  - Cambiar `{% extends "base.html" %}` por `{% extends "layouts/admin.html" %}` en `templates/admin/backups.html`, preservando `POST /admin/backups/ejecutar`, `<dialog id="dlg-ejecutar-backup">` e historial inmutable de backups (sin restauración destructiva en caliente).
  - **Verify:** `Select-String templates/admin/backups.html -Pattern 'layouts/admin.html'`
  - **Must-Be-True:** `templates/admin/backups.html` extiende `layouts/admin.html`, conserva el disparo manual de backup 3-2-1 y la tabla accesible.

- [x] **T5 — Migrar `sistema.html` a `layouts/admin.html` y adaptar estética Ledger**
  - Cambiar `{% extends "base.html" %}` por `{% extends "layouts/admin.html" %}` en `templates/admin/sistema.html`, preservando invariantes read-only, variables `ERP_*` sanitizadas, gestión de operadores `CAJA`, sesiones y rotación de PIN Supervisor `Argon2id`.
  - **Verify:** `Select-String templates/admin/sistema.html -Pattern 'layouts/admin.html'`
  - **Must-Be-True:** `templates/admin/sistema.html` extiende `layouts/admin.html`, conserva todos los diálogos de seguridad con PIN Supervisor `Argon2id` y cero CDNs externos.

- [x] **T6 — Implementar step definitions BDD en `tests/steps/` para las 5 vistas y la verificación integral de ambos sidebars**
  - Crear `tests/steps/admin_config_steps.rs` (registrado en `tests/steps/mod.rs`) reutilizando los pasos existentes de `admin_operacion_steps.rs` / `web_ui_steps.rs` y agregando aserciones para:
    - los 5 contratos específicos (`remarcador`, `codigos`, `medios-pago`, `backups`, `sistema`),
    - las 16 rutas del sidebar `ADMIN` (`200 OK`, tema dual `#btn-theme` / `data-theme-toggle`, `hx-get="/health"`, cero CDNs),
    - las 14 rutas exclusivas `ADMIN` rechazando a `CAJA` por RBAC,
    - las 5 rutas del sidebar `CAJA` (`200 OK`, tema dual, `hx-get="/health"`, cero CDNs).
  - **Verify:** `cargo test --test bdd`
  - **Must-Be-True:** Todos los escenarios de `ui-stitch-admin-config-y-verificacion.feature` y las specs vivas existentes pasan en verde.

- [x] **T7 — Recompilar `static/stitch.css` solo si se agregan clases Tailwind nuevas y ejecutar compuertas completas**
  - Si se agregaron utilidades nuevas en plantillas, recompilar offline manteniendo `node_modules/` fuera de git. Ejecutar la suite completa de compuertas.
  - **Verify:** `cargo clippy --all-targets -- -D warnings; if ($LASTEXITCODE -ne 0) { exit 1 }; cargo test; if ($LASTEXITCODE -ne 0) { exit 1 }; npx unchained lint specs-workspace/specs --corpus; if ($LASTEXITCODE -ne 0) { exit 1 }; npx unchained check-invariants`
  - **Must-Be-True:** Cero warnings en Clippy, `cargo test` verde, `lint --corpus` verde y `check-invariants` verde (incluyendo `no-float-domain-db` y `no-parsefloat-static-js`).

## Must-Be-True

1. Las 5 pantallas `ADMIN` (`remarcador`, `codigos`, `medios-pago`, `backups`, `sistema`) extienden `templates/layouts/admin.html`, cargan `static/stitch.css` y `static/app.css`, exponen `#btn-theme` / `data-theme-toggle` (`Plano Nocturno` / `Papel Técnico`), `hx-get="/health"` y `hx-get="/caja/turno-badge"`, y omiten referencias a CDNs externos.
2. Las 16 rutas del sidebar `ADMIN` y las 5 rutas del sidebar `CAJA` responden `200 OK` al rol autorizado con tema dual, `/health` y cero CDNs; las 14 rutas exclusivas `ADMIN` deniegan acceso (`403`/redirección RBAC) a `CAJA`.
3. Todas las tablas de las 5 vistas target tienen encabezados semánticos (`scope="col"`) y región desplazable accesible (`tabindex="0" role="region"`).
4. Ningún archivo de `src/domain/**` o `src/db/**` introduce `f32`/`f64`, y ningún JS propio en `static/*.js` introduce `parseFloat(`.
5. `cargo test`, `cargo clippy --all-targets -- -D warnings`, `npx unchained lint specs-workspace/specs --corpus` y `npx unchained check-invariants` finalizan con código de salida `0`.
