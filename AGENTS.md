# Guía Operativa de `erp-mini` (`AGENTS.md`)

**`erp-mini`** (Mini-ERP) es un sistema de gestión comercial y punto de venta (**monolito local offline-first sobre red LAN**) construido con **Rust + Axum + MiniJinja + HTMX + Isla JS Vanilla + SQLite ≥ 3.51.3**. La referencia funcional y arquitectónica canónica está en [source_of_truth.md](source_of_truth.md).

## Gobernanza Dual (Unchained)

- **Plano Duro (`.unchained/`):**
  - `.unchained/project-profile.yaml`: identidad (`erp-mini`), idioma (`es-AR`), glosario ubicuo y globs de pasos (`tests/steps/**/*.rs`).
  - `.unchained/invariants.yaml`: comandos verificables (`invariants: []` en esta etapa pre-código; registrar `cargo test` y `cargo clippy --all-targets -- -D warnings` apenas `core-bootstrap-sqlite` cree `Cargo.toml`), rutas bloqueadas durante `apply` y detección anti-tamper.
  - `.unchained/hooks.yaml`: configuración de guard-hook para `antigravity`.
  - `.unchained/wires/`: manifiestos aislados por fase (`spec-explore.yaml`, `spec-propose.yaml`, `spec-apply.yaml`, `spec-verify.yaml`).
- **Plano Blando (`.unchained/project-guidelines.md`):** preferencias, prohibiciones y criterios dependientes de contexto (`< 100` líneas).

## Reglas del Repositorio (`.agents/rules/`)

- `user-language.md`: respuestas y artefactos en `es-AR` (con palabras clave Gherkin y marcadores de contrato en inglés).
- `git-branch-workflow.md`: ramas `feat/<change-id>` / `fix/<id>` desde `main`, merge y push automático a `origin/main` al finalizar `/spec-archive` en verde (prohibido `force-push`).
- `gherkin-semantics.md`: Gherkin en inglés + prosa declarativa en `es-AR` alineada al glosario ubicuo.
- `post-verify-docs-sync.md`: sincronización de `roadmap.md`, `invariants.yaml` y documentación tras `/spec-verify` y `/spec-archive`.
- `delta-yaml-contract.md`: contrato de `delta.yaml` con contenido Gherkin literal y validación `--dry-run`.
- `source-of-truth-and-docs.md`: apego estricto a `source_of_truth.md` (actualizable solo con confirmación del usuario) y actualización continua de la documentación pertinente.
- `codemode-graphify.md`: uso obligatorio de `/codemode-graphify` (panorama *graph-first* del código con Graphify primero + tool calling encadenado) en `/spec-apply` y `/spec-verify` sobre cambios de código.
- `modern-web-guidance.md`: uso obligatorio de `/modern-web-guidance` al iniciar cualquier tarea o consulta sobre interfaz (UI) o experiencia de usuario (UX).
- `tamper-triage-protocol.md`: protocolo de triage ante alertas de `unchained tamper-check` en *step definitions* (`TAMPER_CONFIRMED` fail-closed vs. `LEGITIMATE_TEST_EXTENSION` con re-sellado y re-verificación limpia).

## Flujo de Especificaciones y Compuertas CLI

1. Planificar horizontes en `specs-workspace/roadmap.md` (`now`, `next`, `future`).
2. Proponer cambios en `specs-workspace/changes/<change-id>/` (`/spec-propose`, generando `tasks.md` con `## Parallel Execution Plan`), aplicar con ATDD (`/spec-apply`), verificar (`/spec-verify`) y archivar hacia `specs-workspace/specs/` (`/spec-archive`).
3. Opcionalmente, orquestar automáticamente el ciclo completo con **swarm** (`proposer -> lock -> appliers paralelos por lane + verificadores de lane -> gatekeeper en sesión limpia`, protocolo compartido en `.agents/skills/spec-autopilot/references/swarm-protocol.md`) mediante `/spec-autopilot <change-id> [--max-parallel N]` (`.agents/skills/spec-autopilot/SKILL.md`) hasta dejar el cambio listo para `/spec-archive`.
4. Para ejecutar automáticamente un roadmap completo (`Active Increment` + promoción de `Next Increment` con paridad total de protocolo), usar `/spec-autoroadmap [--max-parallel N]` (`.agents/skills/spec-autoroadmap/SKILL.md`), que lanza un piloto de swarm `s<N>-pilot` por cada spec hasta archivar, mergear y pushear a `origin/main`.
5. Compuertas obligatorias (en PowerShell usar `npx unchained`):
   - `npx unchained sync --update-lock`
   - `npx unchained check-invariants`
   - `npx unchained lint specs-workspace/specs --corpus`
   - `npx unchained doctor`

## Invariantes Arquitectónicas No Negociables

- `INV-DB-01` / `INV-DB-02` / `INV-DB-03`: SQLite `WAL` + `synchronous = FULL`, escritor único serializado separado del pool `query_only = ON`, e `idempotency_key` UUIDv4 único en toda operación monetaria.
- `INV-MONEY-01` / `INV-MONEY-02`: prohibido `float`/`f64`; usar `i64` (centavos, basis points, mili-unidades) + `rust_decimal` con `MidpointAwayFromZero`.
- `INV-PERF-01` / `INV-SEC-01`: desnormalización transaccional atómica (`< 5 ms` en alertas) y RBAC/topes validados en backend con Argon2id.
