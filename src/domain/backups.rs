use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;

use crate::db::DbError;
use crate::domain::dashboard::{civil_from_days, days_from_civil};

#[derive(Debug, Error)]
pub enum BackupError {
    #[error("ya existe un backup en ejecución")]
    ConcurrenciaActiva,
    #[error("falló la verificación de integridad del backup: {0}")]
    IntegridadFallida(String),
    #[error("el backup contiene {0} violaciones de claves foráneas")]
    ForeignKeysFallidas(usize),
    #[error("conteo de ventas decreciente en backup (actual: {actual}, previo máximo: {previo_max})")]
    VentasDecrecientes { actual: i64, previo_max: i64 },
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
    #[error("error de E/S en backup: {0}")]
    Io(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrigenBackup {
    Scheduler,
    Cli,
    Manual,
}

impl OrigenBackup {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Scheduler => "SCHEDULER",
            Self::Cli => "CLI",
            Self::Manual => "MANUAL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EstadoBackup {
    Ok,
    CopiaExternaPendiente,
    Fallido,
}

impl EstadoBackup {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::CopiaExternaPendiente => "COPIA_EXTERNA_PENDIENTE",
            Self::Fallido => "FALLIDO",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupPoliticaGfs {
    pub daily: usize,
    pub weekly: usize,
    pub monthly: usize,
}

impl Default for BackupPoliticaGfs {
    fn default() -> Self {
        Self {
            daily: 7,
            weekly: 4,
            monthly: 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRegistro {
    pub id: i64,
    pub creado_ts: i64,
    pub origen: String,
    pub estado: String,
    pub ruta_local: Option<String>,
    pub ruta_externa: Option<String>,
    pub tamano_bytes: i64,
    pub ventas_count: i64,
    pub integrity_check_ok: bool,
    pub foreign_key_check_ok: bool,
    pub duracion_ms: i64,
    pub detalle_error: Option<String>,
    pub usuario_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupResultado {
    pub registro_id: i64,
    pub origen: String,
    pub estado: String,
    pub ruta_local: Option<String>,
    pub ruta_externa: Option<String>,
    pub tamano_bytes: i64,
    pub ventas_count: i64,
    pub duracion_ms: i64,
    pub archivos_podados: usize,
    pub detalle_error: Option<String>,
}

/// Formatea un nombre de archivo de backup `backup_YYYYMMDD_HHMMSS.db` a partir de un timestamp UNIX.
pub fn formatear_nombre_backup(ts: i64) -> String {
    let days = ts.div_euclid(86_400);
    let secs_of_day = ts.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let hh = secs_of_day / 3600;
    let mm = (secs_of_day % 3600) / 60;
    let ss = secs_of_day % 60;
    format!("backup_{y:04}{m:02}{d:02}_{hh:02}{mm:02}{ss:02}.db")
}

/// Extrae `(año, mes, día)` si el nombre sigue el patrón `backup_YYYYMMDD_...db`.
pub fn parsear_fecha_backup(nombre: &str) -> Option<(i64, u32, u32)> {
    let rest = nombre.strip_prefix("backup_")?;
    if !nombre.ends_with(".db") || rest.len() < 8 {
        return None;
    }
    let date_part = &rest[..8];
    if !date_part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let y: i64 = date_part[0..4].parse().ok()?;
    let m: u32 = date_part[4..6].parse().ok()?;
    let d: u32 = date_part[6..8].parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some((y, m, d))
}

/// Algoritmo puro de retención GFS (`7d / 4s / 12m`).
/// Recibe pares `(nombre_archivo, timestamp_orden)` y retorna los nombres a eliminar.
pub fn seleccionar_backups_a_eliminar(
    archivos: &[(String, i64)],
    politica: BackupPoliticaGfs,
    proteger: Option<&str>,
) -> Vec<String> {
    let mut ordenados = archivos.to_vec();
    ordenados.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));

    let mut dias_vistos: HashSet<(i64, u32, u32)> = HashSet::new();
    let mut semanas_vistas: HashSet<i64> = HashSet::new();
    let mut meses_vistos: HashSet<(i64, u32)> = HashSet::new();
    let mut eliminar = Vec::new();

    for (nombre, ts) in ordenados {
        if proteger == Some(nombre.as_str()) {
            continue;
        }

        let (y, m, d) = parsear_fecha_backup(&nombre)
            .unwrap_or_else(|| civil_from_days(ts.div_euclid(86_400)));
        let day_index = days_from_civil(y, m as i64, d as i64);
        let week_bucket = day_index.div_euclid(7);
        let month_bucket = (y, m);
        let day_bucket = (y, m, d);

        let mut conservar = false;

        if !dias_vistos.contains(&day_bucket) && dias_vistos.len() < politica.daily {
            dias_vistos.insert(day_bucket);
            conservar = true;
        }
        if !semanas_vistas.contains(&week_bucket) && semanas_vistas.len() < politica.weekly {
            semanas_vistas.insert(week_bucket);
            conservar = true;
        }
        if !meses_vistos.contains(&month_bucket) && meses_vistos.len() < politica.monthly {
            meses_vistos.insert(month_bucket);
            conservar = true;
        }

        if !conservar {
            eliminar.push(nombre);
        }
    }

    eliminar
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gfs_conserva_7_diarios_4_semanales_12_mensuales() {
        let base_day = days_from_civil(2026, 12, 16);
        let mut archivos = Vec::new();
        // 400 días consecutivos hacia atrás
        for offset in 0..400 {
            let ts = (base_day - offset) * 86_400 + 3 * 3600;
            archivos.push((formatear_nombre_backup(ts), ts));
        }

        let politica = BackupPoliticaGfs {
            daily: 7,
            weekly: 4,
            monthly: 12,
        };
        let a_eliminar = seleccionar_backups_a_eliminar(&archivos, politica, None);
        let conservados = archivos.len() - a_eliminar.len();

        // Con 400 días continuos, hay al menos 7 diarios + semanas/meses distintos (<= 23 conservados)
        assert!((12..=23).contains(&conservados), "conservados={conservados}");
        assert!(a_eliminar.len() > 370);
    }

    #[test]
    fn gfs_nunca_elimina_archivo_protegido() {
        let ts = days_from_civil(2025, 1, 1) * 86_400;
        let mut archivos = vec![("backup_20250101_000000.db".to_string(), ts)];
        for i in 1..=15 {
            let t = days_from_civil(2026, 12, i) * 86_400;
            archivos.push((formatear_nombre_backup(t), t));
        }
        let eliminar = seleccionar_backups_a_eliminar(
            &archivos,
            BackupPoliticaGfs {
                daily: 1,
                weekly: 1,
                monthly: 1,
            },
            Some("backup_20250101_000000.db"),
        );
        assert!(!eliminar.contains(&"backup_20250101_000000.db".to_string()));
    }
}
