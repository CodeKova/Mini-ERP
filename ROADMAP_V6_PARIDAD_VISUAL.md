# Evolución Visual v6.0 — Paridad 1:1 con Stitch (`ROADMAP_V6_PARIDAD_VISUAL.md`)

> **Documento Fuente de Verdad (Pre-Roadmap & Referencia Viva v6.0)**  
> **Proyecto:** Mini-ERP (`erp-mini`) — Verificación y remediación de paridad visual + HTML 1:1 sobre las 15 pantallas de Stitch  
> **Estado:** `now` (`Active Increment` — 15 specs, una por carpeta Stitch, puertos dedicados `3101`–`3115`)  
> **Metodología:** Unchained (`/spec-roadmap` → `/spec-propose` → `/spec-apply` → confirmación visual del usuario → `/spec-verify` → `/spec-archive`)  
> **Referencias base:** [source_of_truth.md](source_of_truth.md) · [specs-workspace/roadmap.md](specs-workspace/roadmap.md) · [mini_erp_design_system.md](stitch_professional_erp_frontend_interface/mini_erp_design_system.md) · [HALLAZGOS_BASELINE.md](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md) · [PROMPT_AGY_COMPARACION.md](docs/design/stitch-referencias/PROMPT_AGY_COMPARACION.md)

---

## Índice de Referencias por Incremento

| Índice | Change ID | Carpeta Stitch | Ruta | Puerto | Referencia | Baseline | Veredicto baseline | Sección | Horizonte | Dependencias |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| `V6-01` | `ui-paridad-acceso-login` | `acceso_al_sistema_login` | `/login` (pública) | `3101` | [Ref](docs/design/stitch-referencias/acceso_al_sistema_login.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/acceso_al_sistema_login.png) | No (`12.5%`) | [§2.1](#v6-01) | `now` | `ui-stitch-paridad-visual-y-navegacion` (completado) |
| `V6-02` | `ui-paridad-consola-gerencial` | `consola_gerencial_admin` | `/admin/panel` | `3102` | [Ref](docs/design/stitch-referencias/consola_gerencial_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/consola_gerencial_admin.png) | Parcial (`32.4%`) | [§2.2](#v6-02) | `now` | `ui-paridad-acceso-login` |
| `V6-03` | `ui-paridad-alertas-operativas` | `alertas_operativas_admin` | `/admin/alertas` | `3103` | [Ref](docs/design/stitch-referencias/alertas_operativas_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/alertas_operativas_admin.png) | No (`10.3%`) | [§2.3](#v6-03) | `now` | `ui-paridad-acceso-login` |
| `V6-04` | `ui-paridad-inventario-stock` | `inventario_y_stock_admin` | `/admin/inventario` | `3104` | [Ref](docs/design/stitch-referencias/inventario_y_stock_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/inventario_y_stock_admin.png) | Parcial (`24.4%`) | [§2.4](#v6-04) | `now` | `ui-paridad-acceso-login` |
| `V6-05` | `ui-paridad-compras` | `compras_y_proveedores_admin` | `/admin/compras` | `3105` | [Ref](docs/design/stitch-referencias/compras_y_proveedores_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/compras_y_proveedores_admin.png) | No (`12.1%`) | [§2.5](#v6-05) | `now` | `ui-paridad-acceso-login` |
| `V6-06` | `ui-paridad-proveedores` | `proveedores_admin` | `/admin/proveedores` | `3106` | [Ref](docs/design/stitch-referencias/proveedores_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/proveedores_admin.png) | No (`16.7%`) | [§2.6](#v6-06) | `now` | `ui-paridad-acceso-login` |
| `V6-07` | `ui-paridad-remarcador-precios` | `remarcador_de_precios_admin` | `/admin/remarcador` | `3107` | [Ref](docs/design/stitch-referencias/remarcador_de_precios_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/remarcador_de_precios_admin.png) | No (`4.2%`) | [§2.7](#v6-07) | `now` | `ui-paridad-acceso-login` |
| `V6-08` | `ui-paridad-codigos-sku` | `c_digos_sku_admin` | `/admin/codigos` | `3108` | [Ref](docs/design/stitch-referencias/c_digos_sku_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/c_digos_sku_admin.png) | No (`4.2%`) | [§2.8](#v6-08) | `now` | `ui-paridad-acceso-login` |
| `V6-09` | `ui-paridad-medios-pago` | `medios_de_pago_admin` | `/admin/medios-pago` | `3109` | [Ref](docs/design/stitch-referencias/medios_de_pago_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/medios_de_pago_admin.png) | No (`13.0%`) | [§2.9](#v6-09) | `now` | `ui-paridad-acceso-login` |
| `V6-10` | `ui-paridad-backups-3-2-1` | `backups_3_2_1_admin` | `/admin/backups` | `3110` | [Ref](docs/design/stitch-referencias/backups_3_2_1_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/backups_3_2_1_admin.png) | Parcial (`4.3%`) | [§2.10](#v6-10) | `now` | `ui-paridad-acceso-login` |
| `V6-11` | `ui-paridad-sistema-usuarios` | `sistema_y_usuarios_admin` | `/admin/sistema` | `3111` | [Ref](docs/design/stitch-referencias/sistema_y_usuarios_admin.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/sistema_y_usuarios_admin.png) | No (`11.5%`) | [§2.11](#v6-11) | `now` | `ui-paridad-acceso-login` |
| `V6-12` | `ui-paridad-mostrador-pos` | `mostrador_pos_caja` | `/pos/panel` | `3112` | [Ref](docs/design/stitch-referencias/mostrador_pos_caja.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/mostrador_pos_caja.png) | Parcial (`28.2%`) | [§2.12](#v6-12) | `now` | `ui-paridad-acceso-login` |
| `V6-13` | `ui-paridad-caja-arqueo-ciego` | `caja_y_arqueo_ciego_caja` | `/caja/panel` | `3113` | [Ref](docs/design/stitch-referencias/caja_y_arqueo_ciego_caja.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/caja_y_arqueo_ciego_caja.png) | Parcial (`50.0%`) | [§2.13](#v6-13) | `now` | `ui-paridad-acceso-login` |
| `V6-14` | `ui-paridad-cuentas-corrientes-clientes` | `cuentas_corrientes_y_clientes_caja` | `/caja/cuentas-corrientes` (+ `/caja/clientes`) | `3114` | [Ref](docs/design/stitch-referencias/cuentas_corrientes_y_clientes_caja.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/cuentas_corrientes_y_clientes_caja.png) | No (`6.5%`) | [§2.14](#v6-14) | `now` | `ui-paridad-acceso-login` |
| `V6-15` | `ui-paridad-devoluciones` | `devoluciones_caja` | `/caja/devoluciones` | `3115` | [Ref](docs/design/stitch-referencias/devoluciones_caja.png) | [Hoy](docs/design/stitch-referencias/baseline-actual/devoluciones_caja.png) | No (`11.8%`) | [§2.15](#v6-15) | `now` | `ui-paridad-acceso-login` |

> **Nota sobre la carpeta Stitch local:** `stitch_professional_erp_frontend_interface/` está ignorada por `.gitignore`. Las capturas `referencia-1920x1080.png` están guardadas al mismo nivel que cada `code.html`, y su espejo versionado reside en `docs/design/stitch-referencias/<carpeta>.png`. Las capturas de la UI actual antes de remediar (baseline) están en `docs/design/stitch-referencias/baseline-actual/`.

---

## 1. Protocolo Común de Verificación Visual y Paridad HTML 1:1

Toda spec `V6-01`..`V6-15` DEBE cumplir **dos paridades obligatorias** para aprobar `/spec-verify` y `/spec-archive`:

### 1.1 Doble Compuerta de Paridad (Fail-Closed)

1. **(a) Paridad HTML con `code.html`:**
   - La plantilla MiniJinja replica la estructura semántica de `stitch_professional_erp_frontend_interface/<carpeta>/code.html`: mismos landmarks, secciones, encabezados, columnas de tabla, controles principales y orden visual.
   - Cobertura textual estructural del **100%** medida por el script `scripts/visual/paridad-html.mjs` sobre `h1,h2,h3,th,label,button,nav a` (**excluyendo** ligaduras `.material-symbols-outlined`), salvo excepciones explícitas y justificadas en `specs-workspace/changes/<id>/evidencia/paridad.md`.
   - **Cero CDNs externos:** Tailwind compilado offline en `static/stitch.css` (`npm run build:css`) e íconos como SVG inline o recursos locales.

2. **(b) Auditoría visual forense con `agy` CLI (Antigravity CLI):**
   - Toda comparación visual 1:1 (diagnóstico inicial en `/spec-apply`, recaptura tras los cambios y verificación en `/spec-verify`) ejecuta obligatoriamente **`agy` CLI** (`agy --print --output-format text --disable-slash-commands --mode plan --add-dir "<directorio_de_la_pagina>"`) con el sub-prompt forense de **7 secciones obligatorias** definido en [PROMPT_AGY_COMPARACION.md](docs/design/stitch-referencias/PROMPT_AGY_COMPARACION.md).
   - El reporte generado se guarda como `auditoria-visual-agy.md` al mismo nivel que `actual-1920x1080.png` y `referencia-1920x1080.png`, y se espeja en `specs-workspace/changes/<id>/evidencia/auditoria-visual-agy.md`.
   - Requiere sesión activa (`agy login`).

3. **(c) Paridad visual real confirmada por el usuario:**
   - La **última tarea de `/spec-apply`** (antes de pasar a `/spec-verify`) DEBE levantar el Mini-ERP con el binario recompilado en `http://127.0.0.1:<puerto><ruta>`, dejarlo corriendo como daemon e informar al usuario la URL, el usuario (`admin`) y la contraseña de la copia de prueba (`Paridad-Visual-1920`).
   - El usuario revisa la UI real contra `referencia-1920x1080.png` y `actual-1920x1080.png`.
   - Su **confirmación explícita (fecha y texto literal)** DEBE registrarse en `specs-workspace/changes/<id>/evidencia/paridad.md`.
   - **`/spec-verify` y `/spec-archive` son *fail-closed*** si falta esa confirmación. Bajo `/spec-autoroadmap`, el piloto de la spec queda en pausa hasta recibirla.

### 1.2 Entorno Baseline ("Antes")

- **URL viva:** `http://127.0.0.1:3100` (copia aislada en `data/visual/_baseline/erp-mini.db` obtenida vía `erp-mini backup`; `data/erp-mini.db` real y sus API tokens MCP no se tocan).
- **Credenciales (solo en la copia baseline):** `admin` / `Paridad-Visual-1920`.
- **Evidencia baseline:** [HALLAZGOS_BASELINE.md](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md) y capturas en `docs/design/stitch-referencias/baseline-actual/`.

### 1.3 Herramienta Compartida (creada por `V6-01`, reutilizada por `V6-02`..`V6-15`)

- `package.json`: agregar `playwright-core` como `devDependency` (sin descargar navegadores; usa `channel: 'msedge'`).
- `scripts/visual/preparar-entorno.ps1 -SpecId <id> -Puerto <p>`:
  1. Ejecuta `cargo build`.
  2. Toma snapshot consistente con `erp-mini backup --dir data/visual/<id>/snap` sobre la DB principal y copia el `.db` más nuevo a `data/visual/<id>/erp-mini.db` (**nunca** modifica `data/erp-mini.db`).
  3. Ejecuta `erp-mini reset-admin --username admin --password Paridad-Visual-1920` con `ERP_DB_PATH=data/visual/<id>/erp-mini.db`.
  4. Copia `target/debug/erp-mini.exe` a `data/visual/<id>/bin/erp-mini.exe` (para no bloquear futuros `cargo build`/`cargo test` en Windows).
  5. Lanza `serve` con `ERP_BIND_ADDR=127.0.0.1:<p>`, `ERP_DB_PATH=data/visual/<id>/erp-mini.db` y `ERP_BACKUP_DIR=data/visual/<id>/backups` (cwd = raíz del repo) y espera `200 OK` en `/health`.
- `scripts/visual/capture-ui.mjs --base http://127.0.0.1:<p> --ruta <ruta> --out <png> [--anon]`:
  - `playwright-core` (`channel: 'msedge'`, headless), viewport `1920x1080`, `deviceScaleFactor: 1`, `colorScheme: 'dark'` (**Plano Nocturno**).
  - Login real por `/login` (salvo `--anon`), espera `load` + `1500 ms` (evitar `networkidle` por SSE en vistas de caja) y captura solo el viewport (`fullPage: false`).
- `scripts/visual/paridad-html.mjs --ref <code.html> --url http://127.0.0.1:<p><ruta> [--anon] --out <json>`:
  - Extrae textos únicos de `h1,h2,h3,th,label,button,nav a` **excluyendo `.material-symbols-outlined`** y reporta `total`, `presentes`, `cobertura_pct` y `faltantes`.
- `scripts/visual/comparar-agy.ps1 -Carpeta <carpeta> | -Todas [-Reporte auditoria-visual-agy.md]`:
  - Valida `agy --help` y sesión activa (falla explícitamente pidiendo `agy login` si no está autenticado).
  - Descubre pares `actual*` ↔ `referencia*` respetando resolución (`actual-1920x1080.png` ↔ `referencia-1920x1080.png`) y reporta huérfanas como `OMITIDA (par incompleto)`.
  - Invoca `agy --print --output-format text --disable-slash-commands --mode plan --add-dir <carpeta>` con el sub-prompt forense de **7 secciones obligatorias** de [PROMPT_AGY_COMPARACION.md](docs/design/stitch-referencias/PROMPT_AGY_COMPARACION.md) y rutas absolutas.
  - Limpia códigos ANSI/ruido de CLI para que el archivo comience en `# `, guarda `<carpeta>/auditoria-visual-agy.md`, verifica las 7 secciones obligatorias (1 reintento si falla o queda incompleto) y emite la tabla resumen de auditoría.

### 1.4 Evidencia y Diferencias Aceptadas

- **Evidencia por spec:** `specs-workspace/changes/<id>/evidencia/actual-1920x1080.png` (versionada), `specs-workspace/changes/<id>/evidencia/auditoria-visual-agy.md` (espejo del reporte forense generado por `agy` CLI junto a las capturas) y `specs-workspace/changes/<id>/evidencia/paridad.md` (tabla `| Zona | Referencia | Actual | Acción | Estado |`, salida de `paridad-html.mjs` y registro de confirmación del usuario). Se copian también `actual-1920x1080.png` y `auditoria-visual-agy.md` en `stitch_professional_erp_frontend_interface/<carpeta>/`.
- **Diferencias aceptadas (no penalizan):**
  - Datos reales de la DB frente a datos mock de Stitch.
  - Fechas, horas y latencias dinámicas.
  - Enlace RBAC `Volver a Consola Admin` en vistas de caja (capturadas como `ADMIN`).
  - Funcionalidades fuera de alcance según `source_of_truth.md` o prohibidas por seguridad (p. ej. cero credenciales precargadas en `/login`, `synchronous = FULL` real en `/admin/sistema`).
- **Prohibiciones:** cero CDNs externos, cero datos o botones falsos sin respaldo funcional real, cero modificaciones sobre `data/erp-mini.db`.
- **Tema:** **Plano Nocturno** (default) en ambas capturas.

### 1.5 Compuertas de `/spec-verify`

- Recaptura independiente en el mismo puerto `<p>` y comparación visual forense 1:1 ejecutando `scripts/visual/comparar-agy.ps1 -Carpeta <carpeta>` contra `referencia-1920x1080.png` (reporte `auditoria-visual-agy.md` con las 7 secciones obligatorias, sin brechas críticas pendientes).
- Salida de `scripts/visual/paridad-html.mjs` con `100%` (o excepciones justificadas en `evidencia/paridad.md`).
- Confirmación explícita del usuario registrada en `evidencia/paridad.md`.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` y `npx unchained check-invariants` en verde.

---

## 2. Especificación por Incremento (`Active Increment`)

> **Regla transversal:** todas las specs `V6-01`..`V6-15` ejecutan la comparación visual forense con **`agy` CLI** (`scripts/visual/comparar-agy.ps1 -Carpeta <carpeta>`) generando `auditoria-visual-agy.md` junto a las imágenes y espejándolo en `specs-workspace/changes/<id>/evidencia/auditoria-visual-agy.md` conforme a [PROMPT_AGY_COMPARACION.md](docs/design/stitch-referencias/PROMPT_AGY_COMPARACION.md).

<a id="v6-01"></a>
### 2.1 Acceso al Sistema / Login (`ui-paridad-acceso-login`)

- **Índice:** `V6-01` · **Horizonte:** `now` · **Puerto:** `3101` · **Rol de captura:** Pública (`--anon`)
- **Carpeta Stitch:** `acceso_al_sistema_login` · **Ruta:** `/login` · **Plantillas:** `templates/login.html` (+ corrección global `assets/stitch.input.css` → `static/stitch.css`)
- **Referencias:** `stitch_professional_erp_frontend_interface/acceso_al_sistema_login/{code.html,referencia-1920x1080.png}` · [Ref](docs/design/stitch-referencias/acceso_al_sistema_login.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/acceso_al_sistema_login.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-01-acceso_al_sistema_login--login)
- **Dependencias:** `ui-stitch-paridad-visual-y-navegacion` (completado)
- **Resumen baseline:** Veredicto **No** (`1/8`, `12.5%` crudo). Hallazgos Alta: topbar sin pills/indicador `/health`, layout en split de 2 tarjetas en lugar de tarjeta única centrada, botones `Ingresar` y `Mostrar` sin fondo ni borde (bug global `.btn`).
- **Criterios de aceptación:**
  - Crear la herramienta compartida (`playwright-core` en `package.json`, `scripts/visual/preparar-entorno.ps1`, `scripts/visual/capture-ui.mjs`, `scripts/visual/paridad-html.mjs`, `scripts/visual/comparar-agy.ps1`) y documentar su uso en `README.md`.
  - Corregir y recompilar estilos globales `.btn` / `.btn--cobalt`, pills de topbar y contraste de badges en `assets/stitch.input.css` → `static/stitch.css` (`npm run build:css`).
  - Alinear `templates/login.html` a la **tarjeta única centrada** de Stitch con labels/hints (`Usuario o legajo`, `Contraseña o PIN`, `Sesión local 12h`), íconos SVG inline offline, toggle dentro del input y footer en dos extremos (**sin** credenciales precargadas).
  - Verificar paridad HTML (`paridad-html.mjs`), paridad visual en `127.0.0.1:3101/login` y registrar confirmación explícita del usuario.

<a id="v6-02"></a>
### 2.2 Consola Gerencial Admin (`ui-paridad-consola-gerencial`)

- **Índice:** `V6-02` · **Horizonte:** `now` · **Puerto:** `3102` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `consola_gerencial_admin` · **Ruta:** `/admin/panel` · **Plantillas:** `templates/admin/dashboard.html`, `templates/admin/dashboard_kpis.html`, `templates/layouts/admin.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/consola_gerencial_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/consola_gerencial_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-02-consola_gerencial_admin--adminpanel)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **Parcial** (`12/37`, `32.4%` crudo). Hallazgos Alta: alineación derecha del sidebar y `Cerrar sesión` plano, contraste ilegible de `Turno #1 Abierto` en topbar, y falta de los 3 paneles inferiores (`Conciliación por medio de pago`, `Alertas accionables`, `Respaldo 3-2-1 (GFS)`).
- **Criterios de aceptación:**
  - Corregir `layouts/admin.html`: ítems alineados a la izquierda junto al ícono, secciones `ADMINISTRACIÓN` / `OPERACIÓN`, footer de sesión con botón ícono logout y pills legibles en topbar.
  - Agregar badges tonales en las 6 tarjetas KPI (`tabular-nums`) y remover wrapper con borde redundante.
  - Implementar grilla inferior 2 columnas con `Conciliación por medio de pago` (+ `Exportar CSV` si aplica), `Alertas accionables` (+ `Ver todas`) y estado real de `Respaldo 3-2-1 (GFS)`.
  - Paridad HTML + servidor en `127.0.0.1:3102/admin/panel` + confirmación del usuario.

<a id="v6-03"></a>
### 2.3 Alertas Operativas Admin (`ui-paridad-alertas-operativas`)

- **Índice:** `V6-03` · **Horizonte:** `now` · **Puerto:** `3103` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `alertas_operativas_admin` · **Ruta:** `/admin/alertas` · **Plantillas:** `templates/admin/alertas.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/alertas_operativas_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/alertas_operativas_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-03-alertas_operativas_admin--adminalertas)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`3/29`, `10.3%` crudo). Hallazgos Alta: shell admin transversal y 4 tablas separadas en vez de una tabla única priorizada (`SEVERIDAD`, `CATEGORÍA`, `DETALLE OPERATIVO`, `DETECTADA`, `ACCIÓN`). Nota: se observó `131 ms` en la consulta real con 80k productos.
- **Criterios de aceptación:**
  - Consolidar el listado en tabla priorizada con columnas `SEVERIDAD`, `CATEGORÍA`, `DETALLE OPERATIVO`, `DETECTADA`, `ACCIÓN` y badges tonales (`Crítica`/`Media`).
  - Unificar filtros en un segmented control con contadores y estilizar botón de acción superior.
  - Paridad HTML + servidor en `127.0.0.1:3103/admin/alertas` + confirmación del usuario.

<a id="v6-04"></a>
### 2.4 Inventario y Stock Admin (`ui-paridad-inventario-stock`)

- **Índice:** `V6-04` · **Horizonte:** `now` · **Puerto:** `3104` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `inventario_y_stock_admin` · **Ruta:** `/admin/inventario` · **Plantillas:** `templates/admin/inventario.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/inventario_y_stock_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/inventario_y_stock_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-04-inventario_y_stock_admin--admininventario)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **Parcial** (`10/41`, `24.4%` crudo). Hallazgos Alta: CTA `Ajuste manual` como texto plano, botón `Ajustar` recortado y divergencia en columnas/badges de estado (`NORMAL` muy claro).
- **Criterios de aceptación:**
  - Estilizar CTAs superiores, botón `Ajustar` y badges de estado (`Crítico`, `Activo`, `Sin rotación`) con contraste AA.
  - Alinear barra de búsqueda/filtros compacta y KPIs con badges tonales preservando `Mili-unidad` reales.
  - Paridad HTML + servidor en `127.0.0.1:3104/admin/inventario` + confirmación del usuario.

<a id="v6-05"></a>
### 2.5 Compras y Proveedores Admin (`ui-paridad-compras`)

- **Índice:** `V6-05` · **Horizonte:** `now` · **Puerto:** `3105` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `compras_y_proveedores_admin` · **Ruta:** `/admin/compras` · **Plantillas:** `templates/admin/compras.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/compras_y_proveedores_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/compras_y_proveedores_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-05-compras_y_proveedores_admin--admincompras)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`4/33`, `12.1%` crudo). Hallazgos Alta: faltan CTAs/3 KPIs, formulario abierto inline sin grilla 2 columnas ni `Comparador por Costo Aterrizado`, botones recortados o sin fondo.
- **Criterios de aceptación:**
  - Incorporar cabecera `Compras y Proveedores` con CTAs y 3 KPIs (`Compras del mes`, `Deuda a proveedores`, `Proveedores activos`).
  - Organizar grilla 2 columnas: `Últimas facturas de compra` (con filtros) + `Comparador por Costo Aterrizado`, abriendo el alta de factura en `<dialog>`.
  - Restaurar estilo `.btn` de todos los controles y acciones.
  - Paridad HTML + servidor en `127.0.0.1:3105/admin/compras` + confirmación del usuario.

<a id="v6-06"></a>
### 2.6 Proveedores Admin (`ui-paridad-proveedores`)

- **Índice:** `V6-06` · **Horizonte:** `now` · **Puerto:** `3106` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `proveedores_admin` · **Ruta:** `/admin/proveedores` · **Plantillas:** `templates/admin/proveedores.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/proveedores_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/proveedores_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-06-proveedores_admin--adminproveedores)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`4/24`, `16.7%` crudo). Hallazgos Alta: columna única apilada en vez de grilla 2 columnas (tabla + ficha detalle), botones sin estilo y `Buscar` recortado.
- **Criterios de aceptación:**
  - Migrar a grilla 2 columnas: buscador + tabla compacta a la izquierda; tarjeta de detalle del proveedor seleccionado a la derecha.
  - Preservar asignación rápida USB HID y comparador en secciones/diálogos limpios con botones `.btn` estilizados.
  - Paridad HTML + servidor en `127.0.0.1:3106/admin/proveedores` + confirmación del usuario.

<a id="v6-07"></a>
### 2.7 Remarcador de Precios Admin (`ui-paridad-remarcador-precios`)

- **Índice:** `V6-07` · **Horizonte:** `now` · **Puerto:** `3107` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `remarcador_de_precios_admin` · **Ruta:** `/admin/remarcador` · **Plantillas:** `templates/admin/remarcador.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/remarcador_de_precios_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/remarcador_de_precios_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-07-remarcador_de_precios_admin--adminremarcador)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`1/24`, `4.2%` crudo). Hallazgos Alta: CTA `Previsualizar` sin fondo ni borde, barra superior distinta y shell admin transversal.
- **Criterios de aceptación:**
  - Compactar barra de parámetros (`ALCANCE`, `AJUSTE PORCENTUAL (%)`, `REGLA DE REDONDEO`) + CTA primario estilizado.
  - Alinear tabla de vista previa (`SKU / PRODUCTO`, `COSTO`, `ACTUAL`, `NUEVO`, `MARGEN`) en `tabular-nums`, manteniendo historial real en bloque secundario.
  - Paridad HTML + servidor en `127.0.0.1:3107/admin/remarcador` + confirmación del usuario.

<a id="v6-08"></a>
### 2.8 Códigos & SKU Admin (`ui-paridad-codigos-sku`)

- **Índice:** `V6-08` · **Horizonte:** `now` · **Puerto:** `3108` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `c_digos_sku_admin` · **Ruta:** `/admin/codigos` · **Plantillas:** `templates/admin/codigos.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/c_digos_sku_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/c_digos_sku_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-08-c_digos_sku_admin--admincodigos)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`1/24`, `4.2%` crudo). Hallazgos Alta: layout diverge completamente (tabla gigante de filas altas con formularios inline vs. generador/cola en 2 columnas), botones sin estilo y `Buscar` recortado.
- **Criterios de aceptación:**
  - Compactar filas de catálogo moviendo edición/asociación de códigos a `<dialog>` y restaurando estilos `.btn`.
  - Integrar estructura visual de 2 zonas alineada a Stitch preservando gestión real de múltiples códigos SKU/EAN-13 (y justificar en `evidencia/paridad.md` el alcance `@media print` sin ESC/POS directo).
  - Paridad HTML + servidor en `127.0.0.1:3108/admin/codigos` + confirmación del usuario.

<a id="v6-09"></a>
### 2.9 Medios de Pago Admin (`ui-paridad-medios-pago`)

- **Índice:** `V6-09` · **Horizonte:** `now` · **Puerto:** `3109` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `medios_de_pago_admin` · **Ruta:** `/admin/medios-pago` · **Plantillas:** `templates/admin/medios_pago.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/medios_de_pago_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/medios_de_pago_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-09-medios_de_pago_admin--adminmedios-pago)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`3/23`, `13.0%` crudo). Hallazgos Alta: **bug grave de layout** (formulario apilado verticalmente dentro de la 2ª celda de cada `<tr>`, checkboxes enormes, `Guardar` y `Nuevo medio de pago` sin estilo).
- **Criterios de aceptación:**
  - Reescribir la tabla para mostrar **una fila horizontal compacta por medio** con columnas alineadas (`MEDIO DE PAGO`, `ACREDITACIÓN`, `RECARGO (BP)`, `EJEMPLO $ 10.000`, `ESTADO POS`), checkboxes proporcionales y CTAs `.btn` estilizados.
  - Conservar aviso legal Ley 25.065 con estética tonal compacta.
  - Paridad HTML + servidor en `127.0.0.1:3109/admin/medios-pago` + confirmación del usuario.

<a id="v6-10"></a>
### 2.10 Backups 3-2-1 Admin (`ui-paridad-backups-3-2-1`)

- **Índice:** `V6-10` · **Horizonte:** `now` · **Puerto:** `3110` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `backups_3_2_1_admin` · **Ruta:** `/admin/backups` · **Plantillas:** `templates/admin/backups.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/backups_3_2_1_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/backups_3_2_1_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-10-backups_3_2_1_admin--adminbackups)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **Parcial** (`1/23`, `4.3%` crudo). Hallazgos Alta: CTA `Ejecutar Backup 3-2-1 ahora` como texto plano sin fondo ni borde y shell admin transversal.
- **Criterios de aceptación:**
  - Estilizar CTA primario con `.btn--cobalt` e ícono SVG inline.
  - Agregar badges tonales de estado real en las 3 tarjetas KPI (`Integridad SQLite`, `Copia USB externa`, `Rotación GFS`) y mejorar formato de tamaño en la tabla.
  - Paridad HTML + servidor en `127.0.0.1:3110/admin/backups` + confirmación del usuario.

<a id="v6-11"></a>
### 2.11 Sistema y Usuarios Admin (`ui-paridad-sistema-usuarios`)

- **Índice:** `V6-11` · **Horizonte:** `now` · **Puerto:** `3111` · **Rol de captura:** `ADMIN`
- **Carpeta Stitch:** `sistema_y_usuarios_admin` · **Ruta:** `/admin/sistema` · **Plantillas:** `templates/admin/sistema.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/sistema_y_usuarios_admin.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/sistema_y_usuarios_admin.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-11-sistema_y_usuarios_admin--adminsistema)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`3/26`, `11.5%` crudo). Hallazgos Alta: `Operadores CAJA` queda empujado fuera del fold por las 7 tarjetas de invariantes y la tabla de variables; CTA `Nuevo operador CAJA` sin estilo.
- **Criterios de aceptación:**
  - Priorizar arriba del fold la grilla 2 columnas (`Operadores` + `Parámetros LAN y Motor` con diagnóstico `/health`) y ubicar invariantes/variables en bloque inferior limpio.
  - Preservar valor real `synchronous = FULL` (`INV-DB-01`).
  - Paridad HTML + servidor en `127.0.0.1:3111/admin/sistema` + confirmación del usuario.

<a id="v6-12"></a>
### 2.12 Mostrador POS Caja (`ui-paridad-mostrador-pos`)

- **Índice:** `V6-12` · **Horizonte:** `now` · **Puerto:** `3112` · **Rol de captura:** `ADMIN` (enlace RBAC `Volver a Consola Admin` aceptado)
- **Carpeta Stitch:** `mostrador_pos_caja` · **Ruta:** `/pos/panel` · **Plantillas:** `templates/pos/panel.html`, `templates/layouts/caja.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/mostrador_pos_caja.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/mostrador_pos_caja.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-12-mostrador_pos_caja--pospanel)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **Parcial** (`11/39`, `28.2%` crudo). Hallazgos Alta: banner `Editando Pedido POS` visible sin estar editando, `Turno #1 Abierto` ilegible, `Confirmar Cobro (F4)` y `Enviar a Cola (F6)` sin fondo ni borde.
- **Criterios de aceptación:**
  - Corregir `layouts/caja.html` (alineación sidebar, pills de topbar, badge de turno legible, logout con botón ícono).
  - Ocultar banner de edición cuando no haya pedido tomado.
  - Restaurar CTAs full-width en panel derecho, lista limpia de medios de pago y chips de pago rápido (`Exacto`, `$ 30k`, `$ 40k`, `$ 50k`).
  - Paridad HTML + servidor en `127.0.0.1:3112/pos/panel` + confirmación del usuario.

<a id="v6-13"></a>
### 2.13 Caja y Arqueo Ciego (`ui-paridad-caja-arqueo-ciego`)

- **Índice:** `V6-13` · **Horizonte:** `now` · **Puerto:** `3113` · **Rol de captura:** `ADMIN` (enlace RBAC `Volver a Consola Admin` aceptado)
- **Carpeta Stitch:** `caja_y_arqueo_ciego_caja` · **Ruta:** `/caja/panel` · **Plantillas:** `templates/caja/panel.html`, `templates/caja/arqueo_ciego.html`, `templates/caja/arqueo.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/caja_y_arqueo_ciego_caja.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/caja_y_arqueo_ciego_caja.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-13-caja_y_arqueo_ciego_caja--cajapanel)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **Parcial** (`17/34`, `50.0%` crudo — la más cercana a Stitch). Hallazgos Alta: layout apilado en vez de grilla 2 columnas (`Cola` + `Movimiento` | `Arqueo Ciego`), botones `Registrar Movimiento` y `Cerrar Turno (Arqueo Ciego) (F8)` sin estilo.
- **Criterios de aceptación:**
  - Asegurar que exista un `Turno de Caja` abierto en la copia de DB (por UI/HTTP antes de capturar).
  - Reordenar en grilla 2 columnas (`Cola de pedidos POS` + `Movimiento manual` a la izquierda; `Arqueo Ciego (Cierre)` con grilla 2×4 de denominaciones a la derecha).
  - Restaurar estilos `.btn` en todos los botones y mantener estricto ocultamiento de `saldo_teorico` / `diferencia` para `CAJA`.
  - Paridad HTML + servidor en `127.0.0.1:3113/caja/panel` + confirmación del usuario.

<a id="v6-14"></a>
### 2.14 Cuentas Corrientes y Clientes (`ui-paridad-cuentas-corrientes-clientes`)

- **Índice:** `V6-14` · **Horizonte:** `now` · **Puerto:** `3114` · **Rol de captura:** `ADMIN` (enlace RBAC `Volver a Consola Admin` aceptado)
- **Carpeta Stitch:** `cuentas_corrientes_y_clientes_caja` · **Ruta:** `/caja/cuentas-corrientes` (+ `/caja/clientes`) · **Plantillas:** `templates/caja/cuentas_corrientes.html`, `templates/caja/clientes.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/cuentas_corrientes_y_clientes_caja.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/cuentas_corrientes_y_clientes_caja.png) · [Baseline clientes](docs/design/stitch-referencias/baseline-actual/cuentas_corrientes_y_clientes_caja-clientes.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-14-cuentas_corrientes_y_clientes_caja--cajacuentas-corrientes--cajaclientes)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`2/31`, `6.5%` crudo). Hallazgos Alta: faltan CTA `+ Nuevo cliente`, 3 KPIs (`Saldo total a cobrar`, `Vencido > 30 días`, `Cobrado hoy en CC`), buscador/tabs y panel derecho de cobro rápido.
- **Criterios de aceptación:**
  - Implementar cabecera con CTA `+ Nuevo cliente` y 3 KPIs reales del ledger.
  - Migrar a grilla 2 columnas: buscador + tabs + tabla a la izquierda; tarjeta de cobro rápido (`Saldo exigible`, chips `Total`/`50%`/`$ 20k`, `Medio de pago`, `Registrar Cobro (F4)`, `Últimos movimientos`) a la derecha.
  - Alinear estéticamente `/caja/clientes` con el mismo lenguaje visual.
  - Paridad HTML + servidor en `127.0.0.1:3114/caja/cuentas-corrientes` + confirmación del usuario.

<a id="v6-15"></a>
### 2.15 Devoluciones Caja (`ui-paridad-devoluciones`)

- **Índice:** `V6-15` · **Horizonte:** `now` · **Puerto:** `3115` · **Rol de captura:** `ADMIN` (enlace RBAC `Volver a Consola Admin` aceptado)
- **Carpeta Stitch:** `devoluciones_caja` · **Ruta:** `/caja/devoluciones` · **Plantillas:** `templates/caja/devoluciones.html`
- **Referencias:** [Ref](docs/design/stitch-referencias/devoluciones_caja.png) · [Baseline](docs/design/stitch-referencias/baseline-actual/devoluciones_caja.png) · [Hallazgos](docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-15-devoluciones_caja--cajadevoluciones)
- **Dependencias:** `ui-paridad-acceso-login`
- **Resumen baseline:** Veredicto **No** (`2/17`, `11.8%` crudo). Hallazgos Alta: columna única apilada en vez de grilla 2 columnas, inputs `Producto ID`/`Cantidad` con fondo gris discordante y botones sin fondo ni borde.
- **Criterios de aceptación:**
  - Reestructurar en grilla 2 columnas: búsqueda de ticket + tabla con checkboxes a la izquierda; tarjeta `Nota de Crédito / Reintegro` (`Motivo`, `Modalidad`, `Total a reintegrar`, CTA `Emitir Devolución (F4)`) a la derecha.
  - Corregir estilos de inputs oscuros y botones `.btn--cobalt`.
  - Paridad HTML + servidor en `127.0.0.1:3115/caja/devoluciones` + confirmación del usuario.

---

## 3. Definition of Done Común (v6.0)

- [ ] `preparar-entorno.ps1 -SpecId <id> -Puerto <p>` ejecuta sobre copia aislada (`data/visual/<id>/erp-mini.db`) sin tocar `data/erp-mini.db`.
- [ ] `static/stitch.css` recompilado offline con `npm run build:css` y cero referencias a CDNs externos.
- [ ] `evidencia/actual-1920x1080.png` versionada y copiada a `stitch_professional_erp_frontend_interface/<carpeta>/actual-1920x1080.png`.
- [ ] Sintaxis real de `agy` validada (`agy --help`), `auditoria-visual-agy.md` generado junto a las imágenes sin logs de CLI y con las 7 secciones obligatorias, y copia versionada en `evidencia/auditoria-visual-agy.md`.
- [ ] `scripts/visual/paridad-html.mjs` en `100%` (o excepciones explícitas justificadas en `evidencia/paridad.md`).
- [ ] Tabla `| Zona | Referencia | Actual | Acción | Estado |` completa en `evidencia/paridad.md`.
- [ ] Mini-ERP levantado en `http://127.0.0.1:<p><ruta>` al cerrar `/spec-apply` con credenciales de prueba informadas al usuario.
- [ ] Confirmación explícita del usuario (fecha y texto) registrada en `evidencia/paridad.md` antes de aprobar `/spec-verify` y `/spec-archive`.
- [ ] `cargo test`, `cargo clippy --all-targets -- -D warnings` y `npx unchained check-invariants` en verde.
