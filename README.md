# Mini-ERP (`erp-mini`)

Sistema de gestión comercial y punto de venta (**monolito local offline-first sobre red LAN**) pensado para comercios minoristas, ferreterías, almacenes y distribuidoras en Argentina y Latinoamérica que operan en hardware económico (desde 4 GB de RAM).

La referencia funcional y arquitectónica canónica está en [source_of_truth.md](source_of_truth.md), el historial de versiones en [CHANGELOG.md](CHANGELOG.md), el roadmap de incrementos en [specs-workspace/roadmap.md](specs-workspace/roadmap.md) y la guía operativa en [AGENTS.md](AGENTS.md).

---

## Stack Técnico

- **Backend & CLI:** Rust (edition 2021) + `tokio` + `tokio-stream` (SSE) + `axum` `0.8` + `clap` `4`
- **Plantillas & Frontend:** `minijinja` `2` + **HTMX `2.0.4` local** ([static/htmx.min.js](static/htmx.min.js), sin CDN externo) + Islas JS Vanilla ([static/pedidos-pos.js](static/pedidos-pos.js) con *heartbeat* y SSE controlado por `Page Visibility API`, [static/compras.js](static/compras.js) con caché en `localStorage`, [static/busqueda-hid.js](static/busqueda-hid.js) para búsqueda FTS5, atajos y lector USB HID, [static/ui-shortcuts.js](static/ui-shortcuts.js) para mapa `keyboard-first` inmune al lector HID, y [static/devoluciones.js](static/devoluciones.js) para el circuito interactivo de `Devolución`)
- **Persistencia:** SQLite ≥ 3.51.3 (`rusqlite` `0.43` `bundled` con `FTS5` + `r2d2_sqlite`)
- **Aritmética exacta:** Enteros `i64` (`Centavos`, `BasisPoints`, `MiliUnidades`) + `rust_decimal` con redondeo Half-Up (`MidpointAwayFromZero`)
- **Seguridad:** `argon2` (`Argon2id`) + `sha2` para tokens de sesión en servidor + RBAC (`ADMIN`, `CAJA`)
- **BDD & Calidad:** `cucumber` `0.23` (`tests/bdd.rs` sobre disco real con `tempfile::TempDir`) + `cargo clippy` + `npx unchained`

---

## Estado Actual del Proyecto

- **`core-bootstrap-sqlite` (Completado y archivado):**
  - Arranque *fail-fast* de SQLite (`>= 3.51.3`, `FTS5`, `PRAGMA journal_mode = WAL`, `PRAGMA synchronous = FULL`, `PRAGMA foreign_keys = ON`).
  - Escritor único serializado (`BEGIN IMMEDIATE`) separado del pool de lectura (`PRAGMA query_only = ON`) con respuesta `503` recuperable ante contención.
  - Migración idempotente v1 ([migrations/0001_init.sql](migrations/0001_init.sql)) con `schema_migrations`, 27 tablas/objetos de negocio y `productos_fts` (trigram).
  - Módulo monetario exacto sin `f32`/`f64` ([src/domain/money.rs](src/domain/money.rs)).
  - Autenticación Argon2id, sesiones en servidor con cookie `HttpOnly; SameSite=Lax`, RBAC y subcomando `erp-mini reset-admin`.
  - Especificaciones vivas en [specs-workspace/specs/](specs-workspace/specs/).
- **`caja-turnos-y-ventas` (Completado y archivado):**
  - Apertura de `Turno de Caja` único por usuario, ingresos/egresos manuales, `Arqueo Ciego` y cierre con tolerancia e historial.
  - Ventas atómicas con pagos combinados, recargos por cuotas en `Basis Points`, descuentos con `PIN` supervisor (`Argon2id`), `idempotency_key`, descuento de stock (permitiendo stock negativo alertado) y emisión de `Documento Interno`.
- **`pedidos-pos-a-caja` (Completado y archivado):**
  - Circuito Mostrador POS → Caja con `Pedido POS` que congela `precio_unitario_centavos` sin descontar stock.
  - Toma atómica (`PENDIENTE` → `EN_PROCESO`) con `terminal_lock_id`, *heartbeat* cada `60 s`, liberación voluntaria y "Liberar y retomar" tras `>= 600 s` sin actividad.
  - Cobro atómico vinculado a `ventas.pedido_id` (índice único parcial) y stream SSE `/caja/pedidos/stream` con `Page Visibility API`.
- **`compras-precios-y-proveedores` (Completado y archivado):**
  - Carga de facturas de compra con Isla JS + `localStorage` (sin borradores en DB), `UNIQUE(proveedor_id, tipo_comp, nro_comp)` y percepciones separadas del costo unitario.
  - Fórmula en cascada multiplicativa con redondeo Half-Up (`MidpointAwayFromZero`), prevalencia de `Ganancia Objetivo` por producto y override manual puntual sin alterar la `Ganancia Objetivo`.
  - Anulación integral con asiento compensatorio, restauración de costo/precio previos y bloqueo ante ventas posteriores o pagos imputados.
  - Gestión de proveedores, pagos idempotentes con impacto explícito en `Turno de Caja` y comparador de proveedores por `Costo Aterrizado`.
- **`cuentas-corrientes-y-devoluciones` (Completado y archivado):**
  - `Ledger` inmutable de Cuentas Corrientes (`COBRO`/`REVERSION`) sobre `Boleta de Cuenta Corriente`, con `idempotency_key` único y validación de autorización de supervisor (`PIN` Argon2id).
  - Reversión atómica con `Asiento Compensatorio`, impacto en `Turno de Caja` si fue efectivo y anulación automática de comprobantes `CANCELACION_CC`.
  - Circuito de `Devolución` con reingreso de stock y efecto financiero explícito (`EFECTIVO_CAJA`, `DESCUENTO_CC`, `CAMBIO_PRODUCTO`).
- **`busqueda-fts5-y-teclado-hid` (Completado y archivado):**
  - Migración v6 ([migrations/0006_busqueda_fts5_y_codigos.sql](migrations/0006_busqueda_fts5_y_codigos.sql)) con índice en `producto_codigos`, triggers de sincronización sobre `productos`/`producto_codigos` para mantener 1 fila por producto en `productos_fts` y backfill inicial.
  - Búsqueda FTS5 trigram sin tildes ni `ñ`, fallback `LIKE` para `< 3` caracteres, prioridad absoluta por coincidencia exacta de código y filtro `activo = 1` en mostrador (`LIMIT 20`).
  - Gestión administrativa de múltiples códigos por producto (`SKU`, `EAN-13`, `OTRO`) con normalización y rechazo de duplicados (`409 Conflict` con producto dueño) o formato inválido (`422`).
  - Isla JS Vanilla ([static/busqueda-hid.js](static/busqueda-hid.js)) con atajos fijos (`F2`/`F4`/`F9`/`Esc`) y captura global `USB HID` con umbral configurable (`65 ms` por defecto + override `localStorage`).
- **`remarcador-masivo-y-csv` (Completado y archivado):**
  - Migración v7 ([migrations/0007_categorias_y_remarcador.sql](migrations/0007_categorias_y_remarcador.sql)) con jerarquía de categorías (`RUBRO`/`MARCA`), auditoría *append-only* de remarcación y precios por SKU.
  - Remarcación masiva atómica con `idempotency_key`, redondeo Half-Up (`MidpointAwayFromZero`), importación CSV atómica *all-or-nothing* y exportación CSV puente contable con BOM UTF-8 y neutralización de inyección de fórmulas (`ADMIN`).
- **`dashboard-alertas-y-backups` (Completado y archivado):**
  - Migración v8 ([migrations/0008_dashboard_alertas_y_backups.sql](migrations/0008_dashboard_alertas_y_backups.sql)) con `productos.estado` (`ACTIVO`/`SIN_ROTACION`/`INACTIVO`) sincronizado por triggers, umbrales en `config_comercio`, tabla inmutable `backup_historial` e índices dedicados `< 5 ms`.
  - Dashboard gerencial `/admin/panel` de 6 indicadores (`Hoy`, `Últimos 7 días`, `Mes actual`) separando ventas devengadas de dinero real percibido, panel de alertas en `< 5 ms` (`/admin/alertas`) y transición automática de productos preservando FTS5 para `SIN_ROTACION`.
  - Rutina automatizada de backups 3-2-1 (`VACUUM INTO` en conexión snapshot dedicada fuera de `DbWriter`, `PRAGMA integrity_check;`, `PRAGMA foreign_key_check;`, conteo no decreciente de `ventas`, retención GFS `7d / 4s / 12m` y copia externa opcional) con disparo por scheduler diario, CLI `erp-mini backup` y UI `/admin/backups` (`ADMIN`).
- **`web-ui-design-system-y-shell` (Completado y archivado):**
  - Tokens semánticos CSS del design system en [static/app.css](static/app.css) con tipografías locales `.woff2` (`Poppins` + `IBM Plex Mono`) en `static/fonts/` sin CDN externo, contraste WCAG 2.2 AA y soporte `View Transitions`.
  - Macros MiniJinja reutilizables ([templates/components/macros.html](templates/components/macros.html)) y App Shell responsivo con navegación por rol ([templates/partials/shell.html](templates/partials/shell.html)).
  - Rediseño de Login ([templates/login.html](templates/login.html)) y vistas administrativas de Dashboard KPIs, Alertas y Backups (`templates/admin/{dashboard,dashboard_kpis,alertas,backups}.html`).
- **`web-ui-modulos-operativos` (Completado y archivado):**
  - Rediseño operativo de las 5 áreas (`POS + FTS5/HID`, `Caja/Turnos/Arqueo Ciego`, `Compras/Proveedores`, `Cuentas Corrientes/Devoluciones` y `Remarcador Masivo/CSV`) con tablas compactas, `tabular-nums`, layout split en POS y Panel de Caja condicional según turno abierto.
  - Filtros MiniJinja (`ars`, `pct_bp`, `mili`) sobre `i64` y parseo decimal exacto en el borde HTTP con `rust_decimal` (preservando payloads enteros en APIs JSON).
  - Controlador `keyboard-first` compartido ([static/ui-shortcuts.js](static/ui-shortcuts.js)) inmune al lector USB HID, módulo interactivo de `Devolución` ([static/devoluciones.js](static/devoluciones.js) + `templates/caja/devoluciones.html`) y confirmaciones modales WCAG 2.2 AA con `hx-disabled-elt`.
- **`api-ingesta-datos` (Completado y archivado):**
  - Migración v9 ([migrations/0009_api_ingesta_y_tokens.sql](migrations/0009_api_ingesta_y_tokens.sql)) con tablas `api_tokens` e `ingesta_lotes` (*append-only* con `idempotency_key` UUIDv4 y `payload_hash` SHA-256).
  - Endpoints JSON `POST /api/v1/ingesta/lote` y `GET /api/v1/ingesta/lotes/{idempotency_key}` (`crear_solo` / `upsert`, `dry-run` sobre `DbReader` con `query_only = ON`, tope `<= 1.000` filas / `<= 2 MiB`, cálculo opcional en cascada con redondeo Half-Up y reporte agregado de errores).
  - API tokens `ADMIN` revocables (`Authorization: Bearer` con hash SHA-256), CLI `erp-mini token`, vista `/admin/tokens` y revocación automática en `reset-admin`.
- **`rbac-solo-admin-y-caja` (Completado y archivado):**
  - Migración v10 ([migrations/0010_rbac_solo_admin_y_caja.sql](migrations/0010_rbac_solo_admin_y_caja.sql)) que reasigna `VENDEDOR → CAJA`, restringe el `CHECK` de `usuarios.rol` a `('ADMIN', 'CAJA')`, revoca sesiones de las cuentas migradas y preserva intactos los `Pedido POS` históricos.
  - Consolidación de extractores RBAC y App Shell (`ADMIN` y `CAJA` únicamente, sin exposición de costos ni rutas administrativas a `CAJA`) y reubicación de prototipos HTML canónicos a `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`.

---

## Requisitos

- **Rust / Cargo** (toolchain estable compatible con edition 2021).
- **Node.js ≥ 22** (para ejecutar las compuertas CLI `npx unchained`).

---

## Variables de Entorno

Definidas en [src/config.rs](src/config.rs):

| Variable | Por defecto | Descripción |
| :--- | :--- | :--- |
| `ERP_DB_PATH` | `./data/erp-mini.db` | Ruta al archivo SQLite principal |
| `ERP_BIND_ADDR` | `0.0.0.0:3000` | Dirección y puerto de escucha HTTP |
| `ERP_COOKIE_SECURE` | `false` | Habilita el atributo `Secure` en la cookie `erp_session` (`1`/`true`/`yes`) |
| `ERP_BUSY_TIMEOUT_MS` | `5000` | Timeout de espera del escritor único y conexiones SQLite (ms) |
| `ERP_SESSION_TTL_HOURS` | `12` | Duración de las sesiones emitidas por el servidor (horas) |
| `ERP_HID_MAX_INTERVAL_MS` | `65` | Umbral máximo entre teclas (ms) para distinguir escáner USB HID |
| `ERP_BACKUP_DIR` | `./data/backups` | Directorio local donde se almacenan los backups 3-2-1 |
| `ERP_BACKUP_EXTERNAL_DIR` | *(vacío)* | Directorio externo opcional para la copia 3-2-1 (ej. pendrive USB o carpeta sincronizada) |
| `ERP_BACKUP_SCHEDULE_HOUR` | `3` | Hora UTC diaria (`0`–`23`) para ejecutar el backup programado en `serve` |
| `ERP_BACKUP_RETENTION_DAILY` | `7` | Cantidad de backups diarios conservados por la política GFS |
| `ERP_BACKUP_RETENTION_WEEKLY` | `4` | Cantidad de backups semanales conservados por la política GFS |
| `ERP_BACKUP_RETENTION_MONTHLY` | `12` | Cantidad de backups mensuales conservados por la política GFS |
| `ERP_MCP_CONFIRM_TTL_SECS` | `900` | TTL en segundos de los tokens efímeros de confirmación MCP (`confirmation_token`) |

---

## Uso Rápido

Una instalación limpia **no** posee credenciales por defecto. Antes de iniciar sesión se debe inicializar el usuario `ADMIN` localmente:

```powershell
# 1. Crear o resetear el usuario ADMIN local (revoca sesiones previas)
cargo run -- reset-admin --username admin --password "<tu-clave-segura>"

# 2. Iniciar el servidor HTTP local
cargo run -- serve

# 3. Ejecutar un backup 3-2-1 manual por CLI
cargo run -- backup
# Con rutas explícitas:
cargo run -- backup --dir ./data/backups --external-dir E:\backups-erp

# 4. Gestionar API tokens ADMIN para ingesta local
cargo run -- token create --username admin --nombre sync-proveedor --ttl-dias 30
cargo run -- token list
cargo run -- token revoke --id 1

# 5. Compilar binario optimizado de release y verificar versión
cargo build --release
.\target\release\erp-mini.exe --version
```

> **Binarios precompilados (Linux y Windows):** Cada tag `v*` publica binarios autocontenidos para **Linux (`x86_64`)** y **Windows (`x86_64`)** con sumas `SHA256` en GitHub Releases mediante [.github/workflows/release.yml](.github/workflows/release.yml).

### Endpoints disponibles

- `GET /health`: verificación de disponibilidad contra SQLite (`200 OK` o `503 Service Unavailable` si el escritor está ocupado).
- `GET /static/app.css`: hoja de estilos local con tokens semánticos, accesibilidad WCAG 2.2 AA y View Transitions API nativa (sin CDN externo).
- `GET /static/fonts/{poppins-{400,600,700},ibm-plex-mono-{400,600}}.woff2`: tipografías locales embebidas en el binario para operación 100% offline.
- `GET /static/htmx.min.js`: entrega local de HTMX `2.0.4`.
- `GET /static/pedidos-pos.js`: Isla JS Vanilla para Mostrador POS y Caja (*heartbeat* cada `60 s` y SSE con `Page Visibility API`).
- `GET /static/compras.js`: Isla JS Vanilla para carga de facturas de compra con respaldo en `localStorage` y cálculo en cascada.
- `GET /static/busqueda-hid.js`: Isla JS Vanilla para búsqueda FTS5, atajos (`F2`/`F4`/`F9`/`Esc`) y captura global de escáner USB HID.
- `GET /static/ui-shortcuts.js`: controlador compartido de atajos `keyboard-first` (`F2`/`F4`/`F8`/`F9`/`Esc`) inmune al lector USB HID.
- `GET /static/devoluciones.js`: Isla JS Vanilla para el módulo interactivo de `Devolución` (`EFECTIVO_CAJA`, `REDUCCION_CC`, `CAMBIO`).
- `GET /login` / `POST /login`: inicio de sesión con emisión de cookie `erp_session`.
- `POST /logout`: revocación de sesión en servidor y limpieza de cookie.
- `GET /admin/panel`: dashboard gerencial de 6 indicadores (`?periodo=hoy|7d|mes`, soporte HTMX y JSON, `ADMIN`).
- `GET /admin/alertas`: panel de alertas operativas en `< 5 ms` (`ADMIN`).
- `POST /admin/productos/evaluar-estados`, `POST /admin/productos/{id}/reactivar`: transición de estados (`SIN_ROTACION` / `INACTIVO`) y reactivación manual (`ADMIN`).
- `GET /admin/backups`, `POST /admin/backups/ejecutar`: historial y disparo manual de backups 3-2-1 (`409 Conflict` ante concurrencia, `ADMIN`).
- `GET /caja/panel`: área protegida (`ADMIN`, `CAJA`).
- `GET /pos/panel`: área protegida (`ADMIN`, `CAJA`).
- `GET/POST /pos/pedidos`, `POST /pos/pedidos/{id}/cancelar`: alta, listado y cancelación de `Pedido POS` en Mostrador (`ADMIN`, `CAJA`).
- `GET /caja/pedidos`, `GET /caja/pedidos/{id}`, `GET /caja/pedidos/stream`: cola de `Pedido POS`, detalle y stream SSE en Caja (`ADMIN`, `CAJA`).
- `POST /caja/pedidos/{id}/tomar`, `/heartbeat`, `/liberar`, `/liberar-y-retomar`, `/cobrar`, `/cancelar`: ciclo de vida completo y cobro atómico de `Pedido POS` (`ADMIN`, `CAJA`).
- `GET /admin/pedidos-papelera`, `POST /admin/pedidos-papelera/{id}/revisar`, `POST /admin/pedidos-papelera/{id}/restaurar`: papelera de auditoría de `Pedido POS` descartados con motivo, revisión y restauración a `PENDIENTE` (`ADMIN`).
- `GET /admin/compras`, `POST /admin/compras/facturas`, `POST /admin/compras/facturas/{id}/anular`: panel, alta idempotente y anulación integral de facturas de compra (`ADMIN`).
- `GET/POST /admin/proveedores`, `POST /admin/proveedores/pagos`: alta/listado de proveedores y pagos idempotentes con impacto explícito en Caja (`ADMIN`).
- `GET /admin/productos/{id}/comparador`, `POST /admin/productos/{id}/ganancia-objetivo`: comparador por `Costo Aterrizado` y configuración de `Ganancia Objetivo` (`ADMIN`).
- `GET /pos/productos/buscar`, `GET /pos/productos/codigo/{codigo}`: búsqueda FTS5 trigram y lookup exacto de productos activos (`ADMIN`, `CAJA`).
- `GET /admin/codigos`, `POST /admin/productos`, `POST /admin/productos/{id}/actualizar`, `POST /admin/productos/{id}/codigos`, `POST /admin/productos/{id}/codigos/{codigo_id}/editar`, `DELETE /admin/productos/{id}/codigos/{codigo_id}`: panel en tiempo real `/admin/codigos` (búsqueda en vivo, alta rápida, edición de características y gestión de múltiples códigos) (`ADMIN`).
- `GET/POST /caja/clientes`, `GET /caja/cuentas-corrientes`, `GET /caja/cuentas-corrientes/clientes/{id}`, `POST /caja/cuentas-corrientes/cobros`, `POST /caja/cuentas-corrientes/movimientos/{id}/revertir`: gestión de clientes, `Boleta de Cuenta Corriente`, cobros idempotentes y reversiones (`ADMIN`, `CAJA`).
- `GET/POST /caja/devoluciones`: circuito de `Devolución` con reingreso de stock y efecto financiero explícito (`ADMIN`, `CAJA`).
- `POST /api/v1/ingesta/lote`, `GET /api/v1/ingesta/lotes/{idempotency_key}`: ingesta estructurada de maestros por lotes JSON (`crear_solo` / `upsert`, `dry-run` e idempotencia auditable; `ADMIN` vía Bearer o cookie `erp_session`).
- `POST /mcp`: servidor MCP (*Model Context Protocol*) Streamable HTTP (JSON-RPC 2.0) embebido en `erp-mini serve` (`ADMIN` vía Bearer o cookie `erp_session`; `GET /mcp` responde `405` con `Allow: POST`), con flujo obligatorio en 2 pasos (`ingesta_simular` → `ingesta_confirmar`) y 5 herramientas (`ingesta_esquema`, `catalogo_consultar`, `ingesta_simular`, `ingesta_confirmar`, `ingesta_consultar_lote`). Ver guía operativa en [docs/mcp.md](docs/mcp.md).
- Scripts operativos de ingesta SEPA versionados en [scripts/sepa/](scripts/sepa/) (`sepa_importer.py`, `sepa-import.sh`, `sepa-import.ps1`, `config.example.json`) con autodescarga atómica (`--auto-download` y `--fallback-local`).
- `GET/POST /admin/tokens`, `POST /admin/tokens/{id}/revocar`: gestión administrativa de API tokens revocables (`ADMIN`).
- `GET/POST /admin/medios-pago`, `POST /admin/medios-pago/{id}`, `POST /admin/medios-pago/{id}/toggle`: gestión administrativa en tiempo real del catálogo de medios de pago con costos `%`/`$` (`ADMIN`).

---

## Verificación y Compuertas de Calidad

```powershell
# Tests unitarios y escenarios BDD (sobre disco real en TempDir)
cargo test

# Lint estricto de Rust (cero warnings permitidos)
cargo clippy --all-targets -- -D warnings

# Tests deterministas de la Isla JS HID (Node.js)
node --test tests/js/busqueda-hid.test.js

# Compuertas Unchained
npx unchained check-invariants
npx unchained lint specs-workspace/specs --corpus
npx unchained doctor
```

### Verificación Visual y Paridad HTML (`scripts/visual/`)

Las herramientas compartidas para comparar la UI viva contra las referencias Stitch (`1920x1080`, Plano Nocturno) se ejecutan sobre copias aisladas en `data/visual/<spec-id>/` sin modificar `data/erp-mini.db`:

```powershell
# 1. Compilar CSS Ledger offline (sin CDNs)
npm run build:css

# 2. Preparar snapshot aislado, binario local y servidor en puerto dedicado
powershell -ExecutionPolicy Bypass -File scripts/visual/preparar-entorno.ps1 -SpecId ui-paridad-acceso-login -Puerto 3101

# 3. Capturar pantalla viva (usar --anon para /login)
node scripts/visual/capture-ui.mjs --base http://127.0.0.1:3101 --ruta /login --out specs-workspace/changes/ui-paridad-acceso-login/evidencia/actual-1920x1080.png --anon

# 4. Medir paridad HTML (excluye ligaduras .material-symbols-outlined)
node scripts/visual/paridad-html.mjs --ref stitch_professional_erp_frontend_interface/acceso_al_sistema_login/code.html --url http://127.0.0.1:3101/login --anon --out specs-workspace/changes/ui-paridad-acceso-login/evidencia/paridad-html.json

# 5. Ejecutar auditoría visual forense con agy CLI (requiere `agy login`)
powershell -ExecutionPolicy Bypass -File scripts/visual/comparar-agy.ps1 -Carpeta acceso_al_sistema_login
```

---

## Estructura del Repositorio

```text
├── docs/                  # Documentación operativa (docs/mcp.md) y blueprints de diseño
├── migrations/              # Migraciones SQL (0001_init.sql .. 0009_api_ingesta_y_tokens.sql)
├── scripts/sepa/            # Importador SEPA multiplataforma (stdlib Python >= 3.9, wrappers .sh/.ps1)
├── specs-workspace/         # Roadmap, cambios archivados y specs Gherkin vivas
├── src/
│   ├── auth/                # Argon2id, sesiones en DB y extractores RBAC
│   ├── db/                  # Escritor único (BEGIN IMMEDIATE), pool RO y migraciones
│   ├── domain/              # Primitivas exactas (Centavos, BasisPoints, MiliUnidades)
│   ├── web/                 # Router Axum, handlers y plantillas MiniJinja
│   ├── cli.rs               # Subcomandos serve, reset-admin, backup y token
│   ├── config.rs            # Configuración por variables de entorno
│   └── main.rs              # Punto de entrada del binario erp-mini
├── static/                  # Activos locales sin CDN (app.css, fonts/*.woff2, htmx.min.js, pedidos-pos.js, compras.js, busqueda-hid.js, ui-shortcuts.js, devoluciones.js, catalogo-admin.js)
├── templates/               # Plantillas HTML MiniJinja (base, shell, macros, login y vistas)
├── tests/                   # Harness BDD cucumber-rs (tests/bdd.rs y tests/steps/)
├── AGENTS.md                # Guía operativa y gobernanza Unchained
└── source_of_truth.md       # Referencia canónica funcional y arquitectónica
```

---

## Invariantes No Negociables

- **`INV-DB-01`:** SQLite `WAL` + `synchronous = FULL` + `foreign_keys = ON` + `FTS5` verificados *fail-fast* en arranque.
- **`INV-DB-02`:** Un único proceso servidor con escritor único serializado (`BEGIN IMMEDIATE`) separado del pool de solo lectura (`PRAGMA query_only = ON`).
- **`INV-DB-03`:** `idempotency_key` (`UNIQUE`) en toda operación monetaria (`ventas`, `devoluciones`, `cc_movimientos`, `facturas_compra`, `ingesta_lotes`).
- **`INV-MONEY-01` / `INV-MONEY-02`:** Cero `f32`/`f64` en dinero, tasas o stock; redondeo a la centena siempre Half-Up (`MidpointAwayFromZero`).
- **`INV-PERF-01`:** Desnormalización transaccional atómica para mantener alertas en `< 5 ms`.
- **`INV-SEC-01`:** RBAC, topes de descuento y expiración de sesión validados en backend con `Argon2id`.
