# Evolución Operativa v4.0 — Fuente de Verdad Funcional, UX y Técnica (`ROADMAP_V4.md`)

> **Documento Fuente de Verdad (Pre-Roadmap & Referencia Viva v4.0)**  
> **Proyecto:** Mini-ERP (`erp-mini`) — Evolución Operativa sobre v3.0 Mostrador POS Operativo  
> **Estado:** `Next Increment` (pendiente de resolución de `OQ-V4-01`..`OQ-V4-06` antes de promover a `now`)  
> **Metodología:** Unchained (`/spec-roadmap` → `/spec-interview` → `/spec-propose` → `/spec-apply` → `/spec-verify`) · **Modern Web Guidance**  
> **Referencias base:** [source_of_truth.md](source_of_truth.md) · [UI.md](UI.md) · [POS_OPERATIVO_V3.md](POS_OPERATIVO_V3.md) · [specs-workspace/roadmap.md](specs-workspace/roadmap.md)

---

## Índice de Referencias por Incremento

| Índice | Change ID | Sección | Horizonte | Open Question | Dependencias |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `V4-01` | `pos-pedidos-papelera-revision-admin` | [§2.1](#21-papelera-de-pedidos-pos-con-revisión-de-admin-pos-pedidos-papelera-revision-admin) | `next` | `OQ-V4-01` | `pedidos-pos-a-caja` |
| `V4-02` | `pos-editar-pedido-tomado-en-panel` | [§2.2](#22-edición-de-pedido-pos-tomado-en-panel-pos-pos-editar-pedido-tomado-en-panel) | `next` | `OQ-V4-02` | `pedidos-pos-a-caja`, `pos-mostrador-operativo-y-cobro-directo` |
| `V4-03` | `caja-arqueo-ciego-autosuma-no-efectivo` | [§2.3](#23-arqueo-ciego-con-autosuma-de-medios-no-efectivo-caja-arqueo-ciego-autosuma-no-efectivo) | `next` | `OQ-V4-03` | `caja-turnos-y-ventas`, `medios-pago-costos-configurables` |
| `V4-04` | `ui-montos-squircle-negro-y-reportes` | [§2.4](#24-montos-monetarios-con-squircle-negro-en-ui-y-reportes-ui-montos-squircle-negro-y-reportes) | `next` | `OQ-V4-04` | `ui-blueprint-tokens-shell-y-login`, `ui-blueprint-wcag-fallbacks-y-limpieza` |
| `V4-05` | `admin-proveedores-contacto-y-asignacion-hid` | [§2.5](#25-proveedores-con-datos-de-contacto-y-asignación-en-cadena-hid-admin-proveedores-contacto-y-asignacion-hid) | `next` | `OQ-V4-05` | `compras-precios-y-proveedores`, `busqueda-fts5-y-teclado-hid` |
| `V4-06` | `docs-mcp-y-script-sepa-autodescarga` | [§2.6](#26-documentación-de-uso-mcp-y-script-sepa-con-autodescarga-docs-mcp-y-script-sepa-autodescarga) | `next` | `OQ-V4-06` | `mcp-carga-agentica-datasets`, `api-ingesta-datos` |
| `V4-F1` | `modulo-gestion-inventario` | [§3.1](#31-módulo-de-gestión-de-inventario-modulo-gestion-inventario) | `future` | `N/A` | A definir al promover a `next` |

---

## 1. Propósito y Alcance v4.0

Este documento centraliza la fuente de verdad funcional, de UX y técnica para el bloque **v4.0** de **Mini-ERP**, compuesto por:

- **6 capacidades acotadas en `next` (`V4-01`..`V4-06`)**, listas para cerrar sus `Open Questions` vía `/spec-interview` y promoverse de a una o en secuencia al horizonte `now`.
- **1 iniciativa en `future` (`V4-F1`)**, documentada únicamente a nivel de intención (sin archivos `.feature` ni esquemas especulativos).

Todos los incrementos preservan intactas las invariantes del núcleo (`INV-DB-*`, `INV-MONEY-*`, `INV-PERF-*`, `INV-SEC-*`) y el stack **Rust + Axum + MiniJinja + HTMX 2.0.4 local + Islas JS Vanilla + SQLite ≥ 3.51.3**.

> [!IMPORTANT]
> **Gobernanza de `source_of_truth.md`:** Cualquier ajuste que altere una regla base —en particular la visibilidad de información en el `Arqueo Ciego` (`V4-03` / `OQ-V4-03`)— requiere **confirmación explícita del usuario** antes de modificar [source_of_truth.md](source_of_truth.md).

---

## 2. Especificación por Incremento (`Next Increment`)

### 2.1 Papelera de Pedidos POS con Revisión de Admin (`pos-pedidos-papelera-revision-admin`)

- **Índice:** `V4-01` · **Horizonte:** `next` · **Open Question:** `OQ-V4-01`
- **Intención funcional:** Permitir que un empleado (`CAJA`) envíe un `Pedido POS` a una **papelera de auditoría** en lugar de descartarlo silenciosamente, habilitando a `ADMIN` una bandeja de revisión con motivo, operador responsable, terminal y timestamp.
- **Reglas clave y preservación:**
  - No afecta stock ni genera movimientos monetarios (`stock_movimientos`, `ventas`).
  - Respeta el bloqueo exclusivo de terminal con heartbeat (`pedidos-pos-a-caja`).
  - Acceso a la bandeja de revisión y acciones administrativas restringido a `ADMIN` (`INV-SEC-01`).
  - Trazabilidad inmutable de quién envió a papelera, cuándo y bajo qué motivo.
- **Pendiente de cierre (`OQ-V4-01`):** Definir qué estados de `Pedido POS` admiten envío a papelera, si el motivo es obligatorio y si `ADMIN` puede restaurar o marcar como revisado además de auditar.

### 2.2 Edición de Pedido POS Tomado en Panel POS (`pos-editar-pedido-tomado-en-panel`)

- **Índice:** `V4-02` · **Horizonte:** `next` · **Open Question:** `OQ-V4-02`
- **Intención funcional:** Permitir que `CAJA` tome un `Pedido POS` pendiente y lo abra directamente en `/pos/panel` para **agregar nuevos ítems o modificar unidades/cantidades** antes de confirmar el cobro.
- **Reglas clave y preservación:**
  - Mantiene el bloqueo atómico de terminal y renovación por heartbeat durante toda la edición en `/pos/panel`.
  - Respeta las unidades humanas en UI (`UN` enteras para no fraccionables, `g` para pesables), el bloqueo de productos/carritos en `$ 0` y la validación backend de cantidades fraccionadas.
  - Cobro final conserva `idempotency_key` UUIDv4 único (`INV-DB-03`) y actualización atómica de stock.
  - Si una terminal ajena intenta tomar/editar el pedido vigente, el backend rechaza por conflicto de bloqueo.
- **Pendiente de cierre (`OQ-V4-02`):** Confirmar si los ítems originales conservan su precio congelado al modificar unidades mientras los nuevos usan el precio vigente de catálogo, y qué ocurre con los cambios si el operador libera el pedido sin cobrarlo.

### 2.3 Arqueo Ciego con Autosuma de Medios No Efectivo (`caja-arqueo-ciego-autosuma-no-efectivo`)

- **Índice:** `V4-03` · **Horizonte:** `next` · **Open Question:** `OQ-V4-03`
- **Intención funcional:** En el cierre de `Turno de Caja` con `Arqueo Ciego`, el sistema **suma automáticamente los medios de pago no efectivos** (transferencias, tarjetas, QR/billeteras) para que el empleado solo tenga que contar los billetes e ingresar el monto físico en efectivo.
- **Reglas clave y preservación:**
  - Todos los cálculos de totales y diferencias se realizan en backend con aritmética entera `i64` (`INV-MONEY-01` / `INV-MONEY-02`).
  - El **saldo teórico de efectivo** y la **diferencia de arqueo** permanecen estrictamente ocultos para `CAJA` al cerrar el turno.
  - El cierre sigue siendo inmutable: no admite nuevos movimientos ni un segundo cierre sobre el mismo turno.
- **Pendiente de cierre (`OQ-V4-03`):** Confirmar si el operador `CAJA` visualiza la autosuma de medios no efectivos al cerrar o solo ingresa el efectivo mientras el backend totaliza y expone el desglose a `ADMIN` (alineado con [source_of_truth.md](source_of_truth.md) §Arqueo Ciego), y cómo se reflejan transferencias `PENDIENTE` vs. `VERIFICADA`. Requiere confirmación explícita si implica ajustar `source_of_truth.md`.

### 2.4 Montos Monetarios con Squircle Negro en UI y Reportes (`ui-montos-squircle-negro-y-reportes`)

- **Índice:** `V4-04` · **Horizonte:** `next` · **Open Question:** `OQ-V4-04`
- **Intención funcional:** Aplicar un contenedor visual ***squircle* negro de alto contraste** detrás de los montos de dinero (incluyendo el signo `$`) tanto en la interfaz operativa como en los reportes/impresiones para maximizar su legibilidad de un vistazo.
- **Reglas clave y preservación:**
  - Implementar mediante tokens y clases reutilizables en `static/app.css` y macros MiniJinja (`templates/components/macros.html`), preservando `tabular-nums`.
  - Mantener cumplimiento **WCAG 2.2 AA** (`>= 4.5:1` para texto, `>= 3:1` para bordes/componentes UI) en modo claro, modo oscuro y vistas `@media print`.
  - Seguir patrones de `/modern-web-guidance` sin agregar dependencias externas, CDNs ni polyfills JS.
- **Pendiente de cierre (`OQ-V4-04`):** Definir el borde/contraste exacto del *squircle* negro en modo oscuro y en `@media print`, y acotar los alcances exactos donde aplica (tablas, KPIs, carrito POS, totales, comprobantes y reportes).

### 2.5 Proveedores con Datos de Contacto y Asignación en Cadena HID (`admin-proveedores-contacto-y-asignacion-hid`)

- **Índice:** `V4-05` · **Horizonte:** `next` · **Open Question:** `OQ-V4-05`
- **Intención funcional:** Permitir que `ADMIN` dé de alta y edite `proveedores` con sus **datos de contacto**, y cuente con un flujo ágil para seleccionar un proveedor y **asignarle productos escaneando códigos de barras en cadena** con lector USB HID.
- **Reglas clave y preservación:**
  - Acceso exclusivo de `ADMIN` (`INV-SEC-01`); `CAJA` recibe denegación en backend.
  - Operación 100% por teclado/escáner USB HID con feedback inmediato en `aria-live` y reactividad HTMX sin recargar la página completa.
  - Preserva compatibilidad con el comparador de proveedores por `Costo Aterrizado` y la integridad de `facturas_compra` / `proveedor_pagos`.
- **Pendiente de cierre (`OQ-V4-05`):** Definir qué campos de contacto son obligatorios vs. opcionales, si la relación producto–proveedor es N:M (`producto_proveedores`) o 1:N, y cómo responde el escaneo en cadena ante códigos inexistentes o ya asignados.

### 2.6 Documentación de Uso MCP y Script SEPA con Autodescarga (`docs-mcp-y-script-sepa-autodescarga`)

- **Índice:** `V4-06` · **Horizonte:** `next` · **Open Question:** `OQ-V4-06`
- **Intención funcional:** Incorporar **documentación operativa de uso del servidor MCP** (`docs/mcp.md` + referencia en `README.md`), **versionar en el repositorio el script de ingesta SEPA** (actualmente local/ignorado en `.gitignore`: `sepa-import.sh` y `.sepa-import/sepa_importer.py`) y agregar **descarga automática del último ZIP** desde `https://datos.produccion.gob.ar/dataset/sepa-precios`.
- **Reglas clave y preservación:**
  - Mantener `.gitignore` excluyendo archivos pesados/locales (`*.zip`, cachés SQLite de SEPA, `.mcp.json`, credenciales y tokens).
  - La documentación MCP refleja fielmente las 5 herramientas, autenticación `Bearer` de API token `ADMIN`, flujo en dos pasos (`simular` → `confirmar`) y auditoría inmutable (`mcp-carga-agentica-datasets`).
  - La autodescarga SEPA no introduce dependencias externas innecesarias y falla de forma segura y explícita si el dataset remoto no responde o cambia de formato.
- **Pendiente de cierre (`OQ-V4-06`):** Definir la ruta definitiva en el repo (`scripts/sepa/`), el runtime soportado (Python cross-platform + wrapper shell/PowerShell) y la estrategia de fallback ante indisponibilidad de `datos.produccion.gob.ar`.

---

## 3. Horizonte Futuro (`Future Possibilities`)

### 3.1 Módulo de Gestión de Inventario (`modulo-gestion-inventario`)

- **Índice:** `V4-F1` · **Horizonte:** `future` · **Open Question:** `N/A`
- **Intención de alto nivel:** Módulo integral de gestión de inventario orientado a conteos físicos/cíclicos, ajustes manuales auditados por merma o diferencia, configuración de stock mínimo con alertas de reposición y trazabilidad completa de movimientos.
- **Restricción de horizonte:** Prohibido crear archivos `.feature`, `delta.yaml` o esquemas SQL para este módulo hasta su promoción formal a `next` con `Open Questions` asignadas.

---

## 4. Invariantes y Estándares Aplicables

- **`INV-DB-01` / `INV-DB-02` / `INV-DB-03`:** SQLite `WAL` + `synchronous = FULL`, escritor único serializado separado del pool `query_only = ON`, e `idempotency_key` UUIDv4 único en toda operación monetaria.
- **`INV-MONEY-01` / `INV-MONEY-02`:** prohibido `float`/`f64`; usar `i64` (centavos, basis points, mili-unidades) + `rust_decimal` con `MidpointAwayFromZero`.
- **`INV-PERF-01` / `INV-SEC-01`:** desnormalización transaccional atómica (`< 5 ms` en alertas), RBAC `ADMIN`/`CAJA` y topes validados en backend con Argon2id.
- **Modern Web Guidance:** HTML semántico, `<dialog>` nativo, `<search>`, `tabular-nums`, `aria-live`, y contraste WCAG 2.2 AA en temas claro/oscuro y `@media print`.
- **Unidades humanas en UI:** Cero fuga de `Mili-unidad`, `centavos`/`ctvs` o `Basis Points` en plantillas HTML, JS ni reportes visibles al usuario.

---

## 5. Criterios de Aceptación y Definition of Done (v4.0)

1. **Backend & BDD:** `cargo test` en verde (sobre disco real en `TempDir`) y `cargo clippy --all-targets -- -D warnings` sin advertencias.
2. **Islas JS & Hardware HID:** `node --test tests/js/*.test.js` cubriendo las interacciones cliente modificadas (`V4-02`, `V4-05`, etc.).
3. **Gobernanza Unchained:** `npx unchained check-invariants`, `npx unchained lint specs-workspace/specs --corpus` y `npx unchained doctor` en verde.
4. **Calidad UX & WCAG:** Contraste WCAG 2.2 AA verificado en modo claro, oscuro y `@media print` para `V4-04` y toda vista tocada.
5. **Documentación sincronizada:** `README.md`, `docs/mcp.md`, `specs-workspace/roadmap.md`, `ROADMAP_V4.md` y `.unchained/invariants.yaml` (si corresponde) actualizados tras cada archivo de spec.
