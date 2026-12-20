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
- **Filtro posicional de `cargo test` vs `tests/bdd.rs`:** nunca correr `cargo test <filtro>` pelado sin target; `cucumber-rs` recibe el argumento posicional y aborta con `unexpected argument ... (exit code: 2)`. Usar siempre `cargo test --lib <filtro>` (o `-- --exact`) o `cargo test --test <integracion> <filtro>`.
- **Verificación de salida observable en Windows / Git Bash:** no conformarse con `exit 0` silencioso. En Git Bash, el shim `python3` de WindowsApps puede producir salida vacía sin ejecutar el script real. Validar `stdout`/`stderr` esperados, códigos de salida negativos reales en pruebas de error y fin de línea `LF` al generar o editar scripts `.sh`.
- **Nota sobre `unchained doctor`:**
  - `unchained doctor` no acepta `--json`.
  - Si `rust-test` demora más que el timeout interno de `doctor`, `unchained doctor` puede reportar `[FAIL] invariants` por timeout aunque las invariantes pasen. Usar `npx unchained check-invariants` como compuerta autoritativa.

---

## 5. Política de `source_of_truth.md`
- Conforme a `.agents/rules/source-of-truth-and-docs.md`, ningún subagente debe mutar `source_of_truth.md` sin confirmación explícita del usuario.
- Durante `spec-propose` / `spec-apply`, registrar cualquier actualización recomendada para `source_of_truth.md` en `design.md` y en `SOURCE_OF_TRUTH_NOTES`, de modo que el usuario pueda revisarla y aprobarla antes de `/spec-archive <change-id>`.

---

## 6. Trampas de SQLite en `migrations/**` y `src/db/**` (Unicode y O(N²))
- **`LOWER()` nativo de SQLite es ASCII-only:** Rust `.to_lowercase()` convierte Unicode completo (`Ñ` -> `ñ`, `Á` -> `á`, `É` -> `é`), mientras que SQLite `LOWER()` solo convierte `A-Z`. Comparar `WHERE LOWER(nombre) = ?1` con un valor en minúsculas desde Rust rompe el matching en nombres `es-AR` y puede disparar `UNIQUE constraint failed` (HTTP 500) en cargas reales. Exigir al menos 1 caso de prueba con caracteres no-ASCII (`Ñ`, `Á`, `É`).
- **Triggers y `DELETE`/`UPDATE` sobre columnas `UNINDEXED` en FTS5:** filtrar `WHERE producto_id = NEW.id` en una tabla virtual FTS5 donde `producto_id` es `UNINDEXED` provoca full table scans O(N²) por cada fila insertada. Usar siempre `WHERE rowid = ...` (con `rowid = producto_id`), índices funcionales sobre expresiones filtradas y caché en memoria por transacción en ingesta por lotes. Verificar con `EXPLAIN QUERY PLAN` o test de regresión multi-lote.

---

## 7. Triage Acotado de Tests *Flaky* en `check-invariants`
- Bajo carga paralela de `cargo test`, tests sensibles a timing/concurrencia (por ejemplo `db::tests::escritor_unico_serializa_concurrencia_y_reporta_timeout` con `WriterBusyTimeout`) pueden fallar de forma transitoria aunque el código esté sano.
- **Protocolo para `unchained-verifier`:**
  1. Verificar que el fallo afecte **únicamente** a 1 test de concurrencia/timing no tocado por el `git diff`.
  2. Ejecutarlo aislado: `cargo test --lib <nombre_test> -- --exact`.
  3. Re-correr `npx unchained check-invariants` **1 sola vez**.
  4. Si pasa: no emitir `REJECTED_REMEDIABLE`; registrar la inestabilidad en `ADVISORY_JUDGE` y `LATENT_DEFECTS_FOUND`. Si falla de nuevo: devolver `VERDICT: REJECTED_REMEDIABLE`.

---

## 8. Ventana de `unchained drift` (Hotfix Lane 0) y Workarounds Silenciosos
- **Chequeo en Fase 0:** ejecutar `npx unchained drift --format json` antes de proponer cambios. Si existen hallazgos `hotfix-grace-expired`, o `hotfix-grace-active` sobre archivos que el cambio va a modificar, detenerse *fail-closed* y requerir `/spec-reconcile`.
- **Regla anti-workaround silencioso:** cuando se detecte un defecto real del backend fuera del alcance del cambio actual (por ejemplo un HTTP 500 por `LOWER()` Unicode), está prohibido enterrarlo detrás de un workaround de cliente sin dejar registro. Documentarlo siempre en `LATENT_DEFECTS_FOUND` con archivo, síntoma y causa raíz.

---

## 9. Paralelismo en Copia de Trabajo Compartida (`swarm`)
- **File lock de Cargo:** cuando dos o más appliers corren `cargo test` o `cargo clippy` en paralelo, el mensaje `Blocking waiting for file lock on build directory` es comportamiento normal. Prohibido abortar el comando o crear un `CARGO_TARGET_DIR` propio por worker.
- **Errores de compilación cruzados:** si el `Verify:` de un lane falla por un error de sintaxis o tipo en un archivo perteneciente a otro lane, **no** editar el archivo ajeno; postear 1 línea al `@applier-<dueño>` y esperar.
- **Comandos Git/Cargo destructivos prohibidos:** `git stash`, `git checkout`, `git reset`, `git restore`, `git clean`, `cargo clean` y `cargo fmt` global afectan a todos los workers simultáneos. Usar únicamente `rustfmt <archivos propios>`.
- **Artefactos generados con dueño único:** archivos compilados/lock como `static/stitch.css` o `Cargo.lock` deben tener un único lane dueño (o una wave final dedicada) para evitar sobrescrituras silenciosas.
- **`tasks.md` single-writer:** solo el coordinador de spec marca checkboxes (`- [x]`) tras recibir `LANE_APPROVED`.
- **Re-lock con appliers activos (Escape Valve / tamper triage):** nunca ejecutar `unchained unlock` o `unchained lock` mientras un applier esté `working`. Aplicar siempre quiesce (`swarm status` con todos en `waiting`) y, antes de re-sellar tras `featfix`, auditar bajo `tamper-triage-protocol.md` cualquier archivo en `tests/steps/**` nuevo o modificado (re-sellar los congela como baseline).
- **Nombres `kill`eados no reutilizables:** en `swarm`, un nombre terminado con `kill` no puede volver a usarse; usar sufijos de ronda (`gate-1`, `gate-2`, `featfix-1`).
- **Board tools llegan un turno tarde:** en el turno que crea el swarm, solo ejecutar `swarm add` y finalizar el turno; `post_message`, `read_board` y `swarm_wait` aparecen en el turno siguiente.
- **Por qué no usar `workspace: "share"`:** `.unchained/.apply-lock.json` es un archivo no versionado (untracked/local) que no se propaga a copias `share`/`branch`; por eso los appliers operan en `inherit` con propiedad exclusiva de archivos por lane + `Wave 0`.
