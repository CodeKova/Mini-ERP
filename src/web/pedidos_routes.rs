use std::convert::Infallible;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;

use crate::auth::rbac::{RequireCaja, RequirePos};
use crate::db::{pedidos_repo, DbError};
use crate::domain::pedidos::{
    CobrarPedidoInput, EstadoPedido, EventoPedidoSse, NuevoPedidoInput, PedidoError,
    TipoEventoPedido,
};
use crate::domain::ventas::VentaError;

use super::routes::AppState;

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Deserialize)]
pub struct TerminalLockRequest {
    pub terminal_lock_id: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct CancelarPedidoRequest {
    #[serde(default)]
    pub terminal_lock_id: Option<String>,
}

type PedidoEventsTx = tokio::sync::broadcast::Sender<EventoPedidoSse>;

pub fn pedidos_router() -> Router<AppState> {
    let (pedido_events, _) = tokio::sync::broadcast::channel::<EventoPedidoSse>(128);
    Router::new()
        // Mostrador POS (ADMIN, CAJA)
        .route("/pos/pedidos", get(listar_pedidos_pos_handler).post(crear_pedido_handler))
        .route("/pos/pedidos/{id}/cancelar", post(cancelar_pedido_pos_handler))
        // Caja (ADMIN, CAJA)
        .route("/caja/pedidos", get(listar_pedidos_caja_handler))
        .route("/caja/pedidos/stream", get(stream_pedidos_handler))
        .route("/caja/pedidos/{id}", get(obtener_pedido_handler))
        .route("/caja/pedidos/{id}/tomar", post(tomar_pedido_handler))
        .route("/caja/pedidos/{id}/heartbeat", post(heartbeat_pedido_handler))
        .route("/caja/pedidos/{id}/liberar", post(liberar_pedido_handler))
        .route(
            "/caja/pedidos/{id}/liberar-y-retomar",
            post(liberar_y_retomar_handler),
        )
        .route("/caja/pedidos/{id}/cobrar", post(cobrar_pedido_handler))
        .route("/caja/pedidos/{id}/cancelar", post(cancelar_pedido_caja_handler))
        .layer(Extension(pedido_events))
}

fn pedido_error_to_response(err: PedidoError) -> Response {
    match err {
        PedidoError::PedidoNoEncontrado(_) => {
            (StatusCode::NOT_FOUND, err.to_string()).into_response()
        }
        PedidoError::ConflictoEstado { .. }
        | PedidoError::TerminalNoAutorizada(_)
        | PedidoError::BloqueoVigente { .. }
        | PedidoError::IdempotencyConflict => {
            (StatusCode::CONFLICT, err.to_string()).into_response()
        }
        PedidoError::SinPermiso(_) => (StatusCode::FORBIDDEN, err.to_string()).into_response(),
        PedidoError::PedidoVacio
        | PedidoError::ProductoInvalido(_)
        | PedidoError::CantidadInvalida { .. }
        | PedidoError::TopeDescuentoExcedido { .. }
        | PedidoError::TerminalLockRequerido
        | PedidoError::IdempotencyKeyVacio
        | PedidoError::Money(_) => {
            (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()).into_response()
        }
        PedidoError::Venta(v) => match v {
            VentaError::IdempotencyConflict
            | VentaError::SinTurnoAbierto
            | VentaError::TransferenciaNoConciliable => {
                (StatusCode::CONFLICT, v.to_string()).into_response()
            }
            VentaError::AutorizacionSupervisorRequerida { .. }
            | VentaError::PinSupervisorInvalido => {
                (StatusCode::FORBIDDEN, v.to_string()).into_response()
            }
            VentaError::Db(DbError::WriterBusyTimeout) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Escritor ocupado, reintente en unos segundos",
            )
                .into_response(),
            VentaError::Db(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response()
            }
            _ => (StatusCode::UNPROCESSABLE_ENTITY, v.to_string()).into_response(),
        },
        PedidoError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        )
            .into_response(),
        PedidoError::Db(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response()
        }
    }
}

fn emit_event(
    events: &PedidoEventsTx,
    pedido_id: i64,
    tipo: TipoEventoPedido,
    estado: EstadoPedido,
    terminal_lock_id: Option<String>,
) {
    let _ = events.send(EventoPedidoSse {
        pedido_id,
        tipo,
        estado,
        terminal_lock_id,
        timestamp: now_ts(),
    });
}

async fn listar_pedidos_pos_handler(
    RequirePos(_user): RequirePos,
    State(state): State<AppState>,
) -> Response {
    match pedidos_repo::listar_pedidos_cola(&state.db).await {
        Ok(pedidos) => (StatusCode::OK, Json(pedidos)).into_response(),
        Err(e) => pedido_error_to_response(e),
    }
}

async fn crear_pedido_handler(
    RequirePos(user): RequirePos,
    State(state): State<AppState>,
    Extension(events): Extension<PedidoEventsTx>,
    Json(input): Json<NuevoPedidoInput>,
) -> Response {
    match pedidos_repo::crear_pedido(&state.db, user.user_id, user.rol, input).await {
        Ok(detalle) => {
            emit_event(
                &events,
                detalle.pedido.id,
                TipoEventoPedido::Creado,
                detalle.pedido.estado,
                None,
            );
            (StatusCode::CREATED, Json(detalle)).into_response()
        }
        Err(e) => pedido_error_to_response(e),
    }
}

async fn cancelar_pedido_pos_handler(
    RequirePos(user): RequirePos,
    State(state): State<AppState>,
    Extension(events): Extension<PedidoEventsTx>,
    Path(id): Path<i64>,
    body: Option<Json<CancelarPedidoRequest>>,
) -> Response {
    let lock = body.and_then(|b| b.0.terminal_lock_id);
    match pedidos_repo::cancelar_pedido(&state.db, id, user.user_id, user.rol, lock).await {
        Ok(resumen) => {
            emit_event(
                &events,
                resumen.id,
                TipoEventoPedido::Cancelado,
                resumen.estado,
                None,
            );
            (StatusCode::OK, Json(resumen)).into_response()
        }
        Err(e) => pedido_error_to_response(e),
    }
}

async fn listar_pedidos_caja_handler(
    RequireCaja(_user): RequireCaja,
    State(state): State<AppState>,
) -> Response {
    match pedidos_repo::listar_pedidos_cola(&state.db).await {
        Ok(pedidos) => (StatusCode::OK, Json(pedidos)).into_response(),
        Err(e) => pedido_error_to_response(e),
    }
}

async fn obtener_pedido_handler(
    RequireCaja(_user): RequireCaja,
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Response {
    match pedidos_repo::obtener_pedido(&state.db, id).await {
        Ok(detalle) => (StatusCode::OK, Json(detalle)).into_response(),
        Err(e) => pedido_error_to_response(e),
    }
}

async fn tomar_pedido_handler(
    RequireCaja(_user): RequireCaja,
    State(state): State<AppState>,
    Extension(events): Extension<PedidoEventsTx>,
    Path(id): Path<i64>,
    Json(req): Json<TerminalLockRequest>,
) -> Response {
    match pedidos_repo::tomar_pedido(&state.db, id, req.terminal_lock_id).await {
        Ok(resumen) => {
            emit_event(
                &events,
                resumen.id,
                TipoEventoPedido::Tomado,
                resumen.estado,
                resumen.terminal_lock_id.clone(),
            );
            (StatusCode::OK, Json(resumen)).into_response()
        }
        Err(e) => pedido_error_to_response(e),
    }
}

async fn heartbeat_pedido_handler(
    RequireCaja(_user): RequireCaja,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(req): Json<TerminalLockRequest>,
) -> Response {
    match pedidos_repo::heartbeat_pedido(&state.db, id, req.terminal_lock_id).await {
        Ok(resumen) => (StatusCode::OK, Json(resumen)).into_response(),
        Err(e) => pedido_error_to_response(e),
    }
}

async fn liberar_pedido_handler(
    RequireCaja(_user): RequireCaja,
    State(state): State<AppState>,
    Extension(events): Extension<PedidoEventsTx>,
    Path(id): Path<i64>,
    Json(req): Json<TerminalLockRequest>,
) -> Response {
    match pedidos_repo::liberar_pedido_voluntario(&state.db, id, req.terminal_lock_id).await {
        Ok(resumen) => {
            emit_event(
                &events,
                resumen.id,
                TipoEventoPedido::Liberado,
                resumen.estado,
                None,
            );
            (StatusCode::OK, Json(resumen)).into_response()
        }
        Err(e) => pedido_error_to_response(e),
    }
}

async fn liberar_y_retomar_handler(
    RequireCaja(_user): RequireCaja,
    State(state): State<AppState>,
    Extension(events): Extension<PedidoEventsTx>,
    Path(id): Path<i64>,
    Json(req): Json<TerminalLockRequest>,
) -> Response {
    match pedidos_repo::liberar_y_retomar(&state.db, id, req.terminal_lock_id).await {
        Ok(resumen) => {
            emit_event(
                &events,
                resumen.id,
                TipoEventoPedido::Retomado,
                resumen.estado,
                resumen.terminal_lock_id.clone(),
            );
            (StatusCode::OK, Json(resumen)).into_response()
        }
        Err(e) => pedido_error_to_response(e),
    }
}

async fn cobrar_pedido_handler(
    RequireCaja(user): RequireCaja,
    State(state): State<AppState>,
    Extension(events): Extension<PedidoEventsTx>,
    Path(id): Path<i64>,
    Json(input): Json<CobrarPedidoInput>,
) -> Response {
    match pedidos_repo::cobrar_pedido(&state.db, id, user.user_id, user.rol, input).await {
        Ok(confirmada) => {
            if !confirmada.reused {
                emit_event(
                    &events,
                    id,
                    TipoEventoPedido::Cobrado,
                    EstadoPedido::Cobrado,
                    None,
                );
            }
            (StatusCode::OK, Json(confirmada)).into_response()
        }
        Err(e) => pedido_error_to_response(e),
    }
}

async fn cancelar_pedido_caja_handler(
    RequireCaja(user): RequireCaja,
    State(state): State<AppState>,
    Extension(events): Extension<PedidoEventsTx>,
    Path(id): Path<i64>,
    body: Option<Json<CancelarPedidoRequest>>,
) -> Response {
    let lock = body.and_then(|b| b.0.terminal_lock_id);
    match pedidos_repo::cancelar_pedido(&state.db, id, user.user_id, user.rol, lock).await {
        Ok(resumen) => {
            emit_event(
                &events,
                resumen.id,
                TipoEventoPedido::Cancelado,
                resumen.estado,
                None,
            );
            (StatusCode::OK, Json(resumen)).into_response()
        }
        Err(e) => pedido_error_to_response(e),
    }
}

async fn stream_pedidos_handler(
    RequireCaja(_user): RequireCaja,
    Extension(events): Extension<PedidoEventsTx>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let rx = events.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(ev) => {
            let data = serde_json::to_string(&ev).unwrap_or_default();
            Some(Ok(Event::default().event("pedido").data(data)))
        }
        Err(_) => None,
    });

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::header::{CONTENT_TYPE, COOKIE};
    use axum::http::{Method, Request, StatusCode};
    use http_body_util::BodyExt;
    use tempfile::TempDir;
    use tower::ServiceExt;

    use crate::auth::password::hash_secret;
    use crate::auth::session::{authenticate_user, SESSION_COOKIE_NAME};
    use crate::config::Config;
    use crate::db::{caja_repo, Database, DbError};
    use crate::web::routes::{build_router, AppState};
    use crate::web::templates::TemplateEngine;

    async fn setup_web() -> (TempDir, axum::Router, String, String, i64) {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("web_pedidos.db"), 5000).unwrap();
        let hash = hash_secret("pass123").unwrap();

        let prod_id = db
            .writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('vend', ?1, 'CAJA', 1, 100)",
                    [&hash],
                )?;
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('caja', ?1, 'CAJA', 1, 100)",
                    [&hash],
                )?;
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, precio_venta_centavos, activo, creado_ts)
                     VALUES ('Tornillo', 'tornillo', 'UN', 0, 10000, 1000, 500, 1, 100)",
                    [],
                )?;
                Ok::<_, DbError>(conn.last_insert_rowid())
            })
            .await
            .unwrap();

        let (caja_user, caja_tok) = authenticate_user(&db, "caja", "pass123", 24).await.unwrap();
        let (_, vend_tok) = authenticate_user(&db, "vend", "pass123", 24).await.unwrap();
        caja_repo::abrir_turno(&db, caja_user.user_id, 10_000)
            .await
            .unwrap();

        let state = AppState::new(
            db,
            Config::from_env().unwrap(),
            TemplateEngine::new().unwrap(),
        );
        (
            dir,
            build_router(state),
            format!("{SESSION_COOKIE_NAME}={vend_tok}"),
            format!("{SESSION_COOKIE_NAME}={caja_tok}"),
            prod_id,
        )
    }

    #[tokio::test]
    async fn endpoints_pedidos_pos_y_caja_rbac_y_conflictos() {
        let (_dir, app, vend_cookie, caja_cookie, prod_id) = setup_web().await;

        // Vendedor crea pedido
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/pos/pedidos")
                    .header(CONTENT_TYPE, "application/json")
                    .header(COOKIE, &vend_cookie)
                    .body(Body::from(
                        serde_json::json!({
                            "items": [{ "producto_id": prod_id, "cantidad_mili": 2000 }]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let created: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let pedido_id = created["pedido"]["id"].as_i64().unwrap();

        // CAJA puede acceder a /caja/pedidos -> 200, pero no a /admin/panel -> 403
        let ok_caja = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/caja/pedidos")
                    .header(COOKIE, &vend_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_caja.status(), StatusCode::OK);

        let forbid = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/admin/panel")
                    .header(COOKIE, &vend_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(forbid.status(), StatusCode::FORBIDDEN);

        // Caja toma el pedido
        let tomar = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/caja/pedidos/{pedido_id}/tomar"))
                    .header(CONTENT_TYPE, "application/json")
                    .header(COOKIE, &caja_cookie)
                    .body(Body::from(r#"{"terminal_lock_id":"t-1"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tomar.status(), StatusCode::OK);

        // Segunda terminal recibe 409 Conflict
        let tomar_dup = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/caja/pedidos/{pedido_id}/tomar"))
                    .header(CONTENT_TYPE, "application/json")
                    .header(COOKIE, &caja_cookie)
                    .body(Body::from(r#"{"terminal_lock_id":"t-2"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(tomar_dup.status(), StatusCode::CONFLICT);

        // Cobro en Caja
        let cobrar = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/caja/pedidos/{pedido_id}/cobrar"))
                    .header(CONTENT_TYPE, "application/json")
                    .header(COOKIE, &caja_cookie)
                    .body(Body::from(
                        serde_json::json!({
                            "idempotency_key": "web-cobro-1",
                            "terminal_lock_id": "t-1",
                            "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 1000 }]
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cobrar.status(), StatusCode::OK);

        // SSE responde 200 text/event-stream a Caja
        let sse_resp = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/caja/pedidos/stream")
                    .header(COOKIE, &caja_cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sse_resp.status(), StatusCode::OK);
        let ct = sse_resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert!(ct.contains("text/event-stream"), "content-type: {ct}");
    }
}
