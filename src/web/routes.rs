use axum::extract::State;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::Deserialize;

use crate::auth::rbac::{HasDatabase, RequireAdmin, RequirePos};
use crate::auth::session::{
    authenticate_user, revoke_session, SESSION_COOKIE_NAME,
};
use crate::auth::AuthError;
use crate::config::Config;
use crate::db::{Database, DbError};

use super::templates::TemplateEngine;

const HTMX_JS: &str = include_str!("../../static/htmx.min.js");
const PEDIDOS_POS_JS: &str = include_str!("../../static/pedidos-pos.js");
const COMPRAS_JS: &str = include_str!("../../static/compras.js");
const BUSQUEDA_HID_JS: &str = include_str!("../../static/busqueda-hid.js");
const APP_CSS: &str = include_str!("../../static/app.css");

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub config: Config,
    pub templates: TemplateEngine,
}

impl AppState {
    pub fn new(db: Database, config: Config, templates: TemplateEngine) -> Self {
        Self {
            db,
            config,
            templates,
        }
    }
}

impl HasDatabase for AppState {
    fn db(&self) -> &Database {
        &self.db
    }
}

#[derive(Debug, Deserialize)]
pub struct LoginForm {
    pub username: String,
    pub password: String,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/static/app.css", get(app_css_handler))
        .route("/static/htmx.min.js", get(htmx_handler))
        .route("/static/pedidos-pos.js", get(pedidos_pos_js_handler))
        .route("/static/compras.js", get(compras_js_handler))
        .route("/static/busqueda-hid.js", get(busqueda_hid_js_handler))
        .route("/login", get(login_page_handler).post(login_post_handler))
        .route("/logout", post(logout_handler))
        .route("/admin/panel", get(admin_panel_handler))
        .route("/pos/panel", get(pos_panel_handler))
        .merge(super::caja_routes::caja_router())
        .merge(super::cc_routes::cc_router())
        .merge(super::devoluciones_routes::devoluciones_router())
        .merge(super::pedidos_routes::pedidos_router())
        .merge(super::compras_routes::compras_router())
        .merge(super::catalogo_routes::catalogo_router())
        .merge(super::remarcador_routes::remarcador_router())
        .merge(super::csv_routes::csv_router())
        .with_state(state)
}

async fn health_handler(State(state): State<AppState>) -> Response {
    match state
        .db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT 1", [], |r| r.get::<_, i64>(0))?))
        .await
    {
        Ok(1) => (StatusCode::OK, Json(serde_json::json!({ "status": "ok" }))).into_response(),
        Ok(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        Err(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Base de datos temporalmente ocupada",
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn app_css_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "text/css; charset=utf-8")],
        APP_CSS,
    )
        .into_response()
}

async fn htmx_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "application/javascript; charset=utf-8")],
        HTMX_JS,
    )
        .into_response()
}

async fn pedidos_pos_js_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "application/javascript; charset=utf-8")],
        PEDIDOS_POS_JS,
    )
        .into_response()
}

async fn compras_js_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "application/javascript; charset=utf-8")],
        COMPRAS_JS,
    )
        .into_response()
}

async fn busqueda_hid_js_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "application/javascript; charset=utf-8")],
        BUSQUEDA_HID_JS,
    )
        .into_response()
}

async fn login_page_handler(State(state): State<AppState>) -> Response {
    match state.templates.render_login() {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn login_post_handler(
    State(state): State<AppState>,
    Form(form): Form<LoginForm>,
) -> Response {
    match authenticate_user(
        &state.db,
        &form.username,
        &form.password,
        state.config.session_ttl_hours,
    )
    .await
    {
        Ok((user, token)) => {
            let mut cookie = format!(
                "{SESSION_COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/"
            );
            if state.config.cookie_secure {
                cookie.push_str("; Secure");
            }
            let mut resp = (
                StatusCode::OK,
                Json(serde_json::json!({
                    "username": user.username,
                    "rol": user.rol.as_str(),
                })),
            )
                .into_response();
            if let Ok(val) = HeaderValue::from_str(&cookie) {
                resp.headers_mut().insert(SET_COOKIE, val);
            }
            resp
        }
        Err(AuthError::InvalidCredentials) => {
            (StatusCode::UNAUTHORIZED, "Credenciales inválidas").into_response()
        }
        Err(AuthError::Db(DbError::WriterBusyTimeout)) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos instantes",
        )
            .into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response(),
    }
}

async fn logout_handler(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Some(cookie_str) = headers.get(COOKIE).and_then(|v| v.to_str().ok()) {
        for pair in cookie_str.split(';') {
            if let Some((name, value)) = pair.trim().split_once('=') {
                if name.trim() == SESSION_COOKIE_NAME && !value.trim().is_empty() {
                    let _ = revoke_session(&state.db, value.trim()).await;
                    break;
                }
            }
        }
    }

    let mut clear_cookie =
        format!("{SESSION_COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0");
    if state.config.cookie_secure {
        clear_cookie.push_str("; Secure");
    }

    let mut resp = (StatusCode::OK, "Sesión cerrada").into_response();
    if let Ok(val) = HeaderValue::from_str(&clear_cookie) {
        resp.headers_mut().insert(SET_COOKIE, val);
    }
    resp
}

async fn admin_panel_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
) -> Response {
    render_panel_response(&state, "Administración", &user.username, user.rol.as_str())
}

async fn pos_panel_handler(
    State(state): State<AppState>,
    RequirePos(user): RequirePos,
) -> Response {
    match state.templates.render_pos_panel(
        &user.username,
        user.rol.as_str(),
        state.config.hid_max_interval_ms,
    ) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn render_panel_response(state: &AppState, area: &str, username: &str, rol: &str) -> Response {
    match state.templates.render_panel(area, username, rol) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::session::{create_user, reset_admin};
    use crate::auth::rbac::Role;
    use axum::body::Body;
    use axum::http::Request;
    use tempfile::TempDir;
    use tower::ServiceExt;

    fn test_state(dir: &TempDir, cookie_secure: bool) -> AppState {
        let config = Config {
            db_path: dir.path().join("web.db"),
            cookie_secure,
            ..Default::default()
        };
        let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();
        let templates = TemplateEngine::new().unwrap();
        AppState::new(db, config, templates)
    }

    #[tokio::test]
    async fn health_y_htmx_local_responden_ok() {
        let dir = TempDir::new().unwrap();
        let app = build_router(test_state(&dir, false));

        let res = app
            .clone()
            .oneshot(Request::builder().uri("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let htmx_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/static/htmx.min.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(htmx_res.status(), StatusCode::OK);

        let login_res = app
            .oneshot(Request::builder().uri("/login").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(login_res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn login_emite_cookie_httponly_y_rbac_filtra_rutas() {
        let dir = TempDir::new().unwrap();
        let state = test_state(&dir, true);
        reset_admin(&state.db, "admin", "secret123").unwrap();
        create_user(&state.db, "vendedor1", "vend123", None, Role::Vendedor)
            .await
            .unwrap();
        let app = build_router(state);

        // Login vendedor
        let login_req = Request::builder()
            .method("POST")
            .uri("/login")
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from("username=vendedor1&password=vend123"))
            .unwrap();
        let login_res = app.clone().oneshot(login_req).await.unwrap();
        assert_eq!(login_res.status(), StatusCode::OK);

        let set_cookie = login_res
            .headers()
            .get(SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(set_cookie.contains("HttpOnly"));
        assert!(set_cookie.contains("SameSite=Lax"));
        assert!(set_cookie.contains("Secure"));
        let cookie_pair = set_cookie.split(';').next().unwrap().to_string();

        // Vendedor accede a /pos/panel -> 200
        let pos_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/pos/panel")
                    .header(COOKIE, &cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pos_res.status(), StatusCode::OK);

        // Vendedor no accede a /caja/panel ni /admin/panel -> 403
        let caja_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/caja/panel")
                    .header(COOKIE, &cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(caja_res.status(), StatusCode::FORBIDDEN);

        let admin_res = app
            .oneshot(
                Request::builder()
                    .uri("/admin/panel")
                    .header(COOKIE, &cookie_pair)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(admin_res.status(), StatusCode::FORBIDDEN);
    }
}
