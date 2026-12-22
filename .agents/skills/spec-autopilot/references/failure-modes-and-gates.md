# Modos de Fallo Conocidos y Compuertas (`spec-autopilot`)

Referencia operativa para `Unchained` (Windows PowerShell 5.1 + TypeScript + Node.js >=22 + pnpm + Vitest).

---

## 1. Protección de `testing.step_definitions_globs` y `tamper-check --require-lock --strict`
- **Causa raíz:** `.unchained/project-profile.yaml` declara `testing.step_definitions_globs` (`test/steps/**/*.ts`, `test/fixtures/**/*.ts`). Al correr `node bin/unchained.js lock --change <change-id>`, Unchained congela los hashes SHA-256 de todos los archivos que coinciden con esos globs dentro de `.unchained/.apply-lock.json`.
- **Fallo típico en `spec-verify`:** si `spec-apply` crea o edita archivos bajo `test/steps/**/*.ts` *después* de tomar el lock, `node bin/unchained.js tamper-check --require-lock --strict` rechaza la verificación con `PROTECTED_FILE_ADDED` o `PROTECTED_FILE_MODIFIED`.
- **Mitigación preventiva (en `propose`):**
  - Consultar `node bin/unchained.js steps --format json` y reutilizar pasos existentes antes de diseñar pasos nuevos.
  - Auditar `testing.step_definitions_globs` y `locked_paths_during_apply` en `.unchained/invariants.yaml` al redactar `tasks.md`.
- **Política obligatoria ante violación:** aplicar `.agents/rules/tamper-triage-protocol.md`.
  - Si afecta rutas fuera de `test/steps/**/*.ts` (`.feature`, `test/fixtures/**`, `.unchained/invariants.yaml`, `.claude/**`, `.cursor/**`, `.codex/**`, `.github/hooks/**`) o el `git diff` muestra señales de trampa (`TAMPER_CONFIRMED`): **Fail-closed**. Prohibido ejecutar `unlock` o re-`lock`; detenerse y escalar al usuario con la evidencia exacta.
  - Si afecta exclusivamente `test/steps/**/*.ts` y la auditoría del `git diff` confirma `LEGITIMATE_TEST_EXTENSION` (sin debilitamiento/mutación de *steps* existentes y con compuertas de código en verde): documentar la evidencia, re-sellar el lock (`node bin/unchained.js lock --change <change-id>`) y re-ejecutar `spec-verify` en una sesión limpia nueva.

---

## 2. Contrato de `delta.yaml` v2 y Validación Pre-Apply
- En `specs-workspace/changes/<change-id>/delta.yaml`, `targets[].operations[].content` debe contener el **texto Gherkin literal completo** en bloque multilínea (`content: |`), nunca una ruta de archivo.
- El texto embebido en `content: |` debe coincidir exactamente con `specs-workspace/changes/<change-id>/features/<archivo>.feature`.
- Antes de cerrar `spec-propose`, ejecutar `node bin/unchained.js archive <change-id> --dry-run` para detectar errores de parseo o conflictos de `git merge-tree` / *span* antes de pasar a `spec-apply`.

---

## 3. Límites de `proposal.md`
- Mantener `proposal.md` en `< 500` palabras.
- Incluir secciones obligatorias: `Why`, `What Changes`, `Non-goals`, `Falsified by`, `Open Questions` (con `owner` y `trigger`), y el encabezado explícito `Risk Tier` (verificado por `inv-proposal-01` en `.unchained/invariants.yaml`; su ausencia falla `check-invariants` y degrada *fail-closed* a Tier 3 en `spec-verify`).

---

## 4. Comandos en Windows PowerShell 5.1 y CLI `node bin/unchained.js`
- **Encadenamiento:** PowerShell 5.1 no soporta `&&` ni `||`. Usar `; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`.
- **Tests acotados de lane (Vitest):** `pnpm exec vitest run test/<archivo>.test.ts` (o `-t "<patrón>"` para filtrar escenarios/cases).
- **Compilación `dist/` (`pnpm build`):** `pnpm build` ejecuta `rmSync('dist', { recursive: true, force: true })` antes de compilar. **Nunca** correr `pnpm build` concurrentemente desde dos appliers paralelos; ejecutarlo solo en `Wave 0` secuencial, waves de 1 lane, `gate-<k>` bajo quiesce y `archiver`.
- **Diagnóstico vs compuerta autoritativa:** `node bin/unchained.js doctor --format json` da una vista agregada (incluyendo `skills-lock`, `invariants` y `tamper-check`), pero `node bin/unchained.js check-invariants` y `node bin/unchained.js tamper-check --require-lock --strict` son las compuertas autoritativas en `gate-<k>`.

---

## 5. Política de `SOURCE_OF_TRUTH.md` y Paridad `docs/spanish/`
- Conforme a `.agents/rules/source-of-truth-consult.md`, ningún subagente debe mutar `SOURCE_OF_TRUTH.md` sin confirmación explícita del usuario.
- Durante `spec-propose` / `spec-apply`, registrar cualquier actualización recomendada para `SOURCE_OF_TRUTH.md` en `design.md` y en `SOURCE_OF_TRUTH_NOTES`, de modo que el usuario pueda revisarla y aprobarla.
- Conforme a `.agents/rules/post-verify-docs-sync.md`, siempre que se actualicen documentos activos en inglés (`README.md`, `WHY_UNCHAINED.md`, `SOURCE_OF_TRUTH.md`, `docs/USER_GUIDE.md`, `evals/README.md`), mantener sincronizado su espejo en `docs/spanish/`.

---

## 6. Invariantes Arquitectónicas y Contrato de 16 Skills en `skills/`
- **`INV-ARCH-01` (`pnpm check:arch`):** `src/core/` jamás puede importar de `src/cli/` ni de `src/integrations/`, y no se permiten dependencias circulares.
- **`inv-evals-hygiene-01`:** `evals/results/` debe permanecer en `.gitignore` y `dist-evals/` fuera de `package.json#files`.
- **Contrato de `skills/` (`test/workflow-skills-contract.test.ts`):** el test `@sc-wf-14` valida exactamente **16** directorios en `skills/` (incluyendo `spec-autopilot`, `spec-autoroadmap` y `auto-prompt-engineering`). Al añadir nuevas skills de usuario/runtime en incrementos futuros de `roadmap.md`, actualizar ese test explícitamente en el mismo incremento; mantener fuera de `skills/` cualquier borrador temporal fuera de plan.

---

## 7. Ventana de `node bin/unchained.js drift` y Workarounds Silenciosos
- **Chequeo en Fase 0:** ejecutar `node bin/unchained.js drift --format json` antes de proponer cambios. Si existen hallazgos `hotfix-grace-expired`, o `hotfix-grace-active` sobre archivos que el cambio va a modificar, detenerse *fail-closed* y requerir `/spec-reconcile`.
- **Regla anti-workaround silencioso:** cuando se detecte un defecto real fuera del alcance del cambio actual, está prohibido enterrarlo detrás de un workaround silencioso. Documentarlo siempre en `LATENT_DEFECTS_FOUND` con archivo, síntoma y causa raíz.

---

## 8. Paralelismo en Copia de Trabajo Compartida (`swarm`)
- **Carreras sobre `dist/`:** `pnpm build` borra y recrea `dist/`; en waves paralelas (`n > 1`), usar `pnpm exec vitest run <archivo>`, `pnpm exec tsc --noEmit` y `pnpm exec eslint <archivos del lane>`.
- **Errores de compilación cruzados:** si el `Verify:` de un lane falla por un error de sintaxis o tipo en un archivo perteneciente a otro lane, **no** editar el archivo ajeno; postear 1 línea al `@applier-<dueño>` y esperar.
- **Higiene Git/build en copia compartida:** mantener intacto el árbol compartido evitando `git stash`, `git checkout`, `git reset`, `git restore`, `git clean`, borrar `dist/` o `node_modules/`, y `pnpm install` en paralelo porque afectan a todos los workers simultáneos.
- **Briefs por delta y remediación acotada (APE local):** despachar `gate-<k>` con delta compacto + puntero a `subagent-prompts.md §N`, y despachar remediaciones con el micro-bloque de 4–6 líneas (`Causa #seq`, `Scope/Lease`, `Criterio Verify:`, `Reportar a: @<peer>`) para prevenir rondas extra como `#51->#52->#56`.
- **Artefactos compartidos/lockfiles con dueño único:** archivos como `package.json`, `pnpm-lock.yaml`, `src/cli/main.ts`, `src/core/index.ts`, `.unchained/skills-registry.yaml` y `.agents/skills-lock.json` deben ubicarse en `Wave 0` secuencial o tener un único lane dueño.
- **Evidencia temporal ignorada por Git:** guardar logs, reportes e `impact.txt` en `.unchained/.swarm-tmp/<change-id>/` (listado en `.gitignore`).
- **`tasks.md` single-writer:** solo el coordinador de spec marca checkboxes (`- [x]`) tras recibir `LANE_APPROVED`.
- **Re-lock con appliers activos (Escape Valve / tamper triage):** nunca ejecutar `unlock` o `lock` mientras un applier esté `working`. Aplicar siempre quiesce (`swarm status` con todos en `waiting`) y, antes de re-sellar tras `featfix`, auditar bajo `tamper-triage-protocol.md` cualquier archivo en `test/steps/**/*.ts` nuevo o modificado (re-sellar los congela como baseline).
- **Nombres `kill`eados no reutilizables:** en `swarm`, un nombre terminado con `kill` no puede volver a usarse; usar sufijos de ronda (`gate-1`, `gate-2`, `featfix-1`).
- **Board tools llegan un turno tarde:** en el turno que crea el swarm, solo ejecutar `swarm add` y finalizar el turno; `post_message`, `read_board` y `swarm_wait` aparecen en el turno siguiente.
- **Por qué no usar `workspace: "share"`:** `.unchained/.apply-lock.json` es un archivo no versionado (untracked/local) que no se propaga a copias `share`/`branch`; por eso los appliers operan en `inherit` con propiedad exclusiva de archivos por lane + `Wave 0`.
