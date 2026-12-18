use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{then, when};
use erp_mini::auth::session::{authenticate_user, now_unix_ts, SESSION_COOKIE_NAME};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::ErpWorld;

async fn ensure_operator_cookie(world: &mut ErpWorld) -> String {
    if let Some(cookie) = world.session_cookie.clone() {
        return cookie;
    }
    let (username, password) = world
        .pending_login_creds
        .clone()
        .expect("session_cookie o pending_login_creds");
    let db = world.db.as_ref().expect("Database abierta");
    let (_, tok) = authenticate_user(db, &username, &password, 24)
        .await
        .expect("authenticate_user");
    let cookie = format!("{SESSION_COOKIE_NAME}={tok}");
    world.session_cookie = Some(cookie.clone());
    cookie
}

fn header_str(res: &axum::response::Response, name: &str) -> Option<String> {
    res.headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string)
}

async fn send_form_request(
    world: &mut ErpWorld,
    method: Method,
    uri: &str,
    cookie: &str,
    body: &str,
    htmx: bool,
) -> (StatusCode, String, Option<String>, Option<String>) {
    let app = world.build_app();
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(COOKIE, cookie);
    if htmx {
        builder = builder.header("HX-Request", "true");
    }
    let resp = app
        .oneshot(builder.body(Body::from(body.to_string())).expect("request"))
        .await
        .expect("response");
    let status = resp.status();
    let hx_refresh = header_str(&resp, "HX-Refresh");
    let hx_trigger = header_str(&resp, "HX-Trigger");
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let text = String::from_utf8_lossy(&bytes).to_string();
    world.last_http_status = Some(status);
    world.last_html = Some(text.clone());
    world.last_hx_refresh = hx_refresh.clone();
    world.last_hx_trigger = hx_trigger.clone();
    (status, text, hx_refresh, hx_trigger)
}

#[when(expr = "envía la apertura de Turno de Caja por HTMX con importe {string}")]
async fn when_send_open_shift_htmx(world: &mut ErpWorld, importe: String) {
    let cookie = ensure_operator_cookie(world).await;
    let body = format!("fondo_inicial_pesos={importe}");
    let (status, _, _, _) =
        send_form_request(world, Method::POST, "/caja/turnos/abrir", &cookie, &body, true).await;
    if status == StatusCode::CREATED {
        let (_, val) = world.get_json("/caja/turno", &cookie).await;
        world.last_response_json = val.get("turno").cloned();
    }
}

#[then("la respuesta HTML omite JSON crudo")]
fn then_html_omits_raw_json(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let trimmed = html.trim();
    assert!(
        !trimmed.starts_with('{') && !trimmed.starts_with('['),
        "se esperaba HTML y no JSON crudo: {trimmed}"
    );
    assert!(!html.contains("fondo_inicial_centavos"));
    assert!(html.contains('<'));
}

#[then("la respuesta emite cabecera de refresco HTMX")]
fn then_response_emits_hx_refresh(world: &mut ErpWorld) {
    assert_eq!(world.last_hx_refresh.as_deref(), Some("true"));
}

#[when(expr = "registra un movimiento manual de caja por {string} pesos con cabecera HTMX")]
async fn when_register_cash_movement_htmx(world: &mut ErpWorld, monto_pesos: String) {
    let cookie = ensure_operator_cookie(world).await;
    let turno_id = world.turno_id.expect("turno_id");
    let body = format!("turno_id={turno_id}&tipo=INGRESO&monto_pesos={monto_pesos}&motivo=Cambio");
    let (status, _, _, _) = send_form_request(
        world,
        Method::POST,
        "/caja/turnos/movimientos",
        &cookie,
        &body,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
}

#[then("la respuesta devuelve un fragmento HTML de éxito")]
fn then_response_returns_success_html_fragment(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("alert-success"));
}

#[then("la respuesta emite el evento de cierre de diálogo")]
fn then_response_emits_close_dialog_event(world: &mut ErpWorld) {
    assert_eq!(world.last_hx_trigger.as_deref(), Some("erp:close-dialog"));
}

#[then(expr = "la respuesta devuelve estado de validación {int} con alerta HTML")]
fn then_response_returns_validation_status_with_alert(world: &mut ErpWorld, status_code: u16) {
    assert_eq!(
        world.last_http_status,
        Some(StatusCode::from_u16(status_code).expect("status"))
    );
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("alert-danger"));
}

#[then("la respuesta omite el evento de cierre de diálogo")]
fn then_response_omits_close_dialog_event(world: &mut ErpWorld) {
    assert_ne!(world.last_hx_trigger.as_deref(), Some("erp:close-dialog"));
}

#[when(expr = "solicita abrir Turno de Caja por JSON sin cabecera HTMX por {int} centavos")]
async fn when_open_shift_json_without_htmx(world: &mut ErpWorld, fondo_centavos: i64) {
    let cookie = ensure_operator_cookie(world).await;
    let (status, val) = world
        .post_json(
            "/caja/turnos/abrir",
            &cookie,
            json!({ "fondo_inicial_centavos": fondo_centavos }),
        )
        .await;
    world.last_http_status = Some(status);
    world.last_json = Some(val);
}

#[then(expr = "la respuesta devuelve estado {int} con cuerpo JSON del Turno de Caja")]
fn then_response_returns_status_with_shift_json(world: &mut ErpWorld, status_code: u16) {
    assert_eq!(
        world.last_http_status,
        Some(StatusCode::from_u16(status_code).expect("status"))
    );
    let json = world.last_json.as_ref().expect("last_json");
    assert!(json.get("id").and_then(Value::as_i64).is_some());
    assert!(json
        .get("fondo_inicial_centavos")
        .and_then(Value::as_i64)
        .is_some());
}

#[when("ejecuta mutaciones administrativas con cabecera HTMX sobre tokens, categorías y alertas")]
async fn when_execute_admin_mutations_htmx(world: &mut ErpWorld) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let mut results = Vec::new();

    // 1. Emitir API token por HTMX
    results.push(
        send_form_request(
            world,
            Method::POST,
            "/admin/tokens",
            &cookie,
            "nombre=sync-htmx&ttl_dias=30",
            true,
        )
        .await,
    );

    // 2. Crear categoría por HTMX
    results.push(
        send_form_request(
            world,
            Method::POST,
            "/admin/categorias",
            &cookie,
            "nombre=PintureriaHTMX&tipo=RUBRO",
            true,
        )
        .await,
    );

    // 3. Evaluar estados en alertas por HTMX
    results.push(
        send_form_request(
            world,
            Method::POST,
            "/admin/productos/evaluar-estados",
            &cookie,
            "",
            true,
        )
        .await,
    );

    world.ux_admin_responses = results;
}

#[then("las respuestas administrativas devuelven HTML semántico sin JSON crudo")]
fn then_admin_responses_return_semantic_html(world: &mut ErpWorld) {
    assert!(!world.ux_admin_responses.is_empty());
    for (status, body, _refresh, trigger) in &world.ux_admin_responses {
        assert!(status.is_success(), "status inesperado: {status}");
        let trimmed = body.trim();
        assert!(!trimmed.starts_with('{') && !trimmed.starts_with('['));
        assert!(trimmed.contains("alert-success"));
        assert_eq!(trigger.as_deref(), Some("erp:close-dialog"));
    }
}

#[when("solicita las vistas operativas principales de administración")]
async fn when_requests_main_admin_views(world: &mut ErpWorld) {
    let cookie = ensure_operator_cookie(world).await;
    let db = world.db.as_ref().expect("Database abierta");
    let now = now_unix_ts();
    db.writer()
        .execute(move |conn| {
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM ventas", [], |r| r.get(0))?;
            if count == 0 {
                let uid: i64 = conn.query_row(
                    "SELECT id FROM usuarios ORDER BY id ASC LIMIT 1",
                    [],
                    |r| r.get(0),
                )?;
                conn.execute(
                    "INSERT INTO caja_turnos (usuario_id, abierto_ts, fondo_inicial_centavos, estado)
                     VALUES (?1, ?2, 0, 'ABIERTO')",
                    rusqlite::params![uid, now],
                )?;
                let turno_id = conn.last_insert_rowid();
                conn.execute(
                    "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                     VALUES ('bdd-ux-seed', ?1, ?2, 125050, ?3)",
                    rusqlite::params![turno_id, uid, now],
                )?;
            }
            Ok(())
        })
        .await
        .expect("sembrar venta de ejemplo");

    let app = world.build_app();
    let uris = [
        "/admin/panel",
        "/admin/alertas",
        "/admin/csv",
        "/admin/tokens",
        "/admin/codigos",
        "/admin/categorias",
    ];
    let mut views = Vec::new();
    for uri in uris {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .header(COOKIE, &cookie)
                    .header("Accept", "text/html")
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("response");
        assert_eq!(resp.status(), StatusCode::OK, "GET {uri} falló");
        let bytes = resp.into_body().collect().await.expect("body").to_bytes();
        let html = String::from_utf8_lossy(&bytes).to_string();
        if uri == "/admin/panel" {
            world.last_html = Some(html.clone());
        }
        views.push((uri.to_string(), html));
    }
    world.ux_views_html = views;
}

#[then("las plantillas omiten unidades internas como Mili-unidad, ctvs o Basis Points")]
fn then_templates_omit_internal_units(world: &mut ErpWorld) {
    let forbidden = ["Mili-unidad", "mili-u", "Basis Points", "ctvs"];
    for (uri, html) in &world.ux_views_html {
        for needle in forbidden {
            assert!(
                !html.to_lowercase().contains(&needle.to_lowercase()),
                "la vista {uri} contiene unidad interna prohibida '{needle}'"
            );
        }
    }
}

#[then("los scripts propios omiten unidades internas como Mili-unidad, ctvs o Basis Points")]
fn then_own_scripts_omit_internal_units(_world: &mut ErpWorld) {
    let forbidden = ["Mili-unidad", "mili-u", "Basis Points"];
    for entry in std::fs::read_dir("static").expect("leer static/") {
        let entry = entry.expect("entry");
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("js")
            && path.file_name().and_then(|n| n.to_str()) != Some("htmx.min.js")
        {
            let content = std::fs::read_to_string(&path).expect("leer script js");
            for needle in forbidden {
                assert!(
                    !content.to_lowercase().contains(&needle.to_lowercase()),
                    "el script {} contiene '{needle}'",
                    path.display()
                );
            }
            assert!(
                !content.contains(" ctvs") && !content.contains("`ctvs"),
                "el script {} expone 'ctvs'",
                path.display()
            );
        }
    }
}


