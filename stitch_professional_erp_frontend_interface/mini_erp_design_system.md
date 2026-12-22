---
name: "Mini-ERP Ledger"
description: "Sistema de diseño industrial de alta precisión para Mini-ERP: modo Plano Nocturno (azul noche profundo, azul hielo y cian acero) por defecto, modo Papel Técnico alternativo, tipografía cívica y densidad operativa para mostrador POS y consola gerencial."
---

## Overview

**Mini-ERP Ledger** está diseñado para comercios minoristas, ferreterías, almacenes y distribuidoras que operan en red LAN local. Su personalidad es **técnica, sobria y de precisión contable**: rechaza la ornamentación SaaS genérica, los degradados decorativos y los brillos artificiales en favor de una retícula ortogonal clara, jerarquía tipográfica nítida y separación estricta entre dinero real percibido, ventas devengadas y alertas operativas.

El estilo visual combina **Minimalismo Técnico** con **Precisión de Libro Mayor Suizo**: modo **Plano Nocturno** por defecto sobre superficies azul noche profundo (`#081425` / `#111C2D`), contenedores elevados por contraste tonal y bordes finos de `1px`, con tipografía monoespaciada tabular (`tabular-nums`) en cada cifra monetaria, SKU, código de barras y atajo de teclado.

## Colors

El sistema soporta dos modos nativos mediante `darkMode: 'class'`, con **Plano Nocturno** activo por defecto:
- **Plano Nocturno (Modo Oscuro — activo por defecto):** Superficies azul noche profundo (`#081425` base, `#040E1F` contenedor más bajo, `#111C2D` / `#152031` paneles) con **Azul Hielo** (`#B4C5FF`, `primary`) para acciones principales, **Cian Acero** (`#93CCFF`, `secondary`) para navegación activa y vínculos operativos, y texto marfil azulado (`#D8E3FB`) de alto contraste para turnos nocturnos o depósitos con baja iluminación.
- **Papel Técnico (Modo Claro — selector en barra superior):** Neutros cálidos sobre papel marfil (`#FFF8F5` / `#FFFFFF`) con **Rojo Libro Mayor** (`#760009`, `primary`) y **Azul Tinta** (`#1D4ED8`, `secondary`) para mostradores con luz diurna intensa.

Los colores semánticos comunican estado exclusivamente y nunca se usan de forma decorativa:
- **Success (Esmeralda):** Cuadre exacto (`$ 0,00`), dinero real percibido, turno abierto y estado `/health 200 OK`.
- **Warning (Ámbar):** Transferencias pendientes de conciliación, stock negativo permitido y overrides manuales.
- **Error (Coral / Carmesí):** Bloqueos `409 Conflict`, locks vencidos (`>= 600 s`), stock crítico y deuda vencida a proveedores.

```yaml
colors:
  success: "#15803D"
  on-success: "#FFFFFF"
  success-container: "#DCFCE7"
  on-success-container: "#14532D"
  warning: "#B45309"
  on-warning: "#FFFFFF"
  warning-container: "#FEF3C7"
  on-warning-container: "#78350F"
  light:
    primary: "#760009"
    on-primary: "#FFFFFF"
    primary-container: "#991B1B"
    on-primary-container: "#FFFFFF"
    secondary: "#1D4ED8"
    on-secondary: "#FFFFFF"
    secondary-container: "#DBEAFE"
    on-secondary-container: "#1E3A8A"
    tertiary: "#003A5C"
    on-tertiary: "#FFFFFF"
    tertiary-container: "#E0F2FE"
    on-tertiary-container: "#0C4A6E"
    error: "#BA1A1A"
    on-error: "#FFFFFF"
    error-container: "#FFDAD6"
    on-error-container: "#93000A"
    background: "#FFF8F5"
    on-background: "#1E1B19"
    surface: "#FFF8F5"
    surface-dim: "#E0D8D5"
    surface-bright: "#FFF8F5"
    surface-container-lowest: "#FFFFFF"
    surface-container-low: "#FAF2EE"
    surface-container: "#F4ECE8"
    surface-container-high: "#EEE7E3"
    surface-container-highest: "#E9E1DD"
    on-surface: "#1E1B19"
    surface-variant: "#FEDAD6"
    on-surface-variant: "#59413E"
    outline: "#8D706D"
    outline-variant: "#E1BFBB"
    inverse-surface: "#33302D"
    inverse-on-surface: "#F7EFEB"
    inverse-primary: "#FFB4AC"
  dark:
    primary: "#B4C5FF"
    on-primary: "#002A78"
    primary-container: "#2563EB"
    on-primary-container: "#EEEFFF"
    secondary: "#93CCFF"
    on-secondary: "#003351"
    secondary-container: "#3198DC"
    on-secondary-container: "#001221"
    tertiary: "#B7C8E1"
    on-tertiary: "#213145"
    tertiary-container: "#5E6E85"
    on-tertiary-container: "#E9F0FF"
    error: "#FFB4AB"
    on-error: "#690005"
    error-container: "#93000A"
    on-error-container: "#FFDAD6"
    background: "#081425"
    on-background: "#D8E3FB"
    surface: "#081425"
    surface-dim: "#081425"
    surface-bright: "#2F3A4C"
    surface-container-lowest: "#040E1F"
    surface-container-low: "#111C2D"
    surface-container: "#152031"
    surface-container-high: "#1F2A3C"
    surface-container-highest: "#2A3548"
    on-surface: "#D8E3FB"
    surface-variant: "#3A485C"
    on-surface-variant: "#B9C7E0"
    outline: "#8392A9"
    outline-variant: "#3A485C"
    inverse-surface: "#D8E3FB"
    inverse-on-surface: "#263143"
    inverse-primary: "#0053DB"
```

## Typography

La jerarquía combina **Public Sans** en títulos y estructura de navegación (peso firme, proporciones cívicas sin adornos) con **Source Sans 3** para lectura de formularios, descripciones y celdas de tabla, y **Source Code Pro** para importes en pesos argentinos (`$ 1.250,00`), códigos EAN-13/SKU, atajos de teclado (`F2`, `F4`, `F8`) y marcas de tiempo. Todo dato numérico debe llevar `tabular-nums` para alinear columnas en tablas y tickets.

```yaml
typography:
  display-md:
    fontFamily: "Public Sans"
    fontSize: 36px
    fontWeight: 700
    lineHeight: 42px
    letterSpacing: -0.02em
  display-md-mobile:
    fontFamily: "Public Sans"
    fontSize: 28px
    fontWeight: 700
    lineHeight: 34px
    letterSpacing: -0.02em
  headline-lg:
    fontFamily: "Public Sans"
    fontSize: 24px
    fontWeight: 700
    lineHeight: 30px
    letterSpacing: -0.015em
  headline-md:
    fontFamily: "Public Sans"
    fontSize: 18px
    fontWeight: 600
    lineHeight: 24px
    letterSpacing: -0.01em
  title-md:
    fontFamily: "Public Sans"
    fontSize: 15px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0em
  body-md:
    fontFamily: "Source Sans 3"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0em
  body-sm:
    fontFamily: "Source Sans 3"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 18px
    letterSpacing: 0em
  label-lg:
    fontFamily: "Public Sans"
    fontSize: 13px
    fontWeight: 600
    lineHeight: 18px
    letterSpacing: 0.01em
  label-sm:
    fontFamily: "Public Sans"
    fontSize: 12px
    fontWeight: 600
    lineHeight: 14px
    letterSpacing: 0.03em
  mono-lg:
    fontFamily: "Source Code Pro"
    fontSize: 22px
    fontWeight: 700
    lineHeight: 28px
    letterSpacing: -0.01em
  mono-md:
    fontFamily: "Source Code Pro"
    fontSize: 13px
    fontWeight: 600
    lineHeight: 18px
    letterSpacing: 0em
  mono-sm:
    fontFamily: "Source Code Pro"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 14px
    letterSpacing: 0.01em
```

## Layout & Spacing

La estructura principal utiliza un **Shell Asimétrico**: barra lateral colapsable de `220px` (agrupada por rol estricto `ADMIN` o `CAJA`), barra superior de utilidades de `48px` (indicador `/health`, estado de Turno de Caja, período activo y usuario) y un área de trabajo fluida basada en **CSS Grid** con densidad operativa alta (`32px`–`36px` por fila en tablas, `12px`–`16px` de relleno interno en tarjetas y `24px` de separación entre bloques). En `Mostrador POS`, el área se divide en dos columnas asimétricas (`1.55fr` para buscador HID + carrito en vivo y `1fr` para resumen de cobro directo).

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 12px
  gutter-lg: 16px
  gutter-xl: 24px
  section: 32px
  page-margin: 24px
```

## Elevation & Depth

La profundidad se construye mediante **capas tonales y bordes finos de `1px`** (`outline-variant`) sin sombras paralelas en tarjetas ni tablas. En **Plano Nocturno**, el fondo base azul noche (`#081425`) recibe contenedores profundos (`#040E1F` / `#111C2D`) y superficies elevadas (`#152031` / `#1F2A3C`) separadas por bordes azul pizarra (`#3A485C`). En **Papel Técnico**, el fondo base (`#FFF8F5`) recibe paneles blancos (`#FFFFFF`) o contenedores cálidos (`#FAF2EE`). Únicamente los diálogos modales nativos (`<dialog>`) y popovers flotantes emplean una sombra ambiental sutil para separarse del plano operativo.

## Shapes

Lenguaje **Industrial Suave**: esquinas funcionales contenidas (`6px`–`10px`) que ordenan la densidad sin rigidez extrema ni redondeos infantiles. Los controles anidados reducen su radio respecto al contenedor padre (`8px` externo → `6px` interno).

```yaml
rounded:
  xs: 4px
  sm: 6px
  DEFAULT: 8px
  md: 10px
  lg: 12px
  full: 9999px
```

## Motion & Micro-interaction

El movimiento es **inmediato y mecánico**. En un mostrador de cobro rápido, las transiciones no deben frenar al operador: los cambios de estado en botones, filas seleccionadas y pestañas ocurren en `90ms`. Los modales y paneles contextuales entran con desaceleración limpia en `180ms`. Se respeta estrictamente `prefers-reduced-motion: reduce`.

```yaml
motion:
  state-change:
    duration: 90ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 180ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 120ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

- **Tono de voz:** Directo, operativo y sin rodeos (español rioplatense profesional: *"Confirmar cobro"*, *"Abrir turno"*, *"Sin ítems escaneados"*). Cero frases de marketing ni adjetivos vacíos.
- **Capitalización:** Oración normal (*Sentence case*) en títulos, botones y mensajes; mayúsculas sostenidas solo en códigos de estado cortos (`ADMIN`, `CAJA`, `PENDIENTE`, `SSE`).
- **Acciones:** Verbos específicos orientados al resultado (`Confirmar Cobro (F4)`, `Enviar a Cola (F6)`, `Exportar CSV`).
- **Números y moneda:** Formato argentino con separador de miles por punto y decimales por coma (`$ 148.520,00`), siempre con `tabular-nums`.

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
- **Input Field** → `@components/input-field.html` — `input-field-text`, `input-field-icon`
- **Table** → `@components/table.html` — `table-standard`, `table-interactive`, `table-selectable`
- **Typography** → `@components/typography.html` — `typography-display`, `typography-body`, `typography-label`
