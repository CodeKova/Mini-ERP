use r2d2::{CustomizeConnection, Pool};
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::Connection;
use std::path::Path;
use std::time::Duration;

use super::DbError;

#[derive(Debug, Clone, Copy)]
struct ReadOnlyCustomizer {
    busy_timeout_ms: u64,
}

impl CustomizeConnection<Connection, rusqlite::Error> for ReadOnlyCustomizer {
    fn on_acquire(&self, conn: &mut Connection) -> Result<(), rusqlite::Error> {
        conn.execute_batch(&format!(
            "PRAGMA query_only = ON;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = {};",
            self.busy_timeout_ms
        ))
    }
}

/// Pool independiente de solo lectura (`PRAGMA query_only = ON`).
#[derive(Debug, Clone)]
pub struct DbReader {
    pool: Pool<SqliteConnectionManager>,
}

impl DbReader {
    pub fn open(path: &Path, busy_timeout_ms: u64) -> Result<Self, DbError> {
        let manager = SqliteConnectionManager::file(path);
        let pool = Pool::builder()
            .max_size(8)
            .connection_timeout(Duration::from_millis(busy_timeout_ms))
            .connection_customizer(Box::new(ReadOnlyCustomizer { busy_timeout_ms }))
            .build(manager)?;
        Ok(Self { pool })
    }

    /// Ejecuta una consulta de solo lectura fuera del actor escritor.
    pub async fn query<F, T>(&self, f: F) -> Result<T, DbError>
    where
        F: FnOnce(&Connection) -> Result<T, DbError> + Send + 'static,
        T: Send + 'static,
    {
        let pool = self.pool.clone();
        tokio::task::spawn_blocking(move || {
            let conn = pool.get()?;
            f(&conn)
        })
        .await
        .map_err(|_| DbError::ChannelClosed)?
    }

    /// Ejecuta una consulta sincrónica de solo lectura.
    pub fn query_blocking<F, T>(&self, f: F) -> Result<T, DbError>
    where
        F: FnOnce(&Connection) -> Result<T, DbError>,
    {
        let conn = self.pool.get()?;
        f(&conn)
    }
}
