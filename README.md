# Mini-ERP (`erp-mini`)

Sistema de gestión comercial y punto de venta (**monolito local offline-first sobre red LAN**) pensado para comercios minoristas, ferreterías, almacenes y distribuidoras en Argentina y Latinoamérica que operan en hardware económico (desde 4 GB de RAM).

La referencia funcional y arquitectónica canónica está en [source_of_truth.md](source_of_truth.md), el roadmap de incrementos en [specs-workspace/roadmap.md](specs-workspace/roadmap.md) y la guía operativa en [AGENTS.md](AGENTS.md).

---

## Stack Técnico

- **Backend & CLI:** Rust (edition 2021) + `tokio` + `axum` `0.8` + `clap` `4`
- **Plantillas & Frontend:** `minijinja` `2` + **HTMX `2.0.4` local** ([static/htmx.min.js](static/htmx.min.js), sin CDN externo) + Isla JS Vanilla (en próximos incrementos)
- **Persistencia:** SQLite ≥ 3.51.3 (`rusqlite` `0.43` `bundled` con `FTS5` + `r2d2_sqlite`)
- **Aritmética exacta:** Enteros `i64` (`Centavos`, `BasisPoints`, `MiliUnidades`) + `rust_decimal` con redondeo Half-Up (`MidpointAwayFromZero`)
- **Seguridad:** `argon2` (`Argon2id`) + `sha2` para tokens de sesión en servidor + RBAC (`ADMIN`, `CAJA`, `VENDEDOR`)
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

---

## Uso Rápido

Una instalación limpia **no** posee credenciales por defecto. Antes de iniciar sesión se debe inicializar el usuario `ADMIN` localmente:

```powershell
# 1. Crear o resetear el usuario ADMIN local (revoca sesiones previas)
cargo run -- reset-admin --username admin --password "<tu-clave-segura>"

# 2. Iniciar el servidor HTTP local
cargo run -- serve
```

### Endpoints disponibles

- `GET /health`: verificación de disponibilidad contra SQLite (`200 OK` o `503 Service Unavailable` si el escritor está ocupado).
- `GET /static/htmx.min.js`: entrega local de HTMX `2.0.4`.
- `GET /login` / `POST /login`: inicio de sesión con emisión de cookie `erp_session`.
- `POST /logout`: revocación de sesión en servidor y limpieza de cookie.
- `GET /admin/panel`: área protegida (`ADMIN`).
- `GET /caja/panel`: área protegida (`ADMIN`, `CAJA`).
- `GET /pos/panel`: área protegida (`ADMIN`, `CAJA`, `VENDEDOR`).

---

## Verificación y Compuertas de Calidad

```powershell
# Tests unitarios y escenarios BDD (sobre disco real en TempDir)
cargo test

# Lint estricto de Rust (cero warnings permitidos)
cargo clippy --all-targets -- -D warnings

# Compuertas Unchained
npx unchained check-invariants
npx unchained lint specs-workspace/specs --corpus
npx unchained doctor
```

---

## Estructura del Repositorio

```text
├── migrations/              # Migraciones SQL (0001_init.sql)
├── specs-workspace/         # Roadmap, cambios archivados y specs Gherkin vivas
├── src/
│   ├── auth/                # Argon2id, sesiones en DB y extractores RBAC
│   ├── db/                  # Escritor único (BEGIN IMMEDIATE), pool RO y migraciones
│   ├── domain/              # Primitivas exactas (Centavos, BasisPoints, MiliUnidades)
│   ├── web/                 # Router Axum, handlers y plantillas MiniJinja
│   ├── cli.rs               # Subcomandos serve y reset-admin
│   ├── config.rs            # Configuración por variables de entorno
│   └── main.rs              # Punto de entrada del binario erp-mini
├── static/                  # Activos locales sin CDN (htmx.min.js)
├── templates/               # Plantillas HTML MiniJinja
├── tests/                   # Harness BDD cucumber-rs (tests/bdd.rs y tests/steps/)
├── AGENTS.md                # Guía operativa y gobernanza Unchained
└── source_of_truth.md       # Referencia canónica funcional y arquitectónica
```

---

## Invariantes No Negociables

- **`INV-DB-01`:** SQLite `WAL` + `synchronous = FULL` + `foreign_keys = ON` + `FTS5` verificados *fail-fast* en arranque.
- **`INV-DB-02`:** Un único proceso servidor con escritor único serializado (`BEGIN IMMEDIATE`) separado del pool de solo lectura (`PRAGMA query_only = ON`).
- **`INV-DB-03`:** `idempotency_key` (`UNIQUE`) en toda operación monetaria (`ventas`, `devoluciones`, `cc_movimientos`, `facturas_compra`).
- **`INV-MONEY-01` / `INV-MONEY-02`:** Cero `f32`/`f64` en dinero, tasas o stock; redondeo a la centena siempre Half-Up (`MidpointAwayFromZero`).
- **`INV-PERF-01`:** Desnormalización transaccional atómica para mantener alertas en `< 5 ms`.
- **`INV-SEC-01`:** RBAC, topes de descuento y expiración de sesión validados en backend con `Argon2id`.
