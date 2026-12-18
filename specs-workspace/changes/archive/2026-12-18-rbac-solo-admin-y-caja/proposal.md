# Propuesta: Consolidación RBAC a `ADMIN` y `CAJA` (`rbac-solo-admin-y-caja`)

**Risk Tier:** Tier 3 (Seguridad `INV-SEC-01`, migración reconstructiva de esquema SQLite, revocación de sesiones y actualización transversal de 10 especificaciones vivas).

## Why

El comercio opera únicamente con dos perfiles reales: administración (`ADMIN`) y operación integral de mostrador/caja (`CAJA`). Mantener el rol legado `VENDEDOR` fragmenta los extractores Axum, duplica ramas en plantillas (`shell.html`), genera fricción operativa en mostrador/caja y contradice la evolución v2.0 definida en [UI.md](../../../UI.md) y [source_of_truth.md](../../../source_of_truth.md).

## What Changes

1. **Migración SQLite `0010_rbac_solo_admin_y_caja.sql`:**
   - Reasignar en `usuarios` todo `rol = 'VENDEDOR'` a `rol = 'CAJA'`.
   - Reconstruir la tabla `usuarios` restringiendo el `CHECK` a `rol IN ('ADMIN', 'CAJA')` y preservando intactos los IDs y claves foráneas (`pedidos.vendedor_id`, `sesiones`, `caja_turnos`).
   - Revocar las sesiones activas pertenecientes a cuentas migradas desde `VENDEDOR` para forzar re-login con el rol consolidado.
   - Preservar intactos todos los Pedidos POS históricos y la compatibilidad estructural de columnas existentes (`pedidos.vendedor_id`, `config_comercio.tope_descuento_vendedor_bp`).
2. **Dominio, Auth y Web (`src/` y `templates/`):**
   - Eliminar `Role::Vendedor` de `src/auth/rbac.rs` (`Role::parse("VENDEDOR")` retorna `None`) y mantener `RequirePos` (`Area::Pos`) accesible exclusivamente para `ADMIN` y `CAJA`.
   - Simplificar lógica de topes/cancelación en `src/db/pedidos_repo.rs` y `src/db/ventas_repo.rs` sin ramas de `Role::Vendedor`.
   - Simplificar `templates/partials/shell.html` y rutas de redirección post-login para operar únicamente con `ADMIN` y `CAJA` (eliminando ramas `encargado` y `vendedor`).
3. **Prototipos HTML canónicos y Especificaciones:**
   - Mover los dos prototipos HTML de la raíz del repositorio a `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`, asegurando que queden excluidos de los binarios de release (`include_str!`/`include_bytes!`).
   - Consolidar las especificaciones vivas en `specs-workspace/specs/` reemplazando `VENDEDOR` por `CAJA` y agregando la especificación ejecutiva de la migración y aislamiento `INV-SEC-01`.

## Non-goals

- Rediseñar estilos, tokens CSS o vistas del sistema "Blueprint Técnico" (corresponde a `ui-blueprint-tokens-shell-y-login`, `ui-blueprint-terminal-cajero` y `ui-blueprint-consola-administrador`).
- Implementar CRUD de usuarios `CAJA` o rotación de PIN desde la UI (`OQ-NEXT-01` en `next`).
- Renombrar columnas históricas en SQLite (`pedidos.vendedor_id`) ni eliminar `config_comercio.tope_descuento_vendedor_bp`.
- Soportar roles distintos de `ADMIN` y `CAJA` (por ejemplo `encargado` o `VENDEDOR`).

## Falsified by

- Cualquier usuario con `rol = 'VENDEDOR'` subsiste tras aplicar la migración o puede insertarse en `usuarios`.
- Una sesión previa de un usuario migrado desde `VENDEDOR` sigue siendo válida tras la migración.
- `Role::parse("VENDEDOR")` es aceptado o un usuario `CAJA` logra acceder a costos, `ganancia_objetivo_bp`, márgenes, proveedores, backups, tokens o configuración administrativa (`INV-SEC-01`).
- Los Pedidos POS históricos pierden su `vendedor_id` o estado tras la migración.
- Los prototipos HTML permanecen en la raíz del repositorio o son embebidos en el binario `erp-mini`.

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-RBAC-01` | ¿Cuándo actualizar la referencia textual `migración 0009` → `migración 0010` en `source_of_truth.md` y `UI.md`? | Usuario / Tech Lead | Confirmación humana explícita antes de editar `source_of_truth.md` al archivar o tras `/spec-verify`. |
