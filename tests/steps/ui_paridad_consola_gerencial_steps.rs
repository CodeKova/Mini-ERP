use crate::steps::ErpWorld;
use axum::body::Body;
use axum::http::header::COOKIE;
use axum::http::{Method, Request, StatusCode};
use cucumber::{then, when};
use http_body_util::BodyExt;
use tower::ServiceExt;

async fn fetch_stitch_css(world: &ErpWorld) -> String {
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
        .unwrap_or_else(|| panic!("No se encontró cierre '{close_tag}' tras '{open_needle}'"));
    &html[start..end]
}

#[then("la barra lateral agrupa los módulos en secciones ADMINISTRACIÓN, OPERACIÓN")]
fn sidebar_agrupa_secciones(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    let aside = extract_tag_slice(html, "<aside", "</aside>");
    assert!(
        aside.contains("sb-section-label"),
        "La barra lateral debe usar etiquetas de sección .sb-section-label"
    );
    let idx_admin = aside
        .find("ADMINISTRACIÓN")
        .expect("Falta la sección ADMINISTRACIÓN en la barra lateral");
    let idx_op = aside
        .find("OPERACIÓN")
        .expect("Falta la sección OPERACIÓN en la barra lateral");
    assert!(
        idx_admin < idx_op,
        "La sección ADMINISTRACIÓN debe preceder a OPERACIÓN en la barra lateral"
    );
}

#[then("la barra lateral mantiene los enlaces alineados a la izquierda")]
async fn sidebar_enlaces_izquierda(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    let aside = extract_tag_slice(html, "<aside", "</aside>");
    assert!(
        aside.contains("class=\"shell-nav-link\""),
        "Los enlaces del sidebar deben usar la clase .shell-nav-link"
    );

    let css = fetch_stitch_css(world).await;
    let nav_idx = css
        .find(".shell-nav-link")
        .expect("static/stitch.css debe contener la regla .shell-nav-link");
    let block_end = css[nav_idx..]
        .find('}')
        .map(|offset| nav_idx + offset)
        .expect("La regla .shell-nav-link debe cerrarse");
    let block = &css[nav_idx..block_end];
    assert!(
        block.contains("justify-content: flex-start"),
        "La regla .shell-nav-link debe fijar justify-content: flex-start, encontrado:\n{block}"
    );
    assert!(
        block.contains("text-align: left"),
        "La regla .shell-nav-link debe fijar text-align: left, encontrado:\n{block}"
    );
}

#[then("la barra superior aplica estilo pill a las utilidades")]
fn topbar_estilo_pill(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    let topbar = extract_tag_slice(html, "<header class=\"topbar", "</header>");
    for btn_id in ["btn-health-pop", "btn-shortcuts-pop", "btn-theme"] {
        assert!(
            topbar.contains(&format!("id=\"{btn_id}\"")),
            "Falta botón #{btn_id} en la barra superior"
        );
    }
    let pill_count = topbar.matches("topbar-pill").count();
    assert!(
        pill_count >= 3,
        "Las 3 utilidades de la barra superior deben aplicar .topbar-pill (encontradas: {pill_count})"
    );
}

#[then("la barra superior exhibe contraste legible en el estado del turno")]
async fn topbar_contraste_turno(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    let topbar = extract_tag_slice(html, "<header class=\"topbar", "</header>");
    let badge_start = topbar
        .find("id=\"topbar-turno-badge\"")
        .expect("Falta #topbar-turno-badge en la barra superior");
    let badge_end = topbar[badge_start..]
        .find("</div>")
        .map(|offset| badge_start + offset)
        .expect("El badge #topbar-turno-badge debe cerrarse");
    let badge = &topbar[badge_start..badge_end];
    assert!(
        badge.contains("ledger-badge-success") || badge.contains("ledger-badge-neutral"),
        "El estado del turno debe usar .ledger-badge-success o .ledger-badge-neutral"
    );

    let css = fetch_stitch_css(world).await;
    assert!(
        css.contains(".ledger-badge-success"),
        "static/stitch.css debe contener .ledger-badge-success"
    );
    assert!(
        css.contains(".dark .ledger-badge-success")
            || css.contains(".ledger-badge-success:is(.dark *)"),
        "static/stitch.css debe contener variante dark para .ledger-badge-success"
    );
}

#[then("la pantalla de Consola Gerencial omite referencias a CDNs externos")]
fn consola_gerencial_sin_cdns(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    for cdn in [
        "cdn.tailwindcss.com",
        "fonts.googleapis.com",
        "fonts.gstatic.com",
        "unpkg.com",
        "jsdelivr.net",
    ] {
        assert!(
            !html.contains(cdn),
            "/admin/panel no debe referenciar CDN externo: {cdn}"
        );
    }
}

#[then("el panel gerencial exhibe los seis indicadores con badges tonales")]
fn panel_seis_kpis_con_badges(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    let kpi_count = html.matches("class=\"ledger-kpi").count();
    assert_eq!(
        kpi_count, 6,
        "El panel gerencial debe exhibir exactamente 6 tarjetas .ledger-kpi (encontradas: {kpi_count})"
    );
    for titulo in [
        "Ventas devengadas",
        "Dinero real percibido",
        "Transferencias (",
        "Margen bruto estimado",
        "Deuda CC a cobrar",
        "Deuda a proveedores",
    ] {
        assert!(
            html.contains(titulo),
            "Falta tarjeta KPI '{titulo}' en el panel gerencial"
        );
    }
    for badge_cls in [
        "ledger-badge-neutral",
        "ledger-badge-success",
        "ledger-badge-warning",
        "ledger-badge-info",
        "ledger-badge-error",
    ] {
        assert!(
            html.contains(badge_cls),
            "Falta badge tonal '{badge_cls}' en los KPIs del panel gerencial"
        );
    }
    assert!(
        html.contains("tabular-nums"),
        "Los KPIs deben aplicar tabular-nums"
    );
}

#[then("el panel gerencial muestra la tabla de Conciliación por medio de pago con acción Exportar CSV")]
fn panel_tabla_conciliacion_y_csv(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    assert!(
        html.contains("Conciliación por medio de pago"),
        "Falta título 'Conciliación por medio de pago'"
    );
    assert!(
        html.contains("Exportar CSV"),
        "Falta acción 'Exportar CSV'"
    );
    assert!(
        html.contains("href=\"/admin/panel/exportar-csv?periodo="),
        "El enlace Exportar CSV debe apuntar a /admin/panel/exportar-csv?periodo=..."
    );
    for col in ["MEDIO DE PAGO", "OPS.", "ESTADO", "MONTO ($)"] {
        assert!(
            html.contains(col),
            "Falta encabezado de columna '{col}' en Conciliación por medio de pago"
        );
    }
}

#[then("el panel gerencial muestra la tarjeta de Alertas accionables con enlace Ver todas")]
fn panel_tarjeta_alertas_accionables(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    assert!(
        html.contains("Alertas accionables"),
        "Falta tarjeta 'Alertas accionables'"
    );
    assert!(
        html.contains("Ver todas"),
        "Falta enlace 'Ver todas' en Alertas accionables"
    );
    assert!(
        html.contains("href=\"/admin/alertas\""),
        "El enlace 'Ver todas' debe apuntar a /admin/alertas"
    );
}

#[then("el panel gerencial muestra la tarjeta de Respaldo 3-2-1 (GFS)")]
fn panel_tarjeta_respaldo_321(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html debe existir");
    assert!(
        html.contains("Respaldo 3-2-1 (GFS)"),
        "Falta tarjeta 'Respaldo 3-2-1 (GFS)'"
    );
    assert!(
        html.contains("VACUUM INTO"),
        "La tarjeta de Respaldo 3-2-1 debe informar el método VACUUM INTO"
    );
}

#[when(expr = "el administrador solicita exportar el CSV de conciliación para el período {string}")]
async fn admin_solicita_exportar_csv(world: &mut ErpWorld, periodo: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let app = world.build_app();
    let uri = format!("/admin/panel/exportar-csv?periodo={periodo}");
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(&uri)
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request exportar CSV"),
        )
        .await
        .expect("response exportar CSV");
    let status = resp.status();
    let bytes = resp.into_body().collect().await.expect("body").to_bytes();
    let body = String::from_utf8_lossy(&bytes).to_string();
    world.last_http_status = Some(status);
    world.csv_last_status = Some(status);
    world.last_html = Some(body);
}

#[then("la respuesta HTTP de exportación CSV devuelve estado OK")]
fn respuesta_csv_ok(world: &mut ErpWorld) {
    assert_eq!(
        world.csv_last_status,
        Some(StatusCode::OK),
        "GET /admin/panel/exportar-csv debe devolver 200 OK"
    );
    assert_eq!(
        world.last_http_status,
        Some(StatusCode::OK),
        "last_http_status debe ser 200 OK"
    );
}

#[then("el cuerpo CSV incluye los encabezados de conciliación")]
fn cuerpo_csv_encabezados(world: &mut ErpWorld) {
    let body = world.last_html.as_deref().expect("cuerpo CSV debe existir");
    let first_line = body.lines().next().unwrap_or("");
    assert_eq!(
        first_line,
        "medio_de_pago,operaciones,estado,monto_centavos,monto_ars",
        "Encabezados CSV inesperados: {first_line}"
    );
}
