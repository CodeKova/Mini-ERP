# Tareas de Implementación: `mcp-carga-agentica-datasets`

## Tasks

- [x] 1. **Dominio MCP, cálculo de impacto Half-Up y `McpConfirmationStore` (`src/domain/mcp.rs`, `src/domain/mod.rs`, `src/config.rs`)**
  - Definir los contratos de entrada/salida de las 5 herramientas MCP (`ingesta_esquema`, `catalogo_consultar`, `ingesta_simular`, `ingesta_confirmar`, `ingesta_consultar_lote`) con enteros exactos `i64` (`*_centavos`, `*_bp`, `*_mili`) y prohibición estricta de `f32`/`f64`.
  - Implementar el cálculo exacto de variaciones de precio en `Basis Points` (`rust_decimal` + `RoundingStrategy::MidpointAwayFromZero`) para `IngestaImpactoPreview`.
  - Implementar `McpConfirmationStore` efímero en memoria (`Arc<Mutex<...>>`) con TTL configurable (`ERP_MCP_CONFIRM_TTL_SECS`, default `900` s), tope máximo de entradas con purga automática y consumo atómico de un solo uso ligado a `(usuario_id, token_id, idempotency_key, modo, payload_hash)`.
  - Verify: `cargo test --lib domain::mcp; cargo test --lib config::`

- [x] 2. **Repositorio de introspección y simulación con impacto sobre `DbReader` (`src/db/mcp_repo.rs`, `src/db/ingesta_repo.rs`, `src/db/mod.rs`)**
  - Implementar consultas de solo lectura sobre `DbReader` (`query_only = ON`) para `catalogo_consultar` cubriendo `productos` (con códigos, precios, stock y categorías), `categorias`, `proveedores` y `clientes`.
  - Extender `ingesta_repo` (o componer en `mcp_repo`) para generar `IngestaImpactoPreview` durante `ingesta_simular` exclusivamente sobre `DbReader` sin adquirir `DbWriter`.
  - Verify: `cargo test --lib db::mcp_repo; cargo test --lib db::ingesta_repo`

- [x] 3. **Endpoint Streamable HTTP `POST /mcp` y registro en `AppState`/`Router` (`src/web/mcp_routes.rs`, `src/web/mod.rs`, `src/web/routes.rs`)**
  - Exponer `POST /mcp` protegido por `RequireAdmin` (`Authorization: Bearer <token>` o cookie `erp_session` `ADMIN`) y `GET /mcp` con `405 Method Not Allowed` (`Allow: POST`), aplicando el límite de `2 MiB` (`413 Payload Too Large`).
  - Implementar despacho JSON-RPC 2.0 (`initialize`, `notifications/initialized`, `ping`, `tools/list`, `tools/call`) con mapeo claro de errores de protocolo y errores estructurados de dominio (`isError: true`).
  - Registrar `mcp_confirmations: McpConfirmationStore` en `AppState` y montar `mcp_router()` en `build_router`.
  - Verify: `cargo test --lib web::mcp_routes`

- [x] 4. **Suite de integración HTTP/MCP y escenarios BDD `cucumber-rs` (`tests/mcp_ingesta_integration.rs`, `tests/steps/mcp_ingesta_steps.rs`, `tests/steps/mod.rs`)**
  - Cubrir autenticación Bearer/`erp_session`, tokens revocados/expirados, RBAC `CAJA`/`VENDEDOR` (`403`), las 5 tools MCP, cálculo de `variacion_bp`, rechazo de confirmaciones inválidas/expiradas/reutilizadas/otro-admin/payload-alterado, concurrencia de doble confirmación e idempotencia post-commit en `TempDir` + Axum *in-process*.
  - Implementar los pasos BDD faltantes reutilizando los existentes de `api-ingesta-datos` y ejecutar la feature bajo `cucumber-rs`.
  - Verify: `cargo test --test mcp_ingesta_integration; $env:BDD_FEATURES_PATH='specs-workspace/changes/mcp-carga-agentica-datasets/features'; cargo test --test bdd; Remove-Item Env:BDD_FEATURES_PATH`

- [x] 5. **Sincronización documental aprobada (`source_of_truth.md`, `README.md`)**
  - Actualizar la Sección 2.1 de `source_of_truth.md` (con aprobación explícita del usuario) incorporando la ruta `/mcp` en el stack congelado.
  - Documentar en `README.md` la configuración de clientes MCP Streamable HTTP (`POST /mcp`), la variable `ERP_MCP_CONFIRM_TTL_SECS` y las 5 herramientas disponibles.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test`

- [x] 6. **Compuertas finales de calidad e invariantes**
  - Confirmar compilación limpia sin warnings, suite Rust completa, ausencia de `f32`/`f64` en `src/domain/**` y `src/db/**`, y compuertas Unchained en verde.
  - Verify: `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

## Must-Be-True

- `INV-DB-01` / `INV-DB-02` / `INV-DB-03`: El servidor MCP corre embebido en el único proceso `erp-mini serve`; `ingesta_esquema`, `catalogo_consultar`, `ingesta_simular` e `ingesta_consultar_lote` operan exclusivamente en `DbReader` (`query_only = ON`); `ingesta_confirmar` escribe serializado en `DbWriter` (`BEGIN IMMEDIATE`, `WAL + FULL`) manteniendo idempotencia persistente en `ingesta_lotes`.
- `INV-MONEY-01` / `INV-MONEY-02`: Cero `f32`/`f64` en `src/domain/**`, `src/db/**` y esquemas JSON MCP; variaciones de precio calculadas en `Basis Points` con `rust_decimal` + `RoundingStrategy::MidpointAwayFromZero`.
- `INV-PERF-01`: Tope de `1.000` filas / `2 MiB` preservado en MCP y `McpConfirmationStore` con capacidad máxima acotada y purga automática de expirados para proteger equipos de 4 GB RAM.
- `INV-SEC-01`: `POST /mcp` protegido por `RequireAdmin` (`403` para `CAJA`/`VENDEDOR`) y política *human-in-the-loop* en 2 pasos con `confirmation_token` de un solo uso ligado a autor y `payload_hash`.
- Pirámide de tests: `<= 10%` UI E2E; cobertura concentrada en tests unitarios, integración HTTP/DB y BDD `cucumber-rs`.
- `cargo clippy --all-targets -- -D warnings`, `cargo test` y `npx unchained check-invariants` pasan sin errores ni tests ignorados.
