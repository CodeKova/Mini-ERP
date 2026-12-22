# Protocolo de Ciclo de Spec en Swarm (`swarm-protocol.md`)

> **Fuente única compartida** por `/spec-autopilot` (coordinador de spec = agente raíz `coordinator`) y `/spec-autoroadmap` (coordinador de spec = worker `s<N>-pilot`).
> **Regla de paridad:** cualquier cambio al flujo `propose -> lock -> apply (waves paralelas) -> verify (lane verifiers + gatekeeper) -> escape valve -> tamper triage -> cierre` se realiza **únicamente aquí**; ambos `SKILL.md` enlazan a este documento y no duplican sus reglas.

---

## 1. Roles y Convención de Nombres

- Todos los nombres de workers son **minúsculas, `<= 24` caracteres**, válidos para `swarm` (`a-z`, `0-9`, `-`, `_`).
- En **`/spec-autoroadmap`**, cada worker de una spec lleva el prefijo **`s<N>-`** (donde `<N>` es la posición 1-indexada de la spec en la cola) para evitar colisiones entre specs sucesivas.
- **Un nombre `kill`eado nunca se reutiliza:** por eso `gate-<ronda>` y `featfix-<ronda>` llevan sufijo numérico.
- `--max-parallel` (default `4`): cantidad máxima de appliers ejecutándose en paralelo dentro de una misma wave.

| Rol | Nombre en `/spec-autopilot` | Nombre en `/spec-autoroadmap` | Responsabilidad |
| :--- | :--- | :--- | :--- |
| Coordinador de spec | `coordinator` (agente raíz) | `s<N>-pilot` (worker) | Orquesta fases P→L→A→G→X, valida plan paralelo, ejecuta `lock`/`impact`/`unlock` (cuando corresponde), marca `tasks.md` y gestiona leases/quiesce. |
| Proposer | `proposer` | `s<N>-proposer` | Ejecuta `spec-explore` → `spec-interview` → `spec-propose` con `## Parallel Execution Plan` en `tasks.md`. |
| Applier de lane | `applier-<lane>` (ej. `applier-0`, `applier-a`) | `s<N>-applier-<lane>` | Implementa exclusivamente las tareas y archivos de su lane en la copia compartida y remedia hallazgos del gate de su propio lane. |
| Verificador de lane | `lverif-<k>` (`k = 1..ceil(lanes/2)`, mín. `1`) | `s<N>-lverif-<k>` | Audita en solo lectura de producto el diff y los `Verify:` de los lanes asignados (aprox. 1 verificador cada 2 appliers). |
| Gatekeeper | `gate-<ronda>` (`gate-1`, `gate-2`, ...) | `s<N>-gate-<ronda>` | **Nuevo worker por cada ronda.** Ejecuta `spec-verify` completo en sesión limpia con todos los appliers en reposo (`waiting`). |
| Corrector Gherkin | `featfix-<ronda>` | `s<N>-featfix-<ronda>` | Solo ante Escape Valve por precondición Gherkin (`Background`/`Given`), máx. 1 vez por spec. |
| Archiver | `archiver` (por defecto con `--auto-archive` activo; omitido solo con `--no-auto-archive`) | `s<N>-archiver` | Ejecuta `spec-archive`, validación de corpus/invariantes, sincronización de `roadmap.md`, `pnpm build`, `sync --update-lock`, merge `--no-ff` a `main` y push sin `--force`. |

---

## 2. Reglas Generales de Swarm y Copia Compartida

1. **Inicio del coordinador raíz:** leer primero el skill builtin `swarm` antes del primer `swarm{action:"add"}`, definir `swarm{action:"title", ...}` y, si el skill `swarm_monitor` está disponible en la sesión, agregar `monitor` (**solo el agente raíz**, nunca un `s<N>-pilot`). Al finalizar todo el trabajo, el raíz postea `[done] <resumen>` sin `@` para silenciar al monitor.
2. **Modelo y workspace:** usar la asignación de modelos por defecto definida en `skills/spec-autopilot/SKILL.md` (`explore`/`interview`/`verify` → `Gemini Helium (High)`, `propose` → `Gemini Neon (Medium)`, `apply`/`archive` → `Gemini Helium (Medium)`, con fallback limpio a `inherit` si el modelo no está disponible en el entorno). Invocar siempre a los workers **sin `workspace`** (`inherit` — misma copia de trabajo; prohibido `share`/`branch` porque `.unchained/.apply-lock.json` no viaja a copias aisladas y fragmentaría el lock único).
3. **Las board tools llegan un turno tarde:** en el turno que crea el swarm, solo ejecutar `swarm add` y terminar el turno; `post_message`, `read_board` y `swarm_wait` aparecen en el turno siguiente.
4. **El brief es público y es todo lo que recibe el worker (checklist APE local — ver `skills/auto-prompt-engineering/SKILL.md`):** redactar cada `brief` de `swarm add` y cada `Prompt` en `SEQUENTIAL_FALLBACK` aplicando el checklist APE interno (sin depender de rutas personales externas):
   - **Puerta Cerrada (Cero Contexto Implícito):** incluir explícitamente `CHANGE_ID`, rama `feat/<change-id>`, rol, sección exacta de [subagent-prompts.md](./subagent-prompts.md), lane asignado, tareas, lista de archivos exclusivos, comandos `Verify:` aplicables, destinatario (`@<peer>`) y plantilla `[done]`, porque el worker arranca sin memoria del historial del coordinador.
   - **Primacía y Recencia:** ubicar `<role>` y `<objective>` al inicio, `<context>`, `<scope>` e `<instructions>` en el medio, y `<constraints>` (encuadre positivo + breve "por qué") junto con `<output_format>` (*Definition of Done* y plantilla `[done]`) al final, para evitar *lost in the middle*.
   - **Briefs por delta (anti-inflación):** enviar únicamente variables de instancia (`CHANGE_ID`, `LANE`, `scope` exclusivo, `#seq` previo, `@destinatario`) más un puntero a `subagent-prompts.md §N`, evitando duplicar ~40 líneas XML estáticas en cada `gate-<k>` (el board es *broadcast* y cada línea la pagan todos los agentes).
   - **Adaptación por tipo de modelo:**
     - **Modelos razonadores (ej. `neon`):** omitir *Chain-of-Thought* forzado (*"piensa paso a paso"*), priorizando objetivos claros, límites y criterios verificables.
     - **Modelos rápidos (ej. `helium`):** al asignar diagnóstico, depuración o remediación, incluir **3 pasos numerados de verificación observable** dentro de `<instructions>` para anclar cada hipótesis en salida real de herramientas antes de editar.
   - **Auditoría *Self-Refine* consultiva (no bloqueante):** antes de despachar un brief o remediación, revisar aislamiento, posición de reglas críticas, concisión, encuadre positivo y verificabilidad del criterio de cierre. *Self-Refine* es estrictamente consultivo y **nunca** bloquea Loop 1 (`pnpm test`, `tamper-check`, `check-invariants`, `guard-hook`, `unchained unlock`).
5. **Blackboard tipado (`4A`) y eventos cortos en el board (`1–3` líneas):**
   - El estado estructurado entre roles vive en el **Blackboard tipado `4A`** bajo `.unchained/.swarm-tmp/<change-id>/` (ignorado por `.gitignore`), retirando los reportes narrativos `.unchained/.swarm-tmp/<change-id>/<worker>.md`:
     ```text
     .unchained/.swarm-tmp/<change-id>/
     ├── state.json            # Estado del circuit breaker multicapa (max(state, lock) + unión seen_fingerprints)
     ├── briefs/               # RoleMicroBrief (<600 tokens estimados) vía `unchained swarm brief`
     ├── handoffs/             # SwarmHandoffPacket validado + SHA-256 vía `unchained swarm packet` (incl. `escalation.json`)
     ├── digests/              # FailureDigest (<=25 líneas x <=160 chars, secretos redactados) vía `unchained swarm digest`
     └── logs/                 # Logs crudos referenciados por raw_log_ref + raw_log_sha256
     ```
   - Comandos CLI deterministas (compatibles con `HandoffSchema` y `TamperRevertDigest`, que permanecen intactos):
     - `node bin/unchained.js swarm brief --role <proposer|applier|lverif|verify|archiver> --change <id> [--out <ruta>] [--format json|text]`
     - `node bin/unchained.js swarm packet <ruta> [--seal] [--format json|text]` (acepta también `--in <ruta>`)
     - `node bin/unchained.js swarm digest --change <id> --input <ruta-log> [--tool <auto|tamper-check|check-invariants|vitest|tsc|eslint|generic>] [--verify-cmd <cmd>] [--out <ruta>] [--format json|text]`
     - `node bin/unchained.js swarm budget-check --change <change-id> [--add-tokens <n>] [--payload <ruta>] [--fingerprint <hex>] [--increment-gate-retry] [--no-increment-turn] [--format text|json]`
     - `node bin/unchained.js swarm budget-reset --change <change-id> --reason <texto> [--tokens-budget <n>] [--turns-budget <n>] [--format text|json]`
   - Cada evento en el board debe ocupar **`1–3` líneas**, citando únicamente la ruta del `packet`/`digest` sellado en `handoffs/` o `digests/` y su hash corto (nunca volcar trazas largas ni narrativa).
   - Referir posts previos por su número de secuencia (`#4`, `#7`), **nunca** copiar o resumir reportes ajenos dentro de otro mensaje.
   - **`@mention` es timbre de wakeup, no CC:** etiquetar solo al siguiente actor. Al coordinador de spec solo en `[done]`, `[blocked]` o `[escape-valve]`. En `/spec-autoroadmap`, los helpers reportan a `@s<N>-pilot`, **nunca** a `@coordinator`.
6. **Espera reactiva:** usar siempre `swarm_wait{since:N}` (prohibido hacer polling en bucle con `read_board`).
7. **Invariantes de sesión limpia:**
   - Un worker **nunca** cambia de rol.
   - `applier` ≠ `verificador` (ni `lverif` ni `gate`).
   - `proposer` nunca aplica.
   - Cada ronda de `gate-<ronda>` es un worker **nuevo** en sesión limpia.
8. **Single-writer de `tasks.md`:** **únicamente el coordinador de spec** marca checkboxes (`- [x]`) en `specs-workspace/changes/<change-id>/tasks.md`, y solo después de recibir `LANE_APPROVED`.
9. **Higiene de copia compartida (por qué cada regla importa):**
   - Mantener intactos el índice y árbol de otros lanes evitando `git stash`, `git checkout`, `git reset`, `git restore` y `git clean`, porque alteran archivos compartidos de todos los workers simultáneos.
   - Conservar `dist/` y `node_modules/` para evitar fallos en otros procesos que consumen esos artefactos.
   - Reservar `pnpm build` y `pnpm install` para `Wave 0` secuencial, waves de 1 lane, `gate-<k>` bajo quiesce y `archiver`, porque `pnpm build` ejecuta `rmSync('dist')` y provoca carreras sobre `dist/`.
   - Editar exclusivamente los archivos asignados al propio lane (o bajo lease explícito del coordinador) para mantener la disjunción garantizada por el plan paralelo.
10. **Fallback secuencial (`EXECUTION_MODE: SEQUENTIAL_FALLBACK`):** si la herramienta `swarm` no está disponible o `swarm add` falla, ejecutar exactamente las mismas fases (`P -> L -> A -> G -> X`) usando `define_subagent` / `invoke_subagent` con los contratos de [subagent-prompts.md](./subagent-prompts.md), recorriendo los lanes de a uno por vez en orden de wave y manteniendo un gatekeeper nuevo por cada ronda. Reportar explícitamente `EXECUTION_MODE: SEQUENTIAL_FALLBACK`.
11. **Precondición obligatoria de Circuit Breaker Multicapa (`budget-check`):** tanto en modo swarm nativo como en `EXECUTION_MODE: SEQUENTIAL_FALLBACK`, el coordinador de spec **debe** ejecutar `node bin/unchained.js swarm budget-check --change <change-id>` antes de despachar cualquier worker (`swarm add`), `invoke_subagent` o ciclo de remediación. La autoridad anti-reset es `.apply-lock.json` v2 sobre `state.json` (`max(state, lock)` + unión de `seen_fingerprints`). Ante exit `1` (`TRIPPED_*`, `verdict=FAIL_CLOSED`), detener inmediatamente *fail-closed* sin modificar ni eliminar `.apply-lock.json`, preservando `verify-audit.json` (`ESCALATE_RECIDIVE` | `ESCALATE_BUDGET`) y `.unchained/.swarm-tmp/<change-id>/handoffs/escalation.json`. Para reanudar únicamente tras `TRIPPED_TOKENS` o `TRIPPED_TURNS`, usar `node bin/unchained.js swarm budget-reset --change <change-id> --reason <texto>` (jamás limpia `seen_fingerprints`, `reconcile_count` ni `revert_count`).

---

## 3. Flujo por Spec (`P -> L -> A -> G -> X`)

### Fase P — Propuesta (`proposer`)
1. Agregar `proposer` (`s<N>-proposer` en autoroadmap) con `model: "Gemini Helium (High)"` (sin `workspace` = `inherit`) y el contrato de [subagent-prompts.md](./subagent-prompts.md#1-unchained-proposer) para ejecutar `spec-explore` → `spec-interview`.
2. Evaluar su salida `[done]` tras `spec-explore` → `spec-interview`:
   - `STATUS: NEEDS_USER_ANSWERS`: en `/spec-autopilot` sin `--fully-autonomous`, consultar al usuario (ej. `ask_question`) y esperar sus respuestas; en `--fully-autonomous` o `/spec-autoroadmap`, `proposer` ya auto-respondió con Opción A.
   - `STATUS: ABORTED_LANE_0` o `STATUS: ABORTED_TIER_1`: hacer `kill` del `proposer` y terminar la spec devolviendo ese estado.
   - Una vez cerradas las decisiones de entrevista (auto-respondidas o tras respuesta humana), cambiar el modelo de `proposer` a `Gemini Neon (Medium)` mediante `swarm{action:"model", name:"proposer", model:"Gemini Neon (Medium)"}` (en `SEQUENTIAL_FALLBACK`, invocar un subagente nuevo `unchained-proposer` con `Model: "Gemini Neon (Medium)"` pasando el resumen de explore/interview) e instruirle ejecutar `spec-propose`.
   - `STATUS: PROPOSED`: el coordinador valida **en solo lectura** la sección `## Parallel Execution Plan` de `specs-workspace/changes/<change-id>/tasks.md`:
     - Existe la tabla `## Parallel Execution Plan` y la línea `Parallelism:`.
     - Cada archivo listado en `Files:` pertenece a **un único lane** (sin solapamientos dentro ni fuera de la misma wave salvo que exista dependencia explícita).
     - Cantidad de lanes por wave `<= MAX_PARALLEL`.
     - Toda tarea tiene `Lane:`, `Files:`, `Depends on:` y `Verify:` acotado.
     - Si alguna validación falla, postear `@proposer` con el defecto exacto para que corrija antes de avanzar.
3. Hacer `kill` del `proposer` una vez validado.

### Fase L — Lock e Impacto (Coordinador de spec)
Única operación de escritura CLI ejecutada directamente por el coordinador de spec (gobernanza):
1. Verificar que no exista un lock de otro cambio.
2. Ejecutar `node bin/unchained.js lock --change <change-id>`.
3. Ejecutar `node bin/unchained.js impact --change <change-id>` y guardar la salida en `.unchained/.swarm-tmp/<change-id>/impact.txt`.

### Fase A — Waves de Implementación Paralela (`applier-<lane>` + `lverif-<k>`)
Recorrer las waves del `## Parallel Execution Plan` en orden estricto (`Wave 0`, luego `Wave 1`, ...):
0. **Precondición de presupuesto:** antes de despachar cualquier worker (`swarm add`), `invoke_subagent` o ciclo de remediación en la wave, ejecutar `node bin/unchained.js swarm budget-check --change <change-id>` (tanto en swarm nativo como en `EXECUTION_MODE: SEQUENTIAL_FALLBACK`). Ante exit `1` (`verdict=FAIL_CLOSED`), detener *fail-closed* sin tocar `.apply-lock.json` y escalar referenciando `handoffs/escalation.json`.
1. Para la wave actual (con `n` lanes, `n <= MAX_PARALLEL`):
   - Agregar un `applier-<lane>` por cada lane de la wave.
   - Agregar `ceil(n / 2)` verificadores de lane (`lverif-1`, `lverif-2`, ..., mínimo `1`), asignando explícitamente en cada brief qué lanes le corresponden auditar.
2. **Ejecución del applier:**
   - Implementa únicamente las tareas y archivos de su lane (sin tocar `tasks.md`).
   - Corre los `Verify:` acotados de su lane (`pnpm exec vitest run <archivo> [-t "<patrón>"]`, `pnpm exec tsc --noEmit`, `pnpm exec eslint <archivos del lane>`). En waves paralelas (`n > 1`) **no** corre `pnpm build` para evitar carreras sobre `dist/`.
   - Error de compilación o tipos en archivo ajeno: **no tocarlo**; postear 1 línea al `@applier-<dueño>` y esperar.
   - Archivo compartido no previsto: postear `@coordinator [blocked]` (o `@s<N>-pilot [blocked]`). El coordinador concede un **lease temporal** a un único lane (`@applier-b lease package.json hasta tu [done]`); los demás no lo tocan hasta que el lease termine.
   - Al terminar, postea `@lverif-<k> [done] lane <lane> | ...`.
3. **Ejecución del verificador de lane (`lverif-<k>`):**
   - Solo lectura de producto (persiste evidencia tipada en `.unchained/.swarm-tmp/<change-id>/handoffs/` y, si hay fallo, su `FailureDigest` en `digests/`).
   - Revisa `git diff -- <archivos del lane>` + untracked del lane contra las tareas y `Must-Be-True` del lane.
   - Re-corre los `Verify:` acotados del lane.
   - Verifica cero `.skip`/`.only`, cero aserciones debilitadas, preservación de `INV-ARCH-01` y cero archivos sin dueño dentro de su alcance.
   - Si aprueba: postea `@coordinator` (o `@s<N>-pilot`) `LANE_APPROVED lane <lane> | ...`. El coordinador marca `[x]` en `tasks.md` para las tareas de ese lane.
   - Si rechaza: postea `@applier-<lane> LANE_REJECTED lane <lane> | ítems ...`.
4. **Límite de rondas por lane:** máximo `MAX_RETRIES` ciclos `applier <-> lverif` por lane; si se agota, el applier o verificador escala `[blocked]` y el coordinador devuelve `FAILED_MAX_RETRIES` con el lock activo.
5. **Reutilización para remediación:** los `applier-<lane>` y `lverif-<k>` permanecen vivos en estado `waiting` hasta que el gate final devuelva `APPROVED`.

### Fase G — Gatekeeper Independiente (`gate-<ronda>`, `k = 1..MAX_RETRIES`)
1. Confirmar mediante `swarm{action:"status"}` que **todos** los appliers están `waiting` (quiesce, ver §4).
2. Agregar un **nuevo** worker `gate-<k>` (`s<N>-gate-<k>` en autoroadmap) con el contrato completo de `unchained-verifier` en [subagent-prompts.md](./subagent-prompts.md#4-unchained-verifier-gatekeeper-independiente).
3. Evaluar el veredicto devuelto (paquete sellado en `.unchained/.swarm-tmp/<change-id>/handoffs/` y, ante fallo, `FailureDigest` en `digests/`):
   - **`VERDICT: APPROVED`:** el gatekeeper ya ejecutó `node bin/unchained.js unlock`. Salir de la Fase G y pasar a Fase X.
   - **`VERDICT: REJECTED_REMEDIABLE`:**
     - Si `k < MAX_RETRIES`: ejecutar `node bin/unchained.js swarm budget-check --change <change-id>` (exit `1` → detener `FAIL_CLOSED` sin tocar `.apply-lock.json`); luego el coordinador mapea cada ítem de `REMEDIATION_ITEMS` a su lane por propiedad de archivos, aplica el chequeo *Self-Refine* consultivo (confirmando que la causa raíz viva dentro del `Scope/Lease` antes de despachar, para evitar retrabajos tipo `#51->#52->#56`) y postea **en paralelo** a los appliers afectados usando el **micro-bloque de remediación de 4–6 líneas** (§7). Cada applier remedia en contexto caliente, pasa por su `lverif-<k>` y, una vez re-aprobados todos los lanes afectados y vueltos a `waiting`, se agrega un **nuevo** `gate-<k+1>`.
     - Si `k == MAX_RETRIES`: detener *fail-closed* con el lock activo y reportar `FAILED_MAX_RETRIES`.
   - **`VERDICT: REJECTED_TAMPER_ESCALATION`:**
     - Garantizar quiesce (§4) y aplicar estrictamente `.agents/rules/tamper-triage-protocol.md` inspeccionando `git status --porcelain` y `git diff` sobre los archivos reportados:
     - **Caso `TAMPER_CONFIRMED`** (archivos fuera de `test/steps/**/*.ts` como `.feature`, `test/fixtures/**`, `.unchained/invariants.yaml`, `.claude/**`, `.cursor/**`, `.codex/**`, `.github/hooks/**`; o debilitamiento/evasión/mutación de steps preexistentes): **PROHIBIDO** ejecutar `node bin/unchained.js unlock` o re-`lock`. Detener *fail-closed* y devolver `FAILED_TAMPER_CONFIRMED`.
     - **Caso `LEGITIMATE_TEST_EXTENSION` puro** (solo `test/steps/**/*.ts`, cero mutación/debilitamiento de steps existentes, resto de compuertas en verde): documentar evidencia, re-sellar el lock (`node bin/unchained.js lock --change <change-id>`; si el CLI rechaza sobrescribir, `node bin/unchained.js unlock; node bin/unchained.js lock --change <change-id>`) y lanzar un **nuevo** `gate-<k+1>` en sesión limpia.
     - **Caso `LEGITIMATE_TEST_EXTENSION` mixto con fallo remediable en código de producto:** si además del agregado legítimo en `test/steps/**/*.ts` hay fallos en código de producto, re-sellar el lock primero, despachar remediación al `applier-<lane>` dueño del código afectado (fuera de rutas protegidas), validar con su `lverif` y lanzar un **nuevo** `gate-<k+1>`.
     - **Caso `LEGITIMATE_TEST_EXTENSION` mixto con bug en un helper/step recién agregado dentro de `test/steps/**/*.ts`:** solo si `git diff` confirma que el defecto está exclusivamente en código nuevo agregado en esta spec (sin tocar steps preexistentes), despachar remediación acotada al `applier-<lane>` dueño de ese helper/step nuevo manteniendo aserciones reales, re-auditar `git diff` bajo `tamper-triage-protocol.md`, re-sellar el lock y lanzar un **nuevo** `gate-<k+1>` en sesión limpia. (Este ciclo consume 1 ronda de `MAX_RETRIES`).

### Protocolo de Escape Valve en Wave Paralela
Cuando un applier postea `@coordinator [escape-valve]` (o `@s<N>-pilot [escape-valve]`):
1. **Pausa inmediata y quiesce (§4):** el coordinador postea a los demás appliers activos de la wave indicando terminar su edición atómica, dejar sin errores de sintaxis y quedar `waiting`. Esperar hasta que `swarm{action:"status"}` muestre a **todos** los appliers en `waiting`.
2. Evaluar si el motivo es un defecto de **precondición Gherkin** (`Background`/`Given` faltante o step reutilizado con precondición no satisfecha en `specs-workspace/changes/<change-id>/features/*.feature`) y aún no se aplicó auto-corrección en esta spec (**máximo 1 por spec**):
   - Si **NO** aplica o ya se usó la auto-corrección: mantener `.unchained/.apply-lock.json` intacto, hacer `kill` de los helpers si corresponde y devolver `STATUS: FAILED_ESCAPE_VALVE`.
   - Si **SÍ** aplica:
     1. Ejecutar `node bin/unchained.js unlock`.
     2. Agregar `featfix-1` (contrato en [subagent-prompts.md](./subagent-prompts.md#6-unchained-featfix-corrector-de-precondiciones-gherkin)): solo corrige pasos `Background`/`Given` en `features/*.feature` y espeja el cambio exacto en `delta.yaml`, luego ejecuta `node bin/unchained.js lint specs-workspace/changes/<change-id>/features`. **Prohibido** debilitar `When`/`Then` o eliminar escenarios.
     3. **Antes de re-`lock`:** auditar bajo `.agents/rules/tamper-triage-protocol.md` cualquier archivo en `test/steps/**/*.ts` nuevo o modificado por los appliers paralelos (re-sellar el lock los congela como baseline). Si aparece `TAMPER_CONFIRMED`, detener *fail-closed* sin re-sellar.
     4. Re-sellar `node bin/unchained.js lock --change <change-id>`.
     5. Registrar exactamente qué se corrigió en `ESCAPE_VALVE_NOTES`.
     6. Hacer `kill` de `featfix-1` y reanudar a los appliers en `waiting`.
- Esta política rige **idénticamente** en `/spec-autopilot` y `/spec-autoroadmap` (paridad total).

### Fase X — Cierre y Limpieza
1. Verificar en solo lectura que `.unchained/.apply-lock.json` **no** existe y ejecutar `node bin/unchained.js archive <change-id> --dry-run` (debe salir con código `0` y sin conflictos `git merge-tree` o *span*).
2. Hacer `kill` de todos los helpers de la spec (`applier-*`, `lverif-*`, `gate-*`, `featfix-*`).
3. Ejecutar el cierre según la tabla de diferencias (§5): en `/spec-autopilot` con `--auto-archive` activo (por defecto) y sin `SOURCE_OF_TRUTH_NOTES` pendientes, o en `/spec-autoroadmap`, agregar `archiver` (`s<N>-archiver`, o subagente `unchained-archiver` en `SEQUENTIAL_FALLBACK`), esperar su `[done]` y hacer `kill` del `archiver`. En `/spec-autopilot` solo con `--no-auto-archive` (o bloqueo por `SOURCE_OF_TRUTH_NOTES`), presentar el resumen ejecutivo y el bloque `/spec-archive <change-id>`.

---

## 4. Protocolo de Quiesce

Antes de ejecutar **cualquier** `node bin/unchained.js unlock` o `node bin/unchained.js lock --change <change-id>` (por `LEGITIMATE_TEST_EXTENSION` o por Escape Valve auto-gestionado):
1. El coordinador de spec debe verificar con `swarm{action:"status"}` que **todos** los `applier-*` de la spec estén en estado `waiting`.
2. Ningún worker debe estar escribiendo archivos ni corriendo mutaciones mientras cambia `.unchained/.apply-lock.json`.

---

## 5. Diferencias Permitidas entre Modos (Única Tabla)

Todo comportamiento **no** listado aquí debe ser idéntico entre `/spec-autopilot` y `/spec-autoroadmap`.

| Aspecto | `/spec-autopilot` | `/spec-autoroadmap` |
| :--- | :--- | :--- |
| Coordinador de spec | `coordinator` (agente raíz) | `s<N>-pilot` (worker de swarm) |
| `archive` + `merge` + `push` | Por defecto vía `archiver` (`--auto-archive` default `true`, desactivable con `--no-auto-archive` / `--auto-archive=false`) | Siempre (al aprobarse cada spec) |
| `SOURCE_OF_TRUTH_NOTES` | Bloquea `--auto-archive` hasta confirmación explícita del usuario | No bloquea el archivado ni el merge; acumula las notas para revisión humana al final (nunca edita `SOURCE_OF_TRUTH.md`) |
| `NEEDS_USER_ANSWERS` | Pausa y pregunta al usuario salvo que `--fully-autonomous` esté activo | Siempre auto-responde con Opción A (`--fully-autonomous` implícito) |
| Formato de salida | Resumen ejecutivo en `es` (y bloque ```` ```text ```` `/spec-archive <change-id>` solo si se omitió con `--no-auto-archive` o se bloqueó por `SOURCE_OF_TRUTH_NOTES`) | Bloque estructurado ultracompacto (`<= 25` líneas) del pilot hacia `@coordinator` |

---

## 6. Matriz de Decisión: Auto-Resuelto vs. Fail-Fast

| Evento | Política | Acción |
| :--- | :--- | :--- |
| `Open Questions` (`#N` / `OQ-*`) en `Next Increment` | **Auto-resuelto** | `proposer` elige Opción A en `spec-interview` y registra la resolución fechada en `### Open Questions` de `specs-workspace/roadmap.md`. |
| `LEGITIMATE_TEST_EXTENSION` puro (`test/steps/**/*.ts`) | **Auto-resuelto** | Quiesce -> triage por `git diff` -> re-sellar lock -> nuevo `gate-<k+1>`. |
| `LEGITIMATE_TEST_EXTENSION` mixto (steps nuevos + fallo código/helper nuevo) | **Auto-resuelto** | Quiesce -> remediar código o helper nuevo sin debilitar aserciones -> re-auditar `git diff` -> re-sellar lock -> nuevo `gate-<k+1>`. |
| `SOURCE_OF_TRUTH_NOTES` no vacío | **Diferenciado (§5)** | Nunca editar `SOURCE_OF_TRUTH.md`. En `autopilot` bloquea el auto-archivado (`--auto-archive`); en `autoroadmap` archiva y acumula para revisión humana final. |
| `TAMPER_CONFIRMED` (fuera de `test/steps/**/*.ts` o trampa en diff) | **Fail-fast global** | Prohibido `unlock`/re-`lock`; dejar en `feat/<slug>`, detener y escalar. |
| `ESCAPE_VALVE` en wave paralela por precondición Gherkin (`Background`/`Given`) | **Auto-resuelto (máx. 1 por spec)** | Quiesce de todos los appliers -> `unlock` -> `featfix-1` (solo `Background`/`Given` + espejo `delta.yaml`, `lint`) -> triage de `test/steps/**/*.ts` modificados -> re-`lock` -> reanudar appliers. Registrar en `ESCAPE_VALVE_NOTES`. |
| `ESCAPE_VALVE` arquitectónico/de negocio o reincidente | **Fail-fast global** | Dejar lock activo en `feat/<slug>`, detener y escalar. |
| `LANE_REJECTED` agotado (`MAX_RETRIES` por lane) | **Fail-fast global** | Dejar lock activo en `feat/<slug>`, detener y escalar con ítems del lane. |
| `MAX_RETRIES` agotado en `gate <-> applier` | **Fail-fast global** | Dejar lock activo en `feat/<slug>`, detener y reportar hallazgos. |
| `budget-check` retorna exit `1` (`TRIPPED_*` / `verdict=FAIL_CLOSED`) | **Fail-fast global** | Detener sin tocar `.apply-lock.json`, conservar `verify-audit.json` (`ESCALATE_RECIDIVE` \| `ESCALATE_BUDGET`) y escalar con `handoffs/escalation.json`. |
| Archivo compartido no previsto durante wave paralela | **Auto-resuelto (lease)** | Applier postea `[blocked]`; coordinador concede lease temporal de propiedad exclusiva a un único lane hasta su `[done]`. |
| `swarm` no disponible o `swarm add` falla | **Fallback secuencial** | Ejecutar mismas fases vía `define_subagent`/`invoke_subagent` (1 lane por vez, gatekeeper nuevo por ronda) y reportar `EXECUTION_MODE: SEQUENTIAL_FALLBACK`. |
| Conflicto `git merge-tree` / *span* en `archive --dry-run` | **Fail-fast global** | Abortar sin mutar `specs/`, dejar en `feat/<slug>`, detener. |
| Conflicto en `git merge` hacia `main` o fallo en `git push origin main` | **Fail-fast global** | Si hubo conflicto de merge: `git merge --abort` y volver a `feat/<slug>`; detener. |
| `ABORTED_LANE_0` o `ABORTED_TIER_1` | **Fail-fast global** | Detener para evitar romper dependencias declaradas y reportar ruta recomendada. |

---

## 7. Plantillas de Eventos Cortos en el Board (`1–3` líneas)

Los eventos del board son punteros compactos al Blackboard tipado `4A` (`handoffs/`, `digests/`). Sellar todo paquete con `node bin/unchained.js swarm packet <ruta> --seal` antes de emitirlo y comprimir todo fallo con `node bin/unchained.js swarm digest --change <change-id> --input <log>`.

### Applier -> Verificador de lane
```text
@lverif-<k> [done] lane <lane> | tareas: T1,T2 | Verify: PASS | archivos: <lista corta>
packet: .unchained/.swarm-tmp/<change-id>/handoffs/<seq>-applier-to-lverif.json
```

### Verificador de lane -> Coordinador o Applier
```text
@coordinator LANE_APPROVED lane <lane> | tareas: T1,T2 | Verify: PASS
packet: .unchained/.swarm-tmp/<change-id>/handoffs/<seq>-lverif-to-coord.json
```
```text
@applier-<lane> LANE_REJECTED lane <lane> | ítems: 1) <archivo:línea motivo>; 2) ...
digest: .unchained/.swarm-tmp/<change-id>/digests/<tool>-<ts>.digest.json
```

### Gatekeeper -> Coordinador
Sellar el `SwarmHandoffPacket` en `.unchained/.swarm-tmp/<change-id>/handoffs/gate-<k>.json` (y, si falla, su `FailureDigest` en `digests/`) y postear:
```text
@coordinator [done] VERDICT: APPROVED | REJECTED_REMEDIABLE | REJECTED_TAMPER_ESCALATION | lock: RELEASED | ACTIVE
packet: .unchained/.swarm-tmp/<change-id>/handoffs/gate-<k>.json | digest: <ruta o none>
```

### Escape Valve / Bloqueo -> Coordinador
```text
@coordinator [escape-valve] lane <lane> | tipo: GHERKIN_PRECOND | ARCH | motivo: <1 línea>
digest: .unchained/.swarm-tmp/<change-id>/digests/<tool>-<ts>.digest.json
```
```text
@coordinator [blocked] lane <lane> | archivo compartido: <ruta> | motivo: <1 línea>
```

### Remediación de Gate / Verificador -> Applier (micro-bloque APE 1–3 líneas + digest)
Antes de enviar, aplicar *Self-Refine* no bloqueante: confirmar que la causa raíz y el criterio `Verify:` caen dentro del `Scope/Lease` asignado.
```text
@applier-<lane> [remediate] Causa #<seq>: <archivo:línea y defecto raíz exacto> | Scope: <rutas exclusivas>
Verify: <comando acotado> | digest: .unchained/.swarm-tmp/<change-id>/digests/<tool>-<ts>.digest.json
Reportar a: @lverif-<k> con packet sellado
```

---

## 8. Plantilla Base XML de Brief por Delta (checklist APE local — `skills/auto-prompt-engineering/SKILL.md`)

Usar esta estructura autocontenida **por delta** (omitiendo bloques opcionales vacíos y apuntando a `subagent-prompts.md §<N>` en lugar de duplicar ~40 líneas estáticas) en cada `swarm add` y en cada `Prompt` de `invoke_subagent` (`SEQUENTIAL_FALLBACK`) para `proposer`, `applier-<lane>`, `lverif-<k>`, `gate-<ronda>`, `featfix-<ronda>` y `archiver`:

```xml
<role>
Sos <worker-name> (<rol exacto en subagent-prompts.md>) para la spec `<change-id>` en rama `feat/<change-id>`.
</role>

<objective>
<Verbo concreto + entregable verificable de esta fase/lane> y reportar el resultado a `@<destinatario>`.
</objective>

<context>
- CHANGE_ID: <change-id> | BRANCH: feat/<change-id> | LANE: <lane o N/A>
- Contrato obligatorio a leer primero: .agents/skills/spec-autopilot/references/subagent-prompts.md (§<N> <rol>) y .agents/skills/spec-autopilot/references/swarm-protocol.md (§2, §3).
- Insumos exactos: micro-brief `unchained swarm brief --role <rol> --change <change-id>` (`.unchained/.swarm-tmp/<change-id>/briefs/<rol>.brief.json`), `tasks.md`, `proposal.md`, `design.md`, `impact.txt`, último `packet`/`digest` sellado en `handoffs/`/`digests/` o `#seq` previo.
</context>

<scope>
- Permitido modificar: <lista exacta de archivos exclusivos del lane o "Solo artefactos tipados en .unchained/.swarm-tmp/<change-id>/{handoffs,digests,logs}/" en roles read-only>.
- Fuera de alcance (mantener intacto): archivos de otros lanes, `tasks.md` (single-writer del coordinador), rutas bloqueadas (`locked_paths_during_apply`) y `SOURCE_OF_TRUTH.md`.
</scope>

<instructions>
1. <Tarea / comando Verify: exacto y acotado>
2. <Validación observable antes de emitir `[done]`>
<!-- Si el worker corre en modelo rápido (helium) sobre diagnóstico/remediación, incluir 3 pasos numerados de verificación observable: (1) reproducir/inspeccionar archivo exacto, (2) aplicar cambio mínimo dentro de Scope, (3) re-ejecutar Verify: acotado. En modelos razonadores (neon), omitir CoT forzado. -->
</instructions>

<constraints>
- Conservá limpia la copia de trabajo compartida (usá `pnpm exec vitest run <archivo>` y `pnpm exec tsc --noEmit` en waves paralelas; evitá `pnpm build` concurrente porque borra `dist/`).
- Ante archivo compartido no previsto o contradicción de specs, escalá al coordinador (`@<coord> [blocked]` o `@<coord> [escape-valve]`) en lugar de modificar archivos fuera de `<scope>`.
- Basá toda afirmación en archivos y salidas reales; persistí evidencia estructurada en `.unchained/.swarm-tmp/<change-id>/{handoffs,digests,logs}/` usando `unchained swarm packet --seal` y `unchained swarm digest`.
</constraints>

<output_format>
Posteá a `@<destinatario>` un evento de `1–3` líneas usando la plantilla exacta de `swarm-protocol.md` §7 y `subagent-prompts.md` §<N>, referenciando el `packet`/`digest` sellado.
Criterios de éxito:
- [ ] <Criterio verificable 1 (ej. Verify: en verde)>
- [ ] <Criterio verificable 2 (ej. cero archivos editados fuera de `<scope>`)>
</output_format>
```
