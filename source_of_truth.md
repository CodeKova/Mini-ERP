# ERP Mini — Source of Truth for Development (`SOURCE_OF_TRUTH.md`)

> **Propósito:** Referencia canónica única para decisiones arquitectónicas, reglas de negocio, modelo de datos, invariantes técnicas y sesiones agénticas en `erp-mini`. Consolida el diseño funcional y técnico en **Rust + Axum + MiniJinja + HTMX + Isla JS Vanilla** y sirve como insumo directo para `specs-workspace/roadmap.md` en **Unchained** (`spec-roadmap`).
> **Estado:** `v0.4-active` (En implementación — Stack Rust + Axum + MiniJinja + HTMX + SQLite ≥ 3.51.3).

---

## 1. Visión, Principios No Negociables y Propuesta de Valor

**ERP Mini** (`erp-mini`) es un sistema de gestión comercial y punto de venta (**monolito local offline-first sobre red LAN**) diseñado para comercios minoristas, ferreterías, almacenes y distribuidoras en Argentina y Latinoamérica que operan en hardware económico (PC servidor y notebooks terminales desde **4 GB de RAM**; 2 GB solo como terminal de caja dedicada con una sola pestaña).

### 1.1 Cuatro Principios No Negociables
1. **Soberanía total y cero muros de pago:** Un único despliegue local autohospedado (binario nativo `erp-mini` compilado en Rust) y una única base de datos SQLite 100 % propiedad del comercio. Usuarios, terminales LAN, rubros y comprobantes ilimitados, sin suscripciones ni dependencia de internet.
2. **Inmutabilidad económica y trazabilidad real:** Ninguna operación confirmada (venta, cobro, compra, ajuste, cierre de caja o devolución) se edita ni se elimina físicamente. Toda corrección ocurre mediante asientos compensatorios auditados (`ledger` *append-only*) y *snapshots* históricos inmutables.
3. **Continuidad de mostrador (la Caja nunca se traba):** Desfasajes de inventario nunca bloquean una venta. Se permite operar con stock negativo (alertado en tiempo real), con flujo 100 % operable por teclado y captura robusta de lectores USB HID.
4. **Claridad operativa sobre sobreingeniería:** Se prioriza cuadrar el dinero real del local y proteger el margen antes que agregar complejidad contable o fiscal. ERP Mini es un **sistema interno no fiscal** con puentes limpios (CSV) hacia facturadores externos y estudios contables.

---

## 2. Arquitectura Técnica y Límites Invariantes

### 2.1 Stack Tecnológico Congelado (Monolito Local Rust + HTMX)
Para lograr latencia mínima, bajo consumo de memoria en notebooks de 4 GB de RAM y durabilidad transaccional estricta en SQLite, se adopta una arquitectura **Monolito Local SSR con Rust + Axum + MiniJinja + HTMX + Isla JS Vanilla**:

| Capa | Decisión Congelada | Justificación Técnica |
| :--- | :--- | :--- |
| **Runtime & Framework** | **Rust (edition 2021) + Tokio + Axum `0.8` + MiniJinja `2`** | Binario único `erp-mini` autocontenido con servidor HTTP SSR, rutas REST/HTML (`/health`, `/login`, `/admin/*`, `/admin/tokens`, `/caja/*`, `/pos/*`, `/api/v1/ingesta/*`, `/mcp`) y subcomandos CLI (`serve`, `reset-admin`, `backup`, `token`) sin runtime externo ni dependencias en el comercio. |
| **Frontend / Interactividad** | **HTMX `2.0.4` local (`/static/htmx.min.js`, sin CDN) + Isla JS Vanilla** | Las vistas generales y paneles renderizan en servidor (MiniJinja + HTMX) con JS mínimo. La Isla JS Vanilla se reserva para: mostrador POS/Caja operable por teclado, captura global de escáner USB HID, cálculo local de vuelto/cuotas, *heartbeat* de bloqueo de pedidos y grilla de compras con `localStorage`. |
| **Validación & Contratos** | **Extractores tipados Axum + dominio en Rust (`thiserror`)** | Validación estricta en backend de tipos, permisos RBAC, topes y estados; el servidor nunca confía en cálculos ni estados del navegador. |
| **Base de Datos** | **SQLite ≥ 3.51.3** (parche *WAL-reset* 2026) vía **`rusqlite` (`bundled`) + `r2d2_sqlite`** | Un solo archivo portable, FTS5 nativo (`tokenize='trigram'`), ~853 MB proyectados tras 5 años. Escritor único serializado separado de un pool de solo lectura. |
| **Red LAN & Tiempo Real** | **HTTPS + HTTP/2 local** (Caddy `tls internal` o `mkcert`) o **SSE acotado** | Eventos SSE desde Axum. Con TLS local se evita el límite de 6 conexiones HTTP/1.1 por origen; sin TLS, SSE se restringe solo a Caja/Pedidos usando `Page Visibility API`. |
| **Impresión** | **Híbrida: Servidor ESC/POS (`TcpStream` TCP 9100 / cola raw desde Rust) + HTML A4 (`@media print`)** | Tickets 58/80 mm enviados directo desde el backend sin diálogo del navegador, con corte parcial `GS V` entre ORIGINAL/DUPLICADO y apertura de cajón `ESC p`. Hojas A4 vía `@media print` en vistas HTML dedicadas. |

### 2.2 Invariantes Arquitectónicas y de Confiabilidad (Obligatorias desde Día 1)
* **`INV-DB-01` (Durabilidad sin UPS):** `PRAGMA journal_mode = WAL;`, **`PRAGMA synchronous = FULL;`** y `PRAGMA foreign_keys = ON;` verificados *fail-fast* en cada arranque junto con `sqlite_version() >= 3.51.3` y `ENABLE_FTS5` (prohibido `NORMAL` en operaciones monetarias; desgaste estimado ~13,7 GB/año = 0,034 % de un SSD económico de 40 TBW).
* **`INV-DB-02` (Escritor único serializado y proceso único):** El binario `erp-mini` corre estrictamente como **un único proceso OS** contra el archivo `.db`. Toda escritura SQLite corre por un **actor escritor único serializado (`DbWriter`)** sobre una conexión dedicada con transacciones `BEGIN IMMEDIATE` y `busy_timeout` configurable (`ERP_BUSY_TIMEOUT_MS`, default `5000`), separado del pool de solo lectura (`DbReader`, `r2d2` con `PRAGMA query_only = ON`). Ante contención que supere el timeout, devuelve `DbError::WriterBusyTimeout` mapeado a HTTP `503`.
* **`INV-DB-03` (Idempotencia monetaria y de ingesta):** Toda venta, cobro CC, devolución, carga de factura, remarcación o lote de ingesta (`ingesta_lotes`) exige una clave cliente `idempotency_key` (UUIDv4) con índice `UNIQUE` en SQLite (y `payload_hash` SHA-256 en operaciones por lote) para impedir duplicaciones ante microcortes Wi-Fi o reintentos.
* **`INV-MONEY-01` (Aritmética entera exacta):** Prohibido usar `float`, `f32` o `f64` para dinero, tasas o stock.
  * Montos en **centavos** (`Centavos(i64)`).
  * Porcentajes en **basis points** (`BasisPoints(i64)`, donde `2100 = 21,00 %`).
  * Cantidades y stock en **mili-unidades** (`MiliUnidades(i64)`, donde `1000 = 1,000` unidad/kg/m) para soportar venta fraccionada y compra por bulto sin migrar esquema.
  * Cálculos multiplicativos intermedios ejecutados exclusivamente con aritmética entera chequeada y **`rust_decimal`** (`checked_mul`/`checked_div`).
* **`INV-MONEY-02` (Redondeo tradicional Half-Up):** Todo redondeo de precios de venta a la centena más cercana debe usar explícitamente **`RoundingStrategy::MidpointAwayFromZero`** (`4850 → 4900`, nunca redondeo bancario).
* **`INV-PERF-01` (Desnormalización transaccional y presupuesto de cliente):** `productos.ultima_venta_ts`, `productos.ultima_compra_ts` y `saldo_pendiente_centavos` (en boletas CC y facturas de proveedores) se actualizan atómicamente dentro de cada transacción para mantener Dashboard y Alertas en `< 5 ms`. En el cliente se evita JS pesado para cuidar notebooks de 4 GB de RAM.
* **`INV-SEC-01` (Validación en backend y RBAC):** Todo permiso de rol (`ADMIN`, `CAJA`; el rol legado `VENDEDOR` se consolida en `CAJA` vía migración `0009` — ver [UI.md](UI.md)), tope de descuento, `PIN` de supervisor y transición de estado se valida en el servidor con *timestamp* del servidor. Contraseñas y PIN hasheados con **Argon2id** (`argon2`), sesiones en tabla `sesiones` (token SHA-256) emitidas en cookies `HttpOnly`, `SameSite=Lax` (con `Secure` gobernado por `ERP_COOKIE_SECURE`), y API tokens revocables por usuario `ADMIN` (`Authorization: Bearer`, hash SHA-256 en `api_tokens`, revocados también por `erp-mini reset-admin`) para clientes locales automatizados.

---

## 3. Reglas de Negocio Congeladas (Resolución de §15 y Auditoría)

### 3.1 Formación de Precios y Compras (§9, §10, §15.1, §15.4)
* **Fórmula única de precio (Cascada Multiplicativa):**
  $$P_{\text{calc}} = C_{\text{neto}} \times (1 + \text{Flete}) \times (1 + \text{Ganancia}) \times (1 + \text{IVA})$$
  Cada tasa (`iva_bp`, `flete_bp`, `ganancia_bp`) se persiste por separado en `factura_compra_items` para auditoría y exportación contable, aplicando redondeo Half-Up a la centena en `precio_final_centavos`.
* **Ganancia objetivo (§15.4):** `productos.ganancia_objetivo_bp` se inicializa al alta, es editable en Detalle Avanzado y tiene prioridad sobre el encabezado de futuras facturas (con indicador visual). Sirve como referencia para alertas de variación de costos.
* **Comparador de Proveedores (§10.1):** Ordena por **costo aterrizado real** (`costo_neto + flete + IVA`), corrigiendo la omisión del flete de la v0.1.
* **Cabecera de Facturas de Compra (§9.1):** Obligatorio registrar `tipo_comp` (`A`, `B`, `C`, `REMITO`), `nro_comp` con restricción `UNIQUE(proveedor_id, tipo_comp, nro_comp)` para evitar duplicados, y `percepciones_centavos` separado del costo unitario del producto.
* **Anulación integral de facturas (§9.5):** Bloqueada si existe alguna venta posterior de los artículos **o si la factura ya tiene pagos parciales/totales imputados en Proveedores**.
* **Sin borradores en DB (§9.4):** La Isla JS de compras persiste el estado transitorio en `localStorage` con aviso `beforeunload` y lo limpia solo tras recibir confirmación de `COMMIT` exitoso desde el servidor.

### 3.2 Turnos de Caja, Pagos Mixtos, Transferencias y Devoluciones (§5, §6, §7, §8)
* **Turnos de Caja y Arqueo Ciego:** No se puede cobrar sin un `caja_turno` abierto (con `fondo_inicial_centavos`). Todo retiro/egreso de efectivo registra motivo obligatorio y usuario. Al cerrar, el operador ingresa el conteo físico **sin ver el saldo teórico** (`fondo_inicial + ventas_efectivo + cobros_cc_efectivo - devoluciones_efectivo - retiros`); al confirmar, se sella el cierre inmutable y se expone la diferencia a Admin.
* **Pagos Combinados (`venta_pagos` 1:N) y Medios de Pago con Costos:** Una venta puede cobrarse con 1 o N medios cuya suma iguala el total. Los medios se configuran desde el catálogo `medios_pago` (por `ADMIN`), admitiendo opcionalmente recargo/descuento porcentual (`recargo_bp` en `BasisPoints`) y/o costo fijo (`costo_fijo_centavos`), calculados en backend con `i64` + `rust_decimal` (`MidpointAwayFromZero`), sumados al **Total a cobrar** y desglosados en la venta y el comprobante.
* **Tarjetas y cumplimiento legal (§15.7):** `tasa_bp INTEGER NULL` (`NULL` = cuotas no ofrecidas; `0` = sin interés). **1 cuota se fija en `0 %` por defecto** con advertencia legal explícita (Ley 25.065 Art. 37 inc. c y Res. 51/2017).
* **Mostrador POS Directo (`F4`), Cola POS (`F6`) y Regla `$ 0`:** Desde `/pos/panel`, el cajero opera sin cambiar de módulo (edición en vivo de cantidades con precio unitario bloqueado, selección rápida de medio de pago y apertura/cierre de turno en `<dialog>`). `Confirmar Cobro (F4)` confirma la venta atómica directa sin enviarla a la cola de Caja (`Enviar a Cola F6` queda como acción secundaria). Se bloquea cualquier cobro con carrito vacío, total `<= $ 0` o artículo con precio `<= $ 0`.
* **Visualización Humana en UI:** En toda la interfaz de usuario se prohíbe exponer `Mili-unidad`, `centavos`/`ctvs` o `Basis Points`. Se muestran **Unidades enteras (`UN`)** para productos no fraccionables, **gramos (`g`)** para productos por peso (`permite_fraccion = 1`, precio `$/kg`, aprovechando `1 MiliUnidad = 1 g`), **Pesos ARS (`$`)** y **porcentajes (`%`)**.
* **Control anti-estafas en Transferencias:** Todo cobro por transferencia registra `cuenta_destino_id` (ej. Mercado Pago, Banco), estado `VERIFICADA` / `PENDIENTE` y `referencia_corta` opcional.
* **Descuentos/Recargos en mostrador:** Permitidos por ítem o total respetando un tope porcentual por rol; superar el tope exige autorización rápida con **PIN de supervisor** validado en el servidor.
* **Devoluciones y Anulaciones con efecto financiero:** Se reemplaza el ajuste manual de stock por `devoluciones` (Nota de Crédito Interna vinculada a la venta original o autorizada por Admin), con destino monetario explícito: reintegro de efectivo contra el turno abierto, reducción de saldo en boleta CC o imputación directa en cambio.
* **Bloqueos en Pedidos POS → Caja (§5.5):** Al pasar un pedido a `EN_PROCESO`, se guarda `terminal_lock_id` y `locked_at` (actualizado por *heartbeat* liviano desde la Isla JS). Tras 10 minutos sin actividad, cualquier Caja/Admin puede ejecutar **"Liberar y retomar"**.

### 3.3 Cuentas Corrientes, Stock, Alertas y Comprobantes (§7, §8, §11, §12)
* **Ledger compensatorio CC (§15.9):** Prohibido `UPDATE`/`DELETE` en cobros. Un pago erróneo se corrige mediante un asiento `REVERSION` (solo Admin / PIN supervisor) que reabre atómicamente la boleta y marca como `ANULADO` cualquier comprobante de cancelación emitido previamente.
* **Alertas de Stock (§15.2):** Dispara cuando `stock <= stock_minimo` (si `stock_minimo = 0`, solo alerta stock negativo).
* **Comprobantes (§12, §15.5, §15.8, §15.12):** Tabla `config_comercio` copiada como *snapshot* en cada comprobante, con leyenda obligatoria `"DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA"`. Tipos diferenciados: `VENTA_CAJA`, `VENTA_CC_BOLETA` (impresión opcional con firma), `CANCELACION_CC` y `DEVOLUCION`.
* **Recuperación sin internet (§15.10):** Reseteo de contraseñas desde Admin y subcomando CLI local `erp-mini reset-admin --username <usuario> --password <clave>` ejecutable solo en el servidor físico (revoca sesiones previas del usuario).

---

## 4. Modelo de Datos Fundacional (Esquema SQLite v1)

Para evitar migraciones destructivas post-lanzamiento, el esquema v1 ([migrations/0001_init.sql](migrations/0001_init.sql)) incluye desde el inicio:
* **Seguridad y Configuración:** `usuarios`, `sesiones`, `api_tokens`, `config_comercio`, `medios_pago`, `tarjetas_tasas`, `cuentas_transferencia`.
* **Catálogo e Inventario:** `categorias` (rubro/marca), `productos` (con `stock_mili`, `unidad_medida`, `permite_fraccion`, `ganancia_objetivo_bp`, `ultima_venta_ts`, `ultima_compra_ts`), `producto_codigos` (SKU interno + múltiples EAN-13), `productos_fts` (FTS5 trigram), `stock_movimientos`, `ingesta_lotes` (auditoría *append-only* de lotes de ingesta).
* **Operación Comercial:** `pedidos` (`terminal_lock_id`, `locked_at`), `pedido_items`, `caja_turnos`, `caja_movimientos`, `ventas` (`idempotency_key`, `requiere_factura_fiscal`, `nro_comprobante_fiscal`), `venta_items` (con `costo_unitario_snapshot_centavos`), `venta_pagos`, `devoluciones`, `comprobantes`.
* **Cuentas Corrientes y Compras:** `clientes`, `cc_boletas` (`saldo_pendiente_centavos`), `cc_movimientos` (ledger `COBRO`/`REVERSION`), `proveedores`, `facturas_compra` (`tipo_comp`, `nro_comp`, `percepciones_centavos`, `saldo_pendiente_centavos`), `factura_compra_items` (`unidades_por_bulto`), `proveedor_pagos`.

---

## 5. Operación en Producción, Backups y Despliegue LAN

* **Servidor y Proceso:** Despliegue del binario `erp-mini serve` ejecutado como servicio único del sistema operativo (`systemd` en Linux o NSSM/Windows Service en Windows) y **1 solo proceso** contra la base `.db`. Servidor cableado por Ethernet con **reserva DHCP por MAC** (IP fija en el router) y **UPS 650–850 VA**.
* **Backups 3-2-1 automatizados (§15.11):**
  1. Generación consistente vía `VACUUM INTO 'ruta_temp/backup_YYYYMMDD_HHMM.db'` (nunca `cp`/`rsync` en vivo sobre WAL).
  2. Validación automática en conexión aislada: `PRAGMA integrity_check;` + `PRAGMA foreign_key_check;` + verificación de conteo no decreciente de ventas.
  3. Copia fuera del servidor (USB rotativo y/o nube cifrada; prohibido alojar la `.db` viva en carpetas Google Drive/OneDrive). Retención: 7 diarios, 4 semanales, 12 mensuales.
  4. Restauración segura: detener servicio `erp-mini` → mover `.db`, `.db-wal` y `.db-shm` juntos → copiar `.db` limpio → iniciar servicio y validar.

---

## 6. Roadmap Semilla para Unchained (`now` / `next` / `future`)

Esta sección sirve de insumo para `specs-workspace/roadmap.md` y planifica los cambios por Tier de riesgo.

### `now` (Incremento Activo)
1. **`core-bootstrap-sqlite` (Tier 3 — Completado y archivado `2026-12-15`):** Monolito Rust + Axum + MiniJinja + HTMX local, dominio monetario entero/Half-Up (`rust_decimal`), SQLite >= 3.51.3 (`WAL` + `synchronous = FULL`), escritor único serializado (`BEGIN IMMEDIATE`) separado del pool `query_only = ON`, esquema fundacional v1, migración idempotente, RBAC con Argon2id y CLI `erp-mini reset-admin`.
2. **`caja-turnos-y-ventas` (Tier 3):** Apertura/cierre de turno con arqueo ciego, retiros de efectivo, ventas atómicas con `idempotency_key`, pagos combinados (`venta_pagos`), control de transferencias (`VERIFICADA`/`PENDIENTE`), descuentos con PIN supervisor y descuentos de stock con permiso de negativo.
3. **`pedidos-pos-a-caja` (Tier 2):** Flujo POS → Caja con toma atómica, `terminal_lock_id` + `locked_at` (*heartbeat* en Isla JS), SSE acotado con `Page Visibility API` y liberación explícita tras inactividad de 10 min.
4. **`compras-precios-y-proveedores` (Tier 3):** Carga de facturas con Isla JS + `localStorage` + `beforeunload`, `UNIQUE(proveedor_id, tipo_comp, nro_comp)`, percepciones separadas, fórmula en cascada con redondeo Half-Up, bloqueo de anulación con pagos imputados y comparador de proveedores con Flete incluido.
5. **`cuentas-corrientes-y-devoluciones` (Tier 3):** Ledger inmutable de CC (`COBRO`/`REVERSION`), anulación automática de comprobantes de cancelación al revertir y circuito de `devoluciones` con efecto financiero en Caja o CC.

### `next` (Próximo Incremento — Alcance Acotado con `Open Questions`)
1. **`busqueda-fts5-y-teclado-hid` (Tier 2):** Tabla virtual FTS5 trigram sin tildes, múltiples códigos (`producto_codigos`), atajos fijos (`F2`, `F4`, `F9`, `Esc`) y captura global de escáner USB HID.
   * *Open Question:* ¿Cuál es el umbral exacto de milisegundos entre teclas para distinguir escáner HID de tipeo humano en notebooks lentas? (`owner: Tech Lead`, `trigger: Antes de promover a now`).
2. **`impresion-hibrida-escpos-a4` (Tier 3):** Adaptador ESC/POS en Rust (`TcpStream` TCP 9100 / cola raw) con corte parcial `GS V` entre ORIGINAL/DUPLICADO y pulso de cajón `ESC p`, más vistas HTML A4 `@media print`.
   * *Open Question:* ¿Qué modelos concretos de impresoras térmicas 58/80 mm (Epson, Hasar, genéricas) se usarán en el piloto para validar tablas de caracteres CP858/CP1252? (`owner: Operaciones / Producto`, `trigger: Antes de iniciar pruebas de integración`).
3. **`remarcador-masivo-y-csv` (Tier 2):** Categorización (rubros/marcas), remarcador masivo porcentual con vista previa/auditoría e importación/exportación CSV (catálogo + puente para contador).
   * *Open Question:* ¿Qué columnas exactas requiere el estudio contable piloto en el CSV de ventas y compras? (`owner: Producto`, `trigger: Antes de promover a now`).
4. **`dashboard-alertas-y-backups` (Tier 2):** Panel de 6 indicadores (ventas devengadas vs. dinero real), alertas en `< 5 ms` (`ultima_venta_ts`), transición automática de estados de productos y rutina automatizada `VACUUM INTO` + `integrity_check`.
   * *Open Question:* ¿Cuál será el destino externo por defecto del backup 3-2-1 en el local piloto (pendrive USB montado vs. carpeta sincronizada externa)? (`owner: Operaciones`, `trigger: Previo a despliegue piloto`).

### `future` (Posibilidades Futuras — Solo Intención, Prohibido Especificar `.feature`)
* Listas de precios diferenciadas (ej. Mostrador / Gremio / Mayorista) sobre el catálogo base.
* Constancia opcional de entrega parcial en Cuentas Corrientes y exportación de resúmenes por WhatsApp/PDF.
* Módulo opcional y desacoplado de facturación electrónica (ARCA WSFEv1) en caso de que el comercio decida abandonar su facturador externo.

### Evolución v2.0 — UI "Blueprint Técnico" y RBAC `ADMIN`/`CAJA`

El detalle de esta evolución vive en [UI.md](UI.md) y [specs-workspace/roadmap.md](specs-workspace/roadmap.md):

* **`now`:** `rbac-solo-admin-y-caja`, `ui-blueprint-tokens-shell-y-login`, `ui-blueprint-terminal-cajero`, `ui-blueprint-consola-administrador`.
* **`next`:** `ui-blueprint-compras-proveedores-remarcador`, `ui-blueprint-wcag-fallbacks-y-limpieza`, `admin-sistema-usuarios-caja-y-pin`.
* **`future`:** `ui-blueprint-impresion-termica-y-telemetria-lan`.

### Evolución v3.0 — Mostrador POS Operativo, Reactividad HTMX y Catálogo Vivo

El detalle funcional, UX y técnico de esta evolución vive en [POS_OPERATIVO_V3.md](POS_OPERATIVO_V3.md) y [specs-workspace/roadmap.md](specs-workspace/roadmap.md):

* **`now`:** `ux-reactividad-htmx-y-unidades-humanas`, `medios-pago-costos-configurables`, `pos-mostrador-operativo-y-cobro-directo`, `admin-catalogo-codigos-tiempo-real`.
* **`next`:** `pos-codigos-balanza-ean13`, `pos-atajos-cliente-rapido-y-ticket-postcobro`.

### `Non-Goals` (Explícitamente Descartado — Evitar Sobreingeniería)
* Emisión fiscal directa ARCA (WSFEv1/WSAA/CAEA/RG 5614/AGIP 169) o controladores fiscales en v1.
* Contabilidad de partida doble completa, liquidación de sueldos o MRP/producción.
* Integraciones API directas con bancos/Open Finance/POSNET o sincronización con e-commerce (Mercado Libre / Tiendanube).
* Arquitectura multi-sucursal distribuida, microservicios, despliegue cloud/serverless, Docker/Kubernetes o motores experimentales (Limbo/Turso).
* Impresión térmica directa ESC/POS desde el backend (TCP 9100 / cola raw, corte parcial `GS V`, pulso de cajón `ESC p`): fuera de alcance; las vistas HTML `@media print` (ticket 80mm / A4 vía diálogo del navegador) quedan habilitadas desde `ui-blueprint-terminal-cajero`.
