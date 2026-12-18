# Tareas de Implementación: `rbac-solo-admin-y-caja`

## Must-Be-True

- `INV-SEC-01`: Los únicos roles válidos en esquema SQLite (`usuarios.rol CHECK`) y en el dominio Rust (`Role`) son `ADMIN` y `CAJA`. Todo intento de persistir o parsear `VENDEDOR` falla de forma explícita.
- `INV-DB-01/02`: La migración `0010_rbac_solo_admin_y_caja.sql` es idempotente, preserva `PRAGMA foreign_keys = ON` y `WAL + FULL`, reasigna `VENDEDOR -> CAJA`, revoca sesiones de usuarios migrados y conserva intactos `pedidos.vendedor_id` y registros históricos.
- `INV-SEC-01` (Aislamiento): `CAJA` tiene acceso a `/pos/*` y `/caja/*`, y recibe `403 Forbidden` en `/admin/*`, `/api/v1/ingesta/*` y `/mcp`, sin exposición de costos, `ganancia_objetivo_bp`, márgenes, proveedores, backups ni configuración.
- Los prototipos HTML canónicos residen en `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`, sin copia en raíz ni inclusión en binarios release.

## Checklist de Tareas (ATDD)

1. **Reubicar prototipos HTML canónicos a `docs/design/`**
   - Mover `Mini-ERP — Terminal de Cajero (Blueprint Técnico)_ADMIN.html` a `docs/design/blueprint-admin.html` y `Mini-ERP — Terminal de Cajero (Blueprint Técnico)_CAJA.html` a `docs/design/blueprint-caja.html`.
   - Verify: `Test-Path docs/design/blueprint-admin.html; Test-Path docs/design/blueprint-caja.html; -not (Test-Path "Mini-ERP — Terminal de Cajero (Blueprint Técnico)_ADMIN.html")`

2. **Crear migración SQLite `0010_rbac_solo_admin_y_caja.sql` y registrarla en `src/db/migrations.rs`**
   - Reasignar `VENDEDOR -> CAJA`, revocar sesiones de cuentas migradas, reconstruir `usuarios` con `CHECK (rol IN ('ADMIN', 'CAJA'))` preservando IDs/FKs y validar `foreign_key_check`.
   - Agregar test unitario en `src/db/migrations.rs` cubriendo migración desde esquema previo con usuario `VENDEDOR`, sesión activa y pedido POS histórico.
   - Verify: `cargo test migracion`

3. **Eliminar `Role::Vendedor` del dominio, extractores RBAC y repositorios**
   - Actualizar `src/auth/rbac.rs`, `src/auth/session.rs`, `src/db/pedidos_repo.rs`, `src/db/ventas_repo.rs`, `src/domain/pedidos.rs`.
   - Verify: `cargo test auth::`

4. **Actualizar rutas web, redirecciones post-login y `templates/partials/shell.html`**
   - Eliminar ramas `vendedor` / `encargado` en `src/web/routes.rs`, `src/web/catalogo_routes.rs`, `src/web/compras_routes.rs`, `src/web/pedidos_routes.rs`, `src/web/templates.rs` y `templates/partials/shell.html`.
   - Verify: `cargo clippy --all-targets -- -D warnings`

5. **Actualizar tests de integración, step definitions (`tests/steps/**/*.rs`) y agregar pasos nuevos de migración**
   - Reemplazar referencias a `Role::Vendedor` / `"VENDEDOR"` en `tests/*.rs` y `tests/steps/*.rs`, e implementar los 2 nuevos pasos de `rbac-solo-admin-y-caja.feature` en `tests/steps/auth_steps.rs`.
   - Verify: `cargo test`

6. **Verificar invariantes y compuertas Unchained**
   - Ejecutar `npx unchained check-invariants` y `npx unchained lint --corpus specs-workspace/changes/rbac-solo-admin-y-caja`.
   - Verify: `npx unchained check-invariants`
