pub mod auth_steps;
pub mod money_steps;
pub mod sqlite_steps;

use axum::http::StatusCode;
use erp_mini::config::Config;
use erp_mini::db::{Database, DbError};
use erp_mini::domain::money::{BasisPoints, Centavos, MiliUnidades, MoneyError};
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;
use std::path::PathBuf;
use tempfile::TempDir;

#[derive(Debug, Default, cucumber::World)]
pub struct ErpWorld {
    // SQLite / Persistencia
    pub temp_dir: Option<TempDir>,
    pub db_path: Option<PathBuf>,
    pub db: Option<Database>,
    pub db_init_error: Option<String>,
    pub db_op_error: Option<String>,
    pub db_write_blocked: bool,
    pub invalid_condition: Option<String>,
    pub blocker_handle: Option<tokio::task::JoinHandle<Result<(), DbError>>>,

    // Aritmética monetaria
    pub monto_base: Option<Centavos>,
    pub monto_redondeado: Option<Centavos>,
    pub cantidad_mili: Option<MiliUnidades>,
    pub precio_unitario: Option<Centavos>,
    pub tasa_bp: Option<BasisPoints>,
    pub importe_neto: Option<Centavos>,
    pub recargo_impositivo: Option<Centavos>,
    pub money_error: Option<MoneyError>,

    // Auth / RBAC / Web
    pub session_cookie: Option<String>,
    pub prev_session_cookie: Option<String>,
    pub last_http_status: Option<StatusCode>,
    pub supervisor_user_id: Option<i64>,
    pub pin_valid: Option<bool>,
}

impl ErpWorld {
    pub fn ensure_db(&mut self, busy_timeout_ms: u64) -> &Database {
        if self.db.is_none() {
            let dir = TempDir::new().expect("crear TempDir");
            let path = dir.path().join("erp-bdd.db");
            let db = Database::open(&path, busy_timeout_ms).expect("abrir Database BDD");
            self.temp_dir = Some(dir);
            self.db_path = Some(path);
            self.db = Some(db);
        }
        self.db.as_ref().expect("Database inicializada")
    }

    pub fn build_app(&self) -> axum::Router {
        let db = self.db.clone().expect("Database debe estar inicializada");
        let config = Config {
            db_path: self.db_path.clone().unwrap_or_default(),
            ..Default::default()
        };
        let templates = TemplateEngine::new().expect("cargar templates");
        build_router(AppState {
            db,
            config,
            templates,
        })
    }
}
