# Propuesta: Consola de Administrador Blueprint Técnico y Monitor `/admin/sistema`

**Change ID:** `ui-blueprint-consola-administrador`  
**Risk Tier:** Tier 2 (Evolución UI sobre backend existente + endpoint administrativo acotado)  
**Horizonte:** `now`  
**Dependencia:** `ui-blueprint-tokens-shell-y-login` (archivado)

## Why

Las vistas administrativas (`/admin/panel`, `/admin/alertas`, `/admin/backups` y `/admin/codigos`) aún utilizan estructuras HTML previas a la gramática **Blueprint Técnico** (`docs/design/blueprint-admin.html`) y carecen de confirmaciones modales accesibles para acciones sensibles. Además, el administrador necesita `GET /admin/sistema` para auditar en vivo las 6 invariantes del núcleo, inspeccionar variables `ERP_*` sanitizadas y revocar sesiones activas con PIN Supervisor (`Argon2id`) y auditoría.

## What Changes

1. **Migración de vistas ADMIN a Blueprint Técnico (`docs/design/blueprint-admin.html`):**
   - Actualizar `templates/admin/dashboard.html`, `dashboard_kpis.html`, `alertas.html`, `backups.html` y `codigos.html` usando `.panel`, `.kpi-grid`, `.tech-table`, `.badge--*`, `tabular-nums`, `content-visibility: auto`, popover de `/health` y atajos `?`.
   - Agregar el enlace `Sistema` (`/admin/sistema`) en `templates/partials/shell.html` exclusivamente para el rol `ADMIN`.
2. **Confirmación explícita con `<dialog>` nativo (Modern Web Guidance):**
   - Envolver acciones sensibles (ejecutar Backup 3-2-1 manual, reactivar producto sin rotación, eliminar código de catálogo y revocar sesión activa) en `<dialog>` modales accesibles (`aria-labelledby`, cierre con `Esc`, `hx-disabled-elt="this"` y feedback en región `aria-live="polite"`).
3. **Nueva ruta `GET /admin/sistema` y revocación protegida:**
   - Exponer `GET /admin/sistema` (solo `ADMIN`, `403 Forbidden` para `CAJA`) con monitor read-only de las 6 invariantes (`INV-DB-01..03`, `INV-MONEY-01..02`, `INV-PERF-01`, `INV-SEC-01`), tabla sanitizada de variables `ERP_*` (lista blanca desde `Config`) y tabla de sesiones activas sin exponer tokens.
   - Exponer `POST /admin/sistema/sesiones/{id}/revocar` protegido por PIN Supervisor (`Argon2id`), impidiendo auto-revocación de la sesión actual (`409 Conflict`) y registrando la acción en la tabla inmutable `admin_auditoria` (migración `0011`).

## Non-goals

- CRUD de usuarios `CAJA` y rotación de PIN Supervisor desde la UI (diferido a `OQ-NEXT-01` / `admin-sistema-usuarios-caja-y-pin`).
- Migración Blueprint de `/admin/compras`, `/admin/proveedores`, Comparador y Remarcador/CSV (pertenece al siguiente incremento `ui-blueprint-compras-proveedores-remarcador`).
- Auditoría formal WCAG 2.2 AA transversal de toda la aplicación (pertenece a `ui-blueprint-wcag-fallbacks-y-limpieza`).
- Modificación de `source_of_truth.md` o de las 6 invariantes del núcleo.

## Falsified by

- Un usuario `CAJA` logra acceder a `GET /admin/sistema` o revocar sesiones (`!= 403`).
- `POST /admin/sistema/sesiones/{id}/revocar` revoca una sesión con PIN inválido o sin dejar registro en `admin_auditoria`.
- `GET /admin/sistema` expone secretos, `token_hash` o variables fuera de la lista blanca `ERP_*`.
- Alguna vista ADMIN solicita recursos a CDNs externos o ejecuta acciones sensibles sin `<dialog>` de confirmación.
- Falla `cargo test`, `cargo clippy --all-targets -- -D warnings` o `npx unchained check-invariants`.

## Open Questions

| ID | Pregunta | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-NEXT-01` | Alcance del CRUD de usuarios `CAJA` y rotación de PIN Supervisor desde `/admin/sistema`. | Product Owner | Antes de iniciar `/spec-propose` de `admin-sistema-usuarios-caja-y-pin`. |
