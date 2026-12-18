# Propuesta: `ui-blueprint-compras-proveedores-remarcador`

> **Risk Tier:** `Tier 2` (evolución de UI Blueprint Técnico sobre rutas y repositorios existentes, sin cambios de esquema SQLite ni de aritmética monetaria).
> **Horizonte:** `now` (promovido desde `Active Increment` tras archivar `ui-blueprint-consola-administrador`).
> **Guías aplicadas:** [UI.md](../../../UI.md) y **Modern Web Guidance** (`responsive-table`, `dialog`, `forms`, `validate-input-after-interaction`).

## Why

Tras completar `ui-blueprint-consola-administrador`, cuatro pantallas administrativas críticas (`/admin/compras`, `/admin/proveedores`, `/admin/remarcador` y `/admin/csv`) y el comparador por Costo Aterrizado conservan marcado legado (`.card`, `.data-table`, `modal-*`, `onsubmit` inline) sin la gramática **Blueprint Técnico** (`.panel`, `.panel-head`, `.tech-table`, `badge--*`, `<dialog id="dlg-*">` con `hx-disabled-elt="this"`, `tabular-nums`, `:user-valid`/`:user-invalid`). Unificarlas completa la cobertura `ADMIN` manteniendo intactas las invariantes `INV-MONEY-01/02`, `INV-DB-01/02/03` e `INV-SEC-01`.

## What Changes

1. **Resolución de `OQ-NEXT-03`:** Todas las vistas se derivan de la gramática Blueprint Técnico existente (`static/app.css` y `templates/components/macros.html`) sin agregar vistas estáticas nuevas a `docs/design/blueprint-admin.html`.
2. **Migración de plantillas Blueprint (`templates/admin/`):**
   - `compras.html` y `static/compras.js`: estructura `.panel` / `.panel-head`, tabla `.tech-table` dentro de `.table-wrap` accesible (`tabindex="0"`, `role="region"`, `scope="col"`), cifras `.num`, badges semánticos (`badge--emerald`, `badge--amber`, `badge--coral`), y preservación de `localStorage` + aritmética entera sin `parseFloat`.
   - `proveedores.html` y `src/web/compras_routes.rs`: tabla Blueprint de proveedores + selector/consulta HTMX (`HX-Request: true`) sobre `GET /admin/productos/{id}/comparador` que devuelve fragmento parcial `.tech-table` ordenado por Costo Aterrizado (conservando JSON por defecto).
   - `remarcador.html`, `remarcador_preview.html` y `csv.html`: migración a `.panel` / `.tech-table`, reemplazo de `modal-confirmar-*` por `<dialog id="dlg-confirmar-remarcador">` y `<dialog id="dlg-confirmar-csv">` con `aria-labelledby`, `hx-disabled-elt="this"` y eliminación de `onsubmit` inline.
3. **Pruebas BDD (`tests/steps/`):** Reutilización de pasos de App Shell Blueprint y extensión mínima de `web_ui_steps.rs` / `admin_sistema_steps.rs` para `Proveedores` y diálogos `dlg-confirmar-*`.

## Non-goals

- Modificar `docs/design/blueprint-admin.html` o `source_of_truth.md`.
- Alterar cálculos de Costo Aterrizado, Ganancia Objetivo, remarcación Half-Up o importación CSV todo-o-nada.
- Implementar auditoría WCAG 2.2 AA integral (diferida a `ui-blueprint-wcag-fallbacks-y-limpieza`).

## Falsified by

- Cualquier aparición de `f32`/`f64` o `parseFloat(` en `static/compras.js` (`no-parsefloat-static-js`).
- Acceso permitido (`!= 403`) a rol `CAJA` en `/admin/compras`, `/admin/proveedores`, `/admin/remarcador`, `/admin/csv` o `/admin/productos/{id}/comparador`.
- Ausencia de `.tech-table`, `.table-wrap`, `.num` o `<dialog id="dlg-*">` con `hx-disabled-elt="this"` en acciones masivas.
- Fallo en `cargo test`, `cargo clippy --all-targets -- -D warnings` o `npx unchained check-invariants`.

## Open Questions

- *Ninguna bloqueante:* `OQ-NEXT-03` queda resuelta en esta propuesta (`1A 2A 3A 4A 5A`). La auditoría WCAG 2.2 AA queda en `OQ-NEXT-04` (`ui-blueprint-wcag-fallbacks-y-limpieza`, Owner: Tech Lead).
