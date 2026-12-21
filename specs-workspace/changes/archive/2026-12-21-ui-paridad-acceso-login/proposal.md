# Propuesta: `ui-paridad-acceso-login` (`V6-01`)

- **Change ID:** `ui-paridad-acceso-login`
- **Índice:** `V6-01`
- **Horizonte:** `now`
- **Carpeta Stitch:** `acceso_al_sistema_login`
- **Ruta:** `/login` (pública, `--anon`)
- **Puerto dedicado:** `3101`
- **Dependencias:** `ui-stitch-paridad-visual-y-navegacion` (archivado)

## Problema

La pantalla `/login` presenta brechas críticas frente a la referencia Stitch (`acceso_al_sistema_login`):

1. **Bug global `.btn` / `.btn--cobalt`:** Tailwind v3 en `static/stitch.css` emite Preflight sin `@layer` después de `static/app.css`, pisando las reglas dentro de `@layer components` de `app.css`. Por eso los botones `.btn`, `.btn--cobalt`, `.btn--secondary`, `.btn--ghost`, `.btn--emerald`, `.btn--amber` y `.btn--coral` pierden fondo, borde y padding en todas las pantallas.
2. **Topbar pública sin pills ni estado `/health` real:** los controles `Estado /health` y `Plano Nocturno` se renderizan sin pill ni indicador visual de salud SQLite WAL.
3. **Layout en split de 2 tarjetas:** en lugar de la tarjeta única centrada de Stitch (`max-w-md`), hoy se muestra un panel lateral de branding junto al formulario.
4. **Inputs, íconos y toggle de contraseña:** faltan labels/hints (`Usuario o legajo`, `Contraseña o PIN`, `Sesión local 12h`), íconos SVG inline offline y el botón de visibilidad dentro del campo de contraseña.
5. **Footer centrado de una línea:** debe alinearse en dos extremos (`SQLite WAL · Aritmética exacta i64` y `Respaldo 3-2-1 activo · 03:00 UTC`).
6. **Ausencia de herramienta compartida de verificación visual (`scripts/visual/`):** las 15 specs `V6-01`..`V6-15` necesitan `playwright-core`, captura aislada en copias de DB, medición de paridad HTML (excluyendo ligaduras `.material-symbols-outlined`) y auditoría forense automatizada con `agy` CLI.

## Alcance

1. **Herramienta compartida `scripts/visual/`** (reutilizable en paralelo por `V6-02`..`V6-15` en workspaces `share`):
   - `package.json`: agregar `playwright-core` como `devDependency` (`channel: 'msedge'`, sin descargar navegadores).
   - `scripts/visual/preparar-entorno.ps1`: snapshot consistente vía `erp-mini backup` con fallback automático de `-SourceDb` a `c:\Users\codek\Documents\Dev\Mini-ERP\data\erp-mini.db`, copia aislada en `data/visual/<SpecId>/erp-mini.db`, `reset-admin`, copia local de binario en `data/visual/<SpecId>/bin/erp-mini.exe` y daemon en `127.0.0.1:<Puerto>`.
   - `scripts/visual/capture-ui.mjs`: captura `1920x1080` (`deviceScaleFactor: 1`, `colorScheme: 'dark'`) en Edge headless con soporte `--anon`.
   - `scripts/visual/paridad-html.mjs`: cobertura textual de `h1,h2,h3,th,label,button,nav a` excluyendo `.material-symbols-outlined`, con fallback de rutas de `stitch_professional_erp_frontend_interface`.
   - `scripts/visual/comparar-agy.ps1`: invocación de solo lectura a `agy` CLI con las 7 secciones forenses de `PROMPT_AGY_COMPARACION.md`, limpieza de ruido ANSI y fallback de rutas Stitch.
2. **Corrección global de estilos en `assets/stitch.input.css` → `static/stitch.css` (`npm run build:css`):**
   - Restaurar estilos `.btn`, `.btn--cobalt`, `.btn--primary`, `.btn--secondary`, `.btn--emerald`, `.btn--amber`, `.btn--coral`, `.btn--ghost`, `.btn--sm`, `.btn-touch`, pills de topbar y contraste AA de badges tonales en Tailwind `@layer components` (que compila sin `@layer` y gana sobre Preflight y `@layer components` de `app.css`).
3. **Remediación 1:1 de `templates/login.html` (+ ajuste mínimo en `static/ui-shortcuts.js` si aplica para toggle con ícono SVG):**
   - Topbar con marca `ME Mini-ERP / LAN`, pill de estado `/health` real (`SQLite WAL`), nodo local y pill `Plano Nocturno` (`T`).
   - Tarjeta única centrada (`max-w-md`) con encabezado `Iniciar sesión`, badge RBAC neutro, labels/hints (`Usuario o legajo`, `Contraseña o PIN`, `Sesión local 12h`), íconos SVG inline offline, toggle de contraseña dentro del input, tarjeta neutra de destino RBAC, CTA `Ingresar al sistema` full-width y footer de tarjeta con `Control de acceso estricto por rol (RBAC)` + `<kbd>Enter</kbd>`.
   - **Seguridad:** cero credenciales precargadas ni selector rápido que rellene contraseñas.
   - Footer inferior en dos extremos.
4. **Documentación en `README.md`:** sección de uso de `scripts/visual/`.

## Exclusiones (No Goals)

- No modificar `source_of_truth.md`.
- No tocar `data/erp-mini.db` principal ni sus tokens MCP.
- No precargar usuarios ni contraseñas en `/login`.
- No usar CDNs externos ni fuentes remotas.
- No alterar la lógica de autenticación ni el backend Rust de `/login`.
