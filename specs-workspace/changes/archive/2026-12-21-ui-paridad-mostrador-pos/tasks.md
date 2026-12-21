# Plan de Tareas: `ui-paridad-mostrador-pos` (`V6-12`)

## Parallel Execution Plan

| Wave | Lane | Tasks | Exclusive files | Depends on |
| :--- | :--- | :--- | :--- | :--- |
| 0 | `0` | `T1` | `assets/stitch.input.css` | none |
| 1 | `A` | `T2` | `templates/layouts/caja.html`, `templates/partials/topbar_turno.html` | `T1` |
| 1 | `B` | `T3` | `templates/pos/panel.html` | `T1` |
| 1 | `C` | `T4` | `static/pedidos-pos.js` | `T1` |
| 2 | `D` | `T5` | `static/stitch.css` | `T2`, `T3`, `T4` |
| 3 | `E` | `T6` | `specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/**`, `stitch_professional_erp_frontend_interface/mostrador_pos_caja/actual-1920x1080.png`, `stitch_professional_erp_frontend_interface/mostrador_pos_caja/auditoria-visual-agy.md` | `T5` |
| 4 | `H` | `T7` | `specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/paridad.md` | `T6` |

Parallelism: 3 lanes — en Wave 1 se ejecutan en paralelo el shell de caja (`A`), la plantilla de Mostrador POS (`B`) y el micro-handler de chips de efectivo (`C`) con disjunción total de archivos; `static/stitch.css` queda en un único dueño (`D`, Wave 2).

## Must-Be-True

- `MBT-01` (Lane `0`/`D`): `[hidden] { display: none !important; }` y `.cash-chip` compilados en `static/stitch.css` fuera de `@layer`, sin CDNs externos.
- `MBT-02` (Lane `A`): `.shell-nav-link` en `templates/layouts/caja.html` agrupa `<svg>` + `<span class="sb-text">` juntos a la izquierda y `<kbd>` a la derecha; `.topbar-pill` aplicado en botones de topbar; `#topbar-turno-badge` legible en **Plano Nocturno**; footer de operador con botón ícono logout SVG inline; se conserva `← Volver a Consola Admin` para `ADMIN`.
- `MBT-03` (Lane `B`): `templates/pos/panel.html` sin wrapper externo con borde redundante; banner `#pos-editando-pedido-banner` conserva atributo `hidden` y botones `#pos-guardar-pedido-btn` / `#pos-liberar-pedido-btn`; buscador con ícono SVG + `<kbd>F2</kbd>`; `#pos-medios-pago-list` en lista vertical limpia (1 medio por fila); chips `Exacto`, `$ 30k`, `$ 40k`, `$ 50k`; CTAs full-width apilados (`#pos-cobrar-directo-btn`, `#pos-submit-btn`); todos los IDs/`data-*` verificados por tests existentes intactos.
- `MBT-04` (Lane `C`): `static/pedidos-pos.js` conecta `.cash-chip` (`Exacto`, `$ 30k`, `$ 40k`, `$ 50k`) actualizando `#pos-paga-con` y disparando recálculo de `#pos-vuelto-preview` sin usar `f64`.
- `MBT-05` (Lane `E`): captura en `:3112` sobre copia aislada (sin tocar `data/erp-mini.db`), `paridad-html.mjs` en `100%` (o excepciones justificadas) y `auditoria-visual-agy.md` con las 7 secciones obligatorias espejada en `evidencia/`.
- `MBT-06` (Lane `H`): confirmación visual explícita del usuario (fecha y texto literal) registrada en `specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/paridad.md` antes de `/spec-verify` y `/spec-archive`.

## Tareas

- [x] **T1 — Agregar `[hidden]` global y estilos `.cash-chip` / radios en `assets/stitch.input.css`:**
  - Lane: `0`
  - Files: `assets/stitch.input.css`
  - Depends on: none
  - Verify: `Select-String -Path assets/stitch.input.css -Pattern '\[hidden\]|cash-chip' | Select-Object -First 10`
  - Detalle: Declarar `[hidden] { display: none !important; }` fuera de `@layer` (para prevalecer sobre `.turno-banner { display: flex }` de `static/app.css`), estilos `.cash-chip` y mejoras de contraste para `.pos-medio-option` / radios en **Plano Nocturno**.

- [x] **T2 — Corregir shell compartido de caja (`layouts/caja.html` y `topbar_turno.html`):**
  - Lane: `A`
  - Files: `templates/layouts/caja.html`, `templates/partials/topbar_turno.html`
  - Depends on: `T1`
  - Verify: `Select-String -Path templates/layouts/caja.html,templates/partials/topbar_turno.html -Pattern 'topbar-pill|Volver a Consola Admin|Cerrar sesión|topbar-turno-badge' | Select-Object -First 15`
  - Detalle: Agrupar `<svg>` y `<span class="sb-text">` en un `<span class="flex items-center gap-2 min-w-0">` dentro de cada `.shell-nav-link` dejando `<kbd>` a la derecha; aplicar `.topbar-pill` a los botones utilitarios de topbar; mejorar el contraste del badge `Turno #N Abierto` en `topbar_turno.html` para **Plano Nocturno**; convertir el footer de `Cerrar sesión` en fila con operador/terminal + botón ícono SVG inline `aria-label="Cerrar sesión"`. Preservar `← Volver a Consola Admin` para `ADMIN`.

- [x] **T3 — Alinear `templates/pos/panel.html` a `mostrador_pos_caja`:**
  - Lane: `B`
  - Files: `templates/pos/panel.html`
  - Depends on: `T1`
  - Verify: `Select-String -Path templates/pos/panel.html -Pattern 'pos-editando-pedido-banner|pos-guardar-pedido-btn|pos-liberar-pedido-btn|pos-cobrar-directo-btn|pos-submit-btn|erp-busqueda-input|cash-chip' | Select-Object -First 20`
  - Detalle: Remover wrapper con borde externo redundante; alinear cabecera `Mostrador POS` con tira compacta de atajos (`F2`, `F4`, `F6`, `F9`); usar split `lg:grid-cols-12` (`lg:col-span-7` / `lg:col-span-5`); integrar ícono SVG de escáner + `<kbd>F2</kbd>` en `#erp-busqueda-input` y grilla `sm:grid-cols-2` en `#erp-busqueda-resultados` (sin productos mock hardcodeados); compactar tabla de carrito (`Producto`, `Cant.`, `Unitario`, `Subtotal`, `Quitar`); en panel derecho renderizar `#pos-medios-pago-list` como lista vertical limpia (1 medio por fila), agregar chips rápidos (`Exacto`, `$ 30k`, `$ 40k`, `$ 50k`) en `#pos-efectivo-wrap`, y apilar `#pos-cobrar-directo-btn` (`Confirmar Cobro (F4)`) y `#pos-submit-btn` (`Enviar a Cola POS (F6)`) full-width (`w-full`). Preservar todos los IDs, `data-*` y modales existentes.

- [x] **T4 — Conectar chips rápidos de efectivo en `static/pedidos-pos.js`:**
  - Lane: `C`
  - Files: `static/pedidos-pos.js`
  - Depends on: `T1`
  - Verify: `node --check static/pedidos-pos.js; Select-String -Path static/pedidos-pos.js -Pattern 'cash-chip|data-cash-exact|data-cash-amt'`
  - Detalle: Registrar listener delegado para `.cash-chip`: si `data-cash-exact="1"`, leer el texto ARS de `#pos-total-cobrar` y poblar `#pos-paga-con`; si tiene `data-cash-amt`, formatear el monto entero (`30000`, `40000`, `50000`) sin `f64` en `#pos-paga-con`, disparar evento `input` para recalcular `#pos-vuelto-preview` y devolver foco si corresponde.

- [x] **T5 — Recompilar `static/stitch.css` offline:**
  - Lane: `D`
  - Files: `static/stitch.css`
  - Depends on: `T2`, `T3`, `T4`
  - Verify: `npm run build:css; Select-String -Path static/stitch.css -Pattern 'cash-chip|display:none !important' | Select-Object -First 5`
  - Detalle: Compilar Tailwind v3 offline sin referencias a CDNs externos y confirmar que `[hidden]`, `.btn`, `.topbar-pill` y `.cash-chip` queden presentes en `static/stitch.css`.

- [x] **T6 — Levantar `:3112`, capturar, medir paridad HTML y ejecutar `comparar-agy.ps1`:**
  - Lane: `E`
  - Files: `specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/actual-1920x1080.png`, `specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/auditoria-visual-agy.md`, `specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/paridad.md`, `stitch_professional_erp_frontend_interface/mostrador_pos_caja/actual-1920x1080.png`, `stitch_professional_erp_frontend_interface/mostrador_pos_caja/auditoria-visual-agy.md`
  - Depends on: `T5`
  - Verify: `Test-Path specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/actual-1920x1080.png; Test-Path specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/auditoria-visual-agy.md; Test-Path specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/paridad.md`
  - Detalle: Ejecutar `scripts/visual/preparar-entorno.ps1 -SpecId ui-paridad-mostrador-pos -Puerto 3112` (copia aislada `data/visual/ui-paridad-mostrador-pos/erp-mini.db`), `node scripts/visual/capture-ui.mjs --base http://127.0.0.1:3112 --ruta /pos/panel --out stitch_professional_erp_frontend_interface/mostrador_pos_caja/actual-1920x1080.png`, `node scripts/visual/paridad-html.mjs --ref stitch_professional_erp_frontend_interface/mostrador_pos_caja/code.html --url http://127.0.0.1:3112/pos/panel --out target/unchained-swarm/ui-paridad-mostrador-pos/paridad.json`, y `scripts/visual/comparar-agy.ps1 -Carpeta mostrador_pos_caja`. Espejar `actual-1920x1080.png` y `auditoria-visual-agy.md` en `evidencia/` y completar la tabla `| Zona | Referencia | Actual | Acción | Estado |` en `evidencia/paridad.md`.

- [x] **T7 — Pausa obligatoria para confirmación visual humana en `:3112`:**
  - Lane: `H`
  - Files: `specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/paridad.md`
  - Depends on: `T6`
  - Verify: `Select-String -Path specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/paridad.md -Pattern 'Confirmación del usuario|Confirmacion del usuario'`
  - Detalle: Dejar el servidor vivo en `http://127.0.0.1:3112/pos/panel` (usuario `admin` / clave `Paridad-Visual-1920` sobre copia aislada) y pausar hasta recibir confirmación explícita del usuario. Registrar fecha y texto literal en `evidencia/paridad.md` antes de ejecutar `/spec-verify` y `/spec-archive`.
