# Roadmap (`erp-mini`)

> Semilla inicial derivada de la Sección 6 de [source_of_truth.md](../source_of_truth.md) (`v0.4-active`).

## Active Increment

- **`web-ui-modulos-operativos`**: Rediseño profundo y auditoría `/web-design-guidelines` de las pantallas operativas existentes (POS + búsqueda FTS5/HID, Caja/Turnos/Arqueo Ciego, Compras/Proveedores, Cuentas Corrientes/Devoluciones y Remarcador Masivo/CSV) reutilizando los tokens y componentes de `web-ui-design-system-y-shell`.
  - **Open Questions:**
    - Definir densidad de tabla, jerarquía visual y mapa de atajos de teclado (`keyboard-first`) por módulo operativo sin colisionar con el lector de código de barras HID — `owner`: Product/UX + Tech Lead, `trigger`: antes de iniciar `/spec-propose web-ui-modulos-operativos`.

## Next Increment

## Future Possibilities

- Listas de precios diferenciadas (ej. Mostrador / Gremio / Mayorista) sobre el catálogo base.
- Constancia opcional de entrega parcial en Cuentas Corrientes y exportación de resúmenes por WhatsApp/PDF.
- Módulo opcional y desacoplado de facturación electrónica (ARCA WSFEv1) en caso de que el comercio decida abandonar su facturador externo.

## Non-Goals

- Emisión fiscal directa ARCA (WSFEv1/WSAA/CAEA/RG 5614/AGIP 169) o controladores fiscales en v1.
- Contabilidad de partida doble completa, liquidación de sueldos o MRP/producción.
- Integraciones API directas con bancos/Open Finance/POSNET o sincronización con e-commerce (Mercado Libre / Tiendanube).
- Arquitectura multi-sucursal distribuida, microservicios, Docker/Kubernetes o motores experimentales (Limbo/Turso).
- Impresión híbrida térmica ESC/POS (TCP 9100 / cola raw, corte parcial `GS V`, pulso de cajón `ESC p`) y vistas A4 `@media print` (`impresion-hibrida-escpos-a4`): anotado como referencia, fuera de alcance en v1.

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
- [x] web-ui-design-system-y-shell (archived 2026-12-16)
