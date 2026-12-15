# Lineamientos del Proyecto (`erp-mini`)

## Prefer
- Monolito local offline-first con **Rust + Axum + MiniJinja + HTMX + Isla JS Vanilla** y **SQLite >= 3.51.3**.
- Aritmética exacta entera/decimal: montos en centavos (`i64`), tasas en basis points (`i64`), cantidades/stock en mili-unidades (`i64`) y `rust_decimal` con `RoundingStrategy::MidpointAwayFromZero` para redondeo Half-Up a la centena.
- Durabilidad SQLite obligatoria: `PRAGMA journal_mode = WAL;` + `PRAGMA synchronous = FULL;`, con único escritor serializado (`max_connections(1)` / `BEGIN IMMEDIATE`) separado del pool de lectura (`PRAGMA query_only = ON`).
- Clave `idempotency_key` (UUIDv4) con índice `UNIQUE` en toda operación monetaria (ventas, cobros CC, devoluciones, facturas).
- Inmutabilidad económica mediante *ledger* append-only (`COBRO`/`REVERSION`) y *snapshots* históricos en comprobantes y ventas.
- Validación de permisos RBAC, topes de descuento, PIN de supervisor y *timestamps* en backend, con contraseñas Argon2id.
- Continuidad de mostrador: flujo 100 % operable por teclado, captura HID global y ventas permitidas con stock negativo alertado.

## Avoid
- Usar `float`, `f32` o `f64` para dinero, porcentajes, tasas o cantidades de stock, así como redondeo bancario.
- Usar `PRAGMA synchronous = NORMAL` en operaciones monetarias o compartir conexión de escritura concurrente en SQLite.
- Ejecutar `UPDATE` o `DELETE` físico sobre ventas confirmadas, cierres de caja, cobros de cuentas corrientes o comprobantes emitidos.
- Introducir SPA React pesada, microservicios, Docker/Kubernetes o motores SQLite experimentales.
- Persistir borradores de facturas de compra en SQLite (usar `localStorage` en la Isla JS con aviso `beforeunload`).
- Implementar emisión fiscal directa ARCA (WSFEv1/WSAA/CAEA) o controladores fiscales dentro del alcance v1.

## Context-Dependent
- **Tiempo real sobre LAN:** Usar HTTPS + HTTP/2 local (Caddy `tls internal` / `mkcert`) si hay múltiples pestañas; si no hay TLS local, restringir SSE solo a Caja y Pedidos usando `Page Visibility API`.
- **Impresión híbrida:** Usar ESC/POS por TCP 9100 o cola raw según el modelo de impresora térmica del comercio piloto, reservando `@media print` para hojas A4.
- **Backups 3-2-1:** Generar copias consistentes con `VACUUM INTO` + `PRAGMA integrity_check;` hacia USB rotativo o nube cifrada externa; nunca alojar la `.db` viva en Google Drive/OneDrive.
