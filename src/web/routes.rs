use axum::extract::State;
use axum::http::header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE, COOKIE, LOCATION, SET_COOKIE};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::Deserialize;

use crate::auth::rbac::{HasDatabase, RequirePos, Role};
use crate::auth::session::{
    authenticate_user, revoke_session, SESSION_COOKIE_NAME,
};
use crate::auth::AuthError;
use crate::config::Config;
use crate::db::backup_repo::BackupCoordinator;
use crate::db::{Database, DbError};
use crate::domain::mcp::McpConfirmationStore;

use super::templates::TemplateEngine;

const HTMX_JS: &str = include_str!("../../static/htmx.min.js");
const PEDIDOS_POS_JS: &str = include_str!("../../static/pedidos-pos.js");
const COMPRAS_JS: &str = include_str!("../../static/compras.js");
const PROVEEDORES_HID_JS: &str = include_str!("../../static/proveedores-hid.js");
const BUSQUEDA_HID_JS: &str = include_str!("../../static/busqueda-hid.js");
const UI_SHORTCUTS_JS: &str = include_str!("../../static/ui-shortcuts.js");
const DEVOLUCIONES_JS: &str = include_str!("../../static/devoluciones.js");
const APP_CSS: &str = include_str!("../../static/app.css");
const STITCH_CSS: &str = include_str!("../../static/stitch.css");
const FONT_POPPINS_400: &[u8] = include_bytes!("../../static/fonts/poppins-400.woff2");
const FONT_POPPINS_600: &[u8] = include_bytes!("../../static/fonts/poppins-600.woff2");
const FONT_POPPINS_700: &[u8] = include_bytes!("../../static/fonts/poppins-700.woff2");
const FONT_IBM_PLEX_MONO_400: &[u8] = include_bytes!("../../static/fonts/ibm-plex-mono-400.woff2");
const FONT_IBM_PLEX_MONO_600: &[u8] = include_bytes!("../../static/fonts/ibm-plex-mono-600.woff2");

#[derive(Clone)]
pub struct AppState {
    pub db: Database,
    pub config: Config,
    pub templates: TemplateEngine,
    pub backup_coordinator: BackupCoordinator,
    pub mcp_confirmations: McpConfirmationStore,
}

impl AppState {
    pub fn new(db: Database, config: Config, templates: TemplateEngine) -> Self {
        let mcp_confirmations = McpConfirmationStore::new(config.mcp_confirm_ttl_secs);
        Self {
            db,
            config,
            templates,
            backup_coordinator: BackupCoordinator::new(),
            mcp_confirmations,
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
        .route("/static/stitch.css", get(stitch_css_handler))
        .route("/static/fonts/poppins-400.woff2", get(font_poppins_400_handler))
        .route("/static/fonts/poppins-600.woff2", get(font_poppins_600_handler))
        .route("/static/fonts/poppins-700.woff2", get(font_poppins_700_handler))
        .route("/static/fonts/ibm-plex-mono-400.woff2", get(font_ibm_plex_mono_400_handler))
        .route("/static/fonts/ibm-plex-mono-600.woff2", get(font_ibm_plex_mono_600_handler))
        .route("/static/htmx.min.js", get(htmx_handler))
        .route("/static/pedidos-pos.js", get(pedidos_pos_js_handler))
        .route("/static/compras.js", get(compras_js_handler))
        .route("/static/proveedores-hid.js", get(proveedores_hid_js_handler))
        .route("/static/busqueda-hid.js", get(busqueda_hid_js_handler))
        .route("/static/ui-shortcuts.js", get(ui_shortcuts_js_handler))
        .route("/static/devoluciones.js", get(devoluciones_js_handler))
        .route("/login", get(login_page_handler).post(login_post_handler))
        .route("/logout", post(logout_handler))
        .route("/pos/panel", get(pos_panel_handler))
        .route("/caja/turno-badge", get(caja_turno_badge_handler))
        .merge(super::dashboard_routes::dashboard_router())
        .merge(super::inventario_routes::inventario_router())
        .merge(super::caja_routes::caja_router())
        .merge(super::cc_routes::cc_router())
        .merge(super::devoluciones_routes::devoluciones_router())
        .merge(super::pedidos_routes::pedidos_router())
        .merge(super::compras_routes::compras_router())
        .merge(super::catalogo_routes::catalogo_router())
        .merge(super::remarcador_routes::remarcador_router())
        .merge(super::csv_routes::csv_router())
        .merge(super::ingesta_routes::ingesta_router())
        .merge(super::mcp_routes::mcp_router())
        .merge(super::medios_pago_routes::medios_pago_router())
        .merge(super::tokens_routes::tokens_router())
        .merge(super::sistema_routes::sistema_router())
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

async fn stitch_css_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "text/css; charset=utf-8")],
        STITCH_CSS,
    )
        .into_response()
}

async fn caja_turno_badge_handler(
    State(state): State<AppState>,
    RequirePos(user): RequirePos,
) -> Response {
    let turno_res = match user.rol {
        Role::Admin => crate::db::caja_repo::obtener_ultimo_turno_abierto_global(&state.db).await,
        Role::Caja => crate::db::caja_repo::obtener_turno_abierto_usuario(&state.db, user.user_id).await,
    };
    let turno = match turno_res {
        Ok(t) => t,
        Err(_) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Html(r#"<span class="badge badge-danger">Error turno</span>"#.to_string()),
            )
                .into_response();
        }
    };
    match state.templates.render_topbar_turno(turno.as_ref()) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn woff2_response(bytes: &'static [u8]) -> Response {
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, "font/woff2"),
            (CACHE_CONTROL, "public, max-age=31536000, immutable"),
        ],
        bytes,
    )
        .into_response()
}

async fn font_poppins_400_handler() -> Response {
    woff2_response(FONT_POPPINS_400)
}

async fn font_poppins_600_handler() -> Response {
    woff2_response(FONT_POPPINS_600)
}

async fn font_poppins_700_handler() -> Response {
    woff2_response(FONT_POPPINS_700)
}

async fn font_ibm_plex_mono_400_handler() -> Response {
    woff2_response(FONT_IBM_PLEX_MONO_400)
}

async fn font_ibm_plex_mono_600_handler() -> Response {
    woff2_response(FONT_IBM_PLEX_MONO_600)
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

async fn ui_shortcuts_js_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "application/javascript; charset=utf-8")],
        UI_SHORTCUTS_JS,
    )
        .into_response()
}

async fn devoluciones_js_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "application/javascript; charset=utf-8")],
        DEVOLUCIONES_JS,
    )
        .into_response()
}

async fn proveedores_hid_js_handler() -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, "application/javascript; charset=utf-8")],
        PROVEEDORES_HID_JS,
    )
        .into_response()
}

async fn login_page_handler(State(state): State<AppState>) -> Response {
    match state.templates.render_login() {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn is_htmx(headers: &HeaderMap) -> bool {
    headers
        .get("HX-Request")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.eq_ignore_ascii_case("true"))
}

fn wants_html(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.contains("text/html"))
}

fn home_path_for_role(rol: Role) -> &'static str {
    match rol {
        Role::Admin => "/admin/panel",
        Role::Caja => "/caja/panel",
    }
}

async fn login_post_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Response {
    let htmx = is_htmx(&headers);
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
            if htmx {
                let destino = home_path_for_role(user.rol);
                resp.headers_mut().insert(
                    HeaderName::from_static("hx-redirect"),
                    HeaderValue::from_static(destino),
                );
            }
            resp
        }
        Err(AuthError::InvalidCredentials) => {
            if htmx {
                (
                    StatusCode::UNAUTHORIZED,
                    Html(r#"<div class="alert alert-danger" role="alert">Credenciales inválidas. Verificá usuario y contraseña.</div>"#),
                )
                    .into_response()
            } else {
                (StatusCode::UNAUTHORIZED, "Credenciales inválidas").into_response()
            }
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

    let mut resp = if is_htmx(&headers) {
        let mut r = (StatusCode::OK, "Sesión cerrada").into_response();
        r.headers_mut().insert(
            HeaderName::from_static("hx-redirect"),
            HeaderValue::from_static("/login"),
        );
        r
    } else if wants_html(&headers) {
        let mut r = (StatusCode::SEE_OTHER, "").into_response();
        r.headers_mut()
            .insert(LOCATION, HeaderValue::from_static("/login"));
        r
    } else {
        (StatusCode::OK, "Sesión cerrada").into_response()
    };

    if let Ok(val) = HeaderValue::from_str(&clear_cookie) {
        resp.headers_mut().insert(SET_COOKIE, val);
    }
    resp
}

async fn pos_panel_handler(
    State(state): State<AppState>,
    RequirePos(user): RequirePos,
) -> Response {
    let turno = crate::db::caja_repo::obtener_turno_abierto_usuario(&state.db, user.user_id)
        .await
        .ok()
        .flatten();
    let medios_pago = crate::db::medios_pago_repo::listar_medios_pago(&state.db, true)
        .await
        .unwrap_or_default();
    let clientes: Vec<crate::domain::cc::ClienteResumen> =
        crate::db::cc_repo::listar_clientes(&state.db)
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|c| c.activo)
            .collect();
    match state.templates.render_pos_panel(
        &user.username,
        user.rol.as_str(),
        turno.as_ref(),
        state.config.hid_max_interval_ms,
        &medios_pago,
        &clientes,
    ) {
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
        create_user(&state.db, "cajero1", "caja123", None, Role::Caja)
            .await
            .unwrap();
        let app = build_router(state);

        // Login CAJA
        let login_req = Request::builder()
            .method("POST")
            .uri("/login")
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from("username=cajero1&password=caja123"))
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

        // CAJA accede a /pos/panel y /caja/panel -> 200, pero no a /admin/panel -> 403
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
        assert_eq!(caja_res.status(), StatusCode::OK);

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

    #[tokio::test]
    async fn activos_css_y_fuentes_woff2_responden_con_cache_inmutable() {
        let dir = TempDir::new().unwrap();
        let app = build_router(test_state(&dir, false));

        let css_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/static/app.css")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(css_res.status(), StatusCode::OK);

        for uri in [
            "/static/fonts/poppins-400.woff2",
            "/static/fonts/poppins-600.woff2",
            "/static/fonts/poppins-700.woff2",
            "/static/fonts/ibm-plex-mono-400.woff2",
            "/static/fonts/ibm-plex-mono-600.woff2",
        ] {
            let res = app
                .clone()
                .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK, "uri={uri}");
            assert_eq!(
                res.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()),
                Some("font/woff2"),
                "uri={uri}"
            );
            assert_eq!(
                res.headers()
                    .get(CACHE_CONTROL)
                    .and_then(|v| v.to_str().ok()),
                Some("public, max-age=31536000, immutable"),
                "uri={uri}"
            );
        }
    }

    #[tokio::test]
    async fn login_y_logout_htmx_emiten_hx_redirect_y_conservan_json() {
        let dir = TempDir::new().unwrap();
        let state = test_state(&dir, false);
        reset_admin(&state.db, "admin", "admin123").unwrap();
        create_user(&state.db, "cajero1", "caja123", None, Role::Caja)
            .await
            .unwrap();
        let app = build_router(state);

        for (user, pass, expected_dest) in [
            ("admin", "admin123", "/admin/panel"),
            ("cajero1", "caja123", "/caja/panel"),
        ] {
            let res = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/login")
                        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                        .header("HX-Request", "true")
                        .body(Body::from(format!("username={user}&password={pass}")))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::OK);
            assert_eq!(
                res.headers()
                    .get("HX-Redirect")
                    .and_then(|v| v.to_str().ok()),
                Some(expected_dest)
            );
        }

        // Error 401 con HX-Request devuelve fragmento .alert-danger
        let err_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/login")
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .header("HX-Request", "true")
                    .body(Body::from("username=admin&password=mal"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(err_res.status(), StatusCode::UNAUTHORIZED);

        // Logout con HX-Request emite HX-Redirect: /login
        let logout_res = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/logout")
                    .header("HX-Request", "true")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(logout_res.status(), StatusCode::OK);
        assert_eq!(
            logout_res
                .headers()
                .get("HX-Redirect")
                .and_then(|v| v.to_str().ok()),
            Some("/login")
        );
    }
}
