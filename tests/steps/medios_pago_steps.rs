use axum::body::Body;
use axum::http::header::COOKIE;
use axum::http::{Method, Request, StatusCode};
use cucumber::{given, then, when};
use erp_mini::db::medios_pago_repo::{
    crear_medio_pago, listar_medios_pago, obtener_medio_pago_por_codigo,
};
use erp_mini::db::migrations::apply_migrations_up_to;
use erp_mini::db::Database;
use erp_mini::domain::medios_pago::{CrearMedioPagoInput, TipoBaseMedioPago};
use http_body_util::BodyExt;
use serde_json::json;
use tempfile::TempDir;
use tower::ServiceExt;

use super::ErpWorld;

fn encode_form_val(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[given("una base de datos iniciada hasta la migración previa a 0012 con una venta histórica confirmada")]
async fn given_db_pre_0012_with_historical_sale(world: &mut ErpWorld) {
    let dir = TempDir::new().expect("TempDir");
    let db_path = dir.path().join("erp_pre_0012_bdd.db");
    {
        let conn = rusqlite::Connection::open(&db_path).expect("abrir sqlite");
        conn.pragma_update(None, "foreign_keys", "ON").unwrap();
        apply_migrations_up_to(&conn, 11).expect("aplicar migraciones hasta 0011");

        conn.execute(
            "INSERT INTO usuarios (username, password_hash, rol, activo, creado_ts)
             VALUES ('caja_hist', 'h1', 'CAJA', 1, 100)",
            [],
        )
        .unwrap();
        let uid = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO caja_turnos (usuario_id, abierto_ts, fondo_inicial_centavos, estado)
             VALUES (?1, 100, 1000, 'ABIERTO')",
            [uid],
        )
        .unwrap();
        let tid = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO ventas (idempotency_key, turno_id, usuario_id, total_centavos, creado_ts)
             VALUES ('bdd-hist-0012', ?1, ?2, 15000, 100)",
            rusqlite::params![tid, uid],
        )
        .unwrap();
    }
    world.temp_dir = Some(dir);
    world.db_path = Some(db_path);
}

#[when("se aplica la migración 0012 del catálogo de pagos")]
async fn when_apply_migration_0012(world: &mut ErpWorld) {
    let db_path = world.db_path.as_ref().expect("db_path");
    let db = Database::open(db_path, 5000).expect("abrir Database con migración 0012");
    world.db = Some(db);
}

#[then("existen los medios de pago semilla activos con sus configuraciones iniciales")]
async fn then_seed_medios_pago_exist(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database");
    let medios = listar_medios_pago(db, true).await.expect("listar medios");
    for code in [
        "EFECTIVO",
        "DEBITO",
        "TRANSFERENCIA_QR",
        "CREDITO_1",
        "CREDITO_3",
        "CREDITO_6",
        "CUENTA_CORRIENTE",
    ] {
        assert!(
            medios.iter().any(|m| m.codigo == code && m.activo),
            "falta medio semilla activo: {code}"
        );
    }
}

#[then("la venta histórica conserva intacto su total original con recargo cero")]
async fn then_historical_sale_intact(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database");
    let (sub, rec, tot): (i64, i64, i64) = db
        .reader()
        .query(|conn| {
            Ok(conn.query_row(
                "SELECT subtotal_neto_centavos, recargo_total_centavos, total_centavos
                 FROM ventas WHERE idempotency_key = 'bdd-hist-0012'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?)
        })
        .await
        .expect("consultar venta histórica");
    assert_eq!((sub, rec, tot), (15000, 0, 15000));
}

#[when(expr = "actualiza por HTMX el medio {string} con recargo {string} % más costo fijo {string} $")]
async fn when_update_medio_htmx(
    world: &mut ErpWorld,
    codigo: String,
    recargo_pct: String,
    costo_pesos: String,
) {
    let db = world.db.as_ref().expect("Database");
    let medio = obtener_medio_pago_por_codigo(db, codigo)
        .await
        .expect("buscar medio")
        .expect("medio existente");

    let mut form = format!(
        "nombre={}&recargo_porcentaje={}&costo_fijo_pesos={}&activo=1",
        encode_form_val(&medio.nombre),
        encode_form_val(&recargo_pct),
        encode_form_val(&costo_pesos),
    );
    if let Some(c) = medio.cuotas {
        form.push_str(&format!("&cuotas={c}"));
    }
    if medio.requiere_cuenta_transferencia {
        form.push_str("&requiere_cuenta_transferencia=1");
    }
    if medio.requiere_cliente {
        form.push_str("&requiere_cliente=1");
    }

    let cookie = world.session_cookie.clone().expect("session_cookie");
    let app = world.build_app();
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/admin/medios-pago/{}", medio.id))
        .header(COOKIE, cookie)
        .header("HX-Request", "true")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(form))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    world.last_http_status = Some(status);
    world.last_html = Some(String::from_utf8_lossy(&bytes).to_string());
}

#[then("la respuesta HTMX devuelve el fragmento actualizado de la fila sin JSON crudo")]
async fn then_htmx_row_fragment(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::OK));
    let html = world.last_html.as_deref().expect("last_html");
    assert!(html.contains("<tr id=\"medio-pago-"), "esperaba fila <tr>");
    assert!(!html.trim_start().starts_with('{'), "no debe devolver JSON crudo");
}

#[then(expr = "el medio {string} persiste con {int} Basis Points más {int} centavos fijos")]
async fn then_medio_persists(
    world: &mut ErpWorld,
    codigo: String,
    expected_bp: i64,
    expected_fijo: i64,
) {
    let db = world.db.as_ref().expect("Database");
    let medio = obtener_medio_pago_por_codigo(db, codigo)
        .await
        .expect("buscar medio")
        .expect("medio existente");
    assert_eq!(medio.recargo_bp, expected_bp);
    assert_eq!(medio.costo_fijo_centavos, expected_fijo);
}

#[when(expr = "crea el medio de pago {string} tipo {string} en {int} cuota con recargo {string} %")]
async fn when_create_medio_pago(
    world: &mut ErpWorld,
    codigo: String,
    tipo: String,
    cuotas: i64,
    recargo_pct: String,
) {
    let form = format!(
        "codigo={}&nombre={}&tipo_base={}&cuotas={}&recargo_porcentaje={}&costo_fijo_pesos=0%2C00&activo=1",
        encode_form_val(&codigo),
        encode_form_val(&codigo),
        encode_form_val(&tipo),
        cuotas,
        encode_form_val(&recargo_pct),
    );
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let app = world.build_app();
    let req = Request::builder()
        .method(Method::POST)
        .uri("/admin/medios-pago")
        .header(COOKIE, cookie)
        .header("HX-Request", "true")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(Body::from(form))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    world.last_http_status = Some(status);
    world.last_html = Some(String::from_utf8_lossy(&bytes).to_string());
}

#[then(expr = "el medio {string} queda registrado activo en el catálogo")]
async fn then_medio_registered_active(world: &mut ErpWorld, codigo: String) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let db = world.db.as_ref().expect("Database");
    let medio = obtener_medio_pago_por_codigo(db, codigo)
        .await
        .expect("buscar medio")
        .expect("medio creado");
    assert!(medio.activo);
}

#[then("la vista advierte el cumplimiento legal para tarjeta en 1 cuota con recargo distinto de cero")]
async fn then_legal_warning_visible(world: &mut ErpWorld) {
    let html = world.last_html.as_deref().expect("last_html");
    assert!(
        html.contains("Ley 25.065") && html.contains("role=\"note\""),
        "debe mostrar advertencia legal en 1 cuota"
    );
}

#[when("intenta modificar un medio de pago en el panel administrativo")]
async fn when_caja_attempts_modify_medio(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database");
    let medio = obtener_medio_pago_por_codigo(db, "EFECTIVO".to_string())
        .await
        .expect("buscar")
        .expect("EFECTIVO");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let app = world.build_app();
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/admin/medios-pago/{}", medio.id))
        .header(COOKIE, cookie)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "nombre": "Hack",
                "recargo_bp": 500,
                "costo_fijo_centavos": 0,
                "activo": true
            })
            .to_string(),
        ))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    world.last_http_status = Some(resp.status());
}

#[then("el acceso administrativo es denegado por falta de permisos")]
async fn then_admin_access_denied(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::FORBIDDEN));
}

#[when(expr = "intenta desactivar el único medio de pago de tipo {string} activo")]
async fn when_attempts_deactivate_last_efectivo(world: &mut ErpWorld, tipo: String) {
    let db = world.db.as_ref().expect("Database");
    let medios = listar_medios_pago(db, true).await.expect("listar");
    let target = medios
        .into_iter()
        .find(|m| m.tipo_base.as_str() == tipo)
        .expect("medio activo del tipo");
    let cookie = world.session_cookie.clone().expect("session_cookie");
    let app = world.build_app();
    let req = Request::builder()
        .method(Method::POST)
        .uri(format!("/admin/medios-pago/{}", target.id))
        .header(COOKIE, cookie)
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "nombre": target.nombre,
                "recargo_bp": target.recargo_bp,
                "costo_fijo_centavos": target.costo_fijo_centavos,
                "activo": false
            })
            .to_string(),
        ))
        .unwrap();
    let resp = app.oneshot(req).await.unwrap();
    world.last_http_status = Some(resp.status());
}

#[then("la operación sobre medios de pago es rechazada manteniendo al menos un efectivo activo")]
async fn then_rejected_keeping_efectivo(world: &mut ErpWorld) {
    assert_eq!(world.last_http_status, Some(StatusCode::UNPROCESSABLE_ENTITY));
    let db = world.db.as_ref().expect("Database");
    let medios = listar_medios_pago(db, true).await.expect("listar");
    assert!(
        medios
            .iter()
            .any(|m| m.tipo_base == TipoBaseMedioPago::Efectivo && m.activo),
        "debe permanecer al menos un EFECTIVO activo"
    );
}

async fn ensure_configured_medio(
    world: &mut ErpWorld,
    codigo: String,
    tipo: String,
    recargo_bp: i64,
    costo_fijo_centavos: i64,
    cuotas: Option<i64>,
) {
    let db = world.db.as_ref().expect("Database");
    let tipo_base = TipoBaseMedioPago::parse(&tipo).expect("tipo_base válido");
    if let Some(existing) = obtener_medio_pago_por_codigo(db, codigo.clone())
        .await
        .expect("buscar")
    {
        erp_mini::db::medios_pago_repo::actualizar_medio_pago(
            db,
            existing.id,
            erp_mini::domain::medios_pago::ActualizarMedioPagoInput {
                nombre: existing.nombre,
                recargo_bp,
                costo_fijo_centavos,
                cuotas,
                requiere_cuenta_transferencia: tipo_base == TipoBaseMedioPago::Transferencia,
                requiere_cliente: tipo_base == TipoBaseMedioPago::CuentaCorriente,
                activo: true,
                orden: Some(existing.orden),
            },
        )
        .await
        .expect("actualizar medio existente");
    } else {
        crear_medio_pago(
            db,
            CrearMedioPagoInput {
                codigo: codigo.clone(),
                nombre: codigo,
                tipo_base,
                recargo_bp,
                costo_fijo_centavos,
                cuotas,
                requiere_cuenta_transferencia: tipo_base == TipoBaseMedioPago::Transferencia,
                requiere_cliente: tipo_base == TipoBaseMedioPago::CuentaCorriente,
                activo: true,
                orden: 50,
            },
        )
        .await
        .expect("crear medio");
    }
}

#[given(expr = "un medio activo {string} tipo {string} con {int} Basis Points más {int} centavos fijos en {int} cuotas")]
async fn given_active_medio_with_cuotas(
    world: &mut ErpWorld,
    codigo: String,
    tipo: String,
    recargo_bp: i64,
    costo_fijo: i64,
    cuotas: i64,
) {
    ensure_configured_medio(world, codigo, tipo, recargo_bp, costo_fijo, Some(cuotas)).await;
}

#[given(expr = "un medio activo {string} tipo {string} con {int} Basis Points más {int} centavos fijos")]
async fn given_active_medio_no_cuotas(
    world: &mut ErpWorld,
    codigo: String,
    tipo: String,
    recargo_bp: i64,
    costo_fijo: i64,
) {
    ensure_configured_medio(world, codigo, tipo, recargo_bp, costo_fijo, None).await;
}

#[when(expr = "confirma una venta de {int} Mili-unidad usando el medio configurado {string}")]
async fn when_confirm_sale_with_configured_medio(
    world: &mut ErpWorld,
    cantidad_mili: i64,
    codigo: String,
) {
    let db = world.db.as_ref().expect("Database");
    let prod_id = world.producto_id.expect("producto_id");
    let precio: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT precio_venta_centavos FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("precio producto");

    let monto_base = (cantidad_mili * precio) / 1000;
    let medio = obtener_medio_pago_por_codigo(db, codigo.clone())
        .await
        .expect("buscar medio")
        .expect("medio existente");

    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-mp-{codigo}-{cantidad_mili}"),
                "items": [{ "producto_id": prod_id, "cantidad_mili": cantidad_mili, "descuento_bp": 0 }],
                "pagos": [{
                    "medio": medio.tipo_base.as_str(),
                    "medio_pago_id": medio.id,
                    "monto_centavos": monto_base
                }]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.venta_id = val["venta_id"].as_i64();
}

#[then(expr = "la venta registra subtotal neto {int} centavos, recargo {int} centavos, total {int} centavos")]
async fn then_sale_records_breakdown(
    world: &mut ErpWorld,
    sub: i64,
    recargo: i64,
    total: i64,
) {
    assert_eq!(world.last_http_status, Some(StatusCode::CREATED));
    let val = world.last_json.as_ref().expect("last_json");
    assert_eq!(val["subtotal_neto_centavos"].as_i64(), Some(sub));
    assert_eq!(val["recargo_total_centavos"].as_i64(), Some(recargo));
    assert_eq!(val["total_centavos"].as_i64(), Some(total));
}

#[then(expr = "el pago persiste medio_pago_id, recargo_bp {int}, costo_fijo_centavos {int}, recargo_centavos {int}")]
async fn then_payment_persists_breakdown(
    world: &mut ErpWorld,
    recargo_bp: i64,
    costo_fijo: i64,
    recargo_centavos: i64,
) {
    let venta_id = world.venta_id.expect("venta_id");
    let db = world.db.as_ref().expect("Database");
    let (mp_id, r_bp, c_fijo, r_ctv): (Option<i64>, i64, i64, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT medio_pago_id, recargo_bp, costo_fijo_centavos, recargo_centavos
                 FROM venta_pagos WHERE venta_id = ?1 LIMIT 1",
                [venta_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?)
        })
        .await
        .expect("consultar venta_pagos");
    assert!(mp_id.is_some());
    assert_eq!((r_bp, c_fijo, r_ctv), (recargo_bp, costo_fijo, recargo_centavos));
}

#[when(expr = "confirma una venta combinada de {int} centavos en {string} más {int} centavos en {string}")]
async fn when_confirm_combined_sale(
    world: &mut ErpWorld,
    monto1: i64,
    cod1: String,
    monto2: i64,
    cod2: String,
) {
    let db = world.db.as_ref().expect("Database");
    let prod_id = world.producto_id.expect("producto_id");
    let m1 = obtener_medio_pago_por_codigo(db, cod1)
        .await
        .expect("m1")
        .expect("m1");
    let m2 = obtener_medio_pago_por_codigo(db, cod2)
        .await
        .expect("m2")
        .expect("m2");

    let mut p1 = json!({
        "medio": m1.tipo_base.as_str(),
        "medio_pago_id": m1.id,
        "monto_centavos": monto1
    });
    if m1.requiere_cuenta_transferencia {
        p1["cuenta_destino_id"] = json!(world.cuenta_transferencia_id.expect("cuenta_transferencia_id"));
    }

    let mut p2 = json!({
        "medio": m2.tipo_base.as_str(),
        "medio_pago_id": m2.id,
        "monto_centavos": monto2
    });
    if m2.requiere_cuenta_transferencia {
        p2["cuenta_destino_id"] = json!(world.cuenta_transferencia_id.expect("cuenta_transferencia_id"));
    }

    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": "bdd-mp-combinada",
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [p1, p2]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val.clone());
    world.venta_id = val["venta_id"].as_i64();
}

#[when(expr = "intenta confirmar una venta usando un medio de pago configurado con {string}")]
async fn when_attempts_sale_invalid_medio(world: &mut ErpWorld, condicion: String) {
    let db = world.db.as_ref().expect("Database");
    let prod_id = world.producto_id.expect("producto_id");
    let stock_antes: i64 = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili FROM productos WHERE id = ?1",
                [prod_id],
                |r| r.get(0),
            )?)
        })
        .await
        .expect("stock_antes");
    world.stock_antes = Some(stock_antes);

    let pago = match condicion.as_str() {
        "medio inactivo" => {
            let inactivo = crear_medio_pago(
                db,
                CrearMedioPagoInput {
                    codigo: "MEDIO_INACTIVO".to_string(),
                    nombre: "Inactivo".to_string(),
                    tipo_base: TipoBaseMedioPago::Tarjeta,
                    recargo_bp: 0,
                    costo_fijo_centavos: 0,
                    cuotas: Some(1),
                    requiere_cuenta_transferencia: false,
                    requiere_cliente: false,
                    activo: false,
                    orden: 99,
                },
            )
            .await
            .expect("crear medio inactivo");
            json!({
                "medio": "TARJETA",
                "medio_pago_id": inactivo.id,
                "monto_centavos": 10_000
            })
        }
        "requiere cliente sin cliente_id" => {
            let cc = obtener_medio_pago_por_codigo(db, "CUENTA_CORRIENTE".to_string())
                .await
                .expect("buscar")
                .expect("CUENTA_CORRIENTE");
            json!({
                "medio": "CUENTA_CORRIENTE",
                "medio_pago_id": cc.id,
                "monto_centavos": 10_000
            })
        }
        "requiere cuenta sin destino" => {
            let tx = obtener_medio_pago_por_codigo(db, "TRANSFERENCIA_QR".to_string())
                .await
                .expect("buscar")
                .expect("TRANSFERENCIA_QR");
            json!({
                "medio": "TRANSFERENCIA",
                "medio_pago_id": tx.id,
                "monto_centavos": 10_000
            })
        }
        other => panic!("condición inválida desconocida: {other}"),
    };

    let cookie = world.caja_cookie.clone().expect("caja_cookie");
    let (st, val) = world
        .post_json(
            "/caja/ventas",
            &cookie,
            json!({
                "idempotency_key": format!("bdd-mp-err-{condicion}"),
                "items": [{ "producto_id": prod_id, "cantidad_mili": 1000, "descuento_bp": 0 }],
                "pagos": [pago]
            }),
        )
        .await;
    world.last_http_status = Some(st);
    world.last_json = Some(val);
}
