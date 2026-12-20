# Tasks: `admin-proveedores-contacto-y-asignacion-hid`

## Tareas de Implementación

- [x] **T1 — Migración SQLite `0015_proveedores_contacto_y_asignacion.sql`:** Agregar columnas opcionales `email`, `direccion`, `contacto_nombre`, `notas` en `proveedores`; crear tabla N:M `producto_proveedores(producto_id, proveedor_id, creado_ts, PRIMARY KEY (producto_id, proveedor_id))` con `ON DELETE CASCADE` e índice `idx_producto_proveedores_proveedor_id`.
  - Verify: `cargo test --lib db::`
- [x] **T2 — Dominio `src/domain/compras.rs`:** Ampliar `ProveedorResumen` y `NuevoProveedorInput` con campos de contacto opcionales (`#[serde(default)]`); agregar `ActualizarProveedorInput`, `ProveedorProductoItem`, `AsignarCodigoProveedorResponse`, validación de email/razón social y errores específicos sin usar `f32`/`f64`.
  - Verify: `cargo test --lib domain::compras`
- [x] **T3 — Repositorio `src/db/proveedores_repo.rs`:** Implementar `editar_proveedor`, `listar_proveedores_filtrado` (con normalización `es-AR` en Rust para `Ñ`, `Á`, `É`), `listar_productos_por_proveedor`, `asignar_producto_por_codigo` (idempotente `ya_asignado`) y `desvincular_producto_proveedor`. Agregar tests unitarios que verifiquen caso no-ASCII `es-AR` y `EXPLAIN QUERY PLAN` usando `idx_producto_proveedores_proveedor_id`.
  - Verify: `cargo test --lib db::proveedores_repo`
- [x] **T4 — Rutas HTTP/HTMX y templates (`src/web/compras_routes.rs`, `src/web/templates.rs`, `templates/admin/proveedores.html`, `static/proveedores-hid.js`):** Exponer `PUT /admin/proveedores/{id}`, `GET /admin/proveedores/{id}/productos`, `POST /admin/proveedores/{id}/productos/asignar-codigo` y `DELETE /admin/proveedores/{id}/productos/{producto_id}` bajo `RequireAdmin`; añadir `<dialog>` de alta/edición, panel de asignación en cadena USB HID con `aria-live` y conservación de foco en JS vanilla sin `parseFloat`.
  - Verify: `cargo test --lib web::compras_routes`
- [x] **T5 — Step definitions BDD (`tests/steps/compras_steps.rs` o nuevo módulo registrado) + test JS (`tests/js/proveedores-hid.test.js`):** Implementar los escenarios de `admin-proveedores-contacto-y-asignacion-hid.feature` y verificar el flujo cliente HID (limpieza, `aria-live`, conservación de foco).
  - Verify: `cargo test --test bdd && node --test tests/js/proveedores-hid.test.js`
- [x] **T6 — Compuertas finales:** Ejecutar clippy sin warnings e invariantes de Unchained.
  - Verify: `cargo clippy --all-targets -- -D warnings && npx unchained check-invariants`

## Must-Be-True

- `MBT-01`: Las columnas de contacto en `proveedores` son opcionales (`NULL`) y `#[serde(default)]`, preservando compatibilidad total con `ingesta_repo`, `mcp_repo` y `compras_steps`.
- `MBT-02`: `producto_proveedores` soporta relación N:M (`PRIMARY KEY (producto_id, proveedor_id)`) con `ON DELETE CASCADE` e índice `idx_producto_proveedores_proveedor_id` verificado vía `EXPLAIN QUERY PLAN` (sin full table scan).
- `MBT-03`: La búsqueda de proveedores por texto realiza comparación case-insensitive `es-AR` en Rust (`Ñ`, `Á`, `É`) — ej. `"ñandú"` encuentra `"ÑANDÚ ÁLAMO S.R.L."`.
- `MBT-04`: El escaneo en cadena USB HID es idempotente y no bloqueante: código ya asignado responde `200 OK` con `ya_asignado: true` sin duplicar; código inexistente o de producto inactivo responde `404 Not Found`; en todos los casos el cliente limpia el input y conserva el foco.
- `MBT-05`: Todas las rutas `/admin/proveedores*` exigen `RequireAdmin` (`INV-SEC-01`); `CAJA` recibe `403 Forbidden`.
- `MBT-06`: Cero `f32`/`f64` en `src/domain/**` y `src/db/**`, y cero `parseFloat(` en `static/proveedores-hid.js`.
