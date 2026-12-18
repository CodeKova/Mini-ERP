use axum::extract::{Path, State};
use axum::http::header::{ACCEPT, COOKIE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::auth::rbac::RequireAdmin;
use crate::auth::session::{hash_token, verify_supervisor_pin, SESSION_COOKIE_NAME};
use crate::config::Config;
use crate::db::sistema_repo::{
    consultar_estado_sistema, listar_auditoria_admin, listar_sesiones_sistema,
    revocar_sesion_con_auditoria, RevocarSesionError,
};
use crate::db::DbError;

use super::routes::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct ConfigVarRow {
    pub clave: &'static str,
    pub valor: String,
    pub origen: &'static str,
}

#[derive(Debug, Deserialize)]
pub struct RevocarSesionForm {
    pub pin_supervisor: String,
    pub detalle: Option<String>,
}

pub fn sistema_router() -> Router<AppState> {
    Router::new()
        .route("/admin/sistema", get(admin_sistema_handler))
        .route(
            "/admin/sistema/sesiones/{id}/revocar",
            post(revocar_sesion_handler),
        )
}

fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.contains("application/json"))
}

fn is_htmx(headers: &HeaderMap) -> bool {
    headers
        .get("HX-Request")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.eq_ignore_ascii_case("true"))
}

fn extract_current_token_hash(headers: &HeaderMap) -> String {
    let raw = headers
        .get(COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(|cookie_header| {
            cookie_header.split(';').find_map(|pair| {
                let (name, value) = pair.trim().split_once('=')?;
                if name.trim() == SESSION_COOKIE_NAME && !value.trim().is_empty() {
                    Some(value.trim())
                } else {
                    None
                }
            })
        })
        .unwrap_or("");
    if raw.is_empty() {
        String::new()
    } else {
        hash_token(raw)
    }
}

fn sanitize_value(raw: &str) -> String {
    if let Some(scheme_pos) = raw.find("://") {
        let rest = &raw[scheme_pos + 3..];
        if let Some(at_pos) = rest.find('@') {
            if rest[..at_pos].contains(':') {
                let prefix = &raw[..scheme_pos + 3];
                let suffix = &rest[at_pos..];
                return format!("{prefix}***:***@{suffix}");
            }
        }
    }
    raw.to_string()
}

/// Lista blanca explícita de variables `ERP_*` desde `Config` (nunca `std::env::vars()`).
pub fn config_whitelist_rows(cfg: &Config) -> Vec<ConfigVarRow> {
    vec![
        ConfigVarRow {
            clave: "ERP_DB_PATH",
            valor: sanitize_value(&cfg.db_path.display().to_string()),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_BIND_ADDR",
            valor: cfg.bind_addr.to_string(),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_COOKIE_SECURE",
            valor: cfg.cookie_secure.to_string(),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_BUSY_TIMEOUT_MS",
            valor: cfg.busy_timeout_ms.to_string(),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_SESSION_TTL_HOURS",
            valor: cfg.session_ttl_hours.to_string(),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_HID_MAX_INTERVAL_MS",
            valor: cfg.hid_max_interval_ms.to_string(),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_BACKUP_DIR",
            valor: sanitize_value(&cfg.backup_dir.display().to_string()),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_BACKUP_EXTERNAL_DIR",
            valor: cfg
                .backup_external_dir
                .as_ref()
                .map(|p| sanitize_value(&p.display().to_string()))
                .unwrap_or_else(|| "No configurado".to_string()),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_BACKUP_SCHEDULE_HOUR",
            valor: format!("{:02}:00", cfg.backup_schedule_hour),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_BACKUP_RETENTION_DAILY",
            valor: cfg.backup_retention_daily.to_string(),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_BACKUP_RETENTION_WEEKLY",
            valor: cfg.backup_retention_weekly.to_string(),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_BACKUP_RETENTION_MONTHLY",
            valor: cfg.backup_retention_monthly.to_string(),
            origen: "Config",
        },
        ConfigVarRow {
            clave: "ERP_MCP_CONFIRM_TTL_SECS",
            valor: cfg.mcp_confirm_ttl_secs.to_string(),
            origen: "Config",
        },
    ]
}

async fn admin_sistema_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
) -> Response {
    let current_hash = extract_current_token_hash(&headers);
    let estado = match consultar_estado_sistema(&state.db).await {
        Ok(e) => e,
        Err(DbError::WriterBusyTimeout) => {
            return (StatusCode::SERVICE_UNAVAILABLE, "Base de datos ocupada").into_response();
        }
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let sesiones = match listar_sesiones_sistema(&state.db, &current_hash).await {
        Ok(s) => s,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let auditoria = match listar_auditoria_admin(&state.db, 20).await {
        Ok(a) => a,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let variables_erp = config_whitelist_rows(&state.config);

    if wants_json(&headers) {
        return (
            StatusCode::OK,
            Json(json!({
                "estado": estado,
                "variables_erp": variables_erp,
                "sesiones": sesiones,
                "auditoria": auditoria
            })),
        )
            .into_response();
    }

    match state.templates.render_admin_sistema(
        &user.username,
        user.rol.as_str(),
        &estado,
        &variables_erp,
        &sesiones,
        &auditoria,
    ) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn revocar_sesion_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Path(sesion_id): Path<i64>,
    Form(form): Form<RevocarSesionForm>,
) -> Response {
    let pin_ok = match verify_supervisor_pin(&state.db, user.user_id, form.pin_supervisor.trim()).await {
        Ok(v) => v,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if !pin_ok {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "error": "PIN de supervisor inválido" })),
        )
            .into_response();
    }

    let current_hash = extract_current_token_hash(&headers);
    let detalle = form
        .detalle
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    match revocar_sesion_con_auditoria(&state.db, user.user_id, &current_hash, sesion_id, detalle)
        .await
    {
        Ok(()) => {
            if wants_json(&headers) {
                return (
                    StatusCode::OK,
                    Json(json!({ "status": "revoked", "sesion_id": sesion_id })),
                )
                    .into_response();
            }
            if is_htmx(&headers) {
                return (
                    StatusCode::OK,
                    [("HX-Refresh", "true")],
                    "<div class=\"alert alert-success\">Sesión revocada y registrada en auditoría.</div>",
                )
                    .into_response();
            }
            Redirect::to("/admin/sistema").into_response()
        }
        Err(RevocarSesionError::NoEncontrada) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "sesión no encontrada" })),
        )
            .into_response(),
        Err(RevocarSesionError::AutoRevocacion) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "no se permite revocar la propia sesión administrativa actual" })),
        )
            .into_response(),
        Err(RevocarSesionError::YaRevocada) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "la sesión ya fue revocada previamente" })),
        )
            .into_response(),
        Err(RevocarSesionError::Db(DbError::WriterBusyTimeout)) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "escritor ocupado, reintente en unos segundos" })),
        )
            .into_response(),
        Err(RevocarSesionError::Db(_)) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::{authenticate_user, create_user};
    use crate::db::Database;
    use crate::web::routes::build_router;
    use crate::web::templates::TemplateEngine;
    use axum::body::Body;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tempfile::TempDir;
    use tower::ServiceExt;

    async fn setup_app() -> (TempDir, Database, axum::Router) {
        let dir = TempDir::new().expect("tempdir");
        let db_path = dir.path().join("sistema_web_test.db");
        let db = Database::open(&db_path, 5000).expect("open db");
        let cfg = Config {
            db_path,
            ..Default::default()
        };
        let templates = TemplateEngine::new().expect("templates");
        let router = build_router(AppState::new(db.clone(), cfg, templates));
        (dir, db, router)
    }

    #[tokio::test]
    async fn rbac_y_sanitizacion_en_admin_sistema() {
        let (_dir, db, app) = setup_app().await;
        create_user(&db, "admin_web", "Admin#2026", Some("1234"), Role::Admin)
            .await
            .expect("admin");
        create_user(&db, "caja_web", "Caja#2026", None, Role::Caja)
            .await
            .expect("caja");

        let (_, tok_admin) = authenticate_user(&db, "admin_web", "Admin#2026", 12)
            .await
            .expect("login admin");
        let (_, tok_caja) = authenticate_user(&db, "caja_web", "Caja#2026", 12)
            .await
            .expect("login caja");

        // CAJA -> 403 Forbidden
        let res_caja = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/sistema")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_caja}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_caja.status(), StatusCode::FORBIDDEN);

        // ADMIN -> 200 OK con invariantes, ERP_* y sin token_hash
        let res_admin = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/sistema")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_admin.status(), StatusCode::OK);
        let body = res_admin.into_body().collect().await.unwrap().to_bytes();
        let html = String::from_utf8_lossy(&body);
        assert!(html.contains("INV-DB-01"));
        assert!(html.contains("INV-SEC-01"));
        assert!(html.contains("ERP_DB_PATH"));
        assert!(!html.contains(&tok_admin));
        assert!(!html.contains(&hash_token(&tok_admin)));
        assert!(!html.contains("token_hash"));

        // Obtener sesiones para probar revocación
        let sesiones = listar_sesiones_sistema(&db, &hash_token(&tok_admin))
            .await
            .unwrap();
        let sesion_caja = sesiones.iter().find(|s| s.username == "caja_web").unwrap();

        // PIN inválido -> 403
        let res_bad_pin = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/admin/sistema/sesiones/{}/revocar", sesion_caja.sesion_id))
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("pin_supervisor=0000"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_bad_pin.status(), StatusCode::FORBIDDEN);

        // PIN válido -> 200 / 303
        let res_ok = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/admin/sistema/sesiones/{}/revocar", sesion_caja.sesion_id))
                    .header(ACCEPT, "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("pin_supervisor=1234"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_ok.status(), StatusCode::OK);
    }
}
