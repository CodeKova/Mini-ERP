# Recuperación, Orden Topológico y Guardrails (`spec-autoroadmap`)

Referencia operativa para el orquestador raíz (`spec-autoroadmap`) en Windows PowerShell 5.1 + `erp-mini`.

---

## 1. Ordenamiento Topológico y Promoción de `specs-workspace/roadmap.md`

1. **Detección de ítems ya completados:**
   - Leer `## Completed` en `specs-workspace/roadmap.md` y los nombres de carpeta en `specs-workspace/changes/archive/` (ej. `2026-12-18-<slug>`).
   - Cualquier `<slug>` presente en alguno de los dos se considera completado y se omite de la cola.
2. **Ordenamiento de `## Active Increment`:**
   - Parsear la cláusula `*(Depende de: ...)*` o `*(Sin dependencias ...)*` de cada ítem.
   - Construir un orden topológico determinista (respetando el orden numérico del roadmap cuando no haya dependencias pendientes).
   - Si existe una dependencia circular o una dependencia que no está ni en `## Completed`/`archive/` ni en la cola activa: **detener *fail-closed*** antes de lanzar pilotos.
3. **Promoción automática de `## Next Increment`:**
   - Al finalizar `## Active Increment` (salvo que el usuario haya pasado `--only-active` o `--only`), encolar los ítems listados bajo `## Next Increment` en su orden de aparición.
   - Asociar a cada ítem sus filas correspondientes de `### Open Questions` (`OQ-*`) para que el `unchained-spec-pilot` las resuelva con **Opción A** durante `spec-interview` y actualice `roadmap.md`.
   - **Prohibido** tocar `## Future Possibilities` o `## Non-Goals`.

---

## 2. Recuperación ante Reinicios de Servidor y Reanudación de Sesiones

### A. Reinicio de servidor durante una sesión activa
Si llega `[Notice] All your background tasks have been stopped due to server restart`:
1. Ejecutar inmediatamente `manage_subagents(Action="list")`.
2. Si el `unchained-spec-pilot` actual figura activo o reanudándose, **no** lanzar un segundo piloto: responder brevemente que se aguarda su notificación y terminar el turno.
3. Si el piloto ya no existe o terminó sin reporte, inspeccionar el estado del repo (tabla B abajo) antes de decidir re-lanzar o detener *fail-closed*.

### B. Matriz de diagnóstico al re-invocar `/spec-autoroadmap`

| Estado detectado en Pre-flight | Diagnóstico | Acción obligatoria |
| :--- | :--- | :--- |
| `main` limpia, sin `.apply-lock.json` | Última spec terminó e integró limpio (o no inició) | Construir cola con specs restantes en `roadmap.md` y continuar |
| `main` limpia, pero existe carpeta activa `specs-workspace/changes/<slug>` | Propuesta o archivo interrumpido en `main` | Detener *fail-closed* e informar para revisar/limpiar `changes/<slug>` |
| Rama actual `feat/<slug>` con `.apply-lock.json` activo | Sesión previa interrumpida o frenada durante `apply`/`verify` | Detener *fail-closed*; indicar al usuario si corresponde correr `/spec-verify <slug>` o `/spec-autopilot <slug>` y luego mergear antes de reanudar `/spec-autoroadmap` |
| Rama actual `feat/<slug>` limpia sin `.apply-lock.json` | Spec probablemente verificada pero pendiente de `/spec-archive <slug>` o merge | Detener *fail-closed* e indicar ejecutar `/spec-archive <slug>` o revisar `feat/<slug>` |
| `main` con cambios sin commitear o rama distinta de `main` | Trabajo manual en curso en el workspace | Detener *fail-closed* para no pisar trabajo del usuario |

---

## 3. Matriz de Decisión: Auto-resuelto vs. Fail-Fast Global

| Evento dentro del Piloto | Política | Acción |
| :--- | :--- | :--- |
| `Open Questions` (`OQ-*`) en `Next Increment` | **Auto-resuelto** | `unchained-proposer` elige Opción A en `spec-interview` y actualiza `### Open Questions` en `roadmap.md`. |
| `LEGITIMATE_TEST_EXTENSION` puro (`tests/steps/**`) | **Auto-resuelto** | Triage por `git diff` -> re-sellar lock -> nuevo `unchained-verifier`. |
| `LEGITIMATE_TEST_EXTENSION` mixto (steps nuevos + fallo código/helper nuevo) | **Auto-resuelto** | Remediar código o helper nuevo sin debilitar aserciones -> re-auditar `git diff` -> re-sellar lock -> nuevo `unchained-verifier`. |
| `SOURCE_OF_TRUTH_NOTES` no vacío | **Auto-resuelto (acotado)** | NO editar `source_of_truth.md`; archivar y mergear la spec igualmente, acumulando notas para revisión humana al final. |
| `TAMPER_CONFIRMED` (cualquier archivo fuera de `step_definitions_globs` o trampa en diff) | **Fail-fast global** | Prohibido `unlock`/re-`lock`; dejar en `feat/<slug>`, detener roadmap y escalar. |
| `ESCAPE_VALVE` por precondición Gherkin (`Background`/`Given`) | **Auto-resuelto (máx. 1 por spec)** | `unlock` -> corregir solo `Background`/`Given` en `.feature` y espejar en `delta.yaml` (prohibido debilitar `When`/`Then` o borrar escenarios) -> `lint` -> re-`lock` -> nuevo `unchained-applier`. Registrar en `ESCAPE_VALVE_NOTES`. |
| `ESCAPE_VALVE` arquitectónico/de negocio o reincidente en `spec-apply` | **Fail-fast global** | Dejar lock activo en `feat/<slug>`, detener roadmap y escalar. |
| `MAX_RETRIES` agotado en `verify <-> apply` | **Fail-fast global** | Dejar lock activo en `feat/<slug>`, detener roadmap y reportar hallazgos. |
| Conflicto `git merge-tree` / *span* en `archive --dry-run` | **Fail-fast global** | Abortar sin mutar `specs/`, dejar en `feat/<slug>`, detener roadmap. |
| Conflicto en `git merge` hacia `main` o fallo en `git push origin main` | **Fail-fast global** | Si hubo conflicto de merge: `git merge --abort` y volver a `feat/<slug>`; detener roadmap. |
| `ABORTED_LANE_0` o `ABORTED_TIER_1` | **Fail-fast global** | Detener roadmap para evitar romper dependencias declaradas y reportar ruta recomendada. |

---

## 4. Comandos Canónicos en Windows PowerShell 5.1

### Pre-flight y Post-flight del Orquestador Raíz (solo lectura)
```powershell
git branch --show-current; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
git status --porcelain; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
Test-Path .unchained/.apply-lock.json
npx unchained status --format json; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
```

### Notas operativas de `erp-mini`
- PowerShell 5.1 **no** soporta `&&` ni `||`; usar siempre `;` y validar `$LASTEXITCODE`.
- Para verificar invariantes, usar `npx unchained check-invariants` como compuerta autoritativa (`unchained doctor` puede dar timeout interno durante `rust-test`).
- En `spec-archive` dentro de `erp-mini`, **no** existe `pnpm build`; las compuertas reales de cierre son `npx unchained lint specs-workspace/specs --corpus`, `npx unchained check-invariants` y `npx unchained sync --update-lock`.
