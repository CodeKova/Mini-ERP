-- Migración v7: Rubro/Marca en productos, triggers de integridad y auditoría inmutable de remarcaciones

ALTER TABLE productos ADD COLUMN marca_id INTEGER REFERENCES categorias(id);

CREATE INDEX IF NOT EXISTS idx_categorias_tipo ON categorias(tipo);
CREATE INDEX IF NOT EXISTS idx_productos_categoria_id ON productos(categoria_id);
CREATE INDEX IF NOT EXISTS idx_productos_marca_id ON productos(marca_id);

CREATE TRIGGER IF NOT EXISTS trg_productos_validar_categorias_insert
BEFORE INSERT ON productos
BEGIN
    SELECT RAISE(ABORT, 'categoria_id debe referenciar una categoría de tipo RUBRO')
    WHERE NEW.categoria_id IS NOT NULL
      AND NOT EXISTS (
          SELECT 1 FROM categorias WHERE id = NEW.categoria_id AND tipo = 'RUBRO'
      );

    SELECT RAISE(ABORT, 'marca_id debe referenciar una categoría de tipo MARCA')
    WHERE NEW.marca_id IS NOT NULL
      AND NOT EXISTS (
          SELECT 1 FROM categorias WHERE id = NEW.marca_id AND tipo = 'MARCA'
      );
END;

CREATE TRIGGER IF NOT EXISTS trg_productos_validar_categorias_update
BEFORE UPDATE OF categoria_id, marca_id ON productos
BEGIN
    SELECT RAISE(ABORT, 'categoria_id debe referenciar una categoría de tipo RUBRO')
    WHERE NEW.categoria_id IS NOT NULL
      AND NOT EXISTS (
          SELECT 1 FROM categorias WHERE id = NEW.categoria_id AND tipo = 'RUBRO'
      );

    SELECT RAISE(ABORT, 'marca_id debe referenciar una categoría de tipo MARCA')
    WHERE NEW.marca_id IS NOT NULL
      AND NOT EXISTS (
          SELECT 1 FROM categorias WHERE id = NEW.marca_id AND tipo = 'MARCA'
      );
END;

CREATE TRIGGER IF NOT EXISTS trg_categorias_no_delete_en_uso
BEFORE DELETE ON categorias
BEGIN
    SELECT RAISE(ABORT, 'categoria en uso')
    WHERE EXISTS (
        SELECT 1 FROM productos WHERE categoria_id = OLD.id OR marca_id = OLD.id
    );
END;

CREATE TABLE IF NOT EXISTS remarcaciones (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idempotency_key TEXT NOT NULL UNIQUE,
    payload_hash TEXT NOT NULL,
    porcentaje_bp INTEGER NOT NULL CHECK (porcentaje_bp >= -5000 AND porcentaje_bp <= 30000 AND porcentaje_bp != 0),
    filtros_json TEXT NOT NULL,
    motivo TEXT NOT NULL,
    cantidad_productos INTEGER NOT NULL CHECK (cantidad_productos >= 0),
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS remarcacion_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    remarcacion_id INTEGER NOT NULL REFERENCES remarcaciones(id),
    producto_id INTEGER NOT NULL REFERENCES productos(id),
    precio_anterior_centavos INTEGER NOT NULL CHECK (precio_anterior_centavos >= 0),
    precio_nuevo_centavos INTEGER NOT NULL CHECK (precio_nuevo_centavos >= 0)
);

CREATE INDEX IF NOT EXISTS idx_remarcacion_items_remarcacion_id
    ON remarcacion_items(remarcacion_id);

CREATE INDEX IF NOT EXISTS idx_remarcaciones_creado_ts
    ON remarcaciones(creado_ts);

CREATE TRIGGER IF NOT EXISTS trg_remarcaciones_no_update
BEFORE UPDATE ON remarcaciones
BEGIN
    SELECT RAISE(ABORT, 'remarcaciones es inmutable (append-only)');
END;

CREATE TRIGGER IF NOT EXISTS trg_remarcaciones_no_delete
BEFORE DELETE ON remarcaciones
BEGIN
    SELECT RAISE(ABORT, 'remarcaciones es inmutable (append-only)');
END;

CREATE TRIGGER IF NOT EXISTS trg_remarcacion_items_no_update
BEFORE UPDATE ON remarcacion_items
BEGIN
    SELECT RAISE(ABORT, 'remarcacion_items es inmutable (append-only)');
END;

CREATE TRIGGER IF NOT EXISTS trg_remarcacion_items_no_delete
BEFORE DELETE ON remarcacion_items
BEGIN
    SELECT RAISE(ABORT, 'remarcacion_items es inmutable (append-only)');
END;
