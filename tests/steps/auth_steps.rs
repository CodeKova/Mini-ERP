use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{
    authenticate_user, create_user, hash_token, reset_admin, verify_supervisor_pin,
};
use tower::ServiceExt;

use super::ErpWorld;

#[given("una instalación limpia sin usuarios registrados")]
fn given_clean_install(world: &mut ErpWorld) {
    let _ = world.ensure_db(5000);
}

#[when("un operador intenta iniciar sesión con credenciales por defecto")]
async fn when_login_default_credentials(world: &mut ErpWorld) {
    let app = world.build_app();
    let req = Request::builder()
        .method("POST")
        .uri("/login")
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("username=admin&password=admin"))
        .expect("request");
    let res = app.oneshot(req).await.expect("response");
    world.last_http_status = Some(res.status());
}

#[then("el acceso es rechazado por credenciales inválidas")]
fn then_rejected_invalid_credentials(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNAUTHORIZED));
}

#[when("se ejecuta la recuperación local del administrador con una nueva clave")]
fn when_run_local_reset_admin(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    reset_admin(db, "admin", "NuevaClaveSegura#2026").expect("reset_admin");
}

#[then(expr = "el usuario con rol {string} queda habilitado con hash Argon2id")]
async fn then_user_has_argon2id(world: &mut ErpWorld, rol: String) {
    let db = world.db.as_ref().expect("Database abierta");
    let (db_rol, hash, activo): (String, String, i64) = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT rol, password_hash, activo FROM usuarios WHERE username = 'admin'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })
        .await
        .expect("consultar usuario admin");
    assert_eq!(db_rol, rol);
    assert_eq!(activo, 1);
    assert!(hash.starts_with("$argon2id$"));
}

#[then("el administrador puede iniciar sesión con la nueva clave")]
async fn then_admin_can_login(world: &mut ErpWorld) {
    let app = world.build_app();
    let req = Request::builder()
        .method("POST")
        .uri("/login")
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("username=admin&password=NuevaClaveSegura%232026"))
        .expect("request");
    let res = app.oneshot(req).await.expect("response");
    assert_eq!(res.status(), StatusCode::OK);
}

#[given("un administrador con una sesión activa previa")]
async fn given_admin_with_active_session(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    reset_admin(&db, "admin", "ClaveInicial#2026").expect("reset_admin inicial");
    let (_, token) = authenticate_user(&db, "admin", "ClaveInicial#2026", 12)
        .await
        .expect("autenticar admin");
    world.prev_session_cookie = Some(format!("erp_session={token}"));
}

#[then("las sesiones previas del administrador quedan revocadas")]
async fn then_previous_sessions_revoked(world: &mut ErpWorld) {
    let app = world.build_app();
    let cookie = world
        .prev_session_cookie
        .clone()
        .expect("prev_session_cookie");
    let res = app
        .oneshot(
            Request::builder()
                .uri("/admin/panel")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[given("un usuario autenticado con sesión activa emitida por el servidor")]
async fn given_authenticated_user_with_session(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    reset_admin(&db, "admin", "ClaveActiva#2026").expect("reset_admin");
    let app = world.build_app();
    let res = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/login")
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("username=admin&password=ClaveActiva%232026"))
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(res.status(), StatusCode::OK);
    let set_cookie = res
        .headers()
        .get(SET_COOKIE)
        .expect("Set-Cookie")
        .to_str()
        .expect("utf8");
    let pair = set_cookie.split(';').next().expect("cookie pair").to_string();
    world.session_cookie = Some(pair);
}

#[when(expr = "la sesión pasa a estado {string}")]
async fn when_session_becomes(world: &mut ErpWorld, estado: String) {
    let db = world.db.as_ref().expect("Database abierta");
    let pair = world.session_cookie.clone().expect("session_cookie");
    let token = pair
        .split_once('=')
        .map(|(_, v)| v.to_string())
        .expect("token");
    let token_hash = hash_token(&token);

    if estado == "expirada" {
        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "UPDATE sesiones SET expira_ts = 1 WHERE token_hash = ?1",
                    [token_hash],
                )?;
                Ok(())
            })
            .await
            .expect("expirar sesión");
    } else if estado == "revocada" {
        db.writer()
            .execute(move |conn| {
                conn.execute(
                    "UPDATE sesiones SET revocada_ts = 100 WHERE token_hash = ?1",
                    [token_hash],
                )?;
                Ok(())
            })
            .await
            .expect("revocar sesión");
    } else {
        panic!("estado_sesion no reconocido: {estado}");
    }
}

#[then("el servidor rechaza el acceso protegido por sesión inválida")]
async fn then_server_rejects_invalid_session(world: &mut ErpWorld) {
    let app = world.build_app();
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let res = app
        .oneshot(
            Request::builder()
                .uri("/admin/panel")
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[given(expr = "un usuario autenticado con rol {string}")]
async fn given_user_with_role(world: &mut ErpWorld, rol_str: String) {
    let db = world.ensure_db(5000).clone();
    let norm = rol_str.trim().to_ascii_uppercase();
    let rol = match norm.as_str() {
        "CAJERO" => Role::Caja,
        other => Role::parse(other).expect("rol válido"),
    };
    let username = format!("user_{}", rol_str.to_lowercase());
    create_user(&db, &username, "Pass#1234", None, rol)
        .await
        .expect("crear usuario");
    let (_, token) = authenticate_user(&db, &username, "Pass#1234", 12)
        .await
        .expect("autenticar usuario");
    world.session_cookie = Some(format!("erp_session={token}"));
    world.authenticated_role = Some(rol);
}

#[when(expr = "intenta operar en el área {string}")]
async fn when_operates_in_area(world: &mut ErpWorld, area: String) {
    let uri = match area.as_str() {
        "administración" => "/admin/panel",
        "caja" => "/caja/panel",
        "mostrador" => "/pos/panel",
        other => panic!("área desconocida: {other}"),
    };
    let app = world.build_app();
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let res = app
        .oneshot(
            Request::builder()
                .uri(uri)
                .header(COOKIE, cookie)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    world.last_http_status = Some(res.status());
}

#[then(expr = "el servidor responde con {string}")]
fn then_server_responds_with(world: &mut ErpWorld, resultado: String) {
    match resultado.as_str() {
        "permitido" => assert_eq!(world.last_http_status, Some(StatusCode::OK)),
        "denegado" => assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN)),
        other => panic!("resultado desconocido: {other}"),
    }
}

#[given("un usuario supervisor con PIN configurado")]
async fn given_supervisor_with_pin(world: &mut ErpWorld) {
    let db = world.ensure_db(5000).clone();
    let uid = create_user(&db, "supervisor", "Pass#1234", Some("4321"), Role::Admin)
        .await
        .expect("crear supervisor");
    world.supervisor_user_id = Some(uid);
}

#[when(expr = "se verifica un PIN {string}")]
async fn when_verify_pin(world: &mut ErpWorld, validez: String) {
    let db = world.db.as_ref().expect("Database abierta");
    let uid = world.supervisor_user_id.expect("supervisor_user_id");
    let pin = match validez.as_str() {
        "correcto" => "4321",
        "incorrecto" => "0000",
        other => panic!("validez_pin desconocida: {other}"),
    };
    let ok = verify_supervisor_pin(db, uid, pin)
        .await
        .expect("verificar PIN");
    world.pin_valid = Some(ok);
}

#[then(expr = "la autorización de supervisor resulta {string}")]
fn then_supervisor_auth_result(world: &mut ErpWorld, resultado: String) {
    match resultado.as_str() {
        "aceptada" => assert_eq!(world.pin_valid, Some(true)),
        "rechazada" => assert_eq!(world.pin_valid, Some(false)),
        other => panic!("resultado PIN desconocido: {other}"),
    }
}
