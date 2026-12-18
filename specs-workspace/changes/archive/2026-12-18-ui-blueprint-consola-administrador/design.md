# Diseño Técnico: `ui-blueprint-consola-administrador`

## 1. Decisiones de Entrevista Autónoma (`spec-interview`)

| # | Decisión | Opción Elegida | Justificación |
| :--- | :--- | :--- | :--- |
| 1 | Identificación y auditoría al revocar sesión | **1A:** Por `sesiones.id`, PIN Supervisor `Argon2id`, bloqueo de auto-revocación (`409`) y registro en `admin_auditoria`. | Cumple `INV-SEC-01` y evita exponer `token_hash` o tokens en el DOM. |
| 2 | Sanitización de variables `ERP_*` | **2A:** Lista blanca explícita desde `Config` (`src/config.rs`), enmascarando credenciales embebidas si existieran. | Evita fuga de entorno (`std::env::vars()`) y mantiene paridad con `Config`. |
| 3 | Confirmación explícita de acciones sensibles | **3A:** `<dialog>` nativo modal (`aria-labelledby`, `Esc`, `hx-disabled-elt="this"`) + `aria-live="polite"`. | Alineado con Modern Web Guidance (`dialog`, `accessibility`). |
| 4 | Integración Blueprint de vistas ADMIN | **4A:** Vistas MiniJinja SSR sobre `base.html` + `shell.html` con enlace `/admin/sistema` y clases Blueprint. | Mantiene arquitectura SSR + HTMX y paridad con `docs/design/blueprint-admin.html`. |
| 5 | Manejo de errores y casos borde | **5A:** `403` para rol `CAJA` o PIN inválido, `404` sesión inexistente, `409` sesión propia o ya revocada. | Semántica HTTP determinista y verificable en BDD. |

## 2. Arquitectura y Contratos

### 2.1 Migración `0011_admin_sistema_auditoria.sql`
- Crear tabla append-only `admin_auditoria`:
  - `id INTEGER PRIMARY KEY AUTOINCREMENT`
  - `usuario_id INTEGER NOT NULL REFERENCES usuarios(id)`
  - `accion TEXT NOT NULL` (ej. `'REVOCAR_SESION'`)
  - `objetivo_tipo TEXT NOT NULL` (ej. `'sesion'`)
  - `objetivo_id TEXT NOT NULL`
  - `detalle TEXT`
  - `creado_ts INTEGER NOT NULL`

### 2.2 Módulo `src/web/sistema_routes.rs` (y `src/db/sistema_repo.rs`)
- `GET /admin/sistema` (`RequireAdmin`):
  - Consulta estado real de `PRAGMA journal_mode`, `PRAGMA synchronous`, `PRAGMA foreign_keys`, versión SQLite (`sqlite_version()`) y estado de las 6 invariantes (`INV-DB-01..03`, `INV-MONEY-01..02`, `INV-PERF-01`, `INV-SEC-01`) en formato read-only.
  - Lista sesiones de `sesiones JOIN usuarios` ordenadas por `creado_ts DESC` mostrando `sesion_id`, `username`, `rol`, `creado_ts`, `expira_ts`, `estado` (`ACTIVA` / `REVOCADA` / `EXPIRADA`) y `es_actual` (`bool`). Nunca expone `token_hash`.
  - Lista variables `ERP_*` desde `AppState.config` mediante lista blanca explícita (`ERP_DB_PATH`, `ERP_BIND_ADDR`, `ERP_COOKIE_SECURE`, `ERP_BUSY_TIMEOUT_MS`, `ERP_SESSION_TTL_HOURS`, `ERP_HID_MAX_INTERVAL_MS`, `ERP_BACKUP_DIR`, `ERP_BACKUP_EXTERNAL_DIR`, `ERP_BACKUP_SCHEDULE_HOUR`, `ERP_BACKUP_RETENTION_DAILY`, `ERP_BACKUP_RETENTION_WEEKLY`, `ERP_BACKUP_RETENTION_MONTHLY`, `ERP_MCP_CONFIRM_TTL_SECS`).
- `POST /admin/sistema/sesiones/{id}/revocar` (`RequireAdmin`):
  - Recibe `pin_supervisor` en formulario (`Form`).
  - Verifica `verify_supervisor_pin` (`Argon2id`); si falla devuelve `403 Forbidden`.
  - Si `id` corresponde a la sesión actual del `RequireAdmin`, devuelve `409 Conflict`.
  - Si la sesión no existe devuelve `404 Not Found`; si ya está revocada devuelve `409 Conflict`.
  - Ejecuta en transacción `writer` (`BEGIN IMMEDIATE`): `UPDATE sesiones SET revocada_ts = ?1 WHERE id = ?2 AND revocada_ts IS NULL` + `INSERT INTO admin_auditoria (...)`.

### 2.3 Guía Modern Web Guidance Aplicada
- **`dialog` & `declarative-dialog-popover-control`:** Modales nativos `<dialog>` con `showModal()`, `aria-labelledby`, foco inicial en acción segura/campo PIN y cierre con `Esc`; popovers nativos con `popover="auto"` para `/health` y atajos `?`.
- **`responsive-table` & `accessibility`:** Envoltorio `.table-wrap` con scroll horizontal accesible, `<th scope="col">`, `font-variant-numeric: tabular-nums` en montos/IDs/latencias, `content-visibility: auto` en tablas extensas y regiones `aria-live="polite"`.

### 2.4 Notas sobre `source_of_truth.md`
- Ninguna enmienda requerida sobre `source_of_truth.md`. Todas las rutas, invariantes e idioma `es-AR` respetan el documento canónico.
