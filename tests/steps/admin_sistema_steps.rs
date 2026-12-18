use axum::body::Body;
use axum::http::header::{ACCEPT, CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::auth::password::hash_secret;
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user, hash_token};
use erp_mini::db::sistema_repo::{listar_auditoria_admin, listar_sesiones_sistema};
use http_body_util::BodyExt;
use tower::ServiceExt;

use super::ErpWorld;

fn extract_raw_token(cookie: &str) -> &str {
    cookie
        .strip_prefix("erp_session=")
        .unwrap_or(cookie)
        .trim()
}

async fn ensure_admin_supervisor_pin(world: &ErpWorld, pin: &str) {
    let db = world.db.as_ref().expect("Database abierta");
    let pin_hash = hash_secret(pin).expect("hash pin");
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "UPDATE usuarios SET pin_supervisor_hash = ?1 WHERE username = 'user_admin'",
                [pin_hash],
            )?;
            Ok(())
        })
        .await
        .expect("actualizar pin supervisor");
}

#[then("la navegación del App Shell incluye acceso a Sistema")]
fn then_shell_includes_sistema_link(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"href="/admin/sistema""#),
        "Falta enlace a /admin/sistema en App Shell"
    );
}

#[then("la vista aplica la gramática Blueprint Técnico con tablas responsivas")]
fn then_view_uses_blueprint_responsive_tables(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("panel"), "Falta clase .panel Blueprint");
    assert!(html.contains("table-wrap"), "Falta contenedor .table-wrap");
    assert!(html.contains("tech-table"), "Falta clase .tech-table");
    assert!(
        html.contains(r#"scope="col""#),
        "Faltan encabezados accesibles <th scope=\"col\">"
    );
}

#[then("la vista muestra cifras con tipografía tabular")]
fn then_view_uses_tabular_nums(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains(r#"class="num"#) || html.contains(" num\""),
        "Falta clase tabular .num en cifras"
    );
}

#[then(expr = "la acción {string} exige confirmación mediante diálogo modal nativo")]
fn then_sensitive_action_uses_native_dialog(world: &mut ErpWorld, accion: String) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("<dialog"), "Falta <dialog> modal nativo");
    assert!(
        html.contains("aria-labelledby="),
        "El diálogo debe tener aria-labelledby"
    );
    assert!(
        html.contains(r#"hx-disabled-elt="this""#),
        "El diálogo debe proteger doble envío con hx-disabled-elt"
    );
    let expected_id = match accion.as_str() {
        "ejecutar backup manual" => "dlg-ejecutar-backup",
        "reactivar producto sin rotación" => "dlg-reactivar-producto",
        "eliminar código asociado" => "dlg-eliminar-codigo",
        "aplicar remarcación masiva" => "dlg-confirmar-remarcador",
        "importar catálogo CSV" => "dlg-confirmar-csv",
        other => panic!("acción sensible desconocida: {other}"),
    };
    assert!(
        html.contains(expected_id),
        "Falta diálogo {expected_id} para acción '{accion}'"
    );
}

#[then("la vista informa el estado read-only de las 6 invariantes del núcleo")]
fn then_view_shows_core_invariants(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    for code in [
        "INV-DB-01",
        "INV-DB-02",
        "INV-DB-03",
        "INV-MONEY-01",
        "INV-MONEY-02",
        "INV-PERF-01",
        "INV-SEC-01",
    ] {
        assert!(html.contains(code), "Falta invariante {code}");
    }
}

#[then("la vista muestra exclusivamente las variables ERP_* sanitizadas de configuración")]
fn then_view_shows_sanitized_erp_vars(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    for var in [
        "ERP_DB_PATH",
        "ERP_BIND_ADDR",
        "ERP_COOKIE_SECURE",
        "ERP_BUSY_TIMEOUT_MS",
        "ERP_SESSION_TTL_HOURS",
    ] {
        assert!(html.contains(var), "Falta variable {var}");
    }
}

#[then("la tabla de sesiones activas omite tokens de sesión")]
fn then_sessions_table_omits_tokens(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    let raw_token = world
        .session_cookie
        .as_deref()
        .map(extract_raw_token)
        .unwrap_or("");
    if !raw_token.is_empty() {
        assert!(
            !html.contains(raw_token),
            "La vista expuso el token de sesión en claro"
        );
    }
}

#[then("la tabla de sesiones activas oculta credenciales criptográficas")]
fn then_sessions_table_hides_hashes(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        !html.contains("token_hash"),
        "La vista expuso el nombre de columna token_hash"
    );
    assert!(
        !html.contains("$argon2"),
        "La vista expuso hashes Argon2id"
    );
    if let Some(cookie) = world.session_cookie.as_deref() {
        let h = hash_token(extract_raw_token(cookie));
        assert!(!html.contains(&h), "La vista expuso el hash SHA-256 de sesión");
    }
}

#[when("intenta acceder al monitor de sistema administrativo")]
async fn when_attempts_admin_sistema(world: &mut ErpWorld) {
    let app = world.build_app();
    let cookie = world.session_cookie.clone().expect("session_cookie");
    world.dash_rbac_statuses.clear();
    let res = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/admin/sistema")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    world.last_http_status = Some(res.status());
}

#[given("existe una sesión activa de otro operador en el sistema")]
async fn given_other_operator_active_session(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta").clone();
    create_user(&db, "otro_caja", "Caja#2026", None, Role::Caja)
        .await
        .expect("crear otro operador");
    let (_, other_tok) = authenticate_user(&db, "otro_caja", "Caja#2026", 12)
        .await
        .expect("autenticar otro operador");

    let own_tok = extract_raw_token(world.session_cookie.as_deref().expect("session_cookie"));
    let own_hash = hash_token(own_tok);
    let other_hash = hash_token(&other_tok);

    let sesiones = listar_sesiones_sistema(&db, &own_hash)
        .await
        .expect("listar sesiones");
    let own = sesiones.iter().find(|s| s.es_actual).expect("sesión propia");
    world.own_sesion_id = Some(own.sesion_id);

    let other_row = db
        .reader()
        .query(move |conn| {
            let id: i64 = conn.query_row(
                "SELECT id FROM sesiones WHERE token_hash = ?1",
                [other_hash],
                |r| r.get(0),
            )?;
            Ok(id)
        })
        .await
        .expect("buscar sesión ajena");
    world.target_sesion_id = Some(other_row);
}

async fn post_revocar_sesion(world: &mut ErpWorld, sesion_id: i64, pin: &str) {
    let app = world.build_app();
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/admin/sistema/sesiones/{sesion_id}/revocar"))
                .header(ACCEPT, "application/json")
                .header(COOKIE, cookie)
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("pin_supervisor={pin}")))
                .expect("request"),
        )
        .await
        .expect("response");
    world.last_http_status = Some(res.status());
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    world.last_response_json = serde_json::from_slice(&bytes).ok();
}

#[when("revoca la sesión activa ajena ingresando el PIN Supervisor válido")]
async fn when_revokes_other_session_valid_pin(world: &mut ErpWorld) {
    ensure_admin_supervisor_pin(world, "1234").await;
    let target_id = world.target_sesion_id.expect("target_sesion_id");
    post_revocar_sesion(world, target_id, "1234").await;
}

#[then("la sesión objetivo queda revocada inmediatamente")]
async fn then_target_session_revoked(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let db = world.db.as_ref().expect("Database abierta");
    let own_hash = hash_token(extract_raw_token(
        world.session_cookie.as_deref().expect("session_cookie"),
    ));
    let target_id = world.target_sesion_id.expect("target_sesion_id");
    let sesiones = listar_sesiones_sistema(db, &own_hash).await.unwrap();
    let target = sesiones
        .iter()
        .find(|s| s.sesion_id == target_id)
        .expect("sesión objetivo");
    assert_eq!(target.estado, "REVOCADA");
}

#[then("se registra un evento inmutable en la auditoría administrativa")]
async fn then_immutable_audit_event_recorded(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let target_id = world.target_sesion_id.expect("target_sesion_id").to_string();
    let auditoria = listar_auditoria_admin(db, 10).await.unwrap();
    assert!(
        auditoria
            .iter()
            .any(|a| a.accion == "REVOCAR_SESION" && a.objetivo_id == target_id),
        "No se registró evento REVOCAR_SESION para sesión {target_id}"
    );
}

#[when("intenta revocar la sesión activa ajena con un PIN Supervisor inválido")]
async fn when_revokes_other_session_invalid_pin(world: &mut ErpWorld) {
    ensure_admin_supervisor_pin(world, "1234").await;
    let target_id = world.target_sesion_id.expect("target_sesion_id");
    post_revocar_sesion(world, target_id, "9999").await;
}

#[then("la revocación es rechazada por autorización insuficiente")]
fn then_revocation_rejected_forbidden(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN));
}

#[then("la sesión objetivo continúa activa")]
async fn then_target_session_still_active(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let own_hash = hash_token(extract_raw_token(
        world.session_cookie.as_deref().expect("session_cookie"),
    ));
    let target_id = world.target_sesion_id.expect("target_sesion_id");
    let sesiones = listar_sesiones_sistema(db, &own_hash).await.unwrap();
    let target = sesiones
        .iter()
        .find(|s| s.sesion_id == target_id)
        .expect("sesión objetivo");
    assert_eq!(target.estado, "ACTIVA");
}

#[when("intenta revocar su propia sesión administrativa actual con PIN Supervisor válido")]
async fn when_attempts_self_revocation(world: &mut ErpWorld) {
    ensure_admin_supervisor_pin(world, "1234").await;
    let db = world.db.as_ref().expect("Database abierta");
    let own_hash = hash_token(extract_raw_token(
        world.session_cookie.as_deref().expect("session_cookie"),
    ));
    let sesiones = listar_sesiones_sistema(db, &own_hash).await.unwrap();
    let own_id = sesiones
        .iter()
        .find(|s| s.es_actual)
        .expect("sesión propia")
        .sesion_id;
    world.own_sesion_id = Some(own_id);
    post_revocar_sesion(world, own_id, "1234").await;
}

#[then("la auto-revocación es rechazada por conflicto")]
fn then_self_revocation_rejected_conflict(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[then("la sesión propia continúa activa")]
async fn then_own_session_still_active(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let own_hash = hash_token(extract_raw_token(
        world.session_cookie.as_deref().expect("session_cookie"),
    ));
    let own_id = world.own_sesion_id.expect("own_sesion_id");
    let sesiones = listar_sesiones_sistema(db, &own_hash).await.unwrap();
    let own = sesiones
        .iter()
        .find(|s| s.sesion_id == own_id)
        .expect("sesión propia");
    assert_eq!(own.estado, "ACTIVA");
}
