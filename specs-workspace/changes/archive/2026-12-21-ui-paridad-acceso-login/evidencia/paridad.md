# Evidencia de Paridad Visual y HTML — `ui-paridad-acceso-login` (`V6-01`)

- **Ruta:** `/login` (pública, `--anon`)
- **Puerto dedicado:** `3101` (`http://127.0.0.1:3101/login`)
- **Carpeta Stitch:** `acceso_al_sistema_login`
- **Captura actual:** [actual-1920x1080.png](actual-1920x1080.png)
- **JSON paridad HTML:** [paridad-html.json](paridad-html.json)
- **Auditoría forense `agy` CLI:** COMPLETADA — [auditoria-visual-agy.md](auditoria-visual-agy.md) (`7 secciones validadas`, `35071 bytes`, espejada en `stitch_professional_erp_frontend_interface/acceso_al_sistema_login/auditoria-visual-agy.md`)

## Resultado `scripts/visual/paridad-html.mjs`

- **Cobertura cruda:** `5 / 7` (`71.4%`) excluyendo ligaduras `.material-symbols-outlined`, `<svg>` y `<kbd>`.
- **Cobertura efectiva (sobre elementos permitidos por seguridad):** **`5 / 5` (`100%`)**.
- **Excepciones justificadas (2):**
  1. `L. Gómez Caja 01 CAJA` — Selector rápido con credenciales precargadas (`l.gomez` / `caja2026`). **Omitido por seguridad** (política de cero credenciales precargadas en `ROADMAP_V6_PARIDAD_VISUAL.md` §1.4 y §2.1).
  2. `M. Benítez Consola ADMIN` — Selector rápido con credenciales precargadas (`m.benitez` / `admin2026`). **Omitido por seguridad** por la misma política.

## Tabla de Paridad por Zona

| Zona | Referencia (Stitch) | Actual (`127.0.0.1:3101/login`) | Acción | Estado |
| :--- | :--- | :--- | :--- | :--- |
| Topbar | Marca `ME Mini-ERP`, badge verde `/health 200 OK · WAL`, `Nodo local`, pill `Plano Nocturno` + hora | Marca `ME Mini-ERP / LAN Offline-First`, pill `/health 200 OK · WAL` real (`hx-get="/health"`), `Nodo local · LAN`, pill `Plano Nocturno` + `<kbd>T</kbd>` | Restauradas clases `.ledger-pill` y contraste `.dark .ledger-badge-success` | OK |
| Layout principal | Tarjeta única centrada `max-w-md` (`Iniciar sesión`, badge rol) | Tarjeta única centrada `max-w-md` (`Iniciar sesión`, badge `RBAC`) | Eliminado split de 2 tarjetas | OK |
| Selector rápido | Dos botones que precargan `l.gomez`/`caja2026` y `m.benitez`/`admin2026` | Omitidos por seguridad (reemplazados por bloque informativo neutro `Destino asignado` + `Argon2id`) | Política de cero credenciales precargadas | Excepción justificada |
| Inputs y labels | `Usuario o legajo` y `Contraseña o PIN` (`Sesión local 12h`), íconos izquierda, ojo dentro del input | Mismos labels/hints, íconos SVG inline offline, toggle `data-password-toggle="password"` dentro del input | Refactor en `templates/login.html` + `ui-shortcuts.js` | OK |
| Botón principal | Full-width lavanda/cobalt `Ingresar al sistema` con ícono | Full-width `.btn .btn--cobalt` (`#b4c5ff` / `#002a78` en Plano Nocturno) con ícono SVG inline | Corregido bug global `.btn` en `assets/stitch.input.css` → `static/stitch.css` | OK |
| Footer de tarjeta | `Control de acceso estricto por rol (RBAC)` + `Enter` | Idéntico | Agregado al pie de `#login-card` | OK |
| Footer inferior | Dos extremos: `SQLite WAL · Aritmética exacta i64` y `Respaldo 3-2-1 activo · 03:00 UTC` | Idéntico | Alineado con `justify-between` | OK |

## Confirmación Visual del Usuario

- **Estado:** CONFIRMADA
- **Fecha:** `2026-12-20`
- **Texto literal:** `"el login esta bien"`
