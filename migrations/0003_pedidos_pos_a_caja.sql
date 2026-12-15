-- Migración v3: Cola de Pedidos POS a Caja, unicidad de cobro e integridad de ítems

-- 1. Índice de cola para consultas rápidas por estado y orden de llegada
CREATE INDEX IF NOT EXISTS idx_pedidos_estado_creado
    ON pedidos(estado, creado_ts);

-- 2. Índice único parcial para impedir doble cobro de un mismo Pedido POS a nivel de motor
CREATE UNIQUE INDEX IF NOT EXISTS idx_ventas_pedido_id_unique
    ON ventas(pedido_id)
    WHERE pedido_id IS NOT NULL;

-- 3. Triggers de integridad sobre pedido_items
CREATE TRIGGER IF NOT EXISTS trg_pedido_items_validar_insert
BEFORE INSERT ON pedido_items
FOR EACH ROW
BEGIN
    SELECT CASE
        WHEN NEW.cantidad_mili <= 0 THEN RAISE(ABORT, 'cantidad_mili debe ser mayor a cero')
        WHEN NEW.precio_unitario_centavos < 0 THEN RAISE(ABORT, 'precio_unitario_centavos no puede ser negativo')
        WHEN NEW.descuento_bp < 0 OR NEW.descuento_bp > 10000 THEN RAISE(ABORT, 'descuento_bp fuera de rango 0..10000')
    END;
END;

CREATE TRIGGER IF NOT EXISTS trg_pedido_items_validar_update
BEFORE UPDATE ON pedido_items
FOR EACH ROW
BEGIN
    SELECT CASE
        WHEN NEW.cantidad_mili <= 0 THEN RAISE(ABORT, 'cantidad_mili debe ser mayor a cero')
        WHEN NEW.precio_unitario_centavos < 0 THEN RAISE(ABORT, 'precio_unitario_centavos no puede ser negativo')
        WHEN NEW.descuento_bp < 0 OR NEW.descuento_bp > 10000 THEN RAISE(ABORT, 'descuento_bp fuera de rango 0..10000')
    END;
END;
