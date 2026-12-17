# Diseño Técnico: `api-ingesta-datos`

## 1. Contexto y Decisiones Congeladas (Rondas 1 y 2: `1A–5A`)

Este incremento implementa la API HTTP JSON local de ingesta estructurada de maestros sobre **Rust + Axum + SQLite (`rusqlite`)**, cumpliendo estrictamente `INV-DB-01/02/03`, `INV-MONEY-01/02`, `INV-PERF-01` e `INV-SEC-01`, y sirviendo como frontera transaccional única para el futuro servidor MCP (`mcp-carga-agentica-datasets`).

Decisiones cerradas en `/spec-interview`:
1. **Alcance de entidades (R1-1A):** Solo maestros (`categorias`, `proveedores`, `clientes`, `productos`, múltiples `producto_codigos` y `stock_inicial_mili` vía `stock_movimientos` con `motivo = 'INGESTA_API'`). Quedan fuera `facturas_compra` y saldos iniciales de Cuenta Corriente (`cc_boletas.venta_id` permanece `NOT NULL UNIQUE`).
2. **Autenticación dual `ADMIN` (R1-2A + R2-2A):** `RequireAdmin` valida `Authorization: Bearer <token>` contra `api_tokens` (SHA-256) o cookie `erp_session` (`ADMIN`). Los tokens se crean, listan y revocan mediante CLI (`erp-mini token create|list|revoke`) y panel web `/admin/tokens` (solo `ADMIN`). El secreto crudo (`erp_tok_<base64url>`) se expone una única vez al crearse; `erp-mini reset-admin` revoca también todos los `api_tokens` activos del usuario.
3. **Política atómica y claves naturales (R1-3A + R2-3A):** Lote atómico todo-o-nada con bandera explícita `modo: "crear_solo" | "upsert"` (default `"crear_solo"`). En `upsert`:
   - `productos`: matchea por `codigo` principal en `producto_codigos`; actualiza metadatos/precios y agrega `codigos_secundarios` nuevos sin borrar los existentes (conflicto `409` si un código secundario pertenece a otro producto). **Nunca** sobrescribe `stock_mili` en productos existentes.
   - `proveedores`: matchea por `cuit` normalizado (obligatorio en `upsert`, opcional en `crear_solo`).
   - `clientes`: matchea por `documento` normalizado (obligatorio en `upsert`, opcional en `crear_solo`).
   - `categorias`: matchea por `LOWER(nombre)` validando compatibilidad de `tipo` (`RUBRO` | `MARCA`).
4. **Aritmética monetaria y cascada opcional (R1-4A + R2-4A):** Todo monto, tasa o cantidad se recibe como entero exacto `i64` (`*_centavos`, `*_bp`, `*_mili`); prohibido `f32`/`f64`. `precio_venta_centavos` es obligatorio `>= 0`, salvo cuando `calcular_precio_desde_costo: true`, en cuyo caso se calcula con `calcular_precio_cascada_half_up` (`costo_neto_centavos`, `flete_bp` default `0`, `ganancia_objetivo_bp`, `iva_bp` default `0`) aplicando redondeo Half-Up a la centena (`INV-MONEY-02`).
5. **Simulación `dry-run`, límites, errores e idempotencia (R1-5A + R2-1A + R2-5A):**
   - Endpoint unificado `POST /api/v1/ingesta/lote` (procesa `categorias` → `proveedores` → `clientes` → `productos` en orden de dependencias) y consulta `GET /api/v1/ingesta/lotes/{idempotency_key}`.
   - Tope estricto: `<= 1.000` filas totales sumando las 4 secciones (y `> 0`) y `<= 2 MiB` de body HTTP (`413 Payload Too Large` si excede bytes).
   - `dry_run: true` corre exclusivamente sobre `DbReader` (`query_only = ON`) manteniendo estado simulado en memoria para no bloquear Caja/POS en `DbWriter`.
   - Reporte estructurado agregado de hasta 100 errores `{ entidad, indice, campo, codigo_error, mensaje }` (`422` en validación/intra-lote, `409` en conflictos de `idempotency_key` o claves en `crear_solo`/códigos cruzados).
   - Tabla *append-only* `ingesta_lotes` con `idempotency_key` (UUIDv4 `UNIQUE`) y `payload_hash` (SHA-256 canónico).

---

## 2. Migración SQLite (`migrations/0009_api_ingesta_y_tokens.sql`)

Se registra `"0009_api_ingesta_y_tokens"` en `src/db/migrations.rs`:

- **Tabla `api_tokens`:**
  ```sql
  CREATE TABLE IF NOT EXISTS api_tokens (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      usuario_id INTEGER NOT NULL REFERENCES usuarios(id) ON DELETE CASCADE,
      nombre TEXT NOT NULL,
      token_prefix TEXT NOT NULL,
      token_hash TEXT NOT NULL UNIQUE,
      creado_ts INTEGER NOT NULL,
      expira_ts INTEGER,
      ultimo_uso_ts INTEGER,
      revocada_ts INTEGER
  );
  CREATE INDEX IF NOT EXISTS idx_api_tokens_usuario_id ON api_tokens(usuario_id);
  ```
- **Tabla `ingesta_lotes` (*append-only*):**
  ```sql
  CREATE TABLE IF NOT EXISTS ingesta_lotes (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      idempotency_key TEXT NOT NULL UNIQUE,
      payload_hash TEXT NOT NULL,
      modo TEXT NOT NULL CHECK (modo IN ('crear_solo', 'upsert')),
      usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
      token_id INTEGER REFERENCES api_tokens(id),
      total_filas INTEGER NOT NULL CHECK (total_filas >= 0),
      resumen_json TEXT NOT NULL,
      creado_ts INTEGER NOT NULL
  );
  CREATE INDEX IF NOT EXISTS idx_ingesta_lotes_creado_ts ON ingesta_lotes(creado_ts DESC);
  ```
- **Triggers de inmutabilidad en `ingesta_lotes`:**
  - `trg_ingesta_lotes_no_update`: `BEFORE UPDATE ON ingesta_lotes` → `RAISE(ABORT, 'ingesta_lotes es inmutable (append-only)')`.
  - `trg_ingesta_lotes_no_delete`: `BEFORE DELETE ON ingesta_lotes` → `RAISE(ABORT, 'ingesta_lotes es inmutable (append-only)')`.

---

## 3. Seguridad, `RequireAdmin` y Ciclo de Vida de Tokens (`src/auth/`, `src/cli.rs`)

- **`src/auth/tokens.rs`:**
  - Formato de token: `erp_tok_<base64url(32 bytes OsRng)>`, `token_prefix` primeros 12 caracteres visibles, `token_hash` SHA-256 hex (reutilizando `hash_token` de `src/auth/session.rs`).
  - `create_api_token(db, usuario_id, nombre, ttl_dias) -> Result<(ApiTokenInfo, String), AuthError>`: valida que el usuario exista, esté `activo = 1` y tenga `rol = 'ADMIN'`; persiste en `DbWriter`.
  - `validate_api_token(db, raw_token) -> Result<(AuthenticatedUser, i64), AuthError>`: consulta `DbReader` (`token_hash`, `u.activo = 1`, `u.rol = 'ADMIN'`, `revocada_ts IS NULL`, `expira_ts IS NULL OR expira_ts > now`).
  - `list_api_tokens(db, usuario_id_opt)` (`DbReader`) y `revoke_api_token(db, token_id)` (`DbWriter`).
- **`src/auth/rbac.rs`:**
  - `RequireAdmin` inspecciona primero `Authorization: Bearer <token>`; si está presente, valida vía `validate_api_token` (y opcionalmente registra `token_id` en extensiones/contexto si se desea auditar en `ingesta_lotes`); si no hay header `Authorization`, cae al flujo existente de cookie `erp_session`.
  - `RequireCaja` y `RequirePos` no aceptan API tokens (los API tokens son exclusivos de `ADMIN` para ingesta).
- **`src/auth/session.rs` (`reset_admin`):**
  - Dentro de la misma transacción `execute_blocking`, además de revocar `sesiones`, ejecuta `UPDATE api_tokens SET revocada_ts = ?1 WHERE usuario_id = ?2 AND revocada_ts IS NULL`.
- **`src/cli.rs` + `src/main.rs`:**
  - Subcomando `Token { #[command(subcommand)] action: TokenCommands }` con `Create { --username, --nombre, --ttl-dias }`, `List { --username }`, `Revoke { --id }`.

---

## 4. Contratos HTTP JSON y Dominio (`src/domain/ingesta.rs`, `src/web/`)

### 4.1 `POST /api/v1/ingesta/lote`
- **Headers / Límite:** `Content-Type: application/json`; límite de lectura `2 * 1024 * 1024` bytes (`413 Payload Too Large` si excede). Si está presente el header `Idempotency-Key`, debe coincidir exactamente con `payload.idempotency_key` (`422` si difieren).
- **Request JSON:**
  - `idempotency_key`: `String` (UUIDv4 estricto validado con `uuid::Uuid::parse_str` y versión `v4`).
  - `modo`: `"crear_solo"` (default) | `"upsert"`.
  - `dry_run`: `bool` (default `false`).
  - `categorias`: `Vec<CategoriaIngestaDto>` (`nombre`, `tipo`: `"RUBRO" | "MARCA"`).
  - `proveedores`: `Vec<ProveedorIngestaDto>` (`razon_social`, `cuit: Option<String>`, `telefono: Option<String>`, `activo: Option<bool>`).
  - `clientes`: `Vec<ClienteIngestaDto>` (`nombre`, `documento: Option<String>`, `telefono: Option<String>`, `limite_credito_centavos: Option<i64>`, `activo: Option<bool>`).
  - `productos`: `Vec<ProductoIngestaDto>` (`codigo`, `tipo_codigo`: `"SKU" | "EAN13" | "OTRO"`, `codigos_secundarios: Vec<CodigoSecundarioDto>`, `nombre`, `rubro: Option<String>`, `marca: Option<String>`, `unidad_medida`, `permite_fraccion`, `costo_neto_centavos`, `ganancia_objetivo_bp`, `precio_venta_centavos: Option<i64>`, `calcular_precio_desde_costo: bool`, `flete_bp: i64`, `iva_bp: i64`, `stock_inicial_mili: i64`, `stock_minimo_mili: i64`, `activo: bool`).
- **Validaciones de dominio (`INV-MONEY-01/02`):**
  - `1 <= total_filas <= 1000`.
  - Todos los campos monetarios/tasa/stock `>= 0`.
  - Si `calcular_precio_desde_costo == false`, `precio_venta_centavos` es obligatorio (`Some(v)` con `v >= 0`). Si `true`, se calcula con `calcular_precio_cascada_half_up` (`INV-MONEY-02`).
  - Detección de duplicados intra-lote (códigos repetidos, CUITs repetidos, documentos repetidos, categorías con mismo nombre y distinto tipo).
  - Acumulación de hasta **100** errores en `Vec<IngestaErrorItem>` (`entidad`, `indice`, `campo`, `codigo_error`, `mensaje`).
- **Respuestas:**
  - `201 Created` (commit nuevo) / `200 OK` (`dry_run: true` o reintento idempotente con `idempotente: true`): devuelve `{ idempotency_key, dry_run, idempotente, modo, resumen: { categorias, proveedores, clientes, productos } }`.
  - `422 Unprocessable Entity`: errores de validación estructural/dominio/intra-lote.
  - `409 Conflict`: `idempotency_key` reutilizado con distinto `payload_hash`, clave natural existente en `crear_solo`, o código secundario perteneciente a otro producto.
  - `503 Service Unavailable`: `DbError::WriterBusyTimeout` en commit.

### 4.2 `GET /api/v1/ingesta/lotes/{idempotency_key}`
- Protegido por `RequireAdmin`. Consulta `DbReader` (`query_only = ON`) y retorna `200 OK` con `{ idempotency_key, payload_hash, modo, usuario_id, token_id, total_filas, resumen, creado_ts }` o `404 Not Found`.

### 4.3 Panel Web `/admin/tokens` (`src/web/tokens_routes.rs`, `templates/admin/tokens.html`)
- `GET /admin/tokens`: lista tokens (prefijo, nombre, fechas, estado activo/revocado/expirado) y formulario de creación.
- `POST /admin/tokens`: crea token para el admin autenticado y muestra el secreto en texto plano una única vez.
- `POST /admin/tokens/{id}/revocar`: revoca el token indicado.

---

## 5. Flujo de Ejecución (`DbReader` vs `DbWriter`)

1. **Pre-validación pura en memoria (`src/domain/ingesta.rs`):** valida UUIDv4, límites (`1..=1000`), enteros no negativos, cálculo de precios Half-Up y duplicados intra-lote.
2. **Simulación `dry_run: true` (`DbReader`):** ejecuta consultas de solo lectura contra `categorias`, `proveedores`, `clientes`, `producto_codigos` manteniendo conjuntos simulados en memoria para categorías/entidades que se crearían dentro del mismo lote. Cero contención con Caja/POS.
3. **Commit `dry_run: false` (`DbWriter`, `BEGIN IMMEDIATE` + `with_savepoint`):**
   - Calcula `payload_hash` SHA-256 canónico (excluyendo `dry_run` para que simular y luego commitear sea consistente, o sobre la estructura canónica del lote).
   - Consulta `ingesta_lotes` por `idempotency_key`: si existe con igual `payload_hash` → retorna resumen guardado (`200 OK`); si difiere → `409 Conflict`.
   - Ejecuta ordenadamente `categorias` → `proveedores` → `clientes` → `productos` + `producto_codigos` + `stock_movimientos` (solo en altas con `stock_inicial_mili > 0`). Si hay conflictos/errores, hace `ROLLBACK` atómico y devuelve `409` o `422` agregado.
   - Inserta registro inmutable en `ingesta_lotes` y commitea (`201 Created`).
   - Los triggers de `0006` (`productos_fts`) y `0008` (`estado` ↔ `activo`) mantienen índices y estados sincronizados dentro de la misma transacción.
