# Especificación Forense de Migración UI 1:1 — `acceso_al_sistema_login`

> **Viewport de referencia:** `1920 × 1080 px` (modo oscuro — *Plano Nocturno*)  
> **Artefactos auditados:** `actual-1920x1080.png` (estado actual) vs. `referencia-1920x1080.png` (objetivo 1:1)

---

## 1. Diagnóstico Forense de Brechas (Gap Analysis)

1. **Ausencia total del módulo `ACCESO RÁPIDO POR TERMINAL`:** La vista Actual omite por completo el selector rápido de 2 columnas (`L. Gómez · Caja 01 [CAJA]` y `M. Benítez · Consola [ADMIN]`) ubicado entre la cabecera de la tarjeta y el campo `Usuario o legajo`, obligando a operar el login en frío sin visibilidad inmediata de terminales ni roles locales.
2. **Contraste insuficiente en los badges semánticos de estado operativo (verde):** En la vista Actual, la píldora `/health 200 OK · WAL` del topbar usa un fondo verde oscuro translúcido (`#0f281f`) sobre una barra casi negra (`#0d1526`), con contraste visual bajo. La Referencia utiliza un sistema de **badges semánticos de alto contraste** (superficie menta clara `#e6f9ed`, texto verde bosque `#14532d`, indicador `#16a34a`) tanto en `/health 200 OK · WAL` como en `Turno #42`.
3. **Subtítulo de marca genérico en topbar:** La vista Actual muestra `LAN Offline-First` debajo de `Mini-ERP`, mientras que la Referencia exige el identificador compacto de red y versión `LAN v1.4`.
4. **Identificador de nodo sin dirección IP/puerto real:** En la barra superior izquierda, la píldora de nodo de la vista Actual muestra el texto genérico `Nodo local · LAN` con contraste tenue (`#94a3b8`); la Referencia muestra la dirección efectiva del nodo `Nodo local · 192.168.1.10:3000` en formato monospace tabular con mayor legibilidad (`#cbd5e1`).
5. **Ruido visual y redundancia en el extremo derecho del topbar:**
   - El botón `Plano Nocturno` en la vista Actual incluye un badge de atajo de teclado `T` que no existe en la Referencia y ensancha innecesariamente el control (`~166 px` vs. `~130 px`).
   - A la derecha del botón de tema, la vista Actual repite `SQLite WAL` (información ya presente en `/health 200 OK · WAL` y en el pie de página izquierdo), mientras que la Referencia reemplaza ese espacio por el reloj/fecha operativo en tiempo real `20/12/2026 · 11:22`.
6. **Badge de cabecera de tarjeta estático y desvinculado del rol activo:** La vista Actual muestra `RBAC` en la esquina superior derecha de la tarjeta; la Referencia muestra dinámicamente el código del rol seleccionado (`CAJA` para `L. Gómez`, o `ADMIN` al cambiar a `M. Benítez`) en sincronía directa con el selector de terminales.
7. **Bloque `Destino asignado` genérico, con salto de línea no deseado y metadata técnica irrelevante:**
   - En Actual, el valor dice `Consola Gerencial o Mostrador POS según rol`, se parte en **2 líneas** inflando la altura del bloque a `~72 px`, usa un ícono de monitor gris genérico (`#94a3b8`) y muestra a la derecha un badge técnico (`Argon2id`) sin valor operativo inmediato.
   - En Referencia, el bloque se compacta a una sola línea (`~54 px` de alto) con ícono de caja registradora/terminal POS en celeste (`#7dd3fc`), texto concreto `Mostrador POS · Terminal Caja 01` y un badge de alto contraste `Turno #42` (`#e6f9ed` / `#14532d`).
8. **Separador redundante y desbalance tipográfico en el pie de la tarjeta:** La vista Actual dibuja una línea horizontal (`border-top: 1px solid #1e293b`) con `~44 px` de aire acumulado entre el botón `Ingresar al sistema` y el pie `Control de acceso estricto por rol (RBAC)`, además de un badge `Enter` sobredimensionado (`12 px`, alto contraste excesivo `#f1f5f9`). La Referencia elimina el divisor horizontal, reduce el espacio superior a `~18 px` y compacta el keycap `Enter` (`10.5 px`, `#cbd5e1`).
9. **Desajuste en el ritmo vertical de la tarjeta y contraste del pie global:**
   - Al incorporar `ACCESO RÁPIDO POR TERMINAL` sin disparar la altura total (`~524 px` en Referencia frente a `~516 px` en Actual), la Referencia emplea márgenes internos más ajustados (`14–16 px` entre bloques en lugar de `20–24 px`), logrando mayor densidad informativa útil sin sobrecargar el lienzo.
   - En la barra inferior global (`SQLite WAL · Aritmética exacta i64` / `Respaldo 3-2-1 activo · 03:00 UTC`), el texto de Actual resulta más apagado (`#94a3b8`) que en Referencia (`#cbd5e1`), y la geometría vertical del pie en la captura de Referencia desplaza el centro visual de la tarjeta ligeramente hacia arriba (`y ≈ 526 px` vs. `y ≈ 552 px` en Actual).
10. **Falta de reflejo visual de estado activo en los campos del formulario:** En Actual los campos aparecen vacíos con placeholders de alto brillo (`Ingresá tu usuario` / `Ingresá tu clave operativa` en `#cbd5e1`) que compiten visualmente con texto real; en Referencia los campos reflejan con claridad el usuario vinculado a la terminal activa (`l.gomez` + contraseña enmascarada `••••••••` en `#f8fafc`).

---

## 2. Sistema de Diseño y Tokens CSS (`:root`)

```css
:root {
  /* === Fondos y Superficies === */
  --bg-canvas: #0b111e;              /* Fondo principal del viewport */
  --bg-topbar: #0d1526;              /* Barra superior fija */
  --bg-footer: #0b111e;              /* Barra de estado inferior */
  --bg-card: #121a2b;                /* Superficie de la tarjeta de login */
  --bg-surface-subtle: #141e30;      /* Inputs, tile inactivo y caja Destino asignado */
  --bg-surface-active: #162336;      /* Tile activo en Acceso Rápido por Terminal */
  --bg-pill-dark: #111a2b;           /* Píldoras neutras (Nodo local, Plano Nocturno) */
  --bg-badge-muted: #1e293b;         /* Badge inactivo (ADMIN) */
  --bg-kbd: #131c2e;                 /* Keycap Enter */

  /* === Bordes === */
  --border-shell: #1e293b;           /* Divisor inferior topbar y superior footer */
  --border-card: #233146;            /* Contorno de la tarjeta principal */
  --border-divider: #1e293b;         /* Separador interno debajo del header de tarjeta */
  --border-control: #28374f;         /* Bordes de inputs, píldoras oscuras y botón tema */
  --border-tile-inactive: #243247;   /* Contorno tile de terminal no seleccionado */
  --border-tile-active: #4ba3e3;     /* Contorno celeste de foco/selección del tile activo */
  --border-badge-muted: #30415c;     /* Contorno del badge ADMIN inactivo */

  /* === Tipografía === */
  --font-sans: "Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  --font-mono: "JetBrains Mono", "Cascadia Code", "Fira Code", ui-monospace, monospace;

  /* === Colores de Texto === */
  --text-primary: #f8fafc;           /* Títulos, valores activos de inputs, nombre operador */
  --text-secondary: #e2e8f0;         /* Labels de inputs, botón Plano Nocturno */
  --text-tertiary: #cbd5e1;          /* Nodo IP, footer global, badge ADMIN, kbd Enter */
  --text-muted: #94a3b8;             /* Subtítulos, eyebrows, íconos neutros, reloj, hints */
  --text-placeholder: #64748b;       /* Placeholders en estado vacío (diferenciado de valor) */
  --text-on-accent: #0f172a;         /* Texto sobre botón CTA y emblema ME */

  /* === Acentos y Semántica de Alto Contraste === */
  --accent-brand: #c2d2fa;           /* Emblema ME y botón primario Ingresar al sistema */
  --accent-brand-hover: #d1defc;     /* Estado hover del botón CTA */
  --accent-role-bg: #38bdf8;         /* Badge activo CAJA (header y tile seleccionado) */
  --accent-role-text: #082f49;       /* Texto oscuro sobre badge celeste CAJA */
  --accent-icon-pos: #7dd3fc;        /* Ícono POS en bloque Destino asignado */

  /* Badges semánticos verdes de alto contraste (/health y Turno #42) */
  --status-ok-bg: #e6f9ed;           /* Fondo menta claro de alto contraste */
  --status-ok-border: #bbf7d0;       /* Borde sutil menta */
  --status-ok-text: #14532d;         /* Texto verde bosque de alto contraste (> 9:1) */
  --status-ok-dot: #16a34a;          /* Punto indicador activo */

  /* === Radios de Borde === */
  --radius-xs: 3px;                  /* Badges internos dentro de tiles (CAJA / ADMIN) */
  --radius-sm: 4px;                  /* Píldoras topbar, badge Turno #42, badge header, kbd */
  --radius-md: 6px;                  /* Emblema ME, inputs, tiles, caja destino, botón CTA */
  --radius-lg: 10px;                 /* Tarjeta principal de login */

  /* === Dimensiones del Shell === */
  --shell-topbar-height: 56px;
  --shell-footer-height: 84px;       /* Banda inferior observada en 1920x1080 (texto top-aligned a 12px) */
  --shell-padding-x: 24px;
  --login-card-max-width: 448px;     /* 28rem */
  --control-height: 38px;            /* Altura de inputs */
  --cta-height: 42px;                /* Altura de botón primario */
}
```

---

## 3. Arquitectura del Layout Shell y Geometría

El layout es un **shell de columna única a pantalla completa (`100dvh`)** sin sidebar, compuesto por 3 franjas horizontales apiladas (`grid-template-rows: 56px 1fr 84px` o `flex-direction: column; min-height: 100vh`):

```text
+----------------------------------------------------------------------------------------------------+
| TOPBAR (56px, padding: 0 24px, border-bottom: 1px solid #1e293b, bg: #0d1526)                      |
| [ME] Mini-ERP / LAN v1.4   [● /health 200 OK · WAL]   [Nodo local · 192.168.1.10:3000]             |
|                                                         [🌙 Plano Nocturno]   20/12/2026 · 11:22   |
+----------------------------------------------------------------------------------------------------+
|                                                                                                    |
|                                   MAIN CANVAS (flex: 1, ~940px)                                    |
|                          display: grid; place-items: center; padding: 24px;                        |
|                                                                                                    |
|                               +----------------------------------------+                           |
|                               | LOGIN CARD (width: 448px, ~524px alto) |                           |
|                               | padding: 24px 24px 20px                |                           |
|                               | bg: #121a2b, border: 1px solid #233146 |                           |
|                               | border-radius: 10px                    |                           |
|                               +----------------------------------------+                           |
|                                                                                                    |
+----------------------------------------------------------------------------------------------------+
| FOOTER (height: 84px, padding: 12px 24px 0, border-top: 1px solid #1e293b, align-items: flex-start)|
| SQLite WAL · Aritmética exacta i64                            Respaldo 3-2-1 activo · 03:00 UTC    |
+----------------------------------------------------------------------------------------------------+
```

### Relaciones Espaciales y Limpieza Estructural

- **Alineación vertical de la tarjeta:** En el viewport de `1920 × 1080 px`, el área `<main>` ocupa `y = 56 px` hasta `y = 996 px` (`940 px` útiles). Al centrar la tarjeta de `~524 px` de alto dentro de ese contenedor, sus bordes quedan en `y ≈ 264 px` (superior) y `y ≈ 788 px` (inferior), con el eje central en `y = 526 px` (desplazamiento ascendente limpio de `~26 px` respecto a la vista Actual).
- **Eliminación de elementos redundantes:**
  1. Eliminar el contenedor `<kbd>T</kbd>` embebido dentro del botón `Plano Nocturno`.
  2. Eliminar el nodo de texto redundante `SQLite WAL` del extremo derecho del topbar y reemplazarlo por la marca temporal `20/12/2026 · 11:22`.
  3. Eliminar el separador `<hr>` / `border-top` entre el botón `Ingresar al sistema` y el pie interno de la tarjeta (`Control de acceso estricto por rol (RBAC)`).
- **Ritmo vertical interno de la tarjeta (`448 px` totales, `400 px` de ancho útil interior):**
  - Header de tarjeta → `margin-bottom: 14px` → divisor `1px` → `margin-bottom: 14px`
  - Bloque `ACCESO RÁPIDO POR TERMINAL` → `margin-bottom: 16px`
  - Campo `Usuario o legajo` → `margin-bottom: 14px`
  - Campo `Contraseña o PIN` → `margin-bottom: 14px`
  - Caja `Destino asignado` → `margin-bottom: 14px`
  - Botón `Ingresar al sistema` → `margin-bottom: 18px`
  - Pie interno de tarjeta (`Control de acceso estricto por rol (RBAC)` + `Enter`)

---

## 4. Especificación Forense Componente por Componente

### 4.1. Barra Superior (`Topbar`)

- **Contenedor:** `height: 56px; width: 100%; padding: 0 24px; display: flex; align-items: center; justify-content: space-between; background: var(--bg-topbar); border-bottom: 1px solid var(--border-shell);`
- **Cluster izquierdo (`display: flex; align-items: center; gap: 12px`):**
  1. **Marca (`display: flex; align-items: center; gap: 10px`):**
     - Emblema: `32 × 32 px`, `border-radius: 6px`, `background: #c2d2fa`, texto `ME` (`13 px`, `font-weight: 800`, `#0f172a`, centrado con Flexbox).
     - Textos apilados (`display: flex; flex-direction: column; line-height: 1.2`):
       - Título: `Mini-ERP` (`14 px`, `font-weight: 700`, `#f8fafc`, `var(--font-sans)`).
       - Subtítulo: **`LAN v1.4`** (`11 px`, `font-weight: 400`, `#94a3b8`, `var(--font-mono)`, `font-variant-numeric: tabular-nums`).
  2. **Badge de salud (`/health 200 OK · WAL`):**
     - `display: inline-flex; align-items: center; gap: 6px; padding: 4px 10px; border-radius: 4px;`
     - `background: #e6f9ed; border: 1px solid #bbf7d0;`
     - Indicador circular: `6 × 6 px`, `border-radius: 9999px`, `background: #16a34a`.
     - Texto literal: `/health 200 OK · WAL` (`11 px`, `font-weight: 600`, `#14532d`, `var(--font-mono)`, `font-variant-numeric: tabular-nums`).
  3. **Píldora de nodo local:**
     - `display: inline-flex; align-items: center; padding: 4px 10px; border-radius: 4px;`
     - `background: #111a2b; border: 1px solid #243247;`
     - Texto literal: `Nodo local · 192.168.1.10:3000` (`11 px`, `font-weight: 400`, `#cbd5e1`, `var(--font-mono)`, `font-variant-numeric: tabular-nums`).
- **Cluster derecho (`display: flex; align-items: center; gap: 14px`):**
  1. **Botón de tema (`Plano Nocturno`):**
     - `display: inline-flex; align-items: center; gap: 7px; height: 30px; padding: 0 12px; border-radius: 6px;`
     - `background: #111a2b; border: 1px solid #253349; color: #e2e8f0; font-size: 12px; font-weight: 500; font-family: var(--font-sans);`
     - Ícono de luna creciente (`13 px`, stroke `#cbd5e1`) + texto literal `Plano Nocturno`. Sin badge `T`.
  2. **Fecha y hora operativa:**
     - Texto literal: `20/12/2026 · 11:22` (`11.5 px`, `font-weight: 400`, `#94a3b8`, `var(--font-mono)`, `font-variant-numeric: tabular-nums`, `white-space: nowrap`).

| Elemento del Topbar | Estado Actual | Estado Referencia | Cambio Requerido |
| :--- | :--- | :--- | :--- |
| Subtítulo de marca | `LAN Offline-First` | `LAN v1.4` | Reemplazar string por versión LAN compacta |
| Badge `/health` | Oscuro (`#0f281f` bg / `#4ade80` texto) | Alto contraste (`#e6f9ed` bg / `#14532d` texto / dot `#16a34a`) | Migrar a paleta semántica de alto contraste |
| Píldora de nodo | `Nodo local · LAN` (`#94a3b8`) | `Nodo local · 192.168.1.10:3000` (`#cbd5e1`) | Inyectar `host:port` efectivo + subir contraste texto |
| Botón de tema | `🌙 Plano Nocturno` + `[T]` | `🌙 Plano Nocturno` | Eliminar `<kbd>T</kbd>` interno y ajustar padding |
| Indicador extremo derecho | `SQLite WAL` | `20/12/2026 · 11:22` | Reemplazar texto duplicado por fecha y hora tabular |

---

### 4.2. Tarjeta Principal de Login — Cabecera

- **Contenedor de tarjeta:** `width: 100%; max-width: 448px; padding: 24px 24px 20px; background: #121a2b; border: 1px solid #233146; border-radius: 10px;`
- **Cabecera (`display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; padding-bottom: 14px; border-bottom: 1px solid #1e293b; margin-bottom: 14px`):**
  - **Bloque izquierdo (`display: flex; flex-direction: column; gap: 6px`):**
    - `<h1>`: `Iniciar sesión` (`22 px`, `font-weight: 700`, `line-height: 1.2`, `letter-spacing: -0.02em`, `#f8fafc`, `var(--font-sans)`).
    - `<p>`: `Ingresá con tu usuario de red local para habilitar el rol operativo correspondiente.` (`12.5 px`, `font-weight: 400`, `line-height: 1.45`, `#94a3b8`, `var(--font-sans)`).
  - **Badge de rol activo (esquina superior derecha):**
    - Texto literal por defecto: **`CAJA`** (reemplaza el literal estático `RBAC` del Actual).
    - Estilos: `display: inline-flex; align-items: center; justify-content: center; padding: 3px 8px; border-radius: 4px; background: #38bdf8; color: #082f49; font-family: var(--font-mono); font-size: 10.5px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; flex-shrink: 0;`
    - Comportamiento: se actualiza reactivamente al seleccionar cualquier tarjeta del bloque `ACCESO RÁPIDO POR TERMINAL` (ej. `CAJA` ↔ `ADMIN`).

---

### 4.3. Selector `ACCESO RÁPIDO POR TERMINAL` *(Componente Nuevo)*

- **Qué cambia respecto al Actual:** No existe en la vista Actual; debe insertarse inmediatamente debajo del borde divisor de la cabecera y antes del campo `Usuario o legajo`.
- **Contenedor:** `margin-bottom: 16px;`
- **Etiqueta eyebrow:**
  - Texto literal exacto: `ACCESO RÁPIDO POR TERMINAL`
  - Tipografía: `10.5 px`, `font-weight: 600`, `letter-spacing: 0.06em`, `text-transform: uppercase`, `#94a3b8`, `var(--font-sans)`, `margin-bottom: 8px`.
- **Grilla de tarjetas:** `display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px;`
- **Estructura de cada botón/tarjeta (`<button type="button">`):**
  - `display: flex; align-items: center; justify-content: space-between; gap: 8px; width: 100%; padding: 10px 12px; border-radius: 6px; text-align: left; cursor: pointer; transition: border-color 120ms ease, background-color 120ms ease;`
  - **Columna izquierda (`display: flex; flex-direction: column; gap: 2px; min-width: 0`):**
    - Nombre del operador: `12.5 px`, `font-weight: 600`, `line-height: 1.25`, `#f8fafc`, `var(--font-sans)`.
    - Subtítulo de terminal: `11 px`, `font-weight: 400`, `line-height: 1.25`, `#94a3b8`, `var(--font-mono)`.
  - **Columna derecha (badge de rol):**
    - `padding: 2px 6px; border-radius: 3px; font-family: var(--font-mono); font-size: 10px; font-weight: 700; letter-spacing: 0.04em; text-transform: uppercase; flex-shrink: 0;`

| Tarjeta | Estado Visual | Fondo / Borde del Contenedor | Textos Literales | Estilo del Badge |
| :--- | :--- | :--- | :--- | :--- |
| **Tile 1 (Izquierda)** | Seleccionado (`aria-pressed="true"`) | `bg: #162336` / `border: 1px solid #4ba3e3` | Línea 1: `L. Gómez`<br>Línea 2: `Caja 01` | `CAJA` — `bg: #38bdf8`, `color: #082f49`, sin borde |
| **Tile 2 (Derecha)** | Inactivo (`aria-pressed="false"`) | `bg: #121b2c` / `border: 1px solid #243247` | Línea 1: `M. Benítez`<br>Línea 2: `Consola` | `ADMIN` — `bg: #1e293b`, `border: 1px solid #30415c`, `color: #cbd5e1` |

- **Comportamiento esperado al hacer clic:**
  1. Marca la tarjeta seleccionada con borde `#4ba3e3`, fondo `#162336` y badge celeste sólido (`#38bdf8` / `#082f49`), pasando la otra tarjeta al estado inactivo (`#121b2c` / `#243247` / badge `#1e293b`).
  2. Actualiza el badge de la cabecera de tarjeta (`CAJA` ↔ `ADMIN`).
  3. Completa el campo `Usuario o legajo` con el `username` del perfil seleccionado (ej. `l.gomez` o `m.benitez`).
  4. Actualiza dinámicamente el bloque `Destino asignado` (ícono, nombre de destino y badge de turno/estado).

---

### 4.4. Formulario de Credenciales (`Usuario o legajo` y `Contraseña o PIN`)

- **Contenedor `<form>`:** `display: flex; flex-direction: column; gap: 14px;`
- **Grupo 1 — `Usuario o legajo`:**
  - Label: texto literal `Usuario o legajo` (`12 px`, `font-weight: 600`, `#e2e8f0`, `margin-bottom: 6px`, `display: block`).
  - Input wrapper: `position: relative; display: flex; align-items: center; height: 38px; background: #141e30; border: 1px solid #28374f; border-radius: 6px; padding: 0 12px; gap: 9px;`
  - Estado `:focus-within`: `border-color: #4ba3e3; box-shadow: 0 0 0 2px rgba(75, 163, 227, 0.18);`
  - Ícono izquierdo: silueta de usuario lineal (`14 × 14 px`, stroke `1.75`, `#94a3b8`).
  - Input text: `width: 100%; background: transparent; border: 0; outline: none; font-family: var(--font-mono); font-size: 12.5px; color: #f8fafc;`
  - Diferencia vs. Actual: en Referencia muestra el valor poblado `l.gomez` (en `#f8fafc`); cuando esté vacío debe mostrar placeholder `Ingresá tu usuario` en `#64748b` (más tenue que en Actual para distinguirlo claramente de un valor cargado).
- **Grupo 2 — `Contraseña o PIN`:**
  - Cabecera de campo (`display: flex; align-items: baseline; justify-content: space-between; margin-bottom: 6px`):
    - Label izquierdo: `Contraseña o PIN` (`12 px`, `font-weight: 600`, `#e2e8f0`).
    - Hint derecho: `Sesión local 12h` (`11 px`, `font-weight: 400`, `#94a3b8`, `var(--font-mono)`).
  - Input wrapper: mismas dimensiones y estilo que `Usuario o legajo` (`height: 38px`, `bg: #141e30`, `border: 1px solid #28374f`, `border-radius: 6px`, `padding: 0 10px 0 12px`).
  - Ícono izquierdo: candado lineal (`14 × 14 px`, stroke `1.75`, `#94a3b8`).
  - Input password: `font-family: var(--font-mono); font-size: 13px; letter-spacing: 0.1em; color: #f8fafc;` (en Referencia muestra 8 viñetas `••••••••`; en estado vacío muestra placeholder `Ingresá tu clave operativa` en `#64748b` con `letter-spacing: normal`).
  - Botón derecho (toggle visibilidad): `button[type="button"]`, `24 × 24 px`, ícono ojo lineal (`15 × 15 px`, `#94a3b8`, hover `#e2e8f0`), alterna `type="password"` ↔ `type="text"`.

---

### 4.5. Bloque `Destino asignado`

- **Qué cambia respecto al Actual:** Se refactoriza de un recuadro genérico de 2 líneas (`~72 px`) con badge técnico `Argon2id` a una tarjeta operativa compacta de 1 línea (`~54 px`) vinculada a la terminal y turno activo.
- **Contenedor:** `display: flex; align-items: center; justify-content: space-between; gap: 12px; min-height: 54px; padding: 10px 14px; background: #141e30; border: 1px solid #26354d; border-radius: 6px;`
- **Sección izquierda (`display: flex; align-items: center; gap: 10px; min-width: 0`):**
  - Ícono: caja registradora / terminal POS (`16 × 16 px`, color `#7dd3fc`, `flex-shrink: 0`). *(Reemplaza el ícono gris de monitor de escritorio del Actual).*
  - Textos apilados (`display: flex; flex-direction: column; gap: 2px; min-width: 0`):
    - Eyebrow: `Destino asignado` (`11 px`, `font-weight: 500`, `#94a3b8`, `var(--font-sans)`).
    - Valor principal: **`Mostrador POS · Terminal Caja 01`** (`12.5 px`, `font-weight: 600`, `#f8fafc`, `var(--font-sans)`, `white-space: nowrap; overflow: hidden; text-overflow: ellipsis;`).
- **Badge derecho (`Turno #42`):**
  - `display: inline-flex; align-items: center; padding: 3px 8px; border-radius: 4px; flex-shrink: 0;`
  - `background: #e6f9ed; border: 1px solid #bbf7d0; color: #14532d;`
  - Tipografía: `11 px`, `font-weight: 600`, `var(--font-mono)`, `font-variant-numeric: tabular-nums`.
  - Texto literal en Referencia: `Turno #42`.

| Propiedad | Bloque Actual | Bloque Referencia |
| :--- | :--- | :--- |
| Altura aproximada | `~72 px` (texto en 2 líneas) | `~54 px` (texto en 1 sola línea) |
| Ícono izquierdo | Monitor escritorio (`#94a3b8`) | Terminal POS / Caja registradora (`#7dd3fc`) |
| Título destino | `Consola Gerencial o Mostrador POS según rol` | `Mostrador POS · Terminal Caja 01` |
| Badge derecho | `Argon2id` (`#1c2638` bg / `#cbd5e1` texto) | `Turno #42` (`#e6f9ed` bg / `#14532d` texto) |

---

### 4.6. Botón Primario CTA (`Ingresar al sistema`)

- **Estructura:** `<button type="submit">`, `width: 100%; height: 42px; display: inline-flex; align-items: center; justify-content: center; gap: 8px; border-radius: 6px; border: 0; background: #c2d2fa; color: #0f172a; font-family: var(--font-sans); font-size: 13px; font-weight: 600; cursor: pointer;`
- **Ícono izquierdo:** flecha de ingreso (`log-in`, `15 × 15 px`, stroke `2`, `#0f172a`).
- **Texto literal:** `Ingresar al sistema`.
- **Diferencia vs. Actual:** Altura ligeramente más firme (`42 px` vs. `~38 px`), manteniendo el mismo tono celeste-periwinkle de alto contraste (`> 10:1` con `#0f172a`).

---

### 4.7. Pie Interno de la Tarjeta

- **Contenedor:** `display: flex; align-items: center; justify-content: space-between; margin-top: 18px; padding-top: 0; border-top: none;`
  - **Cambio clave vs. Actual:** Se elimina la línea divisoria `border-top` y el exceso de padding vertical (`~44 px` acumulados en Actual → `18 px` limpios en Referencia).
- **Texto izquierdo:** `Control de acceso estricto por rol (RBAC)` (`11 px`, `font-weight: 400`, `#94a3b8`, `var(--font-sans)`).
- **Keycap derecho:** `<kbd>Enter</kbd>`
  - Estilos: `display: inline-flex; align-items: center; justify-content: center; padding: 2px 7px; border-radius: 4px; background: #131c2e; border: 1px solid #28374f; color: #cbd5e1; font-family: var(--font-mono); font-size: 10.5px; font-weight: 500; line-height: 1.4;`
  - **Cambio clave vs. Actual:** Se reduce el tamaño y peso visual respecto al `Enter` sobredimensionado (`12 px` blanco brillante) de la vista Actual.

---

### 4.8. Barra de Estado Inferior (`Footer`)

- **Contenedor:** `width: 100%; height: 84px; padding: 12px 24px 0; display: flex; align-items: flex-start; justify-content: space-between; background: #0b111e; border-top: 1px solid #1e293b;`
- **Texto izquierdo:** `SQLite WAL · Aritmética exacta i64` (`11.5 px`, `font-weight: 400`, `#cbd5e1`, `var(--font-mono)`).
- **Texto derecho:** `Respaldo 3-2-1 activo · 03:00 UTC` (`11.5 px`, `font-weight: 400`, `#cbd5e1`, `var(--font-mono)`, `font-variant-numeric: tabular-nums`).
- **Diferencia vs. Actual:** Contraste de texto elevado (`#cbd5e1` en Referencia vs. `#94a3b8` en Actual) y alineación superior a `12 px` bajo el hairline en la banda inferior de `84 px` (en lugar de una franja comprimida de `34 px` pegada al borde inferior).

---

## 5. Contratos de Datos, Formateo y Estados Vacíos

### 5.1. Contrato de ViewModel requerido por la vista de Login

```json
{
  "app_version": "LAN v1.4",
  "health_badge": {
    "status": "ok",
    "label": "/health 200 OK · WAL"
  },
  "local_node": {
    "label": "Nodo local",
    "endpoint": "192.168.1.10:3000"
  },
  "server_datetime_iso": "2026-12-20T11:22:00-03:00",
  "session_ttl_label": "Sesión local 12h",
  "quick_terminals": [
    {
      "id": "caja-01",
      "display_name": "L. Gómez",
      "username": "l.gomez",
      "terminal_short": "Caja 01",
      "role_code": "CAJA",
      "destination_label": "Mostrador POS · Terminal Caja 01",
      "destination_icon": "pos",
      "active_shift_number": 42
    },
    {
      "id": "consola",
      "display_name": "M. Benítez",
      "username": "m.benitez",
      "terminal_short": "Consola",
      "role_code": "ADMIN",
      "destination_label": "Consola Gerencial",
      "destination_icon": "console",
      "active_shift_number": null
    }
  ],
  "footer_left": "SQLite WAL · Aritmética exacta i64",
  "footer_right": "Respaldo 3-2-1 activo · 03:00 UTC"
}
```

### 5.2. Reglas de Formateo

| Dato | Formato Exacto | Reglas Tipográficas |
| :--- | :--- | :--- |
| Versión LAN | `LAN v{major}.{minor}` (ej. `LAN v1.4`) | `var(--font-mono)`, `11 px`, `tabular-nums` |
| Endpoint de nodo | `Nodo local · {ip}:{puerto}` (ej. `Nodo local · 192.168.1.10:3000`) | `var(--font-mono)`, `11 px`, `tabular-nums`, separador punto medio ` · ` |
| Fecha y hora topbar | `DD/MM/YYYY · HH:MM` (24 h, ej. `20/12/2026 · 11:22`) | `var(--font-mono)`, `11.5 px`, `tabular-nums`, actualización cada minuto sin salto de ancho |
| Número de turno | `Turno #{entero}` (ej. `Turno #42`) | `var(--font-mono)`, `11 px`, `font-weight: 600`, `tabular-nums` |
| Códigos de rol | Mayúsculas compactas (`CAJA`, `ADMIN`, `RBAC`) | `var(--font-mono)`, `10–10.5 px`, `font-weight: 700`, `text-transform: uppercase` |
| Destino asignado | `{Módulo} · {Terminal}` (ej. `Mostrador POS · Terminal Caja 01`) | Una sola línea con `text-overflow: ellipsis` si supera `260 px` |

### 5.3. Degradación Limpia en Estados Vacíos, Cero o Sin Turno

- **`quick_terminals` vacío (`[]`):** Ocultar completamente la sección `ACCESO RÁPIDO POR TERMINAL` (sin dejar huecos ni encabezados huérfanos); el badge de cabecera de la tarjeta degrada a `RBAC`, el input `Usuario o legajo` queda vacío con placeholder `Ingresá tu usuario`, y `Destino asignado` muestra `Consola Gerencial o Mostrador POS` (en una línea con `ellipsis`) sin badge de turno.
- **Terminal seleccionada sin turno abierto (`active_shift_number: null` o `0`, por ejemplo en rol `ADMIN` / `Consola`):** Reemplazar el badge verde `Turno #42` por un badge neutro oscuro (`#1e293b` bg / `#30415c` borde / `#cbd5e1` texto) con etiqueta `Sin turno` (para caja sin apertura) o `Consola` (para rol administrativo), evitando mostrar `Turno #0` o `Turno #null`.
- **Seguridad en campo de contraseña al usar acceso rápido:** La Referencia muestra el estado visual con credenciales completas (`••••••••`), pero en operación productiva real nunca deben inyectarse contraseñas en el HTML; al seleccionar un tile de acceso rápido, autocompletar `Usuario o legajo` (`l.gomez`), mantener vacío el campo `Contraseña o PIN` (mostrando placeholder `Ingresá tu clave operativa` en `#64748b`) y mover el foco automáticamente al input de contraseña (salvo en modo demo/seed explícitamente habilitado por entorno).
- **Endpoint IP no disponible:** Si no se resuelve la IP LAN, degradar `Nodo local · 192.168.1.10:3000` a `Nodo local · 127.0.0.1:3000` o `Nodo local · LAN` sin romper la píldora.
- **Healthcheck degradado (no `200 OK`):** Mantener la estructura del badge de alto contraste cambiando la paleta semántica a alerta (`#fee2e2` bg / `#991b1b` texto / `#dc2626` dot) con el código real devuelto.

---

## 6. Plan de Ejecución Secuencial

### Fase 1 — Tokens CSS y Limpieza del Shell (Riesgo Bajo)
1. Incorporar en `:root` las variables de color de alto contraste (`--status-ok-bg: #e6f9ed`, `--status-ok-text: #14532d`, `--status-ok-dot: #16a34a`), bordes activos (`--border-tile-active: #4ba3e3`), texto terciario (`--text-tertiary: #cbd5e1`) y dimensiones del shell (`--shell-topbar-height: 56px`, `--shell-footer-height: 84px`).
2. Ajustar la geometría del contenedor raíz (`100dvh`, `grid-template-rows: 56px 1fr 84px`) y alinear el pie inferior con `padding: 12px 24px 0` y color `#cbd5e1`.

### Fase 2 — Refactorización del Topbar (Riesgo Bajo)
1. Actualizar el subtítulo de marca de `LAN Offline-First` a `LAN v1.4` (consumido desde el contrato de contexto de plantilla).
2. Aplicar el estilo de badge semántico de alto contraste al indicador `/health 200 OK · WAL`.
3. Poblar la píldora de nodo con el endpoint real (`Nodo local · 192.168.1.10:3000`) en color `#cbd5e1`.
4. Eliminar el `<kbd>T</kbd>` dentro del botón `Plano Nocturno`.
5. Sustituir el texto `SQLite WAL` del extremo derecho por el reloj/fecha `DD/MM/YYYY · HH:MM` con `font-variant-numeric: tabular-nums`.

### Fase 3 — Reestructuración Visual de la Tarjeta Existente (Riesgo Medio)
1. Ajustar paddings y márgenes internos de la tarjeta (`448 px` de ancho, `padding: 24px 24px 20px`, espaciado `14–16 px` entre bloques).
2. Diferenciar el color de placeholder (`#64748b`) del texto ingresado (`#f8fafc`) en los inputs `Usuario o legajo` y `Contraseña o PIN`.
3. Compactar el bloque `Destino asignado` a una sola línea (`min-height: 54px`), sustituir el ícono por terminal POS (`#7dd3fc`) y reemplazar el badge `Argon2id` por el badge de turno de alto contraste (`Turno #42`).
4. Ajustar la altura del botón `Ingresar al sistema` a `42 px`.
5. Eliminar el divisor horizontal superior del pie interno de la tarjeta y compactar el keycap `Enter` (`10.5 px`, `#cbd5e1`).

### Fase 4 — Integración del Selector `ACCESO RÁPIDO POR TERMINAL` e Interactividad (Riesgo Medio-Alto)
1. Exponer desde el handler de la vista de login el arreglo `quick_terminals` y la metadata de turno activo y nodo LAN.
2. Renderizar el bloque `ACCESO RÁPIDO POR TERMINAL` con grilla `repeat(2, minmax(0, 1fr))` y estados seleccionado/inactivo fieles a la Referencia.
3. Conectar la isla JS mínima (sin dependencias externas) para sincronizar al hacer clic en un tile:
   - Estado visual activo/inactivo de las tarjetas (`aria-pressed`).
   - Badge de rol en la cabecera de la tarjeta (`CAJA` ↔ `ADMIN`).
   - Valor del campo `Usuario o legajo`.
   - Contenido, ícono y badge de turno del bloque `Destino asignado`.
4. Verificar degradación limpia cuando `quick_terminals` esté vacío o no haya turno abierto.

---

## 7. Checklist de Verificación Visual (Criterios de Aceptación)

- [ ] En captura `1920 × 1080 px`, el topbar mide `56 px` de alto y muestra `Mini-ERP` + `LAN v1.4` a la izquierda.
- [ ] El badge `/health 200 OK · WAL` tiene fondo menta claro de alto contraste (`#e6f9ed`), punto verde (`#16a34a`) y texto verde bosque (`#14532d`).
- [ ] La píldora de nodo muestra `Nodo local · 192.168.1.10:3000` (o el `ip:puerto` LAN real del servidor) en monospace tabular legible (`#cbd5e1`).
- [ ] El botón `Plano Nocturno` NO contiene ningún badge `T` interno y a su derecha aparece la fecha y hora en formato `DD/MM/YYYY · HH:MM` (sin texto duplicado `SQLite WAL`).
- [ ] La tarjeta principal tiene `448 px` de ancho, bordes `1 px solid #233146`, radio `10 px` y una altura total aproximada de `520–530 px` sin desbordes ni scroll vertical en `1920 × 1080 px`.
- [ ] El badge de la esquina superior derecha de la tarjeta muestra el rol activo (`CAJA` en celeste `#38bdf8` con texto `#082f49`), no `RBAC` fijo.
- [ ] Debajo del divisor de cabecera se visualiza la sección `ACCESO RÁPIDO POR TERMINAL` en 2 columnas iguales (`L. Gómez / Caja 01 [CAJA]` seleccionado con borde `#4ba3e3` y `M. Benítez / Consola [ADMIN]` inactivo con borde `#243247` y badge oscuro).
- [ ] Al seleccionar `L. Gómez`, `Usuario o legajo` refleja `l.gomez` y `Destino asignado` muestra en **una sola línea** (`~54 px` de alto) el ícono POS celeste (`#7dd3fc`), `Mostrador POS · Terminal Caja 01` y el badge de alto contraste `Turno #42` (`#e6f9ed` / `#14532d`).
- [ ] Al seleccionar `M. Benítez`, el estado activo de borde celeste y badge se transfiere a la segunda tarjeta, el badge de cabecera cambia a `ADMIN`, `Usuario o legajo` cambia a `m.benitez` y `Destino asignado` actualiza su texto y estado sin mostrar `Turno #42`.
- [ ] El botón `Ingresar al sistema` ocupa el `100%` del ancho interior (`400 px`), mide `42 px` de alto, conserva fondo `#c2d2fa` y texto `#0f172a`.
- [ ] No existe ninguna línea divisoria horizontal entre `Ingresar al sistema` y `Control de acceso estricto por rol (RBAC)`, y el indicador `Enter` se ve compacto (`10.5 px`, `#cbd5e1`).
- [ ] La barra inferior muestra `SQLite WAL · Aritmética exacta i64` a la izquierda y `Respaldo 3-2-1 activo · 03:00 UTC` a la derecha en `#cbd5e1`, con la geometría de pie alineada a la Referencia (`~84 px` de banda inferior con texto a `12 px` del borde superior).
