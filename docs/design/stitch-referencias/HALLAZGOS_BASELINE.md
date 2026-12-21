# Hallazgos Baseline — Paridad Visual y HTML (Mini-ERP vs. Stitch)

- **Fecha:** 2026-12-20
- **Entorno baseline:** `http://127.0.0.1:3100` (copia aislada en `data/visual/_baseline/erp-mini.db` tomada vía `erp-mini backup`; `data/erp-mini.db` real y sus API tokens MCP no fueron modificados).
- **Credenciales (solo en la copia baseline):** `admin` / `Paridad-Visual-1920` (reestablecida vía `erp-mini reset-admin` sobre `ERP_DB_PATH=data/visual/_baseline/erp-mini.db`).
- **Método:**
  - Referencia: captura `1920x1080` (deviceScaleFactor `1`, tema **Plano Nocturno**) de cada `stitch_professional_erp_frontend_interface/<carpeta>/code.html` en Microsoft Edge headless (`referencia-1920x1080.png`, espejada en `docs/design/stitch-referencias/<carpeta>.png`).
  - Actual: captura `1920x1080` (deviceScaleFactor `1`, `colorScheme: 'dark'`) del servidor vivo en `http://127.0.0.1:3100` vía `playwright-core` (`channel: 'msedge'`), guardada como `actual-1920x1080.png` y espejada en `docs/design/stitch-referencias/baseline-actual/<carpeta>.png`.
  - Cobertura HTML automática: textos únicos de `h1,h2,h3,th,label,button,nav a` extraídos de cada `code.html` y verificados por coincidencia insensible a mayúsculas contra `document.body.innerText` de la vista actual.
  - Diferencias aceptadas (no penalizan el veredicto): datos reales vs. datos mock, fechas/horas dinámicas y el enlace RBAC `Consola Admin` en vistas de caja capturadas con usuario `ADMIN`.

---

## V6-01 `acceso_al_sistema_login` → `/login`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `1/8` (`12.5%`). Faltantes: `dark_mode Plano Nocturno`, `L. Gómez Caja 01 CAJA`, `M. Benítez Consola ADMIN`, `Usuario o legajo person`, `Contraseña o PIN Sesión local 12h lock visibility`, `visibility`, `login Ingresar al sistema`. *(Nota: la extracción incluye nombres de ligaduras de Material Symbols; la herramienta definitiva en V6-01 debe excluir `.material-symbols-outlined`.)*

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Topbar | Badges con fondo (`● /health 200 OK · WAL`, `Nodo local · 192.168.1.10:3000`) y pill `Plano Nocturno` con ícono + fecha/hora a la derecha | Texto plano sin pill (`Estado /health`, `Plano Nocturno`), botón `T` suelto en recuadro | Alta | Restaurar estilos de badges/pill en topbar pública y agregar indicador `/health` real |
| Layout principal | **Única tarjeta centrada** (`Iniciar sesión`, badge rol, selector rápido, form y destino asignado) | **Split de 2 tarjetas** (panel de branding Ledger a la izquierda + form a la derecha) | Alta | Reestructurar `templates/login.html` al layout de tarjeta única centrada de Stitch (sin precargar credenciales) |
| Botón principal y toggle contraseña | Botón `Ingresar al sistema` full-width celeste/lavanda con ícono; ícono ojo dentro del input | Botón `Ingresar` y `Mostrar` **sin fondo ni borde** (parecen texto plano) | Alta | Corregir/recompilar clases `.btn` / `.btn--cobalt` en `assets/stitch.input.css` → `static/stitch.css` y ubicar toggle dentro del input |
| Inputs y labels | Labels `Usuario o legajo` y `Contraseña o PIN`, hint `Sesión local 12h`, íconos inline SVG a la izquierda | Labels simples (`Usuario`, `Contraseña`) sin íconos ni hints | Media | Alinear labels/hints y agregar íconos SVG inline offline |
| Selector rápido / destino asignado | Botones `L. Gómez Caja 01` / `M. Benítez Consola` y tarjeta `Destino asignado` | Ausentes | Baja | Evaluar si omitir por política de cero credenciales precargadas o mostrar solo resumen RBAC neutro (justificar en `evidencia/paridad.md`) |
| Footer | Dos extremos: `SQLite WAL · Aritmética exacta i64` y `Respaldo 3-2-1 activo · 03:00 UTC` | Una sola línea centrada | Baja | Alinear footer en dos extremos con estado real |

## V6-02 `consola_gerencial_admin` → `/admin/panel`

- **Paridad visual:** Parcial
- **Cobertura HTML (script crudo):** `12/37` (`32.4%`). Faltantes estructurales relevantes (excluyendo nombres de ligadura): `Conciliación por medio de pago`, `Exportar CSV`, `MEDIO DE PAGO`, `OPS.`, `Alertas accionables`, `Reponer`, `Ordenar`, `Pagar`, `Ver todas`, `Respaldo 3-2-1 (GFS)`, `Transferencias (3)`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar | Ítems alineados a la izquierda junto al ícono; secciones `ADMINISTRACIÓN` / `OPERACIÓN`; footer con operador + botón ícono logout | Textos alineados a la derecha lejos del ícono; solo una sección `CONSOLA GERENCIAL`; incluye ítems extra (`Categorías`, `CSV`, `Papelera POS`, `API Tokens`); `Cerrar sesión` como texto plano sin botón | Alta | Corregir alineación flex de ítems en `layouts/admin.html`, agrupar secciones `ADMINISTRACIÓN` / `OPERACIÓN` y restaurar estilo del footer de sesión |
| Topbar | Badge verde brillante `/health 200 OK · WAL`, `Turno #42 abierto · Caja 01`, pill `Plano Nocturno` + fecha/hora | Breadcrumb `ADMIN / DASHBOARD`, badge `Turno #1 Abierto` con **bajo contraste** (texto verde oscuro sobre fondo oscuro), `Estado /health Atajos ? Plano Nocturno T` sin pills | Alta | Mejorar contraste de badges de estado/turno en topbar y dar estilo de pill/botón a los controles de topbar |
| Tarjetas KPI (6) | 6 KPIs con badge tonal arriba a la derecha (`Facturado`, `Acreditado`, `Conciliar`, `%`, `clientes`, `Venc. 48h`) y subtítulo descriptivo | 6 KPIs en grilla 3×2 pero **sin badges**; 3 títulos coloreados en lugar de badge tonal | Media | Agregar badges tonales por KPI y alinear tipografía `tabular-nums` en montos |
| Sección inferior | Grid 2 columnas: izquierda `Conciliación por medio de pago` (tabla con `OPS.`, `ESTADO`, `MONTO ($)` y botón `Exportar CSV`); derecha `Alertas accionables` + `Respaldo 3-2-1 (GFS)` | Tabla simple `Resumen tabular de indicadores (Hoy)` de ancho completo (sin las 3 tarjetas/paneles de Stitch) | Alta | Reemplazar/enriquecer la sección inferior con paneles de conciliación, alertas accionables y estado real de respaldo 3-2-1 |
| Ancho de contenedor / espaciado | Contenido ocupa ancho amplio con `border` sutil solo en tarjetas | Envuelto en un gran contenedor con borde que desperdicia ancho lateral derecho | Media | Remover wrapper con borde redundante en `admin/dashboard.html` y usar grilla fluida `w-full` |

## V6-03 `alertas_operativas_admin` → `/admin/alertas`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `3/29` (`10.3%`). Faltantes estructurales relevantes: `Marcar todas como vistas`, `Todas (4)`, `Stock (2)`, `Vencimientos (1)`, `Conciliación (1)`, `SEVERIDAD`, `DETALLE OPERATIVO`, `DETECTADA`, `Reponer`, `Ordenar`, `Pagar`, `Conciliar`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch (ver V6-02) | Mismos defectos transversales de alineación, contraste de `Turno #1 Abierto` y botones sin pill | Alta | Resolver en `layouts/admin.html` y `assets/stitch.input.css` |
| Encabezado / Acción | Botón `Marcar todas como vistas` | Botón `Evaluar estados ahora` sin relleno ni padding horizontal adecuado; subtítulo muestra `Medición de consulta: 131 ms` | Media | Alinear estilo de botón, mostrar etiqueta `< 5 ms` / latencia real y evaluar rendimiento aparte si supera `INV-PERF-01` |
| Filtros (tabs) | Segmented control único con `Todas (n)`, `Stock (n)`, `Vencimientos (n)`, `Conciliación (n)` | Botones sueltos `Todas`, `Stock`, `Sin rotación`, `Desvío de margen`, `Backup 3-2-1` | Media | Agrupar como segmented control con contadores |
| Estructura de tabla | **Tabla única priorizada** con columnas `SEVERIDAD`, `CATEGORÍA`, `DETALLE OPERATIVO`, `DETECTADA`, `ACCIÓN` | **4 tablas separadas** (`Stock negativo`, `Stock bajo`, `Productos sin rotación`, `Desvío de Ganancia Objetivo`) + card `Estado del último backup` | Alta | Consolidar o unificar vista priorizada según `code.html` manteniendo datos reales |
| Ancho de contenedor | Sin wrapper con borde externo | Envuelto en contenedor con borde externo | Baja | Remover wrapper redundante |

## V6-04 `inventario_y_stock_admin` → `/admin/inventario`

- **Paridad visual:** Parcial
- **Cobertura HTML (script crudo):** `10/41` (`24.4%`). Faltantes estructurales relevantes: `Exportar stock CSV`, `Nuevo producto`, `SKUs activos`, `Valorización a costo`, `Crítico`, `Sin rotación`, `Activo`, `PRODUCTO Y RUBRO`, `STOCK ACTUAL`, `COSTO UNIT.`, `MARGEN`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch | Defectos transversales (ver V6-02) | Alta | Resolver en `layouts/admin.html` |
| Encabezado / Acciones | 2 botones: `Exportar stock CSV` (secundario) + `+ Nuevo producto` (primario) | Solo texto plano `Ajuste manual` sin fondo ni borde | Alta | Estilizar CTA primario `+ Ajuste manual` / `+ Nuevo producto` y evaluar botón CSV |
| KPIs | **3 tarjetas KPI** con badge tonal arriba a la derecha (`FTS5 Indexado`, `Atención`, `Reposición`) y subtítulos | **5 tarjetas KPI** sin badges ni subtítulos; grilla más apretada | Media | Alinear estructura, tipografía y badges tonales de KPIs |
| Barra de búsqueda/filtros | Barra única compacta con `<input>` + segmented control (`Todos`, `Crítico`, `Sin rotación`, `Activo`) | 3 inputs con labels + botón `Filtrar` de ancho largo en tarjeta aparte | Media | Compactar filtros y estilizar botón `Filtrar` con estado activo |
| Tabla de inventario | Columnas `SKU / EAN-13`, `PRODUCTO Y RUBRO`, `ESTADO`, `STOCK ACTUAL` (stepper `- N u. +`), `MÍNIMO`, `COSTO UNIT.`, `MARGEN`, `PRECIO`; badges tonales (`Crítico`, `Activo`, `Sin rotación`) | Columnas `PRODUCTO`, `CATEGORÍA`, `STOCK (MILI-U)`, `MÍNIMO`, `COSTO NETO`, `PRECIO VENTA`, `ESTADO`, `ACCIONES`; botón `Ajustar` con borde recortado y badge `NORMAL` con fondo muy claro | Alta | Alinear columnas, padding de botón `Ajustar` y contraste de badges de estado; preservar unidades reales `Mili-unidad` |

## V6-05 `compras_y_proveedores_admin` → `/admin/compras`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `4/33` (`12.1%`). Faltantes estructurales relevantes: `Compras y Proveedores`, `Nuevo proveedor`, `Cargar factura`, `Compras del mes`, `Deuda a proveedores`, `Proveedores activos`, `Todas`, `Pendientes`, `Pagadas`, `TOTAL ($)`, `ACCIÓN`, `Pagar`, `Ver`, `Comparador por Costo Aterrizado`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch | Defectos transversales (ver V6-02) | Alta | Resolver en `layouts/admin.html` |
| Encabezado / KPIs | Título `Compras y Proveedores`, 2 CTAs (`Nuevo proveedor`, `+ Cargar factura`) y **3 KPIs** (`Compras del mes`, `Deuda a proveedores`, `Proveedores activos`) | Título `Compras, Precios y Anulación`, sin CTAs ni KPIs; atajos alineados a la derecha | Alta | Incorporar CTAs y fila de 3 KPIs con badges tonales |
| Layout principal | **Grid 2 columnas**: izquierda tabla `Últimas facturas de compra` (con filtros `Todas`/`Pendientes`/`Pagadas` y acciones `Pagar`/`Ver`); derecha `Comparador por Costo Aterrizado` | Formulario `Nueva Factura de Compra` abierto inline arriba + tabla abajo; **sin comparador visible** | Alta | Reorganizar en grilla 2 columnas (`Últimas facturas` + `Comparador por Costo Aterrizado`) y mover el alta a `<dialog>` (o mantener accesible por CTA `+ Cargar factura`) |
| Botones de formulario | Botones `.btn` con relleno, borde y espaciado | `Agregar Ítem (F8)` recortado y `Confirmar Factura de Compra (F9)` **sin fondo ni borde** (texto plano) | Alta | Corregir estilos `.btn` en `assets/stitch.input.css` → `static/stitch.css` |

## V6-06 `proveedores_admin` → `/admin/proveedores`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `4/24` (`16.7%`). Faltantes estructurales relevantes: `Nuevo proveedor` (sin botón), `Condición`, `SALDO`, `Generar Orden de Compra`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch | Defectos transversales (ver V6-02) | Alta | Resolver en `layouts/admin.html` |
| Layout principal | **Grid 2 columnas**: izquierda buscador + tabla compacta (`PROVEEDOR`, `CONDICIÓN`, `SALDO`); derecha tarjeta de detalle (`SALDO A PAGAR`, `ENTREGA PROM.`, `Alias / CBU`, `Contacto comercial`, CTA `Generar Orden de Compra`) | **Columna única apilada**: tabla de 7 columnas + formulario `Asignación rápida de productos (USB HID)` + `Comparador por Costo Aterrizado` | Alta | Migrar a grilla 2 columnas preservando asignación HID y comparador en secciones/diálogos ordenados |
| Botones | CTA primario `Nuevo proveedor`, botón `Buscar` y CTA full-width en ficha | `Nuevo proveedor`, `Asignar código`, `Comparar Costo Aterrizado` **sin fondo ni borde**; botón `Buscar` recortado | Alta | Corregir `.btn` y padding de controles en `assets/stitch.input.css` → `static/stitch.css` |

## V6-07 `remarcador_de_precios_admin` → `/admin/remarcador`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `1/24` (`4.2%`). Faltantes estructurales relevantes: `Remarcador de Precios`, `ALCANCE`, `AJUSTE PORCENTUAL (%)`, `REGLA DE REDONDEO`, `Aplicar remarcación`, `SKU / PRODUCTO`, `COSTO`, `ACTUAL`, `MARGEN`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch | Defectos transversales (ver V6-02) | Alta | Resolver en `layouts/admin.html` |
| Barra de parámetros | `ALCANCE`, `AJUSTE PORCENTUAL (%)`, `REGLA DE REDONDEO` + CTA primario `Aplicar remarcación` | `Porcentaje (%)`, `Rubro`, `Marca`, `Proveedor` + `Previsualizar` **sin fondo ni borde** | Alta | Estilizar CTA `Previsualizar` / `Aplicar remarcación` y compactar barra superior |
| Tabla principal | Tabla de vista previa cargada por defecto (`SKU / PRODUCTO`, `COSTO`, `ACTUAL`, `NUEVO`, `MARGEN`) | Placeholder vacío + `Historial Reciente` (`ID`, `PORCENTAJE`, `MOTIVO`, `PRODUCTOS`) | Media | Alinear columnas y encabezados con `code.html` manteniendo el historial real en bloque secundario |
| Encabezado | Subtítulo + badge `Aritmética exacta · i64 Centavos` | `Administrador: admin ( ADMIN )` + atajos a la derecha | Baja | Alinear encabezado y badge técnico |

## V6-08 `c_digos_sku_admin` → `/admin/codigos`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `1/24` (`4.2%`). Faltantes estructurales relevantes: `PRODUCTO`, `FORMATO ETIQUETA`, `COPIAS`, `Nuevo EAN-13`, `Sumar a cola`, `Cola de impresión térmica`, `Imprimir lote`, `EAN-13 / PRODUCTO`, `FORMATO`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch | Defectos transversales (ver V6-02) | Alta | Resolver en `layouts/admin.html` |
| Concepto / Layout | **Grid 2 columnas**: generador de etiqueta térmica (`PRODUCTO`, `FORMATO ETIQUETA`, `COPIAS`, preview código de barras blanco, `Nuevo EAN-13`, `Sumar a cola`) + `Cola de impresión térmica` | **Tabla completa de catálogo** (`Catálogo y Códigos en Tiempo Real`) con buscador arriba y edición inline de códigos asociados | Alta | Integrar diseño de 2 zonas / `<dialog>` manteniendo la gestión real de códigos múltiples SKU/EAN-13 (y justificar alcance de impresión térmica `@media print` vs. cola) |
| Botones | Botones `.btn` con relleno/borde | `+ Nuevo producto`, `Editar`, `Eliminar`, `Asociar`, `Editar producto` **sin fondo ni borde**; botón `Buscar` recortado | Alta | Corregir estilos `.btn` en `assets/stitch.input.css` → `static/stitch.css` |
| Densidad de fila | Compacta | Cada fila tiene formulario `Nuevo código` + select `SKU` + `Asociar` en 3 niveles, generando filas muy altas | Media | Compactar fila o mover el alta de código a `<dialog>` |

## V6-09 `medios_de_pago_admin` → `/admin/medios-pago`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `3/23` (`13%`). Faltantes estructurales relevantes: `ACREDITACIÓN`, `RECARGO (BP)`, `EJEMPLO $ 10.000`, `ESTADO POS`, `Pausado`, `Guardar reglas en POS`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch | Defectos transversales (ver V6-02) | Alta | Resolver en `layouts/admin.html` |
| Tabla / Filas | **Tabla compacta** de 5 columnas (`MEDIO DE PAGO`, `ACREDITACIÓN`, `RECARGO (BP)`, `EJEMPLO $ 10.000`, `ESTADO POS`) — 1 fila por medio + CTA `Guardar reglas en POS` | **Bug grave de layout**: todos los inputs de cada medio están **apilados verticalmente dentro de la 2ª celda**, generando filas gigantes (~600 px por medio); checkboxes sobredimensionados y `Guardar` / `Nuevo medio de pago` sin estilo de botón | Alta | Reescribir la tabla de `admin/medios_pago.html` para que cada campo ocupe su columna en una fila compacta horizontal y estilizar checkboxes y botones |
| Aviso legal Ley 25.065 | No presente en mockup | Banner ámbar con aviso legal | Aceptada | Conservar aviso legal (regla de negocio vigente) con estética tonal compacta |

## V6-10 `backups_3_2_1_admin` → `/admin/backups`

- **Paridad visual:** Parcial
- **Cobertura HTML (script crudo):** `1/23` (`4.3%`). Faltantes estructurales relevantes: `Backups 3-2-1 (GFS)`, `Ejecutar respaldo ahora`, `Integridad SQLite`, `Copia USB externa`, `Rotación GFS`, `ARCHIVO SNAPSHOT`, `TIPO GFS`, `VERIFICACIÓN`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch | Defectos transversales (ver V6-02) | Alta | Resolver en `layouts/admin.html` |
| Encabezado / Acción | Título `Backups 3-2-1 (GFS)` + CTA primario celeste `Ejecutar respaldo ahora` con ícono | Título `Backups 3-2-1 (VACUUM INTO)` + texto plano `Ejecutar Backup 3-2-1 ahora` **sin fondo ni borde** | Alta | Estilizar CTA primario con `.btn--cobalt` e ícono SVG inline |
| Tarjetas KPI (3) | `Integridad SQLite` (badge `OK`), `Copia USB externa` (badge `Montada`), `Rotación GFS` (badge `03:00 UTC`) | `Directorio local`, `Destino externo`, `Ejecuciones registradas` **sin badges** ni jerarquía tipográfica | Media | Agregar badges tonales de estado real y estructura de subtítulo |
| Tabla de historial | `ARCHIVO SNAPSHOT`, `TIPO GFS`, `VERIFICACIÓN`, `TAMAÑO` | `ID`, `ORIGEN`, `ESTADO`, `VENTAS`, `TAMAÑO (BYTES)`, `DURACIÓN (MS)`, `DETALLE` (muy alineada estéticamente, solo falta formatear tamaño/estado y quitar wrapper externo) | Baja | Mantener columnas de auditoría útiles y mejorar legibilidad visual de tamaño |

## V6-11 `sistema_y_usuarios_admin` → `/admin/sistema`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `3/26` (`11.5%`). Faltantes estructurales relevantes: `Sistema y Usuarios`, `Nuevo operador`, `ROL RBAC`, `TERMINAL`, `Activo`, `Parámetros LAN y Motor`, `Ejecutar diagnóstico /health`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell admin Stitch | Defectos transversales (ver V6-02) | Alta | Resolver en `layouts/admin.html` |
| Layout principal | **Grid 2 columnas** encima del fold: izquierda tabla de operadores (`OPERADOR`, `ROL RBAC`, `TERMINAL`, `ESTADO`) + CTA `Nuevo operador`; derecha tarjeta `Parámetros LAN y Motor` + botón `Ejecutar diagnóstico /health` | Apilado vertical: 7 tarjetas de `Invariantes del Núcleo` + tabla extensa `Variables de Configuración (ERP_*)` empujando **`Operadores CAJA` fuera del fold** | Alta | Priorizar arriba del fold la grilla de 2 columnas (`Operadores` + `Parámetros LAN y Motor`) y ubicar invariantes/variables en bloque inferior o acordeón |
| Botones | CTA primario `Nuevo operador` y botón `Ejecutar diagnóstico /health` | `Nuevo operador CAJA` al pie **sin fondo ni borde** | Alta | Estilizar CTA primario con `.btn--cobalt` |
| Nota de seguridad/config | `Modo SQLite: WAL` | Muestra `SQLite 3.54.1` (y `WAL` + `synchronous=2`) — correcto según `INV-DB-01` | Aceptada | Preservar valor real `synchronous = FULL` (`2`), nunca copiar `NORMAL` del mockup |

## V6-12 `mostrador_pos_caja` → `/pos/panel`

- **Paridad visual:** Parcial
- **Cobertura HTML (script crudo):** `11/39` (`28.2%`). Faltantes estructurales relevantes: `Turno / Arqueo (F8)`, `Documento interno`, `Buscador FTS5 y lector HID`, `CANT.`, `UNITARIO`, `Exacto`, `$ 30k`/`$ 40k`/`$ 50k`, `Confirmar Cobro (F4)`, `Enviar a Cola POS (F6)`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell caja Stitch (`Caja`, `Mostrador POS`, `Clientes`, `Cuentas Ctes.`, `Devoluciones`, pills `Plano Nocturno`, `Turno / Arqueo (F8)`, `Documento interno`) | Defectos transversales: alineación del sidebar, `Turno #1 Abierto` ilegible, `Cerrar sesión` plano; **banner `Editando Pedido POS` visible aun sin estar editando** | Alta | Corregir `layouts/caja.html` y ocultar el banner de edición cuando no haya pedido tomado |
| Enlace RBAC `Volver a Consola Admin` | Ausente en mockup (captura como `CAJA`) | Presente al final del sidebar | Aceptada | Conservar por regla RBAC (`ADMIN` en modo caja) |
| Panel izquierdo (Buscador + Carrito) | Input grande con badge `F2` + grilla 2×2 de productos rápidos + carrito compacto con stepper | Input simple + lista de atajos debajo; sin grilla rápida de productos sugeridos | Media | Alinear input con badge `F2`, compactar atajos en cabecera superior y evaluar grilla rápida |
| Panel derecho (Cobro directo) | Lista vertical de medios de pago (radio + recargo a la derecha), quick-chips `Exacto` / `$ 30k` / `$ 40k` / `$ 50k`, selector `CLIENTE / COMPROBANTE` y 2 CTAs full-width (`Confirmar Cobro (F4)`, `Enviar a Cola POS (F6)`) | Grilla de 3 columnas con 7 medios, sin chips de pago rápido, `Confirmar Cobro (F4)` y `Enviar a Cola (F6)` **sin fondo ni borde** | Alta | Restaurar estilos `.btn` full-width, agregar chips rápidos de efectivo y mejorar contraste de radios |

## V6-13 `caja_y_arqueo_ciego_caja` → `/caja/panel`

- **Paridad visual:** Parcial *(la vista más cercana a Stitch en cobertura HTML: `50%`)*
- **Cobertura HTML (script crudo):** `17/34` (`50%`). Faltantes estructurales relevantes: `Caja y Arqueo Ciego`, `Fondo inicial declarado`, `ESTADO / LOCK`, `ACCIÓN`, `Tomar`, `Liberar`, `Cobrar`, `Movimiento manual de caja`, `Cerrar turno y auditar (F8)`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell caja Stitch | Defectos transversales (ver V6-12); enlace `Volver a Consola Admin` aceptado | Alta | Resolver en `layouts/caja.html` |
| Enlace RBAC `Volver a Consola Admin` | Ausente en mockup | Presente | Aceptada | Conservar por RBAC |
| Layout general | **2 KPIs arriba** (`Turno abierto` + `Fondo inicial`) → **Grid 2 columnas** (`Cola de pedidos POS` + `Movimiento manual de caja` a la izquierda; `Arqueo Ciego (Cierre)` a la derecha) | **Apilado vertical**: KPIs + `Buscador Rápido y Lector USB HID` + `Cola de Pedidos POS` a ancho completo, empujando `Movimiento` y `Arqueo` abajo | Alta | Reordenar en grilla de 2 columnas alineada a Stitch y evaluar ubicación del buscador HID |
| Botones y controles | `Cerrar turno y auditar (F8)` y `Registrar movimiento` con relleno `.btn--cobalt` | `Registrar Movimiento`, `Documento Interno` y `Cerrar Turno (Arqueo Ciego) (F8)` **sin fondo ni borde**; `Arqueo Ciego` como pill plana | Alta | Restaurar estilos `.btn` en `assets/stitch.input.css` → `static/stitch.css` |
| Arqueo Ciego (Cierre) | Grilla 2×4 compacta de denominaciones + total contado + CTA full-width | Grilla 2×4 correcta + input adicional `Conteo físico ($)` | Baja | Mantener total contado/conteo físico manual (regla de negocio vigente) y ajustar alineación |

## V6-14 `cuentas_corrientes_y_clientes_caja` → `/caja/cuentas-corrientes` (+ `/caja/clientes`)

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `2/31` (`6.5%`). Faltantes estructurales relevantes: `Cuentas Corrientes y Clientes`, `Nuevo cliente`, `Saldo total a cobrar`, `Vencido > 30 días`, `Cobrado hoy en CC`, `Todos`/`Con deuda`/`Vencidas`, `CLIENTE / CUIT`, `SALDO`, `Monto a cobrar ($)`, `Total`/`50%`/`$ 20k`, `Medio de pago`, `Registrar Cobro (F4)`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell caja Stitch | Defectos transversales (ver V6-12); enlace `Volver a Consola Admin` aceptado | Alta | Resolver en `layouts/caja.html` |
| KPIs y acciones | CTA `+ Nuevo cliente` + **3 KPIs** (`Saldo total a cobrar`, `Vencido > 30 días`, `Cobrado hoy en CC`) con badges tonales | **Ausentes** | Alta | Incorporar CTA y 3 KPIs con datos reales del ledger |
| Layout principal | **Grid 2 columnas**: izquierda buscador + tabs (`Todos`/`Con deuda`/`Vencidas`) + tabla (`CLIENTE / CUIT`, `ESTADO`, `LÍMITE`, `SALDO`); derecha tarjeta de cobro rápido (`Saldo exigible`, chips `Total`/`50%`/`$ 20k`, `Medio de pago`, `Registrar Cobro (F4)`, `Últimos movimientos`) | **Una sola tabla vacía** (`CLIENTE`, `LÍMITE`, `DEUDA ABIERTA`, `UTILIZACIÓN`, `DETALLE`) sin buscador, filtros ni panel de cobro | Alta | Rediseñar `caja/cuentas_corrientes.html` y `caja/clientes.html` al layout split 2 columnas |

## V6-15 `devoluciones_caja` → `/caja/devoluciones`

- **Paridad visual:** No
- **Cobertura HTML (script crudo):** `2/17` (`11.8%`). Faltantes estructurales relevantes: `Devoluciones y Reintegros`, `UNITARIO`, `SUBTOTAL`, `Nota de Crédito / Reintegro`, `Motivo de devolución`, `Modalidad`, `Emitir Devolución (F4)`.

| Zona | Referencia (Stitch) | Actual (hoy) | Severidad | Acción sugerida |
| :--- | :--- | :--- | :--- | :--- |
| Sidebar / Topbar | Shell caja Stitch | Defectos transversales (ver V6-12); enlace `Volver a Consola Admin` aceptado | Alta | Resolver en `layouts/caja.html` |
| Layout principal | **Grid 2 columnas**: izquierda buscador de ticket (`#1084` + badge `Consumidor Final · Efectivo`) + tabla con checkbox, `PRODUCTO`, `UNITARIO`, `SUBTOTAL`; derecha tarjeta `Nota de Crédito / Reintegro` (`Motivo`, `Modalidad`, `Total a reintegrar`, CTA `Emitir Devolución (F4)`) | **Columna única apilada**: buscador arriba + formulario `Registrar Devolución` con campos `Producto ID` y `Cantidad` con **fondo gris claro discordante** | Alta | Reestructurar en grilla 2 columnas y corregir fondo de inputs `Producto ID` / `Cantidad` |
| Botones | CTA full-width celeste `Emitir Devolución (F4)` | `Agregar Ítem (F8)` y `Registrar Devolución (F4)` **sin fondo ni borde** | Alta | Restaurar estilos `.btn` en `assets/stitch.input.css` → `static/stitch.css` |

---

## Causas raíz transversales detectadas

1. **Estilos `.btn` / `.btn--cobalt` rotos o sin compilar:** En **las 15 pantallas**, los botones principales y secundarios pierden fondo, borde y padding (se renderizan como texto plano). Al corregir la hoja compartida (`assets/stitch.input.css` → `npm run build:css`), se resuelve un porcentaje alto de hallazgos de severidad Alta en simultáneo.
2. **Alineación y agrupación del sidebar (`layouts/admin.html` y `layouts/caja.html`):** Los labels de navegación están alineados a la derecha lejos de su ícono SVG; `Cerrar sesión` se ve como texto plano sin botón ícono; en admin faltan los encabezados `ADMINISTRACIÓN` / `OPERACIÓN`.
3. **Topbar sin pills y badge de turno ilegible:** `Turno #1 Abierto` tiene texto verde oscuro sobre fondo verde muy oscuro (bajo contraste); `Estado /health`, `Atajos ?` y `Plano Nocturno` no tienen formato de pill/botón.
4. **Wrapper externo con borde redundante:** Varias vistas envuelven todo el contenido en una tarjeta grande con borde que desperdicia ancho lateral en `1920x1080`.
5. **Limitación del script crudo de paridad HTML:** Los textos extraídos de `code.html` incluyeron ligaduras de `Material Symbols` (ej. `dark_mode`, `analytics`). El script definitivo que cree `V6-01` (`scripts/visual/paridad-html.mjs`) debe excluir `.material-symbols-outlined` para medir cobertura real.

## Resumen consolidado (15 pantallas)

| Índice | Carpeta | Ruta | Veredicto | Cobertura HTML (cruda) | Hallazgos Alta/Media/Baja |
| :--- | :--- | :--- | :--- | :--- | :--- |
| V6-01 | `acceso_al_sistema_login` | `/login` | No | `1/8` (`12.5%`) | 3 / 1 / 2 |
| V6-02 | `consola_gerencial_admin` | `/admin/panel` | Parcial | `12/37` (`32.4%`) | 3 / 2 / 0 |
| V6-03 | `alertas_operativas_admin` | `/admin/alertas` | No | `3/29` (`10.3%`) | 2 / 2 / 1 |
| V6-04 | `inventario_y_stock_admin` | `/admin/inventario` | Parcial | `10/41` (`24.4%`) | 3 / 2 / 0 |
| V6-05 | `compras_y_proveedores_admin` | `/admin/compras` | No | `4/33` (`12.1%`) | 4 / 0 / 0 |
| V6-06 | `proveedores_admin` | `/admin/proveedores` | No | `4/24` (`16.7%`) | 3 / 0 / 0 |
| V6-07 | `remarcador_de_precios_admin` | `/admin/remarcador` | No | `1/24` (`4.2%`) | 2 / 1 / 1 |
| V6-08 | `c_digos_sku_admin` | `/admin/codigos` | No | `1/24` (`4.2%`) | 3 / 1 / 0 |
| V6-09 | `medios_de_pago_admin` | `/admin/medios-pago` | No | `3/23` (`13.0%`) | 2 / 0 / 0 |
| V6-10 | `backups_3_2_1_admin` | `/admin/backups` | Parcial | `1/23` (`4.3%`) | 2 / 1 / 1 |
| V6-11 | `sistema_y_usuarios_admin` | `/admin/sistema` | No | `3/26` (`11.5%`) | 3 / 0 / 0 |
| V6-12 | `mostrador_pos_caja` | `/pos/panel` | Parcial | `11/39` (`28.2%`) | 2 / 1 / 0 |
| V6-13 | `caja_y_arqueo_ciego_caja` | `/caja/panel` | Parcial | `17/34` (`50.0%`) | 3 / 0 / 1 |
| V6-14 | `cuentas_corrientes_y_clientes_caja` | `/caja/cuentas-corrientes` (+ `/caja/clientes`) | No | `2/31` (`6.5%`) | 3 / 0 / 0 |
| V6-15 | `devoluciones_caja` | `/caja/devoluciones` | No | `2/17` (`11.8%`) | 3 / 0 / 0 |

*(Nota extra `/caja/clientes`: vista `200 OK` con mismos defectos transversales de shell/botones y sin KPIs ni layout split de clientes.)*
