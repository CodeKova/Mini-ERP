# Diseño Técnico: `dashboard-alertas-y-backups`

## 1. Esquema SQLite (`migrations/0008_dashboard_alertas_y_backups.sql`)

### 1.1 Estado de ciclo de vida en `productos`
- Se agrega `productos.estado TEXT NOT NULL DEFAULT 'ACTIVO' CHECK (estado IN ('ACTIVO', 'SIN_ROTACION', 'INACTIVO'))`.
- Backfill inicial: `UPDATE productos SET estado = 'INACTIVO' WHERE activo = 0;`.
- Triggers de sincronización invariante entre `estado` y `activo`:
  - `INACTIVO` ⇔ `activo = 0`.
  - `ACTIVO` / `SIN_ROTACION` ⇔ `activo = 1`.
  - Así, `SIN_ROTACION` mantiene `activo = 1`, sigue siendo vendible en mostrador y visible en `productos_fts` (sin romper `busqueda-fts5-y-teclado-hid`), mientras que `INACTIVO` queda oculto en POS (`activo = 0`).

### 1.2 Umbrales configurables en `config_comercio`
- `dias_sin_rotacion INTEGER NOT NULL DEFAULT 90 CHECK (dias_sin_rotacion > 0)`.
- `desvio_margen_alerta_bp INTEGER NOT NULL DEFAULT 500 CHECK (desvio_margen_alerta_bp >= 0)`.

### 1.3 Auditoría inmutable de backups (`backup_historial`)
Tabla *append-only* con triggers `BEFORE UPDATE` y `BEFORE DELETE` (`RAISE(ABORT, 'backup_historial es inmutable')`):
- `id INTEGER PRIMARY KEY AUTOINCREMENT`
- `creado_ts INTEGER NOT NULL`
- `origen TEXT NOT NULL CHECK (origen IN ('SCHEDULER', 'CLI', 'MANUAL'))`
- `estado TEXT NOT NULL CHECK (estado IN ('OK', 'COPIA_EXTERNA_PENDIENTE', 'FALLIDO'))`
- `ruta_local TEXT`
- `ruta_externa TEXT`
- `tamano_bytes INTEGER NOT NULL DEFAULT 0`
- `ventas_count INTEGER NOT NULL DEFAULT 0`
- `integrity_check_ok INTEGER NOT NULL DEFAULT 0 CHECK (integrity_check_ok IN (0, 1))`
- `foreign_key_check_ok INTEGER NOT NULL DEFAULT 0 CHECK (foreign_key_check_ok IN (0, 1))`
- `duracion_ms INTEGER NOT NULL DEFAULT 0`
- `detalle_error TEXT`
- `usuario_id INTEGER REFERENCES usuarios(id)`

### 1.4 Índices dedicados para presupuesto `< 5 ms` (`INV-PERF-01`)
- `idx_productos_estado_ultima_venta ON productos(estado, ultima_venta_ts)`
- `idx_productos_stock_negativo ON productos(id) WHERE stock_mili < 0`
- `idx_productos_stock_bajo ON productos(id) WHERE activo = 1 AND stock_minimo_mili > 0 AND stock_mili >= 0 AND stock_mili <= stock_minimo_mili`
- `idx_productos_margen_activo ON productos(activo, costo_neto_centavos, precio_venta_centavos, ganancia_objetivo_bp)`
- `idx_ventas_creado_ts ON ventas(creado_ts)`
- `idx_venta_pagos_pendientes ON venta_pagos(venta_id, monto_centavos) WHERE estado_transferencia = 'PENDIENTE'`
- `idx_venta_pagos_venta_medio ON venta_pagos(venta_id, medio, estado_transferencia)`
- `idx_cc_movimientos_creado_ts ON cc_movimientos(creado_ts, tipo, medio, estado_transferencia)`
- `idx_devoluciones_creado_ts ON devoluciones(creado_ts, destino_monetario)`
- `idx_backup_historial_creado_ts ON backup_historial(creado_ts DESC)`

---

## 2. Fórmulas de los 6 Indicadores (`DbReader`)

Todas las consultas corren en `DbReader` (`query_only = ON`) con aritmética entera (`i64`) y `rust_decimal` (`RoundingStrategy::MidpointAwayFromZero`), cero `f32`/`f64`. Ventanas soportadas: `Hoy` (default, desde `00:00:00` local), `Ultimos7Dias` y `MesActual`.

1. **Ventas devengadas (`ventas_devengadas_centavos`):** `COALESCE(SUM(total_centavos), 0)` de `ventas` dentro de la ventana `[desde_ts, hasta_ts]`.
2. **Dinero real percibido (`dinero_real_centavos`):**
   - `+ SUM(vp.monto_centavos)` de `venta_pagos` (ventas en ventana) donde `medio IN ('EFECTIVO', 'TARJETA')` o (`medio = 'TRANSFERENCIA'` AND `estado_transferencia = 'VERIFICADA'`).
   - `+ SUM(cm.monto_centavos)` de `cc_movimientos` en ventana donde `tipo = 'COBRO'` AND (`medio != 'TRANSFERENCIA'` OR `estado_transferencia = 'VERIFICADA'`).
   - `- SUM(cm.monto_centavos)` de `cc_movimientos` en ventana donde `tipo = 'REVERSION'` AND (`medio != 'TRANSFERENCIA'` OR `estado_transferencia = 'VERIFICADA'`).
   - `- SUM(d.monto_centavos)` de `devoluciones` en ventana donde `destino_monetario = 'EFECTIVO_CAJA'`.
3. **Transferencias pendientes (`transferencias_pendientes_centavos`, `transferencias_pendientes_cantidad`):** Suma y conteo de `venta_pagos` y `cc_movimientos` con `medio = 'TRANSFERENCIA'` AND `estado_transferencia = 'PENDIENTE'`.
4. **Margen bruto estimado (`margen_bruto_centavos`):** Para los ítems de `venta_items` en ventana, cálculo exacto en `rust_decimal` de `subtotal_centavos - (costo_unitario_snapshot_centavos * cantidad_mili / 1000)` redondeado con `MidpointAwayFromZero`.
5. **Deuda CC a cobrar (`deuda_cc_centavos`):** `COALESCE(SUM(saldo_pendiente_centavos), 0)` en `cc_boletas` con `estado = 'ABIERTA'`.
6. **Deuda a proveedores (`deuda_proveedores_centavos`):** `COALESCE(SUM(saldo_pendiente_centavos), 0)` en `facturas_compra` con `estado = 'ACTIVA'`.

---

## 3. Panel de Alertas en `< 5 ms` (`INV-PERF-01`)

Consultas indexadas sobre `DbReader` en 4 grupos funcionales + estado operativo de backups:
1. **Stock negativo:** productos con `stock_mili < 0` (vía `idx_productos_stock_negativo`).
2. **Stock bajo:** productos activos con `stock_minimo_mili > 0 AND stock_mili >= 0 AND stock_mili <= stock_minimo_mili` (vía `idx_productos_stock_bajo`). Respeta la regla §15.2: si `stock_minimo_mili = 0`, solo alerta stock negativo.
3. **Sin rotación:** productos en estado `SIN_ROTACION` (vía `idx_productos_estado_ultima_venta`).
4. **Transferencias pendientes y desvío de margen:** transferencias con `estado_transferencia = 'PENDIENTE'` y productos activos con `costo_neto_centavos > 0` y `ganancia_objetivo_bp > 0` cuyo margen real implícito sobre `precio_venta_centavos` esté al menos `desvio_margen_alerta_bp` por debajo de `ganancia_objetivo_bp`.
5. **Estado del último backup:** expone alerta crítica si el último registro en `backup_historial` es `FALLIDO`, o advertencia si es `COPIA_EXTERNA_PENDIENTE`.

---

## 4. Transición Automática de Estados de Productos

Evaluada on-demand (`POST /admin/productos/evaluar-estados`) y en el ciclo diario del scheduler. Dado `ahora_ts` y `corte_ts = ahora_ts - dias_sin_rotacion * 86400`:
- `referencia_venta = COALESCE(ultima_venta_ts, creado_ts)`.
- `referencia_compra = COALESCE(ultima_compra_ts, creado_ts)`.
- **A `SIN_ROTACION`:** producto en `estado = 'ACTIVO'` con `stock_mili > 0` y `referencia_venta <= corte_ts`.
- **A `INACTIVO`:** producto en `estado IN ('ACTIVO', 'SIN_ROTACION')` con `stock_mili <= 0`, `referencia_venta <= corte_ts` y `referencia_compra <= corte_ts` (trigger sincroniza `activo = 0`).
- **Reactivación automática a `ACTIVO` (`activo = 1`):**
  - En `compras_repo.rs` al confirmar factura de compra sobre un producto en `SIN_ROTACION` o `INACTIVO`.
  - En `ventas_repo.rs` al confirmar venta sobre un producto en `SIN_ROTACION`.
- **Reactivación manual:** `POST /admin/productos/{id}/reactivar` (`RequireAdmin`) vuelve `estado = 'ACTIVO'` (`activo = 1`).

---

## 5. Arquitectura Backup 3-2-1 (`VACUUM INTO` sin bloquear `DbWriter`)

### 5.1 Variables de configuración (`src/config.rs`)
- `ERP_BACKUP_DIR` (default `./data/backups`)
- `ERP_BACKUP_EXTERNAL_DIR` (opcional `Option<PathBuf>`)
- `ERP_BACKUP_SCHEDULE_HOUR` (default `3`, rango `0..=23`)
- `ERP_BACKUP_RETENTION_DAILY` (default `7`)
- `ERP_BACKUP_RETENTION_WEEKLY` (default `4`)
- `ERP_BACKUP_RETENTION_MONTHLY` (default `12`)

### 5.2 Flujo transaccional y aislamiento (`BackupCoordinator`)
1. Adquirir exclusión mutua en proceso (`try_lock` en `BackupCoordinator`); si ya hay un backup corriendo, rechazar con error de concurrencia (`409 Conflict` en HTTP).
2. Consultar en `DbReader` el `ventas_count` máximo registrado en backups previos exitosos (`OK` o `COPIA_EXTERNA_PENDIENTE`).
3. Abrir una **conexión SQLite snapshot dedicada de lectura** dentro del mismo proceso OS `erp-mini` (`INV-DB-02`, fuera de `DbWriter` y sin `BEGIN IMMEDIATE` para evitar `cannot VACUUM from within a transaction` y no bloquear ventas de mostrador).
4. Ejecutar `VACUUM INTO ?1` hacia un archivo temporal `<ERP_BACKUP_DIR>/backup_YYYYMMDD_HHMMSS.db.tmp`.
5. Abrir una **conexión SQLite aislada** sobre el `.tmp` y verificar:
   - `PRAGMA integrity_check;` devuelve exactamente `"ok"`.
   - `PRAGMA foreign_key_check;` devuelve 0 filas.
   - `SELECT COUNT(*) FROM ventas;` es `>= ultimo_ventas_count_ok`.
6. Si falla cualquier validación o `VACUUM INTO`: eliminar `.tmp` inmediatamente, registrar fila `FALLIDO` con `detalle_error` en `backup_historial` vía `DbWriter` y retornar error.
7. Si valida OK: renombrar atómicamente `.tmp` → `.db`, aplicar política de retención GFS (`7d / 4s / 12m`) sobre `ERP_BACKUP_DIR` e intentar copia a `ERP_BACKUP_EXTERNAL_DIR` si está configurado.
   - Si `ERP_BACKUP_EXTERNAL_DIR` no está montado/accesible o falla la copia: conservar el backup local válido y registrar `COPIA_EXTERNA_PENDIENTE` en `backup_historial`.
   - Si no hay destino externo configurado o la copia externa tiene éxito: registrar `OK` en `backup_historial`.

---

## 6. Contratos CLI, HTTP y UI (`/professional`)

- **CLI (`src/cli.rs`):** `erp-mini backup [--dir <path>] [--external-dir <path>]` ejecuta la rutina de backup 3-2-1 y devuelve código de salida distinto de `0` si el estado final es `FALLIDO`. `erp-mini serve` inicia una tarea en segundo plano que dispara evaluación de estados y backup diario a `ERP_BACKUP_SCHEDULE_HOUR`.
- **Rutas `RequireAdmin` (`403` para `CAJA` / `VENDEDOR`):**
  - `GET /admin/panel?periodo=hoy|7d|mes` (soporta HTML completo, parcial `HX-Request` y `Accept: application/json`).
  - `GET /admin/alertas` (HTML / JSON con los grupos de alertas y tiempo de medición).
  - `POST /admin/productos/evaluar-estados` (ejecuta transición automática y retorna resumen).
  - `POST /admin/productos/{id}/reactivar` (reactiva producto a `ACTIVO`).
  - `GET /admin/backups` (lista historial y estado 3-2-1).
  - `POST /admin/backups/ejecutar` (dispara backup manual; `409 Conflict` si hay uno en ejecución).
- **UI (`/professional`):** Plantillas `templates/admin/dashboard.html`, `alertas.html` y `backups.html` sobre `base.html` y `static/app.css`, usando tokens `#FECE14`, `#000000`, `#16A34A`, `#D97706`, `#DC2626`, tipografía tabular `.num`, targets `>= 44px`, navegación por teclado y contraste WCAG 2.2 AA, sin JS pesado.
