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
disable-model-invocation: true
---

# Orquestador Autónomo de Roadmap Unchained (`spec-autoroadmap`)

## Language Check (First Step)
1. Determine the response language before any other step: use the prose language of the user's latest message, or fall back to `project.user_language` in `.unchained/project-profile.yaml` (or the active conversation language; English only in a new unconfigured session).
2. **Anti-drift rule for handoffs:** A pasted handoff block in English (`Progress`, `Key Artifacts/Decisions`, `Next Goal`) **never** switches the response language; continue responding in the user's language.
3. Keep contract parity: author `specs-workspace/` artifacts in `project.user_language` while preserving machine-contract markers (`## Active Increment`, `## Next Increment`, `## Future Possibilities`, `## Completed`, `### Open Questions`), YAML keys, CLI commands, and Gherkin keywords (`Feature`, `Rule`, `Scenario`, `Given`, `When`, `Then`, `And`, `But`) in exact English.

## 1. Fuente Única de Protocolo (`D3`)
Todo el ciclo interno de cada spec (`propose -> lock -> apply (waves paralelas) -> verify (lane verifiers + gatekeeper) -> escape valve -> tamper triage -> cierre`), el **Blackboard tipado `4A`** (`.unchained/.swarm-tmp/<change-id>/{state.json,briefs/,handoffs/,digests/,logs/}` vía `unchained swarm brief|packet|digest` con eventos de board de `1–3` líneas) y las únicas diferencias permitidas con `/spec-autopilot` se definen exclusivamente en [../spec-autopilot/references/swarm-protocol.md](../spec-autopilot/references/swarm-protocol.md). No duplicar ni sobrescribir esas reglas aquí.

## 2. Parámetros de Invocación
- **Sin parámetros (default):** ejecuta todas las specs pendientes de `## Active Increment` (ordenadas topológicamente por `Depende de:`) y, al agotarlas, **promueve y ejecuta automáticamente** los ítems de `## Next Increment` (también ordenados topológicamente por `Depende de:`) resolviendo sus `Open Questions` asociadas con **Opción A**. **Nunca** promueve `## Future Possibilities`.
- `--only-active`: ejecuta únicamente las specs pendientes de `## Active Increment` sin promover `## Next Increment`.
- `--only <slug1,slug2,...>`: ejecuta solo los slugs indicados (respetando dependencias declaradas si ambos están en la lista).
- `--from <slug>`: inicia la cola a partir del slug indicado (útil para reanudar o saltar manualmente).
- `--max-specs <N>`: limita la cantidad máxima de specs a procesar en la sesión actual.
- `--max-retries <N>` (opcional, default `3`): cantidad máxima de rondas `gate <-> applier` y de ciclos `applier <-> lverif` por lane dentro de cada piloto.
- `--max-parallel <N>` (opcional, default `4`): cantidad máxima de appliers ejecutándose en paralelo dentro de una misma wave.
- `--fully-autonomous` (implícito `true` en `/spec-autoroadmap`): todas las `Open Questions` y preguntas de `spec-interview` se resuelven automáticamente con Opción A.

## 3. Arquitectura Swarm de 2 Niveles y Reglas de Aislamiento
Para evitar la saturación de contexto en sesiones largas, el sistema opera en **2 niveles estrictos** dentro del mismo swarm:

1. **Nivel 1 — Orquestador Raíz (`coordinator`):**
   - Actúa **exclusivamente como coordinador de cola**: lee el skill builtin `swarm` antes del primer `add`, define `title`, agrega `monitor` si `swarm_monitor` está disponible, ejecuta pre-flight/post-flight de solo lectura, ordena dependencias, lanza `s<N>-pilot`, actualiza `update_steps` y acumula resúmenes compactos.
   - **Protección de contexto:** actúa **únicamente** sobre posts que mencionan a `@coordinator` (los helpers internos reportan a `@s<N>-pilot`).
   - Si la herramienta `swarm` ofrece `channel`, crear un canal `s<N>` por spec para aislar el tráfico de cada piloto y archivarlo al cerrar la spec.
   - Delegar toda lectura/edición de código de producto, tests y ejecución de `pnpm build` / `pnpm test` / `pnpm lint` a los helpers `s<N>-*` (preserva el contexto raíz libre para coordinar sesiones largas).
2. **Nivel 2 — Piloto por Spec (`s<N>-pilot`):**
   - Worker del swarm (sin `model`, sin `workspace` = inherit) siguiendo [references/pilot-contract.md](./references/pilot-contract.md).
   - Coordina internamente sus helpers con prefijo `s<N>-` (`s<N>-proposer`, `s<N>-applier-<lane>`, `s<N>-lverif-<k>`, `s<N>-gate-<ronda>`, `s<N>-featfix-<ronda>`, `s<N>-archiver`) según [../spec-autopilot/references/swarm-protocol.md](../spec-autopilot/references/swarm-protocol.md), los `kill`ea todos antes de su `[done]` y devuelve a `@coordinator` únicamente el bloque ultracompacto (`<= 25` líneas).
3. **Secuencialidad entre specs:** procesar **1 spec a la vez** (existe `1` único `.apply-lock.json` y `1` copia de trabajo compartida, por lo que serializar specs evita colisiones de lock y de git). El paralelismo ocurre dentro de cada spec entre lanes disjuntos de una misma wave.
4. **Ingeniería de briefs (contrato interno `auto-prompt-engineering`):** redactar y auditar (*Self-Refine* consultivo) cada brief de `s<N>-pilot` y de sus helpers `s<N>-*` siguiendo el contrato interno [../auto-prompt-engineering/SKILL.md](../auto-prompt-engineering/SKILL.md) y el checklist APE local en [../spec-autopilot/references/swarm-protocol.md](../spec-autopilot/references/swarm-protocol.md#8-plantilla-base-xml-de-brief-para-workers-auto-prompt-engineering) (puerta cerrada, delimitadores XML, primacía/recencia, `<scope>` explícito, encuadre positivo con motivación y briefs por delta).
5. **Compatibilidad con Plan-Execute (Plan Mode):** si la sesión inicia en turno de planificación (solo lectura), el orquestador ejecuta únicamente la Fase 0 *read-only* y entrega en `exit_plan_mode` el plan de cola; en ejecución mantiene estrictamente su rol de coordinador puro.
6. **Fallback secuencial:** si `swarm` no está disponible o `swarm add` falla, invocar `unchained-spec-pilot` vía `define_subagent` / `invoke_subagent` (1 spec por vez, `EnableSubagentTools: true`, con el fallback secuencial interno de `swarm-protocol.md`) y reportar `EXECUTION_MODE: SEQUENTIAL_FALLBACK`.

## 4. Flujo de Fases

### Fase 0 — Pre-flight, Bootstrap de Roadmap y Construcción de Cola (Coordinador)
1. Verificar estado limpio en `main` (comandos PowerShell 5.1 en [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md)):
   - `git branch --show-current` debe ser exactamente `main`.
   - `git status --porcelain` debe estar vacío.
   - `Test-Path .unchained/.apply-lock.json` debe ser `False`.
   - Ejecutar `node bin/unchained.js status --format json`.
   - Si alguna precondición falla, **detener *fail-closed*** y reportar el diagnóstico exacto para reanudación.
2. **Bootstrap automático de roadmap (antes de crear cualquier rama `feat/`):**
   - Comprobar `Test-Path specs-workspace/roadmap.md` y `Test-Path specs-workspace/roadmap-sot.md`.
   - Si falta cualquiera de los dos: invocar un subagente dedicado (`roadmap-bootstrap` / `unchained-roadmap-bootstrap`) que ejecute el flujo completo de `/spec-roadmap` (2 rondas fijas de 5 preguntas `A/B/C` al usuario, creación/actualización de `specs-workspace/roadmap.md` y `specs-workspace/roadmap-sot.md`, y `node bin/unchained.js roadmap-index --reindex`).
   - Validar `node bin/unchained.js roadmap-index --check` en verde antes de construir la cola o crear ramas `feat/<slug>`. Si el usuario cancela o falla el índice, **detener *fail-closed*** sin crear ramas.
3. Leer `specs-workspace/roadmap.md`, listar `specs-workspace/changes/archive/` (más `specs-workspace/changes/` activos) y **extraer el índice de rangos de `specs-workspace/roadmap-sot.md`**:
   - Omitir automáticamente cualquier `<change-id>` ya listado en `## Completed` o archivado en `specs-workspace/changes/archive/`.
   - Parsear las viñetas `` - `<change-id>` (Orden N | Depende de: ... | SoT: [roadmap-sot.md#L<inicio>-L<fin>](...) `L<inicio>-L<fin>`) — ... `` bajo `## Active Increment` y `## Next Increment`.
   - Construir el grafo de dependencias y el **orden topológico determinista** tanto para `## Active Increment` como para `## Next Increment` usando `Depende de:` (solo cuentan dependencias que **no** estén en `## Completed` o `archive/`). Si hay ciclos o dependencias inexistentes sin archivar, detener *fail-closed*.
   - Para cada ítem, extraer su rango `SoT` exacto (`specs-workspace/roadmap-sot.md#L<inicio>-L<fin>` + sección `shared-architecture`) y asociar únicamente las `### Open Questions` numeradas cuyo `trigger` o título corresponda al `<change-id>` (ignorando preguntas de releases ajenas como Trusted Publisher).
   - Aplicar filtros `--only-active`, `--only`, `--from` y `--max-specs`. Si la cola queda vacía, informar al usuario y finalizar en verde.
4. Preparar el swarm (`title`, y `monitor` si está disponible) y publicar el checklist de specs con `update_steps`.

### Fase 1 — Bucle Secuencial de Pilotos (`1` spec a la vez)
Para cada `<slug>` de la cola (posición `<N>`, 1-indexada):
1. Marcar la spec `in_progress` en `update_steps`.
2. Si `channel` está disponible, crear el canal `s<N>` y agregar `s<N>-pilot` en ese canal; si no, agregarlo en el board único.
3. Brief: usar la plantilla de [references/pilot-contract.md](./references/pilot-contract.md) indicando `SEQ: <N>`, `CHANGE_ID`, `ORIGIN` (`ACTIVE_INCREMENT` o `NEXT_PROMOTION`), `SOT_LINE_RANGE`, `OPEN_QUESTIONS`, `MAX_RETRIES` y `MAX_PARALLEL`.
4. Esperar con `swarm_wait` (la espera reactiva ahorra contexto y evita ciclos de polling innecesarios).
5. **Ante reinicio de servidor (`[Notice] All your background tasks have been stopped due to server restart`):**
   - Ejecutar `swarm{action:"status"}` (o `manage_subagents(Action="list")` en fallback) antes de hacer nada; postear `@monitor resume` si hay monitor. Un worker `stopped` revive con un post que lo nombre incluyendo estado exacto, `<objective>` y `<scope>` vigente (ver [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md)), preservando el piloto existente sin duplicarlo. Si murió sin recuperación limpia, inspeccionar estado Git/lock siguiendo [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md).
6. **Evaluar el reporte `[done]` de `s<N>-pilot`:**
   - Si `STATUS: COMPLETED` (con `PUSHED_ORIGIN_MAIN: YES` o `PUSHED_ORIGIN_MAIN: NO (no-remote)` según `OQ #5`):
     - Ejecutar post-flight en solo lectura sobre el repo: `git branch --show-current` (`main`), `git status --porcelain` (vacío), `Test-Path .unchained/.apply-lock.json` (`False`) y `git log -1 --oneline`.
     - Hacer `kill` de `s<N>-pilot` (y archivar el canal `s<N>` si existe).
     - Si el post-flight falla, detener *fail-fast* global y reportar la anomalía.
     - Si pasa, marcar `done` en `update_steps`, acumular en memoria mínima el resumen (`EXECUTION_MODE`, `PARALLEL_LANES`, `GATE_ROUNDS`, `MERGE_COMMIT`, `PUSHED_ORIGIN_MAIN`, `TAMPER_TRIAGE`, `RESOLVED_OQS`, `ESCAPE_VALVE_NOTES`, `SOURCE_OF_TRUTH_NOTES`, `ADVISORY_HIGHLIGHTS`) y continuar con la siguiente spec.
   - Si `STATUS: FAILED_*` (incluido `FAILED_MERGE_OR_PUSH`) o `STATUS: ABORTED_*`:
     - **Fail-fast global:** marcar la spec `failed` en `update_steps`, hacer `kill` de `s<N>-pilot` solo tras confirmar que no dejó trabajo pendiente de recuperación (o dejarlo si se necesita inspeccionar), **no** modificar `main` (preservar el merge local si ya ocurrió antes de un push rechazado), **no** ejecutar `node bin/unchained.js unlock`, `git reset --hard` ni `git push --force`, y saltar de inmediato a Fase 2.

### Fase 2 — Reporte Final Consolidado (o de Interrupción y Reanudación)
1. Postear `[done] <resumen>` sin `@` si hay monitor y actualizar `update_steps` con el estado final de la cola.
2. Presentar en el idioma del usuario:
   - Tabla resumen de todas las specs procesadas (`slug`, `origen`, `estado`, `Tier`, `EXECUTION_MODE`, `lanes`, `rondas gate`, `commit` en `main` / `rama`, `PUSHED_ORIGIN_MAIN`).
   - Lista de `Open Questions` promovidas y resueltas automáticamente con Opción A.
   - Bloque consolidado de **`SOURCE_OF_TRUTH_NOTES`** pendientes de aprobación humana (recordar que `SOURCE_OF_TRUTH.md` nunca se editó automáticamente).
   - Destacados no bloqueantes del Advisory Judge y `ESCAPE_VALVE_NOTES`.
   - Si hubo detención *fail-fast* (incluido `FAILED_MERGE_OR_PUSH`): causa exacta, estado de la rama `feat/<slug>` / `main` / `.unchained/.apply-lock.json` y pasos concretos para destrabar y reanudar `/spec-autoroadmap`.

## 5. Política de `git push` Automático (`OQ #5`)
- Verificar existencia de remoto con `git remote get-url origin`.
- **Sin remoto `origin`:** omitir `git push`, registrar `PUSHED_ORIGIN_MAIN: NO (no-remote)` y continuar la cola normalmente.
- **Con remoto `origin`:** ejecutar `git push origin main` (sin `--force`). Si falla por rama protegida, rechazo non-fast-forward, red o autenticación: no reescribir historia, preservar el merge local en `main` y devolver `STATUS: FAILED_MERGE_OR_PUSH` con pasos concretos de recuperación (*fail-fast* global).

## 6. Guardrails No Negociables
- Delegar siempre `spec-propose`, `spec-apply`, `spec-verify` y `spec-archive` a un `s<N>-pilot` nuevo por spec, manteniendo el orquestador raíz enfocado exclusivamente en la cola y la salud del swarm.
- Procesar las specs de forma estrictamente secuencial (`1` a la vez), porque el repositorio mantiene un único `.apply-lock.json` y una única copia de trabajo compartida.
- Validar `specs-workspace/roadmap.md`, `specs-workspace/roadmap-sot.md` y `node bin/unchained.js roadmap-index --check` antes de crear cualquier rama `feat/`, asegurando que las dependencias y rangos `SoT` sean consistentes.
- Detener la cola inmediatamente (**fail-fast global**) ante cualquier fallo irrecuperable, preservando intacta la evidencia para diagnosticar y reanudar de forma segura.
- Mantener `SOURCE_OF_TRUTH.md` intacto durante la ejecución autónoma; acumular las notas en `SOURCE_OF_TRUTH_NOTES` para que el humano apruebe explícitamente cualquier enmienda canónica.
- Preservar la integridad de `main` y de las compuertas anti-tamper usando `git push origin main` sin `--force` y reportando con honestidad cualquier conflicto de merge o alerta de `tamper-check`.
- Consultar contratos y recuperación en [references/pilot-contract.md](./references/pilot-contract.md), [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md) y el protocolo compartido [../spec-autopilot/references/swarm-protocol.md](../spec-autopilot/references/swarm-protocol.md).
