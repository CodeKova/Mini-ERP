use crate::steps::ErpWorld;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use cucumber::{then, when};
use http_body_util::BodyExt;
use std::path::Path;
use tower::ServiceExt;

async fn fetch_stitch_css(world: &mut ErpWorld) -> String {
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/static/stitch.css")
                .body(Body::empty())
                .expect("request /static/stitch.css"),
        )
        .await
        .expect("response /static/stitch.css");
    assert_eq!(resp.status(), StatusCode::OK, "/static/stitch.css debe responder 200 OK");
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    String::from_utf8_lossy(&bytes).to_string()
}

#[then("la hoja de estilos Ledger compilada preserva los estilos de botón principal y variantes")]
async fn css_preserva_botones(world: &mut ErpWorld) {
    let css = fetch_stitch_css(world).await;
    for needle in [
        ".btn",
        ".btn--cobalt",
        ".btn--emerald",
        ".btn--amber",
        ".btn--coral",
        ".btn--secondary",
        ".btn--ghost",
        ".btn--sm",
    ] {
        assert!(
            css.contains(needle),
            "static/stitch.css debe contener la clase global {needle}"
        );
    }
}

#[then("la hoja de estilos Ledger compilada incluye estilos de pill para topbar y badges con contraste legible")]
async fn css_incluye_pills_y_badges(world: &mut ErpWorld) {
    let css = fetch_stitch_css(world).await;
    for needle in [
        ".ledger-pill",
        ".topbar-pill",
        ".ledger-badge-success",
        ".dark .ledger-badge-success",
        ".pwd-toggle-inset",
    ] {
        assert!(
            css.contains(needle),
            "static/stitch.css debe contener la regla {needle}"
        );
    }
}

#[when("un operador abre la pantalla pública de acceso al sistema")]
async fn abrir_pantalla_login(world: &mut ErpWorld) {
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/login")
                .body(Body::empty())
                .expect("request /login"),
        )
        .await
        .expect("response /login");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_string();
    assert_eq!(status, StatusCode::OK, "/login debe responder 200 OK");
    world.last_http_status = Some(status);
    world.last_html = Some(html);
}

#[then("la pantalla de acceso presenta una tarjeta única centrada con el título Iniciar sesión")]
async fn login_tarjeta_unica(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    assert!(html.contains("id=\"login-card\""), "Debe existir la tarjeta #login-card");
    assert!(html.contains("max-w-md"), "La tarjeta debe estar centrada con max-w-md");
    assert!(html.contains("Iniciar sesión"), "Debe mostrar el título Iniciar sesión");
    assert!(!html.contains("lg:grid-cols-12"), "No debe mantener el split de 2 tarjetas");
}

#[then("la pantalla de acceso muestra los campos Usuario o legajo y Contraseña o PIN con indicación de sesión local")]
async fn login_campos_y_hints(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    assert!(html.contains("Usuario o legajo"), "Falta label Usuario o legajo");
    assert!(html.contains("Contraseña o PIN"), "Falta label Contraseña o PIN");
    assert!(html.contains("Sesión local 12h"), "Falta hint Sesión local 12h");
    assert!(html.contains("Ingresar al sistema"), "Falta CTA Ingresar al sistema");
}

#[then("la pantalla de acceso incluye el control de visibilidad integrado en el campo de contraseña")]
async fn login_toggle_integrado(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    assert!(html.contains("data-password-toggle=\"password\""));
    assert!(html.contains("pwd-toggle-inset"));
    assert!(html.contains("data-eye-open"));
}

#[then("la pantalla de acceso no precarga credenciales de ningún usuario")]
async fn login_sin_precarga(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    for forbidden in ["l.gomez", "m.benitez", "caja2026", "admin2026", "Paridad-Visual-1920"] {
        assert!(
            !html.contains(forbidden),
            "/login no debe precargar ni mencionar credenciales ({forbidden})"
        );
    }
    assert!(
        !html.contains("value=\""),
        "/login no debe precargar atributos value en inputs"
    );
}

#[then("la pantalla de acceso omite referencias a CDNs externos")]
async fn login_sin_cdns(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    for cdn in [
        "cdn.tailwindcss.com",
        "fonts.googleapis.com",
        "fonts.gstatic.com",
        "unpkg.com",
        "jsdelivr.net",
    ] {
        assert!(!html.contains(cdn), "/login no debe referenciar CDN externo: {cdn}");
    }
}

#[then("la barra superior incluye indicador de salud local y selector de tema Plano Nocturno")]
async fn login_topbar_utilidades(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    assert!(html.contains("/health 200 OK · WAL"), "Falta indicador /health");
    assert!(html.contains("id=\"theme-toggle\""), "Falta botón #theme-toggle");
    assert!(html.contains("Plano Nocturno"), "Falta label Plano Nocturno");
}

#[then("el pie de página muestra la información de persistencia y respaldo en dos extremos")]
async fn login_footer_extremos(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    assert!(html.contains("SQLite WAL · Aritmética exacta i64"));
    assert!(html.contains("Respaldo 3-2-1 activo"));
    assert!(html.contains("justify-between"));
}

#[when("un desarrollador inspecciona la herramienta compartida de verificación visual")]
async fn inspeccionar_herramienta_visual(_world: &mut ErpWorld) {}

#[then("existen los scripts de entorno aislado, captura, paridad HTML y auditoría forense agy")]
async fn existen_scripts_visuales(_world: &mut ErpWorld) {
    for rel in [
        "scripts/visual/preparar-entorno.ps1",
        "scripts/visual/capture-ui.mjs",
        "scripts/visual/paridad-html.mjs",
        "scripts/visual/comparar-agy.ps1",
    ] {
        assert!(Path::new(rel).exists(), "Falta el script compartido {rel}");
    }
}

#[then("la configuración de paquetes incluye playwright-core como dependencia de desarrollo")]
async fn package_incluye_playwright(_world: &mut ErpWorld) {
    let raw = std::fs::read_to_string("package.json").expect("leer package.json");
    let json: serde_json::Value = serde_json::from_str(&raw).expect("parsear package.json");
    assert!(
        json["devDependencies"]["playwright-core"].is_string(),
        "package.json debe declarar playwright-core en devDependencies"
    );
}
