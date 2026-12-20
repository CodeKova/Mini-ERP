use axum::body::Body;
use axum::http::header::{ACCEPT, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{then, when};
use http_body_util::BodyExt;
use tower::ServiceExt;

use super::ErpWorld;

const ADMIN_EXCLUSIVE_ROUTES: [&str; 14] = [
    "/admin/panel",
    "/admin/alertas",
    "/admin/inventario",
    "/admin/compras",
    "/admin/proveedores",
    "/admin/remarcador",
    "/admin/codigos",
    "/admin/categorias",
    "/admin/csv",
    "/admin/medios-pago",
    "/admin/pedidos-papelera",
    "/admin/backups",
    "/admin/tokens",
    "/admin/sistema",
];

const ADMIN_SIDEBAR_ROUTES: [&str; 16] = [
    "/admin/panel",
    "/admin/alertas",
    "/admin/inventario",
    "/admin/compras",
    "/admin/proveedores",
    "/admin/remarcador",
    "/admin/codigos",
    "/admin/categorias",
    "/admin/csv",
    "/admin/medios-pago",
    "/admin/pedidos-papelera",
    "/admin/backups",
    "/admin/tokens",
    "/admin/sistema",
    "/caja/panel",
    "/pos/panel",
];

const CAJA_SIDEBAR_ROUTES: [&str; 5] = [
    "/caja/panel",
    "/pos/panel",
    "/caja/clientes",
    "/caja/cuentas-corrientes",
    "/caja/devoluciones",
];

const FORBIDDEN_CDNS: [&str; 5] = [
    "cdn.tailwindcss.com",
    "fonts.googleapis.com",
    "fonts.gstatic.com",
    "unpkg.com",
    "cdn.jsdelivr.net",
];

fn cookie_admin(world: &ErpWorld) -> String {
    world
        .session_cookie
        .clone()
        .expect("cookie de sesión ADMIN requerida")
}

fn cookie_caja(world: &ErpWorld) -> String {
    world
        .caja_cookie
        .clone()
        .or_else(|| world.session_cookie.clone())
        .expect("cookie de sesión CAJA requerida")
}

async fn send_get(world: &ErpWorld, uri: &str, cookie: &str) -> (StatusCode, String) {
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .header(ACCEPT, "text/html")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request GET"),
        )
        .await
        .expect("response GET");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_string();
    (status, html)
}

#[then("la pantalla administrativa preserva el formulario de vista previa del remarcador")]
fn then_remarcador_preserves_preview_form(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"hx-post="/admin/remarcador/preview""#),
        "Falta formulario hx-post=/admin/remarcador/preview"
    );
    assert!(
        html.contains(r#"id="dlg-confirmar-remarcador""#),
        "Falta diálogo de confirmación del remarcador"
    );
    assert!(
        !html.contains("parseFloat("),
        "Remarcador no debe contener parseFloat("
    );
}

#[then("la pantalla administrativa preserva el filtro de códigos en tiempo real")]
fn then_codigos_preserves_realtime_filter(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"id="admin-codigos-filtro""#),
        "Falta input de filtro en tiempo real #admin-codigos-filtro"
    );
    assert!(
        html.contains("/static/catalogo-admin.js"),
        "Falta script /static/catalogo-admin.js"
    );
}

#[then("la pantalla administrativa preserva el alta rápida de productos")]
fn then_codigos_preserves_quick_product_dialog(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"id="dlg-alta-producto""#),
        "Falta diálogo #dlg-alta-producto"
    );
    assert!(
        html.contains(r#"hx-post="/admin/productos""#),
        "Falta formulario hx-post=/admin/productos"
    );
    assert!(
        html.contains(r#"id="dlg-editar-producto""#),
        "Falta diálogo #dlg-editar-producto"
    );
    assert!(
        html.contains(r#"id="dlg-editar-codigo""#),
        "Falta diálogo #dlg-editar-codigo"
    );
    assert!(
        html.contains(r#"id="dlg-eliminar-codigo""#),
        "Falta diálogo #dlg-eliminar-codigo"
    );
}

#[then("la pantalla administrativa preserva la gestión de medios de pago")]
fn then_medios_pago_preserves_management(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"hx-post="/admin/medios-pago""#),
        "Falta formulario hx-post=/admin/medios-pago"
    );
    assert!(
        html.contains(r#"id="medios-pago-tbody""#),
        "Falta tabla #medios-pago-tbody"
    );
}

#[then("la pantalla administrativa preserva el aviso legal de recargos")]
fn then_medios_pago_preserves_legal_notice(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains("Ley 25.065"),
        "Falta aviso legal Ley 25.065 en /admin/medios-pago"
    );
}

#[then("la pantalla administrativa preserva el disparo manual de backup 3-2-1")]
fn then_backups_preserves_manual_trigger(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"action="/admin/backups/ejecutar""#),
        "Falta acción POST /admin/backups/ejecutar"
    );
    assert!(
        html.contains(r#"id="dlg-ejecutar-backup""#),
        "Falta diálogo #dlg-ejecutar-backup"
    );
}

#[then("la pantalla administrativa preserva la gestión de operadores CAJA")]
fn then_sistema_preserves_caja_users_management(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"id="dlg-crear-caja""#),
        "Falta diálogo #dlg-crear-caja"
    );
    assert!(
        html.contains(r#"id="dlg-estado-caja""#),
        "Falta diálogo #dlg-estado-caja"
    );
    assert!(
        html.contains(r#"id="dlg-reset-password-caja""#),
        "Falta diálogo #dlg-reset-password-caja"
    );
    assert!(
        html.contains(r#"id="dlg-revocar-sesion""#),
        "Falta diálogo #dlg-revocar-sesion"
    );
}

#[then("la pantalla administrativa preserva la rotación de PIN Supervisor")]
fn then_sistema_preserves_pin_rotation(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"id="dlg-rotar-pin""#),
        "Falta diálogo #dlg-rotar-pin"
    );
    assert!(
        html.contains(r#"hx-post="/admin/sistema/pin-supervisor""#),
        "Falta formulario hx-post=/admin/sistema/pin-supervisor"
    );
}

#[when("el administrador recorre todas las rutas del sidebar administrativo")]
async fn when_admin_walks_all_sidebar_routes(world: &mut ErpWorld) {
    let cookie = cookie_admin(world);
    world.ux_views_html.clear();
    world.rbac_admin_statuses.clear();
    for ruta in ADMIN_SIDEBAR_ROUTES {
        let (status, html) = send_get(world, ruta, &cookie).await;
        world.rbac_admin_statuses.push(status);
        world.ux_views_html.push((ruta.to_string(), html));
    }
}

#[when("el usuario de caja recorre todas las rutas exclusivas del sidebar administrativo")]
async fn when_caja_walks_exclusive_admin_routes(world: &mut ErpWorld) {
    let cookie = cookie_caja(world);
    world.rbac_admin_statuses.clear();
    world.ux_views_html.clear();
    for ruta in ADMIN_EXCLUSIVE_ROUTES {
        let (status, html) = send_get(world, ruta, &cookie).await;
        world.rbac_admin_statuses.push(status);
        world.ux_views_html.push((ruta.to_string(), html));
    }
}

#[when("el usuario de caja recorre todas las rutas del sidebar de caja")]
async fn when_caja_walks_all_sidebar_routes(world: &mut ErpWorld) {
    let cookie = cookie_caja(world);
    world.ux_views_html.clear();
    world.rbac_admin_statuses.clear();
    for ruta in CAJA_SIDEBAR_ROUTES {
        let (status, html) = send_get(world, ruta, &cookie).await;
        world.rbac_admin_statuses.push(status);
        world.ux_views_html.push((ruta.to_string(), html));
    }
}

#[then("todas las rutas recorridas responden 200 OK con tema dual")]
fn then_all_walked_routes_ok_with_dual_theme(world: &mut ErpWorld) {
    assert!(
        !world.ux_views_html.is_empty(),
        "No se recorrieron rutas"
    );
    for ((ruta, html), status) in world
        .ux_views_html
        .iter()
        .zip(world.rbac_admin_statuses.iter())
    {
        assert_eq!(*status, StatusCode::OK, "ruta={ruta} respondió {status}");
        assert!(
            html.contains(r#"id="btn-theme""#) || html.contains(r#"id="theme-toggle""#),
            "ruta={ruta} no expone selector de tema (#btn-theme o #theme-toggle)"
        );
        assert!(
            html.contains("data-theme-toggle"),
            "ruta={ruta} no expone data-theme-toggle"
        );
    }
}

#[then("todas las rutas recorridas exponen el control de salud")]
fn then_all_walked_routes_expose_health(world: &mut ErpWorld) {
    assert!(
        !world.ux_views_html.is_empty(),
        "No se recorrieron rutas"
    );
    for (ruta, html) in &world.ux_views_html {
        assert!(
            html.contains(r#"hx-get="/health""#),
            "ruta={ruta} no expone hx-get=\"/health\""
        );
    }
}

#[then("todas las rutas recorridas omiten CDNs externos")]
fn then_all_walked_routes_omit_cdns(world: &mut ErpWorld) {
    assert!(
        !world.ux_views_html.is_empty(),
        "No se recorrieron rutas"
    );
    for (ruta, html) in &world.ux_views_html {
        let lower = html.to_ascii_lowercase();
        for cdn in FORBIDDEN_CDNS {
            assert!(
                !lower.contains(cdn),
                "ruta={ruta} contiene CDN externo prohibido: {cdn}"
            );
        }
    }
}

#[then("todas las rutas exclusivas administrativas deniegan acceso por RBAC")]
fn then_all_exclusive_admin_routes_denied(world: &mut ErpWorld) {
    assert_eq!(
        world.rbac_admin_statuses.len(),
        ADMIN_EXCLUSIVE_ROUTES.len(),
        "Cantidad de rutas exclusivas ADMIN no coincide"
    );
    for ((ruta, _), status) in world
        .ux_views_html
        .iter()
        .zip(world.rbac_admin_statuses.iter())
    {
        assert!(
            *status == StatusCode::FORBIDDEN
                || *status == StatusCode::SEE_OTHER
                || *status == StatusCode::FOUND,
            "ruta={ruta} debe denegar acceso a CAJA por RBAC, respondió {status}"
        );
    }
}
