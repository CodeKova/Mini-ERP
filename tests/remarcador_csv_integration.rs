use axum::body::Body;
use axum::http::header::{CONTENT_TYPE, COOKIE};
use axum::http::{Method, Request, StatusCode};
use erp_mini::auth::rbac::Role;
use erp_mini::auth::session::{authenticate_user, create_user};
use erp_mini::config::Config;
use erp_mini::db::Database;
use erp_mini::domain::catalogo::normalizar_texto_busqueda;
use erp_mini::domain::csv_bridge::UTF8_BOM;
use erp_mini::web::routes::{build_router, AppState};
use erp_mini::web::templates::TemplateEngine;
use http_body_util::BodyExt;
use rusqlite::params;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

async fn setup_app() -> (TempDir, axum::Router, Database, String, String, String) {
    let dir = TempDir::new().unwrap();
    let config = Config {
        db_path: dir.path().join("int-rem-csv.db"),
        ..Default::default()
    };
    let db = Database::open(&config.db_path, config.busy_timeout_ms).unwrap();

    create_user(&db, "admin_int", "Pass#1234", None, Role::Admin)
        .await
        .unwrap();
    create_user(&db, "caja_int", "Pass#1234", None, Role::Caja)
        .await
        .unwrap();
    create_user(&db, "vend_int", "Pass#1234", None, Role::Vendedor)
        .await
        .unwrap();

    let (_, adm_tok) = authenticate_user(&db, "admin_int", "Pass#1234", 12)
        .await
        .unwrap();
    let (_, caja_tok) = authenticate_user(&db, "caja_int", "Pass#1234", 12)
        .await
        .unwrap();
    let (_, vend_tok) = authenticate_user(&db, "vend_int", "Pass#1234", 12)
        .await
        .unwrap();

    let app = build_router(AppState::new(
        db.clone(),
        config,
        TemplateEngine::new().unwrap(),
    ));
    (
        dir,
        app,
        db,
        format!("erp_session={adm_tok}"),
        format!("erp_session={caja_tok}"),
        format!("erp_session={vend_tok}"),
    )
}

async fn json_req(
    app: &axum::Router,
    method: Method,
    uri: &str,
    cookie: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(COOKIE, cookie)
        .header(CONTENT_TYPE, "application/json");
    let req = match body {
        Some(v) => builder.body(Body::from(v.to_string())).unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let resp = app.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let val = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| json!({ "text": String::from_utf8_lossy(&bytes).to_string() }));
    (status, val)
}

#[tokio::test]
async fn flujo_completo_categorias_remarcador_y_csv_con_rbac() {
    let (_dir, app, db, adm, caja, vend) = setup_app().await;

    // 1. RBAC: CAJA y VENDEDOR reciben 403 en endpoints administrativos
    for role_cookie in [&caja, &vend] {
        let (st1, _) = json_req(&app, Method::GET, "/admin/categorias", role_cookie, None).await;
        assert_eq!(st1, StatusCode::FORBIDDEN);
        let (st2, _) = json_req(
            &app,
            Method::POST,
            "/admin/remarcador/preview",
            role_cookie,
            Some(json!({ "porcentaje_bp": 1000 })),
        )
        .await;
        assert_eq!(st2, StatusCode::FORBIDDEN);
        let (st3, _) = json_req(
            &app,
            Method::GET,
            "/admin/csv/catalogo/exportar",
            role_cookie,
            None,
        )
        .await;
        assert_eq!(st3, StatusCode::FORBIDDEN);
    }

    // 2. Categorías Rubro y Marca + validación de tipo + bloqueo de borrado en uso
    let (st_r, rubro) = json_req(
        &app,
        Method::POST,
        "/admin/categorias",
        &adm,
        Some(json!({ "nombre": "Pinturería", "tipo": "RUBRO" })),
    )
    .await;
    assert_eq!(st_r, StatusCode::CREATED);
    let rubro_id = rubro["id"].as_i64().unwrap();

    let (st_m, marca) = json_req(
        &app,
        Method::POST,
        "/admin/categorias",
        &adm,
        Some(json!({ "nombre": "Alba", "tipo": "MARCA" })),
    )
    .await;
    assert_eq!(st_m, StatusCode::CREATED);
    let marca_id = marca["id"].as_i64().unwrap();

    let pid = db
        .writer()
        .execute(|conn| {
            conn.execute(
                "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, precio_venta_centavos, activo, creado_ts)
                 VALUES ('Látex 10L', ?1, 'UN', 0, 5000, 4850, 1, 1700000000)",
                [normalizar_texto_busqueda("Látex 10L")],
            )?;
            let id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, 'LAT-10', 'SKU')",
                params![id],
            )?;
            Ok(id)
        })
        .await
        .unwrap();

    // Tipo incompatible -> 422
    let (st_bad_tipo, _) = json_req(
        &app,
        Method::POST,
        &format!("/admin/productos/{pid}/categorias"),
        &adm,
        Some(json!({ "rubro_id": marca_id, "marca_id": null })),
    )
    .await;
    assert_eq!(st_bad_tipo, StatusCode::UNPROCESSABLE_ENTITY);

    // Asignación válida -> 200
    let (st_ok_cat, _) = json_req(
        &app,
        Method::POST,
        &format!("/admin/productos/{pid}/categorias"),
        &adm,
        Some(json!({ "rubro_id": rubro_id, "marca_id": marca_id })),
    )
    .await;
    assert_eq!(st_ok_cat, StatusCode::OK);

    // Eliminar categoría en uso -> 409
    let (st_del_uso, _) = json_req(
        &app,
        Method::DELETE,
        &format!("/admin/categorias/{rubro_id}"),
        &adm,
        None,
    )
    .await;
    assert_eq!(st_del_uso, StatusCode::CONFLICT);

    // 3. Remarcador: preview sin mutar -> confirm -> idempotencia -> 409
    let (st_prev, prev) = json_req(
        &app,
        Method::POST,
        "/admin/remarcador/preview",
        &adm,
        Some(json!({ "porcentaje_bp": 1000, "rubro_id": rubro_id })),
    )
    .await;
    assert_eq!(st_prev, StatusCode::OK);
    assert_eq!(prev["items"][0]["precio_nuevo_centavos"], 5300);

    let (st_conf, conf) = json_req(
        &app,
        Method::POST,
        "/admin/remarcador/confirmar",
        &adm,
        Some(json!({
            "idempotency_key": "rem-int-1",
            "porcentaje_bp": 1000,
            "rubro_id": rubro_id,
            "motivo": "Ajuste inflación"
        })),
    )
    .await;
    assert_eq!(st_conf, StatusCode::OK);
    assert_eq!(conf["reutilizada"], false);
    assert_eq!(conf["items"][0]["precio_nuevo_centavos"], 5300);

    let (st_retry, retry) = json_req(
        &app,
        Method::POST,
        "/admin/remarcador/confirmar",
        &adm,
        Some(json!({
            "idempotency_key": "rem-int-1",
            "porcentaje_bp": 1000,
            "rubro_id": rubro_id,
            "motivo": "Ajuste inflación"
        })),
    )
    .await;
    assert_eq!(st_retry, StatusCode::OK);
    assert_eq!(retry["reutilizada"], true);

    let (st_conflict, _) = json_req(
        &app,
        Method::POST,
        "/admin/remarcador/confirmar",
        &adm,
        Some(json!({
            "idempotency_key": "rem-int-1",
            "porcentaje_bp": 2000,
            "rubro_id": rubro_id,
            "motivo": "Ajuste inflación"
        })),
    )
    .await;
    assert_eq!(st_conflict, StatusCode::CONFLICT);

    // 4. Importación CSV todo-o-nada preservando stock existente y exportaciones con BOM
    let csv_body = "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
LAT-10;SKU;Látex 10L;Pinturería;Alba;UN;0;3000.00;40.00;6000.00;999;1\n\
FORM-1;SKU;\"=SUMA(1;2) Caño\";Plomería;Tigre;UN;0;100.00;20.00;150.00;10;1\n";

    let resp_imp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/admin/csv/catalogo/importar")
                .header(COOKIE, &adm)
                .header(CONTENT_TYPE, "text/csv")
                .body(Body::from(csv_body))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_imp.status(), StatusCode::OK);

    // Verificar que LAT-10 mantuvo stock 5000 mili y actualizó precio a 600000 centavos
    let (stock_lat, precio_lat): (i64, i64) = db
        .reader()
        .query(move |conn| {
            Ok(conn.query_row(
                "SELECT stock_mili, precio_venta_centavos FROM productos WHERE id = ?1",
                [pid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?)
        })
        .await
        .unwrap();
    assert_eq!(stock_lat, 5000);
    assert_eq!(precio_lat, 600_000);

    // Exportar catálogo y verificar BOM + sanitización
    let resp_exp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/admin/csv/catalogo/exportar")
                .header(COOKIE, &adm)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp_exp.status(), StatusCode::OK);
    let exp_bytes = resp_exp.into_body().collect().await.unwrap().to_bytes();
    let exp_str = String::from_utf8(exp_bytes.to_vec()).unwrap();
    assert!(exp_str.starts_with(UTF8_BOM));
    assert!(exp_str.contains("'=SUMA(1;2) Caño"));
}
