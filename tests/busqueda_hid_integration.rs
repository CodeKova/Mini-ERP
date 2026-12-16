use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user};
use erp_mini::config::Config;
use erp_mini::db::Database;
use erp_mini::domain::catalogo::normalizar_texto_busqueda;
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::Value;
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_app(hid_max_interval_ms: u64) -> (TempDir, Database, axum::Router, String, String, String) {
    let dir = TempDir::new().unwrap();
    let config = Config {
        db_path: dir.path().join("int-cat.db"),
        hid_max_interval_ms,
        ..Default::default()
    };
    let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();

    create_user(&db, "admin_i", "Pass#1234", None, Role::Admin)
        .await
        .unwrap();
    create_user(&db, "caja_i", "Pass#1234", None, Role::Caja)
        .await
        .unwrap();
    create_user(&db, "vend_i", "Pass#1234", None, Role::Vendedor)
        .await
        .unwrap();

    let (_, adm_tok) = authenticate_user(&db, "admin_i", "Pass#1234", 12)
        .await
        .unwrap();
    let (_, caja_tok) = authenticate_user(&db, "caja_i", "Pass#1234", 12)
        .await
        .unwrap();
    let (_, vend_tok) = authenticate_user(&db, "vend_i", "Pass#1234", 12)
        .await
        .unwrap();

    let app = build_router(AppState::new(
        db.clone(),
        config,
        TemplateEngine::new().unwrap(),
    ));

    (
        dir,
        db,
        app,
        format!("erp_session={adm_tok}"),
        format!("erp_session={caja_tok}"),
        format!("erp_session={vend_tok}"),
    )
}

async fn insert_prod(
    db: &Database,
    nombre: &str,
    sku: Option<&str>,
    activo: bool,
    fraccion: bool,
    precio: i64,
    stock: i64,
) -> i64 {
    let nombre_s = nombre.to_string();
    let norm = normalizar_texto_busqueda(nombre);
    let sku_s = sku.map(|s| s.to_ascii_uppercase());
    db.writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, precio_venta_centavos, activo, creado_ts)
                 VALUES (?1, ?2, 'UN', ?3, ?4, ?5, ?6, 1700000000)",
                params![
                    nombre_s,
                    norm,
                    if fraccion { 1 } else { 0 },
                    stock,
                    precio,
                    if activo { 1 } else { 0 }
                ],
            )?;
            let pid = conn.last_insert_rowid();
            if let Some(code) = sku_s {
                conn.execute(
                    "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, 'SKU')",
                    params![pid, code],
                )?;
            }
            Ok(pid)
        })
        .await
        .unwrap()
}

async fn get_req(app: &axum::Router, uri: &str, cookie: &str, hx: bool) -> (StatusCode, String) {
    let mut builder = Request::builder().uri(uri).header(COOKIE, cookie);
    if hx {
        builder = builder.header("HX-Request", "true");
    }
    let resp = app
        .clone()
        .oneshot(builder.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).to_string())
}

#[tokio::test]
async fn busqueda_fts5_sin_tildes_cortos_simbolos_inactivos_y_limite() {
    let (_dir, db, app, _adm, _caja, vend) = setup_app(65).await;

    insert_prod(&db, "Caño Térmofusión 20mm", Some("CAN-20"), true, false, 1500, 5000).await;
    insert_prod(&db, "Tornillo A4 Inox", Some("A4-10"), true, false, 200, 10000).await;
    insert_prod(&db, "Codo 1/2\" M8-20", Some("M8-20"), true, false, 900, 4000).await;
    insert_prod(&db, "Adhesivo Discontinuado", Some("DISC-01"), false, false, 500, 1000).await;

    for i in 0..25 {
        insert_prod(
            &db,
            &format!("Arandela Galvanizada {i:02}"),
            Some(&format!("ARAN-{i:02}")),
            true,
            false,
            100,
            1000,
        )
        .await;
    }

    let (st, body) = get_req(&app, "/pos/productos/buscar?q=cano", &vend, false).await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["items"][0]["nombre"], "Caño Térmofusión 20mm");

    let (st, body) = get_req(&app, "/pos/productos/buscar?q=A4", &vend, false).await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["items"][0]["nombre"], "Tornillo A4 Inox");

    let (st, body) = get_req(&app, "/pos/productos/buscar?q=1%2F2%22%20M8-20", &vend, false).await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["items"][0]["nombre"], "Codo 1/2\" M8-20");

    let (st, body) = get_req(&app, "/pos/productos/buscar?q=Discontinuado", &vend, false).await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["items"].as_array().unwrap().len(), 0);

    let (st, body) = get_req(&app, "/pos/productos/buscar?q=Arandela", &vend, false).await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["items"].as_array().unwrap().len(), 20);
}

#[tokio::test]
async fn multiples_codigos_normalizacion_conflictos_422_y_baja_fts5() {
    let (_dir, db, app, adm, caja, vend) = setup_app(65).await;

    let p1 = insert_prod(&db, "Pintura Blanca 4L", Some("PINT-4L"), true, false, 8000, 3000).await;
    let p2 = insert_prod(&db, "Rodillo Lana 22cm", Some("ROD-22"), true, false, 2500, 4000).await;

    // Asociar código con espacios y minúsculas -> normaliza preservando ceros
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/admin/productos/{p1}/codigos"))
                .header(COOKIE, &adm)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"codigo":"  00abc-9  ","tipo":"OTRO"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::CREATED);
    let created: Value = serde_json::from_slice(&res.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(created["codigo"], "00ABC-9");
    let codigo_id = created["id"].as_i64().unwrap();

    // Duplicado -> 409 con dueño
    let res_dup = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/admin/productos/{p2}/codigos"))
                .header(COOKIE, &adm)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"codigo":"PINT-4L","tipo":"SKU"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_dup.status(), StatusCode::CONFLICT);
    let dup_v: Value = serde_json::from_slice(&res_dup.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(dup_v["producto_nombre"], "Pintura Blanca 4L");

    // EAN13 inválido -> 422
    let res_422 = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/admin/productos/{p1}/codigos"))
                .header(COOKIE, &adm)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"codigo":"12345","tipo":"EAN13"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_422.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // RBAC: CAJA y VENDEDOR no pueden gestionar códigos
    for role_cookie in [&caja, &vend] {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/productos/{p1}/codigos"))
                    .header(COOKIE, role_cookie)
                    .header(CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"codigo":"NOPE-1","tipo":"SKU"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::FORBIDDEN);
    }

    // Eliminar código y verificar que deja de encontrarse
    let res_del = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri(format!("/admin/productos/{p1}/codigos/{codigo_id}"))
                .header(COOKIE, &adm)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_del.status(), StatusCode::OK);

    let (st, _) = get_req(&app, "/pos/productos/codigo/00ABC-9", &vend, false).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn lookup_exacto_htmx_y_paneles_con_umbral_hid() {
    let (_dir, db, app, adm, caja, vend) = setup_app(85).await;

    insert_prod(&db, "Cable Unipolar 2.5mm", Some("CAB-25"), true, true, 1400, 15000).await;
    insert_prod(&db, "Lámpara Vieja", Some("LAM-OLD"), false, false, 500, 1000).await;

    let (st, body) = get_req(&app, "/pos/productos/codigo/cab-25", &vend, false).await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(v["nombre"], "Cable Unipolar 2.5mm");
    assert_eq!(v["precio_venta_centavos"], 1400);
    assert_eq!(v["stock_mili"], 15000);
    assert_eq!(v["permite_fraccion"], true);

    let (st_inact, _) = get_req(&app, "/pos/productos/codigo/LAM-OLD", &vend, false).await;
    assert_eq!(st_inact, StatusCode::NOT_FOUND);

    let (st_hx, html_hx) = get_req(&app, "/pos/productos/buscar?q=cable", &vend, true).await;
    assert_eq!(st_hx, StatusCode::OK);
    assert!(html_hx.contains("data-permite-fraccion=\"1\""));

    let (st_pos, html_pos) = get_req(&app, "/pos/panel", &vend, false).await;
    assert_eq!(st_pos, StatusCode::OK);
    assert!(html_pos.contains("data-hid-max-interval-ms=\"85\""));

    let (st_caja, html_caja) = get_req(&app, "/caja/panel", &caja, false).await;
    assert_eq!(st_caja, StatusCode::OK);
    assert!(html_caja.contains("data-hid-max-interval-ms=\"85\""));

    let (st_adm, html_adm) = get_req(&app, "/admin/codigos", &adm, false).await;
    assert_eq!(st_adm, StatusCode::OK);
    assert!(html_adm.contains("Lámpara Vieja"));
}
