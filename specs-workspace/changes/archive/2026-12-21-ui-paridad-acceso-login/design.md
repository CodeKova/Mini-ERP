# Diseño Técnico: `ui-paridad-acceso-login` (`V6-01`)

## 1. Diagnóstico de la causa raíz de `.btn`

En `templates/login.html` y en los layouts `admin.html` / `caja.html` se carga:

1. `<link rel="stylesheet" href="/static/app.css">` (define `@layer reset, tokens, base, layout, components, utilities;` y coloca `.btn`, `.btn--cobalt`, etc. dentro de `@layer components`).
2. `<link rel="stylesheet" href="/static/stitch.css">` (compilado con Tailwind CSS v3, cuya salida **no** usa `@layer` nativo).

En CSS Cascade Layers, cualquier regla **fuera de `@layer`** prevalece sobre cualquier regla **dentro de `@layer`**, sin importar especificidad ni orden de carga. Como el Preflight de Tailwind emite `button { background-color: transparent; }` y `*, ::before, ::after { border-width: 0; }` sin `@layer`, pisa completamente los estilos de `.btn` definidos en `static/app.css`.

### Solución

Declarar en `assets/stitch.input.css` (dentro de `@layer components` de Tailwind, que compila a CSS sin `@layer`) las clases globales:

- `.btn` y variantes: `.btn--cobalt` / `.btn-primary`, `.btn--emerald`, `.btn--amber`, `.btn--coral` / `.btn-danger`, `.btn--secondary` / `.btn-secondary`, `.btn--ghost` / `.btn-ghost`, `.btn--sm`, `.btn-touch`.
- `.topbar-pill` / `.ledger-pill` y mejoras de contraste AA en `.ledger-badge-*` (especialmente `.ledger-badge-success` en modo oscuro para `Turno #N Abierto` y `/health 200 OK · WAL`).
- Soporte `.pwd-field` / `.pwd-toggle-inset` para el toggle de visibilidad dentro del input de contraseña.

Esto resuelve de una sola vez el defecto transversal Alta en las 15 pantallas `V6-01`..`V6-15`, manteniendo total compatibilidad con ambos temas (**Plano Nocturno** y **Papel Técnico**) usando las variables `--bg-*`, `--ink-*`, `--border-*`, `--cobalt*`, `--emerald*`, `--amber*`, `--coral*` de `app.css` y tokens Ledger de `tailwind.config.js`.

## 2. Arquitectura de `templates/login.html`

Siguiendo la referencia `stitch_professional_erp_frontend_interface/acceso_al_sistema_login/code.html` y las guías de **Modern Web Guidance** (`autofill-sign-in-form`, `forms`):

- `<header>` topbar:
  - Izquierda: insignia `ME` + `Mini-ERP` / `LAN Offline-First`, pill `/health` (`hx-get="/health"` con indicador de estado real) y pill `Nodo local`.
  - Derecha: botón pill `Plano Nocturno` (`#theme-toggle`, `data-theme-toggle`, ícono SVG luna/sol + `<kbd>T</kbd>`) y fecha/hora local tabular.
- `<main id="main-content">`:
  - Contenedor único centrado `w-full max-w-md flex flex-col gap-4 anim-card`.
  - `<section id="login-card">` con encabezado `Iniciar sesión`, descripción breve y badge neutro `RBAC`.
  - `<form method="post" action="/login" hx-post="/login" hx-target="#login-status" hx-swap="innerHTML" hx-disabled-elt="find button[type='submit']">`:
    - Campo `Usuario o legajo` (`id="username"`, `name="username"`, `autocomplete="username"`, `spellcheck="false"`, `autocorrect="off"`, `autocapitalize="none"`, `enterkeyhint="next"`, `required`) con ícono SVG inline a la izquierda.
    - Campo `Contraseña o PIN` con hint alineado a la derecha `Sesión local 12h` (`id="password"`, `name="password"`, `type="password"`, `autocomplete="current-password"`, `spellcheck="false"`, `autocorrect="off"`, `autocapitalize="none"`, `enterkeyhint="done"`, `required`) con ícono SVG candado a la izquierda y botón toggle `data-password-toggle="password"` posicionado dentro del input a la derecha (con ícono SVG ojo abierto/cerrado y texto accesible `sr-only` para `data-password-toggle-label`).
    - Bloque informativo neutro `Destino asignado`: explica que la redirección depende del rol (`ADMIN` → Consola Gerencial · `CAJA` → Mostrador POS), sin precargar credenciales ni simular sesiones.
    - Botón primario full-width `Ingresar al sistema` (`.btn .btn--cobalt w-full justify-center`) con ícono SVG inline.
  - `#login-status` (`aria-live="polite"`) para mensajes reales del servidor.
  - Footer de tarjeta: `Control de acceso estricto por rol (RBAC)` + `<kbd>Enter</kbd>`.
- `<footer>` inferior en dos extremos:
  - Izquierda: `SQLite WAL · Aritmética exacta i64`.
  - Derecha: `Respaldo 3-2-1 activo`.

## 3. Herramienta Compartida `scripts/visual/`

Diseñada para ejecutarse en paralelo desde worktrees `share`:

- **`preparar-entorno.ps1`**: parámetros `-SpecId`, `-Puerto`, `-SourceDb` (default `data/erp-mini.db` con fallback automático a `c:\Users\codek\Documents\Dev\Mini-ERP\data\erp-mini.db`), `-SkipBuild`. Compila `cargo build`, genera snapshot con `erp-mini backup`, copia a `data/visual/<SpecId>/erp-mini.db`, ejecuta `erp-mini reset-admin --username admin --password Paridad-Visual-1920`, copia el ejecutable a `data/visual/<SpecId>/bin/erp-mini.exe` y levanta `serve` en `127.0.0.1:<Puerto>` esperando `200 OK` en `/health`.
- **`capture-ui.mjs`**: usa `playwright-core` con `channel: 'msedge'` headless, viewport `1920x1080`, `deviceScaleFactor: 1`, `colorScheme: 'dark'`, soporte `--anon`, login real en `/login` con `admin`/`Paridad-Visual-1920` si no es `--anon`, espera `load` + `1500 ms` y captura viewport (`fullPage: false`).
- **`paridad-html.mjs`**: carga `code.html` y la URL viva (con soporte `--anon` y fallback de rutas Stitch a `c:\Users\codek\Documents\Dev\Mini-ERP\stitch_professional_erp_frontend_interface`). Extrae textos únicos de `h1,h2,h3,th,label,button,nav a` excluyendo `.material-symbols-outlined`, calcula `total`, `presentes`, `cobertura_pct` y `faltantes` y guarda JSON.
- **`comparar-agy.ps1`**: valida `agy --help` y sesión activa (falla explícitamente con mensaje `agy login` si no está autenticado). Soporta `-Carpeta <carpeta>` o `-Todas`, fallback automático de raíz Stitch a `c:\Users\codek\Documents\Dev\Mini-ERP\stitch_professional_erp_frontend_interface`, invoca `agy --print --output-format text --disable-slash-commands --mode plan --add-dir "<dir>"` enviando el sub-prompt forense de 7 secciones por stdin, limpia ANSI/ruido para comenzar en `# `, verifica las 7 secciones (1 reintento) y escribe `<dir>/auditoria-visual-agy.md`.

## 4. Pruebas y Verificación

- `tests/steps/ui_paridad_login_steps.rs`: verifica estructura de tarjeta única centrada, labels/hints, toggle de contraseña dentro del input, ausencia de credenciales precargadas, ausencia de CDNs y presencia de reglas `.btn`/`.btn--cobalt` y badges tonales en `static/stitch.css`.
- Verificación visual real: `preparar-entorno.ps1 -SpecId ui-paridad-acceso-login -Puerto 3101`, `capture-ui.mjs --anon`, `paridad-html.mjs --anon`, `comparar-agy.ps1 -Carpeta acceso_al_sistema_login`, y pausa para confirmación explícita del usuario en `http://127.0.0.1:3101/login`.
