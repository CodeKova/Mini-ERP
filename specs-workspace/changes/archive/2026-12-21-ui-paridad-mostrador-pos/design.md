# Diseño Técnico: `ui-paridad-mostrador-pos` (`V6-12`)

## 1. Decisiones de Entrevista Autónoma (`spec-interview`, modo `s12-pilot`)

| # | Decisión | Opción elegida | Justificación |
| :--- | :--- | :--- | :--- |
| 1 | Grilla rápida 2×2 de productos sugeridos | **A** — Sin mock hardcodeado; `#erp-busqueda-resultados` renderiza en `grid-cols-1 sm:grid-cols-2 gap-2` solo resultados reales de FTS5 | `ROADMAP_V6_PARIDAD_VISUAL.md §1.4` prohíbe datos falsos sin respaldo real. Se documenta la excepción en `evidencia/paridad.md`. |
| 2 | Selector `Cliente / Comprobante` y medios de pago | **A** — Mantener `#pos-cliente-wrap` para CC y renderizar todos los medios activos reales como lista vertical (radio + recargo a la derecha) | Preserva compatibilidad con `static/pedidos-pos.js` y `medios-pago-costos-configurables.feature`. |
| 3 | Ocultamiento de `#pos-editando-pedido-banner` | **A** — Agregar `[hidden] { display: none !important; }` fuera de `@layer` en `assets/stitch.input.css` | Corrige la causa raíz (`.turno-banner { display: flex }` en `static/app.css:1059` anula `hidden`) sin borrar los nodos exigidos por `tests/steps/pedidos_steps.rs:976`. |
| 4 | Chips rápidos de efectivo (`Exacto`, `$ 30k`, `$ 40k`, `$ 50k`) | **A** — Botones `.cash-chip` conectados en `static/pedidos-pos.js` operando sobre texto/centavos enteros sin `f64` | Cumple `INV-MONEY-01`/`INV-MONEY-02` y paridad visual 1:1 con Stitch. |
| 5 | Shell `layouts/caja.html` y captura `ADMIN` | **A** — Envolver ícono SVG + `<span class="sb-text">` en un flex interno en `.shell-nav-link`, aplicar `.topbar-pill`, mejorar contraste en `topbar_turno.html` y mantener `← Volver a Consola Admin` | Corrige `justify-content: space-between` en `static/app.css:439` y cumple `OQ-V6-01`. |

## 2. Causas Raíz Confirmadas

- **`static/app.css:439`**: `.shell-nav-link` aplica `justify-content: space-between` con 3 hijos directos (`<svg>`, `<span>`, `<kbd>`), separando el texto del ícono.
- **`static/app.css:1059`**: `.turno-banner { display: flex; }` pisa el atributo nativo `hidden` en `#pos-editando-pedido-banner` porque ni `app.css` ni `stitch.input.css` declaran `[hidden] { display: none !important; }`.
- **`templates/partials/topbar_turno.html:1`**: usa `text-success` (`#15803D`) sobre `bg-success-container/20` oscuro, produciendo contraste insuficiente en **Plano Nocturno**.

## 3. Selectores y Contratos Preservados (Anti-Regresión)

Los siguientes IDs y atributos verificados por `tests/steps/{pedidos_steps,pos_mostrador_steps,web_ui_steps}.rs` permanecen intactos:
- `#pos-editando-pedido-banner` (con atributo `hidden` inicial), `#pos-guardar-pedido-btn`, `#pos-liberar-pedido-btn`.
- `#pos-cobrar-directo-btn` (`data-shortcut-f4`, `disabled` sin turno), `#pos-submit-btn` (`data-shortcut-f6`).
- `#erp-busqueda-input` (`data-shortcut-f2`), `#erp-busqueda-resultados`, `data-hid-max-interval-ms`, `data-turno-estado`.
- `#pos-medios-pago-list`, `#pos-cliente-wrap`, `#pos-cliente-id`, `#pos-efectivo-wrap`, `#pos-paga-con`, `#pos-vuelto-preview`, `#pos-clear-cart-btn` (`data-shortcut-f9`), `#pos-post-cobro-card`, `modal-pos-turno`, `modal-pos-movimiento`, `modal-pos-nuevo-cliente`.
- Navegación Alt+1..5 (`a[href="/caja/panel"]`, `/pos/panel`, `/caja/clientes`, `/caja/cuentas-corrientes`, `/caja/devoluciones`) y `← Volver a Consola Admin` para rol `ADMIN`.

## 4. Mapeo Stitch vs. Mini-ERP (`mostrador_pos_caja`)

| Zona | Referencia Stitch | Implementación Mini-ERP |
| :--- | :--- | :--- |
| Sidebar | `Mini-ERP`, ícono + label juntos a la izquierda, `<kbd>` a la derecha, footer con operador + botón ícono logout | `templates/layouts/caja.html` (+ enlace RBAC `← Volver a Consola Admin` aceptado para `ADMIN`) |
| Topbar | Badges `Turno #N abierto` alto contraste, pill `Plano Nocturno`, acciones utilitarias | `templates/layouts/caja.html` + `templates/partials/topbar_turno.html` con `.topbar-pill` |
| Panel izquierdo (7 cols) | `Buscador FTS5 y lector HID` con ícono + `<kbd>F2</kbd>`, resultados en grilla 2×2, `Carrito en vivo` compacto | `templates/pos/panel.html` sin borde wrapper externo redundante |
| Panel derecho (5 cols) | `Cobro directo y resumen`, ledger de totales, medios en lista vertical, chips `Exacto`/`$ 30k`/`$ 40k`/`$ 50k`, 2 CTAs full-width | `templates/pos/panel.html` + `static/pedidos-pos.js` |

## 5. Rondas de Verificación Visual

- Entorno aislado en `http://127.0.0.1:3112/pos/panel` vía `scripts/visual/preparar-entorno.ps1 -SpecId ui-paridad-mostrador-pos -Puerto 3112` (sin tocar `data/erp-mini.db`).
- Auditoría forense 1:1 ejecutando `scripts/visual/comparar-agy.ps1 -Carpeta mostrador_pos_caja` (7 secciones obligatorias en `auditoria-visual-agy.md`, espejada en `evidencia/auditoria-visual-agy.md`).
- Paridad HTML medida con `scripts/visual/paridad-html.mjs` (100% o excepciones justificadas en `evidencia/paridad.md`).
- Pausa *fail-closed* para confirmación visual humana antes de `/spec-verify` y `/spec-archive`.
