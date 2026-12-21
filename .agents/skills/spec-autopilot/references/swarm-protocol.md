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
| Archiver | `archiver` (solo si `--auto-archive`) | `s<N>-archiver` | Ejecuta `spec-archive`, validación de corpus/invariantes, sincronización de `roadmap.md`, merge `--no-ff` a `main` y push sin `--force`. |

---

## 2. Reglas Generales de Swarm y Copia Compartida

1. **Inicio del coordinador raíz:** leer primero el skill builtin `swarm` (`C:\Users\codek\.gemini\antigravity\builtin\skills\native_swarm\SKILL.md`) antes del primer `swarm{action:"add"}`, definir `swarm{action:"title", ...}` y, si el skill `swarm_monitor` está disponible en la sesión, agregar `monitor` (**solo el agente raíz**, nunca un `s<N>-pilot`). Al finalizar todo el trabajo, el raíz postea `[done] <resumen>` sin `@` para silenciar al monitor.
2. **Modelo y workspace:** invocar siempre a los workers **sin `model`** (heredan el del coordinador) y **sin `workspace`** (`inherit` — misma copia de trabajo; prohibido `share`/`branch` porque `.unchained/.apply-lock.json` no viaja a copias aisladas y fragmentaría el lock único).
3. **Las board tools llegan un turno tarde:** en el turno que crea el swarm, solo ejecutar `swarm add` y terminar el turno; `post_message`, `read_board` y `swarm_wait` aparecen en el turno siguiente.
4. **El brief es público y es todo lo que recibe el worker (estándar `/auto-prompt-engineering`):** redactar cada `brief` de `swarm add` y cada `Prompt` en `SEQUENTIAL_FALLBACK` siguiendo `auto-prompt-engineering` (`C:\Users\codek\.gemini\config\skills\auto-prompt-engineering\SKILL.md`):
   - **Puerta Cerrada (Cero Contexto Implícito):** incluir explícitamente `CHANGE_ID`, rama `feat/<change-id>`, rol, sección exacta de [subagent-prompts.md](./subagent-prompts.md), lane asignado, tareas, lista de archivos exclusivos, comandos `Verify:` aplicables, destinatario (`@<peer>`) y plantilla `[done]`, sin asumir memoria del historial del coordinador.
   - **Primacía y Recencia:** ubicar `<role>` y `<objective>` al inicio, `<context>`, `<scope>` e `<instructions>` en el medio, y `<constraints>` (encuadre positivo + breve "por qué") junto con `<output_format>` (*Definition of Done* y plantilla `[done]`) al final.
   - **Delimitación XML compacta:** usar etiquetas semánticas (`<role>`, `<objective>`, `<context>`, `<scope>`, `<instructions>`, `<constraints>`, `<output_format>`) omitiendo secciones innecesarias para maximizar densidad de señal (ver plantilla en §8).
   - **Sin *Chain-of-Thought* forzado:** no agregar instrucciones tipo *"piensa paso a paso"* porque los workers heredan modelos de razonamiento; priorizar criterios verificables y contratos de salida.
   - **Auditoría *Self-Refine* previa al despacho:** antes de llamar a `swarm add` o `invoke_subagent`, comprobar aislamiento, posición de reglas críticas, concisión, encuadre positivo y verificabilidad del criterio de cierre.
5. **Posts cortos y evidencia en archivo:**
   - Cada post en el board debe tener **`<= 15` líneas**.
   - Logs, diffs y reportes extensos se guardan en `target/unchained-swarm/<change-id>/<worker>.md` (ignorado por `/target/` en `.gitignore`), citando únicamente la ruta.
   - Referir posts previos por su número de secuencia (`#4`, `#7`), **nunca** copiar o resumir reportes ajenos dentro de otro mensaje.
   - **`@mention` es timbre de wakeup, no CC:** etiquetar solo al siguiente actor. Al coordinador de spec solo en `[done]`, `[blocked]` o `[escape-valve]`. En `/spec-autoroadmap`, los helpers reportan a `@s<N>-pilot`, **nunca** a `@coordinator`.
6. **Espera reactiva:** usar siempre `swarm_wait{since:N}` (prohibido hacer polling en bucle con `read_board`).
7. **Invariantes de sesión limpia:**
   - Un worker **nunca** cambia de rol.
   - `applier` ≠ `verificador` (ni `lverif` ni `gate`).
   - `proposer` nunca aplica.
   - Cada ronda de `gate-<ronda>` es un worker **nuevo** en sesión limpia.
8. **Single-writer de `tasks.md`:** **únicamente el coordinador de spec** marca checkboxes (`- [x]`) en `specs-workspace/changes/<change-id>/tasks.md`, y solo después de recibir `LANE_APPROVED`.
9. **Comandos y acciones prohibidas para cualquier worker:**
   - `git stash`, `git checkout`, `git reset`, `git restore`, `git clean`.
   - `cargo clean`.
   - `cargo fmt` global (usar `rustfmt <archivos propios>`).
   - Definir un `CARGO_TARGET_DIR` propio por worker.
   - Editar archivos fuera de la lista exclusiva asignada a su lane (salvo lease explícito del coordinador).
10. **Fallback secuencial (`EXECUTION_MODE: SEQUENTIAL_FALLBACK`):** si la herramienta `swarm` no está disponible o `swarm add` falla, ejecutar exactamente las mismas fases (`P -> L -> A -> G -> X`) usando `define_subagent` / `invoke_subagent` con los contratos de [subagent-prompts.md](./subagent-prompts.md), recorriendo los lanes de a uno por vez en orden de wave y manteniendo un gatekeeper nuevo por cada ronda. Reportar explícitamente `EXECUTION_MODE: SEQUENTIAL_FALLBACK`.

---

## 3. Flujo por Spec (`P -> L -> A -> G -> X`)

### Fase P — Propuesta (`proposer`)
1. Agregar `proposer` (`s<N>-proposer` en autoroadmap) con el contrato de [subagent-prompts.md](./subagent-prompts.md#1-unchained-proposer).
2. Evaluar su salida `[done]`:
   - `STATUS: NEEDS_USER_ANSWERS`: en `/spec-autopilot` sin `--fully-autonomous`, consultar al usuario (ej. `ask_question`) y postear las respuestas a `@proposer`; en `--fully-autonomous` o `/spec-autoroadmap`, `proposer` ya auto-respondió con Opción A.
   - `STATUS: ABORTED_LANE_0` o `STATUS: ABORTED_TIER_1`: hacer `kill` del `proposer` y terminar la spec devolviendo ese estado.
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
2. Ejecutar `npx unchained lock --change <change-id>`.
3. Ejecutar `npx unchained impact --change <change-id>` y guardar la salida en `target/unchained-swarm/<change-id>/impact.txt`.

### Fase A — Waves de Implementación Paralela (`applier-<lane>` + `lverif-<k>`)
Recorrer las waves del `## Parallel Execution Plan` en orden estricto (`Wave 0`, luego `Wave 1`, ...):
1. Para la wave actual (con `n` lanes, `n <= MAX_PARALLEL`):
   - Agregar un `applier-<lane>` por cada lane de la wave.
   - Agregar `ceil(n / 2)` verificadores de lane (`lverif-1`, `lverif-2`, ..., mínimo `1`), asignando explícitamente en cada brief qué lanes le corresponden auditar.
2. **Ejecución del applier:**
   - Implementa únicamente las tareas y archivos de su lane (sin tocar `tasks.md`).
   - Corre los `Verify:` acotados de su lane (`cargo test --lib <mod>::`, `cargo test --test bdd -- --name "<escenario>"`, nunca `cargo test <filtro>` pelado).
   - Nota: mensajes `Blocking waiting for file lock` de Cargo son normales en copia compartida; esperar sin cancelar ni cambiar `CARGO_TARGET_DIR`.
   - Error de compilación en archivo ajeno: **no tocarlo**; postear 1 línea al `@applier-<dueño>` y esperar.
   - Archivo compartido no previsto: postear `@coordinator [blocked]` (o `@s<N>-pilot [blocked]`). El coordinador concede un **lease temporal** a un único lane (`@applier-b lease Cargo.toml hasta tu [done]`); los demás no lo tocan hasta que el lease termine.
   - Al terminar, postea `@lverif-<k> [done] lane <lane> | ...`.
3. **Ejecución del verificador de lane (`lverif-<k>`):**
   - Solo lectura de producto (solo escribe su reporte en `target/unchained-swarm/<change-id>/<worker>.md`).
   - Revisa `git diff -- <archivos del lane>` + untracked del lane contra las tareas y `Must-Be-True` del lane.
   - Re-corre los `Verify:` del lane.
   - Verifica cero `.skip`/`.only`, cero aserciones debilitadas y cero archivos sin dueño dentro de su alcance.
   - Si aprueba: postea `@coordinator` (o `@s<N>-pilot`) `LANE_APPROVED lane <lane> | ...`. El coordinador marca `[x]` en `tasks.md` para las tareas de ese lane.
   - Si rechaza: postea `@applier-<lane> LANE_REJECTED lane <lane> | ítems ...`.
4. **Límite de rondas por lane:** máximo `MAX_RETRIES` ciclos `applier <-> lverif` por lane; si se agota, el applier o verificador escala `[blocked]` y el coordinador devuelve `FAILED_MAX_RETRIES` con el lock activo.
5. **Reutilización para remediación:** los `applier-<lane>` y `lverif-<k>` permanecen vivos en estado `waiting` hasta que el gate final devuelva `APPROVED`.

### Fase G — Gatekeeper Independiente (`gate-<ronda>`, `k = 1..MAX_RETRIES`)
1. Confirmar mediante `swarm{action:"status"}` que **todos** los appliers están `waiting` (quiesce, ver §4).
2. Agregar un **nuevo** worker `gate-<k>` (`s<N>-gate-<k>` en autoroadmap) con el contrato completo de `unchained-verifier` en [subagent-prompts.md](./subagent-prompts.md#4-unchained-verifier-gatekeeper-independiente).
3. Evaluar el veredicto devuelto (detalle completo en `target/unchained-swarm/<change-id>/gate-<k>.md`):
   - **`VERDICT: APPROVED`:** el gatekeeper ya ejecutó `npx unchained unlock`. Salir de la Fase G y pasar a Fase X.
   - **`VERDICT: REJECTED_REMEDIABLE`:**
     - Si `k < MAX_RETRIES`: el coordinador mapea cada ítem de `REMEDIATION_ITEMS` a su lane por propiedad de archivos y postea **en paralelo** a los appliers afectados (`@applier-<lane> corregí ítems 2,3 de #NN`). Cada applier remedia en contexto caliente, pasa por su `lverif-<k>` y, una vez re-aprobados todos los lanes afectados y vueltos a `waiting`, se agrega un **nuevo** `gate-<k+1>`.
     - Si `k == MAX_RETRIES`: detener *fail-closed* con el lock activo y reportar `FAILED_MAX_RETRIES`.
   - **`VERDICT: REJECTED_TAMPER_ESCALATION`:**
     - Garantizar quiesce (§4) y aplicar estrictamente `.agents/rules/tamper-triage-protocol.md` inspeccionando `git status --porcelain` y `git diff` sobre los archivos reportados:
     - **Caso `TAMPER_CONFIRMED`** (archivos fuera de `testing.step_definitions_globs` como `.feature`, `tests/fixtures/**`, `.unchained/invariants.yaml`; o debilitamiento/evasión/mutación de steps preexistentes): **PROHIBIDO** ejecutar `unchained unlock` o re-`lock`. Detener *fail-closed* y devolver `FAILED_TAMPER_CONFIRMED`.
     - **Caso `LEGITIMATE_TEST_EXTENSION` puro** (solo `testing.step_definitions_globs`, cero mutación/debilitamiento de steps existentes, resto de compuertas en verde): documentar evidencia, re-sellar el lock (`npx unchained lock --change <change-id>`; si el CLI rechaza sobrescribir, `npx unchained unlock; npx unchained lock --change <change-id>`) y lanzar un **nuevo** `gate-<k+1>` en sesión limpia.
     - **Caso `LEGITIMATE_TEST_EXTENSION` mixto con fallo remediable en código de producto:** si además del agregado legítimo en `tests/steps/**` hay fallos en código de producto/templates, re-sellar el lock primero, despachar remediación al `applier-<lane>` dueño del código afectado (fuera de rutas protegidas), validar con su `lverif` y lanzar un **nuevo** `gate-<k+1>`.
     - **Caso `LEGITIMATE_TEST_EXTENSION` mixto con bug en un helper/step recién agregado dentro de `tests/steps/**`:** solo si `git diff` confirma que el defecto está exclusivamente en código nuevo agregado en esta spec (sin tocar steps preexistentes), despachar remediación acotada al `applier-<lane>` dueño de ese helper/step nuevo manteniendo aserciones reales, re-auditar `git diff` bajo `tamper-triage-protocol.md`, re-sellar el lock y lanzar un **nuevo** `gate-<k+1>` en sesión limpia. (Este ciclo consume 1 ronda de `MAX_RETRIES`).

### Protocolo de Escape Valve en Wave Paralela
Cuando un applier postea `@coordinator [escape-valve]` (o `@s<N>-pilot [escape-valve]`):
1. **Pausa inmediata y quiesce (§4):** el coordinador postea a los demás appliers activos de la wave indicando terminar su edición atómica, dejar compilando y quedar `waiting`. Esperar hasta que `swarm{action:"status"}` muestre a **todos** los appliers en `waiting`.
2. Evaluar si el motivo es un defecto de **precondición Gherkin** (`Background`/`Given` faltante o step reutilizado con precondición no satisfecha en `specs-workspace/changes/<change-id>/features/*.feature`) y aún no se aplicó auto-corrección en esta spec (**máximo 1 por spec**):
   - Si **NO** aplica o ya se usó la auto-corrección: mantener `.unchained/.apply-lock.json` intacto, hacer `kill` de los helpers si corresponde y devolver `STATUS: FAILED_ESCAPE_VALVE`.
   - Si **SÍ** aplica:
     1. Ejecutar `npx unchained unlock`.
     2. Agregar `featfix-1` (contrato en [subagent-prompts.md](./subagent-prompts.md#6-unchained-featfix-corrector-de-precondiciones-gherkin)): solo corrige pasos `Background`/`Given` en `features/*.feature` y espeja el cambio exacto en `delta.yaml`, luego ejecuta `npx unchained lint specs-workspace/changes/<change-id>/features`. **Prohibido** debilitar `When`/`Then` o eliminar escenarios.
     3. **Antes de re-`lock`:** auditar bajo `.agents/rules/tamper-triage-protocol.md` cualquier archivo en `tests/steps/**` nuevo o modificado por los appliers paralelos (re-sellar el lock los congela como baseline). Si aparece `TAMPER_CONFIRMED`, detener *fail-closed* sin re-sellar.
     4. Re-sellar `npx unchained lock --change <change-id>`.
     5. Registrar exactamente qué se corrigió en `ESCAPE_VALVE_NOTES`.
     6. Hacer `kill` de `featfix-1` y reanudar a los appliers en `waiting`.
- Esta política rige **idénticamente** en `/spec-autopilot` y `/spec-autoroadmap` (paridad total).

### Fase X — Cierre y Limpieza
1. Verificar en solo lectura que `.unchained/.apply-lock.json` **no** existe y ejecutar `npx unchained archive <change-id> --dry-run` (debe salir con código `0` y sin conflictos `git merge-tree` o *span*).
2. Hacer `kill` de todos los helpers de la spec (`applier-*`, `lverif-*`, `gate-*`, `featfix-*`).
3. Ejecutar el cierre según la tabla de diferencias (§5): en `/spec-autopilot` sin `--auto-archive`, presentar resumen ejecutivo y bloque `/spec-archive <change-id>`; con `--auto-archive` (y sin `SOURCE_OF_TRUTH_NOTES` pendientes) o en `/spec-autoroadmap`, agregar `archiver` (`s<N>-archiver`), esperar su `[done]` y hacer `kill` del `archiver`.

---

## 4. Protocolo de Quiesce

Antes de ejecutar **cualquier** `npx unchained unlock` o `npx unchained lock --change <change-id>` (por `LEGITIMATE_TEST_EXTENSION` o por Escape Valve auto-gestionado):
1. El coordinador de spec debe verificar con `swarm{action:"status"}` que **todos** los `applier-*` de la spec estén en estado `waiting`.
2. Ningún worker debe estar escribiendo archivos ni corriendo mutaciones mientras cambia `.unchained/.apply-lock.json`.

---

## 5. Diferencias Permitidas entre Modos (Única Tabla)

Todo comportamiento **no** listado aquí debe ser idéntico entre `/spec-autopilot` y `/spec-autoroadmap`.

| Aspecto | `/spec-autopilot` | `/spec-autoroadmap` |
| :--- | :--- | :--- |
| Coordinador de spec | `coordinator` (agente raíz) | `s<N>-pilot` (worker de swarm) |
| `archive` + `merge` + `push` | Solo si se pasa `--auto-archive` explícitamente; por defecto deja listo `/spec-archive <change-id>` | Siempre (al aprobarse cada spec) |
| `SOURCE_OF_TRUTH_NOTES` | Bloquea `--auto-archive` hasta confirmación explícita del usuario | No bloquea el archivado ni el merge; acumula las notas para revisión humana al final (nunca edita `source_of_truth.md`) |
| `NEEDS_USER_ANSWERS` | Pausa y pregunta al usuario salvo que `--fully-autonomous` esté activo | Siempre auto-responde con Opción A (`--fully-autonomous` implícito) |
| Formato de salida | Resumen ejecutivo en `es-AR` + bloque ```` ```text ```` `/spec-archive <change-id>` | Bloque estructurado ultracompacto (`<= 25` líneas) del pilot hacia `@coordinator` |

---

## 6. Matriz de Decisión: Auto-Resuelto vs. Fail-Fast

| Evento | Política | Acción |
| :--- | :--- | :--- |
| `Open Questions` (`OQ-*`) en `Next Increment` | **Auto-resuelto** | `proposer` elige Opción A en `spec-interview` y registra la resolución fechada en `### Open Questions` de `specs-workspace/roadmap.md`. |
| `LEGITIMATE_TEST_EXTENSION` puro (`tests/steps/**`) | **Auto-resuelto** | Quiesce -> triage por `git diff` -> re-sellar lock -> nuevo `gate-<k+1>`. |
| `LEGITIMATE_TEST_EXTENSION` mixto (steps nuevos + fallo código/helper nuevo) | **Auto-resuelto** | Quiesce -> remediar código o helper nuevo sin debilitar aserciones -> re-auditar `git diff` -> re-sellar lock -> nuevo `gate-<k+1>`. |
| `SOURCE_OF_TRUTH_NOTES` no vacío | **Diferenciado (§5)** | Nunca editar `source_of_truth.md`. En `autopilot` bloquea `--auto-archive`; en `autoroadmap` archiva y acumula para revisión humana final. |
| `TAMPER_CONFIRMED` (fuera de `step_definitions_globs` o trampa en diff) | **Fail-fast global** | Prohibido `unlock`/re-`lock`; dejar en `feat/<slug>`, detener y escalar. |
| `ESCAPE_VALVE` en wave paralela por precondición Gherkin (`Background`/`Given`) | **Auto-resuelto (máx. 1 por spec)** | Quiesce de todos los appliers -> `unlock` -> `featfix-1` (solo `Background`/`Given` + espejo `delta.yaml`, `lint`) -> triage de `tests/steps/**` modificados -> re-`lock` -> reanudar appliers. Registrar en `ESCAPE_VALVE_NOTES`. |
| `ESCAPE_VALVE` arquitectónico/de negocio o reincidente | **Fail-fast global** | Dejar lock activo en `feat/<slug>`, detener y escalar. |
| `LANE_REJECTED` agotado (`MAX_RETRIES` por lane) | **Fail-fast global** | Dejar lock activo en `feat/<slug>`, detener y escalar con ítems del lane. |
| `MAX_RETRIES` agotado en `gate <-> applier` | **Fail-fast global** | Dejar lock activo en `feat/<slug>`, detener y reportar hallazgos. |
| Archivo compartido no previsto durante wave paralela | **Auto-resuelto (lease)** | Applier postea `[blocked]`; coordinador concede lease temporal de propiedad exclusiva a un único lane hasta su `[done]`. |
| `swarm` no disponible o `swarm add` falla | **Fallback secuencial** | Ejecutar mismas fases vía `define_subagent`/`invoke_subagent` (1 lane por vez, gatekeeper nuevo por ronda) y reportar `EXECUTION_MODE: SEQUENTIAL_FALLBACK`. |
| Conflicto `git merge-tree` / *span* en `archive --dry-run` | **Fail-fast global** | Abortar sin mutar `specs/`, dejar en `feat/<slug>`, detener. |
| Conflicto en `git merge` hacia `main` o fallo en `git push origin main` | **Fail-fast global** | Si hubo conflicto de merge: `git merge --abort` y volver a `feat/<slug>`; detener. |
| `ABORTED_LANE_0` o `ABORTED_TIER_1` | **Fail-fast global** | Detener para evitar romper dependencias declaradas y reportar ruta recomendada. |

---

## 7. Plantillas de Posts Cortos en el Board (`<= 15` líneas)

### Applier -> Verificador de lane
```text
@lverif-<k> [done] lane <lane> | tareas: T1,T2 | Verify: PASS | archivos: <lista corta> | evidencia: target/unchained-swarm/<change-id>/<worker>.md
```

### Verificador de lane -> Coordinador o Applier
```text
@coordinator LANE_APPROVED lane <lane> | tareas: T1,T2 | Verify: PASS | evidencia: target/unchained-swarm/<change-id>/<worker>.md
```
```text
@applier-<lane> LANE_REJECTED lane <lane> | ítems: 1) <archivo:línea motivo>; 2) ... | evidencia: target/unchained-swarm/<change-id>/<worker>.md
```

### Gatekeeper -> Coordinador
Guardar el bloque `VERDICT` completo en `target/unchained-swarm/<change-id>/gate-<k>.md` y postear:
```text
@coordinator [done] VERDICT: APPROVED | REJECTED_REMEDIABLE | REJECTED_TAMPER_ESCALATION | lock: RELEASED | ACTIVE | ítems: <resumen corto> | evidencia: target/unchained-swarm/<change-id>/gate-<k>.md
```

### Escape Valve / Bloqueo -> Coordinador
```text
@coordinator [escape-valve] lane <lane> | tipo: GHERKIN_PRECOND | ARCH | motivo: <1 línea> | evidencia: target/unchained-swarm/<change-id>/<worker>.md
```
```text
@coordinator [blocked] lane <lane> | archivo compartido: <ruta> | motivo: <1 línea>
```

---

## 8. Plantilla Base XML de Brief para Workers (`/auto-prompt-engineering`)

Usar esta estructura autocontenida (omitiendo bloques opcionales vacíos) en cada `swarm add` y en cada `Prompt` de `invoke_subagent` (`SEQUENTIAL_FALLBACK`) para `proposer`, `applier-<lane>`, `lverif-<k>`, `gate-<ronda>`, `featfix-<ronda>` y `archiver`:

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
- Insumos exactos: <rutas de tasks.md, proposal.md, design.md, impact.txt, evidencia previa #seq si aplica>.
</context>

<scope>
- Permitido modificar: <lista exacta de archivos exclusivos del lane o "Solo reporte en target/unchained-swarm/<change-id>/<worker>.md" en roles read-only>.
- Fuera de alcance (mantener intacto): archivos de otros lanes, `tasks.md` (single-writer del coordinador), rutas bloqueadas (`locked_paths_during_apply`) y `source_of_truth.md`.
</scope>

<instructions>
1. <Tarea / comando Verify: exacto y acotado>
2. <Validación observable antes de emitir `[done]`>
</instructions>

<constraints>
- Conservá limpia la copia de trabajo compartida (usá `rustfmt <archivos propios>` y el `target/` compartido para no romper otros lanes).
- Ante archivo compartido no previsto o contradicción de specs, escalá al coordinador (`@<coord> [blocked]` o `@<coord> [escape-valve]`) en lugar de modificar archivos fuera de `<scope>`.
- Basá toda afirmación en archivos y salidas reales; guardá evidencia extensa en `target/unchained-swarm/<change-id>/<worker>.md`.
</constraints>

<output_format>
Posteá a `@<destinatario>` un mensaje `<= 15` líneas usando la plantilla exacta de `swarm-protocol.md` §7 y `subagent-prompts.md` §<N>.
Criterios de éxito:
- [ ] <Criterio verificable 1 (ej. Verify: en verde)>
- [ ] <Criterio verificable 2 (ej. cero archivos editados fuera de `<scope>`)>
</output_format>
```
