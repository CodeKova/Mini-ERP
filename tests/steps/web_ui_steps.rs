use axum::body::Body;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::gherkin::Step;
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::create_user;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use super::ErpWorld;

fn parse_role(raw: &str) -> Role {
    match raw.trim().to_ascii_uppercase().as_str() {
        "CAJERO" => Role::Caja,
        other => Role::parse(other).expect("rol válido"),
    }
}

async fn request_html(
    world: &mut ErpWorld,
    uri: &str,
    cookie: Option<&str>,
    htmx: bool,
) -> (StatusCode, String) {
    let app = world.build_app();
    let mut builder = Request::builder().method(Method::GET).uri(uri);
    if let Some(c) = cookie {
        builder = builder.header(COOKIE, c);
    }
    if htmx {
        builder = builder.header("HX-Request", "true");
    }
    let res = app
        .oneshot(builder.body(Body::empty()).expect("request"))
        .await
        .expect("response");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_string();
    world.last_http_status = Some(status);
    world.last_html = Some(html.clone());
    (status, html)
}

#[when("solicita la vista principal de su área web")]
async fn when_requests_home_area_view(world: &mut ErpWorld) {
    let role = world.authenticated_role.unwrap_or(Role::Vendedor);
    let uri = match role {
        Role::Admin => "/admin/panel",
        Role::Caja => "/caja/panel",
        Role::Vendedor => "/pos/panel",
    };
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (status, _) = request_html(world, uri, Some(&cookie), false).await;
    assert_eq!(status, StatusCode::OK);
}

#[then("la respuesta HTML incluye el App Shell con enlace al módulo POS")]
fn then_html_includes_app_shell_with_pos_link(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("app-shell"));
    assert!(html.contains("/pos/panel"));
}

#[then("la navegación del App Shell oculta enlaces administrativos")]
fn then_app_shell_hides_admin_links(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(!html.contains("/admin/panel"));
    assert!(!html.contains("/admin/backups"));
    assert!(!html.contains("/admin/alertas"));
}

#[then("el App Shell incluye el botón para cerrar sesión")]
fn then_app_shell_includes_logout_button(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("/logout"));
    assert!(html.contains("Cerrar sesión"));
}

#[when(expr = "solicita la vista de {string}")]
async fn when_requests_named_view(world: &mut ErpWorld, vista: String) {
    let uri = match vista.as_str() {
        "Panel Gerencial" => "/admin/panel",
        "Backups 3-2-1" => {
            let db = world.db.as_ref().expect("Database abierta");
            db.writer()
                .execute(|conn| {
                    let count: i64 =
                        conn.query_row("SELECT COUNT(*) FROM backup_historial", [], |r| r.get(0))?;
                    if count == 0 {
                        conn.execute(
                            "INSERT INTO backup_historial (creado_ts, origen, estado, ventas_count, tamano_bytes, duracion_ms, ruta_local, integrity_check_ok, foreign_key_check_ok)
                             VALUES (1700000000, 'MANUAL', 'OK', 1, 1024, 12, '/tmp/backup.db', 1, 1)",
                            [],
                        )?;
                    }
                    Ok(())
                })
                .await
                .expect("sembrar backup_historial");
            "/admin/backups"
        }
        "Alertas Operativas" => "/admin/alertas",
        other => panic!("vista desconocida: {other}"),
    };
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (status, _) = request_html(world, uri, Some(&cookie), false).await;
    assert_eq!(status, StatusCode::OK);
}

#[then("la respuesta HTML incluye el App Shell con navegación gerencial completa:")]
fn then_html_includes_full_admin_nav(world: &mut ErpWorld, step: &Step) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("app-shell"));
    let table = step.table.as_ref().expect("tabla de enlaces");
    for row in table.rows.iter().skip(1) {
        let label = row[0].trim();
        assert!(html.contains(label), "Falta enlace '{label}' en App Shell");
    }
}

#[then("el enlace del módulo actual marca estado activo accesible")]
fn then_current_link_has_aria_current(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"aria-current="page""#));
}

#[given(expr = "un operador registrado con rol {string}")]
async fn given_registered_operator_with_role(world: &mut ErpWorld, rol_str: String) {
    let db = world.ensure_db(5000).clone();
    let rol = parse_role(&rol_str);
    let username = format!("op_{}", rol_str.to_lowercase());
    let password = "OpPass#2026";
    create_user(&db, &username, password, None, rol)
        .await
        .expect("crear operador");
    world.pending_login_creds = Some((username, password.to_string()));
}

async fn submit_login(world: &mut ErpWorld, htmx: bool) {
    let (username, password) = world
        .pending_login_creds
        .clone()
        .expect("pending_login_creds");
    let app = world.build_app();
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("/login")
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded");
    if htmx {
        builder = builder.header("HX-Request", "true");
    }
    let body = format!("username={username}&password={}", password.replace('#', "%23"));
    let res = app
        .oneshot(builder.body(Body::from(body)).expect("request"))
        .await
        .expect("response");

    world.last_http_status = Some(res.status());
    world.last_hx_redirect = res
        .headers()
        .get("HX-Redirect")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    world.last_set_cookie = res
        .headers()
        .get(SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    world.last_response_json = serde_json::from_slice::<Value>(&bytes).ok();
}

#[when("envía el formulario de ingreso con cabecera HTMX")]
async fn when_submits_login_with_htmx(world: &mut ErpWorld) {
    submit_login(world, true).await;
}

#[then(expr = "la respuesta incluye la cabecera de redirección HTMX hacia {string}")]
fn then_response_includes_hx_redirect(world: &mut ErpWorld, destino: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    assert_eq!(world.last_hx_redirect.as_deref(), Some(destino.as_str()));
}

#[then("establece la cookie de sesión HttpOnly")]
fn then_sets_httponly_cookie(world: &mut ErpWorld) {
    let cookie = world.last_set_cookie.as_deref().expect("Set-Cookie");
    assert!(cookie.contains("erp_session="));
    assert!(cookie.contains("HttpOnly"));
}

#[when("envía las credenciales sin cabecera HTMX")]
async fn when_submits_login_without_htmx(world: &mut ErpWorld) {
    submit_login(world, false).await;
}

#[then("la respuesta devuelve estado exitoso con cuerpo JSON del operador autenticado")]
fn then_response_returns_json_operator(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    assert!(world.last_hx_redirect.is_none());
    let json = world.last_response_json.as_ref().expect("JSON body");
    assert!(json.get("username").and_then(|v| v.as_str()).is_some());
    assert!(json.get("rol").and_then(|v| v.as_str()).is_some());
}

#[when("un cliente solicita la hoja de estilos principal")]
async fn when_client_requests_main_css(world: &mut ErpWorld) {
    let app = world.build_app();
    let res = app
        .oneshot(
            Request::builder()
                .uri("/static/app.css")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let status = res.status();
    let ct = res
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    let cc = res
        .headers()
        .get(CACHE_CONTROL)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    world
        .asset_responses
        .push(("/static/app.css".to_string(), status, ct, cc));
}

#[when("solicita las tipografías locales embebidas")]
async fn when_client_requests_local_fonts(world: &mut ErpWorld) {
    let app = world.build_app();
    for uri in [
        "/static/fonts/poppins-400.woff2",
        "/static/fonts/poppins-600.woff2",
        "/static/fonts/poppins-700.woff2",
        "/static/fonts/ibm-plex-mono-400.woff2",
        "/static/fonts/ibm-plex-mono-600.woff2",
    ] {
        let res = app
            .clone()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        let status = res.status();
        let ct = res
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let cc = res
            .headers()
            .get(CACHE_CONTROL)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        world.asset_responses.push((uri.to_string(), status, ct, cc));
    }
}

#[then("los activos responden con estado exitoso")]
fn then_assets_return_ok(world: &mut ErpWorld) {
    assert!(!world.asset_responses.is_empty());
    for (uri, status, _, _) in &world.asset_responses {
        assert_eq!(*status, StatusCode::OK, "activo={uri}");
    }
}

#[then("las tipografías locales incluyen cabecera de caché inmutable")]
fn then_local_fonts_have_immutable_cache(world: &mut ErpWorld) {
    let fonts: Vec<_> = world
        .asset_responses
        .iter()
        .filter(|(uri, _, _, _)| uri.starts_with("/static/fonts/"))
        .collect();
    assert_eq!(fonts.len(), 5);
    for (uri, _, ct, cc) in fonts {
        assert_eq!(ct.as_deref(), Some("font/woff2"), "uri={uri}");
        assert_eq!(
            cc.as_deref(),
            Some("public, max-age=31536000, immutable"),
            "uri={uri}"
        );
    }
}

#[then("los templates base omiten enlaces a CDNs externos")]
async fn then_base_templates_omit_external_cdns(world: &mut ErpWorld) {
    let (status, login_html) = request_html(world, "/login", None, false).await;
    assert_eq!(status, StatusCode::OK);
    for forbidden in ["fonts.googleapis.com", "fonts.gstatic.com", "unpkg.com", "cdn.jsdelivr.net"] {
        assert!(!login_html.contains(forbidden), "CDN detectado: {forbidden}");
    }
}

#[when(expr = "solicita los indicadores del Dashboard para el período {string} con cabecera HTMX")]
async fn when_requests_dashboard_kpis_htmx(world: &mut ErpWorld, periodo: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let uri = format!("/admin/panel?periodo={periodo}");
    let (status, _) = request_html(world, &uri, Some(&cookie), true).await;
    assert_eq!(status, StatusCode::OK);
}

#[then("la respuesta devuelve el fragmento de tarjetas KPI sin duplicar el App Shell")]
fn then_response_returns_kpi_fragment_without_shell(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("kpi-grid"));
    assert!(!html.contains("app-shell"));
    assert!(!html.contains("<!DOCTYPE html>"));
}

#[then("la tabla de historial se renderiza dentro de un contenedor responsivo en el App Shell")]
fn then_history_table_renders_inside_responsive_wrapper(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("app-shell"));
    assert!(html.contains("table-wrap"));
    assert!(html.contains("data-table"));
}
