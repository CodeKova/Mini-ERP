use axum::body::to_bytes;
use axum::extract::{Multipart, Query, Request, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::auth::rbac::RequireAdmin;
use crate::db::{csv_repo, DbError};
use crate::domain::csv_bridge::CsvError;

use super::routes::AppState;

const MAX_CSV_UPLOAD_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Deserialize)]
pub struct RangoFechasQuery {
    pub desde: Option<String>,
    pub hasta: Option<String>,
}

pub fn csv_router() -> Router<AppState> {
    Router::new()
        .route("/admin/csv", get(admin_csv_handler))
        .route("/admin/csv/catalogo/importar", post(importar_catalogo_handler))
        .route("/admin/csv/catalogo/exportar", get(exportar_catalogo_handler))
        .route("/admin/csv/ventas/exportar", get(exportar_ventas_handler))
        .route("/admin/csv/compras/exportar", get(exportar_compras_handler))
}

fn csv_error_to_response(err: CsvError) -> Response {
    match err {
        CsvError::Validacion(errores) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "errores de validación en CSV",
                "errores": errores
            })),
        )
            .into_response(),
        CsvError::FechaInvalida(_) | CsvError::CategoriaConflicto(_) | CsvError::Formato(_) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
        CsvError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        )
            .into_response(),
        CsvError::Db(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response()
        }
    }
}

fn csv_download_response(filename: &str, body: String) -> Response {
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        body,
    )
        .into_response()
}

async fn admin_csv_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
) -> Response {
    match state
        .templates
        .render_admin_csv(&user.username, user.rol.as_str())
    {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn importar_catalogo_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    req: Request,
) -> Response {
    let is_multipart = req
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.starts_with("multipart/form-data"));

    let bytes = if is_multipart {
        use axum::extract::FromRequest;
        let mut multipart = match Multipart::from_request(req, &state).await {
            Ok(m) => m,
            Err(err) => return err.into_response(),
        };
        let mut extracted: Option<Vec<u8>> = None;
        while let Ok(Some(field)) = multipart.next_field().await {
            let is_archivo = field.name() == Some("archivo");
            if let Ok(data) = field.bytes().await {
                if is_archivo || extracted.is_none() {
                    extracted = Some(data.to_vec());
                    if is_archivo {
                        break;
                    }
                }
            }
        }
        match extracted {
            Some(b) => b,
            None => {
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(json!({ "error": "falta el archivo CSV en el formulario" })),
                )
                    .into_response();
            }
        }
    } else {
        match to_bytes(req.into_body(), MAX_CSV_UPLOAD_BYTES).await {
            Ok(b) => b.to_vec(),
            Err(_) => {
                return (
                    StatusCode::PAYLOAD_TOO_LARGE,
                    Json(json!({ "error": "archivo CSV demasiado grande" })),
                )
                    .into_response();
            }
        }
    };

    match csv_repo::importar_catalogo_csv(&state.db, user.user_id, &bytes).await {
        Ok(resumen) => (StatusCode::OK, Json(resumen)).into_response(),
        Err(err) => csv_error_to_response(err),
    }
}

async fn exportar_catalogo_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
) -> Response {
    match csv_repo::exportar_catalogo_csv(&state.db).await {
        Ok(csv_str) => csv_download_response("catalogo.csv", csv_str),
        Err(err) => csv_error_to_response(err),
    }
}

async fn exportar_ventas_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    Query(query): Query<RangoFechasQuery>,
) -> Response {
    match csv_repo::exportar_ventas_csv(
        &state.db,
        query.desde.as_deref(),
        query.hasta.as_deref(),
    )
    .await
    {
        Ok(csv_str) => csv_download_response("ventas_contable.csv", csv_str),
        Err(err) => csv_error_to_response(err),
    }
}

async fn exportar_compras_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    Query(query): Query<RangoFechasQuery>,
) -> Response {
    match csv_repo::exportar_compras_csv(
        &state.db,
        query.desde.as_deref(),
        query.hasta.as_deref(),
    )
    .await
    {
        Ok(csv_str) => csv_download_response("compras_contable.csv", csv_str),
        Err(err) => csv_error_to_response(err),
    }
}
