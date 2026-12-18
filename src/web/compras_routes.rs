use axum::extract::{Path, State};
use axum::http::header::ACCEPT;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::auth::rbac::RequireAdmin;
use crate::db::{compras_repo, proveedores_repo, DbError};
use crate::domain::compras::{
    ComprasError, NuevaFacturaCompraInput, NuevoPagoProveedorInput, NuevoProveedorInput,
};

use super::routes::AppState;

#[derive(Debug, Deserialize, Default)]
pub struct AnularFacturaRequest {
    #[serde(default)]
    pub motivo: String,
}

#[derive(Debug, Deserialize)]
pub struct ActualizarGananciaObjetivoRequest {
    pub ganancia_objetivo_bp: i64,
}

pub fn compras_router() -> Router<AppState> {
    Router::new()
        .route("/admin/compras", get(compras_panel_handler))
        .route("/admin/compras/facturas", post(crear_factura_compra_handler))
        .route(
            "/admin/compras/facturas/{id}/anular",
            post(anular_factura_compra_handler),
        )
        .route(
            "/admin/proveedores",
            get(listar_proveedores_handler).post(crear_proveedor_handler),
        )
        .route("/admin/proveedores/pagos", post(registrar_pago_proveedor_handler))
        .route(
            "/admin/productos/{id}/comparador",
            get(comparador_proveedores_handler),
        )
        .route(
            "/admin/productos/{id}/ganancia-objetivo",
            post(actualizar_ganancia_objetivo_handler),
        )
}

fn compras_error_to_response(err: ComprasError) -> Response {
    match err {
        ComprasError::ProveedorNoEncontrado(_)
        | ComprasError::ProductoNoEncontrado(_)
        | ComprasError::FacturaNoEncontrada(_) => {
            (StatusCode::NOT_FOUND, err.to_string()).into_response()
        }
        ComprasError::IdempotencyConflict
        | ComprasError::ComprobanteDuplicado
        | ComprasError::CuitDuplicado(_)
        | ComprasError::FacturaYaAnulada(_)
        | ComprasError::FacturaConPagosImputados(_)
        | ComprasError::FacturaConVentasPosteriores(_)
        | ComprasError::TurnoCajaRequerido => {
            (StatusCode::CONFLICT, err.to_string()).into_response()
        }
        ComprasError::IdempotencyKeyVacio
        | ComprasError::ProveedorInvalido(_)
        | ComprasError::FacturaSinItems
        | ComprasError::DatosInvalidos(_)
        | ComprasError::MontoSuperaSaldo { .. }
        | ComprasError::DescuentoCajaRequiereEfectivo
        | ComprasError::Money(_) => {
            (StatusCode::UNPROCESSABLE_ENTITY, err.to_string()).into_response()
        }
        ComprasError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Escritor ocupado, reintente en unos segundos",
        )
            .into_response(),
        ComprasError::Db(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response(),
    }
}

async fn compras_panel_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
) -> Response {
    let proveedores = match proveedores_repo::listar_proveedores(&state.db).await {
        Ok(p) => p,
        Err(e) => return compras_error_to_response(e),
    };
    let facturas = match compras_repo::listar_facturas_compra(&state.db).await {
        Ok(f) => f,
        Err(e) => return compras_error_to_response(e),
    };
    match state
        .templates
        .render_admin_compras(&user.username, user.rol.as_str(), &proveedores, &facturas)
    {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn crear_factura_compra_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    Json(input): Json<NuevaFacturaCompraInput>,
) -> Response {
    match compras_repo::registrar_factura_compra(&state.db, user.user_id, input).await {
        Ok(res) => {
            let status = if res.reused {
                StatusCode::OK
            } else {
                StatusCode::CREATED
            };
            (status, Json(res)).into_response()
        }
        Err(e) => compras_error_to_response(e),
    }
}

async fn anular_factura_compra_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    Path(factura_id): Path<i64>,
    Json(req): Json<AnularFacturaRequest>,
) -> Response {
    match compras_repo::anular_factura_compra(&state.db, factura_id, user.user_id, req.motivo).await {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(e) => compras_error_to_response(e),
    }
}

async fn listar_proveedores_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
) -> Response {
    let proveedores = match proveedores_repo::listar_proveedores(&state.db).await {
        Ok(p) => p,
        Err(e) => return compras_error_to_response(e),
    };

    let wants_json = headers
        .get(ACCEPT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.contains("application/json"))
        .unwrap_or(false);

    if wants_json {
        return (StatusCode::OK, Json(proveedores)).into_response();
    }

    match state
        .templates
        .render_admin_proveedores(&user.username, user.rol.as_str(), &proveedores)
    {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn crear_proveedor_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    Json(input): Json<NuevoProveedorInput>,
) -> Response {
    match proveedores_repo::crear_proveedor(&state.db, input).await {
        Ok(prov) => (StatusCode::CREATED, Json(prov)).into_response(),
        Err(e) => compras_error_to_response(e),
    }
}

async fn registrar_pago_proveedor_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    Json(input): Json<NuevoPagoProveedorInput>,
) -> Response {
    match proveedores_repo::registrar_pago_proveedor(&state.db, user.user_id, input).await {
        Ok(res) => {
            let status = if res.reused {
                StatusCode::OK
            } else {
                StatusCode::CREATED
            };
            (status, Json(res)).into_response()
        }
        Err(e) => compras_error_to_response(e),
    }
}

async fn comparador_proveedores_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    Path(producto_id): Path<i64>,
    headers: HeaderMap,
) -> Response {
    let is_htmx = headers
        .get("HX-Request")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    match proveedores_repo::comparar_proveedores_por_producto(&state.db, producto_id).await {
        Ok(items) => {
            if is_htmx {
                match state
                    .templates
                    .render_admin_comparador_fragment(producto_id, &items)
                {
                    Ok(html) => Html(html).into_response(),
                    Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
                }
            } else {
                (StatusCode::OK, Json(items)).into_response()
            }
        }
        Err(e) => compras_error_to_response(e),
    }
}

async fn actualizar_ganancia_objetivo_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    Path(producto_id): Path<i64>,
    Json(req): Json<ActualizarGananciaObjetivoRequest>,
) -> Response {
    match proveedores_repo::actualizar_ganancia_objetivo_producto(
        &state.db,
        producto_id,
        req.ganancia_objetivo_bp,
    )
    .await
    {
        Ok(()) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "producto_id": producto_id,
                "ganancia_objetivo_bp": req.ganancia_objetivo_bp,
            })),
        )
            .into_response(),
        Err(e) => compras_error_to_response(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::{create_user, reset_admin};
    use crate::config::Config;
    use crate::db::Database;
    use crate::web::routes::build_router;
    use crate::web::templates::TemplateEngine;
    use axum::body::Body;
    use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
    use axum::http::Request;
    use tempfile::TempDir;
    use tower::ServiceExt;

    async fn login_cookie(app: &axum::Router, username: &str, password: &str) -> String {
        let req = Request::builder()
            .method("POST")
            .uri("/login")
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!("username={username}&password={password}")))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let set_cookie = res.headers().get(SET_COOKIE).unwrap().to_str().unwrap();
        set_cookie.split(';').next().unwrap().to_string()
    }

    #[tokio::test]
    async fn rbac_compras_solo_admin_y_static_compras_js() {
        let dir = TempDir::new().unwrap();
        let config = Config {
            db_path: dir.path().join("web_compras.db"),
            cookie_secure: false,
            ..Default::default()
        };
        let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();
        reset_admin(&db, "admin", "admin123").unwrap();
        create_user(&db, "cajero1", "caja123", None, Role::Caja)
            .await
            .unwrap();

        let app = build_router(AppState::new(db, config, TemplateEngine::new().unwrap()));

        let cookie_caja = login_cookie(&app, "cajero1", "caja123").await;
        let cookie_admin = login_cookie(&app, "admin", "admin123").await;

        for (uri, method) in [
            ("/admin/compras", "GET"),
            ("/admin/proveedores", "GET"),
            ("/admin/productos/1/comparador", "GET"),
        ] {
            for c in [&cookie_caja] {
                let res = app
                    .clone()
                    .oneshot(
                        Request::builder()
                            .method(method)
                            .uri(uri)
                            .header(COOKIE, c.as_str())
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(res.status(), StatusCode::FORBIDDEN, "{uri} debe dar 403");
            }
        }

        let panel_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/compras")
                    .header(COOKIE, &cookie_admin)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(panel_res.status(), StatusCode::OK);

        let js_res = app
            .oneshot(
                Request::builder()
                    .uri("/static/compras.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(js_res.status(), StatusCode::OK);
    }
}
