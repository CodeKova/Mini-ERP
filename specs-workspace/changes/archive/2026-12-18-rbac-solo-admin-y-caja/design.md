# Diseño Técnico: Consolidación RBAC a `ADMIN` y `CAJA` (`rbac-solo-admin-y-caja`)

## 1. Contexto y Hallazgos de Exploración

- **Numeración real de migraciones:** `migrations/0009_api_ingesta_y_tokens.sql` ya existe y está registrada en `src/db/migrations.rs`. Por lo tanto, la migración de consolidación RBAC debe numerarse como **`migrations/0010_rbac_solo_admin_y_caja.sql`**.
- **Nota para `source_of_truth.md` (prohibido editar sin confirmación humana):** En `source_of_truth.md` (§3.1 `INV-SEC-01`) y `UI.md` (§2.1 / §5) se menciona `migración 0009`. Se documenta en `SOURCE_OF_TRUTH_NOTES` para solicitar confirmación humana y alinear a `0010` tras `/spec-verify`.
- **Estado actual del código:**
  - `src/auth/rbac.rs` define `Role::{Admin, Caja, Vendedor}` y `Area::{Admin, Caja, Pos}`.
  - `src/db/pedidos_repo.rs` distingue `Role::Vendedor` para cancelar solo sus propios pedidos en estado `PENDIENTE`. Al consolidar en `CAJA`, todo operador `CAJA` (o `ADMIN`) hereda la capacidad de operar en mostrador POS y en Caja, respetando el bloqueo por terminal (`terminal_lock_id` + `locked_at` < 600 s).
  - `templates/partials/shell.html` contiene ramas muertas/legadas (`encargado`, `cajero`, `else` para vendedor). Debe consolidarse estrictamente a `ADMIN` y `CAJA`.
  - Existen en raíz: `Mini-ERP — Terminal de Cajero (Blueprint Técnico)_ADMIN.html` y `Mini-ERP — Terminal de Cajero (Blueprint Técnico)_CAJA.html`.

## 2. Diseño de Migración `0010_rbac_solo_admin_y_caja.sql`

SQLite no permite `ALTER TABLE ... DROP/MODIFY CONSTRAINT` sobre un `CHECK` existente. Además, `usuarios` es referenciada por claves foráneas (`sesiones`, `pedidos`, `caja_turnos`, `api_tokens`, etc.) con `PRAGMA foreign_keys = ON`.

El patrón seguro e idempotente dentro del escritor único (`run_migrations`) es:

1. Revocar sesiones de usuarios actualmente con `rol = 'VENDEDOR'`:
   ```sql
   DELETE FROM sesiones
   WHERE usuario_id IN (SELECT id FROM usuarios WHERE rol = 'VENDEDOR');
   ```
   *(Alternativamente `UPDATE sesiones SET revocado_ts = strftime('%s','now') ...`; como `sesiones` usa `revocado INTEGER NOT NULL DEFAULT 0` o `expira_ts`, verificaremos el esquema exacto de `sesiones` en `0001_init.sql` durante `/spec-apply` para usar la columna exacta de revocación o `DELETE` limpio, asegurando que `validate_session` rechace la sesión).*
2. Reconstruir `usuarios` preservando IDs y sin romper FKs:
   - Como `run_migrations` ejecuta `execute_batch(sql)`, en SQLite `PRAGMA foreign_keys = OFF` debe ejecutarse **fuera** de una transacción activa si la migración se corre dentro de transacción, o bien `run_migrations` corre cada archivo fuera de transacción explícita. Verificaremos en `src/db/database.rs` cómo se invoca `run_migrations` para garantizar que `PRAGMA foreign_keys = OFF; BEGIN IMMEDIATE; ... COMMIT; PRAGMA foreign_keys = ON;` (y `PRAGMA foreign_key_check;`) funcione sin errores y deje `foreign_keys = ON` verificado.
   - Copiar todos los registros transformando `CASE WHEN rol = 'VENDEDOR' THEN 'CAJA' ELSE rol END`.
   - Nuevo constraint: `rol TEXT NOT NULL CHECK (rol IN ('ADMIN', 'CAJA'))`.
   - Recrear índices originales de `usuarios`.

## 3. Contratos RBAC y Aislamiento (`INV-SEC-01`)

- **`Role` en `src/auth/rbac.rs`:**
  - `pub enum Role { Admin, Caja }` (se elimina `Role::Vendedor`).
  - `Role::parse("VENDEDOR")` retorna `None`.
  - `Role::can_access`:
    - `Admin => true`
    - `Caja => matches!(area, Area::Caja | Area::Pos)`
  - `RequirePos` se mantiene para endpoints `/pos/*` autorizando `ADMIN` y `CAJA`.
- **Redirección web post-login (`src/web/routes.rs`):**
  - `Role::Admin => "/admin/panel"`
  - `Role::Caja => "/caja/panel"` (o `/pos/panel` según contrato actual de Caja; `web-ui-design-system-y-shell.feature` espera `/caja/panel` para `CAJA` y en `/pos/panel` también puede acceder directamente). Verificaremos los tests existentes en `web_ui_steps.rs` para mantener coherencia.
- **Aislamiento de `CAJA`:**
  - Toda ruta `/admin/*`, `/api/v1/ingesta/*` y `/mcp` exige `RequireAdmin` (`403 Forbidden` para `CAJA`).
  - Ninguna vista o endpoint accesible por `CAJA` (`/pos/*`, `/caja/*`) expone `costo_centavos`, `ganancia_objetivo_bp`, márgenes, proveedores, backups ni configuración comercial.

## 4. Reubicación de Prototipos HTML

- Mover:
  - `Mini-ERP — Terminal de Cajero (Blueprint Técnico)_ADMIN.html` → `docs/design/blueprint-admin.html`
  - `Mini-ERP — Terminal de Cajero (Blueprint Técnico)_CAJA.html` → `docs/design/blueprint-caja.html`
- Confirmar que `src/` no contiene ningún `include_str!` ni `include_bytes!` hacia `docs/design/`.

## 5. Estrategia de Pruebas y Pirámide (Tier 3)

- **Tests unitarios / integración (`cargo test`):**
  - Test de migración `0010` en `src/db/migrations.rs`: crea usuarios `ADMIN`, `CAJA` y `VENDEDOR` (en esquema pre-0010), sesiones activas y pedidos POS históricos; ejecuta `0010` y verifica: `VENDEDOR -> CAJA`, `CHECK` rechaza nuevo `'VENDEDOR'`, sesión del migrado rechazada, sesión de `ADMIN` preservada, `pedidos.vendedor_id` y total intactos.
  - Tests de `Role::parse("VENDEDOR").is_none()` en `src/auth/`.
  - Actualización de fixtures/tests de integración en `tests/*.rs` que sembraban `'VENDEDOR'` o `Role::Vendedor`.
- **BDD (`cucumber-rs`):**
  - Reutilización de pasos existentes de `tests/steps/*.rs` (`un núcleo de persistencia iniciado sobre disco real`, `un usuario autenticado con rol "<rol>"`, etc.).
  - Actualización de los 10 `.feature` existentes vía `delta.yaml` v2 y adición de `rbac-solo-admin-y-caja.feature`.
