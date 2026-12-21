use axum::extract::{FromRequest, Path, Request, State};
use axum::http::{header::CONTENT_TYPE, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::de::DeserializeOwned;
use serde::Deserialize;

use crate::auth::rbac::{RequireAdmin, RequireCaja};
use crate::db::{caja_repo, ventas_repo, DbError};
use crate::domain::caja::{CajaError, TipoMovimientoCaja};
use crate::domain::money::{formatear_centavos_ars, parsear_decimal_a_centavos, Centavos};
use crate::domain::ventas::{NuevaVentaInput, VentaError};

use super::htmx::{htmx_alert_danger, htmx_alert_success, should_respond_htmx};
use super::routes::AppState;

#[derive(Debug, Deserialize)]
pub struct AbrirTurnoRequest {
    #[serde(default)]
    pub fondo_inicial_centavos: Option<i64>,
    #[serde(default)]
    pub fondo_inicial_pesos: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MovimientoCajaRequest {
    pub turno_id: i64,
    pub tipo: TipoMovimientoCaja,
    #[serde(default)]
    pub monto_centavos: Option<i64>,
    #[serde(default)]
    pub monto_pesos: Option<String>,
    pub motivo: String,
}

#[derive(Debug, Deserialize)]
pub struct CerrarTurnoRequest {
    pub turno_id: i64,
    #[serde(default)]
    pub conteo_fisico_centavos: Option<i64>,
    #[serde(default)]
    pub conteo_fisico_pesos: Option<String>,
}

fn resolver_centavos(
    centavos: Option<i64>,
    pesos: Option<&str>,
    campo: &str,
) -> Result<i64, CajaError> {
    if let Some(c) = centavos {
        return Ok(c);
    }
    if let Some(raw) = pesos {
        return parsear_decimal_a_centavos(raw)
            .map(|c| c.0)
            .map_err(CajaError::Money);
    }
    Err(CajaError::MontoInvalido(format!(
        "Debe indicar un monto válido para {campo}"
    )))
}

pub fn caja_router() -> Router<AppState> {
    Router::new()
        .route("/caja/panel", get(caja_panel_handler))
        .route("/caja/arqueo", get(caja_arqueo_handler))
        .route("/caja/turno", get(caja_turno_actual_handler))
        .route("/caja/turnos/abrir", post(abrir_turno_handler))
        .route("/caja/turnos/movimientos", post(registrar_movimiento_handler))
        .route("/caja/turnos/cerrar", post(cerrar_turno_handler))
        .route("/caja/ventas", post(registrar_venta_handler))
        .route(
            "/caja/transferencias/{id}/verificar",
            post(verificar_transferencia_handler),
        )
        .route(
            "/admin/caja/turnos/{id}/arqueo",
            get(obtener_arqueo_admin_handler),
        )
}

fn caja_error_to_response(headers: &HeaderMap, err: CajaError) -> Response {
    let (status, msg) = match err {
        CajaError::TurnoYaAbierto | CajaError::TurnoCerrado => {
            (StatusCode::CONFLICT, err.to_string())
        }
        CajaError::TurnoNoEncontrado => (StatusCode::NOT_FOUND, err.to_string()),
        CajaError::PermisoDenegado => (StatusCode::FORBIDDEN, err.to_string()),
        CajaError::MontoInvalido(_) | CajaError::MotivoVacio | CajaError::Money(_) => {
            (StatusCode::UNPROCESSABLE_ENTITY, err.to_string())
        }
        CajaError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos".to_string(),
        ),
        CajaError::Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error interno".to_string()),
    };

    if should_respond_htmx(headers) {
        return htmx_alert_danger(status, &msg);
    }

    (status, msg).into_response()
}

fn venta_error_to_response(err: VentaError) -> Response {
    match err {
        VentaError::IdempotencyConflict | VentaError::SinTurnoAbierto => {
            (StatusCode::CONFLICT, err.to_string()).into_response()
        }
        VentaError::AutorizacionSupervisorRequerida { .. } | VentaError::PinSupervisorInvalido => {
            (StatusCode::FORBIDDEN, err.to_string()).into_response()
        }
        VentaError::TransferenciaNoConciliable => {
            (StatusCode::CONFLICT, err.to_string()).into_response()
        }
        VentaError::IdempotencyKeyVacio
        | VentaError::VentaVacia
        | VentaError::ProductoInvalido(_)
        | VentaError::ProductoSinPrecio(_)
        | VentaError::TotalVentaInvalido
        | VentaError::CantidadInvalida { .. }
        | VentaError::ClienteRequeridoParaCuentaCorriente
        | VentaError::ClienteInvalido(_)
        | VentaError::LimiteCreditoExcedido { .. }
        | VentaError::PagoInvalido(_)
        | VentaError::MedioPagoInvalido(_)
        | VentaError::CuotasNoOfrecidas { .. }
        | VentaError::CuentaTransferenciaInvalida(_)
        | VentaError::TotalPagosNoCoincide { .. }
        | VentaError::Money(_) => {
            (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()).into_response()
        }
        VentaError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        )
            .into_response(),
        VentaError::Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response(),
    }
}

async fn caja_panel_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
) -> Response {
    let turno = match caja_repo::obtener_turno_abierto_usuario(&state.db, user.user_id).await {
        Ok(t) => t,
        Err(err) => return caja_error_to_response(&headers, err),
    };

    match state.templates.render_caja_panel(
        &user.username,
        user.rol.as_str(),
        turno.as_ref(),
        state.config.hid_max_interval_ms,
    ) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn caja_arqueo_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
) -> Response {
    let arqueo = match caja_repo::obtener_arqueo_ciego_operador(&state.db, user.user_id).await {
        Ok(a) => a,
        Err(err) => return caja_error_to_response(&headers, err),
    };

    match state
        .templates
        .render_caja_arqueo_ciego(&user.username, user.rol.as_str(), &arqueo)
    {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn caja_turno_actual_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
) -> Response {
    match caja_repo::obtener_turno_abierto_usuario(&state.db, user.user_id).await {
        Ok(turno) => (StatusCode::OK, Json(serde_json::json!({ "turno": turno }))).into_response(),
        Err(err) => caja_error_to_response(&headers, err),
    }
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

async fn abrir_turno_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
    JsonOrForm(req): JsonOrForm<AbrirTurnoRequest>,
) -> Response {
    let fondo_inicial_centavos = match resolver_centavos(
        req.fondo_inicial_centavos,
        req.fondo_inicial_pesos.as_deref(),
        "fondo_inicial",
    ) {
        Ok(c) => c,
        Err(err) => return caja_error_to_response(&headers, err),
    };
    match caja_repo::abrir_turno(&state.db, user.user_id, fondo_inicial_centavos).await {
        Ok(turno) => {
            if should_respond_htmx(&headers) {
                return htmx_alert_success(
                    StatusCode::CREATED,
                    &format!("Turno de Caja #{} abierto.", turno.id),
                    true,
                    true,
                );
            }
            (StatusCode::CREATED, Json(turno)).into_response()
        }
        Err(err) => caja_error_to_response(&headers, err),
    }
}

async fn registrar_movimiento_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
    JsonOrForm(req): JsonOrForm<MovimientoCajaRequest>,
) -> Response {
    let monto_centavos = match resolver_centavos(
        req.monto_centavos,
        req.monto_pesos.as_deref(),
        "monto",
    ) {
        Ok(c) => c,
        Err(err) => return caja_error_to_response(&headers, err),
    };
    match caja_repo::registrar_movimiento(
        &state.db,
        req.turno_id,
        user.user_id,
        user.rol,
        req.tipo,
        monto_centavos,
        req.motivo,
    )
    .await
    {
        Ok(mov) => {
            if should_respond_htmx(&headers) {
                return htmx_alert_success(
                    StatusCode::CREATED,
                    &format!("Movimiento #{} registrado.", mov.id),
                    false,
                    true,
                );
            }
            (StatusCode::CREATED, Json(mov)).into_response()
        }
        Err(err) => caja_error_to_response(&headers, err),
    }
}

async fn cerrar_turno_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    headers: HeaderMap,
    JsonOrForm(req): JsonOrForm<CerrarTurnoRequest>,
) -> Response {
    let conteo_fisico_centavos = match resolver_centavos(
        req.conteo_fisico_centavos,
        req.conteo_fisico_pesos.as_deref(),
        "conteo_fisico",
    ) {
        Ok(c) => c,
        Err(err) => return caja_error_to_response(&headers, err),
    };
    match caja_repo::cerrar_turno_ciego(
        &state.db,
        req.turno_id,
        user.user_id,
        user.rol,
        conteo_fisico_centavos,
    )
    .await
    {
        Ok(cierre) => {
            if should_respond_htmx(&headers) {
                let ne = cierre.no_efectivo;
                let total_ars = formatear_centavos_ars(Centavos(ne.total_no_efectivo_centavos));
                let tarjeta_ars = formatear_centavos_ars(Centavos(ne.ventas_tarjeta_centavos));
                let tr_ver_ars = formatear_centavos_ars(Centavos(ne.transferencias_verificadas_centavos));
                let tr_pen_ars = formatear_centavos_ars(Centavos(ne.transferencias_pendientes_centavos));
                let cc_ars = formatear_centavos_ars(Centavos(ne.ventas_cuenta_corriente_centavos));
                let msg = format!(
                    "Turno de Caja #{} cerrado con Arqueo Ciego. Medios no efectivos (autosuma): {total_ars} (Tarjetas: {tarjeta_ars}, Transferencias verificadas: {tr_ver_ars}, Transferencias pendientes: {tr_pen_ars}, Cuenta corriente: {cc_ars}). Solo se contabilizó el efectivo físico.",
                    cierre.turno_id
                );
                return htmx_alert_success(
                    StatusCode::OK,
                    &msg,
                    true,
                    true,
                );
            }
            (StatusCode::OK, Json(cierre)).into_response()
        }
        Err(err) => caja_error_to_response(&headers, err),
    }
}

async fn registrar_venta_handler(
    State(state): State<AppState>,
    RequireCaja(user): RequireCaja,
    Json(req): Json<NuevaVentaInput>,
) -> Response {
    match ventas_repo::registrar_venta(&state.db, user.user_id, user.rol, req).await {
        Ok(venta) => {
            let status = if venta.reused {
                StatusCode::OK
            } else {
                StatusCode::CREATED
            };
            (status, Json(venta)).into_response()
        }
        Err(err) => venta_error_to_response(err),
    }
}

async fn verificar_transferencia_handler(
    State(state): State<AppState>,
    RequireCaja(_user): RequireCaja,
    Path(pago_id): Path<i64>,
) -> Response {
    match ventas_repo::verificar_transferencia(&state.db, pago_id).await {
        Ok(conciliada) => (StatusCode::OK, Json(conciliada)).into_response(),
        Err(err) => venta_error_to_response(err),
    }
}

async fn obtener_arqueo_admin_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Path(turno_id): Path<i64>,
) -> Response {
    let wants_html = headers
        .get(axum::http::header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|a| a.contains("text/html"));

    match caja_repo::obtener_arqueo_admin(&state.db, turno_id).await {
        Ok(arqueo) => {
            if wants_html {
                match state
                    .templates
                    .render_arqueo_admin(&user.username, user.rol.as_str(), &arqueo)
                {
                    Ok(html) => return Html(html).into_response(),
                    Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            }
            (StatusCode::OK, Json(arqueo)).into_response()
        }
        Err(err) => caja_error_to_response(&headers, err),
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{header::COOKIE, Method, Request, StatusCode};
    use http_body_util::BodyExt;
    use tempfile::TempDir;
    use tower::ServiceExt;

    use crate::auth::password::hash_secret;
    use crate::auth::session::{authenticate_user, SESSION_COOKIE_NAME};
    use crate::config::Config;
    use crate::db::Database;
    use crate::web::routes::{build_router, AppState};
    use crate::web::templates::TemplateEngine;

    async fn setup_app_with_db() -> (TempDir, Database, axum::Router, String, String) {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("web_caja.db"), 5000).unwrap();

        let pass = hash_secret("pass123").unwrap();
        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('cajero', ?1, 'CAJA', 1, 1000)",
                    [&pass],
                )?;
                conn.execute(
                    "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                     VALUES ('admin', ?1, 'ADMIN', 1, 1000)",
                    [&pass],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let (_, caja_tok) = authenticate_user(&db, "cajero", "pass123", 24).await.unwrap();
        let (_, admin_tok) = authenticate_user(&db, "admin", "pass123", 24).await.unwrap();

        let state = AppState::new(
            db.clone(),
            Config::from_env().unwrap(),
            TemplateEngine::new().unwrap(),
        );
        (dir, db, build_router(state), caja_tok, admin_tok)
    }

    async fn setup_app() -> (TempDir, axum::Router, String, String) {
        let (dir, _db, app, caja_tok, admin_tok) = setup_app_with_db().await;
        (dir, app, caja_tok, admin_tok)
    }

    #[tokio::test]
    async fn endpoints_caja_turnos_y_arqueo_rbac() {
        let (_dir, app, caja_tok, admin_tok) = setup_app().await;

        // Abrir turno como CAJA
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/abrir")
                    .header("content-type", "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(r#"{"fondo_inicial_centavos":5000}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        let turno_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let turno_id = turno_json["id"].as_i64().unwrap();

        // Cerrar turno ciego como CAJA -> oculta saldo_teorico_centavos y diferencia_centavos
        let resp_close = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/cerrar")
                    .header("content-type", "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(format!(
                        r#"{{"turno_id":{turno_id},"conteo_fisico_centavos":4800}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_close.status(), StatusCode::OK);
        let close_bytes = resp_close.into_body().collect().await.unwrap().to_bytes();
        let close_json: serde_json::Value = serde_json::from_slice(&close_bytes).unwrap();
        assert!(close_json.get("saldo_teorico_centavos").is_none());
        assert!(close_json.get("diferencia_centavos").is_none());

        // CAJA no puede ver arqueo admin -> 403
        let resp_forbidden = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/admin/caja/turnos/{turno_id}/arqueo"))
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_forbidden.status(), StatusCode::FORBIDDEN);

        // ADMIN sí puede ver arqueo completo -> 200
        let resp_admin = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/admin/caja/turnos/{turno_id}/arqueo"))
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={admin_tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_admin.status(), StatusCode::OK);
        let admin_bytes = resp_admin.into_body().collect().await.unwrap().to_bytes();
        let admin_json: serde_json::Value = serde_json::from_slice(&admin_bytes).unwrap();
        assert_eq!(admin_json["saldo_teorico_centavos"], 5000);
        assert_eq!(admin_json["diferencia_centavos"], -200);
    }

    #[tokio::test]
    async fn endpoints_caja_aceptan_form_urlencoded_htmx() {
        let (_dir, app, caja_tok, _admin_tok) = setup_app().await;

        let resp_open = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/abrir")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from("fondo_inicial_centavos=5000"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_open.status(), StatusCode::CREATED);
        let body = resp_open.into_body().collect().await.unwrap().to_bytes();
        let turno_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let turno_id = turno_json["id"].as_i64().unwrap();

        let resp_mov = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/movimientos")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(format!(
                        "turno_id={turno_id}&tipo=INGRESO&monto_centavos=1000&motivo=Cambio"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_mov.status(), StatusCode::CREATED);

        let resp_close = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/cerrar")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(format!(
                        "turno_id={turno_id}&conteo_fisico_centavos=6000"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_close.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn caja_htmx_negociacion_html_y_errores() {
        let (_dir, app, caja_tok, _admin_tok) = setup_app().await;

        // Error 422 con HX-Request: true devuelve alert-danger y sin HX-Trigger
        let resp_err = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/abrir")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("HX-Request", "true")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from("fondo_inicial_pesos=abc"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_err.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert!(resp_err.headers().get("HX-Trigger").is_none());
        let err_html = String::from_utf8(
            resp_err.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(err_html.contains("alert-danger"));

        // Apertura con HX-Request: true devuelve HTML + HX-Refresh + HX-Trigger
        let resp_open = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/abrir")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("HX-Request", "true")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from("fondo_inicial_pesos=1500,50"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_open.status(), StatusCode::CREATED);
        assert_eq!(resp_open.headers().get("HX-Refresh").unwrap(), "true");
        assert_eq!(
            resp_open.headers().get("HX-Trigger").unwrap(),
            "erp:close-dialog"
        );
        let open_html = String::from_utf8(
            resp_open.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(open_html.contains("alert-success"));
        assert!(!open_html.contains("fondo_inicial_centavos"));

        // Consultar turno actual para obtener turno_id y verificar 150050 centavos
        let resp_turno = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/caja/turno")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let turno_bytes = resp_turno.into_body().collect().await.unwrap().to_bytes();
        let turno_json: serde_json::Value = serde_json::from_slice(&turno_bytes).unwrap();
        let turno_id = turno_json["turno"]["id"].as_i64().unwrap();
        assert_eq!(
            turno_json["turno"]["fondo_inicial_centavos"].as_i64().unwrap(),
            150_050
        );

        // Movimiento con HX-Request: true devuelve fragmento HTML + HX-Trigger sin HX-Refresh
        let resp_mov = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/movimientos")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("HX-Request", "true")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(format!(
                        "turno_id={turno_id}&tipo=INGRESO&monto_pesos=500,00&motivo=Cambio"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_mov.status(), StatusCode::CREATED);
        assert!(resp_mov.headers().get("HX-Refresh").is_none());
        assert_eq!(
            resp_mov.headers().get("HX-Trigger").unwrap(),
            "erp:close-dialog"
        );

        // Cierre con HX-Request: true devuelve HTML + HX-Refresh + HX-Trigger
        let resp_close = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/cerrar")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("HX-Request", "true")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(format!(
                        "turno_id={turno_id}&conteo_fisico_pesos=2000,50"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_close.status(), StatusCode::OK);
        assert_eq!(resp_close.headers().get("HX-Refresh").unwrap(), "true");
        assert_eq!(
            resp_close.headers().get("HX-Trigger").unwrap(),
            "erp:close-dialog"
        );
    }

    #[tokio::test]
    async fn endpoint_ventas_rechaza_422_producto_precio_cero_y_total_cero() {
        let (_dir, db, app, caja_tok, _admin_tok) = setup_app_with_db().await;

        let resp_turno = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/abrir")
                    .header("content-type", "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(r#"{"fondo_inicial_centavos":10000}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_turno.status(), StatusCode::CREATED);

        let prod0_id: i64 = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                     VALUES ('Sin Precio HTTP', 'sin precio http', 'UN', 0, 5000, 0, 0, 0, 0, 1, 1000)",
                    [],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .unwrap();

        let resp_422 = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/ventas")
                    .header("content-type", "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(format!(
                        r#"{{"idempotency_key":"http-cero-1","descuento_total_bp":0,"items":[{{"producto_id":{prod0_id},"cantidad_mili":1000,"descuento_bp":0}}],"pagos":[{{"medio":"EFECTIVO","monto_centavos":100}}]}}"#
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_422.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn cierre_htmx_y_arqueo_html_muestran_autosuma_sin_filtrar_unidades_internas() {
        let (_dir, db, app, caja_tok, admin_tok) = setup_app_with_db().await;

        let resp_turno = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/abrir")
                    .header("content-type", "application/json")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(r#"{"fondo_inicial_centavos":10000}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_turno.status(), StatusCode::CREATED);
        let turno_json: serde_json::Value = serde_json::from_slice(
            &resp_turno.into_body().collect().await.unwrap().to_bytes(),
        )
        .unwrap();
        let turno_id = turno_json["id"].as_i64().unwrap();

        db.writer()
            .execute(move |conn| {
                let uid: i64 = conn.query_row(
                    "SELECT id FROM usuarios WHERE username = 'cajero'",
                    [],
                    |r| r.get(0),
                )?;
                conn.execute(
                    "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                     VALUES ('v-htmx-ne', ?1, ?2, 35000, 1000)",
                    rusqlite::params![turno_id, uid],
                )?;
                let v_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'TARJETA', 20000)",
                    [v_id],
                )?;
                conn.execute(
                    "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, estado_transferencia) VALUES (?1, 'TRANSFERENCIA', 15000, 'PENDIENTE')",
                    [v_id],
                )?;
                Ok(())
            })
            .await
            .unwrap();

        let resp_close = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/caja/turnos/cerrar")
                    .header("content-type", "application/x-www-form-urlencoded")
                    .header("HX-Request", "true")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={caja_tok}"))
                    .body(Body::from(format!(
                        "turno_id={turno_id}&conteo_fisico_pesos=100,00"
                    )))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_close.status(), StatusCode::OK);
        let close_html = String::from_utf8(
            resp_close.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(close_html.contains("$ 350,00"));
        assert!(!close_html.contains("saldo_teorico"));
        assert!(!close_html.contains("diferencia_centavos"));
        assert!(!close_html.to_lowercase().contains("centavos"));
        assert!(!close_html.to_lowercase().contains("mili-unidad"));
        assert!(!close_html.to_lowercase().contains("basis points"));

        let resp_arqueo = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(format!("/admin/caja/turnos/{turno_id}/arqueo"))
                    .header("Accept", "text/html")
                    .header(COOKIE, format!("{SESSION_COOKIE_NAME}={admin_tok}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_arqueo.status(), StatusCode::OK);
        let arqueo_html = String::from_utf8(
            resp_arqueo.into_body().collect().await.unwrap().to_bytes().to_vec(),
        )
        .unwrap();
        assert!(arqueo_html.contains("Medios no efectivos (autosuma)"));
        assert!(arqueo_html.contains("transferencias pendientes"));
        assert!(arqueo_html.contains("Cobros CC en efectivo"));
        assert!(arqueo_html.contains("Devoluciones en efectivo"));
        assert!(arqueo_html.contains("$ 350,00"));
        assert!(arqueo_html.contains("$ 450,00"));
        assert!(!arqueo_html.to_lowercase().contains("centavos"));
        assert!(!arqueo_html.to_lowercase().contains("ctvs"));
        assert!(!arqueo_html.to_lowercase().contains("mili-unidad"));
        assert!(!arqueo_html.to_lowercase().contains("basis points"));
    }
}
