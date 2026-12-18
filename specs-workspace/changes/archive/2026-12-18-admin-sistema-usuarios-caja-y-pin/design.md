# Diseño Técnico: CRUD de Usuarios `CAJA` y Rotación de PIN Supervisor (`admin-sistema-usuarios-caja-y-pin`)

## 1. Decisiones de Entrevista Autónoma (`1A 2A 3A 4A 5A`)

| # | Decisión | Elección | Justificación |
| :--- | :--- | :--- | :--- |
| 1 | Alcance CRUD `CAJA` | **1A:** Alta, activar/desactivar (`activo = 0/1`) y reset de contraseña sobre `CAJA` únicamente; PIN Supervisor + `admin_auditoria`. | Preserva historial de `ventas`/`turnos`/`auditoria`, evita escalada de privilegios y cumple `INV-DB-02` e `INV-SEC-01`. |
| 2 | Rotación de PIN Supervisor | **2A:** Formulario/modal en `/admin/sistema` exige contraseña actual del `ADMIN` + PIN actual (si `pin_supervisor_hash IS NOT NULL`) + nuevo PIN (`4–8` dígitos) y confirmación. | Cubre tanto alta inicial de PIN como rotación segura sin depender de CLI. |
| 3 | Integridad de sesiones y bordes | **3A:** Desactivar o resetear contraseña revoca atómicamente todas las sesiones activas del usuario objetivo; `409` en username duplicado, `403` si PIN/clave inválidos o objetivo `ADMIN`, `422` si formato inválido. | Cierra sesiones comprometidas al instante y valida bordes sin mutar estado ante error. |
| 4 | Integración UI Blueprint | **4A:** Ampliar `templates/admin/sistema.html` con tabla `Operadores CAJA`, `<dialog>` nativos y panel/modal de rotación de PIN bajo gramática Blueprint Técnico. | Cohesivo con `GET /admin/sistema`, cero CDNs y alineado a Modern Web Guidance. |
| 5 | Estrategia de pruebas | **5A:** Unit tests en `sistema_repo.rs` + BDD HTTP `oneshot` en `tests/steps/admin_sistema_steps.rs` sobre SQLite real en disco. | Mantiene pirámide `<= 10%` UI E2E y reutiliza steps existentes. |

## 2. Contratos de Persistencia (`src/db/sistema_repo.rs`)

No requiere nueva migración SQLite: reutiliza las tablas existentes `usuarios`, `sesiones` y `admin_auditoria` (`migrations/0011_admin_sistema_auditoria.sql`).

### 2.1 Estructuras y Operaciones

- `UsuarioCajaRow`: `id`, `username`, `activo: bool`, `creado_ts: i64`, `sesiones_activas: i64`. Nunca incluye `password_hash` ni `pin_supervisor_hash`.
- `listar_usuarios_caja(db) -> Result<Vec<UsuarioCajaRow>, DbError>`: consulta `DbReader` sobre `usuarios WHERE rol = 'CAJA'` ordenado por `username ASC`.
- `crear_usuario_caja_con_auditoria(db, actor_user_id, username, password_hash, detalle) -> Result<i64, UsuarioGestionError>`:
  - Valida `username` no vacío (`3..=32` chars alfanuméricos/`_`/`-`/`.`).
  - Ejecuta `BEGIN IMMEDIATE` vía `db.writer().execute(...)`: inserta en `usuarios` con `rol = 'CAJA'`, `activo = 1`, `pin_supervisor_hash = NULL`; ante `UNIQUE` conflict retorna `UsuarioGestionError::UsernameDuplicado` (`409 Conflict`).
  - Registra `CREAR_USUARIO_CAJA` en `admin_auditoria` (`objetivo_tipo = 'USUARIO'`, `objetivo_id = new_id`).
- `cambiar_estado_usuario_caja_con_auditoria(db, actor_user_id, target_user_id, activo, detalle) -> Result<(), UsuarioGestionError>`:
  - Verifica que el objetivo exista (`404` si no) y tenga `rol = 'CAJA'` (`403` `ObjetivoProtegido` si es `ADMIN`).
  - Actualiza `activo = ?1`. Si `activo == false`, revoca todas sus sesiones activas (`UPDATE sesiones SET revocada_ts = ?1 WHERE usuario_id = ?2 AND revocada_ts IS NULL`).
  - Registra `DESACTIVAR_USUARIO_CAJA` o `ACTIVAR_USUARIO_CAJA` en `admin_auditoria`.
- `resetear_password_usuario_caja_con_auditoria(db, actor_user_id, target_user_id, new_password_hash, detalle) -> Result<(), UsuarioGestionError>`:
  - Verifica existencia y `rol = 'CAJA'`.
  - Actualiza `password_hash` y revoca todas sus sesiones activas en la misma transacción `BEGIN IMMEDIATE`.
  - Registra `RESETEAR_PASSWORD_CAJA` en `admin_auditoria`.
- `rotar_pin_supervisor_con_auditoria(db, actor_user_id, new_pin_hash) -> Result<(), DbError>`:
  - Actualiza `pin_supervisor_hash = ?1` para `WHERE id = ?2 AND rol = 'ADMIN' AND activo = 1`.
  - Registra `ROTAR_PIN_SUPERVISOR` en `admin_auditoria` (`objetivo_tipo = 'USUARIO'`, `objetivo_id = actor_user_id`, sin incluir el PIN en `detalle`).

Todos los hashes `Argon2id` (`hash_secret` / `verify_secret`) se ejecutan fuera del lock de escritura SQLite usando `tokio::task::spawn_blocking` para no bloquear el runtime Tokio ni retener `BEGIN IMMEDIATE`.

## 3. Contratos HTTP (`src/web/sistema_routes.rs`)

Todas las rutas exigen `RequireAdmin`:

- `GET /admin/sistema`: además de `estado`, `variables_erp`, `sesiones` y `auditoria`, consulta `usuarios_caja` y un booleano `tiene_pin_supervisor` para el `ADMIN` actual. En modo `Accept: application/json` incluye `"usuarios_caja"` y `"tiene_pin_supervisor"`.
- `POST /admin/sistema/usuarios`:
  - Campos: `username`, `password`, `pin_supervisor`.
  - Validaciones: formato `username` (`3..=32` chars `[a-zA-Z0-9_.-]`), `password.len() >= 6` (`422` si falla), `verify_supervisor_pin` (`403` si falla), `409` si username duplicado.
- `POST /admin/sistema/usuarios/{id}/estado`:
  - Campos: `activo` (`"1"` / `"0"` / `"true"` / `"false"`), `pin_supervisor`, `detalle` opcional.
  - Validaciones: `verify_supervisor_pin` (`403`), objetivo existente (`404`) y `rol == "CAJA"` (`403`).
- `POST /admin/sistema/usuarios/{id}/password`:
  - Campos: `new_password`, `pin_supervisor`.
  - Validaciones: `new_password.len() >= 6` (`422`), `verify_supervisor_pin` (`403`), objetivo `CAJA` (`403`/`404`).
- `POST /admin/sistema/pin-supervisor`:
  - Campos: `current_password`, `current_pin` (obligatorio si el `ADMIN` ya tiene `pin_supervisor_hash`), `new_pin`, `confirm_pin`.
  - Validaciones: `new_pin` de `4..=8` dígitos ASCII (`422`), `new_pin == confirm_pin` (`422`), verificación de `current_password` contra `usuarios.password_hash` y `current_pin` si existe (`403` si alguno falla).

Respuestas duales consistentes con `sistema_routes.rs`: JSON cuando `Accept: application/json`, fragmento HTML + `HX-Refresh: true` cuando `HX-Request: true`, o `Redirect::to("/admin/sistema")` en POST estándar.

## 4. Diseño UI Blueprint Técnico y Modern Web Guidance (`templates/admin/sistema.html`)

- **Sección "Operadores CAJA"**:
  - Cabecera con botón primario `Nuevo operador CAJA` (`data-modal-open="dlg-crear-caja"`).
  - Tabla `.table-wrap` (`tabindex="0"`, `role="region"`, `aria-labelledby`) + `.tech-table` con `<th scope="col">`, columna numérica `.num` para ID/sesiones activas, badges semánticos (`ACTIVO` emerald / `INACTIVO` coral) y botones de acción (`Resetear clave`, `Desactivar` / `Activar`) que abren `<dialog>` nativos (`dlg-reset-password-caja`, `dlg-estado-caja`).
- **Sección "Seguridad de Supervisor (PIN Argon2id)"**:
  - Muestra estado actual (`Configurado` / `Pendiente de configurar`) y botón `Rotar PIN Supervisor` que abre `<dialog id="dlg-rotar-pin">` con `<form method="POST">` y campos etiquetados con `<label for>` (`current_password`, `current_pin` condicional, `new_pin`, `confirm_pin`, `inputmode="numeric"`, `autocomplete="off"`, `hx-disabled-elt="this"`).
- **Accesibilidad y Fallbacks:**
  - Sin `role="dialog"` ni `aria-modal` redundantes en `<dialog>` nativo; `aria-labelledby` apuntando al `<h2>` del modal; feedback en `#sistema-feedback` con `aria-live="polite"`.

## 5. Impacto en `source_of_truth.md`

Ninguno. Respeta el stack, `INV-DB-*`, `INV-SEC-01`, RBAC cerrado `ADMIN`/`CAJA` y el modelo sin roles adicionales.
