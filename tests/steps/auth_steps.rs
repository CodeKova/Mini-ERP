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

#[given("una base previa con usuario \"VENDEDOR\" con sesión activa más Pedido POS histórico")]
fn given_base_previa_con_vendedor(world: &mut ErpWorld) {
    world.db = None;
    let dir = world
        .temp_dir
        .get_or_insert_with(|| tempfile::TempDir::new().expect("crear TempDir"));
    let pre_path = dir.path().join("erp_pre_0010.db");
    let _ = std::fs::remove_file(&pre_path);

    let conn = rusqlite::Connection::open(&pre_path).expect("abrir pre_0010");
    conn.pragma_update(None, "foreign_keys", "ON")
        .expect("habilitar FK");
    erp_mini::db::migrations::apply_migrations_up_to(&conn, 9)
        .expect("aplicar migraciones pre-0010");

    conn.execute(
        "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
         VALUES ('vend_hist', 'hash_v', 'VENDEDOR', 1, 100)",
        [],
    )
    .expect("insertar usuario VENDEDOR");
    let vend_id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO sesiones (usuario_id, token_hash, creado_ts, expira_ts, revocada_ts)
         VALUES (?1, 'tok_vend_hist', 100, 9999999999, NULL)",
        [vend_id],
    )
    .expect("insertar sesion activa");

    conn.execute("INSERT INTO categorias (nombre) VALUES ('General')", [])
        .expect("insertar categoria");
    let cat_id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO productos (categoria_id, nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
         VALUES (?1, 'Prod Hist', 'prod hist', 'UN', 0, 10000, 1000, 500, 2000, 1200, 1, 100)",
        [cat_id],
    )
    .expect("insertar producto");
    let prod_id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO pedidos (estado, vendedor_id, total_centavos, creado_ts)
         VALUES ('PENDIENTE', ?1, 2400, 100)",
        [vend_id],
    )
    .expect("insertar pedido");
    let pedido_id = conn.last_insert_rowid();

    conn.execute(
        "INSERT INTO pedido_items (pedido_id, producto_id, cantidad_mili, precio_unitario_centavos, descuento_bp)
         VALUES (?1, ?2, 2000, 1200, 0)",
        rusqlite::params![pedido_id, prod_id],
    )
    .expect("insertar item pedido");

    world.db_path = Some(pre_path);
}

#[when("se aplica la migración de consolidación RBAC hacia roles cerrados")]
fn when_aplica_migracion_rbac(world: &mut ErpWorld) {
    let path = world.db_path.clone().expect("db_path pre_0010");
    let db = erp_mini::db::Database::open(&path, 5000).expect("abrir DB con migracion 0010");
    world.db = Some(db);
}

#[then(expr = "el usuario migrado pasa a tener rol {string}")]
fn then_usuario_migrado_tiene_rol(world: &mut ErpWorld, rol_esperado: String) {
    let db = world.db.as_ref().expect("Database abierta");
    db.reader()
        .query_blocking(|conn| {
            let rol: String = conn.query_row(
                "SELECT rol FROM usuarios WHERE username = 'vend_hist'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(rol, rol_esperado);
            Ok(())
        })
        .expect("consultar rol migrado");
}

#[then("la sesión previa del usuario migrado queda revocada")]
fn then_sesion_migrada_revocada(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    db.reader()
        .query_blocking(|conn| {
            let revocada: Option<i64> = conn.query_row(
                "SELECT revocada_ts FROM sesiones WHERE token_hash = 'tok_vend_hist'",
                [],
                |r| r.get(0),
            )?;
            assert!(revocada.is_some(), "sesión de VENDEDOR debe quedar revocada");
            Ok(())
        })
        .expect("consultar sesion revocada");
}

#[then("el Pedido POS histórico conserva su autoría, ítems con monto total intacto")]
fn then_pedido_historico_intacto(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    db.reader()
        .query_blocking(|conn| {
            let (vendedor_id, total): (i64, i64) = conn.query_row(
                "SELECT p.vendedor_id, p.total_centavos
                 FROM pedidos p
                 JOIN usuarios u ON u.id = p.vendedor_id
                 WHERE u.username = 'vend_hist'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            assert!(vendedor_id > 0);
            assert_eq!(total, 2400);
            let items: i64 = conn.query_row(
                "SELECT COUNT(*) FROM pedido_items",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(items, 1);
            Ok(())
        })
        .expect("consultar pedido historico");
}

#[when("se intenta registrar un usuario con rol legado \"VENDEDOR\"")]
async fn when_intenta_registrar_vendedor(world: &mut ErpWorld) {
    let domain_rejected = Role::parse("VENDEDOR").is_none();
    let db = world.ensure_db(5000).clone();
    let sql_rejected = db
        .writer()
        .execute(|conn| {
            let res = conn.execute(
                "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
                 VALUES ('legado_vendedor', 'hash', 'VENDEDOR', 1, 100)",
                [],
            );
            Ok::<bool, erp_mini::db::DbError>(res.is_err())
        })
        .await
        .expect("writer execute");
    world.rbac_rejected = Some(domain_rejected && sql_rejected);
}

#[then("la operación es rechazada por restricción de rol cerrado")]
fn then_operacion_rechazada_rol_cerrado(world: &mut ErpWorld) {
    assert_eq!(world.rbac_rejected, Some(true));
}
