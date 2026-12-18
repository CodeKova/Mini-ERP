use axum::extract::{FromRequest, Path, Query, Request, State};
use axum::http::header::{ACCEPT, CONTENT_TYPE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Form, Json, Router};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::json;

use crate::auth::rbac::{RequireAdmin, RequirePos};
use crate::db::{catalogo_repo, DbError};
use crate::domain::catalogo::{
    parsear_modalidad_catalogo, parsear_precio_ars, parsear_stock_humano,
    ActualizarProductoCatalogoInput, AsignarCategoriasInput, CatalogoError,
    CrearProductoRapidoInput, EditarCodigoInput, ModoBalanza, NuevaCategoriaInput,
    NuevoCodigoInput, TipoCategoria, TipoCodigo, DEFAULT_SEARCH_LIMIT,
};

use super::htmx::{escape_html, htmx_alert_danger, htmx_alert_success, should_respond_htmx};
use super::routes::AppState;

#[derive(Debug, Deserialize)]
pub struct BuscarQuery {
    pub q: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct CodigoLookupQuery {
    pub balanza_modo: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AgregarCodigoPayload {
    pub codigo: String,
    pub tipo: String,
}

#[derive(Debug, Deserialize)]
pub struct CrearCategoriaPayload {
    pub nombre: String,
    pub tipo: String,
}

#[derive(Debug, Deserialize)]
pub struct AsignarCategoriasPayload {
    pub rubro_id: Option<i64>,
    pub marca_id: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CrearProductoRapidoPayload {
    pub nombre: String,
    pub precio: String,
    pub modalidad: Option<String>,
    pub stock: Option<String>,
    pub stock_minimo: Option<String>,
    pub rubro_id: Option<String>,
    pub marca_id: Option<String>,
    pub activo: Option<String>,
    pub codigo: Option<String>,
    pub tipo_codigo: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ActualizarProductoPayload {
    pub nombre: String,
    pub precio: String,
    pub modalidad: Option<String>,
    pub stock: Option<String>,
    pub stock_minimo: Option<String>,
    pub rubro_id: Option<String>,
    pub marca_id: Option<String>,
    pub activo: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EditarCodigoPayload {
    pub codigo: String,
    pub tipo: String,
}

pub fn catalogo_router() -> Router<AppState> {
    Router::new()
        .route("/pos/productos/buscar", get(buscar_productos_handler))
        .route(
            "/pos/productos/codigo/{codigo}",
            get(buscar_codigo_exacto_handler),
        )
        .route("/admin/codigos", get(admin_codigos_handler))
        .route("/admin/productos", post(crear_producto_rapido_handler))
        .route(
            "/admin/productos/{id}/actualizar",
            post(actualizar_producto_handler),
        )
        .route(
            "/admin/productos/{id}/codigos",
            post(agregar_codigo_handler),
        )
        .route(
            "/admin/productos/{id}/codigos/{codigo_id}/editar",
            post(editar_codigo_handler),
        )
        .route(
            "/admin/productos/{id}/codigos/{codigo_id}",
            delete(eliminar_codigo_handler),
        )
        .route(
            "/admin/productos/{id}/codigos/{codigo_id}/eliminar",
            post(eliminar_codigo_handler),
        )
        .route(
            "/admin/categorias",
            get(listar_categorias_handler).post(crear_categoria_handler),
        )
        .route(
            "/admin/categorias/{id}",
            delete(eliminar_categoria_handler),
        )
        .route(
            "/admin/categorias/{id}/eliminar",
            post(eliminar_categoria_handler),
        )
        .route(
            "/admin/productos/{id}/categorias",
            post(asignar_categorias_handler),
        )
}

fn wants_html(headers: &HeaderMap) -> bool {
    headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("text/html"))
}

fn is_hx_request(headers: &HeaderMap) -> bool {
    headers
        .get("HX-Request")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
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

fn catalogo_error_to_response(headers: &HeaderMap, err: CatalogoError) -> Response {
    if should_respond_htmx(headers) {
        let (status, msg) = match &err {
            CatalogoError::ProductoNoEncontrado
            | CatalogoError::CodigoNoEncontrado
            | CatalogoError::CategoriaNoEncontrado => (StatusCode::NOT_FOUND, err.to_string()),
            CatalogoError::CodigoDuplicado { .. }
            | CatalogoError::CategoriaDuplicada(_)
            | CatalogoError::CategoriaEnUso(_) => (StatusCode::CONFLICT, err.to_string()),
            CatalogoError::CodigoInvalido(_)
            | CatalogoError::ProductoInvalido(_)
            | CatalogoError::CodigoNoPertenece
            | CatalogoError::CategoriaTipoIncompatible(_)
            | CatalogoError::CategoriaInvalida(_) => {
                (StatusCode::UNPROCESSABLE_ENTITY, err.to_string())
            }
            CatalogoError::Db(DbError::WriterBusyTimeout) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Escritor ocupado, reintente en unos segundos".to_string(),
            ),
            CatalogoError::Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error interno".to_string()),
        };
        let mut resp = htmx_alert_danger(status, &msg);
        resp.headers_mut().insert(
            "HX-Retarget",
            HeaderValue::from_static("#admin-codigos-feedback"),
        );
        resp.headers_mut()
            .insert("HX-Reswap", HeaderValue::from_static("innerHTML"));
        return resp;
    }

    match err {
        CatalogoError::ProductoNoEncontrado
        | CatalogoError::CodigoNoEncontrado
        | CatalogoError::CategoriaNoEncontrado => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
        CatalogoError::CodigoDuplicado {
            ref codigo,
            producto_id,
            ref producto_nombre,
        } => (
            StatusCode::CONFLICT,
            Json(json!({
                "error": err.to_string(),
                "codigo": codigo,
                "producto_id": producto_id,
                "producto_nombre": producto_nombre,
            })),
        )
            .into_response(),
        CatalogoError::CategoriaDuplicada(_) | CatalogoError::CategoriaEnUso(_) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
        CatalogoError::CodigoInvalido(_)
        | CatalogoError::ProductoInvalido(_)
        | CatalogoError::CodigoNoPertenece
        | CatalogoError::CategoriaTipoIncompatible(_)
        | CatalogoError::CategoriaInvalida(_) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
        CatalogoError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        )
            .into_response(),
        CatalogoError::Db(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response()
        }
    }
}

async fn buscar_productos_handler(
    State(state): State<AppState>,
    RequirePos(_user): RequirePos,
    headers: HeaderMap,
    Query(query): Query<BuscarQuery>,
) -> Response {
    let q = query.q.unwrap_or_default();
    let limit = query.limit.unwrap_or(DEFAULT_SEARCH_LIMIT);

    match catalogo_repo::buscar_productos(&state.db, &q, true, limit).await {
        Ok(items) => {
            if is_hx_request(&headers) {
                match state.templates.render_pos_buscar_resultados(&items) {
                    Ok(html) => Html(html).into_response(),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            } else {
                (StatusCode::OK, Json(json!({ "items": items }))).into_response()
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn buscar_codigo_exacto_handler(
    State(state): State<AppState>,
    RequirePos(_user): RequirePos,
    headers: HeaderMap,
    Path(codigo): Path<String>,
    Query(query): Query<CodigoLookupQuery>,
) -> Response {
    let modo_default = match query
        .balanza_modo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(m) if m.eq_ignore_ascii_case("importe") => ModoBalanza::Importe,
        _ => ModoBalanza::Gramos,
    };

    match catalogo_repo::buscar_por_codigo_exacto_con_modo(&state.db, &codigo, true, modo_default)
        .await
    {
        Ok(item) => {
            if is_hx_request(&headers) {
                match state.templates.render_pos_buscar_resultados(&[item]) {
                    Ok(html) => Html(html).into_response(),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            } else {
                (StatusCode::OK, Json(item)).into_response()
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

fn parse_optional_id(raw: Option<&str>) -> Result<Option<i64>, CatalogoError> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let id = s.parse::<i64>().map_err(|_| {
        CatalogoError::CategoriaInvalida(format!("identificador de categoría inválido: '{s}'"))
    })?;
    if id <= 0 {
        return Ok(None);
    }
    Ok(Some(id))
}

fn parse_activo_flag(raw: Option<&str>, default_val: bool) -> Result<bool, CatalogoError> {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(default_val);
    };
    match s.to_ascii_lowercase().as_str() {
        "1" | "true" | "on" | "si" | "sí" => Ok(true),
        "0" | "false" | "off" | "no" => Ok(false),
        other => Err(CatalogoError::ProductoInvalido(format!(
            "valor de estado activo inválido: '{other}'"
        ))),
    }
}

fn htmx_row_with_feedback(
    status: StatusCode,
    row_html: String,
    feedback_msg: &str,
    close_dialog: bool,
) -> Response {
    let oob = format!(
        "<div id=\"admin-codigos-feedback\" hx-swap-oob=\"innerHTML\"><div class=\"alert alert-success\" role=\"status\">{}</div></div>",
        escape_html(feedback_msg)
    );
    let mut resp = (status, Html(format!("{row_html}\n{oob}"))).into_response();
    if close_dialog {
        resp.headers_mut()
            .insert("HX-Trigger", HeaderValue::from_static("erp:close-dialog"));
    }
    resp
}

async fn admin_codigos_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Query(query): Query<BuscarQuery>,
) -> Response {
    let filtro = query.q.unwrap_or_default();
    let filtro_opt = if filtro.trim().is_empty() {
        None
    } else {
        Some(filtro.as_str())
    };

    let hx_target = headers
        .get("HX-Target")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let wants_partial = is_hx_request(&headers)
        && (hx_target == "admin-codigos-tbody" || hx_target == "admin-codigos-resultados");

    match catalogo_repo::listar_productos_con_codigos(&state.db, filtro_opt).await {
        Ok(productos) => {
            if wants_partial {
                match state.templates.render_admin_codigos_tabla(&productos) {
                    Ok(html) => Html(html).into_response(),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            } else {
                let rubros = catalogo_repo::listar_categorias(&state.db, Some(TipoCategoria::Rubro))
                    .await
                    .unwrap_or_default();
                let marcas = catalogo_repo::listar_categorias(&state.db, Some(TipoCategoria::Marca))
                    .await
                    .unwrap_or_default();
                match state.templates.render_admin_codigos(
                    &user.username,
                    user.rol.as_str(),
                    &productos,
                    &filtro,
                    &rubros,
                    &marcas,
                ) {
                    Ok(html) => Html(html).into_response(),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn crear_producto_rapido_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    JsonOrForm(payload): JsonOrForm<CrearProductoRapidoPayload>,
) -> Response {
    let precio_centavos = match parsear_precio_ars(&payload.precio) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let permite_fraccion = match parsear_modalidad_catalogo(
        payload.modalidad.as_deref().unwrap_or("UN"),
    ) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let stock_mili = match parsear_stock_humano(
        payload.stock.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("0"),
        permite_fraccion,
    ) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let stock_minimo_mili = match parsear_stock_humano(
        payload
            .stock_minimo
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("0"),
        permite_fraccion,
    ) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let rubro_id = match parse_optional_id(payload.rubro_id.as_deref()) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let marca_id = match parse_optional_id(payload.marca_id.as_deref()) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let activo = match parse_activo_flag(payload.activo.as_deref(), true) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let codigo_inicial = match payload.codigo.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(cod) => {
            let tipo_raw = payload.tipo_codigo.as_deref().unwrap_or("SKU");
            let tipo = match TipoCodigo::parse(tipo_raw) {
                Ok(t) => t,
                Err(err) => return catalogo_error_to_response(&headers, err),
            };
            Some(NuevoCodigoInput {
                codigo: cod.to_string(),
                tipo,
            })
        }
        None => None,
    };

    let input = CrearProductoRapidoInput {
        nombre: payload.nombre,
        precio_venta_centavos: precio_centavos,
        permite_fraccion,
        stock_mili,
        stock_minimo_mili,
        rubro_id,
        marca_id,
        activo,
        codigo_inicial,
    };

    match catalogo_repo::crear_producto_rapido(&state.db, user.user_id, input).await {
        Ok(prod) => {
            if should_respond_htmx(&headers) {
                match state.templates.render_admin_codigos_row(&prod) {
                    Ok(row_html) => htmx_row_with_feedback(
                        StatusCode::CREATED,
                        row_html,
                        &format!("Producto {} creado.", prod.nombre),
                        true,
                    ),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            } else {
                (StatusCode::CREATED, Json(prod)).into_response()
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn actualizar_producto_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Path(producto_id): Path<i64>,
    JsonOrForm(payload): JsonOrForm<ActualizarProductoPayload>,
) -> Response {
    let precio_centavos = match parsear_precio_ars(&payload.precio) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let permite_fraccion = match parsear_modalidad_catalogo(
        payload.modalidad.as_deref().unwrap_or("UN"),
    ) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let stock_mili = match parsear_stock_humano(
        payload.stock.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("0"),
        permite_fraccion,
    ) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let stock_minimo_mili = match parsear_stock_humano(
        payload
            .stock_minimo
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("0"),
        permite_fraccion,
    ) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let rubro_id = match parse_optional_id(payload.rubro_id.as_deref()) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let marca_id = match parse_optional_id(payload.marca_id.as_deref()) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    let activo = match parse_activo_flag(payload.activo.as_deref(), true) {
        Ok(v) => v,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };

    let input = ActualizarProductoCatalogoInput {
        nombre: payload.nombre,
        precio_venta_centavos: precio_centavos,
        permite_fraccion,
        stock_mili,
        stock_minimo_mili,
        rubro_id,
        marca_id,
        activo,
        usuario_id: user.user_id,
    };

    match catalogo_repo::actualizar_producto_catalogo(&state.db, producto_id, input).await {
        Ok(prod) => {
            if should_respond_htmx(&headers) {
                match state.templates.render_admin_codigos_row(&prod) {
                    Ok(row_html) => htmx_row_with_feedback(
                        StatusCode::OK,
                        row_html,
                        &format!("Producto {} actualizado.", prod.nombre),
                        true,
                    ),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            } else {
                (StatusCode::OK, Json(prod)).into_response()
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn agregar_codigo_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    Path(producto_id): Path<i64>,
    JsonOrForm(payload): JsonOrForm<AgregarCodigoPayload>,
) -> Response {
    let tipo = match TipoCodigo::parse(&payload.tipo) {
        Ok(t) => t,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };

    match catalogo_repo::agregar_codigo_producto(
        &state.db,
        producto_id,
        NuevoCodigoInput {
            codigo: payload.codigo,
            tipo,
        },
    )
    .await
    {
        Ok(detalle) => {
            if should_respond_htmx(&headers) {
                match catalogo_repo::obtener_producto_con_codigos(&state.db, producto_id).await {
                    Ok(prod) => match state.templates.render_admin_codigos_row(&prod) {
                        Ok(row_html) => htmx_row_with_feedback(
                            StatusCode::CREATED,
                            row_html,
                            &format!("Código {} asociado.", detalle.codigo),
                            false,
                        ),
                        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                    },
                    Err(err) => catalogo_error_to_response(&headers, err),
                }
            } else {
                (StatusCode::CREATED, Json(detalle)).into_response()
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn editar_codigo_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    Path((producto_id, codigo_id)): Path<(i64, i64)>,
    JsonOrForm(payload): JsonOrForm<EditarCodigoPayload>,
) -> Response {
    let tipo = match TipoCodigo::parse(&payload.tipo) {
        Ok(t) => t,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };

    match catalogo_repo::editar_codigo_producto(
        &state.db,
        producto_id,
        codigo_id,
        EditarCodigoInput {
            codigo: payload.codigo,
            tipo,
        },
    )
    .await
    {
        Ok(detalle) => {
            if should_respond_htmx(&headers) {
                match catalogo_repo::obtener_producto_con_codigos(&state.db, producto_id).await {
                    Ok(prod) => match state.templates.render_admin_codigos_row(&prod) {
                        Ok(row_html) => htmx_row_with_feedback(
                            StatusCode::OK,
                            row_html,
                            &format!("Código actualizado a {}.", detalle.codigo),
                            true,
                        ),
                        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                    },
                    Err(err) => catalogo_error_to_response(&headers, err),
                }
            } else {
                (StatusCode::OK, Json(detalle)).into_response()
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn eliminar_codigo_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    Path((producto_id, codigo_id)): Path<(i64, i64)>,
) -> Response {
    match catalogo_repo::eliminar_codigo_producto(&state.db, producto_id, codigo_id).await {
        Ok(()) => {
            if should_respond_htmx(&headers) {
                match catalogo_repo::obtener_producto_con_codigos(&state.db, producto_id).await {
                    Ok(prod) => match state.templates.render_admin_codigos_row(&prod) {
                        Ok(row_html) => htmx_row_with_feedback(
                            StatusCode::OK,
                            row_html,
                            "Código desvinculado.",
                            true,
                        ),
                        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                    },
                    Err(err) => catalogo_error_to_response(&headers, err),
                }
            } else {
                (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn listar_categorias_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
) -> Response {
    match catalogo_repo::listar_categorias(&state.db, None).await {
        Ok(items) => {
            if wants_html(&headers) {
                match state.templates.render_admin_categorias(
                    &user.username,
                    user.rol.as_str(),
                    &items,
                ) {
                    Ok(html) => Html(html).into_response(),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            } else {
                (StatusCode::OK, Json(json!({ "items": items }))).into_response()
            }
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn crear_categoria_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    JsonOrForm(payload): JsonOrForm<CrearCategoriaPayload>,
) -> Response {
    let tipo = match TipoCategoria::parse(&payload.tipo) {
        Ok(t) => t,
        Err(err) => return catalogo_error_to_response(&headers, err),
    };
    match catalogo_repo::crear_categoria(
        &state.db,
        NuevaCategoriaInput {
            nombre: payload.nombre,
            tipo,
        },
    )
    .await
    {
        Ok(item) => {
            if should_respond_htmx(&headers) {
                return htmx_alert_success(
                    StatusCode::CREATED,
                    &format!("Categoría {} creada.", item.nombre),
                    true,
                    true,
                );
            }
            (StatusCode::CREATED, Json(item)).into_response()
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn eliminar_categoria_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Response {
    match catalogo_repo::eliminar_categoria(&state.db, id).await {
        Ok(()) => {
            if should_respond_htmx(&headers) {
                return htmx_alert_success(StatusCode::OK, "Categoría eliminada.", true, true);
            }
            (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

async fn asignar_categorias_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    Path(producto_id): Path<i64>,
    JsonOrForm(payload): JsonOrForm<AsignarCategoriasPayload>,
) -> Response {
    match catalogo_repo::asignar_categorias_producto(
        &state.db,
        producto_id,
        AsignarCategoriasInput {
            rubro_id: payload.rubro_id,
            marca_id: payload.marca_id,
        },
    )
    .await
    {
        Ok(res) => {
            if should_respond_htmx(&headers) {
                return htmx_alert_success(
                    StatusCode::OK,
                    "Categorías asignadas.",
                    true,
                    true,
                );
            }
            (StatusCode::OK, Json(res)).into_response()
        }
        Err(err) => catalogo_error_to_response(&headers, err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::{authenticate_user, create_user};
    use crate::config::Config;
    use crate::db::caja_repo::with_savepoint;
    use crate::db::Database;
    use crate::domain::catalogo::normalizar_texto_busqueda;
    use crate::web::routes::build_router;
    use crate::web::templates::TemplateEngine;
    use axum::body::Body;
    use axum::http::header::COOKIE;
    use axum::http::{Method, Request};
    use http_body_util::BodyExt;
    use rusqlite::params;
    use tempfile::TempDir;
    use tower::ServiceExt;

    async fn setup() -> (TempDir, axum::Router, String, String, i64) {
        let dir = TempDir::new().unwrap();
        let config = Config {
            db_path: dir.path().join("web-cat.db"),
            ..Default::default()
        };
        let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();
        create_user(&db, "admin_cat", "Pass#1234", None, Role::Admin)
            .await
            .unwrap();
        create_user(&db, "vend_cat", "Pass#1234", None, Role::Caja)
            .await
            .unwrap();
        let (_, adm_tok) = authenticate_user(&db, "admin_cat", "Pass#1234", 12)
            .await
            .unwrap();
        let (_, vend_tok) = authenticate_user(&db, "vend_cat", "Pass#1234", 12)
            .await
            .unwrap();

        let pid = db
            .writer()
            .execute(|conn| {
                with_savepoint(conn, "sp_web_cat", |c| {
                    c.execute(
                        "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, precio_venta_centavos, activo, creado_ts)
                         VALUES ('Caño Termofusión 20mm', ?1, 'UN', 0, 5000, 1200, 1, 1700000000)",
                        [normalizar_texto_busqueda("Caño Termofusión 20mm")],
                    )?;
                    let id = c.last_insert_rowid();
                    c.execute(
                        "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, 'CAN-20', 'SKU')",
                        params![id],
                    )?;
                    Ok::<i64, DbError>(id)
                })
            })
            .await
            .unwrap()
            .unwrap();

        let app = build_router(AppState::new(db, config, TemplateEngine::new().unwrap()));
        (
            dir,
            app,
            format!("erp_session={adm_tok}"),
            format!("erp_session={vend_tok}"),
            pid,
        )
    }

    #[tokio::test]
    async fn buscar_negocia_htmx_vs_json_y_lookup_404() {
        let (_dir, app, _adm, vend, _pid) = setup().await;

        let res_json = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/buscar?q=cano")
                    .header(COOKIE, &vend)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_json.status(), StatusCode::OK);
        let body_json = res_json.into_body().collect().await.unwrap().to_bytes();
        let v: serde_json::Value = serde_json::from_slice(&body_json).unwrap();
        assert_eq!(v["items"].as_array().unwrap().len(), 1);

        let res_hx = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/buscar?q=cano")
                    .header(COOKIE, &vend)
                    .header("HX-Request", "true")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_hx.status(), StatusCode::OK);
        let html = String::from_utf8(
            res_hx
                .into_body()
                .collect()
                .await
                .unwrap()
                .to_bytes()
                .to_vec(),
        )
        .unwrap();
        assert!(html.contains("data-producto-id="));

        let res_404 = app
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/codigo/NO-EXISTE")
                    .header(COOKIE, &vend)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_404.status(), StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn rbac_admin_codigos_y_js_hid_servido() {
        let (_dir, app, adm, vend, pid) = setup().await;

        let res_vend = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/productos/{pid}/codigos"))
                    .header(COOKIE, &vend)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"codigo":"7791234567890","tipo":"EAN13"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_vend.status(), StatusCode::FORBIDDEN);

        let res_adm = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/productos/{pid}/codigos"))
                    .header(COOKIE, &adm)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"codigo":"7791234567890","tipo":"EAN13"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_adm.status(), StatusCode::CREATED);

        let res_js = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/static/busqueda-hid.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_js.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn lookup_ean13_balanza_exact_first_gramos_importe_y_rechazos() {
        let (_dir, app, adm, vend, _pid) = setup().await;

        // Crear producto pesable PLU 0042 ($ 4.000,00 = 400000 centavos)
        let res_pan = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/admin/productos")
                    .header(COOKIE, &adm)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"nombre":"Pan Lactal Artesanal","precio":"4000,00","modalidad":"Por peso g","stock":"10000","codigo":"0042","tipo_codigo":"SKU"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_pan.status(), StatusCode::CREATED);

        // Crear producto pesable PLU 0105 ($ 800,00 = 80000 centavos)
        let res_queso = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/admin/productos")
                    .header(COOKIE, &adm)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"nombre":"Queso Cremoso Horma","precio":"800,00","modalidad":"Por peso g","stock":"20000","codigo":"0105","tipo_codigo":"SKU"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_queso.status(), StatusCode::CREATED);

        // Crear producto con código EAN13 literal 2099990001003
        let res_yerba = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/admin/productos")
                    .header(COOKIE, &adm)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(
                        r#"{"nombre":"Yerba Mate 500g","precio":"3500,00","modalidad":"UN","stock":"5","codigo":"2099990001003","tipo_codigo":"EAN13"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_yerba.status(), StatusCode::CREATED);

        // 1. Balanza por gramos (2000420003504 -> PLU 0042, 350g)
        let res_g = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/codigo/2000420003504")
                    .header(COOKIE, &vend)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_g.status(), StatusCode::OK);
        let body_g = axum::body::to_bytes(res_g.into_body(), usize::MAX)
            .await
            .unwrap();
        let json_g: serde_json::Value = serde_json::from_slice(&body_g).unwrap();
        assert_eq!(json_g["nombre"], "Pan Lactal Artesanal");
        assert_eq!(json_g["cantidad_mili_sugerida"], 350);

        // 2. Balanza por importe (2101050020005 -> PLU 0105, $20 -> 25 mili)
        let res_imp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/codigo/2101050020005")
                    .header(COOKIE, &vend)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_imp.status(), StatusCode::OK);
        let body_imp = axum::body::to_bytes(res_imp.into_body(), usize::MAX)
            .await
            .unwrap();
        let json_imp: serde_json::Value = serde_json::from_slice(&body_imp).unwrap();
        assert_eq!(json_imp["nombre"], "Queso Cremoso Horma");
        assert_eq!(json_imp["cantidad_mili_sugerida"], 25);

        // 3. Exact-first tiene prioridad sobre balanza
        let res_exact = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/codigo/2099990001003")
                    .header(COOKIE, &vend)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_exact.status(), StatusCode::OK);
        let body_exact = axum::body::to_bytes(res_exact.into_body(), usize::MAX)
            .await
            .unwrap();
        let json_exact: serde_json::Value = serde_json::from_slice(&body_exact).unwrap();
        assert_eq!(json_exact["nombre"], "Yerba Mate 500g");
        assert!(json_exact.get("cantidad_mili_sugerida").is_none());

        // 4. Dígito verificador inválido -> 422
        let res_bad_chk = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/codigo/2000420003509")
                    .header(COOKIE, &vend)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_bad_chk.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 5. Valor cero -> 422
        let res_zero = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/codigo/2000420000008")
                    .header(COOKIE, &vend)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_zero.status(), StatusCode::UNPROCESSABLE_ENTITY);

        // 6. PLU inexistente -> 404
        let res_missing = app
            .oneshot(
                Request::builder()
                    .uri("/pos/productos/codigo/2098760005005")
                    .header(COOKIE, &vend)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res_missing.status(), StatusCode::NOT_FOUND);
    }
}
