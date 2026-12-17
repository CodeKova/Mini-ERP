use axum::body::{to_bytes, Body};
use axum::extract::{Extension, State};
use axum::http::header::ALLOW;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::auth::rbac::{ApiTokenId, RequireAdmin};
use crate::db::ingesta_repo::{
    ejecutar_lote_ingesta, obtener_lote_ingesta, simular_lote_con_impacto,
    verificar_idempotencia_existente, IngestaRepoError,
};
use crate::db::mcp_repo::consultar_catalogo;
use crate::db::DbError;
use crate::domain::ingesta::{
    validar_uuid_v4, validar_y_normalizar_lote, MAX_PAYLOAD_BYTES,
};
use crate::domain::mcp::{
    catalogo_herramientas_mcp, construir_esquema_ingesta, CatalogoConsultarArgs,
    IngestaConfirmarArgs, IngestaConsultarLoteArgs, IngestaLoteSinDryRun,
    IngestaSimularResponse, MCP_PROTOCOL_VERSION,
};

use super::routes::AppState;

pub fn mcp_router() -> Router<AppState> {
    Router::new().route(
        "/mcp",
        post(mcp_post_handler).get(mcp_get_not_allowed_handler),
    )
}

async fn mcp_get_not_allowed_handler() -> Response {
    let mut resp = (
        StatusCode::METHOD_NOT_ALLOWED,
        Json(json!({ "error": "Use POST /mcp (JSON-RPC 2.0 Streamable HTTP)" })),
    )
        .into_response();
    resp.headers_mut()
        .insert(ALLOW, HeaderValue::from_static("POST"));
    resp
}

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[serde(default)]
    jsonrpc: String,
    #[serde(default)]
    id: Option<Value>,
    #[serde(default)]
    method: String,
    #[serde(default)]
    params: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct ToolCallParams {
    name: String,
    #[serde(default)]
    arguments: Value,
}

fn jsonrpc_ok(id: Value, result: Value) -> Response {
    (
        StatusCode::OK,
        Json(json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": result
        })),
    )
        .into_response()
}

fn jsonrpc_error(id: Value, code: i64, message: impl Into<String>) -> Response {
    (
        StatusCode::OK,
        Json(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {
                "code": code,
                "message": message.into()
            }
        })),
    )
        .into_response()
}

fn tool_ok(structured: Value) -> Value {
    let text = serde_json::to_string(&structured).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": structured,
        "isError": false
    })
}

fn tool_err(codigo_error: &str, mensaje: impl Into<String>, errores: Option<Value>) -> Value {
    let msg = mensaje.into();
    let mut structured = json!({
        "codigo_error": codigo_error,
        "mensaje": msg
    });
    if let Some(errs) = errores {
        structured["errores"] = errs;
    }
    json!({
        "content": [{ "type": "text", "text": msg }],
        "structuredContent": structured,
        "isError": true
    })
}

fn repo_err_to_tool(err: IngestaRepoError) -> Value {
    match err {
        IngestaRepoError::Validacion(errs) => {
            tool_err("VALIDACION_LOTE", "Errores de validación en el lote", Some(json!(errs)))
        }
        IngestaRepoError::Conflicto(errs) => {
            let code = errs
                .first()
                .map(|e| e.codigo_error.as_str())
                .unwrap_or("CONFLICTO_LOTE");
            let code_owned = if code == "IDEMPOTENCY_KEY_CONFLICT" {
                "IDEMPOTENCY_KEY_CONFLICT"
            } else {
                "CONFLICTO_LOTE"
            };
            tool_err(code_owned, "Conflicto de integridad o idempotencia en el lote", Some(json!(errs)))
        }
        IngestaRepoError::Db(DbError::WriterBusyTimeout) => {
            tool_err("WRITER_BUSY_TIMEOUT", "Escritor SQLite ocupado; reintente en unos instantes", None)
        }
        IngestaRepoError::Db(e) => tool_err("ERROR_DB", format!("Error de base de datos: {e}"), None),
    }
}

async fn mcp_post_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    token_ext: Option<Extension<ApiTokenId>>,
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

    let req: JsonRpcRequest = match serde_json::from_slice(&bytes) {
        Ok(r) => r,
        Err(e) => return jsonrpc_error(Value::Null, -32700, format!("Parse error: {e}")),
    };

    let req_id = req.id.clone().unwrap_or(Value::Null);
    if req.jsonrpc != "2.0" || req.method.trim().is_empty() {
        return jsonrpc_error(req_id, -32600, "Invalid Request");
    }

    if req.method == "notifications/initialized" || (req.method.starts_with("notifications/") && req.id.is_none()) {
        return StatusCode::ACCEPTED.into_response();
    }

    let token_id = token_ext.map(|Extension(t)| t.0);

    match req.method.as_str() {
        "initialize" => jsonrpc_ok(
            req_id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false }
                },
                "serverInfo": {
                    "name": "erp-mini-mcp",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }),
        ),
        "ping" => jsonrpc_ok(req_id, json!({})),
        "tools/list" => jsonrpc_ok(
            req_id,
            json!({
                "tools": catalogo_herramientas_mcp()
            }),
        ),
        "tools/call" => {
            let params_val = req.params.unwrap_or(Value::Null);
            let call: ToolCallParams = match serde_json::from_value(params_val) {
                Ok(p) => p,
                Err(e) => return jsonrpc_error(req_id, -32602, format!("Invalid params: {e}")),
            };

            let arguments = if call.arguments.is_null() {
                json!({})
            } else {
                call.arguments
            };

            let result = match call.name.as_str() {
                "ingesta_esquema" => tool_ok(construir_esquema_ingesta()),
                "catalogo_consultar" => handle_catalogo_consultar(&state, arguments).await,
                "ingesta_simular" => {
                    handle_ingesta_simular(&state, user.user_id, token_id, arguments).await
                }
                "ingesta_confirmar" => {
                    handle_ingesta_confirmar(&state, user.user_id, token_id, arguments).await
                }
                "ingesta_consultar_lote" => handle_ingesta_consultar_lote(&state, arguments).await,
                other => {
                    return jsonrpc_error(req_id, -32601, format!("Tool no encontrada: {other}"));
                }
            };

            jsonrpc_ok(req_id, result)
        }
        other => jsonrpc_error(req_id, -32601, format!("Method not found: {other}")),
    }
}

async fn handle_catalogo_consultar(state: &AppState, arguments: Value) -> Value {
    let args: CatalogoConsultarArgs = match serde_json::from_value(arguments) {
        Ok(a) => a,
        Err(e) => return tool_err("PARAMETROS_INVALIDOS", format!("Parámetros inválidos: {e}"), None),
    };
    let limit = match args.effective_limit() {
        Ok(l) => l,
        Err(msg) => return tool_err("PARAMETROS_INVALIDOS", msg, None),
    };
    match consultar_catalogo(&state.db, &args, limit).await {
        Ok(res) => tool_ok(json!(res)),
        Err(e) => tool_err("ERROR_DB", format!("Error consultando catálogo: {e}"), None),
    }
}

async fn handle_ingesta_simular(
    state: &AppState,
    usuario_id: i64,
    token_id: Option<i64>,
    arguments: Value,
) -> Value {
    let raw_lote: IngestaLoteSinDryRun = match serde_json::from_value(arguments) {
        Ok(l) => l,
        Err(e) => return tool_err("PARAMETROS_INVALIDOS", format!("Lote inválido: {e}"), None),
    };
    let req = raw_lote.into_ingesta_request(true);
    let lote = match validar_y_normalizar_lote(&req) {
        Ok(l) => l,
        Err(errs) => {
            return tool_err(
                "VALIDACION_LOTE",
                "El lote contiene errores de validación",
                Some(json!(errs)),
            )
        }
    };
    let payload_hash = lote.payload_hash.clone();

    match simular_lote_con_impacto(&state.db, lote).await {
        Ok((resp, impacto)) => {
            let (confirmation_token, expira_ts) = if resp.idempotente {
                (None, None)
            } else {
                let (tok, exp) = state.mcp_confirmations.issue(
                    usuario_id,
                    token_id,
                    &resp.idempotency_key,
                    resp.modo,
                    &payload_hash,
                );
                (Some(tok), Some(exp))
            };
            tool_ok(json!(IngestaSimularResponse {
                idempotency_key: resp.idempotency_key,
                modo: resp.modo,
                idempotente: resp.idempotente,
                payload_hash,
                impacto,
                confirmation_token,
                expira_ts,
            }))
        }
        Err(e) => repo_err_to_tool(e),
    }
}

async fn handle_ingesta_confirmar(
    state: &AppState,
    usuario_id: i64,
    token_id: Option<i64>,
    arguments: Value,
) -> Value {
    let args: IngestaConfirmarArgs = match serde_json::from_value(arguments) {
        Ok(a) => a,
        Err(e) => return tool_err("PARAMETROS_INVALIDOS", format!("Parámetros inválidos: {e}"), None),
    };
    let req = args.lote.into_ingesta_request(false);
    let lote = match validar_y_normalizar_lote(&req) {
        Ok(l) => l,
        Err(errs) => {
            return tool_err(
                "VALIDACION_LOTE",
                "El lote contiene errores de validación",
                Some(json!(errs)),
            )
        }
    };

    match verificar_idempotencia_existente(
        &state.db,
        &lote.idempotency_key,
        &lote.payload_hash,
        lote.modo,
    )
    .await
    {
        Ok(Some(idemp_resp)) => return tool_ok(json!(idemp_resp)),
        Ok(None) => {}
        Err(e) => return repo_err_to_tool(e),
    }

    if let Err(err) = state.mcp_confirmations.consume(
        &args.confirmation_token,
        usuario_id,
        token_id,
        &lote.idempotency_key,
        lote.modo,
        &lote.payload_hash,
    ) {
        return tool_err(err.codigo_error(), err.to_string(), None);
    }

    match ejecutar_lote_ingesta(&state.db, lote, usuario_id, token_id).await {
        Ok(resp) => tool_ok(json!(resp)),
        Err(e) => repo_err_to_tool(e),
    }
}

async fn handle_ingesta_consultar_lote(state: &AppState, arguments: Value) -> Value {
    let args: IngestaConsultarLoteArgs = match serde_json::from_value(arguments) {
        Ok(a) => a,
        Err(e) => return tool_err("PARAMETROS_INVALIDOS", format!("Parámetros inválidos: {e}"), None),
    };
    if !validar_uuid_v4(&args.idempotency_key) {
        return tool_err(
            "UUID_V4_INVALIDO",
            "idempotency_key debe ser un UUIDv4 válido",
            None,
        );
    }
    match obtener_lote_ingesta(&state.db, &args.idempotency_key).await {
        Ok(Some(detalle)) => tool_ok(json!(detalle)),
        Ok(None) => tool_err("LOTE_NO_ENCONTRADO", "No existe un lote confirmado con ese idempotency_key", None),
        Err(e) => repo_err_to_tool(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::session::reset_admin;
    use crate::auth::tokens::create_api_token_by_username;
    use crate::config::Config;
    use crate::db::Database;
    use crate::web::routes::build_router;
    use crate::web::templates::TemplateEngine;
    use axum::http::header::{AUTHORIZATION, CONTENT_TYPE};
    use axum::http::{Method, Request};
    use http_body_util::BodyExt;
    use tempfile::TempDir;
    use tower::ServiceExt;

    async fn setup_app() -> (TempDir, axum::Router, String) {
        let dir = TempDir::new().unwrap();
        let config = Config {
            db_path: dir.path().join("mcp.db"),
            ..Default::default()
        };
        let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();
        reset_admin(&db, "admin", "secret").unwrap();
        let (_, raw_token) = create_api_token_by_username(&db, "admin", "mcp-unit", None)
            .await
            .unwrap();
        let templates = TemplateEngine::new().unwrap();
        let app = build_router(AppState::new(db, config, templates));
        (dir, app, raw_token)
    }

    async fn post_mcp(app: &axum::Router, token: &str, body: &str) -> (StatusCode, Value) {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/mcp")
                    .header(CONTENT_TYPE, "application/json")
                    .header(AUTHORIZATION, format!("Bearer {token}"))
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = resp.status();
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, val)
    }

    #[tokio::test]
    async fn mcp_get_devuelve_405_y_jsonrpc_basico_responde_ok() {
        let (_dir, app, token) = setup_app().await;

        let get_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/mcp")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(get_res.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(
            get_res.headers().get(ALLOW).and_then(|v| v.to_str().ok()),
            Some("POST")
        );

        let (st, init) = post_mcp(
            &app,
            &token,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(init["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);

        let (st_notif, _) = post_mcp(
            &app,
            &token,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        )
        .await;
        assert_eq!(st_notif, StatusCode::ACCEPTED);

        let (st_ping, ping) = post_mcp(&app, &token, r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#).await;
        assert_eq!(st_ping, StatusCode::OK);
        assert_eq!(ping["result"], json!({}));

        let (st_list, list) = post_mcp(
            &app,
            &token,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#,
        )
        .await;
        assert_eq!(st_list, StatusCode::OK);
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 5);

        let (_, not_found) = post_mcp(
            &app,
            &token,
            r#"{"jsonrpc":"2.0","id":4,"method":"desconocido"}"#,
        )
        .await;
        assert_eq!(not_found["error"]["code"], -32601);

        let (_, parse_err) = post_mcp(&app, &token, "{no-es-json").await;
        assert_eq!(parse_err["error"]["code"], -32700);
    }
}
