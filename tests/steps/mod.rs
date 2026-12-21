pub mod admin_catalogo_steps;
pub mod admin_config_steps;
pub mod admin_operacion_steps;
pub mod admin_sistema_steps;
pub mod api_ingesta_steps;
pub mod mcp_ingesta_steps;
pub mod auth_steps;
pub mod caja_autosuma_steps;
pub mod caja_steps;
pub mod catalogo_steps;
pub mod cc_steps;
pub mod compras_steps;
pub mod dashboard_backups_steps;
pub mod devoluciones_steps;
pub mod docs_sepa_steps;
pub mod medios_pago_steps;
pub mod money_steps;
pub mod pedidos_papelera_steps;
pub mod pedidos_steps;
pub mod pos_mostrador_steps;
pub mod remarcador_csv_steps;
pub mod sqlite_steps;
pub mod ui_paridad_consola_gerencial_steps;
pub mod ui_paridad_login_steps;
pub mod ui_paridad_mostrador_pos_steps;
pub mod ui_stitch_paridad_steps;
pub mod ux_reactividad_steps;
pub mod ventas_steps;
pub mod web_ui_steps;

use axum::body::Body;
use axum::http::header::{ACCEPT, COOKIE};
use axum::http::{Method, Request, StatusCode};
use erp_mini::config::Config;
use erp_mini::db::backup_repo::BackupCoordinator;
use erp_mini::db::{Database, DbError};
use erp_mini::domain::mcp::McpConfirmationStore;
use erp_mini::domain::money::{BasisPoints, Centavos, MiliUnidades, MoneyError};
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use std::path::PathBuf;
use tempfile::TempDir;
use tower::ServiceExt;

#[derive(Debug, Default)]
pub struct McpWorldState {
    pub confirmations: McpConfirmationStore,
    pub last_status: Option<StatusCode>,
    pub last_json: Option<Value>,
    pub confirmation_token: Option<String>,
    pub last_lote: Option<Value>,
    pub idempotency_key: Option<String>,
    pub consulta_json: Option<Value>,
    pub other_admin_cookie: Option<String>,
}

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
    pub rbac_rejected: Option<bool>,
    pub authenticated_role: Option<erp_mini::auth::rbac::Role>,
    pub pending_login_creds: Option<(String, String)>,
    pub last_html: Option<String>,
    pub last_css: Option<String>,
    pub last_hx_redirect: Option<String>,
    pub last_set_cookie: Option<String>,
    pub last_response_json: Option<Value>,
    pub asset_responses: Vec<(String, StatusCode, Option<String>, Option<String>)>,
    pub target_sesion_id: Option<i64>,
    pub own_sesion_id: Option<i64>,

    // Caja / Turnos / Ventas
    pub caja_cookie: Option<String>,
    pub turno_id: Option<i64>,
    pub last_json: Option<Value>,
    pub producto_id: Option<i64>,
    pub cuenta_transferencia_id: Option<i64>,
    pub venta_id: Option<i64>,
    pub last_venta_payload: Option<Value>,
    pub pago_transferencia_id: Option<i64>,
    pub venta_total_1: Option<i64>,
    pub venta_total_2: Option<i64>,
    pub expected_venta_total: Option<i64>,
    pub stock_antes: Option<i64>,
    pub closed_op_statuses: Vec<StatusCode>,
    pub pending_venta_cantidad_mili: Option<i64>,
    pub pending_venta_key: Option<String>,

    // Pedidos POS a Caja
    pub pedido_id: Option<i64>,
    pub papelera_id: Option<i64>,
    pub vendedor_cookie: Option<String>,
    pub pedido_base_centavos: Option<i64>,
    pub last_pedido_cobro_payload: Option<Value>,
    pub pedido_concurrent_results: Vec<(StatusCode, Value)>,
    pub pedido_op_statuses: Vec<StatusCode>,
    pub segundo_producto_id: Option<i64>,
    pub pedido_edit_qty_original: Option<i64>,

    // Compras, precios y proveedores
    pub proveedor_id: Option<i64>,
    pub proveedor_alfa_id: Option<i64>,
    pub proveedor_beta_id: Option<i64>,
    pub factura_compra_id: Option<i64>,
    pub compra_idempotency_key: Option<String>,
    pub compra_last_payload: Option<Value>,
    pub pago_proveedor_last_payload: Option<Value>,
    pub precio_cascada_calculado: Option<i64>,
    pub comparador_items: Option<Value>,

    // Cuentas Corrientes y Devoluciones
    pub cliente_id: Option<i64>,
    pub boleta_id: Option<i64>,
    pub cc_movimiento_id: Option<i64>,
    pub cc_idempotency_key: Option<String>,
    pub cc_last_payload: Option<Value>,
    pub cc_reused: Option<bool>,
    pub cc_second_status: Option<StatusCode>,
    pub producto_reemplazo_id: Option<i64>,
    pub devolucion_id: Option<i64>,
    pub devolucion_idempotency_key: Option<String>,
    pub devolucion_last_payload: Option<Value>,
    pub devolucion_reused: Option<bool>,
    pub devolucion_second_status: Option<StatusCode>,
    pub turno_cerrado_id: Option<i64>,
    pub turno_cerrado_teorico_antes: Option<i64>,
    pub turno_cerrado_diferencia_antes: Option<i64>,
    pub turno_abierto_teorico_antes: Option<i64>,
    pub boleta_saldo_antes: Option<i64>,
    pub dev_stock_antes: Option<i64>,
    pub dev_reemplazo_stock_antes: Option<i64>,

    // Búsqueda FTS5, códigos y teclado HID
    pub catalogo_productos_por_nombre: std::collections::HashMap<String, i64>,
    pub catalogo_busquedas: Vec<Value>,
    pub catalogo_last_response: Option<(StatusCode, Value)>,
    pub catalogo_lookup_statuses: Vec<StatusCode>,
    pub catalogo_last_html: Option<String>,

    // Categorías, remarcador masivo y CSV
    pub categorias_por_nombre: std::collections::HashMap<String, i64>,
    pub remarcacion_idempotency_key: Option<String>,
    pub remarcacion_preview_json: Option<Value>,
    pub remarcacion_last_status: Option<StatusCode>,
    pub remarcacion_last_json: Option<Value>,
    pub csv_last_status: Option<StatusCode>,
    pub csv_last_json: Option<Value>,
    pub csv_exported_catalogo: Option<String>,
    pub csv_exported_ventas: Option<String>,
    pub csv_exported_compras: Option<String>,
    pub rbac_admin_statuses: Vec<StatusCode>,

    // Dashboard, alertas y backups 3-2-1
    pub dash_ref_ts: Option<i64>,
    pub dash_backup_dir: Option<PathBuf>,
    pub dash_external_dir: Option<PathBuf>,
    pub dash_backup_coord: BackupCoordinator,
    pub dash_backup_guard: Option<tokio::sync::OwnedMutexGuard<()>>,
    pub dash_productos_por_nombre: std::collections::HashMap<String, i64>,
    pub dash_periodos_resumen: Vec<Value>,
    pub dash_podados: Vec<String>,
    pub dash_rbac_statuses: Vec<StatusCode>,

    // API Ingesta de datos y tokens
    pub ingesta_token_id: Option<i64>,
    pub ingesta_token_raw: Option<String>,
    pub ingesta_token_panel_html: Option<String>,
    pub ingesta_last_status: Option<StatusCode>,
    pub ingesta_last_json: Option<Value>,
    pub ingesta_idempotency_key: Option<String>,
    pub ingesta_last_payload: Option<Value>,

    // UX Reactividad HTMX y Unidades Humanas
    pub last_hx_refresh: Option<String>,
    pub last_hx_trigger: Option<String>,
    pub ux_admin_responses: Vec<(StatusCode, String, Option<String>, Option<String>)>,
    pub ux_views_html: Vec<(String, String)>,

    // MCP carga agéntica de datasets
    pub mcp: Box<McpWorldState>,

    // Docs MCP y script SEPA
    pub docs_sepa: Box<docs_sepa_steps::DocsSepaWorldState>,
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
        let default_backup = self
            .temp_dir
            .as_ref()
            .map(|d| d.path().join("backups"))
            .unwrap_or_else(|| PathBuf::from("./data/backups"));
        let config = Config {
            db_path: self.db_path.clone().unwrap_or_default(),
            backup_dir: self.dash_backup_dir.clone().unwrap_or(default_backup),
            backup_external_dir: self.dash_external_dir.clone(),
            ..Default::default()
        };
        let templates = TemplateEngine::new().expect("cargar templates");
        build_router(AppState {
            db,
            config,
            templates,
            backup_coordinator: self.dash_backup_coord.clone(),
            mcp_confirmations: self.mcp.confirmations.clone(),
        })
    }

    pub async fn post_json(&self, uri: &str, cookie: &str, body: Value) -> (StatusCode, Value) {
        let app = self.build_app();
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(uri)
                    .header("content-type", "application/json")
                    .header(COOKIE, cookie)
                    .body(Body::from(body.to_string()))
                    .expect("request post_json"),
            )
            .await
            .expect("response post_json");
        let status = resp.status();
        let bytes = resp.into_body().collect().await.expect("body").to_bytes();
        let val = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            json!({ "text": String::from_utf8_lossy(&bytes).to_string() })
        });
        (status, val)
    }

    pub async fn put_json(&self, uri: &str, cookie: &str, body: Value) -> (StatusCode, Value) {
        let app = self.build_app();
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri(uri)
                    .header("content-type", "application/json")
                    .header(COOKIE, cookie)
                    .body(Body::from(body.to_string()))
                    .expect("request put_json"),
            )
            .await
            .expect("response put_json");
        let status = resp.status();
        let bytes = resp.into_body().collect().await.expect("body").to_bytes();
        let val = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            json!({ "text": String::from_utf8_lossy(&bytes).to_string() })
        });
        (status, val)
    }

    pub async fn get_json(&self, uri: &str, cookie: &str) -> (StatusCode, Value) {
        let app = self.build_app();
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .header(COOKIE, cookie)
                    .body(Body::empty())
                    .expect("request get_json"),
            )
            .await
            .expect("response get_json");
        let status = resp.status();
        let bytes = resp.into_body().collect().await.expect("body").to_bytes();
        let val = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            json!({ "text": String::from_utf8_lossy(&bytes).to_string() })
        });
        (status, val)
    }

    pub async fn get_json_accept(&self, uri: &str, cookie: &str) -> (StatusCode, Value) {
        let app = self.build_app();
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .header(COOKIE, cookie)
                    .header(ACCEPT, "application/json")
                    .body(Body::empty())
                    .expect("request get_json_accept"),
            )
            .await
            .expect("response get_json_accept");
        let status = resp.status();
        let bytes = resp.into_body().collect().await.expect("body").to_bytes();
        let val = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            json!({ "text": String::from_utf8_lossy(&bytes).to_string() })
        });
        (status, val)
    }
}
