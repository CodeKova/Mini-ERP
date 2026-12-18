use axum::extract::{FromRequest, Path, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::auth::rbac::{RequireAdmin, RequirePos};
use crate::db::medios_pago_repo::{
    actualizar_medio_pago, crear_medio_pago, listar_medios_pago,
};
use crate::domain::medios_pago::{
    ActualizarMedioPagoInput, CrearMedioPagoInput, MedioPagoConfig, MedioPagoError,
    TipoBaseMedioPago,
};
use crate::domain::money::{parsear_decimal_a_centavos, parsear_porcentaje_a_bp};

use super::htmx::{escape_html, should_respond_htmx, wants_json};
use super::routes::AppState;

#[derive(Debug, Clone, Serialize)]
pub struct MedioPagoView {
    pub id: i64,
    pub codigo: String,
    pub nombre: String,
    pub tipo_base: String,
    pub recargo_bp: i64,
    pub costo_fijo_centavos: i64,
    pub cuotas: Option<i64>,
    pub cuotas_input: String,
    pub requiere_cuenta_transferencia: bool,
    pub requiere_cliente: bool,
    pub activo: bool,
    pub orden: i64,
    pub advertencia_legal: bool,
    pub recargo_input: String,
    pub costo_fijo_input: String,
    pub recargo_humano: String,
    pub costo_fijo_humano: String,
}

impl From<&MedioPagoConfig> for MedioPagoView {
    fn from(m: &MedioPagoConfig) -> Self {
        Self {
            id: m.id,
            codigo: m.codigo.clone(),
            nombre: m.nombre.clone(),
            tipo_base: m.tipo_base.as_str().to_string(),
            recargo_bp: m.recargo_bp,
            costo_fijo_centavos: m.costo_fijo_centavos,
            cuotas: m.cuotas,
            cuotas_input: m.cuotas.map(|c| c.to_string()).unwrap_or_default(),
            requiere_cuenta_transferencia: m.requiere_cuenta_transferencia,
            requiere_cliente: m.requiere_cliente,
            activo: m.activo,
            orden: m.orden,
            advertencia_legal: m.requiere_advertencia_legal(),
            recargo_input: m.recargo_input_decimal(),
            costo_fijo_input: m.costo_fijo_input_decimal(),
            recargo_humano: m.recargo_humano_ar(),
            costo_fijo_humano: m.costo_fijo_humano_ar(),
        }
    }
}

#[derive(Debug, Deserialize)]
struct CrearMedioPagoForm {
    codigo: String,
    nombre: String,
    tipo_base: String,
    #[serde(default)]
    recargo_porcentaje: Option<String>,
    #[serde(default)]
    recargo_bp: Option<i64>,
    #[serde(default)]
    costo_fijo_pesos: Option<String>,
    #[serde(default)]
    costo_fijo_centavos: Option<i64>,
    #[serde(default)]
    cuotas: Option<String>,
    #[serde(default)]
    requiere_cuenta_transferencia: Option<String>,
    #[serde(default)]
    requiere_cliente: Option<String>,
    #[serde(default)]
    activo: Option<String>,
    #[serde(default)]
    orden: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct ActualizarMedioPagoForm {
    nombre: String,
    #[serde(default)]
    recargo_porcentaje: Option<String>,
    #[serde(default)]
    recargo_bp: Option<i64>,
    #[serde(default)]
    costo_fijo_pesos: Option<String>,
    #[serde(default)]
    costo_fijo_centavos: Option<i64>,
    #[serde(default)]
    cuotas: Option<String>,
    #[serde(default)]
    requiere_cuenta_transferencia: Option<String>,
    #[serde(default)]
    requiere_cliente: Option<String>,
    #[serde(default)]
    activo: Option<String>,
    #[serde(default)]
    orden: Option<i64>,
}

fn parse_checkbox(val: Option<&str>) -> bool {
    matches!(
        val.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("1" | "true" | "on" | "si" | "sí")
    )
}

fn parse_cuotas_opt(raw: Option<&str>) -> Result<Option<i64>, MedioPagoError> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => s
            .parse::<i64>()
            .map(Some)
            .map_err(|_| MedioPagoError::Validacion(format!("cuotas inválidas: '{s}'"))),
    }
}

fn parse_recargo_bp_opt(
    bp: Option<i64>,
    pct_str: Option<&str>,
) -> Result<i64, MedioPagoError> {
    if let Some(v) = bp {
        return Ok(v);
    }
    let raw = pct_str.unwrap_or("0");
    parsear_porcentaje_a_bp(raw)
        .map(|b| b.0)
        .map_err(|e| MedioPagoError::Validacion(e.to_string()))
}

fn parse_costo_fijo_opt(
    centavos: Option<i64>,
    pesos_str: Option<&str>,
) -> Result<i64, MedioPagoError> {
    if let Some(v) = centavos {
        return Ok(v);
    }
    let raw = pesos_str.unwrap_or("0");
    parsear_decimal_a_centavos(raw)
        .map(|c| c.0)
        .map_err(|e| MedioPagoError::Validacion(e.to_string()))
}

fn is_json_content_type(headers: &HeaderMap) -> bool {
    headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.contains("application/json"))
}

fn error_response(headers: &HeaderMap, err: MedioPagoError) -> Response {
    let status = match &err {
        MedioPagoError::NoEncontrado(_) => StatusCode::NOT_FOUND,
        MedioPagoError::CodigoDuplicado(_) => StatusCode::CONFLICT,
        MedioPagoError::Validacion(_) | MedioPagoError::UltimoEfectivoActivo => {
            StatusCode::UNPROCESSABLE_ENTITY
        }
        MedioPagoError::Db(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    let msg = err.to_string();
    if should_respond_htmx(headers) {
        let html = format!(
            "<div id=\"medios-pago-feedback\" hx-swap-oob=\"innerHTML\"><div class=\"alert alert-danger\" role=\"alert\">{}</div></div>",
            escape_html(&msg)
        );
        return (status, Html(html)).into_response();
    }
    (status, Json(json!({ "error": msg }))).into_response()
}

pub fn medios_pago_router() -> Router<AppState> {
    Router::new()
        .route(
            "/admin/medios-pago",
            get(listar_medios_pago_admin_handler).post(crear_medio_pago_handler),
        )
        .route(
            "/admin/medios-pago/{id}",
            post(actualizar_medio_pago_handler),
        )
        .route("/caja/medios-pago", get(listar_medios_pago_caja_handler))
}

async fn listar_medios_pago_admin_handler(
    RequireAdmin(user): RequireAdmin,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    let medios = match listar_medios_pago(&state.db, false).await {
        Ok(list) => list,
        Err(e) => return error_response(&headers, e),
    };

    if wants_json(&headers) {
        return (StatusCode::OK, Json(medios)).into_response();
    }

    let views: Vec<MedioPagoView> = medios.iter().map(MedioPagoView::from).collect();
    match state
        .templates
        .render_admin_medios_pago(&user.username, user.rol.as_str(), &views)
    {
        Ok(html) => Html(html).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Error de plantilla: {e}"),
        )
            .into_response(),
    }
}

async fn listar_medios_pago_caja_handler(
    RequirePos(_user): RequirePos,
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    match listar_medios_pago(&state.db, true).await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(e) => error_response(&headers, e),
    }
}

async fn crear_medio_pago_handler(
    RequireAdmin(_user): RequireAdmin,
    State(state): State<AppState>,
    req: Request,
) -> Response {
    let headers = req.headers().clone();
    let input = if is_json_content_type(&headers) {
        match Json::<CrearMedioPagoInput>::from_request(req, &state).await {
            Ok(Json(v)) => v,
            Err(e) => return error_response(&headers, MedioPagoError::Validacion(e.to_string())),
        }
    } else {
        let Form(form) = match Form::<CrearMedioPagoForm>::from_request(req, &state).await {
            Ok(v) => v,
            Err(e) => return error_response(&headers, MedioPagoError::Validacion(e.to_string())),
        };
        let tipo_base = match TipoBaseMedioPago::parse(&form.tipo_base) {
            Ok(t) => t,
            Err(e) => return error_response(&headers, e),
        };
        let recargo_bp = match parse_recargo_bp_opt(
            form.recargo_bp,
            form.recargo_porcentaje.as_deref(),
        ) {
            Ok(v) => v,
            Err(e) => return error_response(&headers, e),
        };
        let costo_fijo_centavos = match parse_costo_fijo_opt(
            form.costo_fijo_centavos,
            form.costo_fijo_pesos.as_deref(),
        ) {
            Ok(v) => v,
            Err(e) => return error_response(&headers, e),
        };
        let cuotas = match parse_cuotas_opt(form.cuotas.as_deref()) {
            Ok(v) => v,
            Err(e) => return error_response(&headers, e),
        };
        CrearMedioPagoInput {
            codigo: form.codigo,
            nombre: form.nombre,
            tipo_base,
            recargo_bp,
            costo_fijo_centavos,
            cuotas,
            requiere_cuenta_transferencia: parse_checkbox(
                form.requiere_cuenta_transferencia.as_deref(),
            ),
            requiere_cliente: parse_checkbox(form.requiere_cliente.as_deref()),
            activo: form.activo.as_deref().is_none_or(|v| parse_checkbox(Some(v))),
            orden: form.orden.unwrap_or(100),
        }
    };

    let creado = match crear_medio_pago(&state.db, input).await {
        Ok(m) => m,
        Err(e) => return error_response(&headers, e),
    };

    if should_respond_htmx(&headers) {
        let view = MedioPagoView::from(&creado);
        let row_html = match state.templates.render_admin_medios_pago_row(&view) {
            Ok(h) => h,
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Error de plantilla: {e}"),
                )
                    .into_response()
            }
        };
        let feedback = format!(
            "<div id=\"medios-pago-feedback\" hx-swap-oob=\"innerHTML\"><div class=\"alert alert-success\" role=\"status\">Medio {} creado correctamente.</div></div>",
            escape_html(&creado.codigo)
        );
        let mut resp = (StatusCode::CREATED, Html(format!("{row_html}\n{feedback}"))).into_response();
        resp.headers_mut()
            .insert("HX-Trigger", HeaderValue::from_static("erp:close-dialog"));
        return resp;
    }

    if wants_json(&headers) || is_json_content_type(&headers) {
        return (StatusCode::CREATED, Json(creado)).into_response();
    }

    Redirect::to("/admin/medios-pago").into_response()
}

async fn actualizar_medio_pago_handler(
    RequireAdmin(_user): RequireAdmin,
    State(state): State<AppState>,
    Path(id): Path<i64>,
    req: Request,
) -> Response {
    let headers = req.headers().clone();
    let input = if is_json_content_type(&headers) {
        match Json::<ActualizarMedioPagoInput>::from_request(req, &state).await {
            Ok(Json(v)) => v,
            Err(e) => return error_response(&headers, MedioPagoError::Validacion(e.to_string())),
        }
    } else {
        let Form(form) = match Form::<ActualizarMedioPagoForm>::from_request(req, &state).await {
            Ok(v) => v,
            Err(e) => return error_response(&headers, MedioPagoError::Validacion(e.to_string())),
        };
        let recargo_bp = match parse_recargo_bp_opt(
            form.recargo_bp,
            form.recargo_porcentaje.as_deref(),
        ) {
            Ok(v) => v,
            Err(e) => return error_response(&headers, e),
        };
        let costo_fijo_centavos = match parse_costo_fijo_opt(
            form.costo_fijo_centavos,
            form.costo_fijo_pesos.as_deref(),
        ) {
            Ok(v) => v,
            Err(e) => return error_response(&headers, e),
        };
        let cuotas = match parse_cuotas_opt(form.cuotas.as_deref()) {
            Ok(v) => v,
            Err(e) => return error_response(&headers, e),
        };
        ActualizarMedioPagoInput {
            nombre: form.nombre,
            recargo_bp,
            costo_fijo_centavos,
            cuotas,
            requiere_cuenta_transferencia: parse_checkbox(
                form.requiere_cuenta_transferencia.as_deref(),
            ),
            requiere_cliente: parse_checkbox(form.requiere_cliente.as_deref()),
            activo: parse_checkbox(form.activo.as_deref()),
            orden: form.orden,
        }
    };

    let actualizado = match actualizar_medio_pago(&state.db, id, input).await {
        Ok(m) => m,
        Err(e) => return error_response(&headers, e),
    };

    if should_respond_htmx(&headers) {
        let view = MedioPagoView::from(&actualizado);
        let row_html = match state.templates.render_admin_medios_pago_row(&view) {
            Ok(h) => h,
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("Error de plantilla: {e}"),
                )
                    .into_response()
            }
        };
        let feedback = format!(
            "<div id=\"medios-pago-feedback\" hx-swap-oob=\"innerHTML\"><div class=\"alert alert-success\" role=\"status\">Medio {} actualizado.</div></div>",
            escape_html(&actualizado.codigo)
        );
        return (StatusCode::OK, Html(format!("{row_html}\n{feedback}"))).into_response();
    }

    if wants_json(&headers) || is_json_content_type(&headers) {
        return (StatusCode::OK, Json(actualizado)).into_response();
    }

    Redirect::to("/admin/medios-pago").into_response()
}
