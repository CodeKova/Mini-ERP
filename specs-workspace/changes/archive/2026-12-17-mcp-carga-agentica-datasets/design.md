# Diseño Técnico: `mcp-carga-agentica-datasets`

## 1. Contexto y Decisiones Congeladas (`/spec-interview`: `1A–5A`)

Este incremento agrega un servidor **MCP (*Model Context Protocol*)** embebido dentro del monolito `erp-mini serve` para habilitar la carga agéntica de datasets heterogéneos sobre la frontera transaccional ya consolidada en `api-ingesta-datos`, preservando estrictamente `INV-DB-01/02/03`, `INV-MONEY-01/02`, `INV-PERF-01` e `INV-SEC-01`.

Decisiones cerradas:
1. **Transporte y topología `INV-DB-02` (`1A`):** Endpoint **MCP Streamable HTTP** (`POST /mcp`) dentro de Axum (`erp-mini serve`). Garantiza por construcción un único proceso OS contra SQLite, reutiliza `AppState`, `RequireAdmin` (`Authorization: Bearer <token>` o cookie `erp_session` `ADMIN`), `DbReader` y `DbWriter`, sin agregar crates cliente HTTP ni SDKs externos pesados.
2. **Política *human-in-the-loop* (`2A`):** Flujo obligatorio en 2 pasos (`ingesta_simular` → `ingesta_confirmar`) mediante `confirmation_token` opaco de un solo uso ligado a `(usuario_id, token_id, idempotency_key, payload_hash, modo)` + reporte de impacto económico (`IngestaImpactoPreview`) con variaciones de precio en `Basis Points` (`rust_decimal` + `MidpointAwayFromZero`).
3. **Alcance de herramientas (`3A`):** Exactamente **5 tools** JSON estructuradas (`ingesta_esquema`, `catalogo_consultar`, `ingesta_simular`, `ingesta_confirmar`, `ingesta_consultar_lote`). El agente cliente normaliza CSV/planillas antes de invocar; el servidor no parsea archivos crudos.
4. **Estado del token de confirmación (`4A`):** `McpConfirmationStore` efímero en memoria en `AppState` (`Arc<Mutex<...>>`, TTL default `900` s = 15 min, tope máximo acotado con purga de expirados para cuidar notebooks de 4 GB de RAM). Cero escrituras SQLite en `dry-run`. Ante reintento post-commit con igual `idempotency_key` y `payload_hash`, responde idempotente vía `ingesta_lotes`.
5. **`source_of_truth.md` (`5A`):** Aprobación explícita para actualizar la Sección 2.1 de `source_of_truth.md` incorporando `/mcp` junto con `README.md` y `specs-workspace/roadmap.md`.

---

## 2. Example Mapping

- **Regla 1 — Autenticación `ADMIN` y proceso único:**
  - *Ejemplo:* Un cliente MCP con `Authorization: Bearer erp_tok_...` válido llama a `initialize` y `tools/list` en `POST /mcp` → recibe las 5 herramientas.
  - *Negativos:* Token revocado/expirado → `401 Unauthorized`; rol `CAJA` o `VENDEDOR` → `403 Forbidden`.
- **Regla 2 — Introspección en `DbReader`:**
  - *Ejemplo:* `ingesta_esquema` devuelve límites (`1000` filas, `2 MiB`), enteros exactos (`*_centavos`, `*_bp`, `*_mili`) y flujo en 2 pasos. `catalogo_consultar` busca `"CAB-25"` en `DbReader` sin tocar `DbWriter`.
- **Regla 3 — Simulación, impacto en `Basis Points` y emisión de token:**
  - *Ejemplo:* Producto activo `"CAB-25"` a `15000` centavos simulado en `upsert` a `19500` centavos (con `stock_inicial_mili: 99000`) → `variacion_bp = +3000` (`+30,00 %`), `stock_preservado_productos = 1`, emite `confirmation_token`.
  - *Borde:* Si `precio_actual_centavos == 0`, `variacion_bp` es `None` (evita división por cero); si el lote tiene errores de validación (ej. `costo_neto_centavos: -100`), responde error estructurado `isError: true` sin emitir `confirmation_token`.
- **Regla 4 — Confirmación *human-in-the-loop* e idempotencia:**
  - *Negativos:* Token desconocido (`CONFIRMATION_TOKEN_INVALIDO`), expirado (`CONFIRMATION_TOKEN_EXPIRADO`), ya consumido (`CONFIRMATION_TOKEN_CONSUMIDO`), de otro usuario/token (`CONFIRMATION_TOKEN_AUTOR_INVALIDO`) o payload alterado (`CONFIRMATION_PAYLOAD_MISMATCH`) → rechazo sin mutar SQLite.
  - *Idempotencia:* Reintento tras commit exitoso con igual `idempotency_key` y `payload_hash` → responde `idempotente: true` consultando `ingesta_lotes` sin duplicar datos.

---

## 3. Transporte MCP Streamable HTTP (`src/web/mcp_routes.rs`, `src/web/routes.rs`)

- **Rutas registradas en `build_router` (`src/web/routes.rs`):**
  - `POST /mcp` protegido por `RequireAdmin` + `Option<Extension<ApiTokenId>>`.
  - `GET /mcp` devuelve `405 Method Not Allowed` con header `Allow: POST` (sin canal push SSE no solicitado).
- **Límite y formato HTTP:**
  - Lee body con `to_bytes(body, MAX_PAYLOAD_BYTES)` (`2 MiB` → `413 Payload Too Large` si excede).
  - JSON-RPC 2.0 sobre `application/json`.
- **Métodos JSON-RPC soportados:**
  - `initialize`: responde `protocolVersion: "2025-03-26"`, `capabilities: { tools: { listChanged: false } }`, `serverInfo: { name: "erp-mini-mcp", version: env!("CARGO_PKG_VERSION") }`.
  - `notifications/initialized`: responde `202 Accepted` sin cuerpo.
  - `ping`: responde `{}`.
  - `tools/list`: devuelve las 5 herramientas con `name`, `description` e `inputSchema` JSON Schema estricto (tipos `integer` para dinero/tasa/stock, sin `number` flotante).
  - `tools/call`: despacha por `params.name` y `params.arguments`.
- **Errores JSON-RPC vs. errores de dominio:**
  - Errores de protocolo (`-32700` parse error, `-32600` invalid request, `-32601` method/tool not found, `-32602` invalid params).
  - Errores de negocio/validación/confirmación dentro de `tools/call` devuelven resultado JSON-RPC exitoso con `isError: true`, `content: [{ type: "text", text }]` y `structuredContent: { codigo_error, mensaje, errores? }` para auto-corrección agéntica.

---

## 4. Catálogo de 5 Herramientas (`src/domain/mcp.rs`, `src/db/mcp_repo.rs`)

1. **`ingesta_esquema` (`{}`):** Devuelve versión del contrato, reglas de `modo` (`crear_solo` | `upsert`), campos obligatorios/opcionales por entidad (`categorias`, `proveedores`, `clientes`, `productos`), unidades enteras exactas (`*_centavos`, `*_bp`, `*_mili`), límites (`1000` filas, `2 MiB`), preservación de `stock_mili` en `upsert` y flujo obligatorio en 2 pasos.
2. **`catalogo_consultar` (`{ entidad, query?, limit?, solo_activos? }`):**
   - `entidad`: `"productos" | "categorias" | "proveedores" | "clientes"`.
   - `limit`: `1..=100` (default `25`), `solo_activos`: `bool` (default `false`).
   - Ejecuta exclusivamente en `DbReader` (`query_only = ON`) devolviendo códigos, precios, stock, categorías, CUIT o documento según entidad.
3. **`ingesta_simular` (`IngestaLoteSinDryRun`):**
   - Valida con `validar_y_normalizar_lote` forzando `dry_run = true`.
   - Simula en `DbReader` (`simular_lote_con_impacto`) produciendo `IngestaImpactoPreview`: `resumen`, `total_filas`, `stock_preservado_productos`, `variaciones_precio[]` (`codigo`, `nombre`, `precio_actual_centavos`, `precio_nuevo_centavos`, `diferencia_centavos`, `variacion_bp: Option<i64>`) y `max_variacion_precio_bp`.
   - Cálculo de `variacion_bp` (`INV-MONEY-01/02`): cuando `precio_actual_centavos > 0`, usa `Decimal::from(diff) * Decimal::from(10_000) / Decimal::from(precio_actual)` redondeado a 0 decimales con `RoundingStrategy::MidpointAwayFromZero`.
   - Si el `idempotency_key` ya existe en `ingesta_lotes` con igual `payload_hash`, responde `idempotente: true` sin emitir token nuevo; si difiere, retorna `IDEMPOTENCY_KEY_CONFLICT`. Si es lote nuevo válido, emite `confirmation_token` (`mcp_cfm_<base64url(32 bytes OsRng)>`) y `expira_ts`.
4. **`ingesta_confirmar` (`{ confirmation_token, lote }`):**
   - Valida `lote` con `validar_y_normalizar_lote` (`dry_run = false`).
   - Verifica primero si `idempotency_key` ya existe en `ingesta_lotes`: si coincide `payload_hash`, retorna `idempotente: true` con el resumen guardado; si difiere, `IDEMPOTENCY_KEY_CONFLICT`.
   - Para lotes nuevos, consume atómicamente el `confirmation_token` en `McpConfirmationStore` validando existencia, no expiración, no reutilización, coincidencia de `(usuario_id, token_id)`, `idempotency_key`, `modo` y `payload_hash`.
   - Ejecuta `ejecutar_lote_ingesta(&state.db, lote, user.user_id, token_id)` en `DbWriter`.
5. **`ingesta_consultar_lote` (`{ idempotency_key }`):**
   - Valida UUIDv4 y consulta `obtener_lote_ingesta` sobre `DbReader`.

---

## 5. `McpConfirmationStore` (`src/domain/mcp.rs`, `src/config.rs`, `src/web/routes.rs`)

- **Estructura en memoria:** `AppState` incorpora `mcp_confirmations: McpConfirmationStore` (`Arc<Mutex<McpConfirmationInner>>`).
- **Configuración:** `Config.mcp_confirm_ttl_secs: u64` (default `900`, variable `ERP_MCP_CONFIRM_TTL_SECS`, validada `> 0`).
- **Ciclo de vida y memoria acotada:**
  - `MAX_PENDING_CONFIRMATIONS = 256` (y registro acotado de tokens recientemente consumidos dentro del TTL para distinguir `CONFIRMATION_TOKEN_CONSUMIDO` de `CONFIRMATION_TOKEN_INVALIDO`).
  - Antes de emitir un token nuevo, purga entradas expiradas; si alcanza el tope, evicta la más antigua.
  - Consumo atómico bajo `Mutex`: solo un request concurrente puede consumir el token válido; un segundo intento simultáneo recibe `CONFIRMATION_TOKEN_CONSUMIDO`.

---

## 6. Estrategia de Pruebas (`<= 10%` UI E2E)

- **Unitarias (`src/domain/mcp.rs`, `src/db/mcp_repo.rs`):** cálculo `variacion_bp` Half-Up, casos límite de `McpConfirmationStore` (expiración, consumo concurrente, autor distinto, payload alterado, evicción) y consultas `DbReader`.
- **Integración (`tests/mcp_ingesta_integration.rs`):** Axum *in-process* con SQLite en `TempDir` validando `POST /mcp`, `GET /mcp` (`405`), `RequireAdmin` Bearer/cookie, RBAC `CAJA`/`VENDEDOR`, las 5 tools, payload `> 2 MiB` (`413`) e idempotencia.
- **BDD (`tests/steps/mcp_ingesta_steps.rs`):** 12 escenarios declarativos en `cucumber-rs` apuntando a `specs-workspace/changes/mcp-carga-agentica-datasets/features` y luego consolidados en `specs-workspace/specs`.
