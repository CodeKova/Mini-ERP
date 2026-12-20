# Tareas: Papelera de Pedidos POS con Revisión de Admin (`pos-pedidos-papelera-revision-admin`)

## Lista de Tareas

- [x] **T1 — Migración SQLite aditiva (`migrations/0014_pedidos_papelera_auditoria.sql`)**
  - Agregar `en_papelera INTEGER NOT NULL DEFAULT 0 CHECK (en_papelera IN (0, 1))` a `pedidos`.
  - Crear tabla `pedidos_papelera` con FKs a `pedidos(id)` y `usuarios(id)`, `CHECK` de `estado_anterior` y `estado_revision`, e índices `idx_pedidos_papelera_estado_ts` y `idx_pedidos_papelera_pedido_id`.
  - Verify: `cargo test --lib db::migrations`

- [x] **T2 — Tipos de dominio y validaciones (`src/domain/pedidos.rs`)**
  - Agregar `en_papelera: bool` a `PedidoResumen` (o campo default para compatibilidad), `EstadoRevisionPapelera` (`PENDIENTE_REVISION`, `REVISADO`, `RESTAURADO`), `PedidoPapeleraRegistro`, `EnviarPedidoPapeleraInput`, `GestionPapeleraInput`, errores `MotivoPapeleraInvalido` y helper `normalizar_texto_busqueda_es_ar`.
  - Sin `f32`/`f64` en dominio.
  - Verify: `cargo test --lib domain::pedidos`

- [x] **T3 — Repositorio transaccional en escritor único (`src/db/pedidos_repo.rs`)**
  - Implementar `enviar_pedido_a_papelera` (valida `3..=240` chars, estado `PENDIENTE`/`EN_PROCESO`, titularidad o TTL 10 min; no toca stock ni ventas), `listar_pedidos_papelera` (con filtro `estado_revision` y búsqueda Unicode `es-AR` sin distinguir mayúsculas/acentos), `revisar_pedido_papelera` y `restaurar_pedido_papelera` (ambas insertan en `admin_auditoria` dentro del mismo `SAVEPOINT`).
  - Actualizar `listar_pedidos_cola` si corresponde para no mezclar pedidos en papelera (ya quedan con `estado = 'CANCELADO'`).
  - Incluir test con `EXPLAIN QUERY PLAN` verificando que la consulta de bandeja usa `idx_pedidos_papelera_estado_ts` y test con datos no-ASCII `es-AR` (`Ñ`, `Á`, `É`).
  - Verify: `cargo test --lib db::pedidos_repo`

- [x] **T4 — Rutas HTTP/HTMX y RBAC (`src/web/pedidos_routes.rs`, `src/web/routes.rs`)**
  - Exponer `POST /pos/pedidos/{id}/papelera` (`RequirePos`) y `POST /caja/pedidos/{id}/papelera` (`RequireCaja`).
  - Exponer `GET /admin/pedidos-papelera`, `POST /admin/pedidos-papelera/{id}/revisar` y `POST /admin/pedidos-papelera/{id}/restaurar` (`RequireAdmin`; `CAJA` recibe `403`).
  - Verify: `cargo test --test bdd -- --name "Papelera de Pedidos POS"`

- [x] **T5 — UI Blueprint Técnico (`templates/admin/pedidos_papelera.html`, `templates/partials/shell.html`, `static/pedidos-pos.js`)**
  - Agregar enlace `Papelera POS` solo para `ADMIN` en `shell.html`.
  - Crear vista `/admin/pedidos-papelera` con `<search>`, tabla responsiva, `tabular-nums`, badges de estado y `<dialog>` nativo para nota de revisión/restauración.
  - Agregar acción "Enviar a papelera" en `static/pedidos-pos.js` con motivo obligatorio y feedback `aria-live`.
  - Verify: `node --test tests/js/*.test.js`

- [x] **T6 — Step definitions BDD y validación integral (`tests/steps/pedidos_papelera_steps.rs`)**
  - Registrar módulo en `tests/steps/mod.rs` cubriendo los 10 escenarios de `features/pos-pedidos-papelera-revision-admin.feature` (incluyendo caso no-ASCII `es-AR` y RBAC `403`).
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

## Must-Be-True

- Un `Pedido POS` enviado a papelera nunca modifica `productos.stock_mili`, `stock_movimientos`, `ventas` ni `caja_movimientos`.
- No existe borrado físico (`DELETE`) de pedidos ni de filas de `pedidos_papelera` o `admin_auditoria`.
- El motivo de envío a papelera se valida en backend (`trim`, `3..=240` caracteres); espacios o vacíos se rechazan con `422`.
- Un `Pedido POS` `COBRADO` nunca puede enviarse a papelera (`409`).
- Un `Pedido POS` `EN_PROCESO` con bloqueo vigente (`< 600 s`) no puede ser enviado a papelera por una terminal ajena (`409`).
- La bandeja `/admin/pedidos-papelera` y las acciones de revisión/restauración exigen `RequireAdmin` (`403` para `CAJA`).
- La búsqueda en la bandeja soporta caracteres no-ASCII `es-AR` (`Ñ`, `Á`, `É`, `Ó`, `Ú`) sin distinguir mayúsculas ni acentos.
- `EXPLAIN QUERY PLAN` de la consulta principal de bandeja usa `idx_pedidos_papelera_estado_ts`.
- Cero ocurrencias de `f32`/`f64` en `src/domain/**` y `src/db/**`, y cero `parseFloat(` en `static/*.js`.
