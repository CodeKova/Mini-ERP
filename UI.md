# PROPOSAL — Evolución Web UI "Blueprint Técnico" y Consolidación RBAC (`ADMIN` / `CAJA`)

> **Documento Fuente de Verdad (Pre-Roadmap & Referencia Viva)**\
> **Proyecto:** Mini-ERP (`erp-mini`) — Evolución sobre `v1.0.0`\
> **Estado:** Decisiones del horizonte `now` congeladas (post `spec-interview`: `1A 2A 3A 4A 5A`)\
> **Metodología:** Unchained (`/spec-roadmap` → `/spec-propose`)\
> **Prototipos Visuales Canónicos (*Golden Prototypes*):**
>
> * Actuales en raíz del repositorio:
>   * `Mini-ERP — Terminal de Cajero (Blueprint Técnico)_ADMIN.html`
>   * `Mini-ERP — Terminal de Cajero (Blueprint Técnico)_CAJA.html`
> * Destino definitivo (excluidos de binarios release):
>   * `docs/design/blueprint-admin.html`
>   * `docs/design/blueprint-caja.html`

---

## 1. Propósito y Alcance

Esta propuesta establece el contrato visual, funcional y arquitectónico para:

1. Consolidar el modelo de permisos de **Mini-ERP** a **dos únicos roles (`ADMIN` y `CAJA`)**, eliminando el rol legado `VENDEDOR`.
2. Rediseñar la interfaz web bajo el lenguaje **Blueprint Técnico** (Propuesta 4) aplicando estándares nativos de **Google Chrome Modern Web Guidance**.
3. Mantener intacto el núcleo **100% offline sobre red LAN** en hardware económico (`>= 4 GB RAM`) sobre el stack existente (**Rust + Axum + MiniJinja + HTMX 2.0.4 local + Islas JS Vanilla**).

Los prototipos HTML no se despliegan como páginas estáticas independientes: funcionan como contrato visual y de interacción para descomponer e integrar en `static/app.css`, `templates/` e islas JS Vanilla.

---

## 2. Decisiones Arquitectónicas Congeladas

### 2.1 Consolidación RBAC: Solo `ADMIN` y `CAJA` (Decisión `1A`)

El sistema pasa de 3 roles (`ADMIN`, `CAJA`, `VENDEDOR`) a **2 roles estrictos**:

| Rol | Responsabilidad | Ámbito de Vistas | Restricciones Estrictas |
| :--- | :--- | :--- | :--- |
| **`ADMIN`** | Dirección comercial, abastecimiento, auditoría, backups y gobierno del sistema. | Consola Gerencial (`/admin/panel`, `/admin/alertas`, `/admin/backups`, `/admin/codigos`, `/admin/sistema`), Gestión Comercial (`/admin/compras`, `/admin/proveedores`, Remarcador/CSV) y supervisión de módulos de Caja/Mostrador. | Acciones destructivas o sensibles (revocación de sesiones, anulaciones, overrides) exigen confirmación explícita y auditoría. |
| **`CAJA`** | Operación integral de mostrador y cobro en punto de venta. | Terminal unificada: Mostrador & Cobro (`/pos/panel`), Cola de Pedidos & Turno (`/caja/panel`), Cuentas Corrientes (`/caja/cuentas-corrientes`) y Devoluciones (`/caja/devoluciones`). | **Cero exposición** de costos de compra, `ganancia_objetivo_bp`, márgenes, proveedores, backups ni configuración de sistema. Descuentos `> 5%` y reversiones de CC requieren PIN Supervisor (`Argon2id`). El efectivo teórico permanece oculto hasta cerrar turno (**Arqueo Ciego**). |

**Regla de migración (`migrations/0009_*`):**

* Reasignar todas las cuentas existentes con `rol = 'VENDEDOR'` a `rol = 'CAJA'`.
* Restringir el `CHECK` de `usuarios.rol` a `('ADMIN', 'CAJA')`.
* Revocar sesiones activas de las cuentas migradas para forzar re-login con permisos actualizados.
* Preservar intactos todos los pedidos POS y registros históricos asociados.

### 2.2 Alcance de `GET /admin/sistema` en `now` (Decisión `2A`)

* **Incluido en `now`:** Monitor read-only de las 6 invariantes + tabla de variables `ERP_*` sanitizadas + **revocación de sesiones activas** protegida por PIN Supervisor (`Argon2id`).
* **Diferido a `next` (`OQ-NEXT-01`):** CRUD de usuarios `CAJA` y rotación de PIN Supervisor desde la UI.

### 2.3 Casos Límite y Concurrencia en Terminal `CAJA` (Decisión `3A`)

* **Sin turno abierto:** El backend rechaza con `409 Conflict` atómico (sin mutar stock ni caja) cualquier cobro, devolución en efectivo o reversión de CC en efectivo. La UI deshabilita `F4` (Confirmar Cobro) mostrando un CTA directo a **"Abrir Turno"** (`F8`), pero mantiene habilitado el buscador FTS5, el armado de carrito y el envío de Pedidos POS a cola (`F6`).
* **Pedido tomado por otra terminal (`< 600 s`):** El backend rechaza con `409 Conflict` cualquier intento de toma simultánea. La UI bloquea la toma indicando la terminal dueña hasta que el lock venza (`>= 600 s`), momento en que se resalta en coral (`:has()`) y habilita **"Liberar y retomar"**.

### 2.4 Compatibilidad Modern Web Guidance y Tema Dual (Decisión `4A`)

* **Soporte objetivo:** Chromium/Edge/Firefox modernos con fallbacks CSS declarativos (`@supports not (...)`), **cero polyfills JS** y **cero CDNs externos**.
* **Persistencia de tema (`Papel Técnico` / `Plano Nocturno`):** Guardada en `localStorage` por terminal física (permite adaptar cada PC del local a su iluminación ambiente).
* **Validación temprana (`OQ-NEXT-02`):** Ejecutar un smoke test acotado en la PC real del comercio antes de cerrar `ui-blueprint-tokens-shell-y-login`.

### 2.5 Invariantes No Negociables Heredadas de `v1.0.0`

Ningún cambio de UI o refactorización de plantillas puede alterar las 6 invariantes del núcleo:

* **INV-DB-01:** SQLite `>= 3.51.3`, FTS5, `WAL`, `synchronous = FULL`, `foreign_keys = ON` verificados *fail-fast* en arranque.
* **INV-DB-02:** Un único proceso servidor con escritor único serializado (`BEGIN IMMEDIATE`) separado del pool de solo lectura (`PRAGMA query_only = ON`) y respuesta `503` recuperable ante contención.
* **INV-DB-03:** `idempotency_key` (`UNIQUE`) obligatorio en toda operación monetaria (`ventas`, `devoluciones`, `cc_movimientos`, `facturas_compra`, pagos a proveedores).
* **INV-MONEY-01 / INV-MONEY-02:** Cero `f32`/`f64` en dinero, tasas o stock; enteros `i64` (`Centavos`, `BasisPoints`, `MiliUnidades`) + `rust_decimal` con redondeo a la centena **Half-Up (`MidpointAwayFromZero`)**.
* **INV-PERF-01:** Alertas operativas en `< 5 ms` respaldadas por desnormalización transaccional atómica.
* **INV-SEC-01:** RBAC, topes de descuento, sesiones en servidor (`HttpOnly; SameSite=Lax`) y verificación de PIN Supervisor ejecutados siempre en backend con `Argon2id`.

---

## 3. Sistema de Diseño "Blueprint Técnico" & Modern Web Guidance

Todos los estilos se consolidan en `static/app.css` y las piezas reutilizables en `templates/components/macros.html`:

* **Capas CSS:** `@layer reset, tokens, base, layout, components, utilities;` con CSS Nesting nativo.
* **Paleta semántica (`oklch` + `color-mix` + `light-dark`):**
  * **Azul Técnico:** Acción primaria, foco activo y navegación actual.
  * **Esmeralda:** Cuadre exacto (`$ 0,00`), dinero real percibido, `/health` 200 OK.
  * **Ámbar:** Advertencias, ventas devengadas pendientes de cobro, stock negativo permitido, overrides manuales.
  * **Coral:** `409 Conflict`, `422`, locks vencidos (`>= 600 s`), stock crítico, bloqueos de anulación y reversiones.
* **Tipografía offline:** `Poppins` + `IBM Plex Mono` desde `static/fonts/*.woff2`, con `font-variant-numeric: tabular-nums` obligatorio en cifras, códigos y horas.
* **APIs nativas adoptadas:**
  * `<dialog>` + `::backdrop` + `@starting-style` (PIN, Arqueo Ciego con calculadora de billetes, Anulación, Inspector de Backup, Umbrales).
  * **Popover API + CSS Anchor Positioning** (`/health` PRAGMAs, atajos `?`, monitor SSE + Page Visibility, fórmula en cascada) con fallback `@supports not (position-area: bottom)`.
  * **`:has()`** para reactividad declarativa (borde coral en locks vencidos/stock negativo, halo esmeralda al cuadrar en `$ 0,00`, resaltado de overrides).
  * **`<details name="...">` + `interpolate-size`** para acordeones exclusivos.
  * **CSS Subgrid + `@container`** para tarjetas KPI y paneles responsivos.
  * **`content-visibility: auto`** en tablas densas y **`:user-valid` / `:user-invalid`** en formularios.
  * **View Transitions API** para cambio de tema y vistas, respetando `prefers-reduced-motion: reduce`.

---

## 4. Contrato Keyboard-First (Inmune a Lector USB HID)

Centralizado en `static/ui-shortcuts.js` y `static/busqueda-hid.js`, asegurando que ráfagas `< ERP_HID_MAX_INTERVAL_MS` (`65 ms`) nunca disparen atajos ni cierren modales:

* `F2`: Foco inmediato al buscador FTS5 / código exacto.
* `F4`: Confirmar cobro atómico (habilitado solo si saldo = `$ 0,00` y turno abierto).
* `F6`: Enviar carrito como Pedido POS a cola SSE (congela precios sin descontar stock).
* `F8`: Abrir modal de **Arqueo Ciego / Apertura o Cierre de Turno**.
* `F9`: Limpiar carrito activo / abrir modal de confirmación según contexto.
* `Alt + 1..5`: Conmutación directa entre vistas del shell activo.
* `R`: Ejecutar evaluación de estados en `/admin/alertas` (fuera de inputs).
* `?`: Abrir popover de atajos.
* `Esc`: Cerrar modal/popover activo o limpiar búsqueda.

---

## 5. Secuencia de Roadmap (Horizontes Unchained — Decisión `5A`)

### Horizonte `now` — Núcleo Blueprint & Consolidación RBAC

1. **`rbac-solo-admin-y-caja`** *(Sin dependencias)*
   * Migración `0009`: reasignar `VENDEDOR → CAJA`, restringir `CHECK` en `usuarios.rol`, revocar sesiones migradas y preservar pedidos POS históricos.
   * Actualizar extractores RBAC, navegación y escenarios BDD.
   * Mover los prototipos HTML de raíz a `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html` (excluidos de binarios release).
2. **`ui-blueprint-tokens-shell-y-login`** *(Depende de: `rbac-solo-admin-y-caja`)*
   * Reescribir `static/app.css` con `@layer`, tokens `oklch()`/`light-dark()`, retícula Blueprint 24px y utilidades Modern Web Guidance.
   * Actualizar `templates/components/macros.html`, `templates/partials/shell.html` (dos perfiles: `ADMIN` y `CAJA`) y `templates/login.html`.
   * Ejecutar smoke test en la PC real del comercio (`OQ-NEXT-02`).
3. **`ui-blueprint-terminal-cajero`** *(Depende de: `ui-blueprint-tokens-shell-y-login`)*
   * Implementar la Terminal unificada de `CAJA` (`/pos/panel`, `/caja/panel`, `/caja/cuentas-corrientes`, `/caja/devoluciones`) según `docs/design/blueprint-caja.html`.
   * Incluir `<dialog>` nativos, `:has()` en cuadre/locks vencidos, SSE + Page Visibility, manejo `409 Conflict` sin turno y `@media print` (ticket 80mm / A4).
4. **`ui-blueprint-consola-administrador`** *(Depende de: `ui-blueprint-tokens-shell-y-login`)*
   * Implementar la Consola `ADMIN` (`/admin/panel`, `/admin/alertas`, `/admin/backups`, `/admin/codigos` y nueva ruta `GET /admin/sistema`) según `docs/design/blueprint-admin.html`.
   * Incluir revocación de sesiones activas protegida por PIN Supervisor (`Argon2id`).

### Horizonte `next` — Cobertura Total `ADMIN` y Endurecimiento

5. **`ui-blueprint-compras-proveedores-remarcador`** *(Depende de: `ui-blueprint-consola-administrador`)*
   * Migrar `/admin/compras`, `/admin/proveedores`, comparador por Costo Aterrizado y Remarcador Masivo/CSV a la gramática Blueprint Técnico.
6. **`ui-blueprint-wcag-fallbacks-y-limpieza`** *(Depende de: `ui-blueprint-terminal-cajero`, `ui-blueprint-compras-proveedores-remarcador`)*
   * Auditoría WCAG 2.2 AA en ambos temas, verificación de fallbacks declarativos y cierre de deuda visual.

### Horizonte `future` — Extensiones Post-v2.0

7. **`ui-blueprint-impresion-termica-y-telemetria-lan`**
   * Plantillas configurables de ticket térmico 58mm/80mm y monitor en vivo de múltiples terminales `CAJA` conectadas en la LAN dentro de `/admin/sistema`.

---

## 6. Open Questions Diferidas a `next`

| ID | Incógnita Diferida | Owner | Trigger de Resolución |
| :--- | :--- | :--- | :--- |
| **OQ-NEXT-01** | CRUD de usuarios `CAJA` y rotación de PIN Supervisor desde `GET /admin/sistema`. | Product Owner | Antes de iniciar `/spec-propose` de ampliación de `/admin/sistema` en `next`. |
| **OQ-NEXT-02** | Resultado del smoke test de compatibilidad (`light-dark()`, Anchor Positioning, `@starting-style`, `interpolate-size`) en el navegador real de la PC del comercio. | Tech Lead | Antes de cerrar la verificación de `ui-blueprint-tokens-shell-y-login`. |

---

## 7. Criterios de Aceptación y Compuertas de Calidad (Definition of Done)

Cada incremento del roadmap se considera terminado únicamente cuando supera todas las compuertas:

1. **Backend & BDD:** `cargo test` en verde (sobre disco real en `TempDir`) y `cargo clippy --all-targets -- -D warnings` sin advertencias.
2. **Islas JS & Hardware HID:** `node --test tests/js/busqueda-hid.test.js` (y pruebas asociadas de atajos/compras/devoluciones) en verde.
3. **Gobernanza Unchained:** `npx unchained check-invariants`, `npx unchained lint specs-workspace/specs --corpus` y `npx unchained doctor` en verde.
4. **Fidelidad Visual & Offline:** Paridad verificada contra `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`, cero peticiones a dominios externos en Network, contraste WCAG 2.2 AA en ambos temas y `hx-disabled-elt` en toda acción monetaria.