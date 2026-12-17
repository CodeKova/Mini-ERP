use axum::extract::{Path, State};
use axum::http::header::LOCATION;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Router};
use serde::Deserialize;

use crate::auth::rbac::RequireAdmin;
use crate::auth::session::now_unix_ts;
use crate::auth::tokens::{create_api_token, list_api_tokens, revoke_api_token};
use crate::auth::AuthError;

use super::routes::AppState;

pub fn tokens_router() -> Router<AppState> {
    Router::new()
        .route("/admin/tokens", get(admin_tokens_get).post(admin_tokens_post))
        .route("/admin/tokens/{id}/revocar", post(admin_tokens_revoke))
}

#[derive(Debug, Deserialize)]
pub struct CreateTokenForm {
    pub nombre: String,
    #[serde(default)]
    pub ttl_dias: Option<String>,
}

async fn render_tokens_page(
    state: &AppState,
    username: &str,
    rol: &str,
    nuevo_token: Option<String>,
    error_msg: Option<String>,
    status: StatusCode,
) -> Response {
    let tokens_res = list_api_tokens(&state.db, None).await;
    let now = now_unix_ts();

    let rows: Vec<serde_json::Value> = match tokens_res {
        Ok(list) => list
            .into_iter()
            .map(|t| {
                let estado = t.estado(now);
                serde_json::json!({
                    "id": t.id,
                    "username": t.username,
                    "nombre": t.nombre,
                    "token_prefix": t.token_prefix,
                    "estado": estado,
                    "creado_ts": t.creado_ts,
                    "expira_ts": t.expira_ts,
                    "revocada_ts": t.revocada_ts,
                })
            })
            .collect(),
        Err(_) => Vec::new(),
    };

    match state.templates.render_admin_tokens(
        username,
        rol,
        &rows,
        nuevo_token.as_deref(),
        error_msg.as_deref(),
    ) {
        Ok(html) => (status, Html(html)).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error de plantilla").into_response(),
    }
}

async fn admin_tokens_get(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
) -> Response {
    render_tokens_page(
        &state,
        &user.username,
        user.rol.as_str(),
        None,
        None,
        StatusCode::OK,
    )
    .await
}

async fn admin_tokens_post(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    Form(form): Form<CreateTokenForm>,
) -> Response {
    let ttl_parsed = match form.ttl_dias.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match raw.parse::<u64>() {
            Ok(v) => Some(v),
            Err(_) => {
                return render_tokens_page(
                    &state,
                    &user.username,
                    user.rol.as_str(),
                    None,
                    Some("ttl_dias debe ser un entero positivo".to_string()),
                    StatusCode::UNPROCESSABLE_ENTITY,
                )
                .await;
            }
        },
        None => None,
    };

    match create_api_token(&state.db, user.user_id, &form.nombre, ttl_parsed).await {
        Ok((_info, raw_token)) => {
            render_tokens_page(
                &state,
                &user.username,
                user.rol.as_str(),
                Some(raw_token),
                None,
                StatusCode::CREATED,
            )
            .await
        }
        Err(AuthError::InvalidInput(msg)) => {
            render_tokens_page(
                &state,
                &user.username,
                user.rol.as_str(),
                None,
                Some(msg),
                StatusCode::UNPROCESSABLE_ENTITY,
            )
            .await
        }
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error creando API token").into_response(),
    }
}

async fn admin_tokens_revoke(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    Path(id): Path<i64>,
) -> Response {
    match revoke_api_token(&state.db, id).await {
        Ok(_) => (StatusCode::SEE_OTHER, [(LOCATION, "/admin/tokens")]).into_response(),
        Err(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error revocando API token").into_response(),
    }
}
