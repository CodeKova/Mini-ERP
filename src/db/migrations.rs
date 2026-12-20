use rusqlite::Connection;
use std::time::{SystemTime, UNIX_EPOCH};

use super::DbError;

const MIGRATIONS: &[(&str, &str)] = &[
    ("0001_init", include_str!("../../migrations/0001_init.sql")),
    (
        "0002_caja_turnos_y_ventas",
        include_str!("../../migrations/0002_caja_turnos_y_ventas.sql"),
    ),
    (
        "0003_pedidos_pos_a_caja",
        include_str!("../../migrations/0003_pedidos_pos_a_caja.sql"),
    ),
    (
        "0004_compras_precios_y_proveedores",
        include_str!("../../migrations/0004_compras_precios_y_proveedores.sql"),
    ),
    (
        "0005_cuentas_corrientes_y_devoluciones",
        include_str!("../../migrations/0005_cuentas_corrientes_y_devoluciones.sql"),
    ),
    (
        "0006_busqueda_fts5_y_codigos",
        include_str!("../../migrations/0006_busqueda_fts5_y_codigos.sql"),
    ),
    (
        "0007_remarcador_y_categorias",
        include_str!("../../migrations/0007_remarcador_y_categorias.sql"),
    ),
    (
        "0008_dashboard_alertas_y_backups",
        include_str!("../../migrations/0008_dashboard_alertas_y_backups.sql"),
    ),
    (
        "0009_api_ingesta_y_tokens",
        include_str!("../../migrations/0009_api_ingesta_y_tokens.sql"),
    ),
    (
        "0010_rbac_solo_admin_y_caja",
        include_str!("../../migrations/0010_rbac_solo_admin_y_caja.sql"),
    ),
    (
        "0011_admin_sistema_auditoria",
        include_str!("../../migrations/0011_admin_sistema_auditoria.sql"),
    ),
    (
        "0012_medios_pago_costos",
        include_str!("../../migrations/0012_medios_pago_costos.sql"),
    ),
    (
        "0013_fts5_rowid_y_categorias_lower_idx",
        include_str!("../../migrations/0013_fts5_rowid_y_categorias_lower_idx.sql"),
    ),
    (
        "0014_pedidos_papelera_auditoria",
        include_str!("../../migrations/0014_pedidos_papelera_auditoria.sql"),
    ),
    (
        "0015_proveedores_contacto_y_asignacion",
        include_str!("../../migrations/0015_proveedores_contacto_y_asignacion.sql"),
    ),
];

fn current_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Aplica las primeras `count` migraciones sobre una conexión SQLite cruda (para tests de migración).
pub fn apply_migrations_up_to(conn: &Connection, count: usize) -> Result<(), DbError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version TEXT PRIMARY KEY,
            applied_ts INTEGER NOT NULL
        );",
    )
    .map_err(|e| DbError::Migration(e.to_string()))?;

    for (version, sql) in MIGRATIONS.iter().take(count) {
        conn.execute_batch(sql)
            .map_err(|e| DbError::Migration(format!("{version}: {e}")))?;
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_ts) VALUES (?1, ?2)",
            rusqlite::params![version, current_unix_ts()],
        )
        .map_err(|e| DbError::Migration(e.to_string()))?;
    }
    Ok(())
}

/// Ejecuta de forma idempotente y atómica las migraciones ordenadas (sin transacción envolvente previa).
pub fn run_migrations_atomic(conn: &Connection) -> Result<(), DbError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version TEXT PRIMARY KEY,
            applied_ts INTEGER NOT NULL
        );",
    )
    .map_err(|e| DbError::Migration(e.to_string()))?;

    for (version, sql) in MIGRATIONS {
        let already_applied: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
                [version],
                |row| row.get(0),
            )
            .map_err(|e| DbError::Migration(e.to_string()))?;

        if !already_applied {
            let needs_fk_off = *version == "0010_rbac_solo_admin_y_caja";
            if needs_fk_off {
                conn.execute_batch("PRAGMA foreign_keys = OFF;")
                    .map_err(|e| DbError::Migration(e.to_string()))?;
            }

            let res = (|| -> Result<(), DbError> {
                conn.execute_batch("BEGIN IMMEDIATE;")
                    .map_err(|e| DbError::Migration(e.to_string()))?;
                let inner = (|| -> Result<(), DbError> {
                    conn.execute_batch(sql)
                        .map_err(|e| DbError::Migration(format!("{version}: {e}")))?;
                    conn.execute(
                        "INSERT INTO schema_migrations (version, applied_ts) VALUES (?1, ?2)",
                        rusqlite::params![version, current_unix_ts()],
                    )
                    .map_err(|e| DbError::Migration(e.to_string()))?;
                    Ok(())
                })();
                match inner {
                    Ok(()) => {
                        conn.execute_batch("COMMIT;")
                            .map_err(|e| DbError::Migration(e.to_string()))?;
                        Ok(())
                    }
                    Err(err) => {
                        let _ = conn.execute_batch("ROLLBACK;");
                        Err(err)
                    }
                }
            })();

            if needs_fk_off {
                conn.execute_batch("PRAGMA foreign_keys = ON;")
                    .map_err(|e| DbError::Migration(e.to_string()))?;
            }
            res?;

            if needs_fk_off {
                let fk_violations: i64 = conn
                    .prepare("PRAGMA foreign_key_check")
                    .map_err(|e| DbError::Migration(e.to_string()))?
                    .query_map([], |_| Ok(1i64))
                    .map_err(|e| DbError::Migration(e.to_string()))?
                    .count() as i64;
                if fk_violations > 0 {
                    return Err(DbError::Migration(format!(
                        "{version}: PRAGMA foreign_key_check detectó {fk_violations} violación(es)"
                    )));
                }
            }
        }
    }

    Ok(())
}

/// Ejecuta de forma idempotente las migraciones ordenadas dentro de la transacción del escritor.
pub fn run_migrations(conn: &Connection) -> Result<(), DbError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version TEXT PRIMARY KEY,
            applied_ts INTEGER NOT NULL
        );",
    )
    .map_err(|e| DbError::Migration(e.to_string()))?;

    for (version, sql) in MIGRATIONS {
        let already_applied: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
                [version],
                |row| row.get(0),
            )
            .map_err(|e| DbError::Migration(e.to_string()))?;

        if !already_applied {
            conn.execute_batch(sql)
                .map_err(|e| DbError::Migration(format!("{version}: {e}")))?;

            conn.execute(
                "INSERT INTO schema_migrations (version, applied_ts) VALUES (?1, ?2)",
                rusqlite::params![version, current_unix_ts()],
            )
            .map_err(|e| DbError::Migration(e.to_string()))?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::db::Database;
    use tempfile::TempDir;

    #[test]
    fn migracion_v1_crea_todas_las_tablas_y_es_idempotente() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("erp.db");

        let db = Database::open(&db_path, 5000).unwrap();

        let expected_tables = [
            "schema_migrations",
            "usuarios",
            "sesiones",
            "config_comercio",
            "tarjetas_tasas",
            "cuentas_transferencia",
            "categorias",
            "productos",
            "producto_codigos",
            "productos_fts",
            "stock_movimientos",
            "pedidos",
            "pedido_items",
            "caja_turnos",
            "caja_movimientos",
            "clientes",
            "ventas",
            "venta_items",
            "venta_pagos",
            "devoluciones",
            "comprobantes",
            "cc_boletas",
            "cc_movimientos",
            "proveedores",
            "facturas_compra",
            "factura_compra_items",
            "proveedor_pagos",
            "devolucion_items",
            "remarcaciones",
            "remarcacion_items",
            "backup_historial",
        ];

        db.reader()
            .query_blocking(|conn| {
                for table in expected_tables {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = ?1)",
                        [table],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta tabla esperada: {table}");
                }

                let count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0001_init'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count, 1);
                Ok(())
            })
            .unwrap();

        drop(db);

        // Reinicio idempotente sobre el mismo archivo en disco
        let db2 = Database::open(&db_path, 5000).unwrap();
        db2.reader()
            .query_blocking(|conn| {
                let count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0001_init'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count, 1);

                let count_v2: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0002_caja_turnos_y_ventas'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v2, 1);

                let idx_exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'idx_caja_turnos_usuario_abierto')",
                    [],
                    |r| r.get(0),
                )?;
                assert!(idx_exists, "falta índice idx_caja_turnos_usuario_abierto");

                let (tope_v, tope_c, tope_a): (i64, i64, i64) = conn.query_row(
                    "SELECT tope_descuento_vendedor_bp, tope_descuento_caja_bp, tope_descuento_admin_bp FROM config_comercio WHERE id = 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?;
                assert_eq!((tope_v, tope_c, tope_a), (0, 500, 10_000));

                let count_v3: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0003_pedidos_pos_a_caja'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v3, 1);

                for idx_name in ["idx_pedidos_estado_creado", "idx_ventas_pedido_id_unique"] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1)",
                        [idx_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta índice {idx_name}");
                }

                for trg_name in [
                    "trg_pedido_items_validar_insert",
                    "trg_pedido_items_validar_update",
                    "trg_factura_compra_items_validar_insert",
                    "trg_proveedor_pagos_validar_insert",
                ] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'trigger' AND name = ?1)",
                        [trg_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta trigger {trg_name}");
                }

                let count_v4: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0004_compras_precios_y_proveedores'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v4, 1);

                for idx_name in [
                    "idx_proveedor_pagos_idempotency_key",
                    "idx_venta_items_producto_id",
                    "idx_factura_compra_items_producto_id",
                    "idx_facturas_compra_proveedor_estado",
                    "idx_proveedor_pagos_factura_id",
                ] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1)",
                        [idx_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta índice {idx_name}");
                }

                for (table, col) in [
                    ("facturas_compra", "payload_hash"),
                    ("facturas_compra", "anulada_ts"),
                    ("facturas_compra", "anulada_por_id"),
                    ("facturas_compra", "motivo_anulacion"),
                    ("factura_compra_items", "costo_previo_centavos"),
                    ("factura_compra_items", "precio_previo_centavos"),
                    ("factura_compra_items", "ultima_compra_prev_ts"),
                    ("proveedor_pagos", "idempotency_key"),
                    ("proveedor_pagos", "payload_hash"),
                    ("proveedor_pagos", "caja_movimiento_id"),
                    ("cc_movimientos", "medio"),
                    ("cc_movimientos", "cuenta_destino_id"),
                    ("cc_movimientos", "estado_transferencia"),
                    ("cc_movimientos", "referencia_corta"),
                    ("cc_movimientos", "motivo"),
                    ("cc_movimientos", "payload_hash"),
                    ("devoluciones", "payload_hash"),
                    ("devoluciones", "boleta_id"),
                    ("devoluciones", "venta_cambio_id"),
                ] {
                    let has_col: bool = conn.query_row(
                        &format!("SELECT EXISTS(SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1)"),
                        [col],
                        |r| r.get(0),
                    )?;
                    assert!(has_col, "falta columna {table}.{col}");
                }

                let count_v5: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0005_cuentas_corrientes_y_devoluciones'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v5, 1);

                for idx_name in [
                    "idx_cc_boletas_cliente_estado",
                    "idx_cc_boletas_venta_unique",
                    "idx_cc_movimientos_boleta_id",
                    "idx_cc_movimientos_reversion_unica",
                    "idx_devoluciones_venta_id",
                    "idx_devolucion_items_devolucion_id",
                    "idx_comprobantes_tipo_ref",
                ] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1)",
                        [idx_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta índice {idx_name}");
                }

                for trg_name in [
                    "trg_cc_movimientos_no_update",
                    "trg_cc_movimientos_no_delete",
                    "trg_cc_movimientos_validar_insert",
                    "trg_cc_boletas_no_negativo",
                    "trg_devolucion_items_validar_insert",
                    "trg_productos_fts_insert",
                    "trg_productos_fts_update",
                    "trg_productos_fts_delete",
                    "trg_producto_codigos_fts_insert",
                    "trg_producto_codigos_fts_update",
                    "trg_producto_codigos_fts_delete",
                ] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'trigger' AND name = ?1)",
                        [trg_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta trigger {trg_name}");
                }

                let count_v6: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0006_busqueda_fts5_y_codigos'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v6, 1);

                let idx_codigos: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'idx_producto_codigos_producto_id')",
                    [],
                    |r| r.get(0),
                )?;
                assert!(idx_codigos, "falta índice idx_producto_codigos_producto_id");

                let count_v7: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0007_remarcador_y_categorias'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v7, 1);

                let has_marca_id: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM pragma_table_info('productos') WHERE name = 'marca_id')",
                    [],
                    |r| r.get(0),
                )?;
                assert!(has_marca_id, "falta columna productos.marca_id");

                for idx_name in [
                    "idx_categorias_tipo",
                    "idx_productos_categoria_id",
                    "idx_productos_marca_id",
                    "idx_remarcacion_items_remarcacion_id",
                    "idx_remarcaciones_creado_ts",
                ] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1)",
                        [idx_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta índice {idx_name}");
                }

                for trg_name in [
                    "trg_productos_validar_categorias_insert",
                    "trg_productos_validar_categorias_update",
                    "trg_categorias_no_delete_en_uso",
                    "trg_remarcaciones_no_update",
                    "trg_remarcaciones_no_delete",
                    "trg_remarcacion_items_no_update",
                    "trg_remarcacion_items_no_delete",
                    "trg_productos_sync_estado_insert_inactivo",
                    "trg_productos_sync_activo_insert_inactivo",
                    "trg_productos_sync_estado_update",
                    "trg_productos_sync_activo_update",
                    "trg_backup_historial_no_update",
                    "trg_backup_historial_no_delete",
                ] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'trigger' AND name = ?1)",
                        [trg_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta trigger {trg_name}");
                }

                let count_v8: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0008_dashboard_alertas_y_backups'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v8, 1);

                for (table, col) in [
                    ("productos", "estado"),
                    ("config_comercio", "dias_sin_rotacion"),
                    ("config_comercio", "desvio_margen_alerta_bp"),
                ] {
                    let has_col: bool = conn.query_row(
                        &format!("SELECT EXISTS(SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1)"),
                        [col],
                        |r| r.get(0),
                    )?;
                    assert!(has_col, "falta columna {table}.{col}");
                }

                for idx_name in [
                    "idx_productos_estado_ultima_venta",
                    "idx_productos_stock_negativo",
                    "idx_productos_stock_bajo",
                    "idx_productos_margen_activo",
                    "idx_ventas_creado_ts",
                    "idx_venta_pagos_pendientes",
                    "idx_venta_pagos_venta_medio",
                    "idx_cc_movimientos_creado_ts",
                    "idx_devoluciones_creado_ts",
                    "idx_backup_historial_creado_ts",
                ] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1)",
                        [idx_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta índice {idx_name}");
                }
                Ok(())
            })
            .unwrap();

        // Verificar triggers de sincronización estado <-> activo y append-only de backup_historial
        db2.writer()
            .execute_blocking(|conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, creado_ts) VALUES ('Prod Test', 'prod test', 100)",
                    [],
                )?;
                let pid = conn.last_insert_rowid();
                conn.execute("UPDATE productos SET estado = 'INACTIVO' WHERE id = ?1", [pid])?;
                let activo: i64 = conn.query_row("SELECT activo FROM productos WHERE id = ?1", [pid], |r| r.get(0))?;
                assert_eq!(activo, 0);

                conn.execute("UPDATE productos SET activo = 1 WHERE id = ?1", [pid])?;
                let estado: String = conn.query_row("SELECT estado FROM productos WHERE id = ?1", [pid], |r| r.get(0))?;
                assert_eq!(estado, "ACTIVO");

                conn.execute(
                    "INSERT INTO backup_historial (creado_ts, origen, estado) VALUES (100, 'CLI', 'OK')",
                    [],
                )?;
                let bid = conn.last_insert_rowid();
                assert!(conn.execute("UPDATE backup_historial SET estado = 'FALLIDO' WHERE id = ?1", [bid]).is_err());
                assert!(conn.execute("DELETE FROM backup_historial WHERE id = ?1", [bid]).is_err());
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn migracion_v9_crea_api_tokens_e_ingesta_lotes_append_only() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("erp_v9.db");

        let db = Database::open(&db_path, 5000).unwrap();
        db.reader()
            .query_blocking(|conn| {
                for table in ["api_tokens", "ingesta_lotes"] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                        [table],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta tabla {table}");
                }
                for idx in ["idx_api_tokens_usuario_id", "idx_ingesta_lotes_creado_ts"] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1)",
                        [idx],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta índice {idx}");
                }
                for trg in ["trg_ingesta_lotes_no_update", "trg_ingesta_lotes_no_delete"] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'trigger' AND name = ?1)",
                        [trg],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta trigger {trg}");
                }
                let count_v9: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0009_api_ingesta_y_tokens'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v9, 1);
                Ok(())
            })
            .unwrap();

        db.writer()
            .execute_blocking(|conn| {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts) VALUES ('admin_v9', 'hash', 'ADMIN', 1, 100)",
                    [],
                )?;
                let uid = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO ingesta_lotes (idempotency_key, payload_hash, modo, usuario_id, token_id, total_filas, resumen_json, creado_ts)
                     VALUES ('11111111-1111-4111-8111-111111111111', 'abc', 'crear_solo', ?1, NULL, 1, '{}', 100)",
                    [uid],
                )?;
                let lid = conn.last_insert_rowid();
                assert!(conn.execute("UPDATE ingesta_lotes SET total_filas = 2 WHERE id = ?1", [lid]).is_err());
                assert!(conn.execute("DELETE FROM ingesta_lotes WHERE id = ?1", [lid]).is_err());
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn migracion_0010_consolida_vendedor_en_caja_revoca_sesiones_y_preserva_historicos() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("erp_pre_0010.db");

        // 1. Sembrar base previa aplicando solo migraciones 0001..=0009
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.pragma_update(None, "foreign_keys", "ON").unwrap();
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS schema_migrations (
                    version TEXT PRIMARY KEY,
                    applied_ts INTEGER NOT NULL
                );",
            )
            .unwrap();
            for (version, sql) in &super::MIGRATIONS[..9] {
                conn.execute_batch(sql).unwrap();
                conn.execute(
                    "INSERT INTO schema_migrations (version, applied_ts) VALUES (?1, 100)",
                    [version],
                )
                .unwrap();
            }

            conn.execute(
                "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                 VALUES ('admin_hist', 'h1', 'ADMIN', 1, 100)",
                [],
            )
            .unwrap();
            let admin_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                 VALUES ('vend_hist', 'h2', 'VENDEDOR', 1, 100)",
                [],
            )
            .unwrap();
            let vend_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO sesiones (usuario_id, token_hash, creado_ts, expira_ts, revocada_ts)
                 VALUES (?1, 'tok_admin', 100, 9999999999, NULL),
                        (?2, 'tok_vend', 100, 9999999999, NULL)",
                rusqlite::params![admin_id, vend_id],
            )
            .unwrap();

            conn.execute(
                "INSERT INTO categorias (nombre) VALUES ('General')",
                [],
            )
            .unwrap();
            let cat_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO productos (categoria_id, nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES (?1, 'Prod Hist', 'prod hist', 'UN', 0, 10000, 1000, 500, 2000, 1200, 1, 100)",
                [cat_id],
            )
            .unwrap();
            let prod_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO pedidos (estado, vendedor_id, total_centavos, creado_ts)
                 VALUES ('PENDIENTE', ?1, 2400, 100)",
                [vend_id],
            )
            .unwrap();
            let pedido_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO pedido_items (pedido_id, producto_id, cantidad_mili, precio_unitario_centavos, descuento_bp)
                 VALUES (?1, ?2, 2000, 1200, 0)",
                rusqlite::params![pedido_id, prod_id],
            )
            .unwrap();
        }

        // 2. Abrir con Database::open (ejecuta 0010 de forma automática e idempotente)
        let db = Database::open(&db_path, 5000).unwrap();
        db.reader()
            .query_blocking(|conn| {
                let fk_on: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
                assert_eq!(fk_on, 1);

                let fk_violations: i64 = conn
                    .prepare("PRAGMA foreign_key_check")?
                    .query_map([], |_| Ok(1i64))?
                    .count() as i64;
                assert_eq!(fk_violations, 0);

                let migrated_rol: String = conn.query_row(
                    "SELECT rol FROM usuarios WHERE username = 'vend_hist'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(migrated_rol, "CAJA");

                let vend_revocada: Option<i64> = conn.query_row(
                    "SELECT revocada_ts FROM sesiones WHERE token_hash = 'tok_vend'",
                    [],
                    |r| r.get(0),
                )?;
                assert!(vend_revocada.is_some(), "sesión de VENDEDOR debe quedar revocada");

                let admin_revocada: Option<i64> = conn.query_row(
                    "SELECT revocada_ts FROM sesiones WHERE token_hash = 'tok_admin'",
                    [],
                    |r| r.get(0),
                )?;
                assert!(admin_revocada.is_none(), "sesión de ADMIN debe mantenerse vigente");

                let (pedido_vend_id, pedido_total): (i64, i64) = conn.query_row(
                    "SELECT p.vendedor_id, p.total_centavos
                     FROM pedidos p
                     JOIN usuarios u ON u.id = p.vendedor_id
                     WHERE u.username = 'vend_hist'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                assert!(pedido_vend_id > 0);
                assert_eq!(pedido_total, 2400);

                let count_v10: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0010_rbac_solo_admin_y_caja'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v10, 1);
                Ok(())
            })
            .unwrap();

        // 3. Verificar rechazo CHECK al intentar insertar 'VENDEDOR'
        db.writer()
            .execute_blocking(|conn| {
                let res = conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('legado', 'h3', 'VENDEDOR', 1, 100)",
                    [],
                );
                assert!(res.is_err(), "CHECK debe rechazar rol VENDEDOR");
                Ok(())
            })
            .unwrap();

        drop(db);
        // 4. Idempotencia al reabrir
        let _db2 = Database::open(&db_path, 5000).unwrap();
    }

    #[test]
    fn migracion_0012_crea_medios_pago_semilla_y_preserva_ventas_historicas() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("erp_pre_0012.db");

        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.pragma_update(None, "foreign_keys", "ON").unwrap();
            super::apply_migrations_up_to(&conn, 11).unwrap();

            conn.execute(
                "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                 VALUES ('caja_hist', 'h1', 'CAJA', 1, 100)",
                [],
            )
            .unwrap();
            let uid = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, abierto_ts, fondo_inicial_centavos, estado)
                 VALUES (?1, 100, 1000, 'ABIERTO')",
                [uid],
            )
            .unwrap();
            let tid = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('hist-key-1', ?1, ?2, 12500, 100)",
                rusqlite::params![tid, uid],
            )
            .unwrap();
        }

        let db = Database::open(&db_path, 5000).unwrap();
        db.reader()
            .query_blocking(|conn| {
                let (sub, rec, tot): (i64, i64, i64) = conn.query_row(
                    "SELECT subtotal_neto_centavos, recargo_total_centavos, total_centavos FROM ventas WHERE idempotency_key = 'hist-key-1'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )?;
                assert_eq!((sub, rec, tot), (12500, 0, 12500));

                let seed_count: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM medios_pago WHERE activo = 1",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(seed_count, 7);
                Ok(())
            })
            .unwrap();

        drop(db);
        let _db2 = Database::open(&db_path, 5000).unwrap();
    }

    #[test]
    fn migracion_0013_usa_rowid_en_fts5_e_indice_lower_en_categorias() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("erp_pre_0013.db");

        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.pragma_update(None, "foreign_keys", "ON").unwrap();
            super::apply_migrations_up_to(&conn, 12).unwrap();

            conn.execute(
                "INSERT INTO categorias (nombre, tipo) VALUES ('Bosch', 'MARCA')",
                [],
            )
            .unwrap();
            let marca_id = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO productos (
                    marca_id, nombre, nombre_normalizado, unidad_medida,
                    permite_fraccion, stock_mili, stock_minimo_mili,
                    costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos,
                    activo, creado_ts
                ) VALUES (?1, 'Taladro Preexistente', 'taladro preexistente', 'UN', 0, 1000, 0, 1000, 2000, 1500, 1, 100)",
                [marca_id],
            )
            .unwrap();
            let pid_pre = conn.last_insert_rowid();

            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, '7790000000011', 'EAN13')",
                [pid_pre],
            )
            .unwrap();
        }

        let db = Database::open(&db_path, 5000).unwrap();
        db.writer()
            .execute_blocking(|conn| {
            // Insertar nuevo producto y código después de 0013
            conn.execute(
                "INSERT INTO productos (
                    nombre, nombre_normalizado, unidad_medida,
                    permite_fraccion, stock_mili, stock_minimo_mili,
                    costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos,
                    activo, creado_ts
                ) VALUES ('Amoladora Nueva', 'amoladora nueva', 'UN', 0, 2000, 0, 2000, 2000, 2500, 1, 200)",
                [],
            )?;
            let pid_new = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, '7790000000028', 'EAN13')",
                [pid_new],
            )?;
            Ok(())
        })
        .unwrap();

        db.reader()
            .query_blocking(|conn| {
                // 1. Verificar que rowid == producto_id en productos_fts para todos los productos
                let mismatch: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM productos_fts WHERE rowid != producto_id",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(mismatch, 0, "productos_fts debe mantener rowid == producto_id");

                let fts_count: i64 =
                    conn.query_row("SELECT COUNT(*) FROM productos_fts", [], |r| r.get(0))?;
                assert_eq!(fts_count, 2);

                // 2. Verificar que LOWER(nombre) usa idx_categorias_nombre_lower
                let mut stmt = conn.prepare(
                    "EXPLAIN QUERY PLAN SELECT id, tipo FROM categorias WHERE LOWER(nombre) = 'bosch'",
                )?;
                let plans: Vec<String> = stmt
                    .query_map([], |r| r.get::<_, String>(3))?
                    .collect::<Result<Vec<_>, _>>()?;
                assert!(
                    plans.iter().any(|p| p.contains("idx_categorias_nombre_lower")),
                    "El plan debe usar idx_categorias_nombre_lower, obtenido: {plans:?}"
                );

                // 3. Verificar búsqueda FTS5 funcional tras la migración
                let hits = crate::db::catalogo_repo::buscar_productos_sync(conn, "taladro", true, 10)
                    .map_err(|e| crate::db::DbError::Migration(e.to_string()))?;
                assert_eq!(hits.len(), 1);
                assert_eq!(hits[0].nombre, "Taladro Preexistente");

                let hits_new = crate::db::catalogo_repo::buscar_productos_sync(conn, "amoladora", true, 10)
                    .map_err(|e| crate::db::DbError::Migration(e.to_string()))?;
                assert_eq!(hits_new.len(), 1);
                assert_eq!(hits_new[0].nombre, "Amoladora Nueva");
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn migracion_0014_crea_pedidos_papelera_e_indices() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("erp_v14.db");

        let db = Database::open(&db_path, 5000).unwrap();
        db.reader()
            .query_blocking(|conn| {
                let has_col: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM pragma_table_info('pedidos') WHERE name = 'en_papelera')",
                    [],
                    |r| r.get(0),
                )?;
                assert!(has_col, "falta columna pedidos.en_papelera");

                let has_table: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'pedidos_papelera')",
                    [],
                    |r| r.get(0),
                )?;
                assert!(has_table, "falta tabla pedidos_papelera");

                for idx_name in [
                    "idx_pedidos_papelera_estado_ts",
                    "idx_pedidos_papelera_pedido_id",
                ] {
                    let exists: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = ?1)",
                        [idx_name],
                        |r| r.get(0),
                    )?;
                    assert!(exists, "falta índice {idx_name}");
                }

                let count_v14: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0014_pedidos_papelera_auditoria'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v14, 1);
                Ok(())
            })
            .unwrap();

        drop(db);
        // Reinicio idempotente
        let _db2 = Database::open(&db_path, 5000).unwrap();
    }

    #[test]
    fn migracion_0015_agrega_contacto_y_producto_proveedores() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("erp_v15.db");

        let db = Database::open(&db_path, 5000).unwrap();
        db.reader()
            .query_blocking(|conn| {
                for col in ["email", "direccion", "contacto_nombre", "notas"] {
                    let has_col: bool = conn.query_row(
                        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('proveedores') WHERE name = ?1)",
                        [col],
                        |r| r.get(0),
                    )?;
                    assert!(has_col, "falta columna proveedores.{col}");
                }

                let has_table: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'producto_proveedores')",
                    [],
                    |r| r.get(0),
                )?;
                assert!(has_table, "falta tabla producto_proveedores");

                let has_idx: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'index' AND name = 'idx_producto_proveedores_proveedor_id')",
                    [],
                    |r| r.get(0),
                )?;
                assert!(has_idx, "falta índice idx_producto_proveedores_proveedor_id");

                let count_v15: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM schema_migrations WHERE version = '0015_proveedores_contacto_y_asignacion'",
                    [],
                    |r| r.get(0),
                )?;
                assert_eq!(count_v15, 1);
                Ok(())
            })
            .unwrap();

        drop(db);
        // Reinicio idempotente
        let _db2 = Database::open(&db_path, 5000).unwrap();
    }
}
