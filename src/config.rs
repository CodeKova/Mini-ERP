use std::net::SocketAddr;
use std::path::PathBuf;

/// Configuración operativa del monolito `erp-mini`.
#[derive(Debug, Clone)]
pub struct Config {
    pub db_path: PathBuf,
    pub bind_addr: SocketAddr,
    pub cookie_secure: bool,
    pub busy_timeout_ms: u64,
    pub session_ttl_hours: u64,
    pub hid_max_interval_ms: u64,
    pub backup_dir: PathBuf,
    pub backup_external_dir: Option<PathBuf>,
    pub backup_schedule_hour: u8,
    pub backup_retention_daily: usize,
    pub backup_retention_weekly: usize,
    pub backup_retention_monthly: usize,
    pub mcp_confirm_ttl_secs: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            db_path: PathBuf::from("./data/erp-mini.db"),
            bind_addr: "0.0.0.0:3000".parse().expect("dirección por defecto válida"),
            cookie_secure: false,
            busy_timeout_ms: 5000,
            session_ttl_hours: 12,
            hid_max_interval_ms: 65,
            backup_dir: PathBuf::from("./data/backups"),
            backup_external_dir: None,
            backup_schedule_hour: 3,
            backup_retention_daily: 7,
            backup_retention_weekly: 4,
            backup_retention_monthly: 12,
            mcp_confirm_ttl_secs: 900,
        }
    }
}

impl Config {
    /// Carga la configuración desde variables de entorno con valores por defecto seguros para LAN.
    pub fn from_env() -> Result<Self, String> {
        let mut cfg = Self::default();

        if let Ok(v) = std::env::var("ERP_DB_PATH") {
            if !v.trim().is_empty() {
                cfg.db_path = PathBuf::from(v);
            }
        }
        if let Ok(v) = std::env::var("ERP_BIND_ADDR") {
            if !v.trim().is_empty() {
                cfg.bind_addr = v
                    .parse()
                    .map_err(|e| format!("ERP_BIND_ADDR inválido '{v}': {e}"))?;
            }
        }
        if let Ok(v) = std::env::var("ERP_COOKIE_SECURE") {
            cfg.cookie_secure = matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes");
        }
        if let Ok(v) = std::env::var("ERP_BUSY_TIMEOUT_MS") {
            if !v.trim().is_empty() {
                cfg.busy_timeout_ms = v
                    .parse()
                    .map_err(|e| format!("ERP_BUSY_TIMEOUT_MS inválido '{v}': {e}"))?;
            }
        }
        if let Ok(v) = std::env::var("ERP_SESSION_TTL_HOURS") {
            if !v.trim().is_empty() {
                cfg.session_ttl_hours = v
                    .parse()
                    .map_err(|e| format!("ERP_SESSION_TTL_HOURS inválido '{v}': {e}"))?;
            }
        }
        if let Ok(v) = std::env::var("ERP_HID_MAX_INTERVAL_MS") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                let parsed: u64 = trimmed
                    .parse()
                    .map_err(|e| format!("ERP_HID_MAX_INTERVAL_MS inválido '{v}': {e}"))?;
                if parsed == 0 {
                    return Err("ERP_HID_MAX_INTERVAL_MS debe ser mayor a 0".to_string());
                }
                cfg.hid_max_interval_ms = parsed;
            }
        }
        if let Ok(v) = std::env::var("ERP_BACKUP_DIR") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                cfg.backup_dir = PathBuf::from(trimmed);
            }
        }
        if let Ok(v) = std::env::var("ERP_BACKUP_EXTERNAL_DIR") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                cfg.backup_external_dir = Some(PathBuf::from(trimmed));
            }
        }
        if let Ok(v) = std::env::var("ERP_BACKUP_SCHEDULE_HOUR") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                let parsed: u8 = trimmed
                    .parse()
                    .map_err(|e| format!("ERP_BACKUP_SCHEDULE_HOUR inválido '{v}': {e}"))?;
                if parsed > 23 {
                    return Err("ERP_BACKUP_SCHEDULE_HOUR debe estar entre 0 y 23".to_string());
                }
                cfg.backup_schedule_hour = parsed;
            }
        }
        if let Ok(v) = std::env::var("ERP_BACKUP_RETENTION_DAILY") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                let parsed: usize = trimmed
                    .parse()
                    .map_err(|e| format!("ERP_BACKUP_RETENTION_DAILY inválido '{v}': {e}"))?;
                if parsed == 0 {
                    return Err("ERP_BACKUP_RETENTION_DAILY debe ser mayor a 0".to_string());
                }
                cfg.backup_retention_daily = parsed;
            }
        }
        if let Ok(v) = std::env::var("ERP_BACKUP_RETENTION_WEEKLY") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                let parsed: usize = trimmed
                    .parse()
                    .map_err(|e| format!("ERP_BACKUP_RETENTION_WEEKLY inválido '{v}': {e}"))?;
                if parsed == 0 {
                    return Err("ERP_BACKUP_RETENTION_WEEKLY debe ser mayor a 0".to_string());
                }
                cfg.backup_retention_weekly = parsed;
            }
        }
        if let Ok(v) = std::env::var("ERP_BACKUP_RETENTION_MONTHLY") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                let parsed: usize = trimmed
                    .parse()
                    .map_err(|e| format!("ERP_BACKUP_RETENTION_MONTHLY inválido '{v}': {e}"))?;
                if parsed == 0 {
                    return Err("ERP_BACKUP_RETENTION_MONTHLY debe ser mayor a 0".to_string());
                }
                cfg.backup_retention_monthly = parsed;
            }
        }
        if let Ok(v) = std::env::var("ERP_MCP_CONFIRM_TTL_SECS") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                let parsed: u64 = trimmed
                    .parse()
                    .map_err(|e| format!("ERP_MCP_CONFIRM_TTL_SECS inválido '{v}': {e}"))?;
                if parsed == 0 {
                    return Err("ERP_MCP_CONFIRM_TTL_SECS debe ser mayor a 0".to_string());
                }
                cfg.mcp_confirm_ttl_secs = parsed;
            }
        }

        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn config_default_tiene_hid_65ms() {
        let cfg = Config::default();
        assert_eq!(cfg.hid_max_interval_ms, 65);
    }

    #[test]
    fn config_hid_env_valida_y_rechaza_cero_o_texto() {
        let _guard = ENV_LOCK.lock().unwrap();
        std::env::set_var("ERP_HID_MAX_INTERVAL_MS", "80");
        let cfg = Config::from_env().unwrap();
        assert_eq!(cfg.hid_max_interval_ms, 80);

        std::env::set_var("ERP_HID_MAX_INTERVAL_MS", "0");
        assert!(Config::from_env().is_err());

        std::env::set_var("ERP_HID_MAX_INTERVAL_MS", "abc");
        assert!(Config::from_env().is_err());

        std::env::remove_var("ERP_HID_MAX_INTERVAL_MS");
    }

    #[test]
    fn config_backup_defaults_y_validaciones() {
        let _guard = ENV_LOCK.lock().unwrap();
        let cfg = Config::default();
        assert_eq!(cfg.backup_dir, PathBuf::from("./data/backups"));
        assert_eq!(cfg.backup_schedule_hour, 3);
        assert_eq!(cfg.backup_retention_daily, 7);
        assert_eq!(cfg.backup_retention_weekly, 4);
        assert_eq!(cfg.backup_retention_monthly, 12);

        std::env::set_var("ERP_BACKUP_SCHEDULE_HOUR", "24");
        assert!(Config::from_env().is_err());
        std::env::remove_var("ERP_BACKUP_SCHEDULE_HOUR");
    }

    #[test]
    fn config_mcp_confirm_ttl_defaults_y_validaciones() {
        let _guard = ENV_LOCK.lock().unwrap();
        let cfg = Config::default();
        assert_eq!(cfg.mcp_confirm_ttl_secs, 900);

        std::env::set_var("ERP_MCP_CONFIRM_TTL_SECS", "1200");
        let cfg_custom = Config::from_env().unwrap();
        assert_eq!(cfg_custom.mcp_confirm_ttl_secs, 1200);

        std::env::set_var("ERP_MCP_CONFIRM_TTL_SECS", "0");
        assert!(Config::from_env().is_err());

        std::env::set_var("ERP_MCP_CONFIRM_TTL_SECS", "abc");
        assert!(Config::from_env().is_err());

        std::env::remove_var("ERP_MCP_CONFIRM_TTL_SECS");
    }
}
