use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE, SET_COOKIE};
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{create_user, reset_admin};
use erp_mini::config::Config;
use erp_mini::db::caja_repo::abrir_turno;
use erp_mini::db::Database;
use erp_mini::domain::money::{
    calcular_costo_aterrizado, calcular_precio_cascada_half_up, BasisPoints, Centavos,
};
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;

async fn setup_app() -> (TempDir, Database, axum::Router, i64, i64) {
    let dir = TempDir::new().unwrap();
    let config = Config {
        db_path: dir.path().join("compras_int.db"),
        cookie_secure: false,
        ..Default::default()
    };
    let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();
    reset_admin(&db, "admin", "admin123").unwrap();
    let admin_id: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT id FROM usuarios WHERE username = 'admin'", [], |r| r.get(0))?))
        .await
        .unwrap();
    create_user(&db, "cajero", "caja123", None, Role::Caja)
        .await
        .unwrap();
    create_user(&db, "vendedor", "vend123", None, Role::Vendedor)
        .await
        .unwrap();

    let prod_id = db
        .writer()
        .execute(|conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, stock_mili, costo_neto_centavos, precio_venta_centavos, creado_ts)
                 VALUES ('Taladro 13mm', 'taladro 13mm', 1000, 8000, 11000, 1000)",
                [],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .unwrap();

    let app = build_router(AppState::new(
        db.clone(),
        config,
        TemplateEngine::new().unwrap(),
    ));
    (dir, db, app, admin_id, prod_id)
}

async fn login(app: &axum::Router, user: &str, pass: &str) -> String {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/login")
                .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("username={user}&password={pass}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    res.headers()
        .get(SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string()
}

async fn post_json(
    app: &axum::Router,
    uri: &str,
    cookie: &str,
    payload: Value,
) -> (StatusCode, String) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(CONTENT_TYPE, "application/json")
                .header(COOKIE, cookie)
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

async fn get_req(app: &axum::Router, uri: &str, cookie: &str) -> (StatusCode, String) {
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(uri)
                .header(COOKIE, cookie)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

#[tokio::test]
async fn flujo_completo_compras_precios_ganancia_objetivo_e_idempotencia() {
    let (_dir, db, app, _admin_id, prod_id) = setup_app().await;
    let admin_cookie = login(&app, "admin", "admin123").await;

    // Regla cascada Half-Up
    assert_eq!(
        calcular_precio_cascada_half_up(
            Centavos(10_000),
            BasisPoints(0),
            BasisPoints(2500),
            BasisPoints(1000)
        )
        .unwrap(),
        Centavos(13_800)
    );

    // Crear proveedor
    let (st_p, body_p) = post_json(
        &app,
        "/admin/proveedores",
        &admin_cookie,
        json!({
            "razon_social": "Ferretera Sur",
            "cuit": "30-70000001-9",
            "telefono": "1155550000"
        }),
    )
    .await;
    assert_eq!(st_p, StatusCode::CREATED);
    let prov: Value = serde_json::from_str(&body_p).unwrap();
    let prov_id = prov["id"].as_i64().unwrap();

    // Configurar Ganancia Objetivo 3000 bp (30%)
    let (st_go, _) = post_json(
        &app,
        &format!("/admin/productos/{prod_id}/ganancia-objetivo"),
        &admin_cookie,
        json!({ "ganancia_objetivo_bp": 3000 }),
    )
    .await;
    assert_eq!(st_go, StatusCode::OK);

    // Confirmar factura: 2 bultos x 5 = 10 unidades, costo 10000, flete 1000, IVA 2100, percep 5000
    let factura_payload = json!({
        "idempotency_key": "fac-int-001",
        "proveedor_id": prov_id,
        "tipo_comp": "A",
        "nro_comp": "0001-00000123",
        "ganancia_encabezado_bp": 2000,
        "percepciones_centavos": 5000,
        "items": [{
            "producto_id": prod_id,
            "cantidad_bultos": 2,
            "unidades_por_bulto": 5,
            "costo_neto_centavos": 10000,
            "iva_bp": 2100,
            "flete_bp": 1000
        }]
    });
    let (st_f1, body_f1) = post_json(
        &app,
        "/admin/compras/facturas",
        &admin_cookie,
        factura_payload.clone(),
    )
    .await;
    assert_eq!(st_f1, StatusCode::CREATED);
    let f1: Value = serde_json::from_str(&body_f1).unwrap();
    assert_eq!(f1["total_centavos"], 126_000);
    assert_eq!(f1["saldo_pendiente_centavos"], 126_000);
    assert_eq!(f1["items"][0]["precio_final_centavos"], 17_300);
    assert_eq!(f1["items"][0]["ganancia_desde_objetivo"], true);

    // Reintento idempotente -> 200 OK sin duplicar stock
    let (st_f1_rep, body_f1_rep) = post_json(
        &app,
        "/admin/compras/facturas",
        &admin_cookie,
        factura_payload,
    )
    .await;
    assert_eq!(st_f1_rep, StatusCode::OK);
    let f1_rep: Value = serde_json::from_str(&body_f1_rep).unwrap();
    assert_eq!(f1_rep["reused"], true);

    // Conflicto mismo idempotency_key con otro payload -> 409
    let (st_conf, _) = post_json(
        &app,
        "/admin/compras/facturas",
        &admin_cookie,
        json!({
            "idempotency_key": "fac-int-001",
            "proveedor_id": prov_id,
            "tipo_comp": "A",
            "nro_comp": "0001-00000999",
            "ganancia_encabezado_bp": 2000,
            "percepciones_centavos": 0,
            "items": [{
                "producto_id": prod_id,
                "cantidad_bultos": 1,
                "unidades_por_bulto": 1,
                "costo_neto_centavos": 10000,
                "iva_bp": 2100,
                "flete_bp": 0
            }]
        }),
    )
    .await;
    assert_eq!(st_conf, StatusCode::CONFLICT);

    // Override manual local aplica solo a la factura sin mutar Ganancia Objetivo (3000)
    let (st_ov, body_ov) = post_json(
        &app,
        "/admin/compras/facturas",
        &admin_cookie,
        json!({
            "idempotency_key": "fac-int-002",
            "proveedor_id": prov_id,
            "tipo_comp": "A",
            "nro_comp": "0001-00000124",
            "ganancia_encabezado_bp": 2000,
            "percepciones_centavos": 0,
            "items": [{
                "producto_id": prod_id,
                "cantidad_bultos": 1,
                "unidades_por_bulto": 1,
                "costo_neto_centavos": 10000,
                "iva_bp": 0,
                "flete_bp": 0,
                "ganancia_override_bp": 2500
            }]
        }),
    )
    .await;
    assert_eq!(st_ov, StatusCode::CREATED);
    let ov: Value = serde_json::from_str(&body_ov).unwrap();
    assert_eq!(ov["items"][0]["precio_final_centavos"], 12_500);
    assert_eq!(ov["items"][0]["ganancia_desde_objetivo"], false);

    let (stock, ganancia_obj): (i64, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili, ganancia_objetivo_bp FROM productos WHERE id = ?1",
                [prod_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(stock, 12_000);
    assert_eq!(ganancia_obj, 3000);
}

#[tokio::test]
async fn rbac_pagos_con_caja_anulacion_y_comparador_aterrizado() {
    let (_dir, db, app, admin_id, prod_id) = setup_app().await;
    let admin_cookie = login(&app, "admin", "admin123").await;
    let caja_cookie = login(&app, "cajero", "caja123").await;
    let vend_cookie = login(&app, "vendedor", "vend123").await;

    // RBAC: CAJA y VENDEDOR reciben 403
    for c in [&caja_cookie, &vend_cookie] {
        let (st, _) = get_req(&app, "/admin/compras", c).await;
        assert_eq!(st, StatusCode::FORBIDDEN);
        let (st2, _) = post_json(
            &app,
            "/admin/proveedores",
            c,
            json!({ "razon_social": "NoPermitido" }),
        )
        .await;
        assert_eq!(st2, StatusCode::FORBIDDEN);
    }

    // Crear dos proveedores (Alfa y Beta)
    let (_, b_alfa) = post_json(
        &app,
        "/admin/proveedores",
        &admin_cookie,
        json!({ "razon_social": "Alfa" }),
    )
    .await;
    let alfa_id = serde_json::from_str::<Value>(&b_alfa).unwrap()["id"]
        .as_i64()
        .unwrap();

    let (_, b_beta) = post_json(
        &app,
        "/admin/proveedores",
        &admin_cookie,
        json!({ "razon_social": "Beta" }),
    )
    .await;
    let beta_id = serde_json::from_str::<Value>(&b_beta).unwrap()["id"]
        .as_i64()
        .unwrap();

    // Compras Alfa (costo 10000, flete 1500, IVA 2100 -> aterrizado 13915)
    let (st_a, b_fa) = post_json(
        &app,
        "/admin/compras/facturas",
        &admin_cookie,
        json!({
            "idempotency_key": "cmp-alfa",
            "proveedor_id": alfa_id,
            "tipo_comp": "A",
            "nro_comp": "0001-00000010",
            "ganancia_encabezado_bp": 3000,
            "percepciones_centavos": 0,
            "items": [{
                "producto_id": prod_id,
                "cantidad_bultos": 1,
                "unidades_por_bulto": 10,
                "costo_neto_centavos": 10000,
                "iva_bp": 2100,
                "flete_bp": 1500
            }]
        }),
    )
    .await;
    assert_eq!(st_a, StatusCode::CREATED);
    let fac_alfa_id = serde_json::from_str::<Value>(&b_fa).unwrap()["factura_id"]
        .as_i64()
        .unwrap();

    // Compras Beta (costo 10500, flete 0, IVA 2100 -> aterrizado 12705)
    let (st_b, b_fb) = post_json(
        &app,
        "/admin/compras/facturas",
        &admin_cookie,
        json!({
            "idempotency_key": "cmp-beta",
            "proveedor_id": beta_id,
            "tipo_comp": "B",
            "nro_comp": "0002-00000020",
            "ganancia_encabezado_bp": 3000,
            "percepciones_centavos": 0,
            "items": [{
                "producto_id": prod_id,
                "cantidad_bultos": 1,
                "unidades_por_bulto": 5,
                "costo_neto_centavos": 10500,
                "iva_bp": 2100,
                "flete_bp": 0
            }]
        }),
    )
    .await;
    assert_eq!(st_b, StatusCode::CREATED);
    let fac_beta_id = serde_json::from_str::<Value>(&b_fb).unwrap()["factura_id"]
        .as_i64()
        .unwrap();

    // Comparador prioriza Beta (12705) sobre Alfa (13915)
    let (st_cmp, b_cmp) = get_req(
        &app,
        &format!("/admin/productos/{prod_id}/comparador"),
        &admin_cookie,
    )
    .await;
    assert_eq!(st_cmp, StatusCode::OK);
    let cmp: Vec<Value> = serde_json::from_str(&b_cmp).unwrap();
    assert_eq!(cmp[0]["razon_social"], "Beta");
    assert_eq!(
        cmp[0]["costo_aterrizado_centavos"],
        calcular_costo_aterrizado(Centavos(10_500), BasisPoints(0), BasisPoints(2100))
            .unwrap()
            .0
    );
    assert_eq!(cmp[1]["razon_social"], "Alfa");
    assert_eq!(cmp[1]["costo_aterrizado_centavos"], 13_915);

    // Anulación de fac_beta sin pagos ni ventas -> restaura stock y bloquea recarga del mismo número
    let (st_an, _) = post_json(
        &app,
        &format!("/admin/compras/facturas/{fac_beta_id}/anular"),
        &admin_cookie,
        json!({ "motivo": "Carga duplicada" }),
    )
    .await;
    assert_eq!(st_an, StatusCode::OK);

    let (st_rec, _) = post_json(
        &app,
        "/admin/compras/facturas",
        &admin_cookie,
        json!({
            "idempotency_key": "cmp-beta-recarga",
            "proveedor_id": beta_id,
            "tipo_comp": "B",
            "nro_comp": "0002-00000020",
            "ganancia_encabezado_bp": 3000,
            "percepciones_centavos": 0,
            "items": [{
                "producto_id": prod_id,
                "cantidad_bultos": 1,
                "unidades_por_bulto": 1,
                "costo_neto_centavos": 10500,
                "iva_bp": 2100,
                "flete_bp": 0
            }]
        }),
    )
    .await;
    assert_eq!(st_rec, StatusCode::CONFLICT);

    // Pago en efectivo descontando de Caja sin turno abierto -> 409
    let (st_sin_turno, _) = post_json(
        &app,
        "/admin/proveedores/pagos",
        &admin_cookie,
        json!({
            "idempotency_key": "pago-int-1",
            "factura_id": fac_alfa_id,
            "monto_centavos": 35000,
            "medio": "EFECTIVO",
            "descontar_de_caja": true
        }),
    )
    .await;
    assert_eq!(st_sin_turno, StatusCode::CONFLICT);

    // Abrir turno de caja del admin y pagar en efectivo -> 201 + RETIRO
    abrir_turno(&db, admin_id, 100_000).await.unwrap();
    let (st_pago, b_pago) = post_json(
        &app,
        "/admin/proveedores/pagos",
        &admin_cookie,
        json!({
            "idempotency_key": "pago-int-1",
            "factura_id": fac_alfa_id,
            "monto_centavos": 35000,
            "medio": "EFECTIVO",
            "descontar_de_caja": true
        }),
    )
    .await;
    assert_eq!(st_pago, StatusCode::CREATED);
    let pago: Value = serde_json::from_str(&b_pago).unwrap();
    assert!(pago["caja_movimiento_id"].as_i64().is_some());
    assert_eq!(pago["saldo_pendiente_restante_centavos"], 121_000 - 35_000);

    // Reintento idempotente del pago -> 200 OK
    let (st_pago_rep, b_pago_rep) = post_json(
        &app,
        "/admin/proveedores/pagos",
        &admin_cookie,
        json!({
            "idempotency_key": "pago-int-1",
            "factura_id": fac_alfa_id,
            "monto_centavos": 35000,
            "medio": "EFECTIVO",
            "descontar_de_caja": true
        }),
    )
    .await;
    assert_eq!(st_pago_rep, StatusCode::OK);
    let pago_rep: Value = serde_json::from_str(&b_pago_rep).unwrap();
    assert_eq!(pago_rep["reused"], true);
}
