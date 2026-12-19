-- Migración v13: Optimización O(log N) en triggers FTS5 usando rowid = producto_id
-- e índice funcional sobre LOWER(nombre) en categorias para ingesta masiva.

DROP TRIGGER IF EXISTS trg_productos_fts_insert;
DROP TRIGGER IF EXISTS trg_productos_fts_update;
DROP TRIGGER IF EXISTS trg_productos_fts_delete;
DROP TRIGGER IF EXISTS trg_producto_codigos_fts_insert;
DROP TRIGGER IF EXISTS trg_producto_codigos_fts_update;
DROP TRIGGER IF EXISTS trg_producto_codigos_fts_delete;

CREATE TRIGGER trg_productos_fts_insert
AFTER INSERT ON productos
BEGIN
    DELETE FROM productos_fts WHERE rowid = NEW.id;
    INSERT INTO productos_fts(rowid, producto_id, nombre_normalizado, codigo)
    VALUES (
        NEW.id,
        NEW.id,
        NEW.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(codigo, ' ') FROM producto_codigos WHERE producto_id = NEW.id), '')
    );
END;

CREATE TRIGGER trg_productos_fts_update
AFTER UPDATE OF nombre_normalizado ON productos
BEGIN
    DELETE FROM productos_fts WHERE rowid = OLD.id;
    INSERT INTO productos_fts(rowid, producto_id, nombre_normalizado, codigo)
    VALUES (
        NEW.id,
        NEW.id,
        NEW.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(codigo, ' ') FROM producto_codigos WHERE producto_id = NEW.id), '')
    );
END;

CREATE TRIGGER trg_productos_fts_delete
AFTER DELETE ON productos
BEGIN
    DELETE FROM productos_fts WHERE rowid = OLD.id;
END;

CREATE TRIGGER trg_producto_codigos_fts_insert
AFTER INSERT ON producto_codigos
BEGIN
    DELETE FROM productos_fts WHERE rowid = NEW.producto_id;
    INSERT INTO productos_fts(rowid, producto_id, nombre_normalizado, codigo)
    SELECT
        p.id,
        p.id,
        p.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(pc.codigo, ' ') FROM producto_codigos pc WHERE pc.producto_id = p.id), '')
    FROM productos p
    WHERE p.id = NEW.producto_id;
END;

CREATE TRIGGER trg_producto_codigos_fts_update
AFTER UPDATE ON producto_codigos
BEGIN
    DELETE FROM productos_fts WHERE rowid IN (OLD.producto_id, NEW.producto_id);
    INSERT INTO productos_fts(rowid, producto_id, nombre_normalizado, codigo)
    SELECT
        p.id,
        p.id,
        p.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(pc.codigo, ' ') FROM producto_codigos pc WHERE pc.producto_id = p.id), '')
    FROM productos p
    WHERE p.id IN (OLD.producto_id, NEW.producto_id);
END;

CREATE TRIGGER trg_producto_codigos_fts_delete
AFTER DELETE ON producto_codigos
BEGIN
    DELETE FROM productos_fts WHERE rowid = OLD.producto_id;
    INSERT INTO productos_fts(rowid, producto_id, nombre_normalizado, codigo)
    SELECT
        p.id,
        p.id,
        p.nombre_normalizado,
        COALESCE((SELECT GROUP_CONCAT(pc.codigo, ' ') FROM producto_codigos pc WHERE pc.producto_id = p.id), '')
    FROM productos p
    WHERE p.id = OLD.producto_id;
END;

-- Re-backfill idempotente garantizando rowid == producto_id en filas preexistentes
DELETE FROM productos_fts;
INSERT INTO productos_fts(rowid, producto_id, nombre_normalizado, codigo)
SELECT
    p.id,
    p.id,
    p.nombre_normalizado,
    COALESCE((SELECT GROUP_CONCAT(pc.codigo, ' ') FROM producto_codigos pc WHERE pc.producto_id = p.id), '')
FROM productos p;

-- Índice funcional para evitar full table scan en `WHERE LOWER(nombre) = ?1`
CREATE INDEX IF NOT EXISTS idx_categorias_nombre_lower
    ON categorias(LOWER(nombre));
