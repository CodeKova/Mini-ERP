-- Migración v6: Índice de códigos, triggers de sincronización FTS5 y backfill inicial

CREATE INDEX IF NOT EXISTS idx_producto_codigos_producto_id
    ON producto_codigos(producto_id);

-- Triggers sobre `productos` para mantener 1 fila por producto en `productos_fts`
CREATE TRIGGER IF NOT EXISTS trg_productos_fts_insert
AFTER INSERT ON productos
BEGIN
    DELETE FROM productos_fts WHERE producto_id = NEW.id;
    INSERT INTO productos_fts(producto_id, nombre_normalizado, codigo)
    VALUES (
        NEW.id,
        NEW.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(codigo, ' ') FROM producto_codigos WHERE producto_id = NEW.id), '')
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_productos_fts_update
AFTER UPDATE OF nombre_normalizado ON productos
BEGIN
    DELETE FROM productos_fts WHERE producto_id = OLD.id;
    INSERT INTO productos_fts(producto_id, nombre_normalizado, codigo)
    VALUES (
        NEW.id,
        NEW.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(codigo, ' ') FROM producto_codigos WHERE producto_id = NEW.id), '')
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_productos_fts_delete
AFTER DELETE ON productos
BEGIN
    DELETE FROM productos_fts WHERE producto_id = OLD.id;
END;

-- Triggers sobre `producto_codigos` para mantener 1 fila por producto en `productos_fts`
CREATE TRIGGER IF NOT EXISTS trg_producto_codigos_fts_insert
AFTER INSERT ON producto_codigos
BEGIN
    DELETE FROM productos_fts WHERE producto_id = NEW.producto_id;
    INSERT INTO productos_fts(producto_id, nombre_normalizado, codigo)
    SELECT
        p.id,
        p.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(pc.codigo, ' ') FROM producto_codigos pc WHERE pc.producto_id = p.id), '')
    FROM productos p
    WHERE p.id = NEW.producto_id;
END;

CREATE TRIGGER IF NOT EXISTS trg_producto_codigos_fts_update
AFTER UPDATE ON producto_codigos
BEGIN
    DELETE FROM productos_fts WHERE producto_id IN (OLD.producto_id, NEW.producto_id);
    INSERT INTO productos_fts(producto_id, nombre_normalizado, codigo)
    SELECT
        p.id,
        p.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(pc.codigo, ' ') FROM producto_codigos pc WHERE pc.producto_id = p.id), '')
    FROM productos p
    WHERE p.id IN (OLD.producto_id, NEW.producto_id);
END;

CREATE TRIGGER IF NOT EXISTS trg_producto_codigos_fts_delete
AFTER DELETE ON producto_codigos
BEGIN
    DELETE FROM productos_fts WHERE producto_id = OLD.producto_id;
    INSERT INTO productos_fts(producto_id, nombre_normalizado, codigo)
    SELECT
        p.id,
        p.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(pc.codigo, ' ') FROM producto_codigos pc WHERE pc.producto_id = p.id), '')
    FROM productos p
    WHERE p.id = OLD.producto_id;
END;

-- Backfill inicial idempotente
DELETE FROM productos_fts;
INSERT INTO productos_fts(producto_id, nombre_normalizado, codigo)
SELECT
    p.id,
    p.nombre_normalizado,
    COALESCE((SELECT GROUP_CONCAT(pc.codigo, ' ') FROM producto_codigos pc WHERE pc.producto_id = p.id), '')
FROM productos p;
