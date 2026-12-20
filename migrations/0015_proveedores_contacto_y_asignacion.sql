-- Migración 0015: Datos de contacto opcionales en proveedores y relación N:M producto_proveedores

ALTER TABLE proveedores ADD COLUMN email TEXT;
ALTER TABLE proveedores ADD COLUMN direccion TEXT;
ALTER TABLE proveedores ADD COLUMN contacto_nombre TEXT;
ALTER TABLE proveedores ADD COLUMN notas TEXT;

CREATE TABLE IF NOT EXISTS producto_proveedores (
    producto_id INTEGER NOT NULL REFERENCES productos(id) ON DELETE CASCADE,
    proveedor_id INTEGER NOT NULL REFERENCES proveedores(id) ON DELETE CASCADE,
    creado_ts INTEGER NOT NULL,
    PRIMARY KEY (producto_id, proveedor_id)
);

CREATE INDEX IF NOT EXISTS idx_producto_proveedores_proveedor_id
    ON producto_proveedores(proveedor_id);
