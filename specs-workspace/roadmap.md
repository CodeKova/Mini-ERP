# Roadmap (`erp-mini`)

> Semilla inicial derivada de la Sección 6 de [source_of_truth.md](../source_of_truth.md) (`v0.4-active`).
> Evolución v2.0 (UI "Blueprint Técnico" + RBAC `ADMIN`/`CAJA`) derivada de [UI.md](../UI.md) (decisiones `now` congeladas tras `spec-interview`: `1A 2A 3A 4A 5A`). Prototipos canónicos: `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html` (hoy en la raíz del repositorio). Definition of Done común: [UI.md §7](../UI.md).

## Active Increment

1. **`rbac-solo-admin-y-caja`** (Tier 3 — sin dependencias)
   - Migración `0009`: reasignar `VENDEDOR → CAJA`, restringir el `CHECK` de `usuarios.rol` a `('ADMIN', 'CAJA')`, revocar sesiones de las cuentas migradas y preservar intactos los Pedidos POS históricos.
   - Actualizar extractores RBAC, navegación y escenarios BDD; mover los prototipos HTML a `docs/design/` (excluidos de binarios release).
   - Aceptación: no existe rol `VENDEDOR` en esquema ni código; `CAJA` nunca ve costos, `ganancia_objetivo_bp`, márgenes, proveedores, backups ni configuración (INV-SEC-01).
2. **`ui-blueprint-tokens-shell-y-login`** (Tier 2 — depende de `rbac-solo-admin-y-caja`)
   - Reescribir `static/app.css` con `@layer`, tokens `oklch()`/`light-dark()`, retícula Blueprint 24px y utilidades Modern Web Guidance; tema dual persistido en `localStorage` por terminal.
   - Actualizar `templates/components/macros.html`, `templates/partials/shell.html` (perfiles `ADMIN` y `CAJA`) y `templates/login.html`; tipografías offline (`static/fonts/*.woff2`), cero CDNs y cero polyfills JS.
   - Aceptación: smoke test en la PC real del comercio resuelto (`OQ-NEXT-02`) antes de cerrar `/spec-verify`.
3. **`ui-blueprint-terminal-cajero`** (Tier 3 — depende de `ui-blueprint-tokens-shell-y-login`)
   - Terminal unificada `CAJA` (`/pos/panel`, `/caja/panel`, `/caja/cuentas-corrientes`, `/caja/devoluciones`) según `docs/design/blueprint-caja.html`, con contrato keyboard-first inmune a HID (`F2`, `F4`, `F6`, `F8`, `F9`, `Alt + 1..5`, `?`, `Esc`).
   - `<dialog>` nativos (PIN, Arqueo Ciego, Anulación), `:has()` en cuadre/locks vencidos, SSE + Page Visibility y vistas HTML `@media print` (ticket 80mm / A4 vía diálogo del navegador, sin ESC/POS).
   - Aceptación: sin Turno de Caja abierto el backend responde `409 Conflict` atómico ante cobros, devoluciones en efectivo y reversiones de CC en efectivo; toma simultánea de Pedido POS (`< 600 s`) rechazada con `409 Conflict`.
4. **`ui-blueprint-consola-administrador`** (Tier 2 — depende de `ui-blueprint-tokens-shell-y-login`)
   - Consola `ADMIN` (`/admin/panel`, `/admin/alertas`, `/admin/backups`, `/admin/codigos`) según `docs/design/blueprint-admin.html`.
   - Nueva ruta `GET /admin/sistema`: monitor read-only de las 6 invariantes, variables `ERP_*` sanitizadas y revocación de sesiones activas protegida por PIN Supervisor (`Argon2id`).
   - Aceptación: acciones sensibles con confirmación explícita y auditoría; CRUD de usuarios y rotación de PIN fuera de alcance (`OQ-NEXT-01`).

## Next Increment

5. **`ui-blueprint-compras-proveedores-remarcador`** (Tier 2 — depende de `ui-blueprint-consola-administrador`): migrar `/admin/compras`, `/admin/proveedores`, comparador por Costo Aterrizado y Remarcador Masivo/CSV a la gramática Blueprint Técnico.
6. **`ui-blueprint-wcag-fallbacks-y-limpieza`** (Tier 1 — depende de `ui-blueprint-terminal-cajero` y `ui-blueprint-compras-proveedores-remarcador`): auditoría WCAG 2.2 AA en ambos temas, verificación de fallbacks declarativos `@supports not (...)` y cierre de deuda visual.
7. **`admin-sistema-usuarios-caja-y-pin`** (Tier 3 — depende de `ui-blueprint-consola-administrador`): ampliación de `GET /admin/sistema` con CRUD de usuarios `CAJA` y rotación de PIN Supervisor desde la UI.

### Open Questions

| ID | Incógnita | Ítem | Owner | Trigger |
| :--- | :--- | :--- | :--- | :--- |
| `OQ-NEXT-01` | Alcance del CRUD de usuarios `CAJA` y de la rotación de PIN Supervisor desde `GET /admin/sistema`. | `admin-sistema-usuarios-caja-y-pin` | Product Owner | Antes de iniciar `/spec-propose` de la ampliación de `/admin/sistema`. |
| `OQ-NEXT-02` | Resultado del smoke test de compatibilidad (`light-dark()`, Anchor Positioning, `@starting-style`, `interpolate-size`) en el navegador real de la PC del comercio. | `ui-blueprint-tokens-shell-y-login` | Tech Lead | Antes de cerrar `/spec-verify` de `ui-blueprint-tokens-shell-y-login`. |
| `OQ-NEXT-03` | ¿El comparador por Costo Aterrizado y el Remarcador Masivo/CSV requieren vistas nuevas en `docs/design/blueprint-admin.html` o se derivan de la gramática existente? | `ui-blueprint-compras-proveedores-remarcador` | Product Owner | Antes de promover a `now`. |
| `OQ-NEXT-04` | Herramienta y procedimiento offline de auditoría WCAG 2.2 AA (automática vs. revisión manual) y umbral de aceptación en ambos temas. | `ui-blueprint-wcag-fallbacks-y-limpieza` | Tech Lead | Antes de promover a `now`. |

## Future Possibilities

- Listas de precios diferenciadas (ej. Mostrador / Gremio / Mayorista) sobre el catálogo base.
- Constancia opcional de entrega parcial en Cuentas Corrientes y exportación de resúmenes por WhatsApp/PDF.
- Módulo opcional y desacoplado de facturación electrónica (ARCA WSFEv1) en caso de que el comercio decida abandonar su facturador externo.
- `ui-blueprint-impresion-termica-y-telemetria-lan`: plantillas configurables de ticket 58/80 mm (HTML `@media print`, sin ESC/POS) y monitor en vivo de terminales `CAJA` conectadas en la LAN dentro de `/admin/sistema`.

## Non-Goals

- Emisión fiscal directa ARCA (WSFEv1/WSAA/CAEA/RG 5614/AGIP 169) o controladores fiscales en v1.
- Contabilidad de partida doble completa, liquidación de sueldos o MRP/producción.
- Integraciones API directas con bancos/Open Finance/POSNET o sincronización con e-commerce (Mercado Libre / Tiendanube).
- Arquitectura multi-sucursal distribuida, microservicios, Docker/Kubernetes o motores experimentales (Limbo/Turso).
- Impresión térmica directa ESC/POS desde el backend (TCP 9100 / cola raw, corte parcial `GS V`, pulso de cajón `ESC p`) (`impresion-hibrida-escpos-a4`): fuera de alcance. Las vistas HTML `@media print` (ticket 80mm / A4 vía diálogo del navegador) quedan habilitadas desde `ui-blueprint-terminal-cajero`.
- Rol `VENDEDOR` o roles adicionales a `ADMIN` y `CAJA`.
- Polyfills JS, CDNs externos o frameworks SPA para la UI Blueprint Técnico.

## Completed

- [x] core-bootstrap-sqlite (archived 2026-12-15)
- [x] caja-turnos-y-ventas (archived 2026-12-15)
- [x] pedidos-pos-a-caja (archived 2026-12-15)
- [x] compras-precios-y-proveedores (archived 2026-12-15)
- [x] cuentas-corrientes-y-devoluciones (archived 2026-12-15)
- [x] busqueda-fts5-y-teclado-hid (archived 2026-12-16)
- [x] remarcador-masivo-y-csv (archived 2026-12-16)
- [x] dashboard-alertas-y-backups (archived 2026-12-16)
- [x] web-ui-design-system-y-shell (archived 2026-12-16)
- [x] web-ui-modulos-operativos (archived 2026-12-16)
- [x] api-ingesta-datos (archived 2026-12-17)
- [x] mcp-carga-agentica-datasets (archived 2026-12-17)
