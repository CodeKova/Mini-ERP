# Diseño Técnico: `core-bootstrap-sqlite`

## 1. Example Mapping (Resumen Tier 3)

| Regla de Negocio / Invariante | Ejemplos Concretos | Casos Borde / Negativos | Preguntas Abiertas |
| :--- | :--- | :--- | :--- |
| **Durabilidad y versión SQLite (`INV-DB-01`, `INV-DB-02`)** | Arranque en directorio limpio crea DB en `WAL` + `synchronous = FULL`, valida `sqlite_version() >= 3.51.3` y aplica `0001_init.sql` de forma idempotente. | Arranque con `SQLite < 3.51.3` o falla al confirmar `WAL`/`FULL` aborta *fail-fast*; pool de lectura (`query_only = ON`) rechaza escrituras; timeout en escritor retorna `503` recuperable. | Versión exacta de `rusqlite` / `libsqlite3-sys` en `crates.io` con SQLite `>= 3.51.3` (`owner: Tech Lead`, `trigger: Tarea 1 de /spec-apply`). |
| **Aritmética exacta y Half-Up (`INV-MONEY-01`, `INV-MONEY-02`)** | `4850` centavos redondea a `4900`; `1500` mili-unidades (`1,500`) con `2100` `Basis Points` (`21,00 %`) calcula sin error de coma flotante. | `4849 -> 4800`, `0 -> 0`; desbordamiento aritmético (`checked_*`) retorna error explícito en lugar de *wrap* o `panic` silencioso. | Ninguna. |
| **Bootstrap seguro, RBAC y recuperación (`INV-SEC-01`)** | `erp-mini reset-admin` crea/resetea `ADMIN` con `Argon2id` y revoca sesiones previas; `ADMIN` accede a todo, `CAJA` opera caja pero no admin, `VENDEDOR` opera mostrador pero no caja ni admin. | Instalación limpia sin `reset-admin` rechaza credenciales por defecto; sesión expirada/revocada es rechazada; `PIN` supervisor inválido es rechazado. | Ninguna. |

---

## 2. Arquitectura de Módulos Rust

```text
Cargo.toml
migrations/
  0001_init.sql
static/
  htmx.min.js                  # HTMX local (BSD-2-Clause, sin CDN externo)
templates/
  base.html
  login.html
  dashboard_placeholder.html
src/
  main.rs                      # Punto de entrada CLI / servidor
  cli.rs                       # Subcomandos: serve, reset-admin
  config.rs                    # Variables de entorno y defaults LAN
  db/
    mod.rs                     # Bootstrap, validación >= 3.51.3, WAL/FULL, FTS5
    writer.rs                  # Actor escritor único serializado (BEGIN IMMEDIATE)
    reader.rs                  # Pool de lectura r2d2 (PRAGMA query_only = ON)
    migrations.rs              # Ejecutor idempotente con tabla schema_migrations
  domain/
    mod.rs
    money.rs                   # Centavos(i64), BasisPoints(i64), MiliUnidades(i64), Half-Up
  auth/
    mod.rs
    password.rs                # Hash y verificación Argon2id (clave y PIN supervisor)
    session.rs                 # Tokens opacos SHA-256 en tabla sesiones + cookies
    rbac.rs                    # Roles cerrados (ADMIN, CAJA, VENDEDOR) y extractores Axum
  web/
    mod.rs
    routes.rs                  # /health, /login, /logout, /admin/*, /caja/*, /pos/*
    templates.rs               # Motor MiniJinja (hot-reload dev / embebido prod)
tests/
  bdd.rs                       # Runner cucumber-rs contra Axum in-process + TempDir
  steps/
    mod.rs
    sqlite_steps.rs
    money_steps.rs
    auth_steps.rs
```

### Variables de Configuración (`src/config.rs`)

- `ERP_DB_PATH`: ruta al archivo SQLite (por defecto `./data/erp-mini.db`).
- `ERP_BIND_ADDR`: dirección de escucha (por defecto `0.0.0.0:3000`).
- `ERP_COOKIE_SECURE`: booleano (`false` por defecto para HTTP en LAN sin TLS; `true` cuando corre detrás de Caddy `tls internal` / `mkcert`).
- `ERP_BUSY_TIMEOUT_MS`: tiempo de espera en milisegundos del escritor único (por defecto `5000`).
- `ERP_SESSION_TTL_HOURS`: duración de sesión en servidor (por defecto `12`).

---

## 3. Contratos de Persistencia SQLite (`INV-DB-01`, `INV-DB-02`, `INV-DB-03`)

1. **Validación *fail-fast* en arranque:**
   - Al abrir la base, se ejecuta `SELECT sqlite_version();` y se parsea `(major, minor, patch)`. Si es `< (3, 51, 3)`, el proceso aborta con error explícito antes de levantar HTTP.
   - Se verifica disponibilidad de `FTS5` (`sqlite_compileoption_used('ENABLE_FTS5')` o creación en transacción de prueba).
   - Se aplican y re-verifican: `PRAGMA journal_mode = WAL;`, `PRAGMA synchronous = FULL;`, `PRAGMA foreign_keys = ON;` y `PRAGMA busy_timeout = <ERP_BUSY_TIMEOUT_MS>;`. Si SQLite no confirma `wal` o `synchronous = 2` (`FULL`), el arranque falla.
2. **Actor escritor único (`src/db/writer.rs`):**
   - Hilo dedicado dueño de **una única** `rusqlite::Connection`, comunicado por canal `tokio::sync::mpsc` con `oneshot` de respuesta.
   - Toda mutación corre dentro de `BEGIN IMMEDIATE` ... `COMMIT`/`ROLLBACK` para serializar escrituras y evitar *SQLITE_BUSY* silenciosos entre hilos.
   - Si el canal o `busy_timeout` vence por contención sostenida, el actor devuelve `DbError::WriterBusyTimeout`, mapeado en HTTP a `503 Service Unavailable` con mensaje recuperable.
3. **Pool de solo lectura (`src/db/reader.rs`):**
   - Pool `r2d2` + `r2d2_sqlite` independiente donde el *customizer* de conexión ejecuta `PRAGMA query_only = ON;`, `PRAGMA foreign_keys = ON;` y `PRAGMA busy_timeout = <ms>;`.
   - Toda consulta `SELECT` corre fuera del actor escritor; cualquier intento accidental de escritura sobre este pool falla en SQLite (`attempt to write a readonly database`).

---

## 4. Esquema Fundacional v1 (`migrations/0001_init.sql`)

La migración `0001_init.sql` corre dentro de `BEGIN IMMEDIATE` en el escritor único, registra su versión en `schema_migrations(version TEXT PRIMARY KEY, applied_ts INTEGER NOT NULL)` y crea todas las tablas de §4 de `source_of_truth.md`:

- **Seguridad y Configuración:** `usuarios` (`id`, `username UNIQUE`, `password_hash`, `pin_supervisor_hash`, `rol CHECK(rol IN ('ADMIN','CAJA','VENDEDOR'))`, `activo`, `creado_ts`), `sesiones` (`id`, `usuario_id FK`, `token_hash UNIQUE`, `creado_ts`, `expira_ts`, `revocada_ts`), `config_comercio`, `tarjetas_tasas` (`tasa_bp INTEGER NULL`), `cuentas_transferencia`.
- **Catálogo e Inventario:** `categorias`, `productos` (`stock_mili INTEGER NOT NULL DEFAULT 0`, `stock_minimo_mili INTEGER NOT NULL DEFAULT 0`, `unidad_medida TEXT NOT NULL`, `permite_fraccion INTEGER NOT NULL DEFAULT 0`, `ganancia_objetivo_bp INTEGER NOT NULL DEFAULT 0`, `precio_venta_centavos INTEGER NOT NULL DEFAULT 0`, `ultima_venta_ts INTEGER`, `ultima_compra_ts INTEGER`), `producto_codigos`, `productos_fts` (`CREATE VIRTUAL TABLE productos_fts USING fts5(producto_id UNINDEXED, nombre_normalizado, codigo, tokenize='trigram');`), `stock_movimientos`.
- **Operación Comercial:** `pedidos` (`terminal_lock_id`, `locked_at`), `pedido_items`, `caja_turnos`, `caja_movimientos`, `ventas` (`idempotency_key TEXT UNIQUE NOT NULL`, `requiere_factura_fiscal`, `nro_comprobante_fiscal`), `venta_items` (`costo_unitario_snapshot_centavos`), `venta_pagos`, `devoluciones` (`idempotency_key TEXT UNIQUE NOT NULL`), `comprobantes`.
- **Cuentas Corrientes y Compras:** `clientes`, `cc_boletas` (`saldo_pendiente_centavos`), `cc_movimientos` (`idempotency_key TEXT UNIQUE NOT NULL`, `tipo CHECK(tipo IN ('COBRO','REVERSION'))`), `proveedores`, `facturas_compra` (`idempotency_key TEXT UNIQUE NOT NULL`, `UNIQUE(proveedor_id, tipo_comp, nro_comp)`, `percepciones_centavos`, `saldo_pendiente_centavos`), `factura_compra_items` (`unidades_por_bulto`, `iva_bp`, `flete_bp`, `ganancia_bp`), `proveedor_pagos`.

---

## 5. Primitivas Monetarias (`src/domain/money.rs`, `INV-MONEY-01`, `INV-MONEY-02`)

- Newtypes sobre `i64`: `Centavos(i64)`, `BasisPoints(i64)` (`2100 = 21,00 %`) y `MiliUnidades(i64)` (`1000 = 1,000` unidad/kg/m).
- Prohibido `f32`/`f64` en el módulo y en sus firmas públicas.
- Todas las operaciones de escala usan `rust_decimal::Decimal` o aritmética `i128` con `checked_*`, retornando `MoneyError::Overflow` o `MoneyError::InvalidInput` ante desbordamiento o valores inválidos.
- Redondeo a la centena (`redondear_centena_half_up`): utiliza `Decimal::round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)` sobre el monto dividido por `10000` (o en centavos `/ 100`), garantizando `4850 -> 4900`, `4849 -> 4800`, `4950 -> 5000`.

---

## 6. Seguridad, RBAC y CLI (`src/auth/`, `src/cli.rs`, `INV-SEC-01`)

- **Cero credenciales por defecto:** una base nueva inicia con `usuarios` vacío; cualquier intento de login antes de ejecutar `erp-mini reset-admin` falla con error de autenticación genérico.
- **Argon2id:** tanto contraseñas como `pin_supervisor_hash` se almacenan con `argon2::Argon2::default()` y *salt* aleatorio por usuario.
- **Sesiones:** al autenticar, se genera un token aleatorio criptográfico (32 bytes base64url), se guarda su hash SHA-256 en `sesiones` con `expira_ts` calculado por el reloj del servidor, y se envía cookie `HttpOnly; SameSite=Lax; Path=/` (agregando `Secure` cuando `ERP_COOKIE_SECURE=true`).
- **RBAC en backend:**
  - `ADMIN`: acceso total (`/admin/*`, `/caja/*`, `/pos/*`).
  - `CAJA`: acceso a `/caja/*` y `/pos/*`; `403 Forbidden` en `/admin/*`.
  - `VENDEDOR`: acceso a `/pos/*`; `403 Forbidden` en `/caja/*` y `/admin/*`.
- **CLI `erp-mini reset-admin`:** ejecutable localmente sobre `ERP_DB_PATH` sin red; crea o actualiza el usuario `ADMIN`, aplica `Argon2id` a la nueva contraseña y marca `revocada_ts` en todas sus sesiones activas previas.

---

## 7. Estrategia de Verificación (Pirámide de Tests)

- **Unitarios (`src/`):** redondeo Half-Up, aritmética de `Centavos`/`BasisPoints`/`MiliUnidades`, *overflow*, hashing `Argon2id` y parser de versión SQLite.
- **Integración y BDD (`tests/bdd.rs` + `tests/steps/**/*.rs`):** `cucumber-rs` ejecutando los 3 `.feature` contra el `axum::Router` real *in-process* (`tower::ServiceExt`) y archivos SQLite temporales en `tempfile::TempDir` (nunca `:memory:`).
- **Sin E2E de navegador en este incremento:** `<= 10 %` E2E UI; la validación de rutas SSR/HTMX se realiza vía respuestas HTML/status del router Axum.
