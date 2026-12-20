# Diseño Técnico: `ui-stitch-admin-config-y-verificacion`

## 1. Decisiones Arquitectónicas y Entrevista Autónoma (`--fully-autonomous`)

| # | Decisión | Opción elegida | Justificación |
| :--- | :--- | :--- | :--- |
| 1 | Alcance de plantillas | **A** — Migrar solo las 5 vistas del roadmap a `layouts/admin.html` | Simplicidad Lean; preserva contratos y evita refactors fuera de alcance (`categorias`, `csv`, `pedidos_papelera`, `tokens`, `arqueo` quedan registrados como defecto latente). |
| 2 | Restauración en Backups 3-2-1 | **A** — Solo disparo manual `VACUUM INTO` desde UI | Evita mutación destructiva de SQLite WAL en caliente (`INV-DB-01`/`INV-DB-02`); alineado con `source_of_truth.md`. |
| 3 | Aritmética monetaria | **A** — Enteros `i64` + `MidpointAwayFromZero` + filtros `ars`/`pct_bp` | Cumple `INV-MONEY-01`/`INV-MONEY-02` y los invariantes automáticos `no-float-domain-db` / `no-parsefloat-static-js`. |
| 4 | Verificación integral de sidebars | **A** — Suite BDD `cucumber-rs` sobre las rutas de ambos sidebars | Determinístico, 100% offline, sin flakiness de navegador ni dependencias externas. |
| 5 | Estilos y Modern Web Guidance | **A** — Reutilizar `static/app.css` + `static/stitch.css` (`dark-mode-toggle`, `responsive-table`) | Offline-first estricto, cero CDNs, `node_modules/` fuera de git. |

## 2. Mapeo de Referencias Stitch -> Plantillas y Rutas

| Referencia Stitch (solo lectura) | Ruta HTTP | Plantilla | `active_nav` | Contrato HTMX preservado |
| :--- | :--- | :--- | :--- | :--- |
| `remarcador_de_precios_admin/code.html` | `/admin/remarcador` | `templates/admin/remarcador.html` | `remarcador` | `POST /admin/remarcador/preview`, `POST /admin/remarcador/confirmar`, `<dialog id="dlg-confirmar-remarcador">` |
| `c_digos_sku_admin/code.html` | `/admin/codigos` | `templates/admin/codigos.html` | `codigos` | `GET /admin/codigos?q=`, `POST /admin/productos`, edición/desvinculación en `<dialog>` + `catalogo-admin.js` |
| `medios_de_pago_admin/code.html` | `/admin/medios-pago` | `templates/admin/medios_pago.html` | `medios_pago` | `POST /admin/medios-pago`, `POST /admin/medios-pago/{id}`, aviso legal Ley 25.065 |
| `backups_3_2_1_admin/code.html` | `/admin/backups` | `templates/admin/backups.html` | `backups` | `POST /admin/backups/ejecutar`, `<dialog id="dlg-ejecutar-backup">` |
| `sistema_y_usuarios_admin/code.html` | `/admin/sistema` | `templates/admin/sistema.html` | `sistema` | Gestión usuarios `CAJA`, revocación sesiones y rotación PIN Supervisor (`Argon2id`) |

## 3. Contratos de Interfaz y Modern Web Guidance

- **Tema dual (`dark-mode-toggle`):**
  - `layouts/admin.html` y `layouts/caja.html` ya incluyen `<meta name="color-scheme" content="light dark">`, script inline anti-FOUC con `localStorage["erp-color-scheme"]` (por defecto `dark` = `Plano Nocturno`) y botón `#btn-theme` con `data-theme-toggle` y `#theme-label` (`Plano Nocturno` / `Papel Técnico`).
  - `static/ui-shortcuts.js` sincroniza `#btn-theme, #theme-toggle, [data-theme-toggle]` y `aria-pressed`.
- **Tablas responsivas y accesibles (`responsive-table`):**
  - Todas las tablas de las 5 vistas deben residir dentro de `.table-wrap` con `tabindex="0" role="region"` y nombre accesible (`aria-labelledby` o `<caption>`), encabezados `<th scope="col">` y clase `num` / `tabular-nums` en columnas numéricas.
- **Offline-first estricto:**
  - Prohibido cualquier enlace externo (`https://` / `http://`) en `href` o `src` de hojas de estilo, scripts, tipografías o imágenes.
  - Si se agregan utilidades Tailwind nuevas en las plantillas, recompilar `static/stitch.css` offline y verificar que `node_modules/` no ingrese a git.

## 4. Verificación Integral de Ambos Sidebars

- **Sidebar `ADMIN` (16 enlaces):**
  - Rutas exclusivamente `ADMIN`: `/admin/panel`, `/admin/alertas`, `/admin/inventario`, `/admin/compras`, `/admin/proveedores`, `/admin/remarcador`, `/admin/codigos`, `/admin/categorias`, `/admin/csv`, `/admin/medios-pago`, `/admin/pedidos-papelera`, `/admin/backups`, `/admin/tokens`, `/admin/sistema`.
  - Rutas compartidas accesibles también desde `ADMIN`: `/caja/panel`, `/pos/panel`.
- **Sidebar `CAJA` (5 enlaces):**
  - `/caja/panel`, `/pos/panel`, `/caja/clientes`, `/caja/cuentas-corrientes`, `/caja/devoluciones`.
- **Aserciones transversales:**
  - Rol autorizado -> `200 OK`.
  - Rol `CAJA` sobre rutas `/admin/*` -> `403 Forbidden` (o redirección de denegación RBAC).
  - Cliente no autenticado sobre rutas protegidas -> redirección `302`/`303` a `/login`.
  - Presencia de `#btn-theme` / `data-theme-toggle`, `hx-get="/health"` y cero CDNs externos en todas las vistas.
  - Presencia de `hx-get="/caja/turno-badge"` en todas las vistas que extienden `layouts/admin.html` y `layouts/caja.html`.

## 5. Nota sobre `source_of_truth.md` (`SOURCE_OF_TRUTH_NOTES`)

- No se requiere modificar `source_of_truth.md`. El disparo manual de backups (`VACUUM INTO`) queda preservado y la restauración destructiva sobre SQLite WAL activo no se habilita vía HTTP POST en caliente, manteniendo intactas `INV-DB-01` e `INV-DB-02`.
