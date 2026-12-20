use axum::extract::{Query, State};
use axum::http::header::ACCEPT;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;

use crate::auth::rbac::RequireCaja;
use crate::db::{caja_repo, devoluciones_repo, DbError};
use crate::domain::devoluciones::{DevolucionError, NuevaDevolucionInput};
use crate::domain::ventas::VentaError;

use super::routes::AppState;

#[derive(Debug, Deserialize)]
pub struct BuscarTicketsQuery {
    #[serde(default)]
    pub q: String,
}

pub fn devoluciones_router() -> Router<AppState> {
    Router::new()
        .route(
            "/caja/devoluciones",
            get(devoluciones_panel_handler).post(registrar_devolucion_handler),
        )
        .route(
            "/caja/devoluciones/buscar-tickets",
            get(buscar_tickets_handler),
        )
}

fn devolucion_error_to_response(err: DevolucionError) -> Response {
    match err {
        DevolucionError::VentaNoEncontrada(_) | DevolucionError::BoletaNoEncontrada(_) => {
            (StatusCode::NOT_FOUND, err.to_string()).into_response()
        }
        DevolucionError::IdempotencyConflict
        | DevolucionError::BoletaCancelada(_)
        | DevolucionError::SinTurnoAbierto => {
            (StatusCode::CONFLICT, err.to_string()).into_response()
        }
        DevolucionError::AutorizacionSupervisorRequerida
        | DevolucionError::PinSupervisorInvalido => {
            (StatusCode::FORBIDDEN, err.to_string()).into_response()
        }
        DevolucionError::Venta(VentaError::AutorizacionSupervisorRequerida { .. })
        | DevolucionError::Venta(VentaError::PinSupervisorInvalido) => {
            (StatusCode::FORBIDDEN, err.to_string()).into_response()
        }
        DevolucionError::Venta(VentaError::IdempotencyConflict)
        | DevolucionError::Venta(VentaError::SinTurnoAbierto) => {
            (StatusCode::CONFLICT, err.to_string()).into_response()
        }
        DevolucionError::IdempotencyKeyVacio
        | DevolucionError::MotivoVacio
        | DevolucionError::ItemsVacios
        | DevolucionError::ProductoInvalido(_)
        | DevolucionError::CantidadInvalida { .. }
        | DevolucionError::CantidadExcedeVendida { .. }
        | DevolucionError::BoletaRequerida
        | DevolucionError::MontoSuperaSaldoBoleta { .. }
        | DevolucionError::CambioVentaRequerido
        | DevolucionError::CambioInvalido(_)
        | DevolucionError::Venta(_)
        | DevolucionError::Money(_) => {
            (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()).into_response()
        }
        DevolucionError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        )
            .into_response(),
        DevolucionError::Db(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response()
        }
    }
}

async fn devoluciones_panel_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
) -> Response {
    let wants_json = headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.contains("application/json"))
        .unwrap_or(false);

    if wants_json {
        return (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    }

    let turno = caja_repo::obtener_turno_abierto_usuario(&state.db, user.user_id)
        .await
        .ok()
        .flatten();

    match state
        .templates
        .render_caja_devoluciones(&user.username, user.rol.as_str(), turno.as_ref())
    {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn buscar_tickets_handler(
    State(state): State<AppState>,
    RequireCaja(_user): RequireCaja,
    Query(params): Query<BuscarTicketsQuery>,
) -> Response {
    let q = params.q.trim().to_string();
    match devoluciones_repo::buscar_tickets_para_devolucion(&state.db, &q).await {
        Ok(tickets) => match state.templates.render_caja_devoluciones_tickets(&tickets, &q) {
            Ok(html) => Html(html).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Err(err) => devolucion_error_to_response(err),
    }
}

async fn registrar_devolucion_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    Json(req): Json<NuevaDevolucionInput>,
) -> Response {
    match devoluciones_repo::registrar_devolucion(&state.db, user.user_id, user.rol, req).await {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(err) => devolucion_error_to_response(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::create_user;
    use crate::config::Config;
    use crate::db::Database;
    use crate::web::routes::build_router;
    use crate::web::templates::TemplateEngine;
    use axum::body::Body;
    use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
    use axum::http::Request;
    use tempfile::TempDir;
    use tower::ServiceExt;

    #[tokio::test]
    async fn ruta_devoluciones_responde_html_y_valida_payload() {
        let dir = TempDir::new().unwrap();
        let config = Config {
            db_path: dir.path().join("web_dev.db"),
            cookie_secure: false,
            ..Default::default()
        };
        let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();
        create_user(&db, "caja_dv", "pass123", None, Role::Caja)
            .await
            .unwrap();
        let templates = TemplateEngine::new().unwrap();
        let app = build_router(AppState::new(db, config, templates));

        let login_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/login")
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("username=caja_dv&password=pass123"))
                    .unwrap(),
            )
            .await
            .unwrap();
        let cookie = login_res
            .headers()
            .get(SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();

        let get_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/caja/devoluciones")
                    .header(COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_res.status(), StatusCode::OK);

        let bad_post = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/caja/devoluciones")
                    .header(COOKIE, &cookie)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"idempotency_key":"d1","destino_monetario":"EFECTIVO_CAJA","motivo":"","items":[]}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_post.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}
