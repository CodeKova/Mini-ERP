use rusqlite::{Connection, ErrorCode};
use std::path::Path;
use std::sync::mpsc as std_mpsc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

use super::{verify_connection_durability, DbError};

type BoxedWork = Box<dyn FnOnce(&Connection) -> Result<(), DbError> + Send + 'static>;

enum ReplyChannel {
    Async(oneshot::Sender<Result<(), DbError>>),
    Sync(std_mpsc::SyncSender<Result<(), DbError>>),
}

impl ReplyChannel {
    fn send(self, res: Result<(), DbError>) {
        match self {
            ReplyChannel::Async(tx) => {
                let _ = tx.send(res);
            }
            ReplyChannel::Sync(tx) => {
                let _ = tx.send(res);
            }
        }
    }
}

struct WriterJob {
    work: BoxedWork,
    reply: ReplyChannel,
}

/// Actor escritor único serializado sobre una única conexión SQLite con `BEGIN IMMEDIATE`.
#[derive(Debug, Clone)]
pub struct DbWriter {
    tx: mpsc::Sender<WriterJob>,
    busy_timeout_ms: u64,
}

impl DbWriter {
    /// Abre la conexión de escritura, valida versión/durabilidad y arranca el hilo serializado.
    pub fn open(
        path: &Path,
        busy_timeout_ms: u64,
        min_version: (u32, u32, u32),
    ) -> Result<Self, DbError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }

        let (tx, mut rx) = mpsc::channel::<WriterJob>(128);
        let (init_tx, init_rx) = std_mpsc::sync_channel::<Result<(), DbError>>(1);
        let path_buf = path.to_path_buf();

        std::thread::Builder::new()
            .name("erp-sqlite-writer".to_string())
            .spawn(move || {
                let init_result = (|| -> Result<Connection, DbError> {
                    let conn = Connection::open(&path_buf)?;
                    conn.execute_batch(&format!(
                        "PRAGMA journal_mode = WAL;
                         PRAGMA synchronous = FULL;
                         PRAGMA foreign_keys = ON;
                         PRAGMA busy_timeout = {busy_timeout_ms};"
                    ))?;
                    verify_connection_durability(&conn, min_version)?;
                    run_immediate_tx(&conn, Box::new(super::migrations::run_migrations))?;
                    Ok(conn)
                })();

                let conn = match init_result {
                    Ok(c) => {
                        let _ = init_tx.send(Ok(()));
                        c
                    }
                    Err(e) => {
                        let _ = init_tx.send(Err(e));
                        return;
                    }
                };

                while let Some(job) = rx.blocking_recv() {
                    let res = run_immediate_tx(&conn, job.work);
                    job.reply.send(res);
                }
            })?;

        init_rx.recv().map_err(|_| DbError::ChannelClosed)??;

        Ok(Self {
            tx,
            busy_timeout_ms,
        })
    }

    /// Ejecuta una operación de escritura serializada dentro de `BEGIN IMMEDIATE`.
    pub async fn execute<F, T>(&self, f: F) -> Result<T, DbError>
    where
        F: FnOnce(&Connection) -> Result<T, DbError> + Send + 'static,
        T: Send + 'static,
    {
        let (result_tx, result_rx) = std_mpsc::sync_channel::<T>(1);
        let (reply_tx, reply_rx) = oneshot::channel();

        let job = WriterJob {
            work: Box::new(move |conn| {
                let val = f(conn)?;
                let _ = result_tx.send(val);
                Ok(())
            }),
            reply: ReplyChannel::Async(reply_tx),
        };

        let timeout_dur = Duration::from_millis(self.busy_timeout_ms);

        tokio::time::timeout(timeout_dur, self.tx.send(job))
            .await
            .map_err(|_| DbError::WriterBusyTimeout)?
            .map_err(|_| DbError::ChannelClosed)?;

        let status = tokio::time::timeout(timeout_dur, reply_rx)
            .await
            .map_err(|_| DbError::WriterBusyTimeout)?
            .map_err(|_| DbError::ChannelClosed)?;

        status?;
        result_rx.recv().map_err(|_| DbError::ChannelClosed)
    }

    /// Versión sincrónica para inicialización y comandos CLI locales (segura incluso dentro de Tokio).
    pub fn execute_blocking<F, T>(&self, f: F) -> Result<T, DbError>
    where
        F: FnOnce(&Connection) -> Result<T, DbError> + Send + 'static,
        T: Send + 'static,
    {
        let (result_tx, result_rx) = std_mpsc::sync_channel::<T>(1);
        let (reply_tx, reply_rx) = std_mpsc::sync_channel(1);

        let mut job = Some(WriterJob {
            work: Box::new(move |conn| {
                let val = f(conn)?;
                let _ = result_tx.send(val);
                Ok(())
            }),
            reply: ReplyChannel::Sync(reply_tx),
        });

        let deadline = Instant::now() + Duration::from_millis(self.busy_timeout_ms);
        loop {
            let current = job.take().expect("job presente");
            match self.tx.try_send(current) {
                Ok(()) => break,
                Err(mpsc::error::TrySendError::Full(returned)) => {
                    if Instant::now() >= deadline {
                        return Err(DbError::WriterBusyTimeout);
                    }
                    job = Some(returned);
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(mpsc::error::TrySendError::Closed(_)) => {
                    return Err(DbError::ChannelClosed);
                }
            }
        }

        let status = reply_rx
            .recv_timeout(Duration::from_millis(self.busy_timeout_ms))
            .map_err(|e| match e {
                std_mpsc::RecvTimeoutError::Timeout => DbError::WriterBusyTimeout,
                std_mpsc::RecvTimeoutError::Disconnected => DbError::ChannelClosed,
            })?;

        status?;
        result_rx.recv().map_err(|_| DbError::ChannelClosed)
    }
}

fn map_sqlite_busy(err: rusqlite::Error) -> DbError {
    match err {
        rusqlite::Error::SqliteFailure(f, _)
            if matches!(f.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) =>
        {
            DbError::WriterBusyTimeout
        }
        other => DbError::Sqlite(other),
    }
}

fn run_immediate_tx(conn: &Connection, work: BoxedWork) -> Result<(), DbError> {
    conn.execute_batch("BEGIN IMMEDIATE;").map_err(map_sqlite_busy)?;
    match work(conn) {
        Ok(()) => {
            conn.execute_batch("COMMIT;").map_err(map_sqlite_busy)?;
            Ok(())
        }
        Err(err) => {
            let _ = conn.execute_batch("ROLLBACK;");
            Err(err)
        }
    }
}
