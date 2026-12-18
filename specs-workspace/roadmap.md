# Roadmap (`erp-mini`)

> Semilla inicial derivada de la Sección 6 de [source_of_truth.md](../source_of_truth.md) (`v0.4-active`).
> Evolución v2.0 (UI "Blueprint Técnico" + RBAC `ADMIN`/`CAJA`) derivada de [UI.md](../UI.md) (decisiones `now` congeladas tras `spec-interview`: `1A 2A 3A 4A 5A`). Prototipos canónicos: `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`. Definition of Done común: [UI.md §7](../UI.md).

## Active Increment

_Sin ítems activos; evaluar promoción desde Future Possibilities o ejecutar /spec-roadmap._

## Next Increment

_Sin ítems pendientes en `next`; evaluar promoción desde `Future Possibilities` o `/spec-roadmap` al cerrar el incremento activo._

### Open Questions

| ID | Incógnita | Ítem | Owner | Trigger |
| :--- | :--- | :--- | :--- | :--- |
| `OQ-NEXT-01` | **Resuelto en entrevista autónoma (`1A 2A 3A 4A 5A`, 2026-12-18):** CRUD acotado a usuarios `CAJA` (alta, activar/desactivar y reset de contraseña con revocación atómica de sesiones) protegido por PIN Supervisor `Argon2id` y `admin_auditoria`, más rotación de PIN del `ADMIN` autenticado validando contraseña actual y PIN vigente (`4–8` dígitos). | `admin-sistema-usuarios-caja-y-pin` | Product Owner | Cerrado previo a `/spec-propose`. |
| `OQ-NEXT-02` | **Resuelto (2026-12-18):** Smoke test ejecutado en navegador embebido (`Chrome/152.0.7977.167`): `/login` + 8/8 recursos locales `200 OK` sin errores de consola/red, toggle de contraseña y renderizado Blueprint verificados (`static/app.css` incluye además fallbacks `@supports not`). | `ui-blueprint-tokens-shell-y-login` | Tech Lead | Cerrado previo a `/spec-verify`. |
| `OQ-NEXT-03` | **Resuelto (2026-12-18):** El comparador por Costo Aterrizado y el Remarcador Masivo/CSV se derivan de la gramática Blueprint Técnico existente (`static/app.css`, `templates/components/macros.html`) sin agregar vistas nuevas en `docs/design/blueprint-admin.html` (`1A 2A 3A 4A 5A`). | `ui-blueprint-compras-proveedores-remarcador` | Product Owner | Cerrado en `spec-propose`. |
| `OQ-NEXT-04` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-18):** Auditoría WCAG 2.2 AA 100% offline mediante cálculo determinista de contraste (`>= 4.5:1` texto, `>= 3:1` UI/bordes) + aserciones estructurales en `cargo test` (`tests/steps/web_ui_steps.rs`) y smoke test manual de teclado (`Tab`/`Esc`/`F2..F9`), con umbral de `0` violaciones AA bloqueantes en ambos temas. | `ui-blueprint-wcag-fallbacks-y-limpieza` | Tech Lead | Cerrado previo a `/spec-apply`. |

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
- [x] rbac-solo-admin-y-caja (archived 2026-12-18)
- [x] ui-blueprint-tokens-shell-y-login (archived 2026-12-18)
- [x] ui-blueprint-terminal-cajero (archived 2026-12-18)
- [x] ui-blueprint-consola-administrador (archived 2026-12-18)
- [x] ui-blueprint-compras-proveedores-remarcador (archived 2026-12-18)
- [x] ui-blueprint-wcag-fallbacks-y-limpieza (archived 2026-12-18)
- [x] admin-sistema-usuarios-caja-y-pin (archived 2026-12-18)
