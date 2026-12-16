use axum::extract::{FromRequest, Request, State};
use axum::http::header::{ACCEPT, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::json;

use crate::auth::rbac::RequireAdmin;
use crate::db::{catalogo_repo, proveedores_repo, remarcador_repo, DbError};
use crate::domain::catalogo::TipoCategoria;
use crate::domain::money::parsear_porcentaje_a_bp;
use crate::domain::remarcador::{
    ConfirmarRemarcacionInput, FiltroRemarcacion, RemarcadorError,
};

use super::routes::AppState;

pub fn remarcador_router() -> Router<AppState> {
    Router::new()
        .route("/admin/remarcador", get(admin_remarcador_handler))
        .route("/admin/remarcador/preview", post(preview_remarcador_handler))
        .route(
            "/admin/remarcador/confirmar",
            post(confirmar_remarcador_handler),
        )
}

#[derive(Debug, Deserialize)]
pub struct PreviewRemarcadorPayload {
    #[serde(default)]
    pub porcentaje_bp: Option<i64>,
    #[serde(default)]
    pub porcentaje_pct: Option<String>,
    #[serde(default)]
    pub rubro_id: Option<i64>,
    #[serde(default)]
    pub marca_id: Option<i64>,
    #[serde(default)]
    pub proveedor_id: Option<i64>,
    #[serde(default = "default_true")]
    pub solo_activos: bool,
}

#[derive(Debug, Deserialize)]
pub struct ConfirmarRemarcadorPayload {
    pub idempotency_key: String,
    #[serde(default)]
    pub porcentaje_bp: Option<i64>,
    #[serde(default)]
    pub porcentaje_pct: Option<String>,
    #[serde(default)]
    pub rubro_id: Option<i64>,
    #[serde(default)]
    pub marca_id: Option<i64>,
    #[serde(default)]
    pub proveedor_id: Option<i64>,
    #[serde(default = "default_true")]
    pub solo_activos: bool,
    pub motivo: String,
}

fn resolver_porcentaje_bp(
    bp: Option<i64>,
    pct: Option<&str>,
) -> Result<i64, RemarcadorError> {
    if let Some(v) = bp {
        return Ok(v);
    }
    if let Some(raw) = pct {
        return parsear_porcentaje_a_bp(raw)
            .map(|b| b.0)
            .map_err(RemarcadorError::Money);
    }
    Err(RemarcadorError::PorcentajeInvalido(
        "Debe indicar un porcentaje válido".to_string(),
    ))
}

fn default_true() -> bool {
    true
}

fn is_hx_request(headers: &HeaderMap) -> bool {
    headers
        .get("HX-Request")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
}

fn wants_html(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("text/html"))
}

struct JsonOrForm<T>(T);

impl<S, T> FromRequest<S> for JsonOrForm<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let is_form = req
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|ct| ct.starts_with("application/x-www-form-urlencoded"));

        if is_form {
            Form::<T>::from_request(req, state)
                .await
                .map(|Form(val)| JsonOrForm(val))
                .map_err(IntoResponse::into_response)
        } else {
            Json::<T>::from_request(req, state)
                .await
                .map(|Json(val)| JsonOrForm(val))
                .map_err(IntoResponse::into_response)
        }
    }
}

fn remarcador_error_to_response(err: RemarcadorError) -> Response {
    match err {
        RemarcadorError::ConflictoIdempotencia => (
            StatusCode::CONFLICT,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
        RemarcadorError::PorcentajeInvalido(_)
        | RemarcadorError::MotivoInvalido(_)
        | RemarcadorError::IdempotencyKeyInvalida(_)
        | RemarcadorError::SinProductosAfectados
        | RemarcadorError::Money(_) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
        RemarcadorError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        )
            .into_response(),
        RemarcadorError::Db(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response()
        }
    }
}

async fn admin_remarcador_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
) -> Response {
    let historial = match remarcador_repo::listar_historial_remarcaciones(&state.db, 20).await {
        Ok(h) => h,
        Err(err) => return remarcador_error_to_response(err),
    };

    if !wants_html(&headers) {
        return (StatusCode::OK, Json(json!({ "historial": historial }))).into_response();
    }

    let rubros = catalogo_repo::listar_categorias(&state.db, Some(TipoCategoria::Rubro))
        .await
        .unwrap_or_default();
    let marcas = catalogo_repo::listar_categorias(&state.db, Some(TipoCategoria::Marca))
        .await
        .unwrap_or_default();
    let proveedores = proveedores_repo::listar_proveedores(&state.db)
        .await
        .unwrap_or_default();

    match state.templates.render_admin_remarcador(
        &user.username,
        user.rol.as_str(),
        &rubros,
        &marcas,
        &proveedores,
        &historial,
    ) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn preview_remarcador_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    JsonOrForm(payload): JsonOrForm<PreviewRemarcadorPayload>,
) -> Response {
    let porcentaje_bp = match resolver_porcentaje_bp(
        payload.porcentaje_bp,
        payload.porcentaje_pct.as_deref(),
    ) {
        Ok(bp) => bp,
        Err(err) => return remarcador_error_to_response(err),
    };
    let filtros = FiltroRemarcacion {
        rubro_id: payload.rubro_id,
        marca_id: payload.marca_id,
        proveedor_id: payload.proveedor_id,
        solo_activos: payload.solo_activos,
    };

    match remarcador_repo::previsualizar_remarcacion(&state.db, porcentaje_bp, filtros)
        .await
    {
        Ok(preview) => {
            if is_hx_request(&headers) {
                match state.templates.render_admin_remarcador_preview(&preview) {
                    Ok(html) => Html(html).into_response(),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            } else {
                (StatusCode::OK, Json(preview)).into_response()
            }
        }
        Err(err) => remarcador_error_to_response(err),
    }
}

async fn confirmar_remarcador_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    JsonOrForm(payload): JsonOrForm<ConfirmarRemarcadorPayload>,
) -> Response {
    let porcentaje_bp = match resolver_porcentaje_bp(
        payload.porcentaje_bp,
        payload.porcentaje_pct.as_deref(),
    ) {
        Ok(bp) => bp,
        Err(err) => return remarcador_error_to_response(err),
    };
    let input = ConfirmarRemarcacionInput {
        idempotency_key: payload.idempotency_key,
        porcentaje_bp,
        filtros: FiltroRemarcacion {
            rubro_id: payload.rubro_id,
            marca_id: payload.marca_id,
            proveedor_id: payload.proveedor_id,
            solo_activos: payload.solo_activos,
        },
        motivo: payload.motivo,
    };

    match remarcador_repo::confirmar_remarcacion(&state.db, user.user_id, input).await {
        Ok(confirmada) => (StatusCode::OK, Json(confirmada)).into_response(),
        Err(err) => remarcador_error_to_response(err),
    }
}
