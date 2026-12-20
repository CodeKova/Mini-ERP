pub mod backup_repo;
pub mod caja_repo;
pub mod catalogo_repo;
pub mod cc_repo;
pub mod compras_repo;
pub mod csv_repo;
pub mod dashboard_repo;
pub mod devoluciones_repo;
pub mod ingesta_repo;
pub mod inventario_repo;
pub mod mcp_repo;
pub mod medios_pago_repo;
pub mod migrations;
pub mod pedidos_repo;
pub mod proveedores_repo;
pub mod reader;
pub mod remarcador_repo;
pub mod sistema_repo;
pub mod ventas_repo;
pub mod writer;

use rusqlite::Connection;
use std::path::PathBuf;
use thiserror::Error;

pub use reader::DbReader;
pub use writer::DbWriter;

/// Versión mínima obligatoria de SQLite (`>= 3.51.3`).
pub const MIN_SQLITE_VERSION: (u32, u32, u32) = (3, 51, 3);

#[derive(Debug, Error)]
pub enum DbError {
    #[error("versión de SQLite no soportada: actual {actual}, requerida >= {required}")]
    UnsupportedSqliteVersion { actual: String, required: String },
    #[error("soporte FTS5 no está habilitado en SQLite")]
    Fts5Unavailable,
    #[error("falló la verificación de durabilidad SQLite: {0}")]
    DurabilityCheckFailed(String),
    #[error("escritor único ocupado: tiempo de espera agotado")]
    WriterBusyTimeout,
    #[error("operación rechazada por pool de solo lectura: {0}")]
    ReadOnlyViolation(String),
    #[error("error de SQLite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("error del pool de lectura: {0}")]
    Pool(#[from] r2d2::Error),
    #[error("error de E/S: {0}")]
    Io(#[from] std::io::Error),
    #[error("error en migración: {0}")]
    Migration(String),
    #[error("canal interno del escritor cerrado")]
    ChannelClosed,
}

/// Parsea una versión SQLite `major.minor.patch`.
pub fn parse_sqlite_version(version: &str) -> Result<(u32, u32, u32), DbError> {
    let mut parts = version.trim().split('.');
    let major = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or_else(|| DbError::UnsupportedSqliteVersion {
            actual: version.to_string(),
            required: format!("{}.{}.{}", MIN_SQLITE_VERSION.0, MIN_SQLITE_VERSION.1, MIN_SQLITE_VERSION.2),
        })?;
    let minor = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .ok_or_else(|| DbError::UnsupportedSqliteVersion {
            actual: version.to_string(),
            required: format!("{}.{}.{}", MIN_SQLITE_VERSION.0, MIN_SQLITE_VERSION.1, MIN_SQLITE_VERSION.2),
        })?;
    let patch = parts
        .next()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    Ok((major, minor, patch))
}

/// Valida que la versión SQLite cumpla con la mínima requerida.
pub fn validate_sqlite_version(
    actual: &str,
    min_version: (u32, u32, u32),
) -> Result<(u32, u32, u32), DbError> {
    let parsed = parse_sqlite_version(actual)?;
    if parsed < min_version {
        return Err(DbError::UnsupportedSqliteVersion {
            actual: actual.to_string(),
            required: format!("{}.{}.{}", min_version.0, min_version.1, min_version.2),
        });
    }
    Ok(parsed)
}

/// Valida que SQLite haya confirmado `journal_mode = WAL` y `synchronous = 2` (`FULL`).
pub fn validate_durability_pragmas(journal_mode: &str, synchronous: i64) -> Result<(), DbError> {
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(DbError::DurabilityCheckFailed(format!(
            "journal_mode esperado 'wal', obtenido '{journal_mode}'"
        )));
    }
    if synchronous != 2 {
        return Err(DbError::DurabilityCheckFailed(format!(
            "synchronous esperado 2 (FULL), obtenido {synchronous}"
        )));
    }
    Ok(())
}

/// Verifica versión, FTS5, WAL, synchronous=FULL y foreign_keys=ON en una conexión activa.
pub fn verify_connection_durability(
    conn: &Connection,
    min_version: (u32, u32, u32),
) -> Result<(u32, u32, u32), DbError> {
    let version_str: String = conn.query_row("SELECT sqlite_version();", [], |r| r.get(0))?;
    let parsed = validate_sqlite_version(&version_str, min_version)?;

    let fts5_enabled: i64 = conn.query_row(
        "SELECT sqlite_compileoption_used('ENABLE_FTS5');",
        [],
        |r| r.get(0),
    )?;
    if fts5_enabled != 1 {
        return Err(DbError::Fts5Unavailable);
    }

    let journal_mode: String = conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0))?;
    let synchronous: i64 = conn.query_row("PRAGMA synchronous;", [], |r| r.get(0))?;
    validate_durability_pragmas(&journal_mode, synchronous)?;

    let foreign_keys: i64 = conn.query_row("PRAGMA foreign_keys;", [], |r| r.get(0))?;
    if foreign_keys != 1 {
        return Err(DbError::DurabilityCheckFailed(
            "foreign_keys no quedó habilitado".to_string(),
        ));
    }

    Ok(parsed)
}

/// Fachada de persistencia con escritor único serializado y pool de solo lectura.
#[derive(Debug, Clone)]
pub struct Database {
    writer: DbWriter,
    reader: DbReader,
    path: PathBuf,
    busy_timeout_ms: u64,
}

impl Database {
    /// Abre o inicializa la base SQLite en disco, valida invariantes y aplica migraciones v1.
    pub fn open(path: impl Into<PathBuf>, busy_timeout_ms: u64) -> Result<Self, DbError> {
        Self::open_with_min_version(path, busy_timeout_ms, MIN_SQLITE_VERSION)
    }

    /// Variante parametrizada con versión mínima para pruebas *fail-fast*.
    pub fn open_with_min_version(
        path: impl Into<PathBuf>,
        busy_timeout_ms: u64,
        min_version: (u32, u32, u32),
    ) -> Result<Self, DbError> {
        let path = path.into();
        let writer = DbWriter::open(&path, busy_timeout_ms, min_version)?;
        let reader = DbReader::open(&path, busy_timeout_ms)?;
        Ok(Self {
            writer,
            reader,
            path,
            busy_timeout_ms,
        })
    }

    pub fn writer(&self) -> &DbWriter {
        &self.writer
    }

    pub fn reader(&self) -> &DbReader {
        &self.reader
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    pub fn busy_timeout_ms(&self) -> u64 {
        self.busy_timeout_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tempfile::TempDir;

    #[test]
    fn arranque_confirma_version_wal_full_y_fts5() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("test.db"), 5000).unwrap();

        db.reader()
            .query_blocking(|conn| {
                let ver: String = conn.query_row("SELECT sqlite_version();", [], |r| r.get(0))?;
                let parsed = parse_sqlite_version(&ver)?;
                assert!(parsed >= MIN_SQLITE_VERSION, "versión actual {ver}");

                let jm: String = conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0))?;
                assert_eq!(jm.to_ascii_lowercase(), "wal");

                let fk: i64 = conn.query_row("PRAGMA foreign_keys;", [], |r| r.get(0))?;
                assert_eq!(fk, 1);
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn rechazo_fail_fast_version_minima_y_pragmas() {
        let dir = TempDir::new().unwrap();
        let res = Database::open_with_min_version(dir.path().join("v.db"), 5000, (99, 0, 0));
        assert!(matches!(res, Err(DbError::UnsupportedSqliteVersion { .. })));

        assert!(matches!(
            validate_durability_pragmas("delete", 2),
            Err(DbError::DurabilityCheckFailed(_))
        ));
        assert!(matches!(
            validate_durability_pragmas("wal", 1),
            Err(DbError::DurabilityCheckFailed(_))
        ));
    }

    #[test]
    fn pool_lectura_rechaza_escrituras() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("ro.db"), 5000).unwrap();

        let err = db
            .reader()
            .query_blocking(|conn| {
                conn.execute(
                    "INSERT INTO categorias (nombre, tipo) VALUES ('Ferretería', 'RUBRO')",
                    [],
                )?;
                Ok(())
            })
            .unwrap_err();

        assert!(err.to_string().to_lowercase().contains("readonly"));
    }

    #[tokio::test]
    async fn escritor_unico_serializa_concurrencia_y_reporta_timeout() {
        let dir = TempDir::new().unwrap();
        let db = Arc::new(Database::open(dir.path().join("conc.db"), 500).unwrap());

        let mut handles = Vec::new();
        for i in 0..20 {
            let db_clone = Arc::clone(&db);
            handles.push(tokio::spawn(async move {
                db_clone
                    .writer()
                    .execute(move |conn| {
                        conn.execute(
                            "INSERT INTO categorias (nombre, tipo) VALUES (?1, 'RUBRO')",
                            [format!("Cat-{i}")],
                        )?;
                        Ok(())
                    })
                    .await
            }));
        }

        for h in handles {
            h.await.unwrap().unwrap();
        }

        let count: i64 = db
            .reader()
            .query(|conn| {
                Ok(conn.query_row("SELECT COUNT(*) FROM categorias", [], |r| r.get(0))?)
            })
            .await
            .unwrap();
        assert_eq!(count, 20);

        // Simular escritor ocupado más allá del timeout configurado
        let db_busy = Arc::clone(&db);
        let blocker = tokio::spawn(async move {
            db_busy
                .writer()
                .execute(|_conn| {
                    std::thread::sleep(std::time::Duration::from_millis(700));
                    Ok(())
                })
                .await
        });

        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        let timeout_res = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO categorias (nombre, tipo) VALUES ('NoEntra', 'RUBRO')",
                    [],
                )?;
                Ok(())
            })
            .await;

        assert!(matches!(timeout_res, Err(DbError::WriterBusyTimeout)));
        let _ = blocker.await;
    }
}
