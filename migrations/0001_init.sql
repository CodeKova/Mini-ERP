-- Esquema Fundacional v1 de erp-mini (SQLite >= 3.51.3, WAL + FULL)

CREATE TABLE IF NOT EXISTS schema_migrations (
    version TEXT PRIMARY KEY,
    applied_ts INTEGER NOT NULL
);

-- ==========================================
-- 1. Seguridad y Configuración
-- ==========================================

CREATE TABLE IF NOT EXISTS usuarios (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    username TEXT NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    pin_supervisor_hash TEXT,
    rol TEXT NOT NULL CHECK (rol IN ('ADMIN', 'CAJA', 'VENDEDOR')),
    activo INTEGER NOT NULL DEFAULT 1 CHECK (activo IN (0, 1)),
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sesiones (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL UNIQUE,
    creado_ts INTEGER NOT NULL,
    expira_ts INTEGER NOT NULL,
    revocada_ts INTEGER
);

CREATE INDEX IF NOT EXISTS idx_sesiones_usuario_id ON sesiones(usuario_id);

CREATE TABLE IF NOT EXISTS config_comercio (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    razon_social TEXT NOT NULL DEFAULT 'Comercio Local',
    nombre_fantasia TEXT NOT NULL DEFAULT 'ERP Mini',
    cuit TEXT,
    direccion TEXT,
    telefono TEXT,
    leyenda_comprobante TEXT NOT NULL DEFAULT 'DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA',
    actualizado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS tarjetas_tasas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre_tarjeta TEXT NOT NULL,
    cuotas INTEGER NOT NULL CHECK (cuotas >= 1),
    tasa_bp INTEGER NULL,
    UNIQUE (nombre_tarjeta, cuotas)
);

CREATE TABLE IF NOT EXISTS cuentas_transferencia (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL UNIQUE,
    alias_o_cbu TEXT NOT NULL,
    activa INTEGER NOT NULL DEFAULT 1 CHECK (activa IN (0, 1))
);

-- ==========================================
-- 2. Catálogo e Inventario
-- ==========================================

CREATE TABLE IF NOT EXISTS categorias (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL UNIQUE,
    tipo TEXT NOT NULL DEFAULT 'RUBRO' CHECK (tipo IN ('RUBRO', 'MARCA'))
);

CREATE TABLE IF NOT EXISTS productos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    categoria_id INTEGER REFERENCES categorias(id),
    nombre TEXT NOT NULL,
    nombre_normalizado TEXT NOT NULL,
    unidad_medida TEXT NOT NULL DEFAULT 'UN',
    permite_fraccion INTEGER NOT NULL DEFAULT 0 CHECK (permite_fraccion IN (0, 1)),
    stock_mili INTEGER NOT NULL DEFAULT 0,
    stock_minimo_mili INTEGER NOT NULL DEFAULT 0,
    costo_neto_centavos INTEGER NOT NULL DEFAULT 0,
    ganancia_objetivo_bp INTEGER NOT NULL DEFAULT 0,
    precio_venta_centavos INTEGER NOT NULL DEFAULT 0,
    activo INTEGER NOT NULL DEFAULT 1 CHECK (activo IN (0, 1)),
    ultima_venta_ts INTEGER,
    ultima_compra_ts INTEGER,
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS producto_codigos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    producto_id INTEGER NOT NULL REFERENCES productos(id) ON DELETE CASCADE,
    codigo TEXT NOT NULL UNIQUE,
    tipo TEXT NOT NULL DEFAULT 'EAN13' CHECK (tipo IN ('SKU', 'EAN13', 'OTRO'))
);

CREATE VIRTUAL TABLE IF NOT EXISTS productos_fts USING fts5(
    producto_id UNINDEXED,
    nombre_normalizado,
    codigo,
    tokenize='trigram'
);

CREATE TABLE IF NOT EXISTS stock_movimientos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    producto_id INTEGER NOT NULL REFERENCES productos(id),
    cantidad_mili INTEGER NOT NULL,
    motivo TEXT NOT NULL,
    referencia_tipo TEXT,
    referencia_id INTEGER,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    creado_ts INTEGER NOT NULL
);

-- ==========================================
-- 3. Operación Comercial (Pedidos, Caja, Ventas, Devoluciones)
-- ==========================================

CREATE TABLE IF NOT EXISTS pedidos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    estado TEXT NOT NULL DEFAULT 'PENDIENTE' CHECK (estado IN ('PENDIENTE', 'EN_PROCESO', 'COBRADO', 'CANCELADO')),
    vendedor_id INTEGER NOT NULL REFERENCES usuarios(id),
    terminal_lock_id TEXT,
    locked_at INTEGER,
    total_centavos INTEGER NOT NULL DEFAULT 0,
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS pedido_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    pedido_id INTEGER NOT NULL REFERENCES pedidos(id) ON DELETE CASCADE,
    producto_id INTEGER NOT NULL REFERENCES productos(id),
    cantidad_mili INTEGER NOT NULL,
    precio_unitario_centavos INTEGER NOT NULL,
    descuento_bp INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS caja_turnos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    estado TEXT NOT NULL DEFAULT 'ABIERTO' CHECK (estado IN ('ABIERTO', 'CERRADO')),
    fondo_inicial_centavos INTEGER NOT NULL,
    conteo_fisico_centavos INTEGER,
    saldo_teorico_centavos INTEGER,
    diferencia_centavos INTEGER,
    abierto_ts INTEGER NOT NULL,
    cerrado_ts INTEGER
);

CREATE TABLE IF NOT EXISTS caja_movimientos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    turno_id INTEGER NOT NULL REFERENCES caja_turnos(id),
    tipo TEXT NOT NULL CHECK (tipo IN ('INGRESO', 'RETIRO')),
    monto_centavos INTEGER NOT NULL,
    motivo TEXT NOT NULL,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS clientes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre TEXT NOT NULL,
    documento TEXT UNIQUE,
    telefono TEXT,
    limite_credito_centavos INTEGER NOT NULL DEFAULT 0,
    activo INTEGER NOT NULL DEFAULT 1 CHECK (activo IN (0, 1)),
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS ventas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idempotency_key TEXT NOT NULL UNIQUE,
    turno_id INTEGER NOT NULL REFERENCES caja_turnos(id),
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    cliente_id INTEGER REFERENCES clientes(id),
    pedido_id INTEGER REFERENCES pedidos(id),
    total_centavos INTEGER NOT NULL,
    requiere_factura_fiscal INTEGER NOT NULL DEFAULT 0 CHECK (requiere_factura_fiscal IN (0, 1)),
    nro_comprobante_fiscal TEXT,
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS venta_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    venta_id INTEGER NOT NULL REFERENCES ventas(id) ON DELETE CASCADE,
    producto_id INTEGER NOT NULL REFERENCES productos(id),
    cantidad_mili INTEGER NOT NULL,
    precio_unitario_centavos INTEGER NOT NULL,
    costo_unitario_snapshot_centavos INTEGER NOT NULL,
    descuento_bp INTEGER NOT NULL DEFAULT 0,
    subtotal_centavos INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS venta_pagos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    venta_id INTEGER NOT NULL REFERENCES ventas(id) ON DELETE CASCADE,
    medio TEXT NOT NULL CHECK (medio IN ('EFECTIVO', 'TARJETA', 'TRANSFERENCIA', 'CUENTA_CORRIENTE')),
    monto_centavos INTEGER NOT NULL,
    cuotas INTEGER,
    tasa_bp INTEGER,
    cuenta_destino_id INTEGER REFERENCES cuentas_transferencia(id),
    estado_transferencia TEXT CHECK (estado_transferencia IN ('VERIFICADA', 'PENDIENTE')),
    referencia_corta TEXT
);

CREATE TABLE IF NOT EXISTS devoluciones (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idempotency_key TEXT NOT NULL UNIQUE,
    venta_id INTEGER REFERENCES ventas(id),
    turno_id INTEGER REFERENCES caja_turnos(id),
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    autorizado_por_id INTEGER REFERENCES usuarios(id),
    destino_monetario TEXT NOT NULL CHECK (destino_monetario IN ('EFECTIVO_CAJA', 'REDUCCION_CC', 'CAMBIO')),
    monto_centavos INTEGER NOT NULL,
    motivo TEXT NOT NULL,
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS comprobantes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tipo TEXT NOT NULL CHECK (tipo IN ('VENTA_CAJA', 'VENTA_CC_BOLETA', 'CANCELACION_CC', 'DEVOLUCION')),
    referencia_id INTEGER NOT NULL,
    estado TEXT NOT NULL DEFAULT 'EMITIDO' CHECK (estado IN ('EMITIDO', 'ANULADO')),
    snapshot_comercio_json TEXT NOT NULL,
    leyenda TEXT NOT NULL DEFAULT 'DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA',
    creado_ts INTEGER NOT NULL
);

-- ==========================================
-- 4. Cuentas Corrientes y Compras
-- ==========================================

CREATE TABLE IF NOT EXISTS cc_boletas (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cliente_id INTEGER NOT NULL REFERENCES clientes(id),
    venta_id INTEGER NOT NULL REFERENCES ventas(id),
    monto_original_centavos INTEGER NOT NULL,
    saldo_pendiente_centavos INTEGER NOT NULL,
    estado TEXT NOT NULL DEFAULT 'ABIERTA' CHECK (estado IN ('ABIERTA', 'CANCELADA')),
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS cc_movimientos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idempotency_key TEXT NOT NULL UNIQUE,
    boleta_id INTEGER NOT NULL REFERENCES cc_boletas(id),
    tipo TEXT NOT NULL CHECK (tipo IN ('COBRO', 'REVERSION')),
    monto_centavos INTEGER NOT NULL,
    turno_id INTEGER REFERENCES caja_turnos(id),
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    autorizado_por_id INTEGER REFERENCES usuarios(id),
    referencia_movimiento_id INTEGER REFERENCES cc_movimientos(id),
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS proveedores (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    razon_social TEXT NOT NULL,
    cuit TEXT UNIQUE,
    telefono TEXT,
    activo INTEGER NOT NULL DEFAULT 1 CHECK (activo IN (0, 1)),
    creado_ts INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS facturas_compra (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    idempotency_key TEXT NOT NULL UNIQUE,
    proveedor_id INTEGER NOT NULL REFERENCES proveedores(id),
    tipo_comp TEXT NOT NULL CHECK (tipo_comp IN ('A', 'B', 'C', 'REMITO')),
    nro_comp TEXT NOT NULL,
    percepciones_centavos INTEGER NOT NULL DEFAULT 0,
    total_centavos INTEGER NOT NULL,
    saldo_pendiente_centavos INTEGER NOT NULL,
    estado TEXT NOT NULL DEFAULT 'ACTIVA' CHECK (estado IN ('ACTIVA', 'ANULADA')),
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    creado_ts INTEGER NOT NULL,
    UNIQUE (proveedor_id, tipo_comp, nro_comp)
);

CREATE TABLE IF NOT EXISTS factura_compra_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    factura_id INTEGER NOT NULL REFERENCES facturas_compra(id) ON DELETE CASCADE,
    producto_id INTEGER NOT NULL REFERENCES productos(id),
    cantidad_bultos INTEGER NOT NULL DEFAULT 1,
    unidades_por_bulto INTEGER NOT NULL DEFAULT 1,
    costo_neto_centavos INTEGER NOT NULL,
    iva_bp INTEGER NOT NULL DEFAULT 0,
    flete_bp INTEGER NOT NULL DEFAULT 0,
    ganancia_bp INTEGER NOT NULL DEFAULT 0,
    precio_final_centavos INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS proveedor_pagos (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    factura_id INTEGER NOT NULL REFERENCES facturas_compra(id),
    monto_centavos INTEGER NOT NULL,
    medio TEXT NOT NULL,
    usuario_id INTEGER NOT NULL REFERENCES usuarios(id),
    creado_ts INTEGER NOT NULL
);
