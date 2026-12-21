use axum::body::Body;
use axum::http::header::{ACCEPT, CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{then, when};
use http_body_util::BodyExt;
use tower::ServiceExt;

use super::ErpWorld;

async fn send_html_get(
    world: &mut ErpWorld,
    uri: &str,
    cookie: &str,
) -> (StatusCode, String) {
    let app = world.build_app();
    let res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .header(ACCEPT, "text/html")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request GET HTML"),
        )
        .await
        .expect("response GET HTML");
    let status = res.status();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_string();
    world.last_http_status = Some(status);
    world.last_html = Some(html.clone());
    (status, html)
}

#[when(expr = "el usuario de caja solicita la pantalla operativa {string}")]
async fn when_caja_requests_operational_screen(world: &mut ErpWorld, ruta: String) {
    let cookie = world
        .caja_cookie
        .clone()
        .or_else(|| world.session_cookie.clone())
        .expect("caja_cookie o session_cookie");
    let (status, _) = send_html_get(world, &ruta, &cookie).await;
    assert_eq!(status, StatusCode::OK, "Ruta operativa {ruta} devolvió {status}");
}

#[then("la barra lateral de caja expone el enlace de regreso a la Consola Admin")]
fn then_caja_sidebar_exposes_admin_back_link(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let sidebar_start = html
        .find("<aside")
        .expect("La vista debe renderizar una barra lateral <aside>");
    let sidebar_end = html[sidebar_start..]
        .find("</aside>")
        .map(|i| sidebar_start + i)
        .expect("La barra lateral <aside> debe cerrarse");
    let sidebar = &html[sidebar_start..sidebar_end];
    assert!(
        sidebar.contains(r#"href="/admin/panel""#),
        "La barra lateral de caja para ADMIN debe enlazar a /admin/panel"
    );
    assert!(
        sidebar.contains("Consola Admin"),
        "La barra lateral de caja para ADMIN debe incluir la etiqueta 'Consola Admin'"
    );
}

#[then("la barra lateral de caja omite el enlace de regreso a la Consola Admin")]
fn then_caja_sidebar_omits_admin_back_link(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        !html.contains("Volver a Consola Admin"),
        "CAJA no debe visualizar el enlace 'Volver a Consola Admin'"
    );
    assert!(
        !html.contains(r#"href="/admin/panel""#),
        "CAJA no debe visualizar enlaces hacia /admin/panel"
    );
    assert!(
        !html.contains("/admin/"),
        "CAJA no debe visualizar ninguna ruta /admin/"
    );
}

#[then("la vista utiliza el layout administrativo Ledger sin plantilla legacy")]
fn then_view_uses_admin_ledger_layout_without_legacy(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"id="app-shell""#),
        "Falta #app-shell del layout administrativo"
    );
    assert!(
        html.contains("Consola Gerencial"),
        "Falta sección 'Consola Gerencial' de layouts/admin.html"
    );
    assert!(
        html.contains("bg-light-surface dark:bg-dark-surface"),
        "Faltan superficies Ledger en <body>"
    );
    assert!(
        html.contains("bg-light-surface-container-low dark:bg-dark-surface-container-low"),
        "Falta superficie tonal Ledger en la barra lateral administrativa"
    );
    assert!(
        html.contains(r#"hx-get="/caja/turno-badge""#),
        "Falta badge de turno de layouts/admin.html"
    );
    assert!(
        html.contains(r#"class="anim-enter""#),
        "Falta contenedor anim-enter de layouts/admin.html"
    );
    assert!(
        !html.contains("Consultá el estado haciendo clic en Estado /health."),
        "Se detectó marcador legacy de templates/base.html"
    );
}

#[when("el administrador consulta el arqueo administrativo de un Turno de Caja")]
async fn when_admin_requests_turno_arqueo(world: &mut ErpWorld) {
    let tid = if let Some(existing) = world.turno_id {
        existing
    } else {
        let db = world.db.as_ref().expect("Database abierta");
        let created: i64 = db
            .writer()
            .execute(|conn| {
                let uid: i64 = conn.query_row(
                    "SELECT id FROM usuarios ORDER BY id DESC LIMIT 1",
                    [],
                    |r| r.get(0),
                )?;
                conn.execute(
                    "INSERT INTO caja_turnos (
                        usuario_id, estado, fondo_inicial_centavos,
                        conteo_fisico_centavos, saldo_teorico_centavos, diferencia_centavos,
                        abierto_ts, cerrado_ts
                     ) VALUES (?1, 'CERRADO', 10000, 9800, 10000, -200, 1700000000, 1700003600)",
                    [uid],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .expect("crear turno cerrado para arqueo admin");
        world.turno_id = Some(created);
        created
    };
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let uri = format!("/admin/caja/turnos/{tid}/arqueo");
    let (status, _) = send_html_get(world, &uri, &cookie).await;
    assert_eq!(status, StatusCode::OK, "GET {uri} devolvió {status}");
}

#[then("la vista operativa aplica el diseño tonal Mini-ERP Ledger")]
fn then_operational_view_applies_ledger_tonal_design(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains("dark:bg-dark-surface-container"),
        "Faltan utilidades tonales de Plano Nocturno (dark:bg-dark-surface-container*)"
    );
    assert!(
        html.contains("bg-light-surface-container"),
        "Faltan utilidades tonales de Papel Técnico (bg-light-surface-container*)"
    );
    assert!(
        html.contains("tabular-nums"),
        "Falta tipografía numérica tabular-nums"
    );
}

#[then("la hoja de estilos Ledger compilada incluye utilidades completas de Plano Nocturno y Papel Técnico")]
async fn then_stitch_css_includes_full_tonal_utilities(world: &mut ErpWorld) {
    let app = world.build_app();
    let res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/static/stitch.css")
                .body(Body::empty())
                .expect("request /static/stitch.css"),
        )
        .await
        .expect("response /static/stitch.css");
    assert_eq!(res.status(), StatusCode::OK);
    let ct = res
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/css"), "Content-Type inesperado: {ct}");
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    assert!(
        bytes.len() > 10_000,
        "static/stitch.css parece ser un stub ({} bytes); debe contener utilidades Tailwind compiladas (> 10 KB)",
        bytes.len()
    );
    let css_lower = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
    for token in [
        // Plano Nocturno
        "#081425",
        "#040e1f",
        "#111c2d",
        "#152031",
        "#3a485c",
        "#b4c5ff",
        "#93ccff",
        // Papel Técnico
        "#fff8f5",
        "#ffffff",
        "#760009",
        "#1d4ed8",
        // Utilidades clave
        "surface-container",
        "tabular-nums",
        ".dark",
    ] {
        assert!(
            css_lower.contains(token),
            "Falta token/utilidad '{token}' en static/stitch.css compilado"
        );
    }
}

#[then("la hoja de estilos base no pisa las superficies tonales de Plano Nocturno ni Papel Técnico")]
fn then_base_css_does_not_override_ledger_surfaces(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    let lower = css.to_ascii_lowercase();
    assert!(
        lower.contains("@layer reset, tokens, base, layout, components, utilities;"),
        "static/app.css debe declarar capas de cascada explícitas"
    );
    assert!(
        !lower.contains("color-mix(in oklch"),
        "static/app.css no debe contener color-mix(in oklch)"
    );
    assert!(
        lower.contains("@media print"),
        "static/app.css debe preservar reglas @media print"
    );
    assert!(
        lower.contains("@supports not"),
        "static/app.css debe preservar fallbacks @supports not"
    );
    for line in lower.lines() {
        if line.contains("!important")
            && (line.contains("background")
                || line.contains("surface-container")
                || line.contains("bg-light-surface")
                || line.contains("bg-dark-surface"))
        {
            panic!(
                "static/app.css no debe usar !important para pisar superficies tonales: {}",
                line.trim()
            );
        }
    }
}
