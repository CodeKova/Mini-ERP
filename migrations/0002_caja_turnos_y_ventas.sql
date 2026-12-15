-- Migración v2: Turnos de Caja, Arqueo Ciego, Ventas, Pagos Combinados y Topes de Descuento

-- 1. Unicidad de turno ABIERTO por usuario
CREATE UNIQUE INDEX IF NOT EXISTS idx_caja_turnos_usuario_abierto
    ON caja_turnos(usuario_id)
    WHERE estado = 'ABIERTO';

-- 2. Topes de descuento configurables por rol y fila semilla en config_comercio
ALTER TABLE config_comercio ADD COLUMN tope_descuento_vendedor_bp INTEGER NOT NULL DEFAULT 0;
ALTER TABLE config_comercio ADD COLUMN tope_descuento_caja_bp INTEGER NOT NULL DEFAULT 500;
ALTER TABLE config_comercio ADD COLUMN tope_descuento_admin_bp INTEGER NOT NULL DEFAULT 10000;

INSERT OR IGNORE INTO config_comercio (
    id,
    razon_social,
    nombre_fantasia,
    leyenda_comprobante,
    actualizado_ts
) VALUES (
    1,
    'Comercio Local',
    'ERP Mini',
    'DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA',
    strftime('%s', 'now')
);

-- 3. Auditoría de descuento, autorización e idempotencia estricta en ventas
ALTER TABLE ventas ADD COLUMN descuento_total_bp INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ventas ADD COLUMN autorizado_por_id INTEGER REFERENCES usuarios(id);
ALTER TABLE ventas ADD COLUMN payload_hash TEXT NOT NULL DEFAULT '';

-- 4. Validación de monto positivo y motivo no vacío en caja_movimientos
CREATE TRIGGER IF NOT EXISTS trg_caja_movimientos_validar_insert
BEFORE INSERT ON caja_movimientos
FOR EACH ROW
BEGIN
    SELECT CASE
        WHEN NEW.monto_centavos <= 0 THEN RAISE(ABORT, 'monto_centavos debe ser mayor a cero')
        WHEN length(trim(NEW.motivo)) = 0 THEN RAISE(ABORT, 'motivo obligatorio')
    END;
END;

CREATE TRIGGER IF NOT EXISTS trg_caja_movimientos_validar_update
BEFORE UPDATE ON caja_movimientos
FOR EACH ROW
BEGIN
    SELECT CASE
        WHEN NEW.monto_centavos <= 0 THEN RAISE(ABORT, 'monto_centavos debe ser mayor a cero')
        WHEN length(trim(NEW.motivo)) = 0 THEN RAISE(ABORT, 'motivo obligatorio')
    END;
END;
