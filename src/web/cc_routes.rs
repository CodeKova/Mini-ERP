use axum::extract::{Path, State};
use axum::http::header::ACCEPT;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::auth::rbac::RequireCaja;
use crate::db::{cc_repo, DbError};
use crate::domain::cc::{
    CcError, NuevoClienteInput, NuevoCobroCcInput, RevertirCobroCcInput,
};

use super::routes::AppState;

pub fn cc_router() -> Router<AppState> {
    Router::new()
        .route(
            "/caja/clientes",
            get(listar_clientes_handler).post(crear_cliente_handler),
        )
        .route("/caja/cuentas-corrientes", get(cc_panel_handler))
        .route(
            "/caja/cuentas-corrientes/clientes/{id}",
            get(estado_cuenta_cliente_handler),
        )
        .route(
            "/caja/cuentas-corrientes/cobros",
            post(registrar_cobro_cc_handler),
        )
        .route(
            "/caja/cuentas-corrientes/movimientos/{id}/revertir",
            post(revertir_cobro_cc_handler),
        )
}

fn cc_error_to_response(err: CcError) -> Response {
    match err {
        CcError::ClienteNoEncontrado(_)
        | CcError::BoletaNoEncontrada(_)
        | CcError::MovimientoNoEncontrado(_) => {
            (StatusCode::NOT_FOUND, err.to_string()).into_response()
        }
        CcError::IdempotencyConflict
        | CcError::BoletaCancelada(_)
        | CcError::DobleReversion(_)
        | CcError::DocumentoDuplicado(_) => {
            (StatusCode::CONFLICT, err.to_string()).into_response()
        }
        CcError::AutorizacionSupervisorRequerida | CcError::PinSupervisorInvalido => {
            (StatusCode::FORBIDDEN, err.to_string()).into_response()
        }
        CcError::IdempotencyKeyVacio
        | CcError::DatosInvalidos(_)
        | CcError::MontoSuperaSaldo { .. }
        | CcError::SinTurnoAbierto
        | CcError::CuentaTransferenciaInvalida(_)
        | CcError::MovimientoNoRevertible
        | CcError::ImpactoCajaSoloEfectivo
        | CcError::Money(_) => {
            (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()).into_response()
        }
        CcError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        )
            .into_response(),
        CcError::Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response(),
    }
}

fn wants_json(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.contains("application/json"))
        .unwrap_or(false)
}

async fn listar_clientes_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
) -> Response {
    match cc_repo::listar_clientes(&state.db).await {
        Ok(clientes) if wants_json(&headers) => (StatusCode::OK, Json(clientes)).into_response(),
        Ok(clientes) => match state
            .templates
            .render_caja_clientes(&user.username, user.rol.as_str(), &clientes)
        {
            Ok(html) => Html(html).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Err(err) => cc_error_to_response(err),
    }
}

async fn crear_cliente_handler(
    State(state): State<AppState>,
    RequireCaja(_user): RequireCaja,
    Json(req): Json<NuevoClienteInput>,
) -> Response {
    match cc_repo::crear_cliente(&state.db, req).await {
        Ok(cli) => (StatusCode::CREATED, Json(cli)).into_response(),
        Err(err) => cc_error_to_response(err),
    }
}

async fn cc_panel_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
) -> Response {
    match cc_repo::listar_clientes(&state.db).await {
        Ok(clientes) if wants_json(&headers) => (StatusCode::OK, Json(clientes)).into_response(),
        Ok(clientes) => match state.templates.render_caja_cuentas_corrientes(
            &user.username,
            user.rol.as_str(),
            &clientes,
        ) {
            Ok(html) => Html(html).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        },
        Err(err) => cc_error_to_response(err),
    }
}

async fn estado_cuenta_cliente_handler(
    State(state): State<AppState>,
    RequireCaja(_user): RequireCaja,
    Path(cliente_id): Path<i64>,
) -> Response {
    match cc_repo::obtener_estado_cuenta_cliente(&state.db, cliente_id).await {
        Ok(estado) => (StatusCode::OK, Json(estado)).into_response(),
        Err(err) => cc_error_to_response(err),
    }
}

async fn registrar_cobro_cc_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    Json(req): Json<NuevoCobroCcInput>,
) -> Response {
    match cc_repo::registrar_cobro_cc(&state.db, user.user_id, req).await {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(err) => cc_error_to_response(err),
    }
}

async fn revertir_cobro_cc_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    Path(movimiento_id): Path<i64>,
    Json(req): Json<RevertirCobroCcInput>,
) -> Response {
    match cc_repo::revertir_cobro_cc(&state.db, user.user_id, user.rol, movimiento_id, req).await {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(err) => cc_error_to_response(err),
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
    async fn rutas_cc_protegidas_por_rbac_y_operativas() {
        let dir = TempDir::new().unwrap();
        let config = Config {
            db_path: dir.path().join("web_cc.db"),
            cookie_secure: false,
            ..Default::default()
        };
        let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();
        create_user(&db, "caja_w", "pass123", None, Role::Caja)
            .await
            .unwrap();
        let templates = TemplateEngine::new().unwrap();
        let app = build_router(AppState::new(db, config, templates));

        // Sin auth -> 401
        let unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/caja/clientes")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // Login caja
        let login_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/login")
                    .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("username=caja_w&password=pass123"))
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

        let crear = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/caja/clientes")
                    .header(COOKIE, &cookie)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"nombre":"Cli Web","limite_credito_centavos":50000}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(crear.status(), StatusCode::CREATED);

        let panel = app
            .oneshot(
                Request::builder()
                    .uri("/caja/cuentas-corrientes")
                    .header(COOKIE, &cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(panel.status(), StatusCode::OK);
    }
}
