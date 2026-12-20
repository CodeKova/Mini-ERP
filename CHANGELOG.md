# Registro de Cambios (`CHANGELOG.md`)

Todos los cambios notables de **`erp-mini`** (Mini-ERP) se documentan en este archivo.
El formato se basa en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y el proyecto adhiere a [Versionado Semántico](https://semver.org/lang/es/).

## [1.5.0] - 2026-12-20

Consolida la evolución **v2.0 (UI Blueprint Técnico + RBAC `ADMIN`/`CAJA`)**, **v3.0 (Mostrador POS Operativo, reactividad HTMX y catálogo vivo)** y **v4.0 (Papelera y edición de Pedidos POS, Arqueo Ciego no efectivo, proveedores con asignación HID en cadena y script SEPA con autodescarga + documentación MCP)**.

### Incrementos Incluidos

#### Evolución v2.0 — UI Blueprint Técnico y RBAC
- **`rbac-solo-admin-y-caja`:** Simplificación de roles a `ADMIN` y `CAJA`.
- **`ui-blueprint-tokens-shell-y-login`:** Tokens CSS del diseño Blueprint Técnico, App Shell responsivo y pantalla de acceso `/login`.
- **`ui-blueprint-terminal-cajero`:** Terminal de caja y vistas `@media print` (ticket 80mm / A4 vía navegador).
- **`ui-blueprint-consola-administrador`:** Consola administrativa unificada.
- **`ui-blueprint-compras-proveedores-remarcador`:** Flujos de compras, comparador por `Costo Aterrizado`, proveedores y remarcador masivo/CSV en Blueprint Técnico.
- **`ui-blueprint-wcag-fallbacks-y-limpieza`:** Fallbacks CSS `@supports not` y verificación determinista WCAG 2.2 AA offline en ambos temas.
- **`admin-sistema-usuarios-caja-y-pin`:** CRUD de usuarios `CAJA` (alta, activar/desactivar, reset de contraseña con revocación de sesiones) protegido por PIN Supervisor `Argon2id` y rotación de PIN de `ADMIN`.

#### Evolución v3.0 — Mostrador POS Operativo y Catálogo Vivo
- **`ux-reactividad-htmx-y-unidades-humanas`:** Reactividad HTMX y visualización en unidades humanas.
- **`medios-pago-costos-configurables`:** Configuración de medios de pago y costos/recargos.
- **`pos-mostrador-operativo-y-cobro-directo`:** Mostrador POS operativo con cobro directo.
- **`admin-catalogo-codigos-tiempo-real`:** Gestión de catálogo y códigos de barras en tiempo real.
- **`pos-codigos-balanza-ean13`:** Decodificación de códigos EAN-13 de balanza (`20PPPPGGGGGGV` y `21PPPPIIIIIIV`) con aritmética entera estricta.
- **`pos-atajos-cliente-rapido-y-ticket-postcobro`:** Atajos de cliente rápido y resumen post-cobro en `/pos/panel` con impresión explícita.
- **`fts5-rowid-ingesta-perf`:** Optimización de indexación `FTS5` por `rowid` durante ingesta masiva.

#### Evolución v4.0 — Operación Avanzada, Proveedores HID y SEPA/MCP
- **`pos-pedidos-papelera-revision-admin`:** Papelera de auditoría para `Pedido POS` descartados por `CAJA` con motivo obligatorio (`3..=240` chars), respeto de bloqueo/TTL `10 min`, revisión y restauración a `PENDIENTE` por `ADMIN` con trazabilidad en `admin_auditoria` y búsqueda sin distinguir mayúsculas ni acentos `es-AR`.
- **`pos-editar-pedido-tomado-en-panel`:** Edición de `Pedido POS` tomado (`EN_PROCESO`) en `/pos/panel` vía `PUT /caja/pedidos/{id}/items`, conservando precios congelados de ítems originales, tomando precio vigente en nuevos ítems y persistiendo cambios al liberar.
- **`caja-arqueo-ciego-autosuma-no-efectivo`:** Autosuma automática de medios no efectivos al cerrar `Turno de Caja` con desglose `VERIFICADA`/`PENDIENTE` preservando ocultos el saldo teórico de efectivo y la diferencia para `CAJA`.
- **`admin-proveedores-contacto-y-asignacion-hid`:** Datos de contacto opcionales en proveedores, relación N:M `producto_proveedores` y asignación rápida en cadena mediante escáner HID (idempotente).
- **`docs-mcp-y-script-sepa-autodescarga`:** Documentación operativa del servidor MCP (`docs/mcp.md`) y script versionado `scripts/sepa/sepa_importer.py` (Python `>= 3.9` stdlib + wrappers `.sh`/`.ps1` + `config.example.json`) con autodescarga vía CKAN `package_show` y fallback HTML.

### Notas de Alcance
- La propuesta `ui-montos-squircle-negro-y-reportes` (`OQ-V4-04`) fue anulada explícitamente por decisión del usuario (2026-12-20).

## [1.1.0] - 2026-12-18

Incorpora la API HTTP JSON de ingesta estructurada de maestros, la gestión administrativa de API tokens revocables y el servidor MCP (*Model Context Protocol*) embebido para carga agéntica de datasets con flujo *human-in-the-loop*.

### Incrementos Incluidos

- **`api-ingesta-datos`:** API HTTP JSON de ingesta de maestros (`POST /api/v1/ingesta/lote`, `GET /api/v1/ingesta/lotes/{idempotency_key}`) con modos `crear_solo` y `upsert`, soporte `dry-run`, idempotencia auditable, validación monetaria/stock entera estricta y gestión administrativa de API tokens revocables (`/admin/tokens` y CLI `erp-mini token`).
- **`mcp-carga-agentica-datasets`:** Servidor MCP (*Model Context Protocol*) Streamable HTTP embebido (`POST /mcp`, JSON-RPC 2.0) en `erp-mini serve` para carga agéntica de datasets heterogéneos con 5 herramientas (`ingesta_esquema`, `catalogo_consultar`, `ingesta_simular`, `ingesta_confirmar`, `ingesta_consultar_lote`), política *human-in-the-loop* obligatoria en dos pasos (`confirmation_token` efímero de un solo uso ligado a autor y `payload_hash`, TTL configurable vía `ERP_MCP_CONFIRM_TTL_SECS`), cálculo exacto de variaciones de precio en `Basis Points` (`MidpointAwayFromZero`) y preservación estricta de `INV-DB-02` e `INV-SEC-01`.

### CLI y Configuración

- **Nuevo subcomando CLI:** `erp-mini token` (gestión de API tokens desde línea de comandos).
- **Nueva variable de entorno:** `ERP_MCP_CONFIRM_TTL_SECS` (TTL en segundos de `confirmation_token`, por defecto `900`).

## [1.0.0] - 2026-12-16

Primera versión estable lista para operación local offline-first sobre red LAN, construida con **Rust + Axum + MiniJinja + HTMX + Isla JS Vanilla + SQLite ≥ 3.51.3**.

### Incrementos Incluidos

- **`core-bootstrap-sqlite`:** Monolito Rust + Axum + MiniJinja + HTMX local sin CDN externo, dominio monetario entero exacto (`Centavos`, `BasisPoints`, `MiliUnidades`) con redondeo Half-Up (`MidpointAwayFromZero`), SQLite `WAL` + `synchronous = FULL` + `foreign_keys = ON`, escritor único serializado (`DbWriter` con `BEGIN IMMEDIATE`) separado del pool `query_only = ON`, esquema v1 idempotente, autenticación Argon2id, sesiones en servidor y subcomando `erp-mini reset-admin`.
- **`caja-turnos-y-ventas`:** Apertura y cierre de `Turno de Caja` con `Arqueo Ciego`, ingresos/egresos manuales, ventas atómicas con `idempotency_key` UUIDv4, pagos combinados (`venta_pagos`), recargos por cuotas, control de transferencias (`VERIFICADA`/`PENDIENTE`), descuentos autorizados con `PIN` de supervisor (`Argon2id`), soporte de stock negativo alertado y emisión de `Documento Interno`.
- **`pedidos-pos-a-caja`:** Circuito Mostrador POS → Caja con `Pedido POS`, bloqueo atómico (`terminal_lock_id` + `locked_at`) con *heartbeat* cada `60 s`, liberación y retoma tras `>= 600 s` de inactividad, cobro atómico vinculado y stream SSE acotado con `Page Visibility API`.
- **`compras-precios-y-proveedores`:** Carga de facturas de compra con Isla JS + `localStorage` (sin borradores en DB), restricción `UNIQUE(proveedor_id, tipo_comp, nro_comp)`, percepciones separadas, fórmula de precios en cascada multiplicativa con `Ganancia Objetivo`, anulación integral con asiento compensatorio, gestión/pagos de proveedores y comparador por `Costo Aterrizado`.
- **`cuentas-corrientes-y-devoluciones`:** `Ledger` inmutable de Cuentas Corrientes (`COBRO`/`REVERSION`) sobre `Boleta de Cuenta Corriente`, anulación automática de comprobantes `CANCELACION_CC` al revertir y circuito de `Devolución` con reingreso de stock y efecto financiero explícito (`EFECTIVO_CAJA`, `DESCUENTO_CC`, `CAMBIO_PRODUCTO`).
- **`busqueda-fts5-y-teclado-hid`:** Búsqueda `FTS5` trigram sin tildes ni `ñ`, fallback `LIKE` para consultas cortas, múltiples códigos (`SKU`, `EAN-13`, `OTRO`) y captura global de escáner `USB HID` con atajos fijos (`F2`/`F4`/`F9`/`Esc`).
- **`remarcador-masivo-y-csv`:** Categorización jerárquica (`RUBRO`/`MARCA`), remarcador masivo porcentual auditable e importación/exportación CSV (catálogo atómico *all-or-nothing* y puente contable con BOM UTF-8).
- **`dashboard-alertas-y-backups`:** Dashboard gerencial de 6 indicadores (`/admin/panel`), alertas operativas en `< 5 ms`, transición automática de estados de catálogo (`ACTIVO`/`SIN_ROTACION`/`INACTIVO`) y backups 3-2-1 automatizados (`VACUUM INTO`, `integrity_check`, `foreign_key_check`, retención GFS `7d / 4s / 12m` y CLI `erp-mini backup`).
- **`web-ui-design-system-y-shell`:** Design system local (`Poppins` + `IBM Plex Mono` `.woff2` embebidas), tokens semánticos CSS WCAG 2.2 AA, macros MiniJinja, App Shell responsivo por rol y vistas administrativas.
- **`web-ui-modulos-operativos`:** Rediseño operativo de POS, Caja, Compras, Cuentas Corrientes/Devoluciones y Remarcador/CSV, filtros MiniJinja (`ars`, `pct_bp`, `mili`), controlador `keyboard-first` inmune al lector HID y modales accesibles con `hx-disabled-elt`.

### Invariantes y CLI

- **Invariantes verificadas:** `INV-DB-01`, `INV-DB-02`, `INV-DB-03`, `INV-MONEY-01`, `INV-MONEY-02`, `INV-PERF-01` e `INV-SEC-01`.
- **Subcomandos CLI:** `erp-mini serve`, `erp-mini reset-admin`, `erp-mini backup`.

### Fuera de Alcance en v1.0.0

- Emisión fiscal directa ARCA (`WSFEv1`/`WSAA`/`CAEA`) o controladores fiscales.
- Impresión híbrida térmica ESC/POS (`TCP 9100` / cola raw) y vistas A4 `@media print`.
- Contabilidad de partida doble completa, liquidación de sueldos, MRP, integraciones bancarias/e-commerce y arquitectura multi-sucursal distribuida.
