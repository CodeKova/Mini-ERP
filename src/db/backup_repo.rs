use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::config::Config;
use crate::db::{Database, DbError};
use crate::domain::backups::{
    formatear_nombre_backup, seleccionar_backups_a_eliminar, BackupError, BackupPoliticaGfs,
    BackupRegistro, BackupResultado, EstadoBackup, OrigenBackup,
};

fn now_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Coordinador en proceso para garantizar exclusión mutua en la ejecución de backups.
#[derive(Debug, Clone, Default)]
pub struct BackupCoordinator {
    lock: Arc<Mutex<()>>,
}

impl BackupCoordinator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn try_acquire(&self) -> Option<OwnedMutexGuard<()>> {
        self.lock.clone().try_lock_owned().ok()
    }
}

#[derive(Debug, Clone)]
pub struct BackupOpciones {
    pub backup_dir: PathBuf,
    pub external_dir: Option<PathBuf>,
    pub politica_gfs: BackupPoliticaGfs,
}

impl BackupOpciones {
    pub fn from_config(config: &Config) -> Self {
        Self {
            backup_dir: config.backup_dir.clone(),
            external_dir: config.backup_external_dir.clone(),
            politica_gfs: BackupPoliticaGfs {
                daily: config.backup_retention_daily,
                weekly: config.backup_retention_weekly,
                monthly: config.backup_retention_monthly,
            },
        }
    }
}

fn limpiar_archivo_tmp(tmp_path: &Path) {
    let _ = std::fs::remove_file(tmp_path);
    let base = tmp_path.to_string_lossy();
    let _ = std::fs::remove_file(format!("{base}-wal"));
    let _ = std::fs::remove_file(format!("{base}-shm"));
}

fn generar_rutas_backup(backup_dir: &Path, ts: i64) -> (String, PathBuf, PathBuf) {
    let base_name = formatear_nombre_backup(ts);
    let stem = base_name.trim_end_matches(".db");
    let mut candidate = base_name.clone();
    let mut idx = 1_usize;
    while backup_dir.join(&candidate).exists() {
        candidate = format!("{stem}_{idx}.db");
        idx += 1;
    }
    let final_path = backup_dir.join(&candidate);
    let tmp_path = backup_dir.join(format!("{candidate}.tmp"));
    (candidate, tmp_path, final_path)
}

/// Aplica retención GFS (`7d / 4s / 12m`) sobre los archivos `backup_*.db` de `dir`.
pub fn aplicar_poda_gfs_en_directorio(
    dir: &Path,
    politica: BackupPoliticaGfs,
    proteger: Option<&str>,
) -> Result<Vec<String>, BackupError> {
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut archivos = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| BackupError::Io(e.to_string()))?;
    for entry in entries {
        let entry = entry.map_err(|e| BackupError::Io(e.to_string()))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(nombre) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !nombre.starts_with("backup_") || !nombre.ends_with(".db") {
            continue;
        }
        let mtime = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        archivos.push((nombre.to_string(), mtime));
    }

    let a_eliminar = seleccionar_backups_a_eliminar(&archivos, politica, proteger);
    let mut eliminados = Vec::new();
    for nombre in a_eliminar {
        let path = dir.join(&nombre);
        if std::fs::remove_file(&path).is_ok() {
            eliminados.push(nombre);
        }
    }
    Ok(eliminados)
}

#[allow(clippy::too_many_arguments)]
async fn registrar_historial_backup(
    db: &Database,
    creado_ts: i64,
    origen: OrigenBackup,
    estado: EstadoBackup,
    ruta_local: Option<String>,
    ruta_externa: Option<String>,
    tamano_bytes: i64,
    ventas_count: i64,
    integrity_check_ok: bool,
    foreign_key_check_ok: bool,
    duracion_ms: i64,
    detalle_error: Option<String>,
    usuario_id: Option<i64>,
) -> Result<i64, BackupError> {
    let origen_str = origen.as_str().to_string();
    let estado_str = estado.as_str().to_string();
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO backup_historial (
                    creado_ts, origen, estado, ruta_local, ruta_externa,
                    tamano_bytes, ventas_count, integrity_check_ok, foreign_key_check_ok,
                    duracion_ms, detalle_error, usuario_id
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                params![
                    creado_ts,
                    origen_str,
                    estado_str,
                    ruta_local,
                    ruta_externa,
                    tamano_bytes,
                    ventas_count,
                    if integrity_check_ok { 1 } else { 0 },
                    if foreign_key_check_ok { 1 } else { 0 },
                    duracion_ms,
                    detalle_error,
                    usuario_id,
                ],
            )
            .map_err(DbError::from)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .map_err(BackupError::Db)
}

/// Ejecuta la rutina completa de backup 3-2-1 usando `VACUUM INTO` en conexión snapshot dedicada.
pub async fn ejecutar_backup_321(
    db: &Database,
    coordinator: &BackupCoordinator,
    opciones: &BackupOpciones,
    origen: OrigenBackup,
    usuario_id: Option<i64>,
) -> Result<BackupResultado, BackupError> {
    let _guard = coordinator
        .try_acquire()
        .ok_or(BackupError::ConcurrenciaActiva)?;

    let inicio = Instant::now();
    let ts = now_unix_ts();

    let ultimo_ventas_max: i64 = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT COALESCE(MAX(ventas_count), 0)
                 FROM backup_historial
                 WHERE estado IN ('OK', 'COPIA_EXTERNA_PENDIENTE')",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .map_err(BackupError::Db)?;

    let db_path = db.path().clone();
    let busy_timeout_ms = db.busy_timeout_ms();
    let opciones_clon = opciones.clone();

    let snapshot_res = tokio::task::spawn_blocking(move || {
        ejecutar_snapshot_y_validacion(
            &db_path,
            busy_timeout_ms,
            &opciones_clon,
            ts,
            ultimo_ventas_max,
        )
    })
    .await
    .map_err(|e| BackupError::Io(format!("error en tarea de backup: {e}")))?;

    let duracion_ms = inicio.elapsed().as_millis() as i64;

    match snapshot_res {
        Ok(ok) => {
            let registro_id = registrar_historial_backup(
                db,
                ts,
                origen,
                ok.estado,
                Some(ok.ruta_local.clone()),
                ok.ruta_externa.clone(),
                ok.tamano_bytes,
                ok.ventas_count,
                true,
                true,
                duracion_ms,
                ok.detalle_error.clone(),
                usuario_id,
            )
            .await?;

            Ok(BackupResultado {
                registro_id,
                origen: origen.as_str().to_string(),
                estado: ok.estado.as_str().to_string(),
                ruta_local: Some(ok.ruta_local),
                ruta_externa: ok.ruta_externa,
                tamano_bytes: ok.tamano_bytes,
                ventas_count: ok.ventas_count,
                duracion_ms,
                archivos_podados: ok.archivos_podados,
                detalle_error: ok.detalle_error,
            })
        }
        Err(fail) => {
            let _ = registrar_historial_backup(
                db,
                ts,
                origen,
                EstadoBackup::Fallido,
                None,
                None,
                0,
                fail.ventas_count,
                fail.integrity_ok,
                fail.fk_ok,
                duracion_ms,
                Some(fail.error.to_string()),
                usuario_id,
            )
            .await;
            Err(fail.error)
        }
    }
}

struct SnapshotOk {
    estado: EstadoBackup,
    ruta_local: String,
    ruta_externa: Option<String>,
    tamano_bytes: i64,
    ventas_count: i64,
    archivos_podados: usize,
    detalle_error: Option<String>,
}

pub struct SnapshotFail {
    pub error: BackupError,
    pub ventas_count: i64,
    pub integrity_ok: bool,
    pub fk_ok: bool,
}

fn ejecutar_snapshot_y_validacion(
    db_path: &Path,
    busy_timeout_ms: u64,
    opciones: &BackupOpciones,
    ts: i64,
    ultimo_ventas_max: i64,
) -> Result<SnapshotOk, SnapshotFail> {
    if let Err(e) = std::fs::create_dir_all(&opciones.backup_dir) {
        return Err(SnapshotFail {
            error: BackupError::Io(e.to_string()),
            ventas_count: 0,
            integrity_ok: false,
            fk_ok: false,
        });
    }

    let (filename, tmp_path, final_path) = generar_rutas_backup(&opciones.backup_dir, ts);
    let tmp_str = tmp_path.to_string_lossy().to_string();

    // Conexión snapshot dedicada en el mismo proceso OS, fuera de DbWriter y sin transacción explícita.
    let snap_conn = match Connection::open(db_path) {
        Ok(c) => c,
        Err(e) => {
            return Err(SnapshotFail {
                error: BackupError::Db(DbError::Sqlite(e)),
                ventas_count: 0,
                integrity_ok: false,
                fk_ok: false,
            })
        }
    };
    if let Err(e) = snap_conn.busy_timeout(Duration::from_millis(busy_timeout_ms)) {
        return Err(SnapshotFail {
            error: BackupError::Db(DbError::Sqlite(e)),
            ventas_count: 0,
            integrity_ok: false,
            fk_ok: false,
        });
    }
    if let Err(e) = snap_conn.execute("VACUUM INTO ?1", [&tmp_str]) {
        drop(snap_conn);
        limpiar_archivo_tmp(&tmp_path);
        return Err(SnapshotFail {
            error: BackupError::Db(DbError::Sqlite(e)),
            ventas_count: 0,
            integrity_ok: false,
            fk_ok: false,
        });
    }
    drop(snap_conn);

    // Validación aislada sobre el archivo temporal .tmp
    let validacion = validar_copia_aislada(&tmp_path, ultimo_ventas_max);
    let ventas_count = match validacion {
        Ok(v) => v,
        Err(fail) => {
            limpiar_archivo_tmp(&tmp_path);
            return Err(fail);
        }
    };

    if let Err(e) = std::fs::rename(&tmp_path, &final_path) {
        limpiar_archivo_tmp(&tmp_path);
        return Err(SnapshotFail {
            error: BackupError::Io(format!("no se pudo renombrar backup temporal: {e}")),
            ventas_count,
            integrity_ok: true,
            fk_ok: true,
        });
    }

    let tamano_bytes = std::fs::metadata(&final_path)
        .map(|m| m.len() as i64)
        .unwrap_or(0);

    let podados = aplicar_poda_gfs_en_directorio(
        &opciones.backup_dir,
        opciones.politica_gfs,
        Some(&filename),
    )
    .map(|v| v.len())
    .unwrap_or(0);

    let mut estado = EstadoBackup::Ok;
    let mut ruta_externa = None;
    let mut detalle_error = None;

    if let Some(ext_dir) = &opciones.external_dir {
        if ext_dir.exists() && ext_dir.is_dir() {
            let dest = ext_dir.join(&filename);
            match std::fs::copy(&final_path, &dest) {
                Ok(_) => {
                    ruta_externa = Some(dest.to_string_lossy().to_string());
                }
                Err(e) => {
                    estado = EstadoBackup::CopiaExternaPendiente;
                    detalle_error = Some(format!("falló copia a destino externo: {e}"));
                }
            }
        } else {
            estado = EstadoBackup::CopiaExternaPendiente;
            detalle_error = Some(format!(
                "destino externo inaccesible o desmontado: {}",
                ext_dir.display()
            ));
        }
    }

    Ok(SnapshotOk {
        estado,
        ruta_local: final_path.to_string_lossy().to_string(),
        ruta_externa,
        tamano_bytes,
        ventas_count,
        archivos_podados: podados,
        detalle_error,
    })
}

/// Valida `PRAGMA integrity_check;`, `PRAGMA foreign_key_check;` y conteo de `ventas`.
/// Cierra la conexión explícitamente antes de retornar.
pub fn validar_copia_aislada(path: &Path, ultimo_ventas_max: i64) -> Result<i64, SnapshotFail> {
    let conn = match Connection::open(path) {
        Ok(c) => c,
        Err(e) => {
            return Err(SnapshotFail {
                error: BackupError::IntegridadFallida(e.to_string()),
                ventas_count: 0,
                integrity_ok: false,
                fk_ok: false,
            })
        }
    };

    let integrity_rows: Vec<String> = match conn.prepare("PRAGMA integrity_check;") {
        Ok(mut stmt) => stmt
            .query_map([], |r| r.get::<_, String>(0))
            .and_then(|it| it.collect::<Result<Vec<_>, _>>())
            .unwrap_or_else(|e| vec![e.to_string()]),
        Err(e) => vec![e.to_string()],
    };

    if integrity_rows.len() != 1 || !integrity_rows[0].eq_ignore_ascii_case("ok") {
        let msg = integrity_rows.join("; ");
        drop(conn);
        return Err(SnapshotFail {
            error: BackupError::IntegridadFallida(msg),
            ventas_count: 0,
            integrity_ok: false,
            fk_ok: false,
        });
    }

    let fk_violations: usize = match conn.prepare("PRAGMA foreign_key_check;") {
        Ok(mut stmt) => stmt
            .query_map([], |_r| Ok(()))
            .map(|it| it.count())
            .unwrap_or(1),
        Err(_) => 1,
    };

    if fk_violations > 0 {
        drop(conn);
        return Err(SnapshotFail {
            error: BackupError::ForeignKeysFallidas(fk_violations),
            ventas_count: 0,
            integrity_ok: true,
            fk_ok: false,
        });
    }

    let ventas_count: i64 = match conn.query_row("SELECT COUNT(*) FROM ventas", [], |r| r.get(0)) {
        Ok(c) => c,
        Err(e) => {
            drop(conn);
            return Err(SnapshotFail {
                error: BackupError::IntegridadFallida(format!(
                    "no se pudo consultar tabla ventas: {e}"
                )),
                ventas_count: 0,
                integrity_ok: true,
                fk_ok: true,
            });
        }
    };

    drop(conn);

    if ventas_count < ultimo_ventas_max {
        return Err(SnapshotFail {
            error: BackupError::VentasDecrecientes {
                actual: ventas_count,
                previo_max: ultimo_ventas_max,
            },
            ventas_count,
            integrity_ok: true,
            fk_ok: true,
        });
    }

    Ok(ventas_count)
}

/// Lista los últimos registros de `backup_historial` desde `DbReader`.
pub async fn listar_historial_backups(
    db: &Database,
    limit: usize,
) -> Result<Vec<BackupRegistro>, BackupError> {
    let lim = limit.clamp(1, 200) as i64;
    db.reader()
        .query(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT id, creado_ts, origen, estado, ruta_local, ruta_externa,
                        tamano_bytes, ventas_count, integrity_check_ok, foreign_key_check_ok,
                        duracion_ms, detalle_error, usuario_id
                 FROM backup_historial
                 ORDER BY creado_ts DESC, id DESC
                 LIMIT ?1",
            )?;
            let rows = stmt
                .query_map([lim], |r| {
                    Ok(BackupRegistro {
                        id: r.get(0)?,
                        creado_ts: r.get(1)?,
                        origen: r.get(2)?,
                        estado: r.get(3)?,
                        ruta_local: r.get(4)?,
                        ruta_externa: r.get(5)?,
                        tamano_bytes: r.get(6)?,
                        ventas_count: r.get(7)?,
                        integrity_check_ok: r.get::<_, i64>(8)? != 0,
                        foreign_key_check_ok: r.get::<_, i64>(9)? != 0,
                        duracion_ms: r.get(10)?,
                        detalle_error: r.get(11)?,
                        usuario_id: r.get(12)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(rows)
        })
        .await
        .map_err(BackupError::Db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn vacuum_into_crea_backup_valido_y_maneja_destino_externo_desconectado() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("erp.db"), 5000).unwrap();
        let coord = BackupCoordinator::new();
        let local_dir = dir.path().join("backups");
        let ext_inexistente = dir.path().join("usb_desconectado");

        let opciones = BackupOpciones {
            backup_dir: local_dir.clone(),
            external_dir: Some(ext_inexistente),
            politica_gfs: BackupPoliticaGfs::default(),
        };

        let res = ejecutar_backup_321(&db, &coord, &opciones, OrigenBackup::Manual, None)
            .await
            .unwrap();
        assert_eq!(res.estado, "COPIA_EXTERNA_PENDIENTE");
        let ruta_local = PathBuf::from(res.ruta_local.unwrap());
        assert!(ruta_local.exists());
        assert!(!PathBuf::from(format!("{}.tmp", ruta_local.display())).exists());
    }

    #[tokio::test]
    async fn rechaza_ventas_decrecientes_borra_tmp_y_registra_fallido() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("erp.db"), 5000).unwrap();
        let coord = BackupCoordinator::new();
        let local_dir = dir.path().join("backups");

        // Simular backup previo con 5 ventas cuando la base actual tiene 0 ventas
        db.writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO backup_historial (creado_ts, origen, estado, ventas_count, integrity_check_ok, foreign_key_check_ok)
                     VALUES (100, 'MANUAL', 'OK', 5, 1, 1)",
                    [],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let opciones = BackupOpciones {
            backup_dir: local_dir.clone(),
            external_dir: None,
            politica_gfs: BackupPoliticaGfs::default(),
        };

        let err = ejecutar_backup_321(&db, &coord, &opciones, OrigenBackup::Cli, None)
            .await
            .unwrap_err();
        assert!(matches!(err, BackupError::VentasDecrecientes { .. }));

        // No debe quedar ningún .tmp en disco
        let tmps: Vec<_> = std::fs::read_dir(&local_dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(tmps.is_empty());

        let hist = listar_historial_backups(&db, 10).await.unwrap();
        assert_eq!(hist[0].estado, "FALLIDO");
    }

    #[tokio::test]
    async fn concurrencia_en_coordinador_rechaza_segundo_backup() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("erp.db"), 5000).unwrap();
        let coord = BackupCoordinator::new();
        let _active = coord.try_acquire().unwrap();

        let opciones = BackupOpciones {
            backup_dir: dir.path().join("backups"),
            external_dir: None,
            politica_gfs: BackupPoliticaGfs::default(),
        };

        let err = ejecutar_backup_321(&db, &coord, &opciones, OrigenBackup::Manual, None)
            .await
            .unwrap_err();
        assert!(matches!(err, BackupError::ConcurrenciaActiva));
    }
}
