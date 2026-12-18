use axum::extract::{Path, State};
use axum::http::header::{ACCEPT, COOKIE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::auth::password::{hash_secret, verify_secret};
use crate::auth::rbac::RequireAdmin;
use crate::auth::session::{hash_token, verify_supervisor_pin, SESSION_COOKIE_NAME};
use crate::config::Config;
use crate::db::sistema_repo::{
    cambiar_estado_usuario_caja_con_auditoria, consultar_estado_sistema,
    crear_usuario_caja_con_auditoria, listar_auditoria_admin, listar_sesiones_sistema,
    listar_usuarios_caja, obtener_credenciales_admin, resetear_password_usuario_caja_con_auditoria,
    revocar_sesion_con_auditoria, rotar_pin_supervisor_con_auditoria, validar_username_caja,
    RevocarSesionError, UsuarioGestionError,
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

#[derive(Debug, Deserialize)]
pub struct CrearUsuarioCajaForm {
    pub username: String,
    pub password: String,
    pub pin_supervisor: String,
}

#[derive(Debug, Deserialize)]
pub struct CambiarEstadoUsuarioCajaForm {
    pub activo: String,
    pub pin_supervisor: String,
    pub detalle: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ResetearPasswordUsuarioCajaForm {
    pub new_password: String,
    pub pin_supervisor: String,
    pub detalle: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RotarPinSupervisorForm {
    pub current_password: String,
    #[serde(default)]
    pub current_pin: String,
    pub new_pin: String,
    pub confirm_pin: String,
}

pub fn sistema_router() -> Router<AppState> {
    Router::new()
        .route("/admin/sistema", get(admin_sistema_handler))
        .route(
            "/admin/sistema/sesiones/{id}/revocar",
            post(revocar_sesion_handler),
        )
        .route("/admin/sistema/usuarios", post(crear_usuario_caja_handler))
        .route(
            "/admin/sistema/usuarios/{id}/estado",
            post(cambiar_estado_usuario_caja_handler),
        )
        .route(
            "/admin/sistema/usuarios/{id}/password",
            post(resetear_password_usuario_caja_handler),
        )
        .route(
            "/admin/sistema/pin-supervisor",
            post(rotar_pin_supervisor_handler),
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
    let usuarios_caja = match listar_usuarios_caja(&state.db).await {
        Ok(u) => u,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let tiene_pin_supervisor = match obtener_credenciales_admin(&state.db, user.user_id).await {
        Ok(Some((_pwd, pin_opt))) => pin_opt.is_some(),
        Ok(None) => false,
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
                "auditoria": auditoria,
                "usuarios_caja": usuarios_caja,
                "tiene_pin_supervisor": tiene_pin_supervisor
            })),
        )
            .into_response();
    }

    let view = crate::web::templates::AdminSistemaView {
        estado: &estado,
        variables_erp: &variables_erp,
        sesiones: &sesiones,
        auditoria: &auditoria,
        usuarios_caja: &usuarios_caja,
        tiene_pin_supervisor,
    };

    match state
        .templates
        .render_admin_sistema(&user.username, user.rol.as_str(), &view)
    {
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
        return error_response(&headers, StatusCode::FORBIDDEN, "PIN de supervisor inválido");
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
                    [
                        ("HX-Refresh", "true"),
                        ("HX-Trigger", "erp:close-dialog"),
                    ],
                    Html("<div class=\"alert alert-success\" role=\"status\">Sesión revocada y registrada en auditoría.</div>"),
                )
                    .into_response();
            }
            Redirect::to("/admin/sistema").into_response()
        }
        Err(RevocarSesionError::NoEncontrada) => {
            error_response(&headers, StatusCode::NOT_FOUND, "sesión no encontrada")
        }
        Err(RevocarSesionError::AutoRevocacion) => error_response(
            &headers,
            StatusCode::CONFLICT,
            "no se permite revocar la propia sesión administrativa actual",
        ),
        Err(RevocarSesionError::YaRevocada) => error_response(
            &headers,
            StatusCode::CONFLICT,
            "la sesión ya fue revocada previamente",
        ),
        Err(RevocarSesionError::Db(DbError::WriterBusyTimeout)) => error_response(
            &headers,
            StatusCode::SERVICE_UNAVAILABLE,
            "escritor ocupado, reintente en unos segundos",
        ),
        Err(RevocarSesionError::Db(_)) => {
            error_response(&headers, StatusCode::INTERNAL_SERVER_ERROR, "Error interno")
        }
    }
}

fn error_response(headers: &HeaderMap, status: StatusCode, msg: &str) -> Response {
    if is_htmx(headers) && !wants_json(headers) {
        return (
            status,
            Html(format!(
                "<div class=\"alert alert-danger\" role=\"alert\">{msg}</div>"
            )),
        )
            .into_response();
    }
    (status, Json(json!({ "error": msg }))).into_response()
}

fn ok_response(headers: &HeaderMap, json_body: serde_json::Value, htmx_msg: &str) -> Response {
    if wants_json(headers) {
        return (StatusCode::OK, Json(json_body)).into_response();
    }
    if is_htmx(headers) {
        return (
            StatusCode::OK,
            [
                ("HX-Refresh", "true"),
                ("HX-Trigger", "erp:close-dialog"),
            ],
            Html(format!(
                "<div class=\"alert alert-success\" role=\"status\">{htmx_msg}</div>"
            )),
        )
            .into_response();
    }
    Redirect::to("/admin/sistema").into_response()
}

async fn crear_usuario_caja_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Form(form): Form<CrearUsuarioCajaForm>,
) -> Response {
    let username = form.username.trim().to_string();
    if !validar_username_caja(&username) {
        return error_response(
            &headers,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Username inválido (3 a 32 caracteres alfanuméricos, _, - o .)",
        );
    }
    if form.password.len() < 6 {
        return error_response(
            &headers,
            StatusCode::UNPROCESSABLE_ENTITY,
            "La contraseña debe tener al menos 6 caracteres",
        );
    }

    let pin_ok = match verify_supervisor_pin(&state.db, user.user_id, form.pin_supervisor.trim()).await {
        Ok(v) => v,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if !pin_ok {
        return error_response(&headers, StatusCode::FORBIDDEN, "PIN de supervisor inválido");
    }

    let pwd = form.password;
    let pwd_hash = match tokio::task::spawn_blocking(move || hash_secret(&pwd)).await {
        Ok(Ok(h)) => h,
        _ => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    match crear_usuario_caja_con_auditoria(&state.db, user.user_id, &username, &pwd_hash, None).await
    {
        Ok(id) => ok_response(
            &headers,
            json!({ "status": "created", "id": id, "username": username }),
            "Operador CAJA creado y registrado en auditoría.",
        ),
        Err(UsuarioGestionError::UsernameInvalido) => error_response(
            &headers,
            StatusCode::UNPROCESSABLE_ENTITY,
            "Username inválido",
        ),
        Err(UsuarioGestionError::UsernameDuplicado) => error_response(
            &headers,
            StatusCode::CONFLICT,
            "Ya existe un usuario con ese username",
        ),
        Err(UsuarioGestionError::Db(DbError::WriterBusyTimeout)) => error_response(
            &headers,
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        ),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn cambiar_estado_usuario_caja_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Path(target_id): Path<i64>,
    Form(form): Form<CambiarEstadoUsuarioCajaForm>,
) -> Response {
    let activo = match form.activo.trim().to_ascii_lowercase().as_str() {
        "1" | "true" => true,
        "0" | "false" => false,
        _ => {
            return error_response(
                &headers,
                StatusCode::UNPROCESSABLE_ENTITY,
                "Valor de estado inválido",
            )
        }
    };

    let pin_ok = match verify_supervisor_pin(&state.db, user.user_id, form.pin_supervisor.trim()).await {
        Ok(v) => v,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if !pin_ok {
        return error_response(&headers, StatusCode::FORBIDDEN, "PIN de supervisor inválido");
    }

    let detalle = form
        .detalle
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    match cambiar_estado_usuario_caja_con_auditoria(&state.db, user.user_id, target_id, activo, detalle)
        .await
    {
        Ok(()) => ok_response(
            &headers,
            json!({ "status": "updated", "id": target_id, "activo": activo }),
            if activo {
                "Operador CAJA activado correctamente."
            } else {
                "Operador CAJA desactivado y sesiones revocadas."
            },
        ),
        Err(UsuarioGestionError::NoEncontrado) => {
            error_response(&headers, StatusCode::NOT_FOUND, "Usuario no encontrado")
        }
        Err(UsuarioGestionError::ObjetivoProtegido) => error_response(
            &headers,
            StatusCode::FORBIDDEN,
            "No se permite mutar cuentas administrativas desde el CRUD de operadores CAJA",
        ),
        Err(UsuarioGestionError::Db(DbError::WriterBusyTimeout)) => error_response(
            &headers,
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        ),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn resetear_password_usuario_caja_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Path(target_id): Path<i64>,
    Form(form): Form<ResetearPasswordUsuarioCajaForm>,
) -> Response {
    if form.new_password.len() < 6 {
        return error_response(
            &headers,
            StatusCode::UNPROCESSABLE_ENTITY,
            "La nueva contraseña debe tener al menos 6 caracteres",
        );
    }

    let pin_ok = match verify_supervisor_pin(&state.db, user.user_id, form.pin_supervisor.trim()).await {
        Ok(v) => v,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    if !pin_ok {
        return error_response(&headers, StatusCode::FORBIDDEN, "PIN de supervisor inválido");
    }

    let pwd = form.new_password;
    let pwd_hash = match tokio::task::spawn_blocking(move || hash_secret(&pwd)).await {
        Ok(Ok(h)) => h,
        _ => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    let detalle = form
        .detalle
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string);

    match resetear_password_usuario_caja_con_auditoria(
        &state.db,
        user.user_id,
        target_id,
        &pwd_hash,
        detalle,
    )
    .await
    {
        Ok(()) => ok_response(
            &headers,
            json!({ "status": "password_reset", "id": target_id }),
            "Contraseña actualizada y sesiones previas revocadas.",
        ),
        Err(UsuarioGestionError::NoEncontrado) => {
            error_response(&headers, StatusCode::NOT_FOUND, "Usuario no encontrado")
        }
        Err(UsuarioGestionError::ObjetivoProtegido) => error_response(
            &headers,
            StatusCode::FORBIDDEN,
            "No se permite mutar cuentas administrativas desde el CRUD de operadores CAJA",
        ),
        Err(UsuarioGestionError::Db(DbError::WriterBusyTimeout)) => error_response(
            &headers,
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        ),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn rotar_pin_supervisor_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Form(form): Form<RotarPinSupervisorForm>,
) -> Response {
    let new_pin = form.new_pin.trim().to_string();
    let confirm_pin = form.confirm_pin.trim();

    if !(4..=8).contains(&new_pin.len()) || !new_pin.bytes().all(|b| b.is_ascii_digit()) {
        return error_response(
            &headers,
            StatusCode::UNPROCESSABLE_ENTITY,
            "El PIN Supervisor debe tener entre 4 y 8 dígitos numéricos",
        );
    }
    if new_pin != confirm_pin {
        return error_response(
            &headers,
            StatusCode::UNPROCESSABLE_ENTITY,
            "La confirmación del nuevo PIN Supervisor no coincide",
        );
    }

    let creds = match obtener_credenciales_admin(&state.db, user.user_id).await {
        Ok(Some(c)) => c,
        Ok(None) => return error_response(&headers, StatusCode::FORBIDDEN, "Cuenta administrativa inactiva"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    let (pwd_hash, cur_pin_hash_opt) = creds;
    let cur_pwd = form.current_password;
    let cur_pin = form.current_pin.trim().to_string();
    let new_pin_for_hash = new_pin.clone();

    let auth_and_hash = tokio::task::spawn_blocking(move || -> Result<Result<String, &'static str>, ()> {
        let pwd_ok = verify_secret(&cur_pwd, &pwd_hash).map_err(|_| ())?;
        if !pwd_ok {
            return Ok(Err("Contraseña actual incorrecta"));
        }
        if let Some(cur_pin_hash) = cur_pin_hash_opt {
            if cur_pin.is_empty()
                || !verify_secret(&cur_pin, &cur_pin_hash).map_err(|_| ())?
            {
                return Ok(Err("PIN Supervisor actual incorrecto"));
            }
        }
        let new_hash = hash_secret(&new_pin_for_hash).map_err(|_| ())?;
        Ok(Ok(new_hash))
    })
    .await;

    let new_pin_hash = match auth_and_hash {
        Ok(Ok(Ok(h))) => h,
        Ok(Ok(Err(msg))) => return error_response(&headers, StatusCode::FORBIDDEN, msg),
        _ => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    match rotar_pin_supervisor_con_auditoria(&state.db, user.user_id, &new_pin_hash).await {
        Ok(()) => ok_response(
            &headers,
            json!({ "status": "pin_rotated" }),
            "PIN Supervisor actualizado correctamente.",
        ),
        Err(DbError::WriterBusyTimeout) => error_response(
            &headers,
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        ),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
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

    #[tokio::test]
    async fn crud_usuarios_caja_y_rotacion_pin_http() {
        let (_dir, db, app) = setup_app().await;
        let admin_id = create_user(&db, "admin_u", "Admin#2026", Some("1234"), Role::Admin)
            .await
            .expect("admin");
        let caja_id = create_user(&db, "caja_u", "Caja#2026", None, Role::Caja)
            .await
            .expect("caja");

        let (_, tok_admin) = authenticate_user(&db, "admin_u", "Admin#2026", 12)
            .await
            .expect("login admin");
        let (_, tok_caja) = authenticate_user(&db, "caja_u", "Caja#2026", 12)
            .await
            .expect("login caja");

        // CAJA -> 403 en POST /admin/sistema/usuarios y /admin/sistema/pin-supervisor
        let res_caja_post = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/sistema/usuarios")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_caja}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("username=nuevo&password=Clave#123&pin_supervisor=1234"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_caja_post.status(), StatusCode::FORBIDDEN);

        // Alta exitosa de operador CAJA
        let res_create = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/sistema/usuarios")
                    .header(ACCEPT, "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("username=caja_t2&password=Clave#123&pin_supervisor=1234"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_create.status(), StatusCode::OK);

        // Duplicado -> 409 Conflict
        let res_dup = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/sistema/usuarios")
                    .header(ACCEPT, "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("username=caja_t2&password=Clave#123&pin_supervisor=1234"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_dup.status(), StatusCode::CONFLICT);

        // Intentar mutar ADMIN -> 403 Forbidden
        let res_prot = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/admin/sistema/usuarios/{admin_id}/estado"))
                    .header(ACCEPT, "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("activo=0&pin_supervisor=1234"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_prot.status(), StatusCode::FORBIDDEN);

        // Reset password de caja_u -> 200 OK
        let res_pwd = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri(format!("/admin/sistema/usuarios/{caja_id}/password"))
                    .header(ACCEPT, "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("new_password=NuevaClave#1&pin_supervisor=1234"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_pwd.status(), StatusCode::OK);

        // Rotar PIN con formato inválido -> 422
        let res_pin_422 = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/sistema/pin-supervisor")
                    .header(ACCEPT, "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("current_password=Admin%232026&current_pin=1234&new_pin=12a&confirm_pin=12a"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_pin_422.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // Rotar PIN válido -> 200 OK
        let res_pin_ok = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/sistema/pin-supervisor")
                    .header(ACCEPT, "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={tok_admin}"))
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("current_password=Admin%232026&current_pin=1234&new_pin=5678&confirm_pin=5678"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_pin_ok.status(), StatusCode::OK);
        assert!(verify_supervisor_pin(&db, admin_id, "5678").await.unwrap());
    }
}
