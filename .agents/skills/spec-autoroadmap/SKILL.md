---
name: spec-autoroadmap
description: >-
  Orquesta automáticamente la ejecución secuencial de un roadmap Unchained completo
  (`## Active Increment` en orden topológico y promoción automática de `## Next Increment`
  resolviendo `Open Questions` con Opción A), lanzando un subagente `unchained-spec-pilot`
  aislado por cada spec hasta archivar, mergear y pushear a `origin/main` sin saturar
  el contexto raíz. Usar cuando el usuario invoca /spec-autoroadmap o pide ejecutar
  múltiples specs del roadmap de forma autónoma en sesiones largas.
---

# Orquestador Autónomo de Roadmap Unchained (`spec-autoroadmap`)

## 1. Idioma y Contrato
- Determinar el idioma de respuesta según `.unchained/project-profile.yaml` (`project.user_language`, `es-AR` en este repositorio) o la prosa del último mensaje del usuario.
- Mantener paridad contractual: redactar artefactos bajo `specs-workspace/` en `project.user_language`, preservando en inglés exacto las palabras clave Gherkin (`Feature`, `Rule`, `Scenario`, `Given`, `When`, `Then`, `And`, `But`), marcadores (`## Active Increment`, `## Next Increment`, `## Future Possibilities`, `## Completed`, `### Open Questions`), claves YAML y comandos CLI.
- **Anti-deriva para handoffs:** un bloque de handoff en inglés (`Progress`, `Key Artifacts/Decisions`, `Next Goal`) nunca cambia el idioma de respuesta.

## 2. Parámetros de Invocación
- **Sin parámetros (default):** ejecuta todas las specs pendientes de `## Active Increment` (ordenadas topológicamente por `Depende de:`) y, al agotarlas, **promueve y ejecuta automáticamente** los ítems de `## Next Increment` resolviendo sus `Open Questions` (`OQ-*`) con **Opción A**. **Nunca** promueve `## Future Possibilities` ni `## Non-Goals`.
- `--only-active`: ejecuta únicamente las specs pendientes de `## Active Increment` sin promover `## Next Increment`.
- `--only <slug1,slug2,...>`: ejecuta solo los slugs indicados (respetando dependencias declaradas si ambos están en la lista).
- `--from <slug>`: inicia la cola a partir del slug indicado (útil para reanudar o saltar manualmente).
- `--max-specs <N>`: limita la cantidad máxima de specs a procesar en la sesión actual.
- `--max-retries <N>` (opcional, default `3`): cantidad máxima de rondas `verify <-> apply` por cada spec dentro de su piloto.

## 3. Arquitectura de 2 Niveles y Reglas de Aislamiento
Para evitar la saturación de contexto en sesiones largas (50k–65k+ tokens por spec), el sistema opera en **2 niveles estrictos**:
1. **Nivel 1 — Orquestador Raíz (`spec-autoroadmap`):**
   - Actúa **exclusivamente como coordinador de cola**: ejecuta pre-flight/post-flight de solo lectura, ordena dependencias, lanza `unchained-spec-pilot`, actualiza `update_steps` y acumula resúmenes compactos.
   - **Prohibido** leer/editar código de producto, templates o tests, o ejecutar `cargo test` / `cargo clippy` en el contexto raíz.
2. **Nivel 2 — Piloto por Spec (`unchained-spec-pilot`):**
   - Definir con `define_subagent` (`EnableWriteTools: true`, `EnableMCPTools: true`, **`EnableSubagentTools: true`**) usando el contrato de [references/pilot-contract.md](./references/pilot-contract.md).
   - **Fallback:** si `define_subagent` no estuviera disponible, invocar `TypeName: "self"` inyectando el contrato completo de `pilot-contract.md` en el `Prompt`.
   - Cada piloto coordina internamente los subagentes de fase (`unchained-proposer`, `unchained-applier`, `unchained-verifier`, `unchained-archiver`, todos con `EnableSubagentTools: false`) en sesiones limpias y devuelve al orquestador raíz **únicamente** un reporte estructurado ultracompacto (`<= 25` líneas).
3. **Reglas de ejecución obligatorias:**
   - Usar `Workspace: "inherit"` y `Model: "inherit"` (salvo pedido explícito del usuario).
   - **Secuencialidad estricta:** lanzar **1 piloto a la vez** y terminar el turno esperando su notificación reactiva (prohibido hacer polling).
   - **Aislamiento de sesión:** cada spec **DEBE** invocar un `unchained-spec-pilot` **nuevo** con `invoke_subagent` (prohibido reutilizar `conversationId` entre specs).

## 4. Flujo de Fases

### Fase 0 — Pre-flight y Construcción de Cola (Orquestador, solo lectura)
1. Verificar estado limpio en `main` (comandos PowerShell 5.1 en [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md)):
   - `git branch --show-current` debe ser exactamente `main`.
   - `git status --porcelain` debe estar vacío.
   - `Test-Path .unchained/.apply-lock.json` debe ser `False`.
   - Ejecutar `npx unchained status --format json`.
   - Si alguna precondición falla (rama distinta de `main`, árbol sucio o lock residual activo), **detener *fail-closed*** y reportar el diagnóstico exacto para reanudación.
2. Leer `specs-workspace/roadmap.md` y listar `specs-workspace/changes/archive/` (más `specs-workspace/changes/` activos):
   - Omitir automáticamente cualquier slug ya listado en `## Completed` o archivado en `specs-workspace/changes/archive/`.
   - Ordenar `## Active Increment` topológicamente según `Depende de:` (si hay ciclos o dependencias inexistentes sin archivar, detener *fail-closed*).
   - Si no se pasó `--only-active` ni `--only`, encolar los ítems de `## Next Increment` adjuntando sus `Open Questions` (`OQ-*`) de `### Open Questions`.
   - Aplicar filtros `--only`, `--from` y `--max-specs`. Si la cola queda vacía, informar al usuario y finalizar en verde.
3. Definir `unchained-spec-pilot` y publicar el checklist de specs con `update_steps`.

### Fase 1 — Bucle Secuencial de Pilotos (`1` spec a la vez)
Para cada `<slug>` de la cola:
1. Marcar la spec `in_progress` en `update_steps` y lanzar un **nuevo** `invoke_subagent`:
   - `TypeName: "unchained-spec-pilot"`
   - `Role: "Spec Pilot: <slug>"`
   - `Prompt`: usar la plantilla de [references/pilot-contract.md](./references/pilot-contract.md) indicando `CHANGE_ID`, `ORIGIN` (`ACTIVE_INCREMENT` o `NEXT_PROMOTION`), `OPEN_QUESTIONS` asociadas y `MAX_RETRIES`.
   - Terminar el turno aguardando la notificación reactiva.
2. **Ante reinicio de servidor (`[Notice] All your background tasks have been stopped due to server restart`):**
   - Ejecutar `manage_subagents(Action="list")` antes de hacer nada; si el piloto sigue activo, volver a esperar sin duplicar. Si murió a mitad de camino, inspeccionar estado Git/lock siguiendo [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md).
3. **Evaluar la respuesta del piloto:**
   - Si `STATUS: COMPLETED`:
     - Ejecutar post-flight en solo lectura sobre el repo: `git branch --show-current` (`main`), `git status --porcelain` (vacío), `Test-Path .unchained/.apply-lock.json` (`False`) y `git log -1 --oneline` (confirmar commit de integración).
     - Si el post-flight falla, detener *fail-fast* global y reportar la anomalía.
     - Si pasa, marcar `done` en `update_steps`, acumular en memoria mínima el resumen de la spec (`MERGE_COMMIT`, `VERIFY_ROUNDS`, `TAMPER_TRIAGE`, `RESOLVED_OQS`, `SOURCE_OF_TRUTH_NOTES`, `ADVISORY_HIGHLIGHTS`) y continuar con la siguiente spec.
   - Si `STATUS: FAILED_*` o `STATUS: ABORTED_*`:
     - **Fail-fast global:** marcar la spec `failed` en `update_steps`, **no** modificar `main`, **no** ejecutar `unchained unlock` ni `git reset --hard`, dejar la spec aislada en su rama `feat/<slug>` y saltar de inmediato a Fase 2.

### Fase 2 — Reporte Final Consolidado (o de Interrupción y Reanudación)
1. Actualizar `update_steps` con el estado final de la cola.
2. Presentar en `es-AR`:
   - Tabla resumen de todas las specs procesadas (`slug`, `origen`, `estado`, `Tier`, `rondas verify`, `commit` en `main` / `rama`).
   - Lista de `Open Questions` (`OQ-*`) promovidas y resueltas automáticamente con Opción A.
   - Bloque consolidado de **`SOURCE_OF_TRUTH_NOTES`** pendientes de aprobación humana (si alguna spec las generó; recordar que `source_of_truth.md` nunca se editó automáticamente).
   - Destacados no bloqueantes del Advisory Judge.
   - Si hubo detención *fail-fast*: causa exacta, estado de la rama `feat/<slug>` / `.unchained/.apply-lock.json` y pasos concretos para destrabar y reanudar `/spec-autoroadmap`.

## 5. Guardrails No Negociables
- Prohibido ejecutar `spec-propose`, `spec-apply`, `spec-verify` o `spec-archive` directamente desde el orquestador raíz; delegar siempre a un `unchained-spec-pilot` nuevo por spec.
- Prohibido continuar con specs posteriores tras cualquier fallo irrecuperable (**fail-fast global**).
- Prohibido editar `source_of_truth.md` sin confirmación explícita del usuario (las notas se acumulan y reportan al final).
- Prohibido `git push --force` sobre `main` o cualquier mutación destructiva para ocultar conflictos de merge o alertas de `tamper-check`.
- Consultar los contratos completos y protocolos de recuperación en [references/pilot-contract.md](./references/pilot-contract.md) y [references/recovery-and-guardrails.md](./references/recovery-and-guardrails.md).
