# Propuesta: `core-bootstrap-sqlite`

> **Tier de riesgo:** Tier 3 — Critical / Business (infraestructura fundacional, persistencia monetaria, esquema SQLite v1 y seguridad RBAC).

## Why

`erp-mini` necesita una base monolítica offline-first en Rust que garantice durabilidad transaccional sin UPS (`WAL` + `synchronous = FULL`), aritmética monetaria y de stock exacta sin punto flotante, y control de acceso seguro antes de habilitar cualquier flujo operativo de caja, pedidos, compras o cuentas corrientes. Sin este núcleo, los incrementos de negocio quedarían expuestos a corrupción por concurrencia en SQLite, errores de redondeo con dinero y brechas de autorización.

## What Changes

- **Monolito web y CLI (`Rust + Axum + MiniJinja + HTMX`):** Estructura inicial del binario `erp-mini` con servidor HTTP SSR, plantillas MiniJinja, HTMX servido localmente sin CDN y subcomando `erp-mini reset-admin`.
- **Persistencia SQLite >= 3.51.3 (`INV-DB-01`, `INV-DB-02`, `INV-DB-03`):** Integración de `rusqlite` (`bundled` + `fts5`) con verificación *fail-fast* de versión `>= 3.51.3`, `WAL`, `synchronous = FULL` y `foreign_keys = ON`. Escritor único serializado (`BEGIN IMMEDIATE`) separado del pool de lectura (`PRAGMA query_only = ON`) y respuesta `503` recuperable ante contención.
- **Esquema fundacional v1 (`0001_init.sql`):** Migración idempotente con `schema_migrations` y el esquema completo de §4 de `source_of_truth.md` (~25 tablas con claves foráneas, restricciones `UNIQUE`, `idempotency_key` y tabla virtual `productos_fts` FTS5 trigram).
- **Primitivas exactas (`INV-MONEY-01`, `INV-MONEY-02`):** Tipos enteros en centavos (`i64`), `Basis Points` (`i64`) y `Mili-unidad` (`i64`), más redondeo tradicional Half-Up a la centena (`rust_decimal` con `MidpointAwayFromZero`).
- **Seguridad y RBAC (`INV-SEC-01`):** Roles cerrados `ADMIN`, `CAJA` y `VENDEDOR`, hash `Argon2id` para contraseñas y `pin_supervisor_hash` opcional, sesiones en servidor con cookie `HttpOnly` + `SameSite=Lax` + `ERP_COOKIE_SECURE` configurable, y alta inicial exclusiva por CLI local `erp-mini reset-admin`.
- **Harness BDD:** Configuración de `cucumber-rs` (`tests/steps/**/*.rs`) contra el router Axum *in-process* sobre archivos SQLite temporales reales (`tempfile::TempDir`).

## Non-goals

- Lógica operativa de `Turno de Caja`, ventas, `Pedido POS`, facturas de compra, `Ledger` de cuentas corrientes o `Devolución`.
- Búsqueda avanzada FTS5 en UI, impresión ESC/POS, vistas `@media print` y exportación CSV.
- Emisión fiscal ARCA (`WSFEv1`/`WSAA`/`CAEA`), SPA React, Docker/Kubernetes o cualquier uso de `f32`/`f64` en dinero o stock.

## Falsified by

1. El binario arranca con `SQLite < 3.51.3`, sin modo `WAL`, con `synchronous != FULL` o sin soporte `FTS5`.
2. Una conexión del pool de lectura logra ejecutar una escritura o las escrituras concurrentes no pasan por el escritor único serializado.
3. Existe algún `f32`/`f64` o redondeo bancario en el módulo monetario en lugar de aritmética entera y `MidpointAwayFromZero` (`4850` no redondea a `4900`).
4. Una instalación limpia permite iniciar sesión con credenciales por defecto sin ejecutar `erp-mini reset-admin`.
5. Algún escenario BDD corre sobre SQLite `:memory:` en lugar de disco real con `WAL`.

## Open Questions

- ¿Qué versión exacta de `rusqlite` / `libsqlite3-sys` disponible en `crates.io` empaqueta `SQLite >= 3.51.3` con `FTS5`? (`owner: Tech Lead`, `trigger: Al generar Cargo.toml en la Tarea 1 de /spec-apply`)
