-- 0012: Catálogo configurable de medios de pago, costos y desglose en ventas

CREATE TABLE IF NOT EXISTS medios_pago (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    codigo TEXT NOT NULL UNIQUE,
    nombre TEXT NOT NULL,
    tipo_base TEXT NOT NULL CHECK (tipo_base IN ('EFECTIVO', 'TARJETA', 'TRANSFERENCIA', 'CUENTA_CORRIENTE')),
    recargo_bp INTEGER NOT NULL DEFAULT 0 CHECK (recargo_bp BETWEEN -10000 AND 30000),
    costo_fijo_centavos INTEGER NOT NULL DEFAULT 0 CHECK (costo_fijo_centavos >= 0),
    cuotas INTEGER CHECK (cuotas IS NULL OR cuotas >= 1),
    requiere_cuenta_transferencia INTEGER NOT NULL DEFAULT 0 CHECK (requiere_cuenta_transferencia IN (0, 1)),
    requiere_cliente INTEGER NOT NULL DEFAULT 0 CHECK (requiere_cliente IN (0, 1)),
    activo INTEGER NOT NULL DEFAULT 1 CHECK (activo IN (0, 1)),
    orden INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_medios_pago_activo_orden ON medios_pago (activo, orden, id);

ALTER TABLE ventas ADD COLUMN subtotal_neto_centavos INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ventas ADD COLUMN recargo_total_centavos INTEGER NOT NULL DEFAULT 0;

ALTER TABLE venta_pagos ADD COLUMN medio_pago_id INTEGER REFERENCES medios_pago(id);
ALTER TABLE venta_pagos ADD COLUMN recargo_bp INTEGER NOT NULL DEFAULT 0;
ALTER TABLE venta_pagos ADD COLUMN costo_fijo_centavos INTEGER NOT NULL DEFAULT 0;
ALTER TABLE venta_pagos ADD COLUMN recargo_centavos INTEGER NOT NULL DEFAULT 0;

UPDATE ventas
SET subtotal_neto_centavos = total_centavos,
    recargo_total_centavos = 0
WHERE subtotal_neto_centavos = 0 AND total_centavos != 0;

INSERT OR IGNORE INTO medios_pago (
    codigo, nombre, tipo_base, recargo_bp, costo_fijo_centavos, cuotas,
    requiere_cuenta_transferencia, requiere_cliente, activo, orden
) VALUES
    ('EFECTIVO', 'Efectivo', 'EFECTIVO', 0, 0, NULL, 0, 0, 1, 10),
    ('DEBITO', 'Tarjeta de Débito', 'TARJETA', 0, 0, 1, 0, 0, 1, 20),
    ('TRANSFERENCIA_QR', 'Transferencia / QR', 'TRANSFERENCIA', 0, 0, NULL, 1, 0, 1, 30),
    ('CREDITO_1', 'Crédito 1 cuota', 'TARJETA', 0, 0, 1, 0, 0, 1, 40),
    ('CREDITO_3', 'Crédito 3 cuotas', 'TARJETA', 0, 0, 3, 0, 0, 1, 50),
    ('CREDITO_6', 'Crédito 6 cuotas', 'TARJETA', 0, 0, 6, 0, 0, 1, 60),
    ('CUENTA_CORRIENTE', 'Cuenta Corriente', 'CUENTA_CORRIENTE', 0, 0, NULL, 0, 1, 1, 70);
