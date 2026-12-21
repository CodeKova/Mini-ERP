# Diseño Técnico: `ui-stitch-paridad-visual-y-navegacion`

## 1. Decisiones de Entrevista Autónoma y Confirmaciones de Usuario

| # | Categoría | Decisión elegida | Justificación |
| :--- | :--- | :--- | :--- |
| U1 | Alcance | **Confirmado por usuario:** Reabrir y ampliar `ui-stitch-paridad-visual-y-navegacion` en la misma rama `feat/ui-stitch-paridad-visual-y-navegacion` sin revertir `T1`–`T7`. | Mantiene trazabilidad completa de paridad visual en un único cambio cohesivo. |
| U2 | Git / Referencias | **Confirmado por usuario:** Agregar `/stitch_professional_erp_frontend_interface/` a `.gitignore`. | Conserva las 15 pantallas y `mini_erp_design_system.md` como referencia local de diseño sin versionar HTMLs con CDN. |
| 1 | RBAC / Navegación | **Opción A:** Enlace **"← Volver a Consola Admin"** (`/admin/panel`) en `templates/layouts/caja.html` únicamente si `rol \| lower == "admin"`. | Resuelve el bloqueo de navegación sin exponer `/admin/*` a `CAJA`. |
| 2 | Build CSS offline | **Opción A:** Tailwind CSS v3 local (`package.json`, `tailwind.config.js`, `assets/stitch.input.css`) escaneando `templates/**/*.html` y `static/**/*.js`; `node_modules/` en `.gitignore` y `static/stitch.css` compilado versionado. | Paridad visual real sin CDNs externos. |
| 3 | Cascada CSS | **Opción A:** Reconciliar `static/app.css` conservando `@layer`, `@media print`, `@supports not`, `:focus-visible` y `prefers-reduced-motion`. | Evita `!important` y regresiones en impresión o WCAG. |
| 4 | Tipografía offline | **Opción A:** Mantener las fuentes `.woff2` locales existentes en `static/fonts/` (`poppins-{400,600,700}.woff2`, `ibm-plex-mono-{400,600}.woff2`) y mapear la escala tipográfica/pesos de `mini_erp_design_system.md` sin CDNs externos. | `Public Sans`/`Source Sans 3`/`Source Code Pro` no están en `static/fonts/`; evita violar la invariante offline-first. |
| 5 | Accesibilidad | **Opción A:** Corregir los `<h1>` duplicados dentro de `<dialog>` (`proveedores.html`, `pos/panel.html`, `arqueo_ciego.html`) a `<h2>` e incorporar `role="region"` + `tabindex="0"` + `aria-label` en contenedores `overflow-x-auto` de tablas. | Alineado con `modern-web-guidance` (`accessibility` y `responsive-table`). |

## 2. Matriz de Auditoría 15/15 contra `stitch_professional_erp_frontend_interface/`

Referencia local ignorada en `.gitignore`: `stitch_professional_erp_frontend_interface/` (`mini_erp_design_system.md` + 15 carpetas `*/code.html`).

| Pantalla Stitch | Plantilla(s) actual(es) | Brecha medida (`tw` / `legacy` / `tabular`) | Ajuste objetivo (`T8`–`T14`) |
| :--- | :--- | :--- | :--- |
| `acceso_al_sistema_login` | `templates/login.html` | `119L`, `tw=13`, `legacy=3`, `tabular=0` | Layout split técnico de branding + tarjeta Ledger, badges de estado, radios `6px`/`8px` y `tabular-nums`. |
| `consola_gerencial_admin` | `admin/dashboard.html`, `admin/dashboard_kpis.html` | `dashboard`: `tw=1, legacy=6, tabular=0`; `dashboard_kpis`: `tw=0, legacy=3, tabular=1` | Grilla `grid-cols-12`, KPIs tonales diferenciados (cobrado real vs devengado), tabla compacta de movimientos y `tabular-nums`. |
| `alertas_operativas_admin` | `admin/alertas.html` | `tw=1, legacy=10, tabular=0` | Encabezado semántico, badges de severidad (`error`/`warning`/`success`), tabla/lista compacta Ledger con `<dialog>`. |
| `inventario_y_stock_admin` | `admin/inventario.html` | `tw=1, legacy=10, tabular=0` | Barra `<search>`, filtros tonales `grid-cols-3`, tabla densa con stock `Mili-unidad` y `tabular-nums`. |
| `compras_y_proveedores_admin` | `admin/compras.html` | `tw=1, legacy=9, tabular=0` | Grilla `grid-cols-12` para cabecera/ítems/resumen, `Costo Aterrizado` en `tabular-nums`, badges de estado. |
| `proveedores_admin` | `admin/proveedores.html` | `tw=1, legacy=18, tabular=0`, **2 `<h1>`** | Búsqueda `<search>`, tabla compacta, formularios en grilla tonal, `<dialog>` con `<h2>` (corregir `<h1>` duplicado). |
| `remarcador_de_precios_admin` | `admin/remarcador.html` | `tw=1, legacy=8, tabular=0` | Grilla `grid-cols-12` de parámetros + previsualización compacta `tabular-nums` + confirmación `<dialog>`. |
| `c_digos_sku_admin` | `admin/codigos.html` | `tw=1, legacy=14, tabular=0` | Buscador HID, tabla densa SKU/EAN-13 monoespaciada `tabular-nums`, 4 `<dialog>` tonales. |
| `medios_de_pago_admin` | `admin/medios_pago.html` | `tw=2, legacy=4, tabular=3` | Tabla Ledger compacta con `Basis Points`, tasas/recargos en `tabular-nums`, `<dialog>` tonal. |
| `backups_3_2_1_admin` | `admin/backups.html` | `tw=1, legacy=7, tabular=0` | Tarjetas KPI `grid-cols-3` de copias 3-2-1, tabla de snapshots `tabular-nums` con estado `/health`. |
| `sistema_y_usuarios_admin` | `admin/sistema.html` | `tw=1, legacy=17, tabular=1` | Grilla `grid-cols-12` de métricas/invariantes, tablas tonales de usuarios/RBAC/PIN/sesiones, `<dialog>` tonales. |
| `mostrador_pos_caja` | `templates/pos/panel.html` | `tw=25, legacy=18, tabular=14`, **2 `<h1>`** | Remover clases legacy residuales, alinear split `1.55fr / 1fr`, badges/atajos `F2`/`F4`/`F8`, `<dialog>` con `<h2>`. |
| `caja_y_arqueo_ciego_caja` | `caja/panel.html`, `caja/arqueo_ciego.html`, `caja/arqueo.html` | `panel`: `tw=17, legacy=7`; `arqueo_ciego`: **`tw=0, legacy=10`**, **2 `<h1>`**; `arqueo`: `tw=8, legacy=3` | Completar paridad tonal en `caja/panel.html`, migrar completamente `caja/arqueo_ciego.html` a markup Ledger (`<h2>` en modal) y pulir `caja/arqueo.html`. |
| `cuentas_corrientes_y_clientes_caja` | `caja/cuentas_corrientes.html`, `caja/clientes.html` | `cc`: `tw=6, legacy=2, tabular=3`; `clientes`: `tw=6, legacy=1, tabular=5` | Ampliar con cabecera KPI, filtros `<search>`, grilla `grid-cols-12` y tablas compactas Ledger `tabular-nums`. |
| `devoluciones_caja` | `templates/caja/devoluciones.html` | `tw=11, legacy=5, tabular=9` | Alinear grilla `grid-cols-12`, tarjetas de impacto financiero explícito y badges de estado. |

**Extras fuera del set 15:** `templates/layouts/admin.html` (`tw=3, legacy=3`), `templates/layouts/caja.html` (`tw=4, legacy=3`), `admin/categorias.html`, `admin/pedidos_papelera.html`, `admin/csv.html`, `admin/tokens.html` (ya migradas a `layouts/admin.html` en T4, requieren pulido tonal y eliminación de `legacy` residual).

## 3. Tokens Faltantes en `tailwind.config.js`

Según `mini_erp_design_system.md`, faltan 25 colores exactos en `tailwind.config.js`:

- **Semánticos:** `on-success-container: '#14532D'`, `on-warning-container: '#78350F'`.
- **Papel Técnico (`light`):** `primary-container: '#991B1B'`, `secondary-container: '#DBEAFE'`, `on-secondary-container: '#1E3A8A'`, `tertiary: '#003A5C'`, `tertiary-container: '#E0F2FE'`, `on-tertiary-container: '#0C4A6E'`, `error-container: '#FFDAD6'`, `on-error-container: '#93000A'`, `surface-dim: '#E0D8D5'`, `surface-variant: '#FEDAD6'`, `inverse-surface: '#33302D'`, `inverse-on-surface: '#F7EFEB'`, `inverse-primary: '#FFB4AC'`.
- **Plano Nocturno (`dark`):** `on-primary-container: '#EEEFFF'`, `secondary-container: '#3198DC'`, `on-secondary-container: '#001221'`, `tertiary: '#B7C8E1'`, `on-tertiary: '#213145'`, `tertiary-container: '#5E6E85'`, `on-tertiary-container: '#E9F0FF'`, `surface-bright: '#2F3A4C'`, `error-container: '#93000A'`, `on-error-container: '#FFDAD6'`, `inverse-surface: '#D8E3FB'`, `inverse-on-surface: '#263143'`, `inverse-primary: '#0053DB'`.
- **Formas:** `borderRadius`: `xs: '4px'`, `sm: '6px'`, `DEFAULT: '8px'`, `md: '10px'`, `lg: '12px'`.

## 4. Cumplimiento de Modern Web Guidance

- **`dark-mode`:** `color-scheme` en `:root`, `html.dark` / `html:not(.dark)` y `scrollbar-color` con fallback `@supports not (scrollbar-color: auto)`.
- **`css`:** capas `@layer`, tokens semánticos en `:root`, sin `!important` sobre superficies tonales.
- **`responsive-table`:** contenedores de tabla con `overflow-x-auto`, `tabindex="0"`, `role="region"` y `aria-label` o `aria-labelledby`, encabezados `<th scope="col">` sticky en tablas densas.
- **`accessibility`:** un único `<h1>` por vista (títulos dentro de `<dialog>` usan `<h2>`), `:focus-visible`, `prefers-reduced-motion: reduce` y contraste WCAG 2.2 AA en ambos temas.

## 5. Impacto en `source_of_truth.md` y Riesgos

- **Impacto en `source_of_truth.md`:** Ninguno.
- **Riesgo principal:** Pérdida accidental de IDs DOM, atributos `hx-*`, `data-shortcut-*` o `data-hid-*` durante el rediseño masivo de vistas `ADMIN` y `CAJA`. **Mitigación:** checklist por vista y suite completa `cargo test` + `clippy` + `check-invariants`.
