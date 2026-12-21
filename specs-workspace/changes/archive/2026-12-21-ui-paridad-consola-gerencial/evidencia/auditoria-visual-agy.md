# Especificación Forense de Refactorización UI 1:1 — `consola_gerencial_admin` (1920×1080)

> **Alcance visual analizado:** Comparación directa píxel a píxel entre `actual-1920x1080.png` (estado base a refactorizar) y `referencia-1920x1080.png` (objetivo 1:1) en viewport de escritorio `1920×1080 px` en modo oscuro (*Plano Nocturno*).

---

## 1. Diagnóstico Forense de Brechas (Gap Analysis)

1. **Quiebre de alineación horizontal entre cabecera del Sidebar y Topbar (`~74 px` vs `~50 px`):** En Actual, el botón de colapsar (`⇄`) dentro de la cabecera del sidebar comprime horizontalmente la marca `Mini-ERP`, forzando un salto de línea (`Mini-` / `ERP`) más `LAN` en tercera línea. Esto agranda la cabecera del sidebar a `~74 px`, desalineando su borde inferior respecto a la línea divisoria del topbar (`~50 px`). En Referencia, al eliminar `⇄`, `Mini-ERP` permanece en una sola línea con `LAN v1.4` debajo y ambas barras cierran exactamente en un eje horizontal continuo a `56 px`.
2. **Desalineación del eje vertical izquierdo y derecho en el área de contenido principal:** En Actual, `Consola Gerencial` comienza a `~288 px` desde el borde izquierdo del viewport (`~64 px` de margen respecto al sidebar), mientras que la fila `Indicadores — Hoy`, las 6 tarjetas KPI y los paneles inferiores arrancan en `~302 px` (`+14 px` de indentación extra por un contenedor anidado redundante). En el extremo derecho, el selector `Hoy | Últimos 7 días | Mes actual` termina en `~1568 px` mientras las tarjetas terminan en `~1554 px`. En Referencia, todos los bloques (título, subcabecera KPI, tarjetas y tabla inferior) comparten un **único eje izquierdo estricto** (`x ≈ 248 px`, `24 px` de padding desde el sidebar) y un **único eje derecho estricto** (`x ≈ 1480 px`, ancho útil `1232 px`).
3. **Contenedor envolvente redundante en «Conciliación por medio de pago»:** En Actual, el título `Conciliación por medio de pago`, su subtítulo, el botón `Exportar CSV` y la tabla están encerrados dentro de una misma tarjeta con borde y padding interno (`~18 px`), recortando las líneas divisorias de las filas y sobrecargando la jerarquía visual. En Referencia, el título, subtítulo y botón `Exportar CSV` viven **directamente sobre el lienzo base** (`#0B111D`) y la tarjeta con borde envuelve **exclusivamente** el bloque de la tabla (`<thead>` + `<tbody>`) con divisores de borde a borde.
4. **Inconsistencia severa del sistema de badges (bajo contraste y bordes neón mezclados):** Actual mezcla dos lenguajes visuales incompatibles: badges oscuros translúcidos con borde brillante (`Acreditado`, `En caja`, `Liquidado`, `Verificado`, `0 activas`, `/health 200 OK · WAL`, `Conciliar`, `Por conciliar`) junto a badges sólidos de alto contraste (`0,0 %`, `Venc. 48h`). Referencia unifica el 100 % del sistema en **badges sólidos de alto contraste sin borde exterior neón** (menta claro `#CCF2DA` con texto `#065F46`, crema ámbar `#FDECC8` con texto `#854D0E`, celeste `#60A5FA` con texto `#0B1220`, carmesí `#B91C1C` con texto `#FFFFFF` y pizarra neutro `#1E293B` con texto `#CBD5E1`).
5. **Sobrecarga visual y redundancia en el Topbar:** Actual coloca dos pills verdes con borde compitiendo a la izquierda (`✓ /health 200 OK · WAL` y `● Turno #1 Abierto`) y tres botones en el extremo derecho (`Estado /health` —redundante con el pill izquierdo—, `Atajos ?`, y `Plano Nocturno [T]`), omitiendo fecha y hora. Referencia deja un único pill de estado sólido (`✓ /health 200 OK · WAL`), degrada el turno a texto monoespaciado limpio (`Turno #42 abierto · Caja 01`), elimina `Estado /health`, `Atajos ?` y el keycap `T`, e incorpora el reloj operativo (`20/12/2026 · 11:22`).
6. **Inflación de navegación en el Sidebar (`14` vs `10` ítems en `ADMINISTRACIÓN`) y ausencia de indicador de alertas:** Actual lista 4 ítems adicionales en la navegación primaria (`Categorías`, `CSV`, `Papelera POS`, `API Tokens`), usa un ícono de campana sin contador en `Alertas`, usa un ícono de tendencia en `Remarcador`, carrito en `Mostrador POS`, y un badge `ADMIN` oscuro de bajo contraste. Referencia reduce `ADMINISTRACIÓN` a 10 ítems esenciales, eleva `ADMIN` a badge celeste sólido, cambia el ícono de `Alertas` a triángulo de advertencia con badge rojo contador (`4`) alineado a la derecha, y actualiza los íconos de `Remarcador` (etiqueta), `Sistema` (deslizadores) y `Mostrador POS` (fachada de tienda).
7. **Pérdida de codificación semántica en los montos KPI críticos:** En Actual, las 6 cifras monetarias se pintan en blanco uniforme (`#F8FAFC`). En Referencia, las cifras con acción pendiente o riesgo vencido adoptan color semántico de alta legibilidad: **ámbar cálido (`#F5D08A`)** en `Transferencias (3)` (`$ 64.900,00`) y **coral/rojo claro (`#F8A5A5`)** en `Deuda a proveedores` (`$ 312.450,00`).
8. **Subcabecera KPI apagada y sin énfasis técnico:** El indicador `Aritmética exacta · i64 Centavos` aparece en gris apagado (`#94A3B8`) en Actual; en Referencia utiliza acento azul técnico (`#6FA3E0`) para reforzar la garantía de precisión financiera.
9. **Baja densidad y estructura ausente en «Alertas accionables»:** Actual muestra únicamente un texto plano (`Sin alertas activas en este momento.`) sin estructura de filas accionables ni severidad cromática. Referencia presenta una lista de filas separadas por líneas horizontales con título del ítem, sublínea monoespaciada coloreada por severidad (`crítico` en coral `#F28B8B`, mínimo en ámbar `#F5D08A`, vencimiento en gris `#94A3B8`) y un botón de acción directa coloreado a la derecha (`Reponer`, `Ordenar`, `Pagar`).
10. **Falta de trazabilidad técnica y formato de fecha no localizado en «Respaldo 3-2-1 (GFS)»:** Actual formatea la fecha en ISO (`2026-12-21 02:42 UTC`) y muestra un mensaje genérico (`Último backup 3-2-1 validado correctamente`). Referencia usa formato `es-AR` (`20/12/2026 03:00 UTC`) y expone el detalle verificable de integridad (`integrity_check OK · foreign_key_check OK · Copia USB externa sincronizada.`).
11. **Densidad comprimida en la tabla de conciliación:** En Actual, las filas de la tabla miden `~34 px` de alto y los encabezados se apiñan con el borde del contenedor. En Referencia, cada fila tiene `~46 px` de altura confortable, con padding lateral limpio (`16 px`) y alineación clara entre `OPS.` (derecha), `ESTADO` (izquierda con separación de `24 px`) y `MONTO ($)` (derecha).
12. **Identidad de sesión en el pie del sidebar y versión en la marca:** Actual muestra el username crudo `admin` en el footer y omite la versión del sistema junto a `LAN`. Referencia muestra el nombre legible del operador (`M. Benítez`) y el identificador de versión (`LAN v1.4`).

---

## 2. Sistema de Diseño y Tokens CSS (`:root`)

```css
:root {
  /* === Superficies y Fondos (Plano Nocturno) === */
  --bg-canvas: #0B111D;            /* Lienzo principal del workspace */
  --bg-shell: #0F1726;             /* Sidebar y Topbar */
  --bg-surface: #111927;           /* Tarjetas KPI, Tabla, Alertas, Respaldo */
  --bg-surface-hover: #162133;     /* Hover de filas e ítems interactivos */
  --bg-control: #141E2E;           /* Botones secundarios (Exportar CSV, Ver todas, Plano Nocturno, Logout) */
  --bg-control-active: #1B283C;    /* Pestaña activa del segmented control y nav activa */
  --bg-segmented-track: #0E1625;   /* Carril exterior del selector de período */

  /* === Bordes y Divisores === */
  --border-shell: #1D293B;         /* Separador vertical sidebar y horizontal topbar */
  --border-card: #1F2D42;          /* Borde exterior de tarjetas y contenedor de tabla */
  --border-divider: #192436;       /* Divisores horizontales de filas en tabla y alertas */
  --border-control: #2A3A52;       /* Borde de botones secundarios y nav activa */
  --border-control-active: #334663;/* Borde del segmento activo ("Hoy") */

  /* === Tipografía === */
  --font-sans: 'Inter', system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif;
  --font-mono: 'JetBrains Mono', 'IBM Plex Mono', ui-monospace, SFMono-Regular, Menlo, monospace;

  /* === Colores de Texto === */
  --text-primary: #F8FAFC;         /* Títulos principales, montos KPI neutros */
  --text-strong: #E2E8F0;          /* Etiquetas de fila, nombres de alerta, botones */
  --text-secondary: #CBD5E1;       /* Títulos de KPI, metadata de backup, estado de turno */
  --text-muted: #8B9BB2;           /* Subtítulos, descripciones de KPI, reloj, atajo */
  --text-subtle: #64748B;          /* Etiquetas de sección sidebar (ADMINISTRACIÓN, OPERACIÓN), LAN v1.4 */
  --text-accent-info: #6FA3E0;     /* "Aritmética exacta · i64 Centavos" */

  /* === Colores Semánticos de Texto (Valores y Alertas) === */
  --text-kpi-warning: #F5D08A;     /* Monto KPI Transferencias pendientes y detalle stock mínimo */
  --text-kpi-danger: #F8A5A5;      /* Monto KPI Deuda a proveedores */
  --text-alert-danger: #F28B8B;    /* Detalle "Stock: -2 u. (crítico)" */

  /* === Badges y Acciones Sólidas de Alto Contraste === */
  /* Éxito / Verificado (Menta claro sólido) */
  --badge-success-bg: #CCF2DA;
  --badge-success-fg: #065F46;

  /* Advertencia / Por conciliar (Crema ámbar sólido) */
  --badge-warning-bg: #FDECC8;
  --badge-warning-fg: #854D0E;

  /* Peligro / Crítico (Carmesí sólido) */
  --badge-danger-bg: #B91C1C;
  --badge-danger-fg: #FFFFFF;

  /* Info / Rol / Porcentaje / Acción primaria suave (Celeste sólido) */
  --badge-info-bg: #60A5FA;
  --badge-info-bg-alt: #74B0F8;    /* Botón "Pagar" ligeramente más claro */
  --badge-info-fg: #0B1220;

  /* Neutro (Pizarra oscuro sólido) */
  --badge-neutral-bg: #1E293B;
  --badge-neutral-fg: #CBD5E1;

  /* Avatar de marca "ME" */
  --brand-mark-bg: #8EB2DA;
  --brand-mark-fg: #0B1220;

  /* === Radios de Borde === */
  --radius-badge: 4px;             /* Badges, pills, botones de acción de alerta, kbd */
  --radius-control: 6px;           /* Botones secundarios, ítem activo sidebar, avatar ME, segmented control */
  --radius-card: 8px;              /* Tarjetas KPI, tabla, Alertas accionables, Respaldo 3-2-1 */

  /* === Dimensiones del Layout Shell === */
  --sidebar-width: 224px;
  --topbar-height: 56px;
  --content-max-width: 1280px;     /* Ancho externo (1232 px útiles con 24 px padding lateral) */
  --content-pad-x: 24px;
  --content-pad-top: 22px;
  --content-pad-bottom: 32px;
  --grid-gap-kpi: 14px;
  --grid-gap-lower: 20px;
}
```

---

## 3. Arquitectura del Layout Shell y Geometría

### 3.1 Estructura del Shell (`1920×1080 px`)

```css
.app-shell {
  display: grid;
  grid-template-columns: 224px minmax(0, 1fr);
  min-height: 100vh;
  background-color: var(--bg-canvas);
}

.app-sidebar {
  display: flex;
  flex-direction: column;
  width: 224px;
  height: 100vh;
  position: sticky;
  top: 0;
  background-color: var(--bg-shell);
  border-right: 1px solid var(--border-shell);
}

.app-main-column {
  display: flex;
  flex-direction: column;
  min-width: 0;
  background-color: var(--bg-canvas);
}

.app-topbar {
  height: 56px;
  padding: 0 24px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  background-color: var(--bg-shell);
  border-bottom: 1px solid var(--border-shell);
}
```

### 3.2 Contenedor del Workspace y Alineación Única

- **Regla de eje único:** Todo el contenido debajo del topbar vive dentro de **un único contenedor** `.dashboard-container` alineado a la izquierda del área principal (sin `margin: 0 auto` desfasado ni sub-wrappers con padding horizontal adicional):
  ```css
  .dashboard-container {
    width: 100%;
    max-width: 1280px;       /* 1232 px de contenido interno útiles en 1920 px */
    padding: 22px 24px 32px 24px;
    margin: 0;               /* Flush a la izquierda del main column, a 24 px del sidebar */
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  ```
- **Eliminaciones estructurales obligatorias respecto a Actual:**
  1. **Eliminar** cualquier wrapper anidado con `padding-left` / `padding-right` alrededor de la grilla de KPIs o de la grilla inferior (causante del corrimiento de `+14 px` en Actual).
  2. **Eliminar** el contenedor tipo tarjeta (`.card` con borde, fondo y padding `18 px`) que en Actual envolvía el encabezado `Conciliación por medio de pago` junto con la tabla. El encabezado y la tabla deben ser hermanos directos dentro de la columna izquierda (`.lower-left-col`).
  3. **Eliminar** el botón colapsador `⇄` de la cabecera del sidebar.

### 3.3 Relaciones Espaciales y Grillas Internas

| Región | Layout CSS | Anchos / Proporciones (`1232 px` útiles) | Separación (`gap` / `margin`) |
|---|---|---|---|
| **Cabecera de página** | `display: flex; justify-content: space-between; align-items: flex-start` | Izquierda flexible (`~820 px`), derecha contenido intrínseco (`~274 px`) | `margin-bottom: 2px` (más `20 px` del flujo principal) |
| **Bloque KPI completo** | `display: flex; flex-direction: column; gap: 10px` | `100%` (`1232 px`) | `10 px` entre barra `Indicadores — Hoy` y grilla de tarjetas |
| **Grilla 6 KPIs (3×2)** | `display: grid; grid-template-columns: repeat(3, minmax(0, 1fr))` | 3 columnas iguales de `~401 px` c/u | `gap: 14px` (horizontal y vertical) |
| **Grilla Inferior (2 cols)** | `display: grid; grid-template-columns: minmax(0, 7fr) minmax(0, 5fr); align-items: start` | Columna izquierda `~707 px` (`58.3 %`), derecha `~505 px` (`41.7 %`) | `column-gap: 20px`; `margin-top: 4px` |
| **Columna derecha inferior** | `display: flex; flex-direction: column; gap: 16px` | `100%` (`~505 px`) | `16 px` entre `Alertas accionables` y `Respaldo 3-2-1 (GFS)` |

---

## 4. Especificación Forense Componente por Componente

### 4.1 Sidebar (Navegación Lateral)

#### A. Cabecera de Marca (`.sidebar-brand`)
- **Qué cambia vs Actual:** Se elimina el botón `⇄`; `Mini-ERP` deja de cortarse en dos líneas; `LAN` pasa a `LAN v1.4`; el badge `ADMIN` pasa de azul oscuro translúcido a celeste sólido de alto contraste; la altura fija a `56 px` nivela su borde inferior con el del Topbar.
- **Layout:** `height: 56px; padding: 0 14px; display: flex; align-items: center; justify-content: space-between; border-bottom: 1px solid #1D293B;`
- **Grupo izquierdo:** `display: flex; align-items: center; gap: 10px`:
  - Isotipo `ME`: `width: 32px; height: 32px; border-radius: 6px; background: #8EB2DA; color: #0B1220; font-size: 13px; font-weight: 700; display: grid; place-items: center; flex-shrink: 0;`
  - Bloque texto (`display: flex; flex-direction: column; line-height: 1.15`):
    - Línea 1: `Mini-ERP` (`font-size: 14px; font-weight: 700; color: #F8FAFC; white-space: nowrap;`)
    - Línea 2: `LAN v1.4` (`font-size: 10.5px; font-weight: 500; font-family: var(--font-mono); color: #7E8FA6;`)
- **Badge derecho:** `ADMIN` (`background: #60A5FA; color: #0B1220; font-family: var(--font-mono); font-size: 10px; font-weight: 700; letter-spacing: 0.04em; padding: 2px 7px; border-radius: 4px; text-transform: uppercase;`).

#### B. Menú de Navegación (`.sidebar-nav`)
- **Qué cambia vs Actual:** Se depuran 4 rutas secundarias (`Categorías`, `CSV`, `Papelera POS`, `API Tokens`) reduciendo el grupo `ADMINISTRACIÓN` de 14 a 10 ítems; se agrega badge contador rojo `4` en `Alertas`; se añade borde nítido al ítem activo (`Panel Gerencial`); se actualizan íconos de `Alertas`, `Remarcador`, `Sistema` y `Mostrador POS`.
- **Contenedor:** `flex: 1; overflow-y: auto; padding: 16px 10px;`
- **Encabezados de grupo (`ADMINISTRACIÓN` y `OPERACIÓN`):** `font-size: 10.5px; font-weight: 600; letter-spacing: 0.07em; text-transform: uppercase; color: #64748B; padding: 0 8px 8px 8px;`. Separador entre grupos: `height: 1px; background: #1D293B; margin: 14px 4px 14px 4px;`.
- **Ítem estándar:** `height: 32px; padding: 0 10px; border-radius: 6px; display: flex; align-items: center; gap: 10px; font-size: 12.5px; font-weight: 500; color: #CBD5E1; border: 1px solid transparent;`
- **Ítem activo (`Panel Gerencial`):** `background: #172234; border: 1px solid #2A3A52; color: #F8FAFC; font-weight: 600;`
- **Íconos:** Stroke `1.6px`, `15×15 px`, color `#94A3B8` (`#E2E8F0` en estado activo).

| Grupo | Orden | Texto Literal Referencia | Estado en Actual | Cambios Específicos |
|---|---|---|---|---|
| `ADMINISTRACIÓN` | 1 | `Panel Gerencial` | Presente (activo) | Añadir `border: 1px solid #2A3A52`, fondo `#172234`, ícono grilla/layout. |
| `ADMINISTRACIÓN` | 2 | `Alertas` | Presente (sin badge) | Cambiar ícono campana a triángulo advertencia (`⚠`); agregar badge a la derecha (`margin-left: auto`): `4` en `#B91C1C`, texto `#FFFFFF`, `10.5px`, `700`, `padding: 1px 6px`, `border-radius: 4px`. |
| `ADMINISTRACIÓN` | 3 | `Inventario y Stock` | Presente | Mantener ícono caja/cubo. |
| `ADMINISTRACIÓN` | 4 | `Compras` | Presente | Ícono documento/factura. |
| `ADMINISTRACIÓN` | 5 | `Proveedores` | Presente | Mantener ícono camión. |
| `ADMINISTRACIÓN` | 6 | `Remarcador` | Presente | Cambiar ícono línea de tendencia por ícono etiqueta de precio. |
| `ADMINISTRACIÓN` | 7 | `Códigos & SKU` | Presente | Mantener ícono código de barras. |
| `ADMINISTRACIÓN` | — | *(Removido)* | `Categorías` | Eliminar de la navegación principal del sidebar. |
| `ADMINISTRACIÓN` | — | *(Removido)* | `CSV` | Eliminar de la navegación principal del sidebar. |
| `ADMINISTRACIÓN` | 8 | `Medios de Pago` | Presente | Mantener ícono tarjeta. |
| `ADMINISTRACIÓN` | — | *(Removido)* | `Papelera POS` | Eliminar de la navegación principal del sidebar. |
| `ADMINISTRACIÓN` | 9 | `Backups 3-2-1` | Presente | Mantener ícono cilindro/base de datos. |
| `ADMINISTRACIÓN` | — | *(Removido)* | `API Tokens` | Eliminar de la navegación principal del sidebar. |
| `ADMINISTRACIÓN` | 10 | `Sistema` | Presente | Cambiar ícono engranaje por ícono controles deslizantes (`sliders`). |
| `OPERACIÓN` | 1 | `Caja & Turnos` | Presente | Ícono caja registradora / billete. |
| `OPERACIÓN` | 2 | `Mostrador POS` | Presente | Cambiar ícono carrito por ícono mostrador/tienda (`storefront`). |

#### C. Pie del Sidebar (`.sidebar-footer`)
- **Qué cambia vs Actual:** Se reemplaza el username literal `admin` por el nombre legible del usuario (`M. Benítez`); se estiliza el botón de cierre de sesión con superficie `#141E2E`.
- **Layout:** `padding: 12px 14px; border-top: 1px solid #1D293B; display: flex; align-items: center; justify-content: space-between;`
- **Texto izquierdo:** Línea 1 `M. Benítez` (`12.5px`, `600`, `#F8FAFC`); Línea 2 `Sesión local` (`11px`, `400`, `#7E8FA6`).
- **Botón derecho (Logout):** `width: 30px; height: 30px; border-radius: 6px; background: #141E2E; border: 1px solid #2A3A52; color: #CBD5E1; display: grid; place-items: center;` con ícono puerta de salida (`14×14 px`).

---

### 4.2 Topbar (Barra Superior)

- **Qué cambia vs Actual:**
  - Pill de salud pasa a **menta claro sólido de alto contraste** (`#CCF2DA` / `#065F46`) sin borde verde neón.
  - Pill `● Turno #1 Abierto` deja de ser un badge verde y se convierte en **texto monoespaciado plano** con identificador de caja (`Turno #42 abierto · Caja 01`).
  - Se eliminan los botones `Estado /health` y `Atajos ?`.
  - Se elimina el keycap `T` dentro de `Plano Nocturno`.
  - Se añade el reloj fecha/hora `20/12/2026 · 11:22` a la derecha del botón de tema.
- **Layout:** `height: 56px; padding: 0 24px; display: flex; align-items: center; justify-content: space-between; background: #0F1726; border-bottom: 1px solid #1D293B;`

| Posición | Elemento Referencia | Estilo Exacto |
|---|---|---|
| Izquierda 1 | Pill `✓ /health 200 OK · WAL` | `display: inline-flex; align-items: center; gap: 6px; background: #CCF2DA; color: #065F46; font-family: var(--font-mono); font-size: 11px; font-weight: 700; padding: 4px 10px; border-radius: 4px;` (ícono check-circle `13×13 px` en `#065F46`) |
| Izquierda 2 | Texto `Turno #42 abierto · Caja 01` | `margin-left: 14px; font-family: var(--font-mono); font-size: 12px; font-weight: 500; color: #CBD5E1;` (sin fondo ni borde) |
| Derecha 1 | Botón `🌙 Plano Nocturno` | `display: inline-flex; align-items: center; gap: 6px; background: #141E2E; border: 1px solid #2A3A52; border-radius: 6px; padding: 5px 12px; font-size: 12px; font-weight: 500; color: #E2E8F0;` |
| Derecha 2 | Reloj `20/12/2026 · 11:22` | `margin-left: 14px; font-family: var(--font-mono); font-size: 12px; font-weight: 500; color: #94A3B8; font-variant-numeric: tabular-nums;` |

---

### 4.3 Cabecera de Página y Control Segmentado de Período

- **Qué cambia vs Actual:** Se elimina el margen izquierdo excedente (`64 px` → `24 px`) y se alinea estrictamente el borde derecho del selector de período con la columna 3 de los KPIs (`x ≈ 1480 px`). Se añade borde nítido al segmento activo `Hoy`.
- **Layout:** `display: flex; align-items: flex-start; justify-content: space-between; gap: 16px;`
- **Bloque izquierdo:**
  - `<h1>`: `Consola Gerencial` (`font-size: 22px; font-weight: 700; line-height: 1.2; letter-spacing: -0.015em; color: #F8FAFC; margin: 0;`)
  - `<p>`: `Indicadores consolidados de ventas devengadas, dinero real percibido, cobranzas y saldos con proveedores.` (`font-size: 12.5px; font-weight: 400; color: #8B9BB2; margin-top: 4px;`)
- **Control segmentado derecho (`.period-switcher`):**
  - Contenedor: `display: inline-flex; align-items: center; gap: 2px; padding: 3px; background: #0E1625; border: 1px solid #223044; border-radius: 6px;`
  - Opciones literales: `Hoy`, `Últimos 7 días`, `Mes actual`.
  - Botón inactivo: `padding: 5px 12px; font-size: 12px; font-weight: 500; color: #94A3B8; background: transparent; border: 1px solid transparent; border-radius: 4px;`
  - Botón activo (`Hoy`): `background: #1B283C; border: 1px solid #334663; color: #F8FAFC; font-weight: 600;`
  - **Comportamiento esperado:** Al alternar período, actualiza el título de subcabecera (`Indicadores — Hoy` / `Indicadores — Últimos 7 días` / `Indicadores — Mes actual`), recalcula los 6 KPIs y refresca la tabla de conciliación por medio de pago.

---

### 4.4 Subcabecera KPI y Grilla de 6 Tarjetas KPI

#### A. Barra Subcabecera
- **Layout:** `display: flex; align-items: center; justify-content: space-between; margin-bottom: 10px;`
- **Izquierda:** `Indicadores — Hoy` (`font-size: 13px; font-weight: 600; color: #F1F5F9;`)
- **Derecha:** `Aritmética exacta · i64 Centavos` (`font-family: var(--font-mono); font-size: 11px; font-weight: 500; color: #6FA3E0;`) — cambio clave desde gris `#94A3B8` en Actual a azul `#6FA3E0`.

#### B. Estructura Interna de cada Tarjeta KPI (`.kpi-card`)
- **Contenedor:** `background: #111927; border: 1px solid #1F2D42; border-radius: 8px; padding: 16px 18px; display: flex; flex-direction: column; justify-content: space-between; min-height: 114px;`
- **Fila superior (`.kpi-card-head`):** `display: flex; align-items: center; justify-content: space-between; gap: 8px;`
  - Título: `font-size: 12px; font-weight: 500; color: #CBD5E1;`
  - Badge: `font-size: 11px; font-weight: 700; padding: 2px 8px; border-radius: 4px; line-height: 1.35; white-space: nowrap;` (sin `border` neón; los numéricos usan `font-family: var(--font-mono); font-variant-numeric: tabular-nums;`).
- **Valor principal (`.kpi-card-value`):** `margin: 10px 0 8px 0; font-family: var(--font-mono); font-size: 24px; font-weight: 700; line-height: 1.15; letter-spacing: -0.02em; font-variant-numeric: tabular-nums;`
- **Pie descriptivo (`.kpi-card-caption`):** `font-size: 11.5px; font-weight: 400; color: #7E8FA6; line-height: 1.3;`

#### C. Matriz Comparativa de las 6 Tarjetas KPI

| # | Título Literal | Badge Referencia (Texto + Colores) | Cambio Badge vs Actual | Color Valor Monetario Referencia | Ejemplo Referencia | Pie Literal |
|---|---|---|---|---|---|---|
| 1 | `Ventas devengadas` | `Facturado` (`#1E293B` / `#CBD5E1`) | Quitar borde slate visible; fondo sólido `#1E293B` | `#F8FAFC` (blanco) | `$ 918.420,00` | `Total comprobantes emitidos en el período` |
| 2 | `Dinero real percibido` | `Acreditado` (`#CCF2DA` / `#065F46`) | De verde oscuro con borde neón a menta sólido | `#F8FAFC` (blanco) | `$ 842.350,00` | `Efectivo y cobros conciliados en caja` |
| 3 | `Transferencias (3)` | `Conciliar` (`#FDECC8` / `#854D0E`) | De marrón oscuro con borde ámbar a crema sólido | **`#F5D08A` (ámbar)** | `$ 64.900,00` | `Pendientes de verificación bancaria` |
| 4 | `Margen bruto estimado` | `30,9 %` (`#60A5FA` / `#0B1220`, mono) | Afinar tono celeste `#60A5FA` y peso `700` | `#F8FAFC` (blanco) | `$ 284.110,00` | `Estimado sobre costo de reposición` |
| 5 | `Deuda CC a cobrar` | `11 clientes` (`#1E293B` / `#CBD5E1`) | Quitar borde slate visible; fondo sólido `#1E293B` | `#F8FAFC` (blanco) | `$ 193.800,00` | `Saldo exigible en cuentas corrientes` |
| 6 | `Deuda a proveedores` | `Venc. 48h` (`#B91C1C` / `#FFFFFF`) | Afinar rojo a carmesí `#B91C1C` | **`#F8A5A5` (coral)** | `$ 312.450,00` | `Facturas de compra pendientes de pago` |

---

### 4.5 Panel Inferior Izquierdo: «Conciliación por medio de pago»

- **Qué cambia vs Actual:**
  1. Se **elimina** la tarjeta contenedora exterior que encerraba cabecera + tabla.
  2. La cabecera se apoya directamente en el lienzo `#0B111D`, con `margin-bottom: 12px`.
  3. La tabla reside dentro de una tarjeta dedicada (`background: #111927; border: 1px solid #1F2D42; border-radius: 8px; overflow: hidden;`) cuyas líneas horizontales llegan de extremo a extremo.
  4. Aumenta la altura de fila (`~34 px` → `~46 px`) y todos los badges de `ESTADO` migran al sistema sólido de alto contraste.
- **Cabecera sobre lienzo:** `display: flex; align-items: flex-start; justify-content: space-between; margin-bottom: 12px;`
  - Título: `Conciliación por medio de pago` (`15px`, `700`, `#F8FAFC`).
  - Subtítulo: `Desglose de cobros acreditados y pendientes de verificación` (`12px`, `400`, `#8B9BB2`, `margin-top: 2px`).
  - Botón derecho: `⬇ Exportar CSV` (`display: inline-flex; align-items: center; gap: 6px; background: #141E2E; border: 1px solid #2A3A52; border-radius: 6px; padding: 6px 12px; font-size: 12px; font-weight: 500; color: #E2E8F0;`).
- **Especificación de la tabla (`width: 100%; border-collapse: collapse;`):**
  - `<thead> th`: `font-size: 11px; font-weight: 600; letter-spacing: 0.05em; text-transform: uppercase; color: #94A3B8; padding: 12px 16px; border-bottom: 1px solid #1F2D42;`
  - `<tbody> td`: `padding: 13px 16px; font-size: 13px; border-bottom: 1px solid #192436; vertical-align: middle;` (última fila `border-bottom: none`).
  - Anchos y alineaciones de columna:
    - Columna 1 (`MEDIO DE PAGO`): `text-align: left; width: 38%; color: #E2E8F0; font-weight: 400;`
    - Columna 2 (`OPS.`): `text-align: right; width: 10%; font-family: var(--font-mono); font-variant-numeric: tabular-nums; color: #CBD5E1;`
    - Columna 3 (`ESTADO`): `text-align: left; width: 24%; padding-left: 24px;`
    - Columna 4 (`MONTO ($)`): `text-align: right; width: 28%; font-family: var(--font-mono); font-weight: 600; font-variant-numeric: tabular-nums; color: #F1F5F9;`

#### Mapeo de Filas y Estados Observados

| # | Actual (`MEDIO DE PAGO`) | Referencia (`MEDIO DE PAGO`) | `OPS.` | `ESTADO` (Literal) | Estilo Badge Referencia (`bg` / `fg`) | `MONTO ($)` |
|---|---|---|---|---|---|---|
| 1 | `Efectivo` | `Efectivo (Caja 01)` | `26` | `En caja` | `#CCF2DA` / `#065F46` | `$ 492.150,00` |
| 2 | `Débito / Tarjeta` | `Débito / QR` | `12` | `Acreditado` | `#CCF2DA` / `#065F46` | `$ 218.400,00` |
| 3 | `Transferencias verificadas` | `Crédito 3 cuotas` | `4` | `Liquidado` | `#CCF2DA` / `#065F46` | `$ 131.800,00` |
| 4 | `Transferencias bancarias` | `Transferencias bancarias` | `3` | `Por conciliar` | `#FDECC8` / `#854D0E` | `$ 64.900,00` |
| 5 | `Cuenta Corriente` | `Cuenta Corriente` | `2` | `A cobrar` | `#1E293B` / `#CBD5E1` | `$ 11.170,00` |

---

### 4.6 Panel Inferior Derecho — Tarjeta 1: «Alertas accionables»

- **Qué cambia vs Actual:**
  - El badge contador pasa de `0 activas` (verde oscuro con borde) a `4 activas` en **carmesí sólido** (`#B91C1C` / `#FFFFFF`) cuando hay alertas pendientes.
  - El cuerpo reemplaza el párrafo vacío por una lista estructurada de hasta 3 alertas priorizadas con subtítulo técnico coloreado según severidad y botón de acción directa alineado a la derecha.
- **Contenedor:** `background: #111927; border: 1px solid #1F2D42; border-radius: 8px; padding: 16px 18px; display: flex; flex-direction: column;`
- **Cabecera:** `display: flex; align-items: flex-start; justify-content: space-between; margin-bottom: 12px;`
  - Título: `Alertas accionables` (`14px`, `700`, `#F8FAFC`).
  - Subtítulo: `Consulta indexada en < 5 ms` (`11.5px`, `400`, `#8B9BB2`, `margin-top: 2px`).
  - Badge contador: `4 activas` (`background: #B91C1C; color: #FFFFFF; font-family: var(--font-mono); font-size: 11px; font-weight: 700; font-variant-numeric: tabular-nums; padding: 3px 9px; border-radius: 4px;`).
- **Lista de ítems (`.alerts-list`):** `display: flex; flex-direction: column;`
  - Cada fila (`.alert-item`): `display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 11px 0; border-bottom: 1px solid #192436;`
  - Título del ítem: `font-size: 13px; font-weight: 600; color: #F1F5F9; line-height: 1.3;`
  - Detalle del ítem: `font-family: var(--font-mono); font-size: 12px; font-weight: 500; margin-top: 2px; font-variant-numeric: tabular-nums;`
  - Botón de acción: `min-width: 68px; text-align: center; padding: 4px 12px; border-radius: 4px; font-size: 11.5px; font-weight: 700; border: none; cursor: pointer; flex-shrink: 0;`

| # | Título Literal Referencia | Detalle Literal + Color | Botón Acción (Literal + Colores) | Severidad |
|---|---|---|---|---|
| 1 | `Disco Corte Tyrolit 115mm` | `Stock: -2 u. (crítico)` (`#F28B8B`) | `Reponer` (`#B91C1C` / `#FFFFFF`) | Crítica (`danger`) |
| 2 | `Cemento Loma Negra 50kg` | `Stock: 4 u. (mín. 15 u.)` (`#F5D08A`) | `Ordenar` (`#FDECC8` / `#854D0E`) | Advertencia (`warning`) |
| 3 | `Factura #0004-00018921 (Ferretería Sur)` | `Vence en 48 hs · $ 184.200,00` (`#94A3B8`) | `Pagar` (`#74B0F8` / `#0B1220`) | Informativa/Pago (`info`) |

- **Pie de tarjeta (`.alerts-footer`):** `display: flex; align-items: center; justify-content: space-between; padding-top: 12px;`
  - Izquierda: `Atajo` (`11.5px`, `#8B9BB2`) + `<kbd>R</kbd>` (`background: #172132; border: 1px solid #2A3A52; border-radius: 4px; padding: 1px 6px; font-family: var(--font-mono); font-size: 11px; color: #E2E8F0; margin: 0 4px;`) + `en /admin/alertas` (`11.5px`, `#8B9BB2`).
  - Derecha: Botón `Ver todas` (`background: #141E2E; border: 1px solid #2A3A52; border-radius: 6px; padding: 5px 12px; font-size: 12px; font-weight: 500; color: #E2E8F0;`).

---

### 4.7 Panel Inferior Derecho — Tarjeta 2: «Respaldo 3-2-1 (GFS)»

- **Qué cambia vs Actual:**
  - Badge `Verificado` migra de verde oscuro con borde neón a **menta claro sólido** (`#CCF2DA` / `#065F46`).
  - Fecha cambia de formato ISO `2026-12-21 02:42 UTC` a formato `es-AR` `20/12/2026 03:00 UTC`.
  - Línea descriptiva genérica (`Último backup 3-2-1 validado correctamente`) se reemplaza por traza de verificación técnica (`integrity_check OK · foreign_key_check OK · Copia USB externa sincronizada.`).
- **Contenedor:** `background: #111927; border: 1px solid #1F2D42; border-radius: 8px; padding: 16px 18px; display: flex; flex-direction: column; gap: 8px;`
- **Fila superior:** `display: flex; align-items: center; justify-content: space-between;`
  - Título: `Respaldo 3-2-1 (GFS)` (`14px`, `700`, `#F8FAFC`).
  - Badge: `Verificado` (`background: #CCF2DA; color: #065F46; font-size: 11px; font-weight: 700; padding: 2px 9px; border-radius: 4px;`).
- **Línea técnica 1:** `VACUUM INTO · 20/12/2026 03:00 UTC · 18,4 MB` (`font-family: var(--font-mono); font-size: 12px; font-weight: 500; color: #CBD5E1; font-variant-numeric: tabular-nums;`).
- **Línea técnica 2:** `integrity_check OK · foreign_key_check OK · Copia USB externa sincronizada.` (`font-size: 11.5px; font-weight: 400; color: #8B9BB2; line-height: 1.4;`).

### 4.8 Formularios, Modales y Paneles Laterales

- No se observan formularios de entrada, modales abiertos ni *drawers* laterales desplegados en ninguna de las dos capturas; la pantalla corresponde íntegramente a la vista principal de lectura, filtrado temporal y disparo de acciones directas de `consola_gerencial_admin`.

---

## 5. Contratos de Datos, Formateo y Estados Vacíos

### 5.1 Campos Necesarios en el ViewModel de la Consola

| Bloque UI | Campos Requeridos | Tipo / Origen |
|---|---|---|
| **Shell (Sidebar + Topbar)** | `app_version` (`"v1.4"`), `operator_display_name` (`"M. Benítez"`), `role_badge` (`"ADMIN"`), `health_status_label` (`"/health 200 OK · WAL"`), `active_shift_id` (`42`), `active_shift_register` (`"Caja 01"`), `active_alerts_count` (`4`), `server_datetime_local` (`"20/12/2026 · 11:22"`) | Strings / enteros enteros (`u32`) |
| **KPIs (6 tarjetas)** | `period_key` (`"hoy" \| "7d" \| "mes"`), `accrued_sales_cents` (`i64`), `real_cash_received_cents` (`i64`), `pending_transfers_count` (`u32`), `pending_transfers_cents` (`i64`), `estimated_margin_cents` (`i64`), `estimated_margin_bps` (`i64` → `3090` = `30,9 %`), `ar_debt_cents` (`i64`), `ar_debt_clients_count` (`u32`), `ap_debt_cents` (`i64`), `ap_due_window_label` (`"Venc. 48h"`), `ap_has_urgent_due` (`bool`) | Enteros exactos (`i64` centavos / bps) |
| **Conciliación por medio de pago** | Lista `payment_reconciliation[]`: `{ method_label, register_suffix?, ops_count, status_code ("in_cash" \| "accredited" \| "settled" \| "pending" \| "receivable"), status_label, amount_cents }` | Arreglo ordenado de filas |
| **Alertas accionables** | `alerts_total_active` (`u32`), `alerts_top[]` (máx. 3 ítems): `{ title, detail_text, severity ("danger" \| "warning" \| "info"), action_label ("Reponer" \| "Ordenar" \| "Pagar"), action_href }` | Lista pre-indexada (`< 5 ms`) |
| **Respaldo 3-2-1 (GFS)** | `backup_verified` (`bool`), `backup_method` (`"VACUUM INTO"`), `backup_timestamp_utc` (`ISO → DD/MM/YYYY HH:mm UTC`), `backup_size_bytes` (`u64`), `integrity_check_ok` (`bool`), `foreign_key_check_ok` (`bool`), `usb_sync_status_text` (`"Copia USB externa sincronizada."`) | Metadatos de último respaldo |

### 5.2 Reglas Estrictas de Formateo (`es-AR`)

- **Moneda (`i64` centavos → string):** Prefijo `$ ` (signo peso + un espacio), separador de miles `.` y separador decimal `,` siempre a 2 decimales (`$ 918.420,00`, `$ 0,00`). Siempre con `font-family: var(--font-mono)` y `font-variant-numeric: tabular-nums`.
- **Porcentajes (`basis points` → string):** 1 decimal con coma y espacio antes del símbolo `%` (`30,9 %`, `0,0 %`).
- **Fechas y horas:**
  - Topbar local: `DD/MM/YYYY · HH:mm` (`20/12/2026 · 11:22`).
  - Respaldo UTC: `DD/MM/YYYY HH:mm UTC` (`20/12/2026 03:00 UTC`) — no usar `YYYY-MM-DD`.
- **Tamaño de archivo:** 1 decimal con coma y unidad en mayúsculas (`18,4 MB`).
- **Contadores pluralizados:** `1 cliente` / `11 clientes`; `0 clientes`; `1 activa` / `4 activas`; `Transferencias (3)`.

### 5.3 Degradación Limpia en Cero o Estado Vacío

| Escenario | Comportamiento Esperado (sin romper diseño) |
|---|---|
| **`pending_transfers_cents == 0`** | Muestra `$ 0,00` en blanco neutro (`#F8FAFC`) en lugar de ámbar `#F5D08A`; el título muestra `Transferencias (0)` y el badge `Conciliar` pasa a neutro `#1E293B`/`#CBD5E1` (o permanece oculto si no hay pendientes). |
| **`ap_debt_cents == 0` o sin vencimientos en 48 h** | Muestra `$ 0,00` en blanco neutro (`#F8FAFC`) en lugar de coral `#F8A5A5`; ocultar el badge `Venc. 48h` o degradarlo a `Al día` en menta `#CCF2DA`/`#065F46`. |
| **`alerts_total_active == 0`** | Ocultar el badge rojo `4` en el ítem `Alertas` del sidebar; mostrar `0 activas` en badge **menta sólido** (`#CCF2DA` / `#065F46`, nunca verde neón con borde) y renderizar el estado vacío limpio `Sin alertas activas en este momento.` (`12.5px`, `#8B9BB2`, `padding: 14px 0`) conservando el footer `Atajo [R] en /admin/alertas` + `Ver todas`. |
| **Sin turno abierto** | En el Topbar mostrar `Sin turno abierto` en texto monoespaciado `#94A3B8` (sin badge verde). |
| **Sin movimientos en el período** | La tabla de conciliación conserva las filas de los medios de pago activos con `0` en `OPS.` y `$ 0,00` en `MONTO ($)`, preservando la altura de fila de `46 px` y los badges sólidos. |
| **Sin respaldo registrado** | Badge `Pendiente` en crema ámbar (`#FDECC8` / `#854D0E`), ocultando la traza `integrity_check OK` y mostrando `Sin copias verificadas aún.` en `#8B9BB2`. |

---

## 6. Plan de Ejecución Secuencial

### Fase 1 — Tokens CSS y Sistema de Badges (Riesgo Muy Bajo)
1. Definir en la hoja de estilos raíz las variables CSS de la Sección 2 (`--bg-canvas`, `--bg-shell`, `--bg-surface`, `--border-card`, `--badge-*`, `--text-kpi-warning`, `--text-kpi-danger`, `--text-accent-info`).
2. Reemplazar todas las clases de badges oscuros con borde neón por las 5 variantes sólidas de alto contraste (`badge-success`, `badge-warning`, `badge-danger`, `badge-info`, `badge-neutral`), eliminando `border` y `box-shadow` luminosos.

### Fase 2 — Geometría del Shell: Sidebar y Topbar (Riesgo Bajo)
3. Ajustar `.sidebar-brand` y `.app-topbar` exactamente a `height: 56px` con `border-bottom: 1px solid #1D293B` alineado en un único eje horizontal.
4. Eliminar el botón colapsador `⇄` de `.sidebar-brand`, agregar `v1.4` junto a `LAN`, migrar `ADMIN` a `badge-info` (`#60A5FA`/`#0B1220`), y reemplazar `admin` por `operator_display_name` en `.sidebar-footer`.
5. Depurar la lista `ADMINISTRACIÓN` a los 10 ítems de Referencia, agregar el borde activo `#2A3A52` a `Panel Gerencial`, incorporar el badge contador `4` en `Alertas` y alinear los íconos (`Alertas`, `Remarcador`, `Sistema`, `Mostrador POS`).
6. Refactorizar el Topbar: migrar `/health 200 OK · WAL` a `badge-success`, convertir el estado de turno en texto monoespaciado plano (`Turno #42 abierto · Caja 01`), eliminar `Estado /health`, `Atajos ?` y el keycap `T`, e inyectar el reloj `DD/MM/YYYY · HH:mm`.

### Fase 3 — Contenedor del Workspace, Cabecera y KPIs (Riesgo Medio)
7. Unificar `.dashboard-container` en `max-width: 1280px; padding: 22px 24px 32px 24px; margin: 0;` eliminando cualquier wrapper intermedio con padding lateral que provoque desfasaje respecto a `Consola Gerencial`.
8. Refinar el selector segmentado (`Hoy | Últimos 7 días | Mes actual`) con carril `#0E1625` y borde activo `#334663`, alineado a la derecha del eje de `1232 px`.
9. Colorear `Aritmética exacta · i64 Centavos` con `#6FA3E0`, ajustar la grilla KPI a `repeat(3, minmax(0, 1fr))` con `gap: 14px`, y aplicar colores semánticos condicionales a los montos de `Transferencias` (`#F5D08A` cuando `> 0`) y `Deuda a proveedores` (`#F8A5A5` cuando `> 0`).

### Fase 4 — Grilla Inferior, Tabla sin Envoltorio Redundante y Widgets Derechos (Riesgo Medio-Alto)
10. Configurar la grilla inferior en `grid-template-columns: minmax(0, 7fr) minmax(0, 5fr); column-gap: 20px; align-items: start;`.
11. Extraer el encabezado (`Conciliación por medio de pago`, subtítulo y botón `Exportar CSV`) fuera de la tarjeta de la tabla para renderizarlo directamente sobre `#0B111D`, dejando la tarjeta exclusivamente alrededor de `<table>`, con divisores full-bleed y altura de fila de `~46 px`.
12. Implementar la lista de filas accionables en `Alertas accionables` (título, detalle monoespaciado coloreado por severidad y botones sólidos `Reponer` / `Ordenar` / `Pagar`), manteniendo el estado vacío limpio para `0 activas`.
13. Actualizar el formateo de fecha `DD/MM/YYYY HH:mm UTC` y la línea de trazabilidad técnica (`integrity_check OK · foreign_key_check OK · Copia USB externa sincronizada.`) en `Respaldo 3-2-1 (GFS)`.

### Fase 5 — Verificación Visual en `1920×1080` (Riesgo Bajo)
14. Capturar screenshot a `1920×1080 px` tanto con datos poblados (paridad 1:1 con Referencia) como con datos en cero (validación de degradación limpia) y contrastar contra la checklist de la Sección 7.

---

## 7. Checklist de Verificación Visual (Criterios de Aceptación)

- [ ] **Alineación horizontal Shell (`56 px`):** El borde inferior de la cabecera del sidebar (`Mini-ERP` / `LAN v1.4`) forma una línea recta continua sin escalón con el borde inferior del topbar.
- [ ] **Cabecera del sidebar en una línea:** `Mini-ERP` no presenta salto de línea, muestra `LAN v1.4` debajo, no existe botón `⇄`, y el badge `ADMIN` es celeste sólido (`#60A5FA`) con texto oscuro (`#0B1220`).
- [ ] **Depuración del menú lateral:** `ADMINISTRACIÓN` contiene exactamente los 10 ítems de Referencia (sin `Categorías`, `CSV`, `Papelera POS` ni `API Tokens`); `Panel Gerencial` tiene borde `#2A3A52`; `Alertas` muestra ícono de advertencia y badge rojo contador a la derecha cuando existen alertas activas.
- [ ] **Pie del sidebar:** Muestra el nombre legible del operador (ej. `M. Benítez`), `Sesión local` debajo y botón cuadrado de logout a la derecha.
- [ ] **Topbar limpio:** Izquierda con pill menta sólido `✓ /health 200 OK · WAL` seguido de texto monoespaciado plano `Turno #<N> abierto · Caja <NN>` (sin caja verde); derecha únicamente con `🌙 Plano Nocturno` (sin `[T]`) y fecha/hora `DD/MM/YYYY · HH:mm` (sin `Estado /health` ni `Atajos ?`).
- [ ] **Eje vertical izquierdo único (`x ≈ 248 px`):** `Consola Gerencial`, `Indicadores — Hoy`, borde izquierdo de `Ventas devengadas`, `Conciliación por medio de pago` y borde izquierdo de la tabla inferior están alineados exactamente al mismo píxel.
- [ ] **Eje vertical derecho único (`x ≈ 1480 px`):** El borde derecho del selector `Hoy | Últimos 7 días | Mes actual`, `Aritmética exacta · i64 Centavos`, columna 3 de los KPIs y las tarjetas `Alertas accionables` y `Respaldo 3-2-1 (GFS)` coinciden exactamente en el mismo eje.
- [ ] **Contraste unificado de badges:** Cero badges con fondo oscuro translúcido + borde verde/ámbar brillante; todos los estados usan el sistema sólido de 5 variantes (`#CCF2DA`/`#065F46`, `#FDECC8`/`#854D0E`, `#B91C1C`/`#FFFFFF`, `#60A5FA`/`#0B1220`, `#1E293B`/`#CBD5E1`).
- [ ] **Jerarquía cromática en KPIs:** `Aritmética exacta · i64 Centavos` se renderiza en azul `#6FA3E0`; el monto de `Transferencias` con saldo pendiente se muestra en ámbar `#F5D08A`; el monto de `Deuda a proveedores` con vencimiento se muestra en coral `#F8A5A5`; todas las cifras usan fuente monoespaciada con `tabular-nums`.
- [ ] **Sin tarjeta envolvente redundante en Conciliación:** El título `Conciliación por medio de pago`, su subtítulo y el botón `Exportar CSV` están sobre el fondo base `#0B111D`; la tarjeta con borde envuelve únicamente la tabla, con divisores horizontales de borde a borde y filas de `~46 px` de alto.
- [ ] **Lista accionable en Alertas:** Cuando hay alertas activas, se muestran filas con título, sublínea monoespaciada coloreada por severidad (`#F28B8B` / `#F5D08A` / `#94A3B8`) y botón sólido a la derecha (`Reponer` / `Ordenar` / `Pagar`), más el pie `Atajo [R] en /admin/alertas` y botón `Ver todas`.
- [ ] **Respaldo 3-2-1 localizado y auditable:** Badge `Verificado` en menta sólido, fecha en formato `DD/MM/YYYY HH:mm UTC`, tamaño con coma decimal (`18,4 MB`) y línea inferior mostrando `integrity_check OK · foreign_key_check OK · Copia USB externa sincronizada.`.
- [ ] **Degradación limpia en cero:** Con valores en `$ 0,00` y `0 activas`, no hay errores visuales, los montos neutros vuelven a blanco `#F8FAFC` y `0 activas` utiliza badge menta sólido `#CCF2DA`/`#065F46`.
