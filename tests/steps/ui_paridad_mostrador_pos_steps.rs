use crate::steps::ErpWorld;
use axum::body::Body;
use axum::http::header::{ACCEPT, CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::create_user;
use http_body_util::BodyExt;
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
    assert_eq!(
        resp.status(),
        StatusCode::OK,
        "/static/stitch.css debe responder 200 OK"
    );
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    String::from_utf8_lossy(&bytes).to_string()
}

fn extract_tag_slice<'a>(html: &'a str, open_needle: &str, close_tag: &str) -> &'a str {
    let start = html
        .find(open_needle)
        .unwrap_or_else(|| panic!("No se encontró '{open_needle}' en el HTML renderizado"));
    let end = html[start..]
        .find(close_tag)
        .map(|offset| start + offset + close_tag.len())
        .unwrap_or_else(|| panic!("No se encontró el cierre '{close_tag}' para '{open_needle}'"));
    &html[start..end]
}

fn extract_element_opening_tag<'a>(html: &'a str, id_needle: &str) -> &'a str {
    let id_pos = html
        .find(id_needle)
        .unwrap_or_else(|| panic!("No se encontró '{id_needle}' en el HTML renderizado"));
    let start = html[..id_pos]
        .rfind('<')
        .unwrap_or_else(|| panic!("No se encontró apertura '<' antes de '{id_needle}'"));
    let end = html[id_pos..]
        .find('>')
        .map(|offset| id_pos + offset + 1)
        .unwrap_or_else(|| panic!("No se encontró cierre '>' para '{id_needle}'"));
    &html[start..end]
}

#[then("la hoja de estilos Ledger compilada hace respetar el atributo hidden sobre banners flexibles")]
async fn css_respeta_hidden_en_banners_flexibles(world: &mut ErpWorld) {
    let css = fetch_stitch_css(world).await;
    let mut pos = 0;
    let mut found_important = false;
    while let Some(offset) = css[pos..].find("[hidden]") {
        let start = pos + offset;
        let block_end = css[start..]
            .find('}')
            .map(|o| start + o + 1)
            .expect("La regla [hidden] debe cerrarse");
        let block = &css[start..block_end];
        if block.contains("display:none !important") || block.contains("display: none !important") {
            found_important = true;
            break;
        }
        pos = block_end;
    }
    assert!(
        found_important,
        "static/stitch.css debe declarar una regla [hidden] con 'display: none !important'"
    );
}

#[then("la hoja de estilos Ledger compilada incluye estilos para los chips rápidos de efectivo")]
async fn css_incluye_cash_chip(world: &mut ErpWorld) {
    let css = fetch_stitch_css(world).await;
    assert!(
        css.contains(".cash-chip"),
        "static/stitch.css debe contener la clase .cash-chip"
    );
}

#[given("un operador autenticado con rol ADMIN en la sesión")]
async fn given_operador_admin_autenticado(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let username = "admin_pos_paridad";
    let password = "AdminPass#2026";
    create_user(&db, username, password, None, Role::Admin)
        .await
        .expect("crear usuario ADMIN");

    let app = world.build_app();
    let body = format!("username={username}&password={}", password.replace('#', "%23"));
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/login")
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .expect("request POST /login"),
        )
        .await
        .expect("response POST /login");

    let set_cookie = resp
        .headers()
        .get(SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .expect("SET_COOKIE tras login ADMIN")
        .to_string();
    let cookie_pair = set_cookie
        .split(';')
        .next()
        .expect("par cookie=valor")
        .to_string();

    world.authenticated_role = Some(Role::Admin);
    world.session_cookie = Some(cookie_pair);
}

#[when("abre la pantalla de Mostrador POS")]
async fn when_abre_mostrador_pos(world: &mut ErpWorld) {
    let cookie = world
        .session_cookie
        .clone()
        .expect("session_cookie debe estar presente");
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/pos/panel")
                .header(ACCEPT, "text/html")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request GET /pos/panel"),
        )
        .await
        .expect("response GET /pos/panel");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let html = String::from_utf8_lossy(&bytes).to_string();
    assert_eq!(status, StatusCode::OK, "GET /pos/panel debe responder 200 OK");
    world.last_http_status = Some(status);
    world.last_html = Some(html);
}

#[then("la barra lateral agrupa cada ícono junto a su etiqueta dejando el atajo a la derecha")]
fn sidebar_agrupa_icono_y_etiqueta(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let sidebar = extract_tag_slice(html, "<aside", "</aside>");
    assert!(
        sidebar.contains("shell-nav-link"),
        "La barra lateral debe contener enlaces .shell-nav-link"
    );
    let mut search_from = 0;
    let mut count = 0;
    while let Some(pos) = sidebar[search_from..].find("shell-nav-link") {
        let abs = search_from + pos;
        let anchor_start = sidebar[..abs].rfind("<a ").unwrap_or(abs);
        let anchor_end = sidebar[anchor_start..]
            .find("</a>")
            .map(|o| anchor_start + o + 4)
            .expect("Cierre </a> de .shell-nav-link");
        let link_html = &sidebar[anchor_start..anchor_end];
        if link_html.contains("<kbd") {
            let group_pos = link_html
                .find("flex items-center")
                .expect("Cada .shell-nav-link con <kbd> debe agrupar ícono+etiqueta en un contenedor flex");
            let svg_pos = link_html
                .find("<svg")
                .expect("Cada .shell-nav-link debe incluir un <svg> inline");
            let text_pos = link_html
                .find("sb-text")
                .expect("Cada .shell-nav-link debe incluir .sb-text");
            let kbd_pos = link_html.find("<kbd").expect("<kbd> presente");
            assert!(
                group_pos < svg_pos && svg_pos < text_pos && text_pos < kbd_pos,
                "Orden inválido en .shell-nav-link: grupo={group_pos}, svg={svg_pos}, sb-text={text_pos}, kbd={kbd_pos}"
            );
            count += 1;
        }
        search_from = anchor_end;
    }
    assert!(
        count >= 1,
        "Debe existir al menos un enlace .shell-nav-link agrupado con <kbd> en el sidebar"
    );
}

#[then("la barra superior exhibe utilidades con estilo pill")]
fn topbar_exhibe_pills(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let topbar = extract_tag_slice(html, "<header class=\"topbar", "</header>");
    let pill_count = topbar.matches("topbar-pill").count();
    assert!(
        pill_count >= 2,
        "La barra superior debe exhibir al menos 2 utilidades con clase .topbar-pill, encontrado: {pill_count}"
    );
}

#[then("la barra superior muestra el badge de Turno de Caja legible en Plano Nocturno")]
fn topbar_badge_turno_legible(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let topbar = extract_tag_slice(html, "<header class=\"topbar", "</header>");
    let badge = extract_tag_slice(topbar, "id=\"topbar-turno-badge\"", "</div>");
    assert!(
        badge.contains("role=\"status\""),
        "#topbar-turno-badge debe exponer role=\"status\""
    );
    let legible_dark = badge.contains("ledger-badge-success")
        || badge.contains("dark:text-dark-on-surface");
    assert!(
        legible_dark,
        "#topbar-turno-badge debe usar clase legible en Plano Nocturno: {badge}"
    );
    assert!(
        badge.contains("Turno #") || badge.contains("Sin turno abierto"),
        "#topbar-turno-badge debe mostrar el estado del turno: {badge}"
    );
}

#[then("el pie de la barra lateral muestra el botón ícono de cierre de sesión accesible")]
fn sidebar_footer_logout_accesible(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let sidebar = extract_tag_slice(html, "<aside", "</aside>");
    assert!(
        sidebar.contains("shell-footer"),
        "El pie del sidebar debe usar .shell-footer"
    );
    assert!(
        sidebar.contains("aria-label=\"Cerrar sesión\""),
        "El botón de cierre de sesión debe incluir aria-label=\"Cerrar sesión\""
    );
    let logout_form = extract_tag_slice(sidebar, "shell-logout-form", "</form>");
    assert!(
        logout_form.contains("<svg"),
        "El botón de cierre de sesión debe usar un ícono SVG inline"
    );
}

#[then("el banner de edición de Pedido POS permanece oculto inicialmente en el DOM")]
fn banner_edicion_oculto(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let open_tag = extract_element_opening_tag(html, "id=\"pos-editando-pedido-banner\"");
    assert!(
        open_tag.contains(" hidden") || open_tag.ends_with("hidden>"),
        "El banner #pos-editando-pedido-banner debe tener el atributo hidden inicialmente: {open_tag}"
    );
    assert!(
        html.contains("id=\"pos-guardar-pedido-btn\"")
            && html.contains("id=\"pos-liberar-pedido-btn\""),
        "El banner debe preservar #pos-guardar-pedido-btn y #pos-liberar-pedido-btn"
    );
}

#[then("el buscador rápido exhibe el ícono de escáner integrado junto al atajo F2 sin CDNs externos")]
fn buscador_icono_f2_sin_cdn(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let search = extract_tag_slice(html, "id=\"erp-busqueda-root\"", "</search>");
    assert!(
        search.contains("id=\"erp-busqueda-input\""),
        "El buscador debe incluir #erp-busqueda-input"
    );
    assert!(
        search.contains("<svg"),
        "El buscador debe incluir un ícono SVG inline de escáner"
    );
    assert!(
        search.contains("<kbd") && search.contains(">F2</kbd>"),
        "El buscador debe exhibir el badge <kbd>F2</kbd>"
    );
    assert!(
        !html.contains("fonts.googleapis.com")
            && !html.contains("fonts.gstatic.com")
            && !html.contains("cdn.tailwindcss.com"),
        "La vista no debe referenciar CDNs externos"
    );
}

#[then("el panel de cobro directo presenta los medios de pago en lista vertical limpia")]
fn panel_medios_pago_vertical(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let list_open = extract_element_opening_tag(html, "id=\"pos-medios-pago-list\"");
    assert!(
        list_open.contains("flex-col"),
        "#pos-medios-pago-list debe renderizarse como columna vertical (flex-col): {list_open}"
    );
    assert!(
        html.contains("pos-medio-option"),
        "El listado de medios de pago debe incluir .pos-medio-option"
    );
}

#[then("el panel de cobro directo ofrece los chips rápidos Exacto, $ 30k, $ 40k, $ 50k")]
fn panel_chips_rapidos(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let efectivo = extract_tag_slice(html, "id=\"pos-efectivo-wrap\"", "</div>");
    for label in ["Exacto", "$ 30k", "$ 40k", "$ 50k"] {
        assert!(
            efectivo.contains(label),
            "Falta el chip rápido '{label}' en #pos-efectivo-wrap"
        );
    }
    for attr in [
        "data-cash-exact=\"1\"",
        "data-cash-amt=\"30000\"",
        "data-cash-amt=\"40000\"",
        "data-cash-amt=\"50000\"",
        "cash-chip",
    ] {
        assert!(
            efectivo.contains(attr),
            "Falta el atributo/clase '{attr}' en #pos-efectivo-wrap"
        );
    }
}

#[then("la acción Confirmar Cobro ocupa todo el ancho del panel derecho")]
fn cta_confirmar_cobro_full_width(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let open_tag = extract_element_opening_tag(html, "id=\"pos-cobrar-directo-btn\"");
    assert!(
        open_tag.contains("w-full"),
        "#pos-cobrar-directo-btn debe incluir la clase w-full: {open_tag}"
    );
    assert!(
        html.contains("Confirmar Cobro (F4)"),
        "Debe existir el texto 'Confirmar Cobro (F4)'"
    );
}

#[then("la acción Enviar a Cola POS ocupa todo el ancho del panel derecho")]
fn cta_enviar_cola_full_width(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let open_tag = extract_element_opening_tag(html, "id=\"pos-submit-btn\"");
    assert!(
        open_tag.contains("w-full"),
        "#pos-submit-btn debe incluir la clase w-full: {open_tag}"
    );
    assert!(
        html.contains("Enviar a Cola POS (F6)"),
        "Debe existir el texto 'Enviar a Cola POS (F6)'"
    );
}
