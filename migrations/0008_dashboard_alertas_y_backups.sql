-- Migración v8: Dashboard gerencial, alertas < 5 ms, estados de producto y backups 3-2-1

-- 1. Ciclo de vida de productos sincronizado con `activo`
ALTER TABLE productos
    ADD COLUMN estado TEXT NOT NULL DEFAULT 'ACTIVO'
    CHECK (estado IN ('ACTIVO', 'SIN_ROTACION', 'INACTIVO'));

UPDATE productos
SET estado = 'INACTIVO'
WHERE activo = 0;

CREATE TRIGGER IF NOT EXISTS trg_productos_sync_estado_insert_inactivo
AFTER INSERT ON productos
WHEN NEW.activo = 0 AND NEW.estado != 'INACTIVO'
BEGIN
    UPDATE productos SET estado = 'INACTIVO' WHERE id = NEW.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_productos_sync_activo_insert_inactivo
AFTER INSERT ON productos
WHEN NEW.estado = 'INACTIVO' AND NEW.activo != 0
BEGIN
    UPDATE productos SET activo = 0 WHERE id = NEW.id;
END;

CREATE TRIGGER IF NOT EXISTS trg_productos_sync_estado_update
AFTER UPDATE OF estado ON productos
BEGIN
    UPDATE productos SET activo = 0 WHERE id = NEW.id AND NEW.estado = 'INACTIVO' AND activo != 0;
    UPDATE productos SET activo = 1 WHERE id = NEW.id AND NEW.estado != 'INACTIVO' AND activo != 1;
END;

CREATE TRIGGER IF NOT EXISTS trg_productos_sync_activo_update
AFTER UPDATE OF activo ON productos
BEGIN
    UPDATE productos SET estado = 'INACTIVO' WHERE id = NEW.id AND NEW.activo = 0 AND estado != 'INACTIVO';
    UPDATE productos SET estado = 'ACTIVO' WHERE id = NEW.id AND NEW.activo = 1 AND estado = 'INACTIVO';
END;

-- 2. Umbrales configurables en config_comercio
ALTER TABLE config_comercio
    ADD COLUMN dias_sin_rotacion INTEGER NOT NULL DEFAULT 90
    CHECK (dias_sin_rotacion > 0);

ALTER TABLE config_comercio
    ADD COLUMN desvio_margen_alerta_bp INTEGER NOT NULL DEFAULT 500
    CHECK (desvio_margen_alerta_bp >= 0);

-- 3. Auditoría inmutable append-only de backups 3-2-1
CREATE TABLE IF NOT EXISTS backup_historial (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    creado_ts INTEGER NOT NULL,
    origen TEXT NOT NULL CHECK (origen IN ('SCHEDULER', 'CLI', 'MANUAL')),
    estado TEXT NOT NULL CHECK (estado IN ('OK', 'COPIA_EXTERNA_PENDIENTE', 'FALLIDO')),
    ruta_local TEXT,
    ruta_externa TEXT,
    tamano_bytes INTEGER NOT NULL DEFAULT 0,
    ventas_count INTEGER NOT NULL DEFAULT 0,
    integrity_check_ok INTEGER NOT NULL DEFAULT 0 CHECK (integrity_check_ok IN (0, 1)),
    foreign_key_check_ok INTEGER NOT NULL DEFAULT 0 CHECK (foreign_key_check_ok IN (0, 1)),
    duracion_ms INTEGER NOT NULL DEFAULT 0,
    detalle_error TEXT,
    usuario_id INTEGER REFERENCES usuarios(id)
);

CREATE TRIGGER IF NOT EXISTS trg_backup_historial_no_update
BEFORE UPDATE ON backup_historial
BEGIN
    SELECT RAISE(ABORT, 'backup_historial es inmutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_backup_historial_no_delete
BEFORE DELETE ON backup_historial
BEGIN
    SELECT RAISE(ABORT, 'backup_historial es inmutable');
END;

-- 4. Índices dedicados para presupuesto < 5 ms (INV-PERF-01)
CREATE INDEX IF NOT EXISTS idx_productos_estado_ultima_venta
    ON productos(estado, ultima_venta_ts);

CREATE INDEX IF NOT EXISTS idx_productos_stock_negativo
    ON productos(id)
    WHERE stock_mili < 0;

CREATE INDEX IF NOT EXISTS idx_productos_stock_bajo
    ON productos(id)
    WHERE activo = 1 AND stock_minimo_mili > 0 AND stock_mili >= 0 AND stock_mili <= stock_minimo_mili;

CREATE INDEX IF NOT EXISTS idx_productos_margen_activo
    ON productos(activo, costo_neto_centavos, precio_venta_centavos, ganancia_objetivo_bp);

CREATE INDEX IF NOT EXISTS idx_ventas_creado_ts
    ON ventas(creado_ts);

CREATE INDEX IF NOT EXISTS idx_venta_pagos_pendientes
    ON venta_pagos(venta_id, monto_centavos)
    WHERE estado_transferencia = 'PENDIENTE';

CREATE INDEX IF NOT EXISTS idx_venta_pagos_venta_medio
    ON venta_pagos(venta_id, medio, estado_transferencia);

CREATE INDEX IF NOT EXISTS idx_cc_movimientos_creado_ts
    ON cc_movimientos(creado_ts, tipo, medio, estado_transferencia);

CREATE INDEX IF NOT EXISTS idx_devoluciones_creado_ts
    ON devoluciones(creado_ts, destino_monetario);

CREATE INDEX IF NOT EXISTS idx_backup_historial_creado_ts
    ON backup_historial(creado_ts DESC);
