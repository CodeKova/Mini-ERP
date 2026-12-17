# Roadmap (`erp-mini`)

> Semilla inicial derivada de la Sección 6 de [source_of_truth.md](../source_of_truth.md) (`v0.4-active`).

## Active Increment

*(Sin incrementos activos; próximo candidato en `Next Increment`: `mcp-carga-agentica-datasets`.)*

## Next Increment

1. **`mcp-carga-agentica-datasets` (Tier 2 — depende de `api-ingesta-datos`):** Servidor MCP (*Model Context Protocol*) para carga agéntica de datasets heterogéneos (CSV, JSON, planillas o listas de proveedores normalizadas por un agente) que expone herramientas de introspección de esquema/catálogo existente, validación previa (*dry-run*), previsualización de impacto y confirmación transaccional contra `api-ingesta-datos`, preservando estrictamente `INV-DB-02` (un único proceso escritor sobre SQLite) e `INV-SEC-01`.
   - *Open Questions:*
     - ¿Qué transporte y topología de despliegue adoptará el servidor MCP respecto a `INV-DB-02` (subcomando `erp-mini mcp` en `stdio` actuando como cliente HTTP contra `erp-mini serve`, o endpoint MCP Streamable HTTP/SSE embebido en Axum dentro del mismo proceso)? (`owner: Tech Lead`, `trigger: Antes de promover a now`).
     - ¿Qué política de aprobación humana (*human-in-the-loop*) exigirá el MCP antes de ejecutar el `commit` de un dataset (ej. exigir siempre un `dry-run` previo con token de confirmación o umbral máximo de filas/variación de precios)? (`owner: Producto / Operaciones`, `trigger: Antes de promover a now`).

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
- [x] web-ui-modulos-operativos (archived 2026-12-16)
- [x] api-ingesta-datos (archived 2026-12-17)
- [x] api-ingesta-datos (archived 2026-12-17)
