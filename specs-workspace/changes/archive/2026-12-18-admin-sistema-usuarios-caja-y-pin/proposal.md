# Propuesta: CRUD de Usuarios CAJA y Rotación de PIN Supervisor en `/admin/sistema`

**Change ID:** `admin-sistema-usuarios-caja-y-pin`  
**Risk Tier:** Tier 3 (Crítico / Negocio — seguridad RBAC, `Argon2id`, revocación atómica de sesiones y auditoría inmutable)  
**Horizonte:** `now` (resuelve `OQ-NEXT-01` del roadmap)

## Why

La consola `/admin/sistema` ya audita invariantes, variables `ERP_*` sanitizadas y revocación de sesiones activas, pero carece de gestión operativa de cuentas `CAJA` y de rotación de PIN Supervisor desde la UI. Hoy el alta o baja de cajeros y la actualización del PIN Supervisor requieren intervención directa sobre la base o CLI, lo que frena la operación diaria del comercio y deja abierta la incógnita `OQ-NEXT-01`.

## What Changes

1. **Repositorio (`src/db/sistema_repo.rs`):**
   - Listar usuarios `CAJA` sin exponer `password_hash` ni `pin_supervisor_hash`.
   - Crear usuario `CAJA` con `Argon2id`, validar username único (`409 Conflict`) y registrar evento en `admin_auditoria` dentro de `BEGIN IMMEDIATE`.
   - Activar/desactivar usuario `CAJA` y resetear su contraseña `Argon2id`, revocando atómicamente sus sesiones activas en `sesiones` y registrando auditoría.
   - Rotar `pin_supervisor_hash` del `ADMIN` autenticado validando formato (`4–8` dígitos numéricos) y registrando auditoría sin almacenar el PIN en claro.
2. **Rutas HTTP (`src/web/sistema_routes.rs`) y Plantilla (`templates/admin/sistema.html`):**
   - Ampliar `GET /admin/sistema` con la tabla de **Operadores CAJA** y el bloque/modal de **Rotación de PIN Supervisor** siguiendo la gramática **Blueprint Técnico** y **Modern Web Guidance** (`<dialog>` nativo, `<form method="POST">`, `<label for>`, `aria-live`, `hx-disabled-elt`).
   - Exponer endpoints `POST` bajo `RequireAdmin`:
     - `/admin/sistema/usuarios` (crear `CAJA`)
     - `/admin/sistema/usuarios/{id}/estado` (activar/desactivar `CAJA`)
     - `/admin/sistema/usuarios/{id}/password` (resetear contraseña `CAJA`)
     - `/admin/sistema/pin-supervisor` (rotar PIN Supervisor del `ADMIN`)
3. **Pruebas BDD y Unitarias (`tests/steps/admin_sistema_steps.rs`, `src/db/sistema_repo.rs`):**
   - Cobertura completa de flujo feliz, RBAC (`CAJA` recibe `403`), PIN inválido (`403`), username duplicado (`409`), protección de cuentas `ADMIN` y validación de formato (`422`).

## Non-goals

- Crear, editar o eliminar usuarios con rol `ADMIN` desde la UI (el rol `ADMIN` se gestiona por CLI `reset-admin`).
- Eliminación física (`DELETE FROM usuarios`) que rompa integridad referencial histórica de `ventas`, `caja_turnos` o `admin_auditoria`.
- Introducir roles adicionales a `ADMIN` y `CAJA` (prohibido por `INV-SEC-01`).
- Telemetría LAN en vivo o plantillas térmicas 58/80mm (permanecen en `future`).

## Falsified by

- Si un usuario `CAJA` accede o muta cualquiera de los endpoints de usuarios o PIN Supervisor (`!= 403`).
- Si alguna mutación se ejecuta con PIN Supervisor o contraseña inválida, o expone `password_hash`/`pin_supervisor_hash` en HTML/JSON.
- Si desactivar o resetear la contraseña de un operador `CAJA` deja sus sesiones previas activas.
- Si `npx unchained check-invariants` o `cargo test` fallan.

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-NEXT-01` | **Resuelta en entrevista autónoma (`1A 2A 3A 4A 5A`, 2026-12-18):** CRUD acotado a usuarios `CAJA` (alta, activar/desactivar, reset de contraseña con revocación de sesiones), protegido por PIN Supervisor `Argon2id` y auditoría, más rotación de PIN del `ADMIN` autenticado validando contraseña actual y PIN vigente. | Product Owner | Cerrada previo a `/spec-propose`. |
