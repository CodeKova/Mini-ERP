-- Migración v5: Cuentas Corrientes (Ledger inmutable) y Devoluciones / Cambios

ALTER TABLE cc_movimientos ADD COLUMN medio TEXT NOT NULL DEFAULT 'EFECTIVO' CHECK (medio IN ('EFECTIVO', 'TRANSFERENCIA', 'TARJETA'));
ALTER TABLE cc_movimientos ADD COLUMN cuenta_destino_id INTEGER REFERENCES cuentas_transferencia(id);
ALTER TABLE cc_movimientos ADD COLUMN estado_transferencia TEXT CHECK (estado_transferencia IN ('VERIFICADA', 'PENDIENTE'));
ALTER TABLE cc_movimientos ADD COLUMN referencia_corta TEXT;
ALTER TABLE cc_movimientos ADD COLUMN motivo TEXT;
ALTER TABLE cc_movimientos ADD COLUMN payload_hash TEXT NOT NULL DEFAULT '';

ALTER TABLE devoluciones ADD COLUMN payload_hash TEXT NOT NULL DEFAULT '';
ALTER TABLE devoluciones ADD COLUMN boleta_id INTEGER REFERENCES cc_boletas(id);
ALTER TABLE devoluciones ADD COLUMN venta_cambio_id INTEGER REFERENCES ventas(id);

CREATE TABLE IF NOT EXISTS devolucion_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    devolucion_id INTEGER NOT NULL REFERENCES devoluciones(id) ON DELETE CASCADE,
    producto_id INTEGER NOT NULL REFERENCES productos(id),
    cantidad_mili INTEGER NOT NULL,
    precio_unitario_centavos INTEGER NOT NULL,
    subtotal_centavos INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cc_boletas_cliente_estado
    ON cc_boletas(cliente_id, estado);

CREATE UNIQUE INDEX IF NOT EXISTS idx_cc_boletas_venta_unique
    ON cc_boletas(venta_id);

CREATE INDEX IF NOT EXISTS idx_cc_movimientos_boleta_id
    ON cc_movimientos(boleta_id);

CREATE UNIQUE INDEX IF NOT EXISTS idx_cc_movimientos_reversion_unica
    ON cc_movimientos(referencia_movimiento_id)
    WHERE tipo = 'REVERSION' AND referencia_movimiento_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_devoluciones_venta_id
    ON devoluciones(venta_id);

CREATE INDEX IF NOT EXISTS idx_devolucion_items_devolucion_id
    ON devolucion_items(devolucion_id);

CREATE INDEX IF NOT EXISTS idx_comprobantes_tipo_ref
    ON comprobantes(tipo, referencia_id);

-- Triggers de integridad e inmutabilidad del Ledger CC
CREATE TRIGGER IF NOT EXISTS trg_cc_movimientos_no_update
BEFORE UPDATE ON cc_movimientos
BEGIN
    SELECT RAISE(ABORT, 'cc_movimientos es inmutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_cc_movimientos_no_delete
BEFORE DELETE ON cc_movimientos
BEGIN
    SELECT RAISE(ABORT, 'cc_movimientos es inmutable');
END;

CREATE TRIGGER IF NOT EXISTS trg_cc_movimientos_validar_insert
BEFORE INSERT ON cc_movimientos
BEGIN
    SELECT CASE
        WHEN NEW.monto_centavos <= 0 THEN RAISE(ABORT, 'monto_centavos debe ser mayor a cero')
        WHEN length(trim(NEW.idempotency_key)) = 0 THEN RAISE(ABORT, 'idempotency_key es obligatorio')
        WHEN NEW.medio NOT IN ('EFECTIVO', 'TRANSFERENCIA', 'TARJETA') THEN RAISE(ABORT, 'medio de cobro inválido')
        WHEN NEW.tipo = 'REVERSION' AND (
            NEW.referencia_movimiento_id IS NULL
            OR NEW.autorizado_por_id IS NULL
            OR NEW.motivo IS NULL
            OR length(trim(NEW.motivo)) = 0
        ) THEN RAISE(ABORT, 'REVERSION exige referencia_movimiento_id, autorizado_por_id y motivo')
    END;
END;

CREATE TRIGGER IF NOT EXISTS trg_cc_boletas_no_negativo
BEFORE UPDATE ON cc_boletas
WHEN NEW.saldo_pendiente_centavos < 0
BEGIN
    SELECT RAISE(ABORT, 'saldo_pendiente_centavos no puede ser negativo');
END;

CREATE TRIGGER IF NOT EXISTS trg_devolucion_items_validar_insert
BEFORE INSERT ON devolucion_items
BEGIN
    SELECT CASE
        WHEN NEW.cantidad_mili <= 0 THEN RAISE(ABORT, 'cantidad_mili debe ser mayor a cero')
        WHEN NEW.precio_unitario_centavos < 0 THEN RAISE(ABORT, 'precio_unitario_centavos no puede ser negativo')
        WHEN NEW.subtotal_centavos < 0 THEN RAISE(ABORT, 'subtotal_centavos no puede ser negativo')
    END;
END;
