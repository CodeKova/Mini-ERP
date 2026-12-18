# Roadmap (`erp-mini`)

> Semilla inicial derivada de la Sección 6 de [source_of_truth.md](../source_of_truth.md) (`v0.4-active`).
> Evolución v2.0 (UI "Blueprint Técnico" + RBAC `ADMIN`/`CAJA`) derivada de [UI.md](../UI.md) (decisiones `now` congeladas tras `spec-interview`: `1A 2A 3A 4A 5A`). Prototipos canónicos: `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`. Definition of Done común: [UI.md §7](../UI.md).
> Evolución v3.0 (Mostrador POS Operativo, Reactividad HTMX, Medios de Pago con Costos y Catálogo Vivo) derivada de [POS_OPERATIVO_V3.md](../POS_OPERATIVO_V3.md) (decisiones congeladas tras entrevista: `1A`, `2` por análisis de `catalogo.csv`, `3A`, `4A`, `5A`, `6A`). Definition of Done v3.0: [POS_OPERATIVO_V3.md §5](../POS_OPERATIVO_V3.md).

## Active Increment

1. **`ux-reactividad-htmx-y-unidades-humanas`** *(Sin dependencias — [POS_OPERATIVO_V3.md §2 D1-D2](../POS_OPERATIVO_V3.md))*
   - Negociación HTMX vs JSON en toda mutación UI (`/caja/turnos/*`, `/admin/tokens*`, `/admin/sistema/*`, `/admin/codigos/*`, `/admin/alertas/*`, `/admin/categorias/*`) con refresco inmediato de la vista/tabla (`HX-Refresh` / `hx-swap-oob`) y cierre automático de `<dialog>` en éxito.
   - Eliminación total de `Mili-unidad`, `centavos`/`ctvs` y `Basis Points` en la interfaz: `UN` enteras para `permite_fraccion = 0`, gramos (`g`) para `permite_fraccion = 1` (`1 MiliUnidad = 1 g`, precio `$/kg`), pesos ARS (`$`) y porcentajes (`%`).
2. **`medios-pago-costos-configurables`** *(Depende de: `ux-reactividad-htmx-y-unidades-humanas` — [POS_OPERATIVO_V3.md §2 D3](../POS_OPERATIVO_V3.md))*
   - Migración `0012_medios_pago_costos.sql`: catálogo configurable `medios_pago` (recargo/descuento `recargo_bp` `%` y `costo_fijo_centavos` `$`, cuotas, flags de transferencia/cliente) más columnas de desglose en `ventas` y `venta_pagos`.
   - Cálculo y persistencia exacta en backend (`i64` + `rust_decimal` Half-Up) y panel Admin en tiempo real para gestionar medios y costos.
3. **`pos-mostrador-operativo-y-cobro-directo`** *(Depende de: `ux-reactividad-htmx-y-unidades-humanas`, `medios-pago-costos-configurables` — [POS_OPERATIVO_V3.md §2 D4-D5](../POS_OPERATIVO_V3.md))*
   - Rediseño integral de `/pos/panel` + `busqueda-hid.js` + `pedidos-pos.js` para operar sin cambiar de módulo: carrito editable en vivo (cantidad en `UN` o `g`, precio unitario bloqueado), medios de pago visibles con costos `%`/`$` en tiempo real, vuelto, modales `<dialog>` de turno/movimientos sin perder carrito, bloqueo estricto de carritos/artículos en `$ 0` y `Confirmar Cobro (F4)` directo a `POST /caja/ventas` (dejando `Enviar a Cola F6` como acción secundaria).
4. **`admin-catalogo-codigos-tiempo-real`** *(Depende de: `ux-reactividad-htmx-y-unidades-humanas` — [POS_OPERATIVO_V3.md §2 D6](../POS_OPERATIVO_V3.md))*
   - Panel interactivo `/admin/codigos` con búsqueda en vivo, alta rápida de producto + código, edición en tiempo real de características (`nombre`, `precio`, modalidad `UN` vs `Por peso g`, `stock`, `categoría`, `activo`) y gestión en vivo de códigos múltiples con actualización atómica de `productos_fts`.

## Next Increment

- **`pos-codigos-balanza-ean13`**: Parseo automático en el lector USB HID de códigos EAN-13 de balanza (`2x...`, 1.722 filas detectadas en `catalogo.csv`) para extraer PLU y peso en gramos o importe.
- **`pos-atajos-cliente-rapido-y-ticket-postcobro`**: Alta rápida de cliente de Cuenta Corriente desde el flujo de cobro POS y cierre automático del resumen post-cobro al iniciar el siguiente escaneo HID.

### Open Questions

| ID | Incógnita | Ítem | Owner | Trigger |
| :--- | :--- | :--- | :--- | :--- |
| `OQ-V3-01` | ¿Qué estructura exacta de EAN-13 emite la balanza del comercio (`20PPPPIIIIIIV` por importe vs `20PPPPGGGGGGV` por gramos)? | `pos-codigos-balanza-ean13` | Operaciones / Producto | Antes de promover a `now` (`/spec-propose`). |
| `OQ-V3-02` | ¿El resumen post-cobro en `/pos/panel` debe abrir automáticamente `@media print` o esperar atajo/clic explícito del cajero antes de limpiar al siguiente escaneo? | `pos-atajos-cliente-rapido-y-ticket-postcobro` | Product Owner | Antes de promover a `now` (`/spec-propose`). |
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
