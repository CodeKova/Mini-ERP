use rusqlite::Connection;
use std::time::{SystemTime, UNIX_EPOCH};

use super::DbError;

const INIT_MIGRATION_VERSION: &str = "0001_init";
const INIT_MIGRATION_SQL: &str = include_str!("../../migrations/0001_init.sql");

fn current_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Ejecuta de forma idempotente las migraciones fundacionales dentro de la transacción del escritor.
pub fn run_migrations(conn: &Connection) -> Result<(), DbError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version TEXT PRIMARY KEY,
            applied_ts INTEGER NOT NULL
        );",
    )
    .map_err(|e| DbError::Migration(e.to_string()))?;

    let already_applied: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE version = ?1)",
            [INIT_MIGRATION_VERSION],
            |row| row.get(0),
        )
        .map_err(|e| DbError::Migration(e.to_string()))?;

    if !already_applied {
        conn.execute_batch(INIT_MIGRATION_SQL)
            .map_err(|e| DbError::Migration(e.to_string()))?;

        conn.execute(
            "INSERT INTO schema_migrations (version, applied_ts) VALUES (?1, ?2)",
            rusqlite::params![INIT_MIGRATION_VERSION, current_unix_ts()],
        )
        .map_err(|e| DbError::Migration(e.to_string()))?;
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
                Ok(())
            })
            .unwrap();
    }
}
