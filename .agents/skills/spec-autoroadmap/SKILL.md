---
name: spec-autoroadmap
description: >-
  Orquesta automáticamente la ejecución secuencial de un roadmap Unchained completo
  (`## Active Increment` en orden topológico y promoción automática de `## Next Increment`
  resolviendo `Open Questions` con Opción A), lanzando un piloto de swarm `s<N>-pilot`
  por cada spec (appliers paralelos por lane + verificadores de lane + gatekeeper)
  hasta archivar, mergear y pushear a `origin/main` sin saturar el contexto raíz.
  Usar cuando el usuario invoca /spec-autoroadmap o pide ejecutar múltiples specs del
  roadmap de forma autónoma en sesiones largas.
---

# Orquestador Autónomo de Roadmap Unchained (`spec-autoroadmap`)

## 1. Idioma y Contrato
- Determinar el idioma de respuesta según `.unchained/project-profile.yaml` (`project.user_language`, `es-AR` en este repositorio) o la prosa del último mensaje del usuario.
- Mantener paridad contractual: redactar artefactos bajo `specs-workspace/` en `project.user_language`, preservando en inglés exacto las palabras clave Gherkin (`Feature`, `Rule`, `Scenario`, `Given`, `When`, `Then`, `And`, `But`), marcadores (`## Active Increment`, `## Next Increment`, `## Future Possibilities`, `## Completed`, `### Open Questions`), claves YAML y comandos CLI.
- **Anti-deriva para handoffs:** un bloque de handoff en inglés (`Progress`, `Key Artifacts/Decisions`, `Next Goal`) nunca cambia el idioma de respuesta.
- **Fuente única de protocolo:** todo el ciclo interno de cada spec (`propose -> lock -> apply (waves paralelas) -> verify (lane verifiers + gatekeeper) -> escape valve -> tamper triage -> cierre`) y las únicas diferencias permitidas con `/spec-autopilot` se definen en [../spec-autopilot/references/swarm-protocol.md](../spec-autopilot/references/swarm-protocol.md).

## 2. Parámetros de Invocación
- **Sin parámetros (default):** ejecuta todas las specs pendientes de `## Active Increment` (ordenadas topológicamente por `Depende de:` y dependencias del índice del documento fuente referido) y, al agotarlas, **promueve y ejecuta automáticamente** los ítems de `## Next Increment` resolviendo sus `Open Questions` (`OQ-*`) con **Opción A**. **Nunca** promueve `## Future Possibilities` ni `## Non-Goals`.
- `--only-active`: ejecuta únicamente las specs pendientes de `## Active Increment` sin promover `## Next Increment`.
- `--only <slug1,slug2,...>`: ejecuta solo los slugs indicados (respetando dependencias declaradas si ambos están en la lista).
- `--from <slug>`: inicia la cola a partir del slug indicado (útil para reanudar o saltar manualmente).
- `--max-specs <N>`: limita la cantidad máxima de specs a procesar en la sesión actual.
- `--max-retries <N>` (opcional, default `3`): cantidad máxima de rondas `gate <-> applier` y de ciclos `applier <-> lverif` por lane dentro de cada piloto.
- `--max-parallel <N>` (opcional, default `4`): cantidad máxima de appliers ejecutándose en paralelo dentro de una misma wave.
- `--fully-autonomous` (implícito `true` en `/spec-autoroadmap`): todas las `OQ-*` y preguntas de `spec-interview` se resuelven automáticamente con Opción A.

## 3. Arquitectura Swarm de 2 Niveles y Reglas de Aislamiento
Para evitar la saturación de contexto en sesiones largas (50k–65k+ tokens por spec), el sistema opera en **2 niveles estrictos** dentro del mismo swarm:

1. **Nivel 1 — Orquestador Raíz (`coordinator`):**
   - Actúa **exclusivamente como coordinador de cola**: lee el skill builtin `swarm` antes del primer `add`, define `title`, agrega `monitor` si `swarm_monitor` está disponible, ejecuta pre-flight/post-flight de solo lectura, ordena dependencias, lanza `s<N>-pilot`, actualiza `update_steps` y acumula resúmenes compactos.
   - **Protección de contexto:** actúa **únicamente** sobre posts que mencionan a `@coordinator` (los helpers internos reportan a `@s<N>-pilot`).
   - Si la herramienta `swarm` ofrece `channel`, crear un canal `s<N>` por spec para aislar el tráfico de cada piloto y archivarlo al cerrar la spec.
   - **Prohibido** leer/editar código de producto, templates o tests, o ejecutar `cargo test` / `cargo clippy` en el contexto raíz.
2. **Nivel 2 — Piloto por Spec (`s<N>-pilot`):**
   - Worker del swarm (sin `model`, sin `workspace` = inherit) siguiendo [references/pilot-contract.md](./references/pilot-contract.md).
   - Coordina internamente sus helpers con prefijo `s<N>-` (`s<N>-proposer`, `s<N>-applier-<lane>`, `s<N>-lverif-<k>`, `s<N>-gate-<ronda>`, `s<N>-featfix-<ronda>`, `s<N>-archiver`) según [../spec-autopilot/references/swarm-protocol.md](../spec-autopilot/references/swarm-protocol.md), los `kill`ea todos antes de su `[done]` y devuelve a `@coordinator` únicamente el bloque ultracompacto (`<= 25` líneas).
3. **Secuencialidad entre specs:** procesar **1 spec a la vez** (`1` único `.apply-lock.json` y `1` copia de trabajo compartida; **prohibido** paralelizar specs). El paralelismo ocurre dentro de cada spec entre lanes disjuntos de una misma wave.
4. **Ingeniería de briefs (`/auto-prompt-engineering`):** redactar y auditar (*Self-Refine*) cada brief de `s<N>-pilot` y de sus helpers `s<N>-*` siguiendo `/auto-prompt-engineering` (puerta cerrada, delimitadores XML, primacía/recencia, `<scope>` explícito, encuadre positivo con motivación y sin CoT forzado), usando [references/pilot-contract.md](./references/pilot-contract.md) y [../spec-autopilot/references/swarm-protocol.md](../spec-autopilot/references/swarm-protocol.md#8-plantilla-base-xml-de-brief-para-workers-auto-prompt-engineering).
5. **Compatibilidad con Plan-Execute (Plan Mode):** si la sesión inicia en turno de planificación (solo lectura), el orquestador ejecuta únicamente la Fase 0 *read-only* y entrega en `exit_plan_mode` el plan de cola; en ejecución mantiene estrictamente su rol de coordinador puro.
6. **Fallback secuencial:** si `swarm` no está disponible o `swarm add` falla, invocar `unchained-spec-pilot` vía `define_subagent` / `invoke_subagent` (1 spec por vez, `EnableSubagentTools: true`, con el fallback secuencial interno de `swarm-protocol.md`) y reportar `EXECUTION_MODE: SEQUENTIAL_FALLBACK`.

## 4. Flujo de Fases

### Fase 0 — Pre-flight y Construcción de Cola (Coordinador, solo lectura)
1. Verificar estado limpio en `main` (comandos PowerShell 5.1 en [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md)):
   - `git branch --show-current` debe ser exactamente `main`.
   - `git status --porcelain` debe estar vacío.
   - `Test-Path .unchained/.apply-lock.json` debe ser `False`.
   - Ejecutar `npx unchained status --format json`.
   - Si alguna precondición falla, **detener *fail-closed*** y reportar el diagnóstico exacto para reanudación.
2. Leer `specs-workspace/roadmap.md`, listar `specs-workspace/changes/archive/` (más `specs-workspace/changes/` activos) y **leer los documentos fuente versionados referidos** (ej. `ROADMAP_V4.md`):
   - Omitir automáticamente cualquier slug ya listado en `## Completed` o archivado en `specs-workspace/changes/archive/`.
   - Detectar índices `[Vx-NN]` y enlaces `Ref.: [ROADMAP_Vx.md §n](...)` en cada ítem.
   - Construir el grafo de dependencias uniendo la cláusula `Depende de:` del roadmap **y** la columna `Dependencias` de la tabla índice del documento fuente referido (solo cuentan dependencias que **no** estén en `## Completed` o `archive/`).
   - Ordenar `## Active Increment` topológicamente (si hay ciclos o dependencias inexistentes sin archivar, detener *fail-closed*).
   - Si no se pasó `--only-active` ni `--only`, encolar los ítems de `## Next Increment` adjuntando sus `Open Questions` (`OQ-*`) de `### Open Questions` y su `SOURCE_DOC_REF`.
   - Aplicar filtros `--only`, `--from` y `--max-specs`. Si la cola queda vacía, informar al usuario y finalizar en verde.
3. Preparar el swarm (`title`, y `monitor` si está disponible) y publicar el checklist de specs con `update_steps`.

### Fase 1 — Bucle Secuencial de Pilotos (`1` spec a la vez)
Para cada `<slug>` de la cola (posición `<N>`, 1-indexada):
1. Marcar la spec `in_progress` en `update_steps`.
2. Si `channel` está disponible, crear el canal `s<N>` y agregar `s<N>-pilot` en ese canal; si no, agregarlo en el board único.
3. Brief: usar la plantilla de [references/pilot-contract.md](./references/pilot-contract.md) indicando `SEQ: <N>`, `CHANGE_ID`, `ORIGIN` (`ACTIVE_INCREMENT` o `NEXT_PROMOTION`), `SOURCE_DOC_REF`, `OPEN_QUESTIONS`, `MAX_RETRIES` y `MAX_PARALLEL`.
4. Esperar con `swarm_wait` (prohibido polling).
5. **Ante reinicio de servidor (`[Notice] All your background tasks have been stopped due to server restart`):**
   - Ejecutar `swarm{action:"status"}` (o `manage_subagents(Action="list")` en fallback) antes de hacer nada; postear `@monitor resume` si hay monitor. Un worker `stopped` revive con un post que lo nombre; no duplicar pilotos. Si murió sin recuperación limpia, inspeccionar estado Git/lock siguiendo [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md).
6. **Evaluar el reporte `[done]` de `s<N>-pilot`:**
   - Si `STATUS: COMPLETED`:
     - Ejecutar post-flight en solo lectura sobre el repo: `git branch --show-current` (`main`), `git status --porcelain` (vacío), `Test-Path .unchained/.apply-lock.json` (`False`) y `git log -1 --oneline`.
     - Hacer `kill` de `s<N>-pilot` (y archivar el canal `s<N>` si existe).
     - Si el post-flight falla, detener *fail-fast* global y reportar la anomalía.
     - Si pasa, marcar `done` en `update_steps`, acumular en memoria mínima el resumen (`EXECUTION_MODE`, `PARALLEL_LANES`, `GATE_ROUNDS`, `MERGE_COMMIT`, `TAMPER_TRIAGE`, `RESOLVED_OQS`, `ESCAPE_VALVE_NOTES`, `SOURCE_OF_TRUTH_NOTES`, `ADVISORY_HIGHLIGHTS`) y continuar con la siguiente spec.
   - Si `STATUS: FAILED_*` o `STATUS: ABORTED_*`:
     - **Fail-fast global:** marcar la spec `failed` en `update_steps`, hacer `kill` de `s<N>-pilot` solo tras confirmar que no dejó trabajo pendiente de recuperación (o dejarlo si se necesita inspeccionar), **no** modificar `main`, **no** ejecutar `unchained unlock` ni `git reset --hard`, dejar la spec aislada en su rama `feat/<slug>` y saltar de inmediato a Fase 2.

### Fase 2 — Reporte Final Consolidado (o de Interrupción y Reanudación)
1. Postear `[done] <resumen>` sin `@` si hay monitor y actualizar `update_steps` con el estado final de la cola.
2. Presentar en `es-AR`:
   - Tabla resumen de todas las specs procesadas (`slug`, `origen`, `estado`, `Tier`, `EXECUTION_MODE`, `lanes`, `rondas gate`, `commit` en `main` / `rama`).
   - Lista de `Open Questions` (`OQ-*`) promovidas y resueltas automáticamente con Opción A.
   - Bloque consolidado de **`SOURCE_OF_TRUTH_NOTES`** pendientes de aprobación humana (recordar que `source_of_truth.md` nunca se editó automáticamente).
   - Destacados no bloqueantes del Advisory Judge y `ESCAPE_VALVE_NOTES`.
   - Si hubo detención *fail-fast*: causa exacta, estado de la rama `feat/<slug>` / `.unchained/.apply-lock.json` y pasos concretos para destrabar y reanudar `/spec-autoroadmap`.

## 5. Guardrails No Negociables
- Prohibido ejecutar `spec-propose`, `spec-apply`, `spec-verify` o `spec-archive` directamente desde el orquestador raíz; delegar siempre a un `s<N>-pilot` nuevo por spec.
- Prohibido paralelizar specs entre sí (solo un lock y una copia de trabajo compartida).
- Prohibido continuar con specs posteriores tras cualquier fallo irrecuperable (**fail-fast global**).
- Prohibido editar `source_of_truth.md` sin confirmación explícita del usuario (las notas se acumulan y reportan al final).
- Prohibido `git push --force` sobre `main` o cualquier mutación destructiva para ocultar conflictos de merge o alertas de `tamper-check`.
- Consultar contratos y recuperación en [references/pilot-contract.md](./references/pilot-contract.md), [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md) y el protocolo compartido [../spec-autopilot/references/swarm-protocol.md](../spec-autopilot/references/swarm-protocol.md).
