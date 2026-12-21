# Especificación Técnica de Refactorización Visual: `mostrador_pos_caja` (Actual → Referencia 1:1)

---

## 1. Diagnóstico Forense de Brechas (Gap Analysis)

A continuación se enumeran todas las divergencias estructurales, geométricas, cromáticas, tipográficas y de densidad informativa detectadas al comparar `actual-1920x1080.png` frente a `referencia-1920x1080.png` (viewport `1920×1080`):

1. **Desalineación vertical entre header del Sidebar y Topbar (`~12px` de desfase):** En Actual, el divisor inferior del header del sidebar (`Mini-ERP`) cae en `y ≈ 60px`, mientras que el borde inferior de la topbar cae en `y ≈ 48px`, generando una intersección en "T" quebrada. En Referencia ambos planos comparten una altura unificada de `48px` con una línea divisoria continua de extremo a extremo.
2. **Desalineación del eje izquierdo entre Topbar y contenido principal:** En Actual, la primera píldora de la topbar (`ADMIN / POS`) comienza con `~18px` de margen izquierdo respecto al sidebar, mientras que `Mostrador POS` y las tarjetas comienzan con `~42px`. En Referencia, tanto la píldora `Turno #42 abierto` como `Mostrador POS`, el Buscador FTS5 y el Carrito en vivo comparten un eje izquierdo estricto de `24px` desde el borde del sidebar (`x = 264px`).
3. **Contaminación de identidad y rol en el Sidebar:** Actual mezcla identidad administrativa (`admin`, badge azul `ADMIN`, botón `⇄` de intercambio y una sección completa `ADMINISTRACIÓN` con `← Volver a Consola Admin` y `Terminal ADMIN`). Referencia muestra un shell enfocado 100% en mostrador: `LAN v1.4`, badge discreto `CAJA` a la derecha del header, ausencia de la sección `ADMINISTRACIÓN`, y footer de operador de caja (`L. Gómez` / `Terminal Caja 01`).
4. **Jerarquía y contraste deficientes en el indicador de turno de la Topbar:** Actual usa una píldora verde oscura (`#102A22` con texto `#6EE7B7`) de baja prominencia visual precedida por un badge distractivo `ADMIN / POS` (`#5B9BF3`). Referencia elimina `ADMIN / POS` y promueve el estado operativo a una píldora de **alto contraste** fondo menta claro (`#DCFCE7`) con texto verde oscuro (`#065F46`) e ícono check circular (`✓ Turno #42 abierto`), acompañada por telemetría técnica (`HID ≤ 65 ms · SSE Activo`).
5. **Controles mal ubicados entre Topbar y subheader de página (pérdida de `~44px` verticales):** Actual coloca `Estado /health`, `Atajos ?` y `Plano Nocturno T` en la topbar, y abre una **segunda fila** bajo el título `Mostrador POS` para `Operador: admin ADMIN`, `Movimiento de Caja`, `Turno / Arqueo (F8)` y texto plano `Documento Interno`. Referencia consolida la topbar derecha con `☾ Plano Nocturno`, `Turno / Arqueo (F8)` y `📄 Documento interno`, dejando la cabecera de página en **una única fila limpia** (`Mostrador POS` a la izquierda + 4 atajos `F2/F4/F6/F9` a la derecha).
6. **Ausencia total de resultados/accesos rápidos dentro de la tarjeta `Buscador FTS5 y lector HID`:** En Actual la tarjeta del buscador muestra únicamente el campo de texto y deja espacio muerto. En Referencia integra inmediatamente debajo del input una grilla `2×2` de tarjetas de productos seleccionables (nombre, EAN-13, stock disponible y precio en azul claro `#93B4F5`), elevando la densidad operativa.
7. **Anidamiento redundante (doble card) en `Carrito en vivo`:** En Actual, `Carrito en vivo` está envuelto dentro de una tarjeta con borde y padding (`#101726`) que a su vez contiene una tabla con su propio borde interno, desperdiciando `~36px` de ancho útil y creando ruido visual. En Referencia se elimina el contenedor externo: la cabecera (`Carrito en vivo`, badge `3 ítems`, acción `Limpiar (F9)`) flota directamente sobre el canvas (`#0B0F19`) y la tabla actúa como única superficie contenida.
8. **Falta de controles interactivos y alineación tabular en la tabla del carrito:** Actual carece de la 5ª columna de eliminación individual (`×`), carece del stepper compacto `- N +` en `CANT.`, y desalinea las cabeceras `UNITARIO` y `SUBTOTAL` respecto a sus valores numéricos. Referencia alinea `PRODUCTO` a la izquierda (2 líneas: nombre + EAN), `CANT.` centrado sobre el stepper `- N +`, `UNITARIO` y `SUBTOTAL` estrictamente a la derecha con `tabular-nums`, y una 5ª columna fija con botón `×`.
9. **Sobrecarga vertical crítica en el panel `Cobro directo y resumen` (`~895px` vs `~649px`):** En Actual, el panel derecho casi desborda el viewport `1080p` (llega a `y ≈ 1072px` aún con el carrito vacío) por desplegar **7 tarjetas separadas de radio buttons** (`Efectivo`, `Tarjeta de Débito`, `Transferencia / QR`, `Crédito 1 cuota`, `Crédito 3 cuotas`, `Crédito 6 cuotas`, `Cuenta Corriente`) más el enlace `+ Combinar otro medio de pago`. Referencia compacta los medios de pago en **3 filas agrupadas sin gap** (`Efectivo`, `Débito / Transferencia`, `Crédito 3 cuotas` con badge de recargo `+12,50 %` en ámbar `#FBBF24`), ahorrando `~246px` de altura total y manteniendo toda la pantalla cómodamente *above-the-fold*.
10. **Ausencia de selector de cliente/comprobante e identificador de ticket en el panel de cobro:** En Actual, la esquina superior derecha del panel repite `Turno #1` (redundante con la topbar) y no existe selector de cliente/comprobante. En Referencia muestra `Ticket #1085` y agrega el bloque `CLIENTE / COMPROBANTE` con selector desplegable (`Consumidor Final · Comprobante interno`) encima de la caja de totales.
11. **Discrepancia semántica y de contraste en los CTAs de cobro y etiquetas financieras:**
    - Actual etiqueta `Recargo / costo medio`; Referencia usa `Recargo medio de pago`.
    - En Actual, el botón primario `Confirmar Cobro (F4)` aparece en un gris-azulado opaco (`#6D7B9D`) de bajo impacto frente al celeste brillante del botón secundario `Enviar a Cola POS (F6)`, invirtiendo la jerarquía visual. En Referencia, `Confirmar Cobro (F4)` domina con mayor altura (`44px` vs `38px`) y un azul lavanda luminoso de altísimo contraste (`#B4C6FC` con texto `#0B101B`).
12. **Inconsistencia en densidad del Sidebar y tratamiento de atajos `<kbd>`:** En Actual los ítems del menú lateral tienen separación vertical excesiva (`~12px`), íconos de trazo fino poco homogéneos (ej. carrito en lugar de storefront para `Mostrador POS`) y etiquetas `Alt+N` sin borde definido. En Referencia los ítems son más compactos (`34px` de alto, `gap: 4px`), con íconos sólidos nítidos y `<kbd>` con borde `1px solid #263248`.

---

## 2. Sistema de Diseño y Tokens CSS (`:root`)

```css
:root {
  /* === Fondos y Superficies (Dark Mode - Plano Nocturno) === */
  --bg-canvas: #0b0f19;              /* Lienzo principal detrás de cards y tabla */
  --bg-shell: #0d121e;               /* Sidebar izquierdo y Topbar superior */
  --bg-surface: #101726;             /* Cards principales (Buscador, Tabla Carrito, Panel Cobro) */
  --bg-surface-elevated: #141d2e;    /* Thead tabla, sub-card resumen financiero, botones topbar */
  --bg-surface-item: #111a2b;        /* Cards de resultados rápidos FTS5 y estado hover filas */
  --bg-surface-active: #17233a;      /* Ítem activo del sidebar y medio de pago seleccionado */
  --bg-input: #0a0f1a;               /* Inputs, select, stepper y chips kbd oscuros */
  --bg-kbd: #131c2e;                 /* Fondo de atajos de teclado (F2, F4, Alt+N) */

  /* === Bordes y Divisores === */
  --border-shell: #1d273b;           /* Divisores estructurales de sidebar y topbar */
  --border-subtle: #1f2a3e;          /* Borde perimetral de cards, tablas y divisores de filas */
  --border-control: #27344d;         /* Borde de inputs, selects, botones secundarios y kbd */
  --border-control-hover: #3b4d6e;   /* Hover en controles y cards clicables */
  --border-active: #5a7ec8;          /* Borde de selección activa (radio seleccionado / focus) */

  /* === Tipografía === */
  --font-sans: "Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  --font-mono: "JetBrains Mono", "Fira Code", ui-monospace, SFMono-Regular, Menlo, monospace;

  /* === Colores de Texto === */
  --text-primary: #f8fafc;           /* Títulos, importes principales, texto activo */
  --text-secondary: #cbd5e1;         /* Labels de formulario, valores secundarios, botones shell */
  --text-muted: #8b99b0;             /* Subtítulos, EAN-13, stock, headers de tabla, placeholders */
  --text-subtle: #64748b;            /* Títulos de grupo del sidebar (OPERACIÓN CAJA) */
  --text-on-accent: #0b101b;         /* Texto oscuro sobre botones CTA y logo ME */

  /* === Acentos y Colores Semánticos === */
  --accent-brand: #93b4f5;           /* Logo ME, precios en cards de búsqueda rápida */
  --accent-primary: #b4c6fc;         /* CTA primario: Confirmar Cobro (F4) */
  --accent-primary-hover: #c6d4ff;   /* Hover CTA primario */
  --accent-secondary: #a3d5fa;       /* CTA secundario: Enviar a Cola POS (F6) */
  --accent-secondary-hover: #b8e0fc; /* Hover CTA secundario */

  /* === Badges y Estados de Alto Contraste === */
  --status-success-bg: #dcfce7;      /* Píldora "Turno #42 abierto" */
  --status-success-text: #065f46;    /* Texto píldora turno abierto (contraste > 9:1) */
  --status-success-icon: #059669;    /* Ícono check circular en píldora turno */
  --status-warning-text: #fbbf24;    /* Recargo porcentual (+12,50 %) */
  --status-danger-text: #f87171;     /* Acción destructiva "Limpiar (F9)" */
  --status-danger-hover: #fca5a5;    /* Hover acción destructiva */
  --badge-neutral-bg: #1a2438;       /* Pill "3 ítems" y badge "CAJA" */
  --badge-neutral-text: #cbd5e1;

  /* === Radios de Borde === */
  --radius-xs: 4px;                  /* kbd, input descuento, badge contador */
  --radius-sm: 6px;                  /* Inputs, select, botones topbar, ítems nav, stepper */
  --radius-md: 8px;                  /* Tabla carrito, sub-card resumen, grupo medios de pago, CTAs */
  --radius-lg: 10px;                 /* Cards principales (Buscador y Panel Cobro) */

  /* === Dimensiones del Shell y Espaciado === */
  --sidebar-width: 240px;
  --topbar-height: 48px;
  --content-max-width: 1232px;
  --content-pad-top: 20px;
  --content-pad-x: 24px;
  --grid-gap: 24px;
  --col-left-min: 620px;
  --col-right-width: 500px;
}
```

---

## 3. Arquitectura del Layout Shell y Geometría

### 3.1. Estructura del Shell de Aplicación (`1920×1080`)

```css
.app-shell {
  display: grid;
  grid-template-columns: var(--sidebar-width) minmax(0, 1fr); /* 240px | 1680px */
  grid-template-rows: var(--topbar-height) minmax(0, 1fr);    /* 48px  | 1032px */
  grid-template-areas:
    "sidebar topbar"
    "sidebar main";
  min-height: 100vh;
  background-color: var(--bg-canvas);
  color: var(--text-primary);
}
```

- **Alineación crítica de bordes (`y = 48px`):** El `.sidebar-brand-header` dentro de `grid-area: sidebar` DEBE tener exactamente `height: 48px; box-sizing: border-box; border-bottom: 1px solid var(--border-shell);` para empatar al píxel con `.topbar` (`height: 48px; border-bottom: 1px solid var(--border-shell);`).
- **Sidebar (`240px` × `100vh`):** `display: flex; flex-direction: column; border-right: 1px solid var(--border-shell); background: var(--bg-shell);`. El bloque de navegación ocupa `flex: 1 1 auto` y el footer del operador queda anclado abajo (`margin-top: auto`).
- **Topbar (`1680px` × `48px`):** `display: flex; align-items: center; justify-content: space-between; padding: 0 24px; background: var(--bg-shell);`.

### 3.2. Geometría del Área Principal (`<main>`)

- **Alineación a la izquierda (NO centrada en 1920px):**
  ```css
  .pos-main {
    grid-area: main;
    padding: 20px 24px 24px 24px;
    overflow-y: auto;
  }

  .pos-container {
    width: 100%;
    max-width: 1232px; /* 708px (izq) + 24px (gap) + 500px (der) */
    margin: 0;         /* Alineado a la izquierda en x = 264px, en eje con la topbar */
  }
  ```
- **Page Header (1 sola fila):** `margin-bottom: 16px; height: 32px; display: flex; align-items: center; justify-content: space-between;`.
- **Grid de Trabajo POS (2 columnas):**
  ```css
  .pos-workspace-grid {
    display: grid;
    grid-template-columns: minmax(0, 1.416fr) minmax(440px, 500px); /* En 1232px: 708px | 500px */
    gap: 24px;
    align-items: start;
  }
  ```
- **Columna Izquierda (`708px`):** `display: flex; flex-direction: column; gap: 20px;`.
  - Bloque 1: Card `Buscador FTS5 y lector HID` (`height: auto`, `~224px` con 4 resultados).
  - Bloque 2: Sección `Carrito en vivo` **sin card envolvente** (cabecera suelta de `24px` + `margin-bottom: 10px` + tabla con borde propio).
- **Columna Derecha (`500px`):**
  - Bloque único: Card `Cobro directo y resumen` (`height: auto`, `~649px` completos).
- **Eliminaciones estructurales obligatorias respecto a Actual:**
  1. Eliminar la fila secundaria del page header (`Operador: admin ADMIN`, botón `Movimiento de Caja`, `Turno / Arqueo (F8)`, `Documento Interno`).
  2. Eliminar el wrapper `.card` exterior que encerraba a `Carrito en vivo` y su tabla.
  3. Eliminar la sección `ADMINISTRACIÓN` del sidebar en la vista de Caja.
  4. Eliminar la píldora `ADMIN / POS` y los botones `Estado /health` y `Atajos ?` de la topbar.
  5. Eliminar la lista extendida de 7 tarjetas individuales de medios de pago y el enlace `+ Combinar otro medio de pago` del flujo principal.

---

## 4. Especificación Forense Componente por Componente

### 4.1. Sidebar Izquierdo (`240px`)

| Sub-región | Estado Actual | Estado Referencia (Objetivo 1:1) |
| :--- | :--- | :--- |
| **Header (`height: 48px`)** | Logo `ME` + `Mini-ERP` + `admin` + badge `ADMIN` + botón `⇄` (`~60px` alto) | Logo `ME` (`30×30px`, `#93B4F5`, texto `#0B101B` `12px` `700`, `radius: 6px`) + pila texto (`Mini-ERP` `14px` `700` `#F8FAFC` / `LAN v1.4` `11px` mono `#8B99B0`) + badge derecha **`CAJA`** (`10px` mono `600`, `padding: 2px 7px`, `radius: 4px`, fondo `#141D2E`, borde `1px solid #27344D`, texto `#CBD5E1`). |
| **Grupo Navegación** | Título `OPERACIÓN CAJA` + 5 ítems muy separados (`gap: 12px`) con íconos finos y `Alt+N` sin borde | Título `OPERACIÓN CAJA` (`10.5px` `600`, uppercase, `letter-spacing: 0.06em`, `#64748B`, `padding: 16px 16px 8px`). Lista `padding: 0 10px; gap: 4px`. |
| **Ítems del Menú** | `Caja (Alt+1)`, `Mostrador POS (Alt+2)` (ícono carrito), `Clientes (Alt+3)`, `Cuentas Ctes. (Alt+4)`, `Devoluciones (Alt+5)` | Altura `34px`, `padding: 0 10px`, `border-radius: 6px`, `display: flex; align-items: center; justify-content: space-between`. Ícono sólido `15px` + texto `13px` `500` (`#CBD5E1`; activo `#F8FAFC` `600`). Ícono de `Mostrador POS`: **storefront / mostrador**. Atajo `<kbd>`: `11px` mono, `#8B99B0`, `padding: 1px 6px`, fondo `#0E1525`, borde `1px solid #263248`, `radius: 4px`. Estado activo (`Mostrador POS`): fondo `#17233A`, borde `1px solid #2C3E5E`. |
| **Sección Inferior** | Bloque `ADMINISTRACIÓN` con `← Volver a Consola Admin` | **Eliminado.** Espacio libre limpio hasta el footer. |
| **Footer Operador** | `admin` / `Terminal ADMIN` + botón salida | `border-top: 1px solid #1D273B; padding: 12px 16px; display: flex; align-items: center; justify-content: space-between;`. Izquierda: **`L. Gómez`** (`13px` `600` `#F8FAFC`) y **`Terminal Caja 01`** (`11px` `#8B99B0`). Derecha: botón cuadrado `32×32px`, fondo `#141D2E`, borde `1px solid #27344D`, `radius: 6px`, ícono logout (`14px` `#CBD5E1`). |

---

### 4.2. Topbar Superior (`height: 48px`, `padding: 0 24px`)

- **Layout:** `display: flex; align-items: center; justify-content: space-between;`.
- **Bloque Izquierdo (`display: flex; align-items: center; gap: 12px;`):**
  1. **Badge de Turno Abierto (Alto Contraste):**
     - Texto literal: `Turno #42 abierto` (con ícono check circular `13px` `#059669` a la izquierda, `gap: 6px`).
     - Estilo: `background: #DCFCE7; color: #065F46; font-family: var(--font-mono); font-size: 12px; font-weight: 600; padding: 4px 10px; border-radius: 5px; line-height: 1.2;`.
  2. **Indicador de Telemetría Hardware/SSE (Nuevo):**
     - Texto literal: `HID ≤ 65 ms · SSE Activo`.
     - Estilo: `background: #131C2E; color: #CBD5E1; font-family: var(--font-mono); font-size: 11.5px; font-weight: 500; padding: 4px 10px; border-radius: 5px; font-variant-numeric: tabular-nums;`.
- **Bloque Derecho (`display: flex; align-items: center; gap: 8px;`):**
  - Todos los botones comparten clase base: `height: 30px; padding: 0 12px; background: #141D2E; border: 1px solid #27344D; border-radius: 6px; color: #E2E8F0; font-size: 12px; font-weight: 500; display: inline-flex; align-items: center; gap: 6px; cursor: pointer;`.
  - Hover: `border-color: #3B4D6E; background: #1A253B;`.

| Botón en Actual | Botón en Referencia | Cambio Aplicado |
| :--- | :--- | :--- |
| `Estado /health` | *(Eliminado)* | Reemplazado por indicador pasivo `HID ≤ 65 ms · SSE Activo` a la izquierda. |
| `Atajos ?` | *(Eliminado)* | Los atajos operativos ya son visibles en el header y sidebar. |
| `Plano Nocturno` + `<kbd>T</kbd>` | `☾ Plano Nocturno` | Reemplaza `<kbd>T</kbd>` por ícono luna creciente (`13px`) a la izquierda. |
| *(Estaba en subheader del main)* | `Turno / Arqueo (F8)` | Promovido a la topbar global derecha. |
| *(Texto plano en subheader del main)* | `📄 Documento interno` | Promovido a la topbar como botón/control con ícono documento (`13px`) a la izquierda y minúscula en `interno`. |

---

### 4.3. Cabecera de Página (Page Header)

- **Qué cambia:** Se suprime íntegramente la fila 2 (`Operador: admin ADMIN`, `Movimiento de Caja`, `Turno / Arqueo (F8)`, `Documento Interno`).
- **Estructura:** `display: flex; align-items: center; justify-content: space-between; margin-bottom: 16px;`.
- **Izquierda:** `<h1>Mostrador POS</h1>` — `font-size: 22px; font-weight: 700; line-height: 1.25; letter-spacing: -0.02em; color: #F8FAFC; margin: 0;`.
- **Derecha (Leyenda de atajos):** `display: flex; align-items: center; gap: 14px;`.
  - Ítems literales:
    1. `<kbd>F2</kbd> <span>Buscar</span>`
    2. `<kbd>F4</kbd> <span>Cobrar</span>`
    3. `<kbd>F6</kbd> <span>Cola POS</span>`
    4. `<kbd>F9</kbd> <span>Limpiar</span>`
  - `<kbd>`: `font-family: var(--font-mono); font-size: 11px; font-weight: 600; color: #CBD5E1; background: #131C2E; border: 1px solid #27344D; border-radius: 4px; padding: 2px 6px; margin-right: 5px;`.
  - `<span>`: `font-size: 12px; color: #8B99B0;`.

---

### 4.4. Tarjeta `Buscador FTS5 y lector HID` (Columna Izquierda, Superior)

- **Contenedor:** `background: #101726; border: 1px solid #1F2A3E; border-radius: 10px; padding: 16px 18px;`.
- **Cabecera (`display: flex; justify-content: space-between; align-items: baseline; margin-bottom: 12px;`):**
  - Título: `Buscador FTS5 y lector HID` (`14.5px`, `font-weight: 600`, `#F8FAFC`).
  - Meta derecha: `EAN-13 / SKU exacto` (`11.5px`, `font-family: var(--font-mono)`, `#8B99B0`).
- **Campo de Búsqueda:**
  - Contenedor `position: relative; display: flex; align-items: center; height: 40px; background: #0A0F1A; border: 1px solid #27344D; border-radius: 6px; padding: 0 10px 0 12px; gap: 10px;`.
  - Focus-within: `border-color: #5A7EC8; box-shadow: 0 0 0 1px rgba(90, 126, 200, 0.35);`.
  - Ícono izquierdo: código de barras/scanner (`16px`, `#8B99B0`).
  - Input: `flex: 1; background: transparent; border: 0; outline: none; color: #F8FAFC; font-size: 13px;`. Placeholder literal: `Escribí nombre, SKU o escaneá código de barras...` (color `#8B99B0`).
  - Derecha: `<kbd>F2</kbd>` (`padding: 2px 6px; font-size: 11px; font-family: var(--font-mono); background: #141D2E; border: 1px solid #27344D; border-radius: 4px; color: #CBD5E1;`).
- **Grilla de Resultados Rápidos FTS5 (Nuevo respecto a Actual):**
  - Contenedor: `margin-top: 12px; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px;`.
  - Cada tarjeta de producto (`<button type="button" class="pos-quick-item">`):
    - Layout: `display: flex; align-items: center; justify-content: space-between; gap: 12px; text-align: left; width: 100%; padding: 10px 12px; background: #111A2B; border: 1px solid #222F46; border-radius: 7px; cursor: pointer;`.
    - Hover: `background: #17233A; border-color: #3B4D6E;`.
    - Columna izquierda (`min-width: 0; display: flex; flex-direction: column; gap: 3px;`):
      - Nombre: `font-size: 13px; font-weight: 600; color: #F1F5F9; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;`.
      - Subtítulo meta: `font-family: var(--font-mono); font-size: 11px; color: #8B99B0; font-variant-numeric: tabular-nums;`. Formato: `{ean_o_sku} · Stock {cantidad} u.`.
    - Columna derecha (precio): `font-family: var(--font-mono); font-size: 13px; font-weight: 600; color: #93B4F5; font-variant-numeric: tabular-nums; white-space: nowrap;`.
  - Ejemplos literales visibles en Referencia:
    1. `Disco Corte Tyrolit 115mm` | `7790123456011 · Stock 42 u.` | `$ 3.250,00`
    2. `Adhesivo Epoxi Poxipol 70g` | `7790852001420 · Stock 15 u.` | `$ 8.900,00`
    3. `Lámpara LED Philips 12W Fría` | `8718699654321 · Stock 29 u.` | `$ 4.600,00`
    4. `Cable Unipolar 2.5mm x10m` | `7791122004890 · Stock 11 u.` | `$ 14.200,00`
  - **Comportamiento esperado:** Clic en una tarjeta agrega `1` unidad al carrito (o incrementa cantidad si ya existe) y devuelve el foco al input FTS5.

---

### 4.5. Sección `Carrito en vivo` (Columna Izquierda, Inferior)

- **Cambio clave:** **Sin card externa envolvente.** La barra de título se apoya directo sobre `--bg-canvas` (`#0B0F19`) y la tabla es la única superficie delimitada.
- **Barra de Título (`display: flex; align-items: center; justify-content: space-between; margin-bottom: 10px;`):**
  - Izquierda (`display: flex; align-items: center; gap: 10px;`):
    - Título: `Carrito en vivo` (`14.5px`, `font-weight: 600`, `#F8FAFC`).
    - Badge contador: `3 ítems` (`font-family: var(--font-mono); font-size: 11px; font-weight: 500; color: #CBD5E1; background: #1A2438; border: 1px solid #27344D; border-radius: 4px; padding: 2px 8px; font-variant-numeric: tabular-nums;`).
  - Derecha:
    - Botón texto `Limpiar (F9)` (`background: transparent; border: 0; padding: 0; font-size: 12.5px; font-weight: 600; color: #F87171; cursor: pointer;`). Hover: `color: #FCA5A5; text-decoration: underline;`.
- **Tabla de Ítems:**
  - Contenedor: `background: #101726; border: 1px solid #1F2A3E; border-radius: 8px; overflow: hidden;`.
  - `table`: `width: 100%; border-collapse: collapse; table-layout: fixed;`.
  - `thead tr`: `background: #141D2E; border-bottom: 1px solid #1F2A3E; height: 34px;`.
  - `th`: `font-size: 11px; font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; color: #8B99B0; padding: 0 14px;`.
  - `tbody tr`: `border-bottom: 1px solid #1E293B;` (`last-child`: `border-bottom: 0;`), `height: 56px;`. Hover: `background: #141E30;`.

#### Mapeo Comparativo de Columnas del Carrito

| Columna | Ancho | Alineación (`th` y `td`) | Actual | Referencia (Objetivo 1:1) |
| :--- | :--- | :--- | :--- | :--- |
| **1. `PRODUCTO`** | `auto` (`~44%`) | `left` | Texto simple / fila vacía | 2 líneas: Nombre (`13px` `600` `#F1F5F9`) + EAN-13 (`11px` mono `#8B99B0`, `margin-top: 2px`). Ej: `Disco Corte Tyrolit 115mm` / `7790123456011`. |
| **2. `CANT.`** | `104px` | `center` | Sin stepper visible | Stepper compacto unido (`display: inline-flex; align-items: center; height: 26px; background: #0A0F1A; border: 1px solid #27344D; border-radius: 5px;`): botón `-` (`24px`), cantidad (`28px` mono `12px` `tabular-nums` `#F8FAFC`), botón `+` (`24px`). |
| **3. `UNITARIO`** | `118px` | `right` | Desalineada a la izq. | Precio unitario (`12.5px` mono `500` `tabular-nums` `#E2E8F0`). Ej: `$ 3.250,00`. |
| **4. `SUBTOTAL`** | `124px` | `right` | Desalineada a la izq. | Subtotal línea (`12.5px` mono `600` `tabular-nums` `#F8FAFC`). Ej: `$ 6.500,00`. |
| **5. *(Acción)*** | `44px` | `center` | **Inexistente** | Botón `×` (`width: 24px; height: 24px; background: transparent; border: 0; color: #8B99B0; font-size: 14px;`). Hover: `color: #F87171;`. |

---

### 4.6. Panel `Cobro directo y resumen` (Columna Derecha, `500px`)

- **Contenedor:** `background: #101726; border: 1px solid #1F2A3E; border-radius: 10px; padding: 18px 20px; display: flex; flex-direction: column;`.

#### A. Cabecera del Panel
- `display: flex; align-items: baseline; justify-content: space-between; margin-bottom: 14px;`.
- Izquierda: `Cobro directo y resumen` (`15px`, `font-weight: 600`, `#F8FAFC`).
- Derecha: **`Ticket #1085`** (`12px`, `font-family: var(--font-mono)`, `#8B99B0`, `tabular-nums`) — reemplaza `Turno #1`.

#### B. Selector `CLIENTE / COMPROBANTE` (Nuevo respecto a Actual)
- Bloque `margin-bottom: 14px;`.
- Label: `CLIENTE / COMPROBANTE` (`display: block; font-size: 10.5px; font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; color: #8B99B0; margin-bottom: 6px;`).
- Select: `width: 100%; height: 38px; padding: 0 32px 0 12px; background: #0A0F1A; border: 1px solid #27344D; border-radius: 6px; color: #F1F5F9; font-size: 13px; appearance: none;` + chevron `⌄` (`#8B99B0`) posicionado a `right: 12px`.
- Valor por defecto literal: `Consumidor Final · Comprobante interno`.

#### C. Sub-card de Resumen Financiero
- Contenedor: `background: #131C2E; border: 1px solid #222F46; border-radius: 8px; padding: 14px 16px; display: flex; flex-direction: column; gap: 10px; margin-bottom: 16px;`.
- **Fila 1 (`Subtotal bruto`):** `display: flex; justify-content: space-between; align-items: center;`. Label `13px` `#CBD5E1`; valor `$ 29.600,00` (`13px` mono `500` `tabular-nums` `#F1F5F9`).
- **Fila 2 (`Descuento global (%)`):** Label `13px` `#CBD5E1`; input derecho `width: 96px; height: 28px; padding: 0 8px; text-align: right; background: #0A0F1A; border: 1px solid #2A3852; border-radius: 4px; color: #F8FAFC; font-family: var(--font-mono); font-size: 12.5px; font-variant-numeric: tabular-nums;`.
- **Fila 3 (`Recargo medio de pago`):** Reemplaza el texto literal `Recargo / costo medio` de Actual. Label `13px` `#CBD5E1`; valor `$ 0,00` (`13px` mono `500` `tabular-nums` `#F1F5F9`; si > 0, `#FBBF24`).
- **Separador:** `border-top: 1px solid #222F46; padding-top: 10px; margin-top: 2px; display: flex; justify-content: space-between; align-items: baseline;`.
- **Fila 4 (`Total a cobrar`):** Label `14.5px` `font-weight: 700` `#F8FAFC`; importe **`$ 29.600,00`** (`font-family: var(--font-mono); font-size: 23px; font-weight: 700; letter-spacing: -0.02em; font-variant-numeric: tabular-nums; color: #F8FAFC;`).

#### D. Selector `Medio de pago` (Compactación de 7 → 3 opciones agrupadas)
- Label: `Medio de pago` (`font-size: 12.5px; font-weight: 600; color: #CBD5E1; margin-bottom: 8px;`).
- **Contenedor agrupado:** `border: 1px solid #222F46; border-radius: 8px; overflow: hidden; background: #0D1422; margin-bottom: 16px;`.
- Cada opción (`label.pay-option`): `display: flex; align-items: center; justify-content: space-between; height: 42px; padding: 0 14px; border-bottom: 1px solid #1F2A3E; cursor: pointer;` (`last-child`: `border-bottom: 0;`).
- **Estado Seleccionado (`Efectivo`):** `background: #17233A; box-shadow: inset 0 0 0 1px #5A7EC8;`.
- **Radio indicator (`14px × 14px`):**
  - Seleccionado: anillo exterior `#8EAFF5` (`4px`) con núcleo claro `#E0E7FF` (o radio nativo con `accent-color: #93B4F5`).
  - No seleccionado: círculo `14px` de alto contraste (`#F8FAFC` con borde `1px solid #475569` tal como se observa en Referencia, o radio custom con borde claro `#94A3B8`).
- **Mapeo de opciones:**

| Opciones en Actual (7 filas sueltas + botón combinar) | Opciones en Referencia (3 filas agrupadas) | Etiqueta derecha y color |
| :--- | :--- | :--- |
| `Efectivo` | `Efectivo` *(seleccionada por defecto)* | `Sin recargo` (`12px` mono `#CBD5E1`) |
| `Tarjeta de Débito` + `Transferencia / QR` | `Débito / Transferencia` | `Sin recargo` (`12px` mono `#CBD5E1`) |
| `Crédito 1 cuota` + `Crédito 3 cuotas` + `Crédito 6 cuotas` | `Crédito 3 cuotas` | **`+12,50 %`** (`12px` mono `600` `#FBBF24`) |
| `Cuenta Corriente` + `+ Combinar otro medio de pago` | *(Derivado al selector `CLIENTE / COMPROBANTE` cuando se elige cliente con Cta. Cte. o fuera del bloque de cobro rápido)* | — |

#### E. Sección `Paga con ($)` y `Vuelto estimado`
- **Header (`display: flex; align-items: center; justify-content: space-between; margin-bottom: 8px;`):**
  - Izquierda: `Paga con ($)` (`12.5px`, `font-weight: 600`, `#CBD5E1`).
  - Derecha (`display: flex; gap: 6px;`): 4 chips de atajo rápido (`Exacto`, `$ 30k`, `$ 40k`, `$ 50k`):
    - `height: 24px; padding: 0 8px; background: #141D2E; border: 1px solid #27344D; border-radius: 5px; color: #E2E8F0; font-family: var(--font-mono); font-size: 11px; font-weight: 500; font-variant-numeric: tabular-nums; cursor: pointer;`.
- **Input numérico:** `width: 100%; height: 38px; padding: 0 12px; background: #0A0F1A; border: 1px solid #27344D; border-radius: 6px; color: #F8FAFC; font-family: var(--font-mono); font-size: 13px; font-variant-numeric: tabular-nums; margin-bottom: 10px;`. Valor de ejemplo en Referencia: `30000`.
- **Fila Vuelto:** `display: flex; align-items: center; justify-content: space-between; margin-bottom: 16px;`.
  - Izquierda: `Vuelto estimado` (`12.5px`, `#CBD5E1`).
  - Derecha: **`$ 400,00`** (`13px`, `font-family: var(--font-mono)`, `font-weight: 700`, `tabular-nums`, `#F8FAFC`).

#### F. Botones CTA de Acción
- Contenedor: `display: flex; flex-direction: column; gap: 10px;`.
- **CTA Primario (`Confirmar Cobro (F4)`):**
  - `width: 100%; height: 44px; background: #B4C6FC; color: #0B101B; border: 0; border-radius: 7px; font-size: 13.5px; font-weight: 700; cursor: pointer;`.
  - Hover: `background: #C6D4FF;`.
  - Disabled (carrito vacío o monto insuficiente): `opacity: 0.45; cursor: not-allowed;` (manteniendo el tono `#B4C6FC` en lugar de cambiar a un gris fangoso que confunda el estado base).
- **CTA Secundario (`Enviar a Cola POS (F6)`):**
  - `width: 100%; height: 38px; background: #A3D5FA; color: #0B101B; border: 0; border-radius: 7px; font-size: 13px; font-weight: 700; cursor: pointer;`.
  - Hover: `background: #B8E0FC;`.

---

## 5. Contratos de Datos, Formateo y Estados Vacíos

### 5.1. Campos de Datos Requeridos por la Vista Referencia

| Región | Campo / Contrato | Ejemplo Referencia | Uso en UI |
| :--- | :--- | :--- | :--- |
| **Sidebar Header** | `app_env_label`, `workspace_mode_badge` | `LAN v1.4`, `CAJA` | Subtítulo de marca y pill de modo operativo. |
| **Sidebar Footer** | `operator.display_name`, `terminal.label` | `L. Gómez`, `Terminal Caja 01` | Identidad del cajero y puesto activo. |
| **Topbar Izquierda** | `shift.number`, `shift.is_open` | `42`, `true` | Píldora de alto contraste `Turno #42 abierto`. |
| **Topbar Telemetría** | `hid.latency_ms`, `sse.connected` | `65`, `true` | Badge `HID ≤ 65 ms · SSE Activo`. |
| **Buscador Rápido** | `quick_products[]` (`id`, `name`, `barcode_ean13`, `stock_units`, `unit_price_cents`) | 4 productos top/recientes o resultados FTS5 | Grilla `2×2` de acceso rápido debajo del input FTS5. |
| **Carrito en vivo** | `cart.items[]` (`product_id`, `name`, `barcode_ean13`, `quantity`, `unit_price_cents`, `subtotal_cents`), `cart.item_count` | 3 líneas, `3 ítems` | Filas de tabla con EAN, stepper, unitario, subtotal y botón `×`. |
| **Panel Cobro** | `draft_ticket.number`, `customer_voucher_options[]`, `selected_voucher_label` | `Ticket #1085`, `Consumidor Final · Comprobante interno` | Cabecera derecha y selector `CLIENTE / COMPROBANTE`. |
| **Totales y Pago** | `subtotal_cents`, `global_discount_pct`, `payment_surcharge_cents`, `total_cents`, `payment_methods[]` (`id`, `label`, `surcharge_bps`), `tendered_cents`, `change_cents` | `$ 29.600,00`, `0`, `$ 0,00`, `$ 29.600,00`, `+12,50 %`, `30000`, `$ 400,00` | Cálculos del resumen, opciones de pago y vuelto en tiempo real. |

### 5.2. Reglas Estrictas de Formateo (`es-AR` + `tabular-nums`)

- **Moneda:** Prefijo `$ ` (signo peso + espacio simple), separador de miles con punto (`.`), separador decimal con coma (`,`), exactamente 2 decimales. Ejemplo: `$ 29.600,00`, `$ 400,00`, `$ 0,00`.
- **Porcentajes de recargo:** Signo `+` explícito, coma decimal, 2 decimales, espacio y `%` cuando el recargo es mayor a `0`. Ejemplo: `+12,50 %`. Cuando es `0`, texto literal `Sin recargo`.
- **Contadores de ítems:** Pluralización correcta en español: `0 ítems`, `1 ítem`, `3 ítems`.
- **Stock en cards de búsqueda:** Formato literal `Stock {N} u.` precedido por `{EAN} · `. Ejemplo: `7790123456011 · Stock 42 u.`.
- **Identificadores numéricos:** Prefijo `#` sin separador de miles (`Turno #42 abierto`, `Ticket #1085`).
- **Chips de billetes rápidos:** `Exacto`, `$ 30k`, `$ 40k`, `$ 50k` (si el total supera `$ 50.000`, `Exacto` siempre iguala al `Total a cobrar` actual).

### 5.3. Degradación Limpia en Estados Vacíos, Cero o Desconectados

1. **Carrito vacío (`cart.items.length === 0`):**
   - Badge muestra `0 ítems`.
   - La tabla mantiene su estructura sin card envolvente externa y renderiza una fila única `<td colspan="5">` con texto `#8B99B0` (`13px`, `padding: 20px 14px`): `Sin ítems escaneados todavía.`
   - `Subtotal bruto`, `Recargo medio de pago`, `Total a cobrar` y `Vuelto estimado` muestran `$ 0,00`.
   - `Confirmar Cobro (F4)` y `Enviar a Cola POS (F6)` se muestran en estado `disabled` (`opacity: 0.45`) preservando sus colores semánticos `#B4C6FC` y `#A3D5FA`.
2. **Buscador sin coincidencias o catálogo vacío:**
   - Si no hay búsqueda activa, la grilla `2×2` muestra hasta 4 productos frecuentes/destacados.
   - Si una consulta FTS5 devuelve `0` resultados, la grilla se reemplaza por un único banner compacto (`padding: 12px; font-size: 12.5px; color: #8B99B0; background: #0D1422; border: 1px dashed #27344D; border-radius: 7px;`): `Sin productos coincidentes para esa búsqueda.`
3. **Turno cerrado (`shift.is_open === false`):**
   - La píldora de la topbar cambia a fondo `#FEE2E2` con texto `#991B1B` (`Sin turno abierto`) y los CTAs de cobro se bloquean hasta abrir turno con `Turno / Arqueo (F8)`.
4. **SSE desconectado:**
   - El indicador de telemetría degrada a `HID ≤ 65 ms · SSE Reconectando` en tono ámbar `#FBBF24` sin romper el ancho de la topbar.
5. **Pago insuficiente (`tendered_cents < total_cents` en Efectivo):**
   - `Vuelto estimado` muestra `$ 0,00` (nunca montos negativos) o etiqueta `Faltan $ X,XX` en `#F87171`.

---

## 6. Plan de Ejecución Secuencial

Ordenado de menor a mayor riesgo de regresión funcional:

### Fase 1: Tokens CSS y Consolidación del Layout Shell (Riesgo Bajo)
1. Actualizar las variables `:root` en la hoja de estilos base con los tokens exactos de la Sección 2 (`--bg-canvas`, `--bg-shell`, `--bg-surface`, `--status-success-*`, `--accent-primary`, etc.) y garantizar `font-variant-numeric: tabular-nums` en utilidades numéricas/monospace.
2. Unificar la altura de `.sidebar-brand-header` y `.topbar` exactamente a `48px` para eliminar el desfase de `12px` en la línea divisoria horizontal.
3. Ajustar el contenedor principal `<main>` a `padding: 20px 24px 24px 24px` con `.pos-container { max-width: 1232px; margin: 0; }` y alinear el eje izquierdo (`24px`) con la topbar.

### Fase 2: Refactorización del Sidebar y la Topbar (Riesgo Bajo-Medio)
1. Actualizar el header del sidebar (`LAN v1.4` + badge `CAJA`, remover `admin`/`ADMIN`/`⇄`), compactar los 5 ítems de `OPERACIÓN CAJA` (`34px` alto, `gap: 4px`, ícono storefront en `Mostrador POS`, `<kbd>` bordeados), ocultar/eliminar la sección `ADMINISTRACIÓN` en el perfil de Caja y actualizar el formato del footer (`L. Gómez` / `Terminal Caja 01`).
2. Reconstruir la topbar izquierda con la píldora de alto contraste `✓ Turno #{N} abierto` (`#DCFCE7` / `#065F46`) + telemetría `HID ≤ 65 ms · SSE Activo`, removiendo `ADMIN / POS`.
3. Reconstruir la topbar derecha moviendo `Turno / Arqueo (F8)` y `📄 Documento interno` junto a `☾ Plano Nocturno`, y eliminando `Estado /health` y `Atajos ?`.

### Fase 3: Simplificación de Page Header y Grid de 2 Columnas (Riesgo Medio)
1. Eliminar la fila secundaria del encabezado de página dejando únicamente `Mostrador POS` (`22px` bold) a la izquierda y los 4 atajos `F2/F4/F6/F9` a la derecha.
2. Definir `.pos-workspace-grid` con `grid-template-columns: minmax(0, 1.416fr) minmax(440px, 500px); gap: 24px; align-items: start;`.

### Fase 4: Columna Izquierda — Buscador FTS5 con Grilla Rápida y Carrito sin Doble Card (Riesgo Medio-Alto)
1. Integrar la grilla `2×2` de tarjetas de productos rápidos dentro de la card `Buscador FTS5 y lector HID` conectada al mismo handler de agregado al carrito (`+1` unidad + retorno de foco al input).
2. Desenvolver `Carrito en vivo` quitando su card exterior redundante: dejar la cabecera (`Carrito en vivo`, pill `{N} ítems`, botón rojo `Limpiar (F9)`) directamente sobre el canvas y la tabla como superficie única.
3. Actualizar las 5 columnas de la tabla (`PRODUCTO` en 2 líneas con EAN, `CANT.` con stepper `- N +`, `UNITARIO` y `SUBTOTAL` alineados a la derecha, y columna 5 con botón `×`).

### Fase 5: Columna Derecha — Panel de Cobro Compacto y Jerarquía CTA (Riesgo Alto)
1. Cambiar `Turno #1` por `Ticket #{N}` en la cabecera del panel y añadir el bloque `CLIENTE / COMPROBANTE` con su `<select>` estilizado.
2. Renombrar `Recargo / costo medio` a `Recargo medio de pago`, aplicar estilo de sub-card `#131C2E` y asegurar tipografía `23px` monospace en `Total a cobrar`.
3. Refactorizar los medios de pago al grupo compacto de 3 filas compartidas (`Efectivo`, `Débito / Transferencia`, `Crédito 3 cuotas` con `+12,50 %` en `#FBBF24`), removiendo las 7 tarjetas sueltas y el link `+ Combinar otro medio de pago` del bloque principal.
4. Estilizar los botones `Confirmar Cobro (F4)` (`44px`, `#B4C6FC`) y `Enviar a Cola POS (F6)` (`38px`, `#A3D5FA`), preservando los atajos de teclado `F2`, `F4`, `F6`, `F8`, `F9` y la lógica de cálculo de vuelto/recargo.

---

## 7. Checklist de Verificación Visual (Criterios de Aceptación)

Verificable mediante captura de pantalla a `1920×1080`:

- [ ] **Alineación Shell 48px:** La línea horizontal inferior del header del sidebar (`Mini-ERP`) coincide exactamente al píxel (`y = 48px`) con el borde inferior de la topbar.
- [ ] **Eje izquierdo unificado:** La píldora `Turno #... abierto`, el título `Mostrador POS`, el borde izquierdo de `Buscador FTS5 y lector HID` y el borde izquierdo de `Carrito en vivo` están alineados verticalmente en `x = 264px` (`24px` desde el sidebar).
- [ ] **Sidebar limpio de Caja:** El header muestra `Mini-ERP`, `LAN v1.4` y badge `CAJA` (sin `ADMIN` ni `⇄`); los 5 ítems tienen `34px` de alto con `<kbd>` bordeados (`Alt+1`..`Alt+5`), `Mostrador POS` activo usa ícono storefront, NO existe la sección `ADMINISTRACIÓN`, y el footer muestra nombre de operador, terminal y botón logout cuadrado `32×32px`.
- [ ] **Topbar de alto contraste:** A la izquierda aparecen únicamente la píldora verde claro `✓ Turno #... abierto` (`#DCFCE7` / `#065F46`) y `HID ≤ 65 ms · SSE Activo`; a la derecha aparecen exactamente 3 botones: `☾ Plano Nocturno`, `Turno / Arqueo (F8)` y `📄 Documento interno` (sin `ADMIN / POS`, `Estado /health` ni `Atajos ?`).
- [ ] **Page Header en 1 línea:** Existe una sola fila con `Mostrador POS` a la izquierda y `F2 Buscar`, `F4 Cobrar`, `F6 Cola POS`, `F9 Limpiar` alineados al borde derecho del panel de cobro; sin fila duplicada de operador ni botón `Movimiento de Caja`.
- [ ] **Buscador FTS5 con grilla 2×2:** Debajo del input de búsqueda con ícono barcode y `<kbd>F2</kbd>`, se renderizan 4 cards de productos en 2 columnas × 2 filas con nombre (`#F1F5F9`), `EAN · Stock N u.` (`#8B99B0` mono) y precio a la derecha en `#93B4F5` mono `tabular-nums`.
- [ ] **Carrito sin doble card:** `Carrito en vivo` + pill `{N} ítems` + `Limpiar (F9)` (`#F87171`) se ubican directamente sobre el fondo `#0B0F19` sin tarjeta envolvente exterior.
- [ ] **Tabla de 5 columnas alineadas:** `PRODUCTO` (izquierda, 2 líneas nombre + EAN), `CANT.` (centrado, stepper `- N +` de `26px` de alto), `UNITARIO` (derecha, mono `tabular-nums`), `SUBTOTAL` (derecha, mono bold `tabular-nums`) y columna 5 con botón `×` centrado.
- [ ] **Panel de cobro completo y compacto:** Muestra `Ticket #...` arriba a la derecha, selector `CLIENTE / COMPROBANTE` (`Consumidor Final · Comprobante interno`), sub-card financiera con `Recargo medio de pago` y `Total a cobrar` en `23px` mono bold.
- [ ] **Medios de pago agrupados (3 filas):** Contenedor unificado con `Efectivo` (`Sin recargo`, seleccionado con borde `#5A7EC8`), `Débito / Transferencia` (`Sin recargo`) y `Crédito 3 cuotas` (`+12,50 %` en ámbar `#FBBF24`), sin scroll ni desborde vertical.
- [ ] **Pago, vuelto y jerarquía CTA:** `Paga con ($)` tiene los 4 chips (`Exacto`, `$ 30k`, `$ 40k`, `$ 50k`) en la misma línea de su label; `Confirmar Cobro (F4)` mide `44px` en `#B4C6FC` y `Enviar a Cola POS (F6)` mide `38px` en `#A3D5FA`, ambos con texto oscuro `#0B101B` bold.
- [ ] **Zero-scroll en 1920×1080:** Todo el panel derecho finaliza por encima de `y = 800px`, dejando al menos `280px` de margen inferior libre sin scrollbar vertical.
