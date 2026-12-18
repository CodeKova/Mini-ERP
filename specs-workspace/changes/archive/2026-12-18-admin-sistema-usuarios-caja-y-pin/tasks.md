# Tareas: CRUD de Usuarios `CAJA` y Rotación de PIN Supervisor (`admin-sistema-usuarios-caja-y-pin`)

## Must-Be-True

- `GET /admin/sistema` y las rutas `POST /admin/sistema/usuarios*` y `POST /admin/sistema/pin-supervisor` exigen rol `ADMIN` (`403 Forbidden` para `CAJA`).
- Crear, activar/desactivar o resetear contraseña de un usuario `CAJA` exige `PIN Supervisor` válido (`Argon2id`), prohíbe mutar cuentas `ADMIN` (`403`), rechaza usernames duplicados (`409`) y registra evento en `admin_auditoria` dentro de `BEGIN IMMEDIATE`.
- Desactivar o resetear contraseña de un usuario `CAJA` revoca atómicamente todas sus sesiones activas.
- Rotar el PIN Supervisor exige contraseña actual del `ADMIN` y PIN actual (si ya existía), valida `4–8` dígitos numéricos (`422`), actualiza `pin_supervisor_hash` con `Argon2id` y registra `ROTAR_PIN_SUPERVISOR` en `admin_auditoria` sin exponer secretos.
- `templates/admin/sistema.html` sigue la gramática **Blueprint Técnico** + **Modern Web Guidance** (`<dialog>` nativos, `hx-disabled-elt="this"`, cero CDNs, cero exposición de hashes).

## Plan de Tareas

- [x] 1. **Repositorio de gestión de usuarios `CAJA` y rotación de PIN (`src/db/sistema_repo.rs`)**
  - Implementar `UsuarioCajaRow`, `UsuarioGestionError`, `listar_usuarios_caja`, `crear_usuario_caja_con_auditoria`, `cambiar_estado_usuario_caja_con_auditoria`, `resetear_password_usuario_caja_con_auditoria` y `rotar_pin_supervisor_con_auditoria` con `BEGIN IMMEDIATE` y registro en `admin_auditoria`.
  - Agregar tests unitarios en `src/db/sistema_repo.rs` cubriendo alta, duplicado (`409`), revocación de sesiones al desactivar/resetear, protección de `ADMIN` y rotación de PIN.
  - `Verify:` `cargo test sistema_repo`

- [x] 2. **Rutas HTTP `ADMIN` para usuarios `CAJA` y PIN Supervisor (`src/web/sistema_routes.rs`, `src/web/templates.rs`)**
  - Ampliar `admin_sistema_handler` con `usuarios_caja` y `tiene_pin_supervisor`.
  - Implementar `POST /admin/sistema/usuarios`, `POST /admin/sistema/usuarios/{id}/estado`, `POST /admin/sistema/usuarios/{id}/password` y `POST /admin/sistema/pin-supervisor` con hashing `Argon2id` en `spawn_blocking`, validaciones `403`/`409`/`422` y soporte JSON/HTMX/Redirect.
  - Actualizar la firma de `Templates::render_admin_sistema` en `src/web/templates.rs`.
  - `Verify:` `cargo test sistema_routes`

- [x] 3. **Plantilla Blueprint Técnico para `/admin/sistema` (`templates/admin/sistema.html`, `static/app.js` si aplica)**
  - Incorporar tabla **Operadores CAJA** (sin hashes), acciones en `<dialog>` nativos (`dlg-crear-caja`, `dlg-estado-caja`, `dlg-reset-password-caja`) y bloque/modal **Rotar PIN Supervisor** (`dlg-rotar-pin`) con `aria-labelledby`, `<label for>`, `inputmode="numeric"` y `hx-disabled-elt="this"`.
  - `Verify:` `cargo clippy --all-targets -- -D warnings`

- [x] 4. **Escenarios BDD y verificación de invariantes (`tests/steps/admin_sistema_steps.rs`)**
  - Implementar los step definitions faltantes para CRUD de usuarios `CAJA`, rotación de PIN Supervisor y validación de errores/RBAC en `tests/steps/admin_sistema_steps.rs`.
  - Ejecutar la suite completa y todas las invariantes del repositorio.
  - `Verify:` `npx unchained check-invariants`
