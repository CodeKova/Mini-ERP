use axum::body::Body;
use axum::http::header::{ACCEPT, COOKIE};
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use super::ErpWorld;

async fn ensure_pedido_pendiente_para_papelera(world: &mut ErpWorld) -> (i64, String) {
    let cookie = world
        .session_cookie
        .clone()
        .or_else(|| world.caja_cookie.clone())
        .or_else(|| world.vendedor_cookie.clone())
        .expect("session_cookie");

    if let Some(pid) = world.pedido_id {
        return (pid, cookie);
    }

    let prod_id = if let Some(p) = world.producto_id {
        p
    } else {
        let db = world.ensure_db(5000).clone();
        let p = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts)
                     VALUES ('Producto Papelera', 'producto papelera', 'UN', 0, 5000, 1000, 5000, 5000, 10000, 1, 1000)",
                    [],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .expect("crear producto papelera");
        world.producto_id = Some(p);
        p
    };

    let (st, val) = world
        .post_json(
            "/pos/pedidos",
            &cookie,
            json!({
                "items": [{
                    "producto_id": prod_id,
                    "cantidad_mili": 1000,
                    "descuento_bp": 0
                }]
            }),
        )
        .await;
    assert_eq!(st, StatusCode::CREATED, "crear pedido falló: {val}");
    let pid = val["pedido"]["id"].as_i64().expect("pedido id");
    world.pedido_id = Some(pid);
    (pid, cookie)
}

async fn ensure_caja_cookie(world: &mut ErpWorld) -> String {
    if let Some(c) = world.caja_cookie.clone() {
        return c;
    }
    let db = world.ensure_db(5000).clone();
    let _ = create_user(&db, "caja_pap_tmp", "clave1234", None, Role::Caja).await;
    let (_, tok) = authenticate_user(&db, "caja_pap_tmp", "clave1234", 24)
        .await
        .expect("auth caja_pap_tmp");
    let cookie = format!("erp_session={tok}");
    world.caja_cookie = Some(cookie.clone());
    cookie
}

async fn get_json_with_cookie(world: &ErpWorld, uri: &str, cookie: &str) -> (StatusCode, Value) {
    let app = world.build_app();
    let resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .header(COOKIE, cookie)
                .header(ACCEPT, "application/json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!({ "raw": String::from_utf8_lossy(&bytes) }));
    (status, val)
}

#[when(expr = "el operador envía el Pedido POS a la papelera con motivo {string}")]
async fn when_operador_envia_pedido_a_papelera(world: &mut ErpWorld, motivo: String) {
    let (pedido_id, cookie) = ensure_pedido_pendiente_para_papelera(world).await;
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/papelera"),
            &cookie,
            json!({ "motivo": motivo }),
        )
        .await;
    world.papelera_id = val["id"].as_i64();
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[when(expr = "el operador intenta enviar el Pedido POS a la papelera con motivo {string}")]
async fn when_operador_intenta_enviar_pedido_a_papelera(world: &mut ErpWorld, motivo: String) {
    let (pedido_id, cookie) = ensure_pedido_pendiente_para_papelera(world).await;
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/papelera"),
            &cookie,
            json!({ "motivo": motivo }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[when(expr = "la terminal A envía el Pedido POS a la papelera con motivo {string}")]
async fn when_terminal_a_envia_a_papelera(world: &mut ErpWorld, motivo: String) {
    let pedido_id = world.pedido_id.expect("pedido_id");
    let cookie = ensure_caja_cookie(world).await;
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/papelera"),
            &cookie,
            json!({ "motivo": motivo, "terminal_lock_id": "term-A" }),
        )
        .await;
    world.papelera_id = val["id"].as_i64();
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[when(expr = "la terminal B intenta enviar el Pedido POS a la papelera con motivo {string}")]
async fn when_terminal_b_intenta_enviar_a_papelera(world: &mut ErpWorld, motivo: String) {
    let pedido_id = world.pedido_id.expect("pedido_id");
    let cookie = ensure_caja_cookie(world).await;
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/papelera"),
            &cookie,
            json!({ "motivo": motivo, "terminal_lock_id": "term-B" }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[when(expr = "la terminal B envía el Pedido POS a la papelera con motivo {string}")]
async fn when_terminal_b_envia_a_papelera(world: &mut ErpWorld, motivo: String) {
    let pedido_id = world.pedido_id.expect("pedido_id");
    let cookie = ensure_caja_cookie(world).await;
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/papelera"),
            &cookie,
            json!({ "motivo": motivo, "terminal_lock_id": "term-B" }),
        )
        .await;
    world.papelera_id = val["id"].as_i64();
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el Pedido POS queda en papelera pendiente de revisión con trazabilidad completa")]
async fn then_pedido_en_papelera_con_trazabilidad(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado_revision"], "PENDIENTE_REVISION");
    assert!(val["enviado_por_id"].as_i64().unwrap_or(0) > 0);
    assert!(val["enviado_ts"].as_i64().unwrap_or(0) > 0);

    let pedido_id = world.pedido_id.expect("pedido_id");
    let db = world.db.as_ref().expect("Database abierta");
    let (estado, en_papelera): (String, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado, en_papelera FROM pedidos WHERE id = ?1",
                [pedido_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("consultar pedido");
    assert_eq!(estado, "CANCELADO");
    assert_eq!(en_papelera, 1);
}

#[then("el Pedido POS queda en papelera pendiente de revisión sin bloqueo de terminal")]
async fn then_pedido_en_papelera_sin_bloqueo(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado_revision"], "PENDIENTE_REVISION");

    let pedido_id = world.pedido_id.expect("pedido_id");
    let db = world.db.as_ref().expect("Database abierta");
    let (estado, en_papelera, lock): (String, i64, Option<String>) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado, en_papelera, terminal_lock_id FROM pedidos WHERE id = ?1",
                [pedido_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })
        .await
        .expect("consultar pedido");
    assert_eq!(estado, "CANCELADO");
    assert_eq!(en_papelera, 1);
    assert!(lock.is_none());
}

#[then("el envío del Pedido POS a la papelera es rechazado por motivo inválido")]
fn then_rechazado_motivo_invalido(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
}

#[then("el envío del Pedido POS a la papelera es rechazado por bloqueo vigente")]
fn then_rechazado_bloqueo_vigente(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[then("el envío del Pedido POS a la papelera es rechazado por estado incompatible")]
fn then_rechazado_estado_incompatible(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::CONFLICT));
}

#[then("el Pedido POS permanece en estado pendiente en la cola de Caja")]
async fn then_pedido_permanece_pendiente(world: &mut ErpWorld) {
    let pedido_id = world.pedido_id.expect("pedido_id");
    let db = world.db.as_ref().expect("Database abierta");
    let (estado, en_papelera): (String, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado, en_papelera FROM pedidos WHERE id = ?1",
                [pedido_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .expect("consultar pedido");
    assert_eq!(estado, "PENDIENTE");
    assert_eq!(en_papelera, 0);
}

#[given(expr = "existe un Pedido POS en papelera pendiente de revisión con motivo {string}")]
async fn given_existe_pedido_en_papelera(world: &mut ErpWorld, motivo: String) {
    let (pedido_id, cookie) = ensure_pedido_pendiente_para_papelera(world).await;
    let (st, val) = world
        .post_json(
            &format!("/caja/pedidos/{pedido_id}/papelera"),
            &cookie,
            json!({ "motivo": motivo }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "enviar a papelera falló: {val}");
    world.papelera_id = val["id"].as_i64();
    world.last_json = Some(val);
}

#[when(expr = "el administrador marca el pedido en papelera como revisado con nota {string}")]
async fn when_admin_marca_revisado(world: &mut ErpWorld, nota: String) {
    let papelera_id = world.papelera_id.expect("papelera_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            &format!("/admin/pedidos-papelera/{papelera_id}/revisar"),
            &cookie,
            json!({ "nota_revision": nota }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el registro en papelera queda en estado revisado con nota guardada")]
fn then_registro_revisado_con_nota(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado_revision"], "REVISADO");
    assert!(val["nota_revision"].as_str().is_some_and(|s| !s.is_empty()));
}

#[when(expr = "el administrador restaura el pedido en papelera con nota {string}")]
async fn when_admin_restaura_pedido(world: &mut ErpWorld, nota: String) {
    let papelera_id = world.papelera_id.expect("papelera_id");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = world
        .post_json(
            &format!("/admin/pedidos-papelera/{papelera_id}/restaurar"),
            &cookie,
            json!({ "nota_revision": nota }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then("el Pedido POS vuelve a estado pendiente sin bloqueo de terminal en la cola de Caja")]
async fn then_pedido_vuelve_a_pendiente_en_cola(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let pedido_id = world.pedido_id.expect("pedido_id");
    let db = world.db.as_ref().expect("Database abierta");
    let (estado, en_papelera, lock): (String, i64, Option<String>) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT estado, en_papelera, terminal_lock_id FROM pedidos WHERE id = ?1",
                [pedido_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })
        .await
        .expect("consultar pedido");
    assert_eq!(estado, "PENDIENTE");
    assert_eq!(en_papelera, 0);
    assert!(lock.is_none());
}

#[then("el registro en papelera queda en estado restaurado conservando el motivo original")]
fn then_registro_restaurado_conserva_motivo(world: &mut ErpWorld) {
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["estado_revision"], "RESTAURADO");
    assert!(val["motivo"].as_str().is_some_and(|s| !s.is_empty()));
}

#[then(expr = "existe una entrada en admin_auditoria para la acción {string}")]
async fn then_existe_entrada_admin_auditoria(world: &mut ErpWorld, accion: String) {
    let pedido_id = world.pedido_id.expect("pedido_id").to_string();
    let accion_q = accion.clone();
    let db = world.db.as_ref().expect("Database abierta");
    let count: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT COUNT(*) FROM admin_auditoria WHERE accion = ?1 AND objetivo_tipo = 'pedido' AND objetivo_id = ?2",
                [&accion_q, &pedido_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("consultar admin_auditoria");
    assert!(count >= 1, "se esperaba entrada en admin_auditoria para {accion}");
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[when(expr = "el administrador filtra la bandeja de papelera con el texto {string}")]
async fn when_admin_filtra_bandeja(world: &mut ErpWorld, texto: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let encoded = percent_encode_query(&texto);
    let uri = format!("/admin/pedidos-papelera?estado=TODOS&q={encoded}");
    let (st, val) = get_json_with_cookie(world, &uri, &cookie).await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}

#[then(expr = "la bandeja de papelera muestra el pedido con motivo {string}")]
fn then_bandeja_muestra_pedido(world: &mut ErpWorld, motivo_esperado: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let arr = world
        .last_json
        .as_ref()
        .and_then(|v| v.as_array())
        .expect("respuesta JSON array de papelera");
    assert!(
        arr.iter()
            .any(|item| item["motivo"].as_str() == Some(motivo_esperado.as_str())),
        "no se encontró motivo '{motivo_esperado}' en {arr:?}"
    );
}

#[when(expr = "el operador con rol {string} intenta consultar la bandeja de papelera de administrador")]
async fn when_caja_intenta_consultar_bandeja(world: &mut ErpWorld, _rol: String) {
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let (st, val) = get_json_with_cookie(world, "/admin/pedidos-papelera", &cookie).await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}
