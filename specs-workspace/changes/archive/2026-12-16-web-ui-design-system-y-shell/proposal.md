# Propuesta: Design System y App Shell Web UI (`web-ui-design-system-y-shell`)

**Tier de Riesgo:** Tier 3 (Multi-módulo Web UI, navegación RBAC, accesibilidad WCAG 2.2 AA y flujo HTMX de autenticación).

## Why

La Web UI actual de `erp-mini` carece de un App Shell compartido, duplica barras de navegación inconsistentes en cada vista y no ofrece cierre de sesión global ni navegación filtrada por rol (`vendedor`, `cajero`, `encargado`, `admin`). Además, `static/app.css` presenta reglas `.badge-*` duplicadas, contraste insuficiente en badges `warning` sobre blanco/ámbar y falta de estados explícitos (`loading`, `error`, modal accesible), mientras que `POST /login` devuelve JSON crudo en envíos HTMX y las tipografías `Poppins` e `IBM Plex Mono` carecen de empaquetado local `.woff2` offline-first.

## What Changes

1. **Tokens y CSS del Design System `/professional` (`static/app.css`):** consolidar tokens de marca Electronics shop (`#FECE14`, `#000000`, `#16A34A`, `#D97706`, `#DC2626`, `#FFFFFF`, `#111827`, escala `4/8/12/16/24/32`), eliminar duplicación de `.badge-*`, garantizar contraste WCAG 2.2 AA (`>= 4.5:1`), agregar estados explícitos (`default`, `hover`, `focus-visible`, `active`, `disabled`, `loading`/`htmx-request`, `error`/`aria-invalid`), layout de App Shell responsivo y estilos de modal `<dialog>`.
2. **Tipografías locales offline-first (`static/fonts/` + `src/web/routes.rs`):** embeber archivos `.woff2` subset latin (`Poppins` 400/600/700 e `IBM Plex Mono` 400/600) mediante `include_bytes!`, servirlos con `Cache-Control: public, max-age=31536000, immutable` y registrar `@font-face` con `font-display: swap` y fallback de sistema.
3. **Componentes MiniJinja y App Shell por rol (`templates/base.html`, `templates/partials/shell.html`, `templates/components/macros.html`, `src/web/templates.rs`):** crear macros reutilizables (botón, campo con error, badge, alerta, tarjeta KPI, tabla responsiva `.table-wrap`, modal `<dialog>`) y navegación persistente filtrada por rol con indicador `aria-current="page"` y botón global `Cerrar sesión`.
4. **Flujo HTMX en Login/Logout (`src/web/routes.rs`, `templates/login.html`):** preservar respuesta `200 OK` JSON para clientes API/tests en `POST /login`, pero emitir header `HX-Redirect` hacia la vista inicial del rol (`admin` -> `/admin/panel`, `cajero`/`encargado` -> `/caja/panel`, `vendedor` -> `/pos/panel`) cuando la petición incluya `HX-Request: true`; rediseñar `login.html` y las vistas gerenciales (`dashboard.html`, `dashboard_kpis.html`, `alertas.html`, `backups.html`) sobre el App Shell.

## Non-goals

- Rediseñar las pantallas operativas detalladas (`pos/`, `caja/`, `compras`, `cuentas_corrientes`, `devoluciones`, `remarcador`, `csv`), que pertenecen a `web-ui-modulos-operativos`.
- Incorporar bundlers, Node.js en runtime, React/Tailwind o CDNs externos.
- Modificar `source_of_truth.md` ni alterar invariantes de dominio/persistencia (`INV-DB-*`, `INV-MONEY-*`).

## Falsified by

- Cualquier test de integración HTTP existente en `POST /login` o `GET /admin/*` que falle por cambios en el contrato JSON o cookies de sesión.
- Presencia de peticiones externas (Google Fonts/CDN) o contraste menor a `4.5:1` en badges/botones/textos de las vistas rediseñadas.
- Navegación que exponga enlaces de un rol superior o que omita `Cerrar sesión` en el App Shell.

## Open Questions

- Ninguna bloqueante para este incremento; las definiciones de densidad y atajos por módulo operativo quedan en `specs-workspace/roadmap.md` (`web-ui-modulos-operativos`), `owner`: Product/UX + Tech Lead, `trigger`: antes de iniciar `/spec-propose web-ui-modulos-operativos`.
