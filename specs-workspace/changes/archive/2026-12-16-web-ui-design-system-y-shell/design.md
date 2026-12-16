# Diseño Técnico: Design System y App Shell Web UI (`web-ui-design-system-y-shell`)

## Contexto y objetivos

La Web UI de `erp-mini` debe ofrecer una interfaz operativa confiable, sobria, accesible (WCAG 2.2 AA) y 100 % offline-first sobre el stack oficial `Axum + MiniJinja + HTMX + Isla JS Vanilla + CSS`.

## Tokens de diseño y fundaciones

### Paleta semántica (`/professional` — Electronics shop)
- `--color-primary`: `#FECE14` (acciones primarias, foco destacado de marca sobre fondo oscuro `#000000` o texto `#111827`).
- `--color-primary-hover`: `#E5B80B`.
- `--color-secondary`: `#000000` (encabezados de shell, acciones secundarias, foco visible).
- `--color-success`: `#16A34A` (texto blanco `#FFFFFF` en badge sólido o texto `#15803D` sobre tintado `#DCFCE7` para garantizar `>= 4.5:1`).
- `--color-warning`: `#D97706` (en badges y alertas se prohíbe texto blanco `#FFFFFF` sobre `#D97706` porque da ~3.19:1; usar texto `#111827` sobre `#FEF3C7` con borde `#D97706`, superando `10:1`).
- `--color-danger`: `#DC2626` (texto `#FFFFFF` sobre `#DC2626` alcanza `4.83:1`; sobre tintado usar `#991B1B` sobre `#FEE2E2`).
- `--color-surface`: `#FFFFFF`, `--color-surface-subtle`: `#F9FAFB`, `--color-border`: `#E5E7EB`.
- `--color-text`: `#111827`, `--color-text-muted`: `#4B5563` (`7.56:1` sobre `#FFFFFF`).

### Tipografía offline-first y escala de espaciado
- Fuentes locales `.woff2` (subset latin) en `static/fonts/`:
  - `poppins-400.woff2`, `poppins-600.woff2`, `poppins-700.woff2` (`--font-sans: "Poppins", system-ui, -apple-system, "Segoe UI", Roboto, sans-serif`).
  - `ibm-plex-mono-400.woff2`, `ibm-plex-mono-600.woff2` (`--font-mono: "IBM Plex Mono", ui-monospace, SFMono-Regular, Consolas, monospace`).
- Declaradas con `@font-face` y `font-display: swap` al inicio de `static/app.css`.
- Escala de espaciado obligatoria: `4px` (`--space-1`), `8px` (`--space-2`), `12px` (`--space-3`), `16px` (`--space-4`), `24px` (`--space-5`), `32px` (`--space-6`).
- Números tabulares: `.num` y `.mono` aplican `font-family: var(--font-mono); font-variant-numeric: tabular-nums;`.
- Movimiento reducido: `@media (prefers-reduced-motion: reduce)` anula transiciones y `@view-transition`.

## Arquitectura MiniJinja, Axum y HTMX

1. **Activos estáticos embebidos (`src/web/routes.rs`):**
   - Mantener `include_str!` para CSS/JS y agregar rutas `/static/fonts/<archivo>.woff2` servidas con `include_bytes!`, `Content-Type: font/woff2` y `Cache-Control: public, max-age=31536000, immutable`.
2. **Estructura de templates (`templates/`):**
   - `templates/base.html`: documento HTML5 `lang="es-AR"`, `skip-link`, bloque de layout (`app-shell` cuando hay sesión activa o centrado limpio en `login.html`), `@view-transition` en `<main id="main-content">`.
   - `templates/partials/shell.html`: barra superior/lateral responsiva del App Shell con marca `ERP Mini`, identidad (`username` + badge de `rol`), navegación filtrada por rol y formulario `POST /logout`:
     - `vendedor`: `/pos/panel` (Mostrador POS).
     - `cajero`: `/caja/panel` (Caja), `/pos/panel` (Mostrador POS), `/caja/clientes` (Clientes), `/caja/cuentas-corrientes` (Cuentas Corrientes), `/caja/devoluciones` (Devoluciones).
     - `encargado`: enlaces de `cajero` + `/admin/compras` (Compras), `/admin/proveedores` (Proveedores), `/admin/codigos` (Códigos).
     - `admin`: `/admin/panel` (Dashboard), `/admin/alertas` (Alertas), `/admin/backups` (Backups 3-2-1), `/admin/remarcador` (Remarcador), `/admin/csv` (CSV), `/admin/compras` (Compras), `/admin/proveedores` (Proveedores), `/admin/categorias` (Categorías), `/admin/codigos` (Códigos), `/caja/panel` (Caja), `/pos/panel` (POS).
   - `templates/components/macros.html`: macros reutilizables (`btn`, `badge`, `alert`, `kpi_card`, `field_input`, `modal_dialog`).
   - Registro explícito en `TemplateEngine::new()` (`src/web/templates.rs`), pasando `active_nav` a los renders del shell para marcar `aria-current="page"`.
3. **Contrato HTMX en `POST /login` y `POST /logout`:**
   - `POST /login` mantiene su respuesta `200 OK` JSON (`{"username", "rol"}`) para compatibilidad con tests/API existentes.
   - Si el request incluye header `HX-Request: true`, `POST /login` agrega el header `HX-Redirect` según rol (`admin` -> `/admin/panel`, `cajero`/`encargado` -> `/caja/panel`, `vendedor` -> `/pos/panel`); en error `401` devuelve un fragmento HTML `.alert.alert-danger` cuando `HX-Request: true` (o texto plano si no) con `hx-target="#login-status"`.
   - `POST /logout` emite `HX-Redirect: /login` si `HX-Request: true`, o `303 See Other` a `/login` en envíos HTML estándar (manteniendo `200 OK` para llamadas API sin `Accept: text/html` si algún test lo espera; verificar tests existentes en `src/web/routes.rs`).

## Reglas de componentes

| Componente | Variantes | Estados obligatorios | Reglas clave |
|---|---|---|---|
| **Botón (`.btn`)** | `btn-primary`, `btn-secondary`, `btn-danger`, `btn-ghost` | `default`, `hover`, `focus-visible`, `active`, `disabled`, `loading` (`.htmx-request` / `[aria-busy="true"]`) | Altura mínima `44px` (`touch-action: manipulation`), texto conciso con verbo. |
| **Input / Select (`.field`)** | texto, número (`.num`), contraseña, select | `default`, `focus-visible`, `disabled`, `error` (`[aria-invalid="true"]` + `.field-error`) | Label explícito `for`/`id`, nunca solo placeholder; mensaje de error asociado con `aria-describedby`. |
| **Badge (`.badge`)** | neutral, `badge-success`, `badge-warning`, `badge-danger` | `default` | Definición única sin reglas duplicadas; contraste `>= 4.5:1`. |
| **Alerta (`.alert`)** | info, `alert-warning`, `alert-danger`, `alert-success` | `default` | `role="alert"` o `aria-live="polite"` para feedback dinámico HTMX. |
| **Tabla (`.table-wrap > .data-table`)** | estándar, numérica (`.num`) | `default`, `hover` en fila, `empty-state` | Siempre envuelta en `.table-wrap` (`overflow-x: auto`); encabezados `<th>` claros y cifras alineadas a derecha. |
| **KPI Card (`.kpi-card`)** | neutral, `kpi-success`, `kpi-warning`, `kpi-danger` | `default` | Etiqueta superior, valor en `--font-mono` `tabular-nums`, subtexto acotado. |
| **Modal (`<dialog class="modal">`)** | confirmación, detalle | `open`, `close` | Uso de `<dialog>` nativo con `Escape` y retorno de foco al disparador. |

## Criterios de accesibilidad (WCAG 2.2 AA)

- Contraste mínimo `4.5:1` en todo texto normal y `3:1` en bordes/componentes UI activos.
- Área táctil mínima `44x44px` en botones, enlaces de navegación e inputs.
- Navegación completa por teclado (`Tab`, `Shift+Tab`, `Enter`, `Escape`) con `:focus-visible` de `2px solid` y `skip-link` funcional.
- Atributos semánticos obligatorios: `aria-current="page"` en enlace activo, `aria-live="polite"` en contenedores HTMX (`#login-status`, `#kpi-container`), `aria-invalid="true"` en campos con error.

## Estándares de contenido y tono

- Español rioplatense (`es-AR`), conciso, directo y alineado al glosario ubicuo (`Turno de Caja`, `Arqueo Ciego`, `Boleta de Cuenta Corriente`, `Pedido POS`, `Documento Interno`).
- Ejemplos: usar `"Cerrar sesión"`, `"Ingresar"`, `"Sin productos con stock negativo."` en lugar de textos genéricos o técnicos ambiguos.

## Anti-patrones y notas de migración

- **Prohibido:** duplicar selectores `.badge-*` en `static/app.css` (eliminar bloque duplicado actual en líneas 319-332 vs 477-490).
- **Prohibido:** usar tablas sin `.table-wrap` (corregir `templates/admin/backups.html`).
- **Prohibido:** enlaces a CDNs externos (`fonts.googleapis.com`, `unpkg.com`, etc.).
- **Migración:** reemplazar los `<header class="page-header">` + `<nav class="nav-bar">` manuales en `admin/dashboard.html`, `admin/alertas.html` y `admin/backups.html` por el App Shell compartido; mantener compatibilidad de `templates/pos/panel.html` y `templates/caja/panel.html` para el próximo incremento `web-ui-modulos-operativos`.

## Checklist QA

- [ ] Ninguna regla CSS duplicada ni valores de color fuera de `:root`.
- [ ] Contraste `>= 4.5:1` verificado en `.badge-warning`, `.btn-primary`, `.btn-secondary` y `.alert-*`.
- [ ] Fuentes `.woff2` servidas localmente desde `/static/fonts/` con `200 OK` y `Cache-Control` inmutable; cero requests externos.
- [ ] `POST /login` conserva respuesta JSON para API/tests y emite `HX-Redirect` por rol cuando `HX-Request: true`.
- [ ] App Shell muestra solo rutas permitidas por rol y botón `Cerrar sesión` siempre accesible.
- [ ] `backups.html` usa `.table-wrap` y `dashboard.html` actualiza `#kpi-container` vía HTMX con `aria-live="polite"`.
