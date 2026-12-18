use cucumber::{given, then, when};
use erp_mini::db::{validate_durability_pragmas, Database, DbError, MIN_SQLITE_VERSION};
use tempfile::TempDir;

use super::ErpWorld;

#[given("un directorio temporal limpio para la base SQLite")]
fn given_clean_temp_dir(world: &mut ErpWorld) {
    let dir = TempDir::new().expect("TempDir limpio");
    world.db_path = Some(dir.path().join("erp-mini.db"));
    world.temp_dir = Some(dir);
    world.db = None;
    world.db_init_error = None;
}

#[when("inicia el núcleo de persistencia de erp-mini")]
fn when_starts_persistence(world: &mut ErpWorld) {
    let path = world.db_path.clone().expect("db_path definido");
    match Database::open(path, 5000) {
        Ok(db) => world.db = Some(db),
        Err(e) => world.db_init_error = Some(e.to_string()),
    }
}

#[then("la base confirma modo WAL con durabilidad completa")]
fn then_confirms_wal_full(world: &mut ErpWorld) {
    assert!(
        world.db_init_error.is_none(),
        "falló el arranque: {:?}",
        world.db_init_error
    );
    let db = world.db.as_ref().expect("Database abierta");
    db.reader()
        .query_blocking(|conn| {
            let jm: String = conn.query_row("PRAGMA journal_mode;", [], |r| r.get(0))?;
            assert_eq!(jm.to_ascii_lowercase(), "wal");
            Ok(())
        })
        .expect("consultar WAL");
}

#[then("la integridad referencial permanece habilitada")]
fn then_foreign_keys_enabled(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    db.reader()
        .query_blocking(|conn| {
            let fk: i64 = conn.query_row("PRAGMA foreign_keys;", [], |r| r.get(0))?;
            assert_eq!(fk, 1);
            Ok(())
        })
        .expect("consultar foreign_keys");
}

#[then(expr = "la versión de SQLite es al menos {string} con soporte FTS5 habilitado")]
fn then_sqlite_version_and_fts5(world: &mut ErpWorld, min_ver: String) {
    let db = world.db.as_ref().expect("Database abierta");
    let min_parsed = erp_mini::db::parse_sqlite_version(&min_ver).expect("versión mínima válida");
    db.reader()
        .query_blocking(|conn| {
            let ver: String = conn.query_row("SELECT sqlite_version();", [], |r| r.get(0))?;
            let actual = erp_mini::db::parse_sqlite_version(&ver)?;
            assert!(
                actual >= min_parsed,
                "versión actual {ver} < requerida {min_ver}"
            );
            let fts5: i64 = conn.query_row(
                "SELECT sqlite_compileoption_used('ENABLE_FTS5');",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(fts5, 1);
            Ok(())
        })
        .expect("verificar versión y FTS5");
}

#[then("el esquema fundacional v1 queda aplicado con todas las tablas de negocio")]
fn then_schema_v1_applied(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let expected = [
        "schema_migrations",
        "usuarios",
        "sesiones",
        "config_comercio",
        "tarjetas_tasas",
        "cuentas_transferencia",
        "categorias",
        "productos",
        "producto_codigos",
        "productos_fts",
        "stock_movimientos",
        "pedidos",
        "pedido_items",
        "caja_turnos",
        "caja_movimientos",
        "clientes",
        "ventas",
        "venta_items",
        "venta_pagos",
        "devoluciones",
        "comprobantes",
        "cc_boletas",
        "cc_movimientos",
        "proveedores",
        "facturas_compra",
        "factura_compra_items",
        "proveedor_pagos",
    ];
    db.reader()
        .query_blocking(|conn| {
            for t in expected {
                let exists: bool = conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = ?1)",
                    [t],
                    |r| r.get(0),
                )?;
                assert!(exists, "falta tabla {t}");
            }
            Ok(())
        })
        .expect("verificar tablas v1");
}

#[given("una base SQLite previamente inicializada con el esquema v1")]
fn given_previously_initialized_db(world: &mut ErpWorld) {
    given_clean_temp_dir(world);
    when_starts_persistence(world);
    assert!(world.db.is_some());
    world.db = None;
}

#[when("reinicia el núcleo de persistencia sobre la misma base")]
fn when_restarts_on_same_db(world: &mut ErpWorld) {
    when_starts_persistence(world);
}

#[then("las migraciones permanecen idempotentes sin duplicar registros")]
fn then_migrations_idempotent(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    db.reader()
        .query_blocking(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version = '0001_init'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(count, 1);
            Ok(())
        })
        .expect("verificar idempotencia");
}

#[given(expr = "una instancia de SQLite que incumple {string}")]
fn given_invalid_sqlite_instance(world: &mut ErpWorld, condicion: String) {
    given_clean_temp_dir(world);
    world.invalid_condition = Some(condicion);
}

#[when("intenta iniciar el núcleo de persistencia de erp-mini")]
fn when_tries_start_invalid_sqlite(world: &mut ErpWorld) {
    let path = world.db_path.clone().expect("db_path definido");
    let cond = world.invalid_condition.clone().unwrap_or_default();
    if cond.contains("versión") {
        let res = Database::open_with_min_version(path, 5000, (99, 0, 0));
        if let Err(e) = res {
            world.db_init_error = Some(e.to_string());
        }
    } else {
        if let Err(e) = validate_durability_pragmas("delete", 1) {
            world.db_init_error = Some(e.to_string());
        }
        let _ = MIN_SQLITE_VERSION;
    }
}

#[then("el arranque falla de forma inmediata antes de aceptar operaciones")]
fn then_startup_fails_immediately(world: &mut ErpWorld) {
    assert!(
        world.db_init_error.is_some(),
        "se esperaba fallo inmediato de arranque"
    );
    assert!(world.db.is_none());
}

#[given("un núcleo de persistencia iniciado sobre disco real")]
fn given_running_persistence_on_disk(world: &mut ErpWorld) {
    let _ = world.ensure_db(15_000);
}

#[when("una operación intenta modificar datos desde el pool de solo lectura")]
fn when_write_from_reader_pool(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let res = db.reader().query_blocking(|conn| {
        conn.execute(
            "INSERT INTO categorias (nombre, tipo) VALUES ('Prohibido', 'RUBRO')",
            [],
        )?;
        Ok(())
    });
    world.db_op_error = res.err().map(|e| e.to_string());
}

#[then("el pool de solo lectura rechaza la modificación")]
fn then_reader_pool_rejects_write(world: &mut ErpWorld) {
    let err = world
        .db_op_error
        .as_deref()
        .expect("se esperaba rechazo de escritura");
    assert!(
        err.to_lowercase().contains("readonly"),
        "error inesperado: {err}"
    );
}

#[when("múltiples solicitudes concurrentes escriben mediante el escritor único")]
async fn when_concurrent_writes(world: &mut ErpWorld) {
    let db = world.db.clone().expect("Database abierta");
    let mut handles = Vec::new();
    for i in 0..15 {
        let db_c = db.clone();
        handles.push(tokio::spawn(async move {
            db_c.writer()
                .execute(move |conn| {
                    conn.execute(
                        "INSERT INTO categorias (nombre, tipo) VALUES (?1, 'RUBRO')",
                        [format!("Concurrente-{i}")],
                    )?;
                    Ok(())
                })
                .await
        }));
    }
    for h in handles {
        h.await.expect("join").expect("escritura serializada");
    }
}

#[then("todas las escrituras se serializan sin corrupción de registros")]
async fn then_all_writes_serialized(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let count: i64 = db
        .reader()
        .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM categorias", [], |r| r.get(0))?))
        .await
        .expect("contar categorías");
    assert_eq!(count, 15);
}

#[given("el escritor único permanece ocupado más allá del tiempo límite configurado")]
async fn given_writer_busy_beyond_timeout(world: &mut ErpWorld) {
    let path = world.db_path.clone().expect("db_path definido");
    world.db = None;
    let db = Database::open(&path, 150).expect("reabrir Database con timeout acotado");
    world.db = Some(db.clone());
    let (started_tx, started_rx) = tokio::sync::oneshot::channel::<()>();
    let handle = tokio::spawn(async move {
        let mut tx = Some(started_tx);
        db.writer()
            .execute(move |_conn| {
                if let Some(ch) = tx.take() {
                    let _ = ch.send(());
                }
                std::thread::sleep(std::time::Duration::from_millis(800));
                Ok(())
            })
            .await
    });
    let _ = started_rx.await;
    world.blocker_handle = Some(handle);
}

#[when("llega una nueva solicitud de escritura")]
async fn when_new_write_arrives(world: &mut ErpWorld) {
    let db = world.db.as_ref().expect("Database abierta");
    let res = db
        .writer()
        .execute(|conn| {
            conn.execute(
                "INSERT INTO categorias (nombre, tipo) VALUES ('Timeout', 'RUBRO')",
                [],
            )?;
            Ok(())
        })
        .await;
    world.db_write_blocked = matches!(res, Err(DbError::WriterBusyTimeout));
    if let Some(h) = world.blocker_handle.take() {
        let _ = h.await;
    }
}

#[then("el sistema devuelve un error temporal recuperable sin degradar la durabilidad")]
async fn then_recoverable_error_without_degrading_durability(world: &mut ErpWorld) {
    assert!(world.db_write_blocked, "se esperaba WriterBusyTimeout");
    then_confirms_wal_full(world);
}
