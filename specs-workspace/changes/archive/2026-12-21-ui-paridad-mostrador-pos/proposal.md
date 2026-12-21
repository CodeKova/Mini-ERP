# Propuesta: Paridad visual y HTML 1:1 en Mostrador POS (`ui-paridad-mostrador-pos`)

- **Índice:** `V6-12` · **Horizonte:** `now` · **Risk Tier:** `Tier 2` (evolución de UI, CSS local y layout sin cambios de esquema DB, APIs monetarias ni RBAC)
- **Carpeta Stitch:** `mostrador_pos_caja` · **Ruta:** `/pos/panel` · **Puerto de verificación:** `3112`
- **Referencias:** `ROADMAP_V6_PARIDAD_VISUAL.md §2.12`, `docs/design/stitch-referencias/HALLAZGOS_BASELINE.md#v6-12-mostrador_pos_caja--pospanel`, `docs/design/stitch-referencias/PROMPT_AGY_COMPARACION.md`

## Why

El baseline de `/pos/panel` (`mostrador_pos_caja`) obtuvo veredicto **Parcial** (`11/39`, `28.2%` crudo) con defectos de severidad Alta en operación de caja: el banner `#pos-editando-pedido-banner` aparece visible aun sin estar editando un pedido (`.turno-banner { display: flex }` en `static/app.css` anula el atributo HTML `hidden`), el badge `Turno #1 Abierto` tiene bajo contraste en **Plano Nocturno**, los textos del sidebar de `layouts/caja.html` están alineados a la derecha lejos de sus íconos SVG, `Cerrar sesión` se ve como texto plano sin botón ícono, faltan pills en topbar y chips rápidos de efectivo (`Exacto`, `$ 30k`, `$ 40k`, `$ 50k`), y los CTAs del panel derecho no están apilados full-width como en la referencia de Stitch.

## What Changes

1. **Estilos globales offline (`assets/stitch.input.css` → `static/stitch.css`):** agregar `[hidden] { display: none !important; }` fuera de `@layer` para que elementos con `hidden` (incluido `#pos-editando-pedido-banner`) se oculten efectivamente sobre `.turno-banner`, más estilos `.cash-chip` y radios oscuros de alto contraste.
2. **Shell compartido de caja (`templates/layouts/caja.html` y `templates/partials/topbar_turno.html`):** agrupar ícono SVG + texto juntos a la izquierda en `.shell-nav-link` dejando `<kbd>` a la derecha, aplicar `.topbar-pill` a controles de topbar, mejorar contraste de `#topbar-turno-badge` en **Plano Nocturno**, y transformar el cierre de sesión en footer de operador + botón ícono SVG inline (preservando `← Volver a Consola Admin` para `ADMIN`).
3. **Mostrador POS (`templates/pos/panel.html` y `static/pedidos-pos.js`):** remover el borde wrapper externo redundante, alinear split 7/5 columnas, integrar ícono escáner SVG + `<kbd>F2</kbd>` en el buscador, ordenar `#pos-medios-pago-list` como lista vertical limpia (1 medio por fila), agregar chips rápidos de efectivo (`Exacto`, `$ 30k`, `$ 40k`, `$ 50k`) conectados en `pedidos-pos.js` sin `f64`, y apilar CTAs full-width (`Confirmar Cobro (F4)`, `Enviar a Cola POS (F6)`), preservando todos los IDs y `data-*` existentes.
4. **Evidencia y compuertas visuales (`:3112`):** recompilar CSS (`npm run build:css`), levantar copia aislada vía `preparar-entorno.ps1 -SpecId ui-paridad-mostrador-pos -Puerto 3112`, capturar con `capture-ui.mjs`, medir con `paridad-html.mjs`, auditar con `comparar-agy.ps1 -Carpeta mostrador_pos_caja`, espejar evidencia en `specs-workspace/changes/ui-paridad-mostrador-pos/evidencia/` y pausar para confirmación visual humana.

## Non-goals

- Modificar esquema SQLite, migraciones, endpoints REST/HTMX, reglas RBAC o `source_of_truth.md`.
- Hardcodear productos mock de Stitch en `#erp-busqueda-resultados` o alterar `data/erp-mini.db`.
- Incorporar CDNs externos o tipografías remotas.

## Falsified by

- `#pos-editando-pedido-banner` visible al cargar `/pos/panel` sin pedido tomado.
- Pérdida de selectores verificados por tests existentes (`#pos-editando-pedido-banner`, `#pos-guardar-pedido-btn`, `#pos-liberar-pedido-btn`, `#pos-cobrar-directo-btn`, `#pos-submit-btn`, `#erp-busqueda-input`).
- Fallo de `npm run build:css`, presencia de CDNs externos, o falta de confirmación visual humana registrada en `evidencia/paridad.md`.

## Open Questions

| ID | Pregunta | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-S12-01` | Resuelta en entrevista autónoma (`Opción A`): sin productos mock hardcodeados en `#erp-busqueda-resultados`. | Product Owner | Revisión visual humana en `:3112`. |
| `OQ-S12-02` | Resuelta en entrevista autónoma (`Opción A`): lista vertical de todos los medios activos reales y `#pos-cliente-wrap` compatible con CC. | Product Owner | Revisión visual humana en `:3112`. |
| `OQ-S12-03` | Resuelta en entrevista autónoma (`Opción A`): `[hidden] { display: none !important; }` global en `stitch.input.css` + chips rápidos en `pedidos-pos.js` sin `f64`. | Tech Lead | Ejecución de `/spec-verify`. |
