use axum::extract::{Path, Query, State};
use axum::http::header::{CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::auth::rbac::RequireAdmin;
use crate::db::backup_repo::{ejecutar_backup_321, listar_historial_backups, BackupOpciones};
use crate::db::dashboard_repo::{
    consultar_alertas, consultar_conciliacion_dashboard, consultar_dashboard,
    consultar_panel_extra, evaluar_transiciones_estado, reactivar_producto_manual,
};
use crate::db::DbError;
use crate::domain::backups::{BackupError, OrigenBackup};
use crate::domain::dashboard::{DashboardError, PeriodoDashboard};
use crate::domain::money::{formatear_centavos_ars, Centavos};

use super::htmx::{
    htmx_alert_danger, htmx_alert_success, is_htmx, should_respond_htmx, wants_json,
};
use super::routes::AppState;

#[derive(Debug, Deserialize)]
pub struct PeriodoQuery {
    pub periodo: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AlertasQuery {
    pub tipo: Option<String>,
}

fn normalizar_tipo_alerta(raw: Option<&str>) -> &'static str {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("stock") => "stock",
        Some("rotacion") | Some("rotación") => "rotacion",
        Some("margen") => "margen",
        Some("backup") => "backup",
        _ => "todas",
    }
}

pub fn dashboard_router() -> Router<AppState> {
    Router::new()
        .route("/admin/panel", get(admin_dashboard_handler))
        .route(
            "/admin/panel/exportar-csv",
            get(admin_dashboard_exportar_csv_handler),
        )
        .route("/admin/alertas", get(admin_alertas_handler))
        .route(
            "/admin/productos/evaluar-estados",
            post(evaluar_estados_handler),
        )
        .route(
            "/admin/productos/{id}/reactivar",
            post(reactivar_producto_handler),
        )
        .route("/admin/backups", get(admin_backups_handler))
        .route("/admin/backups/ejecutar", post(ejecutar_backup_handler))
}

fn dashboard_error_to_response(headers: &HeaderMap, err: DashboardError) -> Response {
    if should_respond_htmx(headers) {
        let (status, msg) = match &err {
            DashboardError::ProductoNoEncontrado(id) => (
                StatusCode::NOT_FOUND,
                format!("producto no encontrado: {id}"),
            ),
            DashboardError::Db(DbError::WriterBusyTimeout) => (
                StatusCode::SERVICE_UNAVAILABLE,
                "escritor ocupado, reintente en unos segundos".to_string(),
            ),
            other => (StatusCode::INTERNAL_SERVER_ERROR, other.to_string()),
        };
        return htmx_alert_danger(status, &msg);
    }

    match err {
        DashboardError::ProductoNoEncontrado(id) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("producto no encontrado: {id}") })),
        )
            .into_response(),
        DashboardError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "escritor ocupado, reintente en unos segundos" })),
        )
            .into_response(),
        other => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": other.to_string() })),
        )
            .into_response(),
    }
}

fn backup_error_to_response(err: BackupError) -> Response {
    match err {
        BackupError::ConcurrenciaActiva => (
            StatusCode::CONFLICT,
            Json(json!({ "error": err.to_string() })),
        )
            .into_response(),
        BackupError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "escritor ocupado, reintente en unos segundos" })),
        )
            .into_response(),
        other => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": other.to_string() })),
        )
            .into_response(),
    }
}

async fn admin_dashboard_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Query(query): Query<PeriodoQuery>,
) -> Response {
    let periodo = PeriodoDashboard::from_query(query.periodo.as_deref());
    let resumen = match consultar_dashboard(&state.db, periodo, None).await {
        Ok(r) => r,
        Err(err) => return dashboard_error_to_response(&headers, err),
    };

    if wants_json(&headers) {
        return (StatusCode::OK, Json(resumen)).into_response();
    }

    let extra = match consultar_panel_extra(&state.db, &resumen).await {
        Ok(e) => e,
        Err(err) => return dashboard_error_to_response(&headers, err),
    };

    if is_htmx(&headers) {
        return match state
            .templates
            .render_admin_dashboard_kpis_panel(&resumen, &extra)
        {
            Ok(html) => Html(html).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }

    let turno = crate::db::caja_repo::obtener_ultimo_turno_abierto_global(&state.db)
        .await
        .ok()
        .flatten();

    match state.templates.render_admin_dashboard_panel(
        &user.username,
        user.rol.as_str(),
        &resumen,
        &extra,
        turno.as_ref(),
    ) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn escapar_campo_csv(raw: &str) -> String {
    if raw.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", raw.replace('"', "\"\""))
    } else {
        raw.to_string()
    }
}

async fn admin_dashboard_exportar_csv_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    Query(query): Query<PeriodoQuery>,
) -> Response {
    let periodo = PeriodoDashboard::from_query(query.periodo.as_deref());
    let items = match consultar_conciliacion_dashboard(&state.db, periodo, None).await {
        Ok(i) => i,
        Err(err) => return dashboard_error_to_response(&headers, err),
    };

    let mut csv = String::from("medio_de_pago,operaciones,estado,monto_centavos,monto_ars\n");
    for item in &items {
        let monto_ars = formatear_centavos_ars(Centavos(item.monto_centavos));
        csv.push_str(&format!(
            "{},{},{},{},{}\n",
            escapar_campo_csv(&item.medio_label),
            item.operaciones,
            escapar_campo_csv(&item.estado_label),
            item.monto_centavos,
            escapar_campo_csv(&monto_ars),
        ));
    }

    let filename = format!("conciliacion-{}.csv", periodo.as_str());
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (
                CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        csv,
    )
        .into_response()
}

async fn admin_alertas_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
    Query(query): Query<AlertasQuery>,
) -> Response {
    let alertas = match consultar_alertas(&state.db).await {
        Ok(a) => a,
        Err(err) => return dashboard_error_to_response(&headers, err),
    };

    if wants_json(&headers) {
        return (StatusCode::OK, Json(alertas)).into_response();
    }

    let tipo_filtro = normalizar_tipo_alerta(query.tipo.as_deref());
    if is_htmx(&headers) {
        return match state
            .templates
            .render_admin_alertas_contenido(&alertas, tipo_filtro)
        {
            Ok(html) => Html(html).into_response(),
            Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        };
    }

    let turno = crate::db::caja_repo::obtener_ultimo_turno_abierto_global(&state.db)
        .await
        .ok()
        .flatten();

    match state.templates.render_admin_alertas_con_turno(
        &user.username,
        user.rol.as_str(),
        &alertas,
        tipo_filtro,
        turno.as_ref(),
    ) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn evaluar_estados_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
) -> Response {
    match evaluar_transiciones_estado(&state.db, None).await {
        Ok(res) => {
            if should_respond_htmx(&headers) {
                let hubo_transiciones =
                    res.pasados_a_sin_rotacion > 0 || res.pasados_a_inactivo > 0;
                return htmx_alert_success(
                    StatusCode::OK,
                    &format!(
                        "Evaluación completada: {} a sin rotación, {} a inactivo.",
                        res.pasados_a_sin_rotacion, res.pasados_a_inactivo
                    ),
                    hubo_transiciones,
                    true,
                );
            }
            (StatusCode::OK, Json(res)).into_response()
        }
        Err(err) => dashboard_error_to_response(&headers, err),
    }
}

async fn reactivar_producto_handler(
    State(state): State<AppState>,
    RequireAdmin(_user): RequireAdmin,
    headers: HeaderMap,
    Path(producto_id): Path<i64>,
) -> Response {
    match reactivar_producto_manual(&state.db, producto_id).await {
        Ok(()) => {
            if should_respond_htmx(&headers) {
                return htmx_alert_success(
                    StatusCode::OK,
                    &format!("Producto #{producto_id} reactivado."),
                    true,
                    true,
                );
            }
            (
                StatusCode::OK,
                Json(json!({ "producto_id": producto_id, "estado": "ACTIVO" })),
            )
                .into_response()
        }
        Err(err) => dashboard_error_to_response(&headers, err),
    }
}

async fn admin_backups_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
    headers: HeaderMap,
) -> Response {
    let historial = match listar_historial_backups(&state.db, 50).await {
        Ok(h) => h,
        Err(err) => return backup_error_to_response(err),
    };

    if wants_json(&headers) {
        return (StatusCode::OK, Json(historial)).into_response();
    }

    let backup_dir = state.config.backup_dir.to_string_lossy().to_string();
    let external_dir = state
        .config
        .backup_external_dir
        .as_ref()
        .map(|p| p.to_string_lossy().to_string());

    match state.templates.render_admin_backups(
        &user.username,
        user.rol.as_str(),
        &historial,
        &backup_dir,
        external_dir.as_deref(),
    ) {
        Ok(html) => Html(html).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn ejecutar_backup_handler(
    State(state): State<AppState>,
    RequireAdmin(user): RequireAdmin,
) -> Response {
    let opciones = BackupOpciones::from_config(&state.config);
    match ejecutar_backup_321(
        &state.db,
        &state.backup_coordinator,
        &opciones,
        OrigenBackup::Manual,
        Some(user.user_id),
    )
    .await
    {
        Ok(res) => (StatusCode::OK, Json(res)).into_response(),
        Err(err) => backup_error_to_response(err),
    }
}
