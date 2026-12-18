-- Migración 0011: Tabla inmutable de auditoría administrativa para consola /admin/sistema

CREATE TABLE IF NOT EXISTS admin_auditoria (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    accion TEXT NOT NULL,
    objetivo_tipo TEXT NOT NULL,
    objetivo_id TEXT NOT NULL,
    detalle TEXT,
    creado_ts INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_admin_auditoria_creado_ts
    ON admin_auditoria(creado_ts DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_admin_auditoria_usuario
    ON admin_auditoria(usuario_id, creado_ts DESC);
