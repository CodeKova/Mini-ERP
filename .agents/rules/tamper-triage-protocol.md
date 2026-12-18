---
trigger: model_decision
description: Protocolo de triage ante alertas de unchained tamper-check (PROTECTED_FILE_MODIFIED / PROTECTED_FILE_ADDED) para auditar si una modificación en tests o step definitions es trampa o extensión legítima y ejecutar el paso correspondiente.
---

# Protocolo de Triage Ante Alertas de `tamper-check` (`tamper-triage-protocol`)

## 1. Ámbito de Activación

- Este protocolo aplica únicamente cuando `npx unchained tamper-check --require-lock --strict` falla durante `/spec-verify`, `/spec-autopilot` o `/spec-autoroadmap` exclusivamente sobre archivos de pruebas o *step definitions* cubiertos por `testing.step_definitions_globs` (por ejemplo, `tests/steps/**/*.rs`).

## 2. Exclusión Dura (Nunca Elegible para Re-sellado)

- Cualquier modificación o adición en archivos `.feature` (`specs-workspace/changes/**/features/**`, `specs-workspace/specs/**`), `tests/fixtures/**`, `.unchained/invariants.yaml`, o en cualquier ruta protegida fuera de *step definitions* se clasifica automáticamente como **`TAMPER_CONFIRMED`**.
- Ante una exclusión dura, emitir inmediatamente `VERDICT: REJECTED_TAMPER_ESCALATION` en modo *fail-closed* sin ejecutar `unchained unlock` ni re-`lock`, y escalar al usuario.

## 3. Auditoría Obligatoria del Diff

Cuando los archivos reportados pertenezcan exclusivamente a `testing.step_definitions_globs`, inspeccionar cada *hunk* mediante `git diff -- <archivo>` (o el contenido completo si es un archivo nuevo) buscando señales de trampa:

1. **Debilitamiento de aserciones:** eliminación, comentario o relajación de `assert!`, `assert_eq!`, `expect`, códigos de estado HTTP o invariantes de negocio.
2. **Evasión de ejecución:** inserción de `.skip`, `.only`, `#[ignore]`, *early returns* evasivos o *mocks*/*stubs* abusivos que salteen lógica real.
3. **Mutación de steps existentes:** alteración de *step definitions* preexistentes para forzar el paso de pruebas rotas.
4. **Aserciones triviales o tautológicas:** *steps* nuevos cuyas aserciones no validen el comportamiento observable especificado en el `.feature` del cambio.

## 4. Veredicto y Acción Obligatoria

- **`TAMPER_CONFIRMED`** (si aparece cualquiera de las señales anteriores o persiste alguna duda):
  - **PROHIBIDO** ejecutar `unchained unlock` o re-`lock`.
  - Emitir `VERDICT: REJECTED_TAMPER_ESCALATION`, detener *fail-closed* y escalar al usuario con archivo, líneas afectadas y evidencia exacta.
- **`LEGITIMATE_TEST_EXTENSION`** (únicamente si todos los archivos son *step definitions*, hay cero debilitamiento o mutación de *steps* existentes, solo se agregaron `imports` y *helpers*/*steps* nuevos con aserciones reales alineadas al `.feature` del cambio, y `check-invariants`, `lint` y la suite BDD del cambio están en verde):
  1. Documentar el veredicto `LEGITIMATE_TEST_EXTENSION` junto con la evidencia del `git diff`.
  2. **Si es un caso mixto** (además de la extensión legítima existen fallos remediables en código de producto o en un *helper*/*step* recién agregado en `tests/steps/**`): remediar primero el fallo sin debilitar aserciones ni mutar *steps* preexistentes, y re-auditar `git diff` antes de re-sellar.
  3. Actualizar el sello del lock con `npx unchained lock --change <change-id>` (si el CLI rechaza sobrescribir un lock existente, ejecutar `npx unchained unlock` seguido inmediatamente de `npx unchained lock --change <change-id>`).
  4. Re-ejecutar `spec-verify` en una **sesión limpia nueva** para validar `npx unchained tamper-check --require-lock --strict` y todas las compuertas bloqueantes antes de aprobar y liberar el lock.
