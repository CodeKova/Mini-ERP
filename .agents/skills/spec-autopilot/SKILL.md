---
name: spec-autopilot
description: >-
  Orquesta automáticamente el flujo completo de Unchained usando subagentes aislados
  en secuencia: spec-explore -> spec-interview (auto-respondida con Opción A) ->
  spec-propose -> spec-apply -> bucle fail-closed spec-verify/spec-apply hasta
  dejar el cambio desbloqueado y listo para /spec-archive <change-id>. Usar cuando
  el usuario invoca /spec-autopilot o pide automatizar el ciclo Unchained de un cambio.
---

# Orquestador Autónomo Unchained (`spec-autopilot`)

## 1. Idioma y Contrato
- Determinar el idioma de respuesta según `.unchained/project-profile.yaml` (`project.user_language`, `es-AR` en este repositorio) o la prosa del último mensaje del usuario.
- Mantener paridad contractual: redactar artefactos bajo `specs-workspace/` en `project.user_language`, preservando en inglés exacto las palabras clave Gherkin (`Feature`, `Rule`, `Scenario`, `Given`, `When`, `Then`, `And`, `But`), marcadores (`## Active Increment`, `## Next Increment`, `## Future Possibilities`, `## Completed`), claves YAML y comandos CLI.
- **Anti-deriva para handoffs:** un bloque de handoff en inglés (`Progress`, `Key Artifacts/Decisions`, `Next Goal`) nunca cambia el idioma de respuesta.

## 2. Parámetros de Invocación
- `<change-id>` (obligatorio; o slug/tema del roadmap a promover).
- `--max-retries <N>` (opcional, default `3`): cantidad máxima de rondas `verify <-> apply` tras el `apply` inicial.
- `--auto-archive` (opcional, default `false`): solo si el usuario lo solicita explícitamente, ejecuta un subagente final `unchained-archiver` tras aprobar `spec-verify`.

## 3. Rol del Orquestador y Arquitectura de Subagentes
El agente principal actúa **exclusivamente como orquestador**: planifica con `update_steps`, lanza subagentes, evalúa salidas estructuradas y ejecuta solo validaciones de solo lectura. **No** implementa código de producto ni ejecuta auditorías pesadas en su propio contexto.

1. **Definición de subagentes (`define_subagent`):** registrar los 3 roles base (y `unchained-archiver` si `--auto-archive`) usando los contratos de [references/subagent-prompts.md](./references/subagent-prompts.md):
   - `unchained-proposer` (`EnableWriteTools: true`, `EnableMCPTools: true`, `EnableSubagentTools: false`)
   - `unchained-applier` (`EnableWriteTools: true`, `EnableMCPTools: true`, `EnableSubagentTools: false`)
   - `unchained-verifier` (`EnableWriteTools: true`, `EnableMCPTools: true`, `EnableSubagentTools: false`)
   - `unchained-archiver` (solo con `--auto-archive`, `EnableWriteTools: true`, `EnableMCPTools: true`, `EnableSubagentTools: false`)
   - **Fallback:** si `define_subagent` no estuviera disponible en el entorno, invocar `TypeName: "self"` inyectando el contrato completo en el `Prompt`.
2. **Reglas de ejecución obligatorias:**
   - Usar `Workspace: "inherit"` y `Model: "inherit"` (salvo pedido explícito del usuario).
   - **Secuencialidad estricta:** lanzar **1 subagente a la vez** sobre el workspace y terminar el turno esperando su notificación reactiva (prohibido hacer polling).
   - **Aislamiento de sesión limpia:** cada fase (`propose`, `apply` inicial, cada `verify` `#k`, cada remediación `#k+1` y eventual `archive`) **DEBE** invocar un subagente **nuevo** con `invoke_subagent` (prohibido reutilizar `conversationId` entre fases o entre `apply` y `verify`).

## 4. Flujo de Fases

### Fase 0 — Pre-flight (Orquestador, solo lectura)
1. Ejecutar `git status -sb`, `git branch --show-current` y `npx unchained status --format json`.
2. Verificar que `.unchained/.apply-lock.json` **no** exista por otro cambio en curso (`Test-Path .unchained/.apply-lock.json`). Si existe un lock previo inesperado o hay cambios sucios sin relación, detenerse *fail-closed* y consultar al usuario.
3. Definir los subagentes y publicar el checklist de fases con `update_steps`.

### Fase 1 — `unchained-proposer` (`explore -> interview -> auto-respuesta -> propose`)
Lanzar `invoke_subagent` (`TypeName: "unchained-proposer"`, `Role: "Spec Explorer & Proposer"`):
1. Ejecuta `spec-explore` en solo lectura (`unchained status --format json`, `unchained steps --format json`, `unchained resolve-skills --phase spec-explore --format json`, y pre-triage `Lane 0 / Tier 1 / Above Tier 1`).
   - Si clasifica `Lane 0` o `Tier 1`, aborta la ceremonia SDD y devuelve `STATUS: ABORTED_LANE_0` o `STATUS: ABORTED_TIER_1`; el orquestador finaliza entregando la ruta recomendada.
2. Si es `Above Tier 1`: ejecuta `spec-interview` (1 tabla, `<= 5` preguntas `A`/`B`/`C`) y **responde autónomamente** eligiendo por defecto la **Opción A (Más recomendada)** alineada con `.unchained/invariants.yaml` y simplicidad Lean (salvo que una invariante dura del repositorio imponga otra opción), documentando cada decisión y su justificación.
3. Ejecuta `spec-propose` sobre la rama `feat/<change-id>` (creándola desde `main` si no existe):
   - Genera `proposal.md` (`< 500` palabras, con `Risk Tier` explícito), `design.md` (si Tier 3+), `features/<change-id>.feature`, `tasks.md` (con `Verify:` por tarea y `Must-Be-True`), `delta.yaml` v2 (con Gherkin literal en `content: |`), y actualiza `specs-workspace/roadmap.md`.
   - **Higiene preventiva:** prioriza pasos existentes de `unchained steps --format json` y contempla `testing.step_definitions_globs` para evitar mutaciones de rutas protegidas tras `unchained lock`.
   - **Regla sobre `source_of_truth.md`:** **no** editar `source_of_truth.md` sin confirmación humana previa; registrar cualquier enmienda sugerida o impacto Tier 4 en `design.md` y en `SOURCE_OF_TRUTH_NOTES`.
   - Valida con `npx unchained lint --corpus specs-workspace/changes/<change-id>` y `npx unchained archive <change-id> --dry-run`, y cierra con `npx unchained next`.

### Fase 2 — `unchained-applier` #1 (`spec-apply` limpio)
Lanzar un **nuevo** `invoke_subagent` (`TypeName: "unchained-applier"`, `Role: "ATDD Spec Applier"`), pasándole el handoff de `unchained next`:
1. Ejecuta `npx unchained lock --change <change-id>`, `npx unchained impact --change <change-id>` y `npx unchained resolve-skills --phase spec-apply --change <change-id> --format json`.
2. Recorre `tasks.md` en orden ejecutando cada `Verify:`, validando `npx unchained check-invariants` y la suite BDD del cambio.
3. Mantiene `.unchained/.apply-lock.json` **activo** (prohibido `unchained unlock`) y cierra con `npx unchained next`.
4. Si activa Escape Valve (`STATUS: ESCAPE_VALVE`), el orquestador detiene el flujo inmediatamente (*fail-closed*, lock intacto) y escala al usuario.

### Fase 3 — Bucle `unchained-verifier` <-> `unchained-applier` (`k = 1..max_retries`)
Para `k = 1` hasta `max_retries`:
1. Lanzar un **nuevo** `invoke_subagent` (`TypeName: "unchained-verifier"`, `Role: "Independent Spec Verifier #k"`):
   - Ejecuta `resolve-skills --phase spec-verify`, `tamper-check --require-lock --strict`, `check-invariants`, `lint specs-workspace/specs --corpus`, BDD del cambio, auditoría backward de `Must-Be-True` + `git diff`, protocolo Tier 3 si aplica, y Advisory Judge no bloqueante (`verify-guidelines` + `.unchained/project-guidelines.md`).
   - Si **todas** las compuertas bloqueantes pasan: ejecuta `npx unchained unlock`, **no** auto-archiva dentro de `verify`, y devuelve `VERDICT: APPROVED`.
2. Evaluar el veredicto devuelto:
   - `VERDICT: APPROVED` -> salir del bucle y pasar a Fase 4.
   - `VERDICT: REJECTED_TAMPER_ESCALATION` -> aplicar `.agents/rules/tamper-triage-protocol.md`:
     - Si los archivos reportados están fuera de `testing.step_definitions_globs` o el triage devuelve `TAMPER_CONFIRMED`: **DETENER inmediatamente (*fail-closed*)** sin ejecutar `unchained unlock` ni re-sellar el lock; escalar al usuario con las violaciones exactas.
     - Si los archivos reportados pertenecen exclusivamente a `testing.step_definitions_globs` y el triage sobre `git diff` confirma `LEGITIMATE_TEST_EXTENSION` (sin debilitar/mutar *steps* existentes, con `check-invariants`, `lint` y BDD en verde): documentar la evidencia, re-sellar el lock (`npx unchained lock --change <change-id>`, o `unlock` + `lock` si el CLI exige limpiar el previo) y lanzar un **nuevo** `unchained-verifier` en sesión limpia (dentro del límite `max_retries`) para validar `tamper-check --require-lock --strict` y todas las compuertas.
   - `VERDICT: REJECTED_REMEDIABLE`:
     - Si `k < max_retries`: lanzar un **nuevo** `invoke_subagent` (`TypeName: "unchained-applier"`, `Role: "ATDD Spec Remediator #(k+1)"`) con los hallazgos del verificador. Este pase conserva `.unchained/.apply-lock.json` activo (sin ejecutar `lock` ni `unlock`), corrige solo fuera de rutas protegidas, valida `check-invariants` y BDD, y devuelve `unchained next`. Luego continuar a la iteración `k+1` con un nuevo verificador.
     - Si `k == max_retries`: detener *fail-closed* con el lock activo y escalar al usuario.

### Fase 4 — Validación de Listo-para-Archive y Cierre
1. El orquestador verifica en solo lectura que `.unchained/.apply-lock.json` **no** existe y ejecuta `npx unchained archive <change-id> --dry-run` (debe salir con código `0` y sin conflictos `git merge-tree` o *span*).
2. **Cierre por defecto (`--auto-archive` desactivado):** presentar resumen ejecutivo en `es-AR` (rama, Risk Tier, respuestas autónomas de entrevista, rondas `verify <-> apply`, estado de compuertas, recomendaciones del Advisory Judge, y eventuales `SOURCE_OF_TRUTH_NOTES` / notas Tier 4 para revisión) seguido de un bloque ```` ```text ```` listo para pegar en `/spec-archive <change-id>`.
3. **Si `--auto-archive` fue pedido explícitamente:** solo si **no** hay enmiendas pendientes en `SOURCE_OF_TRUTH_NOTES` sin aprobación previa, lanzar un subagente final `unchained-archiver` (`Role: "Spec Archiver"`) siguiendo `.agents/skills/spec-archive/SKILL.md`. Si existen enmiendas pendientes a `source_of_truth.md`, detenerse antes de archivar y solicitar confirmación explícita al usuario.

## 5. Guardrails No Negociables
- Prohibido reutilizar la sesión de `spec-apply` para `spec-verify`, o de `spec-propose` para `spec-apply`.
- Prohibido ejecutar `unchained unlock` fuera de un `spec-verify` aprobado, o re-ejecutar `unchained lock` automáticamente para silenciar un fallo de `tamper-check` sin haber completado antes el triage de `.agents/rules/tamper-triage-protocol.md` con veredicto `LEGITIMATE_TEST_EXTENSION`.
- Prohibido editar archivos bloqueados durante `apply` (`locked_paths_during_apply`, `.feature`, `tests/fixtures/**`, `.unchained/invariants.yaml`).
- Prohibido modificar `source_of_truth.md` sin confirmación explícita del usuario.
- Consultar los modos de fallo conocidos y comandos PowerShell en [references/failure-modes-and-gates.md](./references/failure-modes-and-gates.md).
