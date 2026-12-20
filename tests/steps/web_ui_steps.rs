use axum::body::Body;
use axum::http::header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE, COOKIE, SET_COOKIE};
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
    let mut builder = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header(ACCEPT, "text/html");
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
    let role = world.authenticated_role.unwrap_or(Role::Caja);
    let uri = match role {
        Role::Admin => "/admin/panel",
        Role::Caja => "/caja/panel",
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
        "Alertas" | "Alertas Operativas" => "/admin/alertas",
        "Códigos" => "/admin/codigos",
        "Medios de Pago" => "/admin/medios-pago",
        "Sistema" => "/admin/sistema",
        "Compras y Precios" => "/admin/compras",
        "Proveedores" => "/admin/proveedores",
        "Mostrador POS" => "/pos/panel",
        "Panel de Caja" => "/caja/panel",
        "Cuentas Corrientes" => "/caja/cuentas-corrientes",
        "Devoluciones y Cambios" => "/caja/devoluciones",
        "Remarcador Masivo" => "/admin/remarcador",
        "Puente CSV" => "/admin/csv",
        other => panic!("vista desconocida: {other}"),
    };
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (status, _) = request_html(world, uri, Some(&cookie), false).await;
    assert_eq!(status, StatusCode::OK);
}

#[when("el administrador consulta el comparador HTMX del producto")]
async fn when_admin_queries_htmx_comparador(world: &mut ErpWorld) {
    let prod_id = world.producto_id.expect("producto_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let uri = format!("/admin/productos/{prod_id}/comparador");
    let (status, _) = request_html(world, &uri, Some(&cookie), true).await;
    assert_eq!(status, StatusCode::OK);
}

#[then("el fragmento del comparador muestra la tabla Blueprint ordenada con Beta primero")]
fn then_comparador_fragment_shows_beta_first(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("table-wrap"), "Falta .table-wrap en fragmento");
    assert!(html.contains("tech-table"), "Falta .tech-table en fragmento");
    assert!(
        html.contains(r#"scope="col""#),
        "Falta scope=\"col\" en fragmento"
    );
    assert!(html.contains("num"), "Falta clase .num en fragmento");
    let pos_beta = html.find("Proveedor Beta").expect("falta Proveedor Beta");
    let pos_alfa = html.find("Proveedor Alfa").expect("falta Proveedor Alfa");
    assert!(
        pos_beta < pos_alfa,
        "Proveedor Beta debe aparecer antes que Proveedor Alfa"
    );
}

#[when(expr = "intenta acceder a la vista administrativa {string}")]
async fn when_attempts_admin_route(world: &mut ErpWorld, ruta: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    world.dash_rbac_statuses.clear();
    request_html(world, &ruta, Some(&cookie), false).await;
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
    let bytes = res.into_body().collect().await.expect("css body").to_bytes();
    world.last_css = Some(String::from_utf8_lossy(&bytes).to_string());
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

#[given(expr = "una factura de compra registrada por un total de {int} centavos")]
async fn given_purchase_invoice_with_total(world: &mut ErpWorld, total_centavos: i64) {
    let db = world.db.as_ref().expect("Database abierta");
    db.writer()
        .execute(move |conn| {
            let user_id: i64 =
                conn.query_row("SELECT id FROM usuarios LIMIT 1", [], |r| r.get(0))?;
            conn.execute(
                "INSERT INTO proveedores (razon_social, cuit, telefono, activo, creado_ts)
                 VALUES ('Proveedor Test UI', '30-11111111-9', NULL, 1, 1700000000)",
                [],
            )?;
            let prov_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO facturas_compra (
                    idempotency_key, proveedor_id, tipo_comp, nro_comp, percepciones_centavos,
                    total_centavos, saldo_pendiente_centavos, estado, usuario_id, creado_ts, payload_hash
                 ) VALUES ('ui-fact-1', ?1, 'A', '0001-00000099', 0, ?2, ?2, 'ACTIVA', ?3, 1700000001, 'hash-ui-1')",
                rusqlite::params![prov_id, total_centavos, user_id],
            )?;
            Ok(())
        })
        .await
        .expect("sembrar factura de compra");
}

#[then("la tabla de facturas aplica densidad compacta sobre el App Shell")]
fn then_invoices_table_uses_compact_density(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("app-shell"));
    assert!(html.contains("data-table--compact"));
}

#[then("muestra los importes formateados en pesos argentinos")]
fn then_shows_amounts_formatted_in_ars(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("$ 1.250,50"));
}

#[then("exhibe un badge semántico acorde al estado de la factura")]
fn then_shows_semantic_badge_for_invoice(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains("badge-warning")
            || html.contains("badge-success")
            || html.contains("badge-danger")
    );
}

#[when(expr = "solicita abrir un Turno de Caja desde la Web UI ingresando {string} pesos")]
async fn when_opens_shift_from_web_ui(world: &mut ErpWorld, pesos: String) {
    let app = world.build_app();
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let body = format!("fondo_inicial_pesos={pesos}");
    let res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/caja/turnos/abrir")
                .header(COOKIE, cookie)
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .expect("request"),
        )
        .await
        .expect("response");
    world.last_http_status = Some(res.status());
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    world.last_response_json = serde_json::from_slice::<Value>(&bytes).ok();
}

#[then(expr = "el turno se registra con un fondo inicial exacto de {int} centavos")]
fn then_shift_registered_with_exact_centavos(world: &mut ErpWorld, expected: i64) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let json = world.last_response_json.as_ref().expect("JSON turno");
    assert_eq!(
        json.get("fondo_inicial_centavos").and_then(|v| v.as_i64()),
        Some(expected)
    );
}

#[then("la solicitud es rechazada por formato numérico ambiguo sin abrir ningún turno")]
async fn then_request_rejected_for_ambiguous_number(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
    let db = world.db.as_ref().expect("Database abierta");
    let count: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM caja_turnos", [], |r| r.get(0))?))
        .await
        .expect("contar turnos");
    assert_eq!(count, 0);
}

#[then("la vista organiza el buscador en la columna principal del diseño dividido")]
fn then_pos_has_search_in_primary_split(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("pos-split"));
    assert!(html.contains("pos-split-primary"));
    assert!(html.contains("erp-busqueda-root"));
}

#[then("ubica el resumen del Pedido POS en la columna secundaria")]
fn then_pos_has_summary_in_secondary_split(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("pos-split-secondary"));
    assert!(html.contains("pos-nuevo-pedido-form"));
}

#[given("no tiene un Turno de Caja abierto")]
fn given_no_open_cash_shift(_world: &mut ErpWorld) {}

#[then("el panel presenta únicamente la acción de apertura de Turno de Caja")]
fn then_caja_panel_shows_only_open_shift(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("/caja/turnos/abrir"));
    assert!(!html.contains("/caja/turnos/movimientos"));
}

#[then("omite el formulario de Arqueo Ciego")]
fn then_caja_panel_omits_blind_close(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(!html.contains("/caja/turnos/cerrar"));
    assert!(!html.contains("modal-arqueo-ciego"));
}

#[given(expr = "ya tiene un Turno de Caja abierto con fondo inicial de {int} centavos")]
async fn given_already_has_open_shift(world: &mut ErpWorld, fondo_centavos: i64) {
    let db = world.db.as_ref().expect("Database abierta");
    let user_id: i64 = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT id FROM usuarios ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("buscar user_id");
    let turno = erp_mini::db::caja_repo::abrir_turno(db, user_id, fondo_centavos)
        .await
        .expect("abrir turno");
    world.turno_id = Some(turno.id);
}

#[then("el panel muestra las tarjetas resumen del turno en pesos argentinos")]
fn then_caja_panel_shows_kpi_cards_in_ars(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("kpi-grid"));
    assert!(html.contains("kpi-card"));
    assert!(html.contains("$ 1.000,00"));
}

#[then("habilita los movimientos de caja")]
fn then_caja_panel_enables_movements(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("/caja/turnos/movimientos"));
}

#[then("habilita la cola de Pedidos POS")]
fn then_caja_panel_enables_pos_queue(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("caja-pedidos-cola"));
}

#[then("habilita el formulario de Arqueo Ciego")]
fn then_caja_panel_enables_blind_close(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("/caja/turnos/cerrar"));
    assert!(html.contains("modal-arqueo-ciego"));
}

#[then("la vista expone el controlador unificado de atajos con teclas de función")]
fn then_view_exposes_unified_shortcuts(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("/static/ui-shortcuts.js"));
    assert!(html.contains("data-shortcut-f2"));
}

#[then("incluye la leyenda visible de atajos sin letras simples que colisionen con el lector HID")]
fn then_view_includes_hid_safe_legend(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("kbd-legend"));
    assert!(html.contains("<kbd>F2</kbd>"));
    assert!(html.contains("<kbd>F9</kbd>"));
}

#[then("la vista renderiza el formulario interactivo para efectivo en caja")]
fn then_devoluciones_renders_cash_form(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("devolucion-form"));
    assert!(html.contains("EFECTIVO_CAJA"));
}

#[then("permite seleccionar reducción de Boleta de Cuenta Corriente")]
fn then_devoluciones_allows_cc_reduction(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("REDUCCION_CC"));
    assert!(html.contains("boleta_id"));
}

#[then("permite seleccionar cambio por otro artículo")]
fn then_devoluciones_allows_item_exchange(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("CAMBIO"));
    assert!(html.contains("cambio_producto_id"));
}

#[then("incluye el diálogo modal de confirmación accesible antes de registrar la Devolución")]
fn then_devoluciones_includes_modal_confirm(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"<dialog id="modal-confirmar-devolucion" class="modal""#));
    assert!(html.contains("data-modal-confirm"));
}

#[then("la pantalla exige confirmación en diálogo modal accesible antes de ejecutar la operación masiva")]
fn then_mass_screen_requires_modal(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"class="modal""#));
    assert!(html.contains("data-modal-open") || html.contains("data-modal-confirm"));
}

#[then("deshabilita el botón de envío mientras la solicitud está en curso")]
fn then_disables_submit_in_flight(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("hx-disabled-elt") || html.contains("disabled=true"));
}

#[then("la hoja de estilos principal define capas de cascada con tokens perceptuales")]
fn then_main_css_defines_layers_and_oklch(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    assert!(css.contains("@layer reset, tokens, base, layout, components, utilities;"));
    assert!(css.contains("oklch("));
    assert!(css.contains("light-dark("));
    assert!(css.contains("color-mix("));
    assert!(css.contains("/static/fonts/poppins-400.woff2"));
    assert!(css.contains("/static/fonts/ibm-plex-mono-400.woff2"));
}

#[then("la hoja de estilos principal incluye respaldos declarativos sin dependencias")]
fn then_main_css_includes_declarative_fallbacks(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    assert!(css.contains("@supports not (color: light-dark(white, black))"));
    assert!(css.contains("@supports not (position-area: bottom)"));
    assert!(css.contains("@media (prefers-reduced-motion: reduce)"));
}

#[when("un cliente solicita la página de ingreso web")]
async fn when_client_requests_login_page(world: &mut ErpWorld) {
    let (status, _) = request_html(world, "/login", None, false).await;
    assert_eq!(status, StatusCode::OK);
}

#[then("el documento declara soporte dual de esquema de color")]
fn then_document_declares_dual_color_scheme(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"<meta name="color-scheme" content="light dark">"#));
}

#[then("el documento incluye prevención temprana de destello de tema")]
fn then_document_includes_anti_fouc(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"localStorage.getItem("erp-color-scheme")"#));
    assert!(html.contains("dataset.theme"));
}

#[then("el App Shell de administrador expone barra lateral colapsable")]
fn then_admin_shell_exposes_collapsible_sidebar(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="app-shell""#));
    assert!(html.contains(r#"data-collapsed="false""#));
    assert!(html.contains(r#"id="btn-collapse""#));
    assert!(html.contains("/admin/panel"));
}

#[then("el App Shell incluye cabecera superior con conmutador de tema")]
fn then_shell_includes_topbar_and_theme_toggle(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"class="topbar""#));
    assert!(html.contains(r#"id="btn-theme""#));
    assert!(html.contains(r#"popovertarget="pop-shortcuts""#));
}

#[then("el App Shell de caja expone exclusivamente módulos operativos")]
fn then_caja_shell_exposes_operational_only(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    for expected in [
        "/caja/panel",
        "/pos/panel",
        "/caja/clientes",
        "/caja/cuentas-corrientes",
        "/caja/devoluciones",
    ] {
        assert!(html.contains(expected), "Falta módulo operativo: {expected}");
    }
    assert!(!html.contains("/admin/"), "No debe exponer enlaces /admin/");
}

#[then("el formulario de ingreso expone etiquetas accesibles")]
fn then_login_exposes_accessible_labels(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"<label for="username">"#));
    assert!(html.contains(r#"<label for="password">"#));
    assert!(html.contains(r#"aria-live="polite""#));
    assert!(html.contains("data-password-toggle"));
}

#[then("el formulario de ingreso incluye autocompletado estándar")]
fn then_login_includes_standard_autocomplete(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"autocomplete="username""#));
    assert!(html.contains(r#"autocomplete="current-password""#));
    assert!(html.contains(r#"spellcheck="false""#));
    assert!(html.contains(r#"autocorrect="off""#));
    assert!(html.contains(r#"autocapitalize="none""#));
}

#[then("el formulario de ingreso previene envíos duplicados en curso")]
fn then_login_prevents_double_submit(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"hx-disabled-elt="find button[type='submit']""#));
}

#[then("la respuesta HTML incluye el App Shell Blueprint de caja con navegación por atajos")]
fn then_caja_blueprint_shell_with_shortcuts(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("app-shell"));
    for i in 1..=5 {
        assert!(
            html.contains(&format!(r#"data-shortcut-alt="{i}""#)),
            "Falta data-shortcut-alt={i}"
        );
        assert!(
            html.contains(&format!("Alt+{i}")),
            "Falta etiqueta Alt+{i}"
        );
    }
    for href in [
        "/caja/panel",
        "/pos/panel",
        "/caja/clientes",
        "/caja/cuentas-corrientes",
        "/caja/devoluciones",
    ] {
        assert!(html.contains(href), "Falta ruta {href}");
    }
}

#[then("la vista omite costos de compra")]
fn then_view_omits_costs(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(!html.contains("costo_neto"));
    assert!(!html.contains("costo_aterrizado"));
    assert!(!html.contains("Costo de compra"));
}

#[then("la vista omite márgenes de ganancia")]
fn then_view_omits_margins(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(!html.contains("ganancia_objetivo"));
    assert!(!html.contains("margen_bruto"));
    assert!(!html.contains("desvio_margen"));
}

#[then("la vista expone el contrato unificado de atajos Blueprint para caja")]
fn then_view_exposes_blueprint_shortcuts_contract(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("/static/ui-shortcuts.js"));
    assert!(html.contains("data-shortcut-f2"));
    assert!(html.contains("data-shortcut-f4"));
    assert!(html.contains("data-shortcut-f6"));
    assert!(html.contains("data-shortcut-f8"));
    assert!(html.contains("data-shortcut-f9"));
    assert!(html.contains(r#"popovertarget="pop-shortcuts""#));
}

#[then("el controlador de atajos descarta ráfagas más rápidas que el umbral USB HID")]
fn then_shortcuts_controller_filters_hid_bursts(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"data-hid-max-interval-ms="65""#));
    let js = std::fs::read_to_string("static/ui-shortcuts.js").expect("leer ui-shortcuts.js");
    assert!(js.contains("DEFAULT_HID_BURST_MS = 65"));
    assert!(js.contains("isBurst"));
}

#[then("la acción de confirmar cobro permanece deshabilitada con acceso directo a abrir Turno de Caja")]
fn then_confirm_cobro_disabled_with_turno_cta(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"data-turno-estado="CERRADO""#));
    assert!(html.contains(r#"id="pos-cobrar-directo-btn""#));
    assert!(html.contains("disabled"));
    assert!(html.contains(r#"href="/caja/panel""#));
    assert!(html.contains("data-shortcut-f8"));
}

#[then("mantiene habilitado el buscador rápido")]
fn then_quick_search_remains_enabled(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="erp-busqueda-input""#));
    assert!(html.contains("data-shortcut-f2"));
}

#[then("mantiene habilitado el despacho de Pedido POS hacia la cola")]
fn then_pos_dispatch_remains_enabled(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="pos-submit-btn""#));
    assert!(html.contains("data-shortcut-f6"));
}

async fn ensure_producto_para_caja(world: &mut ErpWorld) -> i64 {
    if let Some(pid) = world.producto_id {
        return pid;
    }
    let db = world.db.as_ref().expect("db");
    let pid: i64 = db
        .writer()
        .execute(|conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Pinza Universal', 'pinza universal', 'UN', 0, 10000, 0, 5000, 2000, 10000, 1, 1700000000)",
                [],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear producto");
    world.producto_id = Some(pid);
    pid
}

#[when("intenta cobrar una venta en efectivo desde la terminal de caja")]
async fn when_attempts_cash_sale_without_turno(world: &mut ErpWorld) {
    let pid = ensure_producto_para_caja(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    world.closed_op_statuses.clear();
    let (st, _) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            serde_json::json!({
                "idempotency_key": "bdd-bp-venta-sin-turno",
                "descuento_total_bp": 0,
                "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [{ "medio": "EFECTIVO", "monto_centavos": 10000 }]
            }),
        )
        .await;
    world.closed_op_statuses.push(st);
}

#[when("intenta registrar una Devolución en efectivo sin Turno de Caja abierto")]
async fn when_attempts_cash_return_without_turno(world: &mut ErpWorld) {
    let pid = ensure_producto_para_caja(world).await;
    let db = world.db.as_ref().expect("db").clone();
    let _ = create_user(&db, "sup_bp", "SupPass#1", Some("4321"), Role::Admin).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, _) = world
        .post_json(
            "/caja/devoluciones",
            &cookie,
            serde_json::json!({
                "idempotency_key": "bdd-bp-dev-sin-turno",
                "destino_monetario": "EFECTIVO_CAJA",
                "motivo": "Sin turno abierto",
                "items": [{ "producto_id": pid, "cantidad_mili": 1000 }],
                "supervisor_auth": { "username": "sup_bp", "pin": "4321" }
            }),
        )
        .await;
    world.closed_op_statuses.push(st);
}

#[when("intenta revertir en efectivo un movimiento de Cuenta Corriente sin Turno de Caja abierto")]
async fn when_attempts_cash_cc_reversion_without_turno(world: &mut ErpWorld) {
    let pid = ensure_producto_para_caja(world).await;
    let db = world.db.as_ref().expect("db").clone();
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let admin_id = create_user(&db, "sup_cc_bp", "SupPass#1", Some("4321"), Role::Admin)
        .await
        .expect("crear admin");

    let turno = erp_mini::db::caja_repo::abrir_turno(&db, admin_id, 10_000)
        .await
        .expect("abrir turno temp");
    let cliente = erp_mini::db::cc_repo::crear_cliente(
        &db,
        erp_mini::domain::cc::NuevoClienteInput {
            nombre: "Cliente BP".to_string(),
            documento: Some("30999888".to_string()),
            telefono: None,
            limite_credito_centavos: 100_000,
        },
    )
    .await
    .expect("crear cliente");
    let venta = erp_mini::db::ventas_repo::registrar_venta(
        &db,
        admin_id,
        Role::Admin,
        erp_mini::domain::ventas::NuevaVentaInput {
            idempotency_key: "bdd-bp-cc-venta".to_string(),
            cliente_id: Some(cliente.id),
            descuento_total_bp: 0,
            items: vec![erp_mini::domain::ventas::ItemVentaInput {
                producto_id: pid,
                cantidad_mili: 1000,
                descuento_bp: 0,
            }],
            pagos: vec![erp_mini::domain::ventas::PagoVentaInput {
                medio: erp_mini::domain::ventas::MedioPago::CuentaCorriente,
                medio_pago_id: None,
                monto_centavos: 10_000,
                cuotas: None,
                nombre_tarjeta: None,
                cuenta_destino_id: None,
                estado_transferencia: None,
                referencia_corta: None,
            }],
            supervisor_auth: None,
        },
    )
    .await
    .expect("venta cc");
    let boleta_id = venta.boleta_cc_id.expect("boleta_cc_id");
    let cobro = erp_mini::db::cc_repo::registrar_cobro_cc(
        &db,
        admin_id,
        erp_mini::domain::cc::NuevoCobroCcInput {
            idempotency_key: "bdd-bp-cc-cobro".to_string(),
            boleta_id,
            medio: erp_mini::domain::cc::MedioCobroCc::Efectivo,
            monto_centavos: 5_000,
            nombre_tarjeta: None,
            cuenta_destino_id: None,
            estado_transferencia: None,
            referencia_corta: None,
        },
    )
    .await
    .expect("cobro cc");
    erp_mini::db::caja_repo::cerrar_turno_ciego(
        &db,
        turno.id,
        admin_id,
        Role::Admin,
        15_000,
    )
    .await
    .expect("cerrar turno temp");

    let (st, _) = world
        .post_json(
            &format!("/caja/cuentas-corrientes/movimientos/{}/revertir", cobro.movimiento_id),
            &cookie,
            serde_json::json!({
                "idempotency_key": "bdd-bp-cc-rev-sin-turno",
                "motivo": "Reversión sin turno",
                "impactar_caja": true,
                "supervisor_auth": { "username": "sup_cc_bp", "pin": "4321" }
            }),
        )
        .await;
    world.closed_op_statuses.push(st);
}

#[then("todas las operaciones en efectivo sin turno son rechazadas por conflicto de turno requerido")]
fn then_all_cash_ops_without_turno_conflict(world: &mut ErpWorld) {
    assert_eq!(world.closed_op_statuses.len(), 3);
    for st in &world.closed_op_statuses {
        assert_eq!(*st, StatusCode::CONFLICT, "Se esperaba 409 Conflict, fue {st}");
    }
}

#[given("existe un Pedido POS tomado por otra terminal dentro de los últimos 600 segundos")]
async fn given_pos_order_locked_by_other_terminal(world: &mut ErpWorld) {
    let pid = ensure_producto_para_caja(world).await;
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st_create, val_create) = world
        .post_json(
            "/pos/pedidos",
            &cookie,
            serde_json::json!({
                "items": [{ "producto_id": pid, "cantidad_mili": 1000, "descuento_bp": 0 }]
            }),
        )
        .await;
    assert_eq!(st_create, StatusCode::CREATED);
    let pedido_id = val_create["pedido"]["id"].as_i64().expect("pedido.id");
    world.pedido_id = Some(pedido_id);

    let (st_take, _) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/tomar"),
            &cookie,
            serde_json::json!({ "terminal_lock_id": "term-A" }),
        )
        .await;
    assert_eq!(st_take, StatusCode::OK);
}

#[when("otra terminal intenta tomar el mismo Pedido POS")]
async fn when_another_terminal_attempts_take(world: &mut ErpWorld) {
    let pedido_id = world.pedido_id.expect("pedido_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, _) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/tomar"),
            &cookie,
            serde_json::json!({ "terminal_lock_id": "term-B" }),
        )
        .await;
    world.last_http_status = Some(st);
}

#[then("la toma simultánea es rechazada por bloqueo vigente de otra terminal")]
fn then_simultaneous_take_rejected_conflict(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[then("la vista conecta el stream SSE de pedidos controlado por visibilidad de página")]
fn then_view_connects_visibility_controlled_sse(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("/static/pedidos-pos.js"));
    assert!(html.contains("caja-pedidos-cola"));
    let js = std::fs::read_to_string("static/pedidos-pos.js").expect("leer pedidos-pos.js");
    assert!(js.contains("/caja/pedidos/stream"));
    assert!(js.contains("visibilitychange"));
    assert!(js.contains("document.hidden"));
}

#[then("prepara la acción de retoma para bloqueos vencidos")]
fn then_prepares_retake_for_expired_locks(_world: &mut ErpWorld) {
    let js = std::fs::read_to_string("static/pedidos-pos.js").expect("leer pedidos-pos.js");
    assert!(js.contains("data-lock-vencido"));
    assert!(js.contains("600"));
    assert!(js.contains("liberar-y-retomar"));
    let css = std::fs::read_to_string("static/app.css").expect("leer app.css");
    assert!(css.contains(r#":has([data-lock-vencido="true"])"#));
}

#[then("los diálogos operativos usan elemento dialog nativo sin atributos ARIA redundantes")]
fn then_dialogs_use_native_element_without_redundant_aria(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("<dialog"));
    assert!(!html.contains(r#"role="dialog""#));
    assert!(!html.contains("aria-modal"));
}

#[then("el diálogo de Arqueo Ciego permite conteo físico sin exhibir el saldo teórico")]
fn then_blind_close_dialog_allows_count_without_theoretical(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("modal-arqueo-ciego"));
    assert!(html.contains("conteo_fisico_pesos"));
    assert!(html.contains("data-bill-denom"));
    assert!(!html.contains("saldo_teorico"));
}

#[then("incluye el diálogo imprimible de Documento Interno con leyenda legal obligatoria")]
fn then_includes_printable_internal_doc_dialog(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"<dialog id="dlg-doc""#));
    assert!(html.contains("DOCUMENTO INTERNO — NO VÁLIDO COMO FACTURA"));
    assert!(html.contains("data-print-trigger"));
}

#[then("la hoja de estilos principal define reglas de impresión limpia para comprobantes")]
fn then_main_css_defines_clean_print_rules(_world: &mut ErpWorld) {
    let css = std::fs::read_to_string("static/app.css").expect("leer app.css");
    assert!(css.contains("@media print"));
    assert!(css.contains("#dlg-doc"));
    assert!(css.contains(".no-print"));
    assert!(css.contains("80mm"));
    assert!(css.contains("overscroll-behavior: contain"));
}

fn oklch_to_lin_srgb(l_pct: f64, c: f64, h_deg: f64) -> [f64; 3] {
    let l_val = l_pct / 100.0;
    let h = h_deg.to_radians();
    let a = c * h.cos();
    let b = c * h.sin();
    let l_ = l_val + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = l_val - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = l_val - 0.089_484_177_5 * a - 1.291_485_548_0 * b;
    let l = l_ * l_ * l_;
    let m = m_ * m_ * m_;
    let s = s_ * s_ * s_;
    let r = (4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s).clamp(0.0, 1.0);
    let g = (-1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s).clamp(0.0, 1.0);
    let bl = (-0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s).clamp(0.0, 1.0);
    [r, g, bl]
}

fn hex_to_lin_srgb(hex: &str) -> [f64; 3] {
    let raw = hex.trim().trim_start_matches('#');
    let n = u32::from_str_radix(raw, 16).expect("hex válido");
    let channels = [
        ((n >> 16) & 0xFF) as f64 / 255.0,
        ((n >> 8) & 0xFF) as f64 / 255.0,
        (n & 0xFF) as f64 / 255.0,
    ];
    channels.map(|c| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    })
}

fn relative_luminance([r, g, b]: [f64; 3]) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn contrast_ratio(c1: [f64; 3], c2: [f64; 3]) -> f64 {
    let l1 = relative_luminance(c1);
    let l2 = relative_luminance(c2);
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

fn parse_oklch_tuple(expr: &str) -> [f64; 3] {
    let inner = expr
        .trim()
        .strip_prefix("oklch(")
        .and_then(|s| s.strip_suffix(')'))
        .expect("oklch(...)");
    let base = inner.split('/').next().expect("oklch base").trim();
    let parts: Vec<&str> = base.split_whitespace().collect();
    assert_eq!(parts.len(), 3, "oklch inválido: {expr}");
    let l_pct: f64 = parts[0].trim_end_matches('%').parse().expect("L%");
    let c: f64 = parts[1].parse().expect("C");
    let h: f64 = parts[2].parse().expect("H");
    oklch_to_lin_srgb(l_pct, c, h)
}

type TokenPalette = std::collections::HashMap<String, [f64; 3]>;

struct ThemePalettes {
    oklch_light: TokenPalette,
    oklch_dark: TokenPalette,
    hex_light: TokenPalette,
    hex_dark: TokenPalette,
}

fn extract_theme_tokens(css: &str) -> ThemePalettes {
    let mut oklch_light = TokenPalette::new();
    let mut oklch_dark = TokenPalette::new();
    for line in css.lines() {
        let trimmed = line.trim();
        if let Some((name, rest)) = trimmed.split_once(':') {
            if name.starts_with("--") && rest.contains("light-dark(") && rest.contains("oklch(") {
                let start = rest.find("light-dark(").expect("light-dark") + "light-dark(".len();
                let end = rest.rfind(')').expect("closing )");
                let body = &rest[start..end];
                if let Some((first, second)) = body.split_once("),") {
                    let first_oklch = format!("{first})");
                    let second_oklch = second.trim();
                    if first_oklch.starts_with("oklch(") && second_oklch.starts_with("oklch(") {
                        oklch_light.insert(name.trim().to_string(), parse_oklch_tuple(&first_oklch));
                        oklch_dark.insert(name.trim().to_string(), parse_oklch_tuple(second_oklch));
                    }
                }
            }
        }
    }

    let supports_start = css
        .find("@supports not (color: light-dark(white, black))")
        .expect("@supports not light-dark");
    let supports_block = &css[supports_start..];
    let dark_media_idx = supports_block
        .find("@media (prefers-color-scheme: dark)")
        .expect("@media dark");
    let has_dark_idx = supports_block
        .find(":root:has(")
        .expect(":root:has dark");

    let parse_hex_block = |slice: &str| {
        let mut map = TokenPalette::new();
        for line in slice.lines() {
            let trimmed = line.trim();
            if let Some((name, rest)) = trimmed.split_once(':') {
                let val = rest.trim().trim_end_matches(';').trim();
                if name.starts_with("--") && val.starts_with('#') && val.len() == 7 {
                    map.insert(name.trim().to_string(), hex_to_lin_srgb(val));
                }
            }
        }
        map
    };

    let hex_light = parse_hex_block(&supports_block[..dark_media_idx]);
    let hex_dark = parse_hex_block(&supports_block[dark_media_idx..has_dark_idx]);
    ThemePalettes {
        oklch_light,
        oklch_dark,
        hex_light,
        hex_dark,
    }
}

#[then("todos los tokens de texto alcanzan contraste mínimo de 4.5 a 1 en ambos temas")]
fn then_text_tokens_meet_wcag_aa(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    let palettes = extract_theme_tokens(css);
    let text_pairs = [
        ("--ink-primary", "--bg-canvas"),
        ("--ink-primary", "--bg-surface"),
        ("--ink-primary", "--bg-subtle"),
        ("--ink-secondary", "--bg-canvas"),
        ("--ink-secondary", "--bg-surface"),
        ("--ink-secondary", "--bg-subtle"),
        ("--ink-muted", "--bg-canvas"),
        ("--ink-muted", "--bg-surface"),
        ("--ink-muted", "--bg-subtle"),
        ("--cobalt-fg", "--cobalt"),
        ("--emerald-fg", "--emerald"),
        ("--coral-fg", "--coral"),
    ];
    for (label, map) in [
        ("OKLCH Light", &palettes.oklch_light),
        ("OKLCH Dark", &palettes.oklch_dark),
        ("HEX Light", &palettes.hex_light),
        ("HEX Dark", &palettes.hex_dark),
    ] {
        for (fg, bg) in text_pairs {
            let ratio = contrast_ratio(map[fg], map[bg]);
            assert!(
                ratio >= 4.5,
                "{label}: {fg} sobre {bg} tiene contraste {ratio:.2}:1 (< 4.5:1)"
            );
        }
    }
}

#[then("los tokens de estado alcanzan contraste mínimo de 3 a 1 para elementos visuales")]
fn then_status_tokens_meet_wcag_ui(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    let palettes = extract_theme_tokens(css);
    let status_tokens = ["--cobalt", "--emerald", "--amber", "--coral"];
    for (label, map) in [
        ("OKLCH Light", &palettes.oklch_light),
        ("OKLCH Dark", &palettes.oklch_dark),
        ("HEX Light", &palettes.hex_light),
        ("HEX Dark", &palettes.hex_dark),
    ] {
        for tok in status_tokens {
            let ratio = contrast_ratio(map[tok], map["--bg-surface"]);
            assert!(
                ratio >= 3.0,
                "{label}: {tok} sobre --bg-surface tiene contraste {ratio:.2}:1 (< 3.0:1)"
            );
        }
    }
}

#[then("los bordes de interfaz alcanzan contraste mínimo de 3 a 1 en ambos temas")]
fn then_ui_borders_meet_wcag_contrast(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    let palettes = extract_theme_tokens(css);
    for (label, map) in [
        ("OKLCH Light", &palettes.oklch_light),
        ("OKLCH Dark", &palettes.oklch_dark),
        ("HEX Light", &palettes.hex_light),
        ("HEX Dark", &palettes.hex_dark),
    ] {
        for bg in ["--bg-surface", "--bg-canvas"] {
            let ratio = contrast_ratio(map["--border-strong"], map[bg]);
            assert!(
                ratio >= 3.0,
                "{label}: --border-strong sobre {bg} tiene contraste {ratio:.2}:1 (< 3.0:1)"
            );
        }
    }
}

#[then("las mezclas cromáticas con neutros evitan interpolación oklch inestable")]
fn then_color_mix_avoids_oklch(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    assert!(
        !css.contains("color-mix(in oklch"),
        "se encontró color-mix(in oklch) en static/app.css"
    );
    assert!(css.contains("color-mix(in oklab"));
}

#[then("la hoja de estilos declara soporte para modo de colores forzados")]
fn then_main_css_declares_forced_colors(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    assert!(css.contains("@media (forced-colors: active)"));
    assert!(css.contains("Canvas"));
    assert!(css.contains("CanvasText"));
    assert!(css.contains("Highlight"));
    assert!(css.contains("ButtonText"));
}

#[then("la hoja de estilos respeta la preferencia de movimiento reducido")]
fn then_main_css_respects_reduced_motion(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    assert!(css.contains("@media (prefers-reduced-motion: reduce)"));
}

#[then("la hoja de estilos garantiza indicador de foco visible para navegación por teclado")]
fn then_main_css_guarantees_focus_visible(world: &mut ErpWorld) {
    let css = world.last_css.as_deref().expect("last_css");
    assert!(css.contains(":focus-visible"));
    assert!(css.contains("outline:"));
}

#[then("la vista expone idioma declarado con enlace para saltar contenido")]
fn then_view_exposes_lang_and_skip_link(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"<html lang="es-AR">"#));
    assert!(html.contains(r#"class="skip-link""#));
    assert!(html.contains(r##"href="#main-content""##));
}

#[then("la vista expone región principal enfocable")]
fn then_view_exposes_focusable_main(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"<main id="main-content" class="app-main" tabindex="-1">"#));
}

#[then("el catálogo de plantillas omite vistas placeholder heredadas de la etapa previa a Blueprint")]
fn then_templates_omit_legacy_placeholders(_world: &mut ErpWorld) {
    assert!(
        !std::path::Path::new("templates/dashboard_placeholder.html").exists(),
        "templates/dashboard_placeholder.html no debería existir"
    );
    let templates_rs = std::fs::read_to_string("src/web/templates.rs").expect("leer templates.rs");
    assert!(!templates_rs.contains("dashboard_placeholder.html"));
    assert!(!templates_rs.contains("render_panel("));
}

#[then("la hoja de estilos Ledger compilada responde offline sin CDNs externos")]
async fn then_stitch_css_responds_offline_without_cdns(world: &mut ErpWorld) {
    let app = world.build_app();
    let res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/static/stitch.css")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(res.status(), StatusCode::OK);
    let ct = res
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/css"), "Content-Type inesperado: {ct}");
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let css = String::from_utf8_lossy(&bytes);
    let css_lower = css.to_ascii_lowercase();
    for token in [
        "#081425",
        "#fff8f5",
        "panelenter",
        "ledgerflash",
        "prefers-reduced-motion",
    ] {
        assert!(
            css_lower.contains(token),
            "Falta token Ledger en static/stitch.css: {token}"
        );
    }
    for cdn in [
        "cdn.tailwindcss.com",
        "fonts.googleapis.com",
        "fonts.gstatic.com",
        "unpkg.com",
        "cdn.jsdelivr.net",
    ] {
        assert!(!css_lower.contains(cdn), "CDN externo prohibido: {cdn}");
    }
}

#[then("el layout incluye los tokens Ledger compilados")]
fn then_layout_includes_ledger_tokens(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"href="/static/stitch.css""#));
    assert!(html.contains(r#"classList.toggle("dark""#));
    assert!(html.contains("bg-light-surface dark:bg-dark-surface"));
}

#[then("la barra superior muestra el estado real del Turno de Caja")]
fn then_topbar_shows_real_turno_state(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"hx-get="/caja/turno-badge""#));
    assert!(html.contains(r#"id="topbar-turno-badge""#));
    assert!(
        html.contains("Sin turno abierto") || html.contains("Abierto"),
        "La topbar debe reflejar el estado real del Turno de Caja"
    );
}

#[then("la barra superior expone el selector dual de tema Ledger")]
fn then_topbar_exposes_dual_theme_toggle(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("data-theme-toggle"));
    assert!(html.contains("data-theme-label"));
    assert!(html.contains("aria-pressed="));
    assert!(
        html.contains(r#"id="btn-theme""#) || html.contains(r#"id="theme-toggle""#),
        "Falta selector de tema (#btn-theme o #theme-toggle)"
    );
}

#[then("la pantalla de ingreso omite credenciales precargadas")]
fn then_login_omits_preloaded_credentials(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let lower = html.to_ascii_lowercase();
    for forbidden in ["caja2026", "l.gomez", r#"value="admin""#, r#"value="caja""#] {
        assert!(
            !lower.contains(forbidden),
            "La pantalla de ingreso no debe incluir credenciales precargadas: {forbidden}"
        );
    }
}

#[then("la barra superior pública incluye indicador de salud del sistema")]
fn then_public_topbar_includes_health_indicator(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="btn-health-pop""#));
    assert!(html.contains(r#"hx-get="/health""#));
    assert!(html.contains(r#"id="pop-health""#));
}

fn urlencode_query_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn assert_html_omits_costs(html: &str) {
    let lower = html.to_ascii_lowercase();
    for forbidden in ["costo_neto", "costo_unitario", "costo promedio", "costo unitario"] {
        assert!(
            !lower.contains(forbidden),
            "Se expuso dato sensible de costo en HTML CAJA: {forbidden}"
        );
    }
}

fn assert_html_omits_margins(html: &str) {
    let lower = html.to_ascii_lowercase();
    for forbidden in [
        "ganancia_objetivo",
        "margen_bruto",
        "margen bruto",
        "ganancia objetivo",
    ] {
        assert!(
            !lower.contains(forbidden),
            "Se expuso dato sensible de margen/ganancia en HTML CAJA: {forbidden}"
        );
    }
}

async fn ensure_open_turno_for_caja(world: &mut ErpWorld) -> i64 {
    let db = world.db.as_ref().expect("Database abierta");
    let tid: i64 = db
        .writer()
        .execute(|conn| {
            let uid: i64 = conn
                .query_row(
                    "SELECT id FROM usuarios WHERE rol = 'CAJA' ORDER BY id DESC LIMIT 1",
                    [],
                    |r| r.get(0),
                )?;
            if let Ok(existing) = conn.query_row(
                "SELECT id FROM caja_turnos WHERE usuario_id = ?1 AND estado = 'ABIERTO' LIMIT 1",
                [uid],
                |r| r.get::<_, i64>(0),
            ) {
                return Ok(existing);
            }
            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, abierto_ts)
                 VALUES (?1, 'ABIERTO', 10000, 1700000000)",
                [uid],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("asegurar turno abierto");
    world.turno_id = Some(tid);
    tid
}

#[when(expr = "el operador solicita la pantalla operativa {string}")]
async fn when_operator_requests_operational_screen(world: &mut ErpWorld, ruta: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (status, _) = request_html(world, &ruta, Some(&cookie), false).await;
    assert_eq!(status, StatusCode::OK, "Ruta {ruta} devolvió {status}");
}

#[then("la pantalla operativa omite referencias a CDNs externos")]
fn then_operational_screen_omits_cdns(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let lower = html.to_ascii_lowercase();
    for cdn in [
        "cdn.tailwindcss.com",
        "fonts.googleapis.com",
        "fonts.gstatic.com",
        "unpkg.com",
        "cdn.jsdelivr.net",
    ] {
        assert!(!lower.contains(cdn), "CDN externo prohibido en CAJA: {cdn}");
    }
}

#[then("la pantalla operativa omite costos comerciales")]
fn then_operational_screen_omits_costs(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert_html_omits_costs(html);
}

#[then("la pantalla operativa omite márgenes de ganancia")]
fn then_operational_screen_omits_margins(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert_html_omits_margins(html);
}

#[given("un Turno de Caja abierto con operaciones registradas")]
async fn given_open_turno_with_operations(world: &mut ErpWorld) {
    ensure_open_turno_for_caja(world).await;
}

#[given("el turno posee ventas en medios no efectivos")]
async fn given_turno_has_non_cash_sales(world: &mut ErpWorld) {
    let turno_id = world.turno_id.expect("turno_id");
    let db = world.db.as_ref().expect("Database abierta");
    db.writer()
        .execute(move |conn| {
            let uid: i64 = conn.query_row(
                "SELECT usuario_id FROM caja_turnos WHERE id = ?1",
                [turno_id],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
                 VALUES ('v-ne-bdd', ?1, ?2, 35000, 1700000100)",
                rusqlite::params![turno_id, uid],
            )?;
            let v_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'TARJETA', 20000)",
                [v_id],
            )?;
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos, estado_transferencia)
                 VALUES (?1, 'TRANSFERENCIA', 15000, 'PENDIENTE')",
                [v_id],
            )?;
            Ok(())
        })
        .await
        .expect("sembrar ventas no efectivas");
}

#[then("la vista de Arqueo Ciego muestra el formulario de conteo físico en formato monetario argentino")]
fn then_blind_audit_shows_physical_count_form(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="caja-cerrar-turno-form""#));
    assert!(html.contains(r#"id="caja-cierre-conteo""#));
    assert!(html.contains(r#"id="arqueo-total-preview""#));
    assert!(html.contains("$ "));
    assert!(html.contains(",00"));
}

#[then("la vista de Arqueo Ciego oculta el saldo teórico del turno")]
fn then_blind_audit_hides_theoretical_balance(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let lower = html.to_ascii_lowercase();
    assert!(!lower.contains("saldo_teorico"));
    assert!(!lower.contains("saldo teórico"));
}

#[then("la vista de Arqueo Ciego oculta la diferencia del turno")]
fn then_blind_audit_hides_difference(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let lower = html.to_ascii_lowercase();
    assert!(!lower.contains("diferencia_centavos"));
    assert!(!lower.contains("diferencia"));
}

#[given("un Turno de Caja cerrado registrado en el sistema")]
async fn given_closed_turno_registered(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let tid: i64 = db
        .writer()
        .execute(|conn| {
            let uid: i64 = conn.query_row(
                "SELECT id FROM usuarios ORDER BY id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO caja_turnos (usuario_id, estado, fondo_inicial_centavos, conteo_fisico_centavos, saldo_teorico_centavos, diferencia_centavos, abierto_ts, cerrado_ts)
                 VALUES (?1, 'CERRADO', 10000, 9800, 10000, -200, 1700000000, 1700003600)",
                [uid],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear turno cerrado");
    world.turno_id = Some(tid);
}

#[when("el operador solicita el detalle administrativo del arqueo")]
async fn when_operator_requests_admin_audit_detail(world: &mut ErpWorld) {
    let tid = world.turno_id.expect("turno_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let uri = format!("/admin/caja/turnos/{tid}/arqueo");
    request_html(world, &uri, Some(&cookie), false).await;
}

#[then("la respuesta de acceso es denegada por RBAC")]
fn then_access_is_denied_by_rbac(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN));
}

#[given(expr = "una venta registrada para el cliente {string}")]
async fn given_sale_registered_for_client(world: &mut ErpWorld, cliente_nombre: String) {
    let turno_id = ensure_open_turno_for_caja(world).await;
    let db = world.db.as_ref().expect("Database abierta");
    let v_id: i64 = db
        .writer()
        .execute(move |conn| {
            let uid: i64 = conn.query_row(
                "SELECT usuario_id FROM caja_turnos WHERE id = ?1",
                [turno_id],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO clientes (nombre, documento, limite_credito_centavos, activo, creado_ts)
                 VALUES (?1, '20-99887766-5', 200000, 1, 1700000000)",
                [&cliente_nombre],
            )?;
            let cid = conn.last_insert_rowid();
            let key = format!("v-bdd-cli-{cid}");
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, cliente_id, total_centavos, creado_ts)
                 VALUES (?1, ?2, ?3, ?4, 125000, 1700000200)",
                rusqlite::params![key, turno_id, uid, cid],
            )?;
            let vid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO venta_pagos (venta_id, medio, monto_centavos) VALUES (?1, 'EFECTIVO', 125000)",
                [vid],
            )?;
            Ok(vid)
        })
        .await
        .expect("crear venta para cliente");
    world.venta_id = Some(v_id);
}

#[when(expr = "el operador busca tickets en devoluciones con el término {string}")]
async fn when_operator_searches_return_tickets(world: &mut ErpWorld, termino: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let uri = format!(
        "/caja/devoluciones/buscar-tickets?q={}",
        urlencode_query_component(&termino)
    );
    let (status, _) = request_html(world, &uri, Some(&cookie), true).await;
    assert_eq!(status, StatusCode::OK);
}

#[then(expr = "la respuesta HTMX incluye el ticket del cliente {string}")]
fn then_htmx_includes_client_ticket(world: &mut ErpWorld, cliente_nombre: String) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(&cliente_nombre),
        "Se esperaba cliente '{cliente_nombre}' en parcial HTMX: {html}"
    );
    assert!(html.contains("data-select-venta-id="));
}

#[then("la respuesta HTMX indica que no se encontraron tickets coincidentes")]
fn then_htmx_reports_no_matching_tickets(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains("No se encontraron tickets coincidentes"),
        "Se esperaba mensaje vacío en parcial HTMX: {html}"
    );
}

#[then("la respuesta HTMX omite costos comerciales")]
fn then_htmx_omits_costs(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert_html_omits_costs(html);
}

#[then("la respuesta HTMX omite márgenes de ganancia")]
fn then_htmx_omits_margins(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert_html_omits_margins(html);
}

#[then("el Mostrador POS preserva el control de búsqueda USB HID")]
fn then_pos_preserves_hid_search(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"id="erp-busqueda-input""#));
    assert!(html.contains("data-hid-max-interval-ms="));
    assert!(html.contains("/static/busqueda-hid.js"));
}

#[then("el Mostrador POS preserva los atajos operativos de teclado")]
fn then_pos_preserves_keyboard_shortcuts(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    for attr in [
        "data-shortcut-f2",
        "data-shortcut-f4",
        "data-shortcut-f6",
        "data-shortcut-f8",
        "data-shortcut-f9",
    ] {
        assert!(html.contains(attr), "Falta atajo en Mostrador POS: {attr}");
    }
}

#[then("las tablas operativas exponen encabezados semánticos")]
fn then_operational_tables_expose_semantic_headers(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("<thead"));
    assert!(html.contains(r#"scope="col""#));
}

#[then("las tablas operativas usan regiones desplazables accesibles")]
fn then_operational_tables_use_accessible_regions(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains(r#"role="region""#));
    assert!(html.contains(r#"tabindex="0""#));
}

#[given("un cliente registrado con límite de crédito asignado")]
async fn given_client_with_credit_limit(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let cid: i64 = db
        .writer()
        .execute(|conn| {
            conn.execute(
                "INSERT INTO clientes (nombre, documento, limite_credito_centavos, activo, creado_ts)
                 VALUES ('Cliente CC Ledger', '20-11223344-9', 150000, 1, 1700000000)",
                [],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("crear cliente CC");
    world.cliente_id = Some(cid);
}

#[given("el cliente posee deuda abierta en Cuenta Corriente")]
async fn given_client_has_open_cc_debt(world: &mut ErpWorld) {
    let cid = world.cliente_id.expect("cliente_id");
    let turno_id = ensure_open_turno_for_caja(world).await;
    let db = world.db.as_ref().expect("Database abierta");
    db.writer()
        .execute(move |conn| {
            let uid: i64 = conn.query_row(
                "SELECT usuario_id FROM caja_turnos WHERE id = ?1",
                [turno_id],
                |r| r.get(0),
            )?;
            conn.execute(
                "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, cliente_id, total_centavos, creado_ts)
                 VALUES ('v-cc-bdd', ?1, ?2, ?3, 45000, 1700000300)",
                rusqlite::params![turno_id, uid, cid],
            )?;
            let vid = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO cc_boletas (cliente_id, venta_id, monto_original_centavos, saldo_pendiente_centavos, estado, creado_ts)
                 VALUES (?1, ?2, 45000, 45000, 'ABIERTA', 1700000300)",
                rusqlite::params![cid, vid],
            )?;
            Ok(())
        })
        .await
        .expect("crear boleta abierta");
}

#[then("la pantalla muestra los importes monetarios del cliente formateados en pesos argentinos")]
fn then_screen_shows_client_amounts_in_ars(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains("$ 1.500,00"),
        "Falta límite de crédito '$ 1.500,00' en HTML"
    );
    assert!(
        html.contains("$ 450,00"),
        "Falta deuda abierta '$ 450,00' en HTML"
    );
}
