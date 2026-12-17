use axum::body::{to_bytes, Body};
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;

use crate::auth::rbac::{ApiTokenId, RequireAdmin};
use crate::db::ingesta_repo::{
    ejecutar_lote_ingesta, obtener_lote_ingesta, simular_lote_ingesta, IngestaRepoError,
};
use crate::db::DbError;
use crate::domain::ingesta::{
    validar_uuid_v4, validar_y_normalizar_lote, IngestaErrorItem, IngestaLoteRequest,
    MAX_PAYLOAD_BYTES,
};

use super::routes::AppState;

pub fn ingesta_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ingesta/lote", post(ingestar_lote_handler))
        .route(
            "/api/v1/ingesta/lotes/{idempotency_key}",
            get(obtener_lote_handler),
        )
}

fn ingesta_error_to_response(err: IngestaRepoError) -> Response {
    match err {
        IngestaRepoError::Validacion(errores) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "errores de validación en lote",
                "errores": errores
            })),
        )
            .into_response(),
        IngestaRepoError::Conflicto(errores) => (
            StatusCode::CONFLICT,
            Json(json!({
                "error": "conflicto de integridad o idempotencia",
                "errores": errores
            })),
        )
            .into_response(),
        IngestaRepoError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "error": "escritor ocupado, reintente en unos segundos"
            })),
        )
            .into_response(),
        IngestaRepoError::Db(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "error interno" })),
        )
            .into_response(),
    }
}

async fn ingestar_lote_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    token_ext: Option<Extension<ApiTokenId>>,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let bytes = match to_bytes(body, MAX_PAYLOAD_BYTES).await {
        Ok(b) => b,
        Err(_) => {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(json!({
                    "error": format!("El payload supera el máximo permitido de {MAX_PAYLOAD_BYTES} bytes (2 MiB)")
                })),
            )
                .into_response();
        }
    };

    let req: IngestaLoteRequest = match serde_json::from_slice(&bytes) {
        Ok(r) => r,
        Err(e) => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "error": "JSON inválido en cuerpo de ingesta",
                    "errores": [IngestaErrorItem {
                        entidad: "lote".to_string(),
                        indice: 0,
                        campo: "body".to_string(),
                        codigo_error: "JSON_INVALIDO".to_string(),
                        mensaje: e.to_string(),
                    }]
                })),
            )
                .into_response();
        }
    };

    if let Some(header_val) = headers.get("Idempotency-Key").and_then(|v| v.to_str().ok()) {
        let h_norm = header_val.trim().to_ascii_lowercase();
        let b_norm = req.idempotency_key.trim().to_ascii_lowercase();
        if h_norm != b_norm {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "error": "El header Idempotency-Key no coincide con payload.idempotency_key",
                    "errores": [IngestaErrorItem {
                        entidad: "lote".to_string(),
                        indice: 0,
                        campo: "idempotency_key".to_string(),
                        codigo_error: "IDEMPOTENCY_KEY_MISMATCH".to_string(),
                        mensaje: "El header Idempotency-Key difiere de idempotency_key en el JSON".to_string(),
                    }]
                })),
            )
                .into_response();
        }
    }

    let lote = match validar_y_normalizar_lote(&req) {
        Ok(l) => l,
        Err(errores) => {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(json!({
                    "error": "errores de validación en lote",
                    "errores": errores
                })),
            )
                .into_response();
        }
    };

    if lote.dry_run {
        return match simular_lote_ingesta(&state.db, lote).await {
            Ok(res) => (StatusCode::OK, Json(res)).into_response(),
            Err(e) => ingesta_error_to_response(e),
        };
    }

    let token_id = token_ext.map(|Extension(t)| t.0);
    match ejecutar_lote_ingesta(&state.db, lote, user.user_id, token_id).await {
        Ok(res) => {
            let status = if res.idempotente {
                StatusCode::OK
            } else {
                StatusCode::CREATED
            };
            (status, Json(res)).into_response()
        }
        Err(e) => ingesta_error_to_response(e),
    }
}

async fn obtener_lote_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    Path(idempotency_key): Path<String>,
) -> Response {
    if !validar_uuid_v4(&idempotency_key) {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({
                "error": "idempotency_key debe ser un UUIDv4 válido"
            })),
        )
            .into_response();
    }

    match obtener_lote_ingesta(&state.db, &idempotency_key).await {
        Ok(Some(detalle)) => (StatusCode::OK, Json(detalle)).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "lote no encontrado" })),
        )
            .into_response(),
        Err(e) => ingesta_error_to_response(e),
    }
}
