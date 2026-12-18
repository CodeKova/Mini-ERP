# Modos de Fallo Conocidos y Compuertas (`spec-autopilot`)

Referencia operativa derivada de la ejecución real de Unchained en `erp-mini` (Windows PowerShell 5.1 + Rust + SQLite + Cucumber BDD).

---

## 1. Protección de `testing.step_definitions_globs` y `tamper-check --require-lock --strict`
- **Causa raíz:** `.unchained/project-profile.yaml` declara `testing.step_definitions_globs` (ej. `tests/steps/**/*.rs`). Al correr `npx unchained lock --change <change-id>`, Unchained congela los hashes SHA-256 de todos los archivos que coinciden con ese glob dentro de `.unchained/.apply-lock.json`.
- **Fallo típico en `spec-verify`:** Si `spec-apply` crea o edita archivos bajo `tests/steps/**` *después* de tomar el lock, `npx unchained tamper-check --require-lock --strict` rechaza la verificación con `PROTECTED_FILE_ADDED` o `PROTECTED_FILE_MODIFIED`.
- **Mitigación preventiva (en `propose`):**
  - Consultar `npx unchained steps --format json` y reutilizar pasos existentes antes de diseñar pasos nuevos.
  - Auditar `testing.step_definitions_globs` y `locked_paths_during_apply` en `.unchained/invariants.yaml` al redactar `tasks.md`.
- **Política obligatoria ante violación:** aplicar `.agents/rules/tamper-triage-protocol.md`.
  - Si afecta rutas fuera de `testing.step_definitions_globs` (`.feature`, `tests/fixtures/**`, `.unchained/invariants.yaml`) o el `git diff` muestra señales de trampa (`TAMPER_CONFIRMED`): **Fail-closed**. Prohibido ejecutar `unchained unlock` o re-`lock`; detenerse y escalar al usuario con la evidencia exacta.
  - Si afecta exclusivamente `testing.step_definitions_globs` y la auditoría del `git diff` confirma `LEGITIMATE_TEST_EXTENSION` (sin debilitamiento/mutación de *steps* existentes y con compuertas de código/BDD en verde): documentar la evidencia, re-sellar el lock (`npx unchained lock --change <change-id>`) y re-ejecutar `spec-verify` en una sesión limpia nueva.

---

## 2. Contrato de `delta.yaml` v2 y Validación Pre-Apply
- En `specs-workspace/changes/<change-id>/delta.yaml`, `targets[].operations[].content` debe contener el **texto Gherkin literal completo** en bloque multilínea (`content: |`), nunca una ruta de archivo.
- El texto embebido en `content: |` debe coincidir exactamente con `specs-workspace/changes/<change-id>/features/<archivo>.feature`.
- Antes de cerrar `spec-propose`, ejecutar `npx unchained archive <change-id> --dry-run` para detectar `[parse-error]` o conflictos de `git merge-tree` / *span* antes de pasar a `spec-apply`.

---

## 3. Límites de `proposal.md`
- Mantener `proposal.md` en `< 500` palabras.
- Incluir secciones obligatorias: `Why`, `What Changes`, `Non-goals`, `Falsified by`, `Open Questions` (con `owner` y `trigger`), y el encabezado explícito `Risk Tier` (su ausencia degrada *fail-closed* a Tier 3 en `spec-verify`).

---

## 4. Comandos en Windows PowerShell 5.1 y CLI `npx unchained`
- **Encadenamiento:** PowerShell 5.1 no soporta `&&` ni `||`. Usar `; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }`.
- **BDD de un cambio activo (Rust / `cucumber-rs`):**
  ```powershell
  $env:BDD_FEATURES_PATH = 'specs-workspace/changes/<change-id>/features'
  cargo test --test bdd
  ```
  (Recordar limpiar o restaurar `$env:BDD_FEATURES_PATH` si se corre la suite viva completa.)
- **Nota sobre `unchained doctor`:**
  - `unchained doctor` no acepta `--json`.
  - Si `rust-test` demora más que el timeout interno de `doctor`, `unchained doctor` puede reportar `[FAIL] invariants` por timeout aunque las invariantes pasen. Usar `npx unchained check-invariants` como compuerta autoritativa.

---

## 5. Política de `source_of_truth.md`
- Conforme a `.agents/rules/source-of-truth-and-docs.md`, ningún subagente debe mutar `source_of_truth.md` sin confirmación explícita del usuario.
- Durante `spec-propose` / `spec-apply`, registrar cualquier actualización recomendada para `source_of_truth.md` en `design.md` y en `SOURCE_OF_TRUTH_NOTES`, de modo que el usuario pueda revisarla y aprobarla antes de `/spec-archive <change-id>`.
