-- Migración 0010: Consolidación RBAC a roles cerrados ADMIN y CAJA (INV-SEC-01)
-- Nota: run_migrations_atomic desactiva temporalmente foreign_keys fuera de la transacción
-- y valida PRAGMA foreign_key_check al finalizar.

-- 1. Revocar sesiones activas de cuentas migradas desde VENDEDOR
UPDATE sesiones
SET revocada_ts = strftime('%s', 'now')
WHERE revocada_ts IS NULL
  AND usuario_id IN (SELECT id FROM usuarios WHERE rol = 'VENDEDOR');

-- 2. Reconstruir tabla usuarios con CHECK cerrado ('ADMIN', 'CAJA') preservando IDs y FKs
CREATE TABLE usuarios_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    pin_supervisor_hash TEXT,
    rol TEXT NOT NULL CHECK (rol IN ('ADMIN', 'CAJA')),
    activo INTEGER NOT NULL DEFAULT 1 CHECK (activo IN (0, 1)),
    creado_ts INTEGER NOT NULL
);

INSERT INTO usuarios_new (id, username, password_hash, pin_supervisor_hash, rol, activo, creado_ts)
SELECT
    id,
    username,
    password_hash,
    pin_supervisor_hash,
    CASE WHEN rol = 'VENDEDOR' THEN 'CAJA' ELSE rol END,
    activo,
    creado_ts
FROM usuarios;

DROP TABLE usuarios;
ALTER TABLE usuarios_new RENAME TO usuarios;
