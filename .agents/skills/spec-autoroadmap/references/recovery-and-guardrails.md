# Recuperación, Orden Topológico y Guardrails (`spec-autoroadmap`)

Referencia operativa para el orquestador raíz (`spec-autoroadmap`) en Windows PowerShell 5.1 + `erp-mini`.

---

## 1. Ordenamiento Topológico y Promoción de `specs-workspace/roadmap.md`

1. **Detección de ítems ya completados:**
   - Leer `## Completed` en `specs-workspace/roadmap.md` y los nombres de carpeta en `specs-workspace/changes/archive/` (ej. `2026-12-18-<slug>`).
   - Cualquier `<slug>` presente en alguno de los dos se considera completado y se omite de la cola.
2. **Ordenamiento de `## Active Increment` y dependencias desde documentos fuente:**
   - Parsear la cláusula `*(Depende de: ...)*` / `*(Sin dependencias ...)*` de cada ítem en `specs-workspace/roadmap.md`.
   - Si el ítem contiene `Ref.: [ROADMAP_Vx.md §n](...)`, leer también la columna `Dependencias` de la tabla índice de ese documento fuente versionado.
   - Unir ambos conjuntos de dependencias (solo cuentan las que **no** estén en `## Completed` ni en `specs-workspace/changes/archive/`).
   - Construir un orden topológico determinista (respetando el orden numérico del roadmap cuando no haya dependencias pendientes).
   - Si existe una dependencia circular o una dependencia que no está ni en `## Completed`/`archive/` ni en la cola activa: **detener *fail-closed*** antes de lanzar pilotos.
3. **Promoción automática de `## Next Increment`:**
   - Al finalizar `## Active Increment` (salvo que el usuario haya pasado `--only-active` o `--only`), encolar los ítems listados bajo `## Next Increment` en su orden de aparición.
   - Asociar a cada ítem sus filas correspondientes de `### Open Questions` (`OQ-*`) y su `SOURCE_DOC_REF` para que `s<N>-pilot` las resuelva con **Opción A** durante `spec-interview` y actualice `roadmap.md`.
   - **Prohibido** tocar `## Future Possibilities` o `## Non-Goals`.

---

## 2. Recuperación ante Reinicios de Servidor y Reanudación de Sesiones

### A. Reinicio de servidor durante una sesión activa (swarm)
Si llega `[Notice] All your background tasks have been stopped due to server restart`:
1. Ejecutar inmediatamente `swarm{action:"status"}` (en fallback secuencial: `manage_subagents(Action="list")`).
2. Si hay `monitor`, postear `@monitor resume` para reactivar su timer.
3. Si `s<N>-pilot` figura `working` o `waiting`, **no** lanzar un segundo piloto: aguardar con `swarm_wait`.
4. Si `s<N>-pilot` figura `stopped`, revivirlo con un post que lo nombre (`@s<N>-pilot retomá desde el último paso`).
5. Si ya no existe o terminó sin reporte, inspeccionar el estado del repo (tabla B abajo) antes de decidir re-lanzar o detener *fail-closed*.

### B. Matriz de diagnóstico al re-invocar `/spec-autoroadmap`

| Estado detectado en Pre-flight | Diagnóstico | Acción obligatoria |
| :--- | :--- | :--- |
| `main` limpia, sin `.apply-lock.json` | Última spec terminó e integró limpio (o no inició) | Construir cola con specs restantes en `roadmap.md` y continuar |
| `main` limpia, pero existe carpeta activa `specs-workspace/changes/<slug>` | Propuesta o archivo interrumpido en `main` | Detener *fail-closed* e informar para revisar/limpiar `changes/<slug>` |
| Rama actual `feat/<slug>` con `.apply-lock.json` activo y workers del swarm vivos | Swarm aún activo o recién interrumpido | **No relanzar**; ejecutar `swarm{action:"status"}` y reanudar el piloto/helpers existentes |
| Rama actual `feat/<slug>` con `.apply-lock.json` activo (sin workers vivos) | Sesión previa interrumpida o frenada durante `apply`/`verify` | Detener *fail-closed*; indicar al usuario si corresponde correr `/spec-verify <slug>` o `/spec-autopilot <slug>` y luego mergear antes de reanudar `/spec-autoroadmap` |
| Rama actual `feat/<slug>` limpia sin `.apply-lock.json` | Spec probablemente verificada pero pendiente de `/spec-archive <slug>` o merge | Detener *fail-closed* e indicar ejecutar `/spec-archive <slug>` o revisar `feat/<slug>` |
| `main` con cambios sin commitear o rama distinta de `main` | Trabajo manual en curso en el workspace | Detener *fail-closed* para no pisar trabajo del usuario |

---

## 3. Matriz de Decisión: Auto-Resuelto vs. Fail-Fast Global

La fuente única de la matriz de decisión (incluyendo Escape Valve en wave paralela, `LANE_REJECTED`, leases de archivo compartido, tamper triage puro/mixto y fallback secuencial) vive en:

- [swarm-protocol.md §6 — Matriz de Decisión: Auto-Resuelto vs. Fail-Fast](../../spec-autopilot/references/swarm-protocol.md#6-matriz-de-decisión-auto-resuelto-vs-fail-fast)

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
