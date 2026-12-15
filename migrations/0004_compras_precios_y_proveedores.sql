-- Migración v4: Compras, formación de precios en cascada, snapshots de anulación y pagos a proveedores

-- 1. Columnas adicionales en facturas_compra
ALTER TABLE facturas_compra ADD COLUMN payload_hash TEXT NOT NULL DEFAULT '';
ALTER TABLE facturas_compra ADD COLUMN anulada_ts INTEGER;
ALTER TABLE facturas_compra ADD COLUMN anulada_por_id INTEGER REFERENCES usuarios(id);
ALTER TABLE facturas_compra ADD COLUMN motivo_anulacion TEXT;

-- 2. Snapshots previos en factura_compra_items para restauración atómica al anular
ALTER TABLE factura_compra_items ADD COLUMN costo_previo_centavos INTEGER NOT NULL DEFAULT 0;
ALTER TABLE factura_compra_items ADD COLUMN precio_previo_centavos INTEGER NOT NULL DEFAULT 0;
ALTER TABLE factura_compra_items ADD COLUMN ultima_compra_prev_ts INTEGER;

-- 3. Idempotencia y vínculo opcional con Caja en proveedor_pagos
ALTER TABLE proveedor_pagos ADD COLUMN idempotency_key TEXT;
ALTER TABLE proveedor_pagos ADD COLUMN payload_hash TEXT NOT NULL DEFAULT '';
ALTER TABLE proveedor_pagos ADD COLUMN caja_movimiento_id INTEGER REFERENCES caja_movimientos(id);

-- 4. Índices de rendimiento e idempotencia
CREATE UNIQUE INDEX IF NOT EXISTS idx_proveedor_pagos_idempotency_key
    ON proveedor_pagos(idempotency_key)
    WHERE idempotency_key IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_venta_items_producto_id
    ON venta_items(producto_id);

CREATE INDEX IF NOT EXISTS idx_factura_compra_items_producto_id
    ON factura_compra_items(producto_id);

CREATE INDEX IF NOT EXISTS idx_facturas_compra_proveedor_estado
    ON facturas_compra(proveedor_id, estado);

CREATE INDEX IF NOT EXISTS idx_proveedor_pagos_factura_id
    ON proveedor_pagos(factura_id);

-- 5. Triggers de integridad
CREATE TRIGGER IF NOT EXISTS trg_factura_compra_items_validar_insert
BEFORE INSERT ON factura_compra_items
FOR EACH ROW
BEGIN
    SELECT CASE
        WHEN NEW.cantidad_bultos <= 0 THEN RAISE(ABORT, 'cantidad_bultos debe ser mayor a cero')
        WHEN NEW.unidades_por_bulto <= 0 THEN RAISE(ABORT, 'unidades_por_bulto debe ser mayor a cero')
        WHEN NEW.costo_neto_centavos < 0 THEN RAISE(ABORT, 'costo_neto_centavos no puede ser negativo')
        WHEN NEW.iva_bp < 0 THEN RAISE(ABORT, 'iva_bp no puede ser negativo')
        WHEN NEW.flete_bp < 0 THEN RAISE(ABORT, 'flete_bp no puede ser negativo')
        WHEN NEW.ganancia_bp < 0 THEN RAISE(ABORT, 'ganancia_bp no puede ser negativo')
        WHEN NEW.precio_final_centavos < 0 THEN RAISE(ABORT, 'precio_final_centavos no puede ser negativo')
    END;
END;

CREATE TRIGGER IF NOT EXISTS trg_proveedor_pagos_validar_insert
BEFORE INSERT ON proveedor_pagos
FOR EACH ROW
BEGIN
    SELECT CASE
        WHEN NEW.monto_centavos <= 0 THEN RAISE(ABORT, 'monto_centavos debe ser mayor a cero')
        WHEN NEW.idempotency_key IS NULL OR length(trim(NEW.idempotency_key)) = 0 THEN RAISE(ABORT, 'idempotency_key es obligatorio en proveedor_pagos')
        WHEN NEW.medio NOT IN ('EFECTIVO', 'TRANSFERENCIA', 'CHEQUE', 'OTRO') THEN RAISE(ABORT, 'medio de pago a proveedor inválido')
    END;
END;
