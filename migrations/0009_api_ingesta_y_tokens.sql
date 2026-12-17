-- Migración 0009: API Tokens de administrador e historial append-only de lotes de ingesta (`INV-DB-03`, `INV-SEC-01`).

CREATE TABLE IF NOT EXISTS api_tokens (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id) ON DELETE CASCADE,
    nombre TEXT NOT NULL,
    token_prefix TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    creado_ts INTEGER NOT NULL,
    expira_ts INTEGER,
    ultimo_uso_ts INTEGER,
    revocada_ts INTEGER
);

CREATE INDEX IF NOT EXISTS idx_api_tokens_usuario_id ON api_tokens(usuario_id);

CREATE TABLE IF NOT EXISTS ingesta_lotes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idempotency_key TEXT NOT NULL UNIQUE,
    payload_hash TEXT NOT NULL,
    modo TEXT NOT NULL CHECK (modo IN ('crear_solo', 'upsert')),
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    token_id INTEGER REFERENCES api_tokens(id),
    total_filas INTEGER NOT NULL CHECK (total_filas >= 0),
    resumen_json TEXT NOT NULL,
    creado_ts INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ingesta_lotes_creado_ts ON ingesta_lotes(creado_ts DESC);

CREATE TRIGGER IF NOT EXISTS trg_ingesta_lotes_no_update
BEFORE UPDATE ON ingesta_lotes
BEGIN
    SELECT RAISE(ABORT, 'ingesta_lotes es inmutable (append-only)');
END;

CREATE TRIGGER IF NOT EXISTS trg_ingesta_lotes_no_delete
BEFORE DELETE ON ingesta_lotes
BEGIN
    SELECT RAISE(ABORT, 'ingesta_lotes es inmutable (append-only)');
END;
