-- Migración 0014: Papelera de Pedidos POS con revisión de ADMIN y trazabilidad de auditoría

ALTER TABLE pedidos
    ADD COLUMN en_papelera INTEGER NOT NULL DEFAULT 0
    CHECK (en_papelera IN (0, 1));

CREATE TABLE IF NOT EXISTS pedidos_papelera (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    pedido_id INTEGER NOT NULL REFERENCES pedidos(id),
    estado_anterior TEXT NOT NULL CHECK (estado_anterior IN ('PENDIENTE', 'EN_PROCESO')),
    motivo TEXT NOT NULL,
    enviado_por_id INTEGER NOT NULL REFERENCES usuarios(id),
    terminal_lock_id TEXT,
    enviado_ts INTEGER NOT NULL,
    estado_revision TEXT NOT NULL DEFAULT 'PENDIENTE_REVISION'
        CHECK (estado_revision IN ('PENDIENTE_REVISION', 'REVISADO', 'RESTAURADO')),
    revisado_por_id INTEGER REFERENCES usuarios(id),
    revisado_ts INTEGER,
    nota_revision TEXT
);

CREATE INDEX IF NOT EXISTS idx_pedidos_papelera_estado_ts
    ON pedidos_papelera(estado_revision, enviado_ts DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_pedidos_papelera_pedido_id
    ON pedidos_papelera(pedido_id, id DESC);
