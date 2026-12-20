use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{body::Bytes, Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::auth::rbac::RequireAdmin;
use crate::db::inventario_repo::{ajustar_stock_manual, consultar_inventario};
use crate::db::DbError;
use crate::domain::inventario::{AjusteStockInput, InventarioError, InventarioFiltro};

use super::htmx::{htmx_alert_danger, htmx_alert_success, is_htmx, should_respond_htmx, wants_json};
use super::routes::AppState;

#[derive(Debug, Deserialize)]
pub struct InventarioQuery {
    pub q: Option<String>,
    pub categoria_id: Option<String>,
    pub estado: Option<String>,
}

impl InventarioQuery {
    fn into_filtro(self) -> InventarioFiltro {
        let categoria_id = self
            .categoria_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|s| s.parse::<i64>().ok())
            .filter(|id| *id > 0);
        InventarioFiltro {
            q: self.q,
            categoria_id,
            estado: self.estado,
        }
    }
}

pub fn inventario_router() -> Router<AppState> {
    Router::new()
        .route("/admin/inventario", get(admin_inventario_handler))
        .route(
            "/admin/inventario/ajustar",
            post(admin_inventario_ajustar_handler),
        )
}

fn inventario_error_to_response(headers: &HeaderMap, err: InventarioError) -> Response {
    let (status, msg) = match &err {
        InventarioError::ProductoIdInvalido
        | InventarioError::CantidadCero
        | InventarioError::MotivoInvalido
        | InventarioError::OverflowStock => (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()),
        InventarioError::ProductoNoEncontrado(_) => (StatusCode::NOT_FOUND, err.to_string()),
        InventarioError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "escritor ocupado, reintente en unos segundos".to_string(),
        ),
        InventarioError::Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, err.to_string()),
    };

    if should_respond_htmx(headers) {
        return htmx_alert_danger(status, &msg);
    }
    (status, Json(json!({ "error": msg }))).into_response()
}

fn parse_ajuste_input(headers: &HeaderMap, body: &[u8]) -> Result<AjusteStockInput, String> {
    let ct = headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ct.contains("application/json") {
        serde_json::from_slice::<AjusteStockInput>(body)
            .map_err(|e| format!("JSON inválido: {e}"))
    } else {
        let s = std::str::from_utf8(body).map_err(|_| "codificación UTF-8 inválida".to_string())?;
        let uri: axum::http::Uri = format!("/?{s}")
            .parse()
            .map_err(|e| format!("formulario inválido: {e}"))?;
        let axum::extract::Query(input) =
            axum::extract::Query::<AjusteStockInput>::try_from_uri(&uri)
                .map_err(|e| format!("formulario inválido: {e}"))?;
        Ok(input)
    }
}

async fn admin_inventario_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Query(query): Query<InventarioQuery>,
) -> Response {
    let filtro = query.into_filtro();
    let vista = match consultar_inventario(&state.db, filtro).await {
        Ok(v) => v,
        Err(err) => return inventario_error_to_response(&headers, err),
    };

    if wants_json(&headers) {
        return (StatusCode::OK, Json(vista)).into_response();
    }

    if is_htmx(&headers) {
        return match state.templates.render_admin_inventario_tabla(&vista) {
            Ok(html) => Html(html).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }

    let turno = crate::db::caja_repo::obtener_ultimo_turno_abierto_global(&state.db)
        .await
        .ok()
        .flatten();

    match state.templates.render_admin_inventario(
        &user.username,
        user.rol.as_str(),
        &vista,
        turno.as_ref(),
    ) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn admin_inventario_ajustar_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let input = match parse_ajuste_input(&headers, &body) {
        Ok(i) => i,
        Err(msg) => {
            if should_respond_htmx(&headers) {
                return htmx_alert_danger(StatusCode::UNPROCESSABLE_ENTITY, &msg);
            }
            return (StatusCode::UNPROCESSABLE_ENTITY, Json(json!({ "error": msg })))
                .into_response();
        }
    };

    match ajustar_stock_manual(&state.db, user.user_id, input).await {
        Ok(res) => {
            if should_respond_htmx(&headers) {
                let mut resp = htmx_alert_success(
                    StatusCode::OK,
                    &format!(
                        "Stock de \"{}\" actualizado: {} → {} mili-u.",
                        res.producto_nombre, res.stock_anterior_mili, res.stock_nuevo_mili
                    ),
                    true,
                    true,
                );
                resp.headers_mut().insert(
                    "HX-Trigger",
                    HeaderValue::from_static("erp:close-dialog, inventario:updated"),
                );
                return resp;
            }
            (StatusCode::OK, Json(res)).into_response()
        }
        Err(err) => inventario_error_to_response(&headers, err),
    }
}
