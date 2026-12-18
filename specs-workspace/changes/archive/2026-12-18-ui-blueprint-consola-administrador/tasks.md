# Tareas: `ui-blueprint-consola-administrador`

## Must-Be-True

- `GET /admin/sistema` y `POST /admin/sistema/sesiones/{id}/revocar` exigen rol `ADMIN` (`403 Forbidden` para `CAJA`).
- La revocación de sesión exige PIN Supervisor (`Argon2id`), rechaza auto-revocación con `409 Conflict` y escribe en `admin_auditoria` dentro de la misma transacción `BEGIN IMMEDIATE`.
- `GET /admin/sistema` expone las 6 invariantes en modo read-only, variables `ERP_*` desde lista blanca de `Config` y sesiones sin exponer `token_hash` ni tokens.
- Todas las vistas ADMIN (`/admin/panel`, `/admin/alertas`, `/admin/backups`, `/admin/codigos`, `/admin/sistema`) usan la gramática Blueprint Técnico (`docs/design/blueprint-admin.html`) sin CDNs externos y protegen acciones sensibles con `<dialog>` modal nativo.
- `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npx unchained check-invariants` y `npx unchained lint specs-workspace/specs --corpus` pasan en verde.

## Checklist de Tareas (ATDD)

- [x] 1. **Migración y repositorio de sistema/auditoría (`migrations/0011_admin_sistema_auditoria.sql`, `src/db/sistema_repo.rs`)**
  - Crear tabla inmutable `admin_auditoria`.
  - Implementar consultas read-only de estado SQLite/invariantes y sesiones activas (sin `token_hash`), más transacción atómica de revocación + auditoría.
  - Verify: `cargo test db::sistema_repo`

- [x] 2. **Rutas y sanitización de `/admin/sistema` (`src/web/sistema_routes.rs`, `src/web/routes.rs`, `src/web/templates.rs`)**
  - Implementar `GET /admin/sistema` con lista blanca de variables `ERP_*` sanitizadas desde `Config`, 6 invariantes y sesiones activas.
  - Implementar `POST /admin/sistema/sesiones/{id}/revocar` con verificación `Argon2id` de PIN Supervisor, bloqueo de auto-revocación (`409`) y registro en `admin_auditoria`.
  - Verify: `cargo test sistema`

- [x] 3. **Migración Blueprint de vistas ADMIN y `<dialog>` de confirmación (`templates/partials/shell.html`, `templates/admin/*.html`, `static/app.css`)**
  - Agregar enlace `/admin/sistema` al App Shell de `ADMIN` y popover rápido `/health`.
  - Actualizar `dashboard.html`, `dashboard_kpis.html`, `alertas.html`, `backups.html`, `codigos.html` y crear `sistema.html` siguiendo `docs/design/blueprint-admin.html` y Modern Web Guidance (`dialog`, `responsive-table`, `accessibility`).
  - Envolver acciones sensibles en `<dialog>` nativos con `hx-disabled-elt="this"` y `aria-live="polite"`.
  - Verify: `cargo clippy --all-targets -- -D warnings`

- [x] 4. **Step definitions BDD y pruebas integrales (`tests/steps/admin_sistema_steps.rs`, `tests/steps/mod.rs`)**
  - Implementar los pasos BDD faltantes de `ui-blueprint-consola-administrador.feature` reutilizando pasos existentes de App Shell y RBAC.
  - Verify: `cargo test; npx unchained check-invariants`
