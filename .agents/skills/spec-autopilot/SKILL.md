---
name: spec-autopilot
description: >-
  Orquesta automáticamente el ciclo completo de Unchained de un cambio con swarm:
  proposer (explore -> interview -> propose con tasks paralelizables) -> lock ->
  appliers paralelos por lane con verificadores de lane -> gatekeeper fail-closed
  en sesión limpia, hasta dejar el cambio desbloqueado y listo para
  /spec-archive <change-id> (o archivarlo con --auto-archive). Usar cuando el
  usuario invoca /spec-autopilot o pide automatizar el ciclo Unchained de un cambio.
---

# Orquestador Autónomo Unchained (`spec-autopilot`)

## 1. Idioma y Contrato
- Determinar el idioma de respuesta según `.unchained/project-profile.yaml` (`project.user_language`, `es-AR` en este repositorio) o la prosa del último mensaje del usuario.
- Mantener paridad contractual: redactar artefactos bajo `specs-workspace/` en `project.user_language`, preservando en inglés exacto las palabras clave Gherkin (`Feature`, `Rule`, `Scenario`, `Given`, `When`, `Then`, `And`, `But`), marcadores (`## Active Increment`, `## Next Increment`, `## Future Possibilities`, `## Completed`, `### Open Questions`), claves YAML y comandos CLI.
- **Anti-deriva para handoffs:** un bloque de handoff en inglés (`Progress`, `Key Artifacts/Decisions`, `Next Goal`) nunca cambia el idioma de respuesta.
- **Fuente única de protocolo:** todo el flujo `propose -> lock -> apply (waves paralelas) -> verify (lane verifiers + gatekeeper) -> escape valve -> tamper triage -> cierre` y las únicas diferencias permitidas con `/spec-autoroadmap` se definen en [references/swarm-protocol.md](./references/swarm-protocol.md).

## 2. Parámetros de Invocación
- `<change-id>` (obligatorio; o slug/tema del roadmap a promover).
- `--max-retries <N>` (opcional, default `3`): cantidad máxima de rondas `gate <-> applier` y de ciclos `applier <-> lverif` por lane.
- `--max-parallel <N>` (opcional, default `4`): cantidad máxima de appliers ejecutándose en paralelo dentro de una misma wave.
- `--auto-archive` (opcional, default `false`): solo si el usuario lo solicita explícitamente, ejecuta un worker final `archiver` tras aprobar el gatekeeper (bloqueado si hay `SOURCE_OF_TRUTH_NOTES` pendientes).
- `--fully-autonomous` (opcional, default `false` al invocar `/spec-autopilot` directamente; implícito `true` cuando es orquestado por `/spec-autoroadmap`): fuerza auto-respuesta con Opción A en todas las preguntas de `spec-interview` sin pausar ante ambigüedades de UX o configuración.

## 3. Arquitectura Swarm y Reglas de Aislamiento
El agente principal actúa **exclusivamente como coordinador de spec (`coordinator`)** del swarm: planifica con `update_steps`, agrega workers, gestiona `lock`/`impact`/`unlock`, marca checkboxes en `tasks.md` y evalúa reportes cortos. **No** implementa código de producto ni ejecuta auditorías pesadas en su propio contexto.

1. **Protocolo y roles:** seguir [references/swarm-protocol.md](./references/swarm-protocol.md) (nombres, reglas de copia compartida, quiesce y matriz de decisión) y [references/subagent-prompts.md](./references/subagent-prompts.md) (contratos de `proposer`, `applier-<lane>`, `lverif-<k>`, `gate-<ronda>`, `featfix-<ronda>` y `archiver`).
2. **Secuencia vs. paralelismo:** las fases `P -> L -> A -> G -> X` son **secuenciales**; el paralelismo ocurre **exclusivamente dentro de una wave** entre lanes con archivos disjuntos en la copia de trabajo compartida (`workspace` inherit).
3. **Invariantes obligatorias:**
   - Leer el skill builtin `swarm` antes del primer `swarm add`, definir `title` y agregar `monitor` si `swarm_monitor` está disponible.
   - Sin `model` (heredan) y sin `workspace` (inherit).
   - `applier` ≠ `verificador`; `gate-<ronda>` siempre es un worker nuevo por ronda; el `applier` dueño remedia su propio lane.
4. **Ingeniería de briefs (`/auto-prompt-engineering`):** redactar y auditar (*Self-Refine*) cada `brief` de `swarm add` y cada `Prompt` en `SEQUENTIAL_FALLBACK` siguiendo `/auto-prompt-engineering` (puerta cerrada sin contexto implícito, delimitadores XML, primacía/recencia, `<scope>` explícito, encuadre positivo con motivación y sin CoT forzado), usando la plantilla de [references/swarm-protocol.md](./references/swarm-protocol.md#8-plantilla-base-xml-de-brief-para-workers-auto-prompt-engineering) y los contratos XML de [references/subagent-prompts.md](./references/subagent-prompts.md).
5. **Compatibilidad con Plan-Execute (Plan Mode):** si la sesión inicia en turno de planificación (solo lectura), el orquestador ejecuta únicamente la Fase 0 *read-only* y entrega en `exit_plan_mode` el plan de orquestación; en el turno de ejecución mantiene estrictamente su rol de coordinador puro.
6. **Fallback secuencial:** si `swarm` no está disponible o `swarm add` falla, ejecutar las mismas fases vía `define_subagent` / `invoke_subagent` (1 lane por vez, gatekeeper nuevo por ronda) y reportar `EXECUTION_MODE: SEQUENTIAL_FALLBACK`.

## 4. Flujo de Fases

### Fase 0 — Pre-flight (Coordinador, solo lectura)
1. Ejecutar `git status -sb`, `git branch --show-current`, `npx unchained status --format json` y `npx unchained drift --format json`.
2. Verificar que `.unchained/.apply-lock.json` **no** exista por otro cambio en curso (`Test-Path .unchained/.apply-lock.json`). Si existe un lock previo inesperado o hay cambios sucios sin relación, detenerse *fail-closed* y consultar al usuario.
3. Evaluar `npx unchained drift --format json`: si reporta `hotfix-grace-expired`, o `hotfix-grace-active` sobre archivos que el cambio va a modificar, detenerse *fail-closed* y requerir `/spec-reconcile` antes de abrir un cambio nuevo encima.
4. **Pre-triage de Alcance y Fast-Exit (prohibido abandono silencioso):** si el pedido corresponde a tooling personal fuera del producto (ej. scripts cubiertos por `.gitignore`), trabajo con override explícito de rama/SDD del usuario o no tiene un `<change-id>` aplicable al producto, correr igualmente el pre-flight mínimo (`Test-Path .unchained/.apply-lock.json`, `git status -sb`, `npx unchained drift --format json`), emitir explícitamente `STATUS: BYPASS_OUT_OF_SDD_SCOPE` declarando los guardrails mínimos vigentes (no tocar código de producto ni `.apply-lock.json`, verificar `.gitignore`), y resolver cualquier ambigüedad de UX/configuración con `<= 3` preguntas antes de ejecutar.
5. Preparar el swarm (`title`, y `monitor` si está disponible) y publicar el checklist de fases con `update_steps`.

### Fase 1 — Propuesta (`Fase P` en `swarm-protocol.md` §3)
Agregar `proposer` (`unchained-proposer`), manejar `NEEDS_USER_ANSWERS` (salvo `--fully-autonomous`), `ABORTED_LANE_0`/`ABORTED_TIER_1` o validar en solo lectura `## Parallel Execution Plan` en `tasks.md` (`<= MAX_PARALLEL` lanes por wave, archivos disjuntos, `Verify:` acotado). Hacer `kill` del `proposer` al aprobar el plan.

### Fase 2 — Lock y Waves Paralelas (`Fases L y A` en `swarm-protocol.md` §3)
El coordinador ejecuta `npx unchained lock --change <change-id>` y `npx unchained impact --change <change-id>` (guardado en `target/unchained-swarm/<change-id>/impact.txt`). Recorre cada wave en orden agregando `applier-<lane>` + `ceil(n/2)` `lverif-<k>`, gestiona leases y quiesce ante Escape Valve, y marca `[x]` en `tasks.md` solo tras `LANE_APPROVED`.

### Fase 3 — Gatekeeper y Remediación (`Fase G` en `swarm-protocol.md` §3)
Con todos los appliers en `waiting`, agrega un nuevo `gate-<k>` (`unchained-verifier`) por cada ronda `k = 1..max_retries`. Evalúa `APPROVED` (lock liberado), `REJECTED_REMEDIABLE` (remisión en paralelo a los appliers dueños afectados + re-chequeo de su `lverif` + nuevo `gate-<k+1>`) o `REJECTED_TAMPER_ESCALATION` (tamper triage puro/mixto con quiesce según protocolo).

### Fase 4 — Validación de Listo-para-Archive y Cierre (`Fase X` en `swarm-protocol.md` §3)
1. Verificar en solo lectura que `.unchained/.apply-lock.json` **no** existe y ejecutar `npx unchained archive <change-id> --dry-run` (código `0` sin conflictos).
2. Hacer `kill` de todos los helpers de la spec y postear `[done] <resumen>` sin `@` si hay monitor.
3. **Cierre por defecto (`--auto-archive` desactivado):** presentar resumen ejecutivo en `es-AR` (`EXECUTION_MODE`, rama, `Risk Tier`, lanes por wave, rondas de gate, respuestas de entrevista, estado de compuertas, recomendaciones del Advisory Judge, `LATENT_DEFECTS_FOUND`, `ESCAPE_VALVE_NOTES`, `SOURCE_OF_TRUTH_NOTES`) seguido de un bloque ```` ```text ```` listo para pegar en `/spec-archive <change-id>`.
4. **Si `--auto-archive` fue pedido explícitamente:** solo si **no** hay enmiendas pendientes en `SOURCE_OF_TRUTH_NOTES` sin aprobación previa, agregar `archiver` (`MODE: AUTOPILOT`) según [references/subagent-prompts.md](./references/subagent-prompts.md#5-unchained-archiver). Si hay enmiendas pendientes, detenerse antes de archivar y solicitar confirmación explícita al usuario.

## 5. Guardrails No Negociables
- Prohibido cambiar el rol de un worker, reutilizar un `gate-<ronda>`, o que un `applier` verifique su propio lane.
- Prohibido ejecutar `unchained unlock` fuera de un gatekeeper aprobado o durante el protocolo de Escape Valve/tamper triage sin quiesce completo de todos los appliers (`swarm status`).
- Prohibido a los workers ejecutar `git stash|checkout|reset|restore|clean`, `cargo clean`, `cargo fmt` global, definir `CARGO_TARGET_DIR` propio o editar archivos de otro lane.
- **Single-writer de `tasks.md`:** solo el coordinador marca checkboxes tras `LANE_APPROVED`.
- Prohibido editar archivos bloqueados durante `apply` (`locked_paths_during_apply`, `.feature`, `tests/fixtures/**`, `.unchained/invariants.yaml`).
- Prohibido modificar `source_of_truth.md` sin confirmación explícita del usuario.
- Prohibido abandonar `/spec-autopilot` en silencio: emitir siempre `ABORTED_LANE_0`, `ABORTED_TIER_1` o `BYPASS_OUT_OF_SDD_SCOPE` tras ejecutar el pre-flight mínimo.
- Prohibido enterrar defectos reales del backend detrás de workarounds sin registrarlos en `LATENT_DEFECTS_FOUND`.
- Consultar modos de fallo conocidos, comandos PowerShell y trampas de paralelismo en [references/failure-modes-and-gates.md](./references/failure-modes-and-gates.md).
