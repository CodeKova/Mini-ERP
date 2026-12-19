use rusqlite::{Connection, OptionalExtension};
use std::collections::HashMap;
use thiserror::Error;

use crate::auth::session::now_unix_ts;
use crate::domain::catalogo::TipoCategoria;
use crate::domain::ingesta::{
    ErrorCollector, IngestaConteoEntidad, IngestaErrorItem, IngestaLoteDetalle,
    IngestaLoteResponse, IngestaLoteValidado, IngestaResumen, ModoIngesta,
};
use crate::domain::mcp::{
    calcular_variacion_precio_bp, IngestaImpactoPreview, VariacionPrecioItem,
};

use super::{Database, DbError};

#[derive(Debug, Error)]
pub enum IngestaRepoError {
    #[error("errores de validación en lote")]
    Validacion(Vec<IngestaErrorItem>),
    #[error("conflicto de integridad o idempotencia en lote")]
    Conflicto(Vec<IngestaErrorItem>),
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

impl From<rusqlite::Error> for IngestaRepoError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Db(DbError::Sqlite(err))
    }
}

fn check_idempotency_existing(
    conn: &Connection,
    idempotency_key: &str,
    payload_hash: &str,
    modo: ModoIngesta,
    dry_run: bool,
) -> Result<Option<IngestaLoteResponse>, IngestaRepoError> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT payload_hash, resumen_json FROM ingesta_lotes WHERE idempotency_key = ?1",
            [idempotency_key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    if let Some((existing_hash, resumen_json)) = row {
        if existing_hash != payload_hash {
            return Err(IngestaRepoError::Conflicto(vec![IngestaErrorItem {
                entidad: "lote".to_string(),
                indice: 0,
                campo: "idempotency_key".to_string(),
                codigo_error: "IDEMPOTENCY_KEY_CONFLICT".to_string(),
                mensaje: format!(
                    "El idempotency_key '{idempotency_key}' ya fue utilizado con un payload distinto"
                ),
            }]));
        }
        let resumen: IngestaResumen = serde_json::from_str(&resumen_json).map_err(|e| {
            DbError::DurabilityCheckFailed(format!("resumen_json corrupto en ingesta_lotes: {e}"))
        })?;
        return Ok(Some(IngestaLoteResponse {
            idempotency_key: idempotency_key.to_string(),
            dry_run,
            idempotente: true,
            modo,
            resumen,
        }));
    }

    Ok(None)
}

/// Simula un lote de ingesta exclusivamente sobre `DbReader` (`query_only = ON`) sin adquirir `DbWriter`.
pub async fn simular_lote_ingesta(
    db: &Database,
    lote: IngestaLoteValidado,
) -> Result<IngestaLoteResponse, IngestaRepoError> {
    db.reader()
        .query(move |conn| {
            let res = simular_en_conexion(conn, &lote);
            Ok(res)
        })
        .await?
}

/// Simula un lote de ingesta sobre `DbReader` calculando además el impacto económico en precios y stock preservado.
pub async fn simular_lote_con_impacto(
    db: &Database,
    lote: IngestaLoteValidado,
) -> Result<(IngestaLoteResponse, IngestaImpactoPreview), IngestaRepoError> {
    db.reader()
        .query(move |conn| {
            let resp = match simular_en_conexion(conn, &lote) {
                Ok(r) => r,
                Err(e) => return Ok(Err(e)),
            };

            if resp.idempotente {
                let preview = IngestaImpactoPreview {
                    resumen: resp.resumen.clone(),
                    total_filas: lote.total_filas,
                    stock_preservado_productos: 0,
                    variaciones_precio: Vec::new(),
                    max_variacion_precio_bp: None,
                };
                return Ok(Ok((resp, preview)));
            }

            let mut stock_preservado_productos = 0usize;
            let mut variaciones_precio = Vec::new();
            let mut max_variacion_precio_bp: Option<i64> = None;

            if lote.modo == ModoIngesta::Upsert {
                for prod in &lote.productos {
                    let actual: Option<(String, i64)> = conn
                        .query_row(
                            "SELECT p.nombre, p.precio_venta_centavos
                             FROM producto_codigos pc
                             JOIN productos p ON p.id = pc.producto_id
                             WHERE pc.codigo = ?1",
                            [&prod.codigo_principal.codigo],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()?;

                    if let Some((nombre_actual, precio_actual)) = actual {
                        stock_preservado_productos += 1;
                        let diferencia_centavos = prod.precio_venta_centavos - precio_actual;
                        if diferencia_centavos != 0 {
                            let variacion_bp = calcular_variacion_precio_bp(
                                precio_actual,
                                prod.precio_venta_centavos,
                            );
                            if let Some(bp) = variacion_bp {
                                let abs_bp = bp.abs();
                                match max_variacion_precio_bp {
                                    Some(prev) if prev.abs() >= abs_bp => {}
                                    _ => max_variacion_precio_bp = Some(bp),
                                }
                            }
                            variaciones_precio.push(VariacionPrecioItem {
                                codigo: prod.codigo_principal.codigo.clone(),
                                nombre: nombre_actual,
                                precio_actual_centavos: precio_actual,
                                precio_nuevo_centavos: prod.precio_venta_centavos,
                                diferencia_centavos,
                                variacion_bp,
                            });
                        }
                    }
                }
            }

            let preview = IngestaImpactoPreview {
                resumen: resp.resumen.clone(),
                total_filas: lote.total_filas,
                stock_preservado_productos,
                variaciones_precio,
                max_variacion_precio_bp,
            };
            Ok(Ok((resp, preview)))
        })
        .await?
}

/// Verifica en `DbReader` si un `idempotency_key` ya fue persistido previamente.
pub async fn verificar_idempotencia_existente(
    db: &Database,
    idempotency_key: &str,
    payload_hash: &str,
    modo: ModoIngesta,
) -> Result<Option<IngestaLoteResponse>, IngestaRepoError> {
    let key = idempotency_key.to_string();
    let hash = payload_hash.to_string();
    db.reader()
        .query(move |conn| Ok(check_idempotency_existing(conn, &key, &hash, modo, false)))
        .await?
}

fn simular_en_conexion(
    conn: &Connection,
    lote: &IngestaLoteValidado,
) -> Result<IngestaLoteResponse, IngestaRepoError> {
    if let Some(idemp) = check_idempotency_existing(
        conn,
        &lote.idempotency_key,
        &lote.payload_hash,
        lote.modo,
        true,
    )? {
        return Ok(idemp);
    }

    let mut resumen = IngestaResumen::default();
    let mut errors = ErrorCollector::new();
    let mut has_conflict = false;

    let mut sim_cats: HashMap<String, TipoCategoria> = HashMap::new();
    for cat in &lote.categorias {
        let existing: Option<(i64, String)> = conn
            .query_row(
                "SELECT id, tipo FROM categorias WHERE LOWER(nombre) = ?1",
                [&cat.nombre_lower],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        match existing {
            Some((_id, tipo_db)) => {
                if tipo_db != cat.tipo.as_str() {
                    has_conflict = true;
                    errors.push(
                        "categorias",
                        cat.indice,
                        "tipo",
                        "CATEGORIA_TIPO_INCOMPATIBLE",
                        format!(
                            "La categoría '{}' ya existe con tipo '{tipo_db}'",
                            cat.nombre
                        ),
                    );
                } else if lote.modo == ModoIngesta::CrearSolo {
                    has_conflict = true;
                    errors.push(
                        "categorias",
                        cat.indice,
                        "nombre",
                        "CLAVE_EXISTENTE",
                        format!("La categoría '{}' ya existe en modo crear_solo", cat.nombre),
                    );
                } else {
                    resumen.categorias.sin_cambios += 1;
                    sim_cats.insert(cat.nombre_lower.clone(), cat.tipo);
                }
            }
            None => {
                resumen.categorias.creados += 1;
                sim_cats.insert(cat.nombre_lower.clone(), cat.tipo);
            }
        }
    }

    for prov in &lote.proveedores {
        if let Some(ref cuit) = prov.cuit {
            let existing: Option<i64> = conn
                .query_row("SELECT id FROM proveedores WHERE cuit = ?1", [cuit], |r| {
                    r.get(0)
                })
                .optional()?;
            match (existing, lote.modo) {
                (Some(_), ModoIngesta::CrearSolo) => {
                    has_conflict = true;
                    errors.push(
                        "proveedores",
                        prov.indice,
                        "cuit",
                        "CLAVE_EXISTENTE",
                        format!("El proveedor con CUIT '{cuit}' ya existe"),
                    );
                }
                (Some(_), ModoIngesta::Upsert) => resumen.proveedores.actualizados += 1,
                (None, _) => resumen.proveedores.creados += 1,
            }
        } else {
            resumen.proveedores.creados += 1;
        }
    }

    for cli in &lote.clientes {
        if let Some(ref doc) = cli.documento {
            let existing: Option<i64> = conn
                .query_row(
                    "SELECT id FROM clientes WHERE documento = ?1",
                    [doc],
                    |r| r.get(0),
                )
                .optional()?;
            match (existing, lote.modo) {
                (Some(_), ModoIngesta::CrearSolo) => {
                    has_conflict = true;
                    errors.push(
                        "clientes",
                        cli.indice,
                        "documento",
                        "CLAVE_EXISTENTE",
                        format!("El cliente con documento '{doc}' ya existe"),
                    );
                }
                (Some(_), ModoIngesta::Upsert) => resumen.clientes.actualizados += 1,
                (None, _) => resumen.clientes.creados += 1,
            }
        } else {
            resumen.clientes.creados += 1;
        }
    }

    for prod in &lote.productos {
        if let Some(ref rubro) = prod.rubro {
            check_categoria_simulada(
                conn,
                &mut sim_cats,
                rubro,
                TipoCategoria::Rubro,
                prod.indice,
                "rubro",
                &mut errors,
                &mut has_conflict,
            )?;
        }
        if let Some(ref marca) = prod.marca {
            check_categoria_simulada(
                conn,
                &mut sim_cats,
                marca,
                TipoCategoria::Marca,
                prod.indice,
                "marca",
                &mut errors,
                &mut has_conflict,
            )?;
        }

        let existing_pid: Option<i64> = conn
            .query_row(
                "SELECT producto_id FROM producto_codigos WHERE codigo = ?1",
                [&prod.codigo_principal.codigo],
                |r| r.get(0),
            )
            .optional()?;

        match (existing_pid, lote.modo) {
            (Some(_), ModoIngesta::CrearSolo) => {
                has_conflict = true;
                errors.push(
                    "productos",
                    prod.indice,
                    "codigo",
                    "CODIGO_EXISTENTE",
                    format!("El código '{}' ya existe", prod.codigo_principal.codigo),
                );
            }
            (Some(pid), ModoIngesta::Upsert) => {
                for (s_idx, sec) in prod.codigos_secundarios.iter().enumerate() {
                    let sec_pid: Option<i64> = conn
                        .query_row(
                            "SELECT producto_id FROM producto_codigos WHERE codigo = ?1",
                            [&sec.codigo],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if let Some(other_pid) = sec_pid {
                        if other_pid != pid {
                            has_conflict = true;
                            errors.push(
                                "productos",
                                prod.indice,
                                format!("codigos_secundarios[{s_idx}].codigo"),
                                "CODIGO_CRUZADO",
                                format!(
                                    "El código secundario '{}' ya pertenece a otro producto (#{other_pid})",
                                    sec.codigo
                                ),
                            );
                        }
                    }
                }
                resumen.productos.actualizados += 1;
            }
            (None, _) => {
                for (s_idx, sec) in prod.codigos_secundarios.iter().enumerate() {
                    let sec_pid: Option<i64> = conn
                        .query_row(
                            "SELECT producto_id FROM producto_codigos WHERE codigo = ?1",
                            [&sec.codigo],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if sec_pid.is_some() {
                        has_conflict = true;
                        errors.push(
                            "productos",
                            prod.indice,
                            format!("codigos_secundarios[{s_idx}].codigo"),
                            "CODIGO_EXISTENTE",
                            format!("El código secundario '{}' ya existe", sec.codigo),
                        );
                    }
                }
                resumen.productos.creados += 1;
            }
        }
    }

    if !errors.is_empty() {
        return if has_conflict {
            Err(IngestaRepoError::Conflicto(errors.items))
        } else {
            Err(IngestaRepoError::Validacion(errors.items))
        };
    }

    Ok(IngestaLoteResponse {
        idempotency_key: lote.idempotency_key.clone(),
        dry_run: true,
        idempotente: false,
        modo: lote.modo,
        resumen,
    })
}

#[allow(clippy::too_many_arguments)]
fn check_categoria_simulada(
    conn: &Connection,
    sim_cats: &mut HashMap<String, TipoCategoria>,
    nombre: &str,
    esperado: TipoCategoria,
    indice: usize,
    campo: &str,
    errors: &mut ErrorCollector,
    has_conflict: &mut bool,
) -> Result<(), rusqlite::Error> {
    let lower = nombre.to_lowercase();
    if let Some(&tipo_sim) = sim_cats.get(&lower) {
        if tipo_sim != esperado {
            *has_conflict = true;
            errors.push(
                "productos",
                indice,
                campo,
                "CATEGORIA_TIPO_INCOMPATIBLE",
                format!("La categoría '{nombre}' es de tipo distinto a {}", esperado.as_str()),
            );
        }
        return Ok(());
    }
    let existing: Option<String> = conn
        .query_row(
            "SELECT tipo FROM categorias WHERE LOWER(nombre) = ?1",
            [&lower],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(tipo_db) = existing {
        if tipo_db != esperado.as_str() {
            *has_conflict = true;
            errors.push(
                "productos",
                indice,
                campo,
                "CATEGORIA_TIPO_INCOMPATIBLE",
                format!("La categoría '{nombre}' ya existe con tipo '{tipo_db}'"),
            );
        } else {
            sim_cats.insert(lower, esperado);
        }
    } else {
        sim_cats.insert(lower, esperado);
    }
    Ok(())
}

/// Ejecuta atómicamente un lote de ingesta sobre `DbWriter` (`BEGIN IMMEDIATE`) con idempotencia en `ingesta_lotes`.
pub async fn ejecutar_lote_ingesta(
    db: &Database,
    lote: IngestaLoteValidado,
    usuario_id: i64,
    token_id: Option<i64>,
) -> Result<IngestaLoteResponse, IngestaRepoError> {
    let mut outcome: Option<Result<IngestaLoteResponse, IngestaRepoError>> = None;
    let res_slot = std::sync::Arc::new(std::sync::Mutex::new(None));
    let res_slot_writer = std::sync::Arc::clone(&res_slot);

    let db_res = db
        .writer()
        .execute(move |conn| {
            let inner = ejecutar_en_tx(conn, &lote, usuario_id, token_id);
            let is_err = inner.is_err();
            *res_slot_writer.lock().unwrap() = Some(inner);
            if is_err {
                // Forzar rollback de la transacción BEGIN IMMEDIATE en DbWriter
                Err(DbError::Migration("ROLLBACK_INGESTA_LOTE".to_string()))
            } else {
                Ok(())
            }
        })
        .await;

    if let Some(inner) = res_slot.lock().unwrap().take() {
        outcome = Some(inner);
    }

    match db_res {
        Ok(()) => outcome.unwrap_or_else(|| {
            Err(IngestaRepoError::Db(DbError::ChannelClosed))
        }),
        Err(DbError::Migration(ref m)) if m == "ROLLBACK_INGESTA_LOTE" => {
            outcome.unwrap_or_else(|| Err(IngestaRepoError::Db(DbError::ChannelClosed)))
        }
        Err(e) => Err(IngestaRepoError::Db(e)),
    }
}

fn resolve_or_create_categoria(
    conn: &Connection,
    nombre: &str,
    esperado: TipoCategoria,
    cat_cache: &mut HashMap<String, (i64, String)>,
) -> Result<Result<i64, String>, rusqlite::Error> {
    let lower = nombre.to_lowercase();
    if let Some((id, tipo_db)) = cat_cache.get(&lower) {
        if tipo_db != esperado.as_str() {
            return Ok(Err(format!(
                "La categoría '{nombre}' ya existe con tipo '{tipo_db}' (esperado '{}')",
                esperado.as_str()
            )));
        }
        return Ok(Ok(*id));
    }

    let existing: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, tipo FROM categorias WHERE LOWER(nombre) = ?1",
            [&lower],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;

    if let Some((id, tipo_db)) = existing {
        cat_cache.insert(lower, (id, tipo_db.clone()));
        if tipo_db != esperado.as_str() {
            return Ok(Err(format!(
                "La categoría '{nombre}' ya existe con tipo '{tipo_db}' (esperado '{}')",
                esperado.as_str()
            )));
        }
        return Ok(Ok(id));
    }

    conn.execute(
        "INSERT INTO categorias (nombre, tipo) VALUES (?1, ?2)",
        rusqlite::params![nombre, esperado.as_str()],
    )?;
    let id = conn.last_insert_rowid();
    cat_cache.insert(lower, (id, esperado.as_str().to_string()));
    Ok(Ok(id))
}

fn ejecutar_en_tx(
    conn: &Connection,
    lote: &IngestaLoteValidado,
    usuario_id: i64,
    token_id: Option<i64>,
) -> Result<IngestaLoteResponse, IngestaRepoError> {
    if let Some(idemp) = check_idempotency_existing(
        conn,
        &lote.idempotency_key,
        &lote.payload_hash,
        lote.modo,
        false,
    )? {
        return Ok(idemp);
    }

    let now = now_unix_ts();
    let mut resumen = IngestaResumen::default();
    let mut errors = ErrorCollector::new();
    let mut has_conflict = false;
    let mut cat_cache: HashMap<String, (i64, String)> = HashMap::new();

    // 1. Categorías
    for cat in &lote.categorias {
        let existing: Option<(i64, String)> = conn
            .query_row(
                "SELECT id, tipo FROM categorias WHERE LOWER(nombre) = ?1",
                [&cat.nombre_lower],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match existing {
            Some((id, tipo_db)) => {
                cat_cache.insert(cat.nombre_lower.clone(), (id, tipo_db.clone()));
                if tipo_db != cat.tipo.as_str() {
                    has_conflict = true;
                    errors.push(
                        "categorias",
                        cat.indice,
                        "tipo",
                        "CATEGORIA_TIPO_INCOMPATIBLE",
                        format!("La categoría '{}' ya existe con tipo '{tipo_db}'", cat.nombre),
                    );
                } else if lote.modo == ModoIngesta::CrearSolo {
                    has_conflict = true;
                    errors.push(
                        "categorias",
                        cat.indice,
                        "nombre",
                        "CLAVE_EXISTENTE",
                        format!("La categoría '{}' ya existe en modo crear_solo", cat.nombre),
                    );
                } else {
                    resumen.categorias.sin_cambios += 1;
                }
            }
            None => {
                conn.execute(
                    "INSERT INTO categorias (nombre, tipo) VALUES (?1, ?2)",
                    rusqlite::params![cat.nombre, cat.tipo.as_str()],
                )?;
                let id = conn.last_insert_rowid();
                cat_cache.insert(cat.nombre_lower.clone(), (id, cat.tipo.as_str().to_string()));
                resumen.categorias.creados += 1;
            }
        }
    }

    // 2. Proveedores
    for prov in &lote.proveedores {
        let activo_i64: i64 = if prov.activo { 1 } else { 0 };
        if let Some(ref cuit) = prov.cuit {
            let existing: Option<i64> = conn
                .query_row("SELECT id FROM proveedores WHERE cuit = ?1", [cuit], |r| {
                    r.get(0)
                })
                .optional()?;
            match (existing, lote.modo) {
                (Some(_), ModoIngesta::CrearSolo) => {
                    has_conflict = true;
                    errors.push(
                        "proveedores",
                        prov.indice,
                        "cuit",
                        "CLAVE_EXISTENTE",
                        format!("El proveedor con CUIT '{cuit}' ya existe"),
                    );
                }
                (Some(pid), ModoIngesta::Upsert) => {
                    conn.execute(
                        "UPDATE proveedores SET razon_social = ?1, telefono = COALESCE(?2, telefono), activo = ?3 WHERE id = ?4",
                        rusqlite::params![prov.razon_social, prov.telefono, activo_i64, pid],
                    )?;
                    resumen.proveedores.actualizados += 1;
                }
                (None, _) => {
                    conn.execute(
                        "INSERT INTO proveedores (razon_social, cuit, telefono, activo, creado_ts)
                         VALUES (?1, ?2, ?3, ?4, ?5)",
                        rusqlite::params![prov.razon_social, cuit, prov.telefono, activo_i64, now],
                    )?;
                    resumen.proveedores.creados += 1;
                }
            }
        } else {
            conn.execute(
                "INSERT INTO proveedores (razon_social, cuit, telefono, activo, creado_ts)
                 VALUES (?1, NULL, ?2, ?3, ?4)",
                rusqlite::params![prov.razon_social, prov.telefono, activo_i64, now],
            )?;
            resumen.proveedores.creados += 1;
        }
    }

    // 3. Clientes
    for cli in &lote.clientes {
        let activo_i64: i64 = if cli.activo { 1 } else { 0 };
        if let Some(ref doc) = cli.documento {
            let existing: Option<i64> = conn
                .query_row(
                    "SELECT id FROM clientes WHERE documento = ?1",
                    [doc],
                    |r| r.get(0),
                )
                .optional()?;
            match (existing, lote.modo) {
                (Some(_), ModoIngesta::CrearSolo) => {
                    has_conflict = true;
                    errors.push(
                        "clientes",
                        cli.indice,
                        "documento",
                        "CLAVE_EXISTENTE",
                        format!("El cliente con documento '{doc}' ya existe"),
                    );
                }
                (Some(cid), ModoIngesta::Upsert) => {
                    conn.execute(
                        "UPDATE clientes SET nombre = ?1, telefono = COALESCE(?2, telefono), limite_credito_centavos = ?3, activo = ?4 WHERE id = ?5",
                        rusqlite::params![
                            cli.nombre,
                            cli.telefono,
                            cli.limite_credito_centavos,
                            activo_i64,
                            cid
                        ],
                    )?;
                    resumen.clientes.actualizados += 1;
                }
                (None, _) => {
                    conn.execute(
                        "INSERT INTO clientes (nombre, documento, telefono, limite_credito_centavos, activo, creado_ts)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        rusqlite::params![
                            cli.nombre,
                            doc,
                            cli.telefono,
                            cli.limite_credito_centavos,
                            activo_i64,
                            now
                        ],
                    )?;
                    resumen.clientes.creados += 1;
                }
            }
        } else {
            conn.execute(
                "INSERT INTO clientes (nombre, documento, telefono, limite_credito_centavos, activo, creado_ts)
                 VALUES (?1, NULL, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    cli.nombre,
                    cli.telefono,
                    cli.limite_credito_centavos,
                    activo_i64,
                    now
                ],
            )?;
            resumen.clientes.creados += 1;
        }
    }

    // 4. Productos + códigos + stock inicial
    for prod in &lote.productos {
        let rubro_id = match prod.rubro.as_deref() {
            Some(r) => match resolve_or_create_categoria(conn, r, TipoCategoria::Rubro, &mut cat_cache)? {
                Ok(id) => Some(id),
                Err(msg) => {
                    has_conflict = true;
                    errors.push(
                        "productos",
                        prod.indice,
                        "rubro",
                        "CATEGORIA_TIPO_INCOMPATIBLE",
                        msg,
                    );
                    None
                }
            },
            None => None,
        };
        let marca_id = match prod.marca.as_deref() {
            Some(m) => match resolve_or_create_categoria(conn, m, TipoCategoria::Marca, &mut cat_cache)? {
                Ok(id) => Some(id),
                Err(msg) => {
                    has_conflict = true;
                    errors.push(
                        "productos",
                        prod.indice,
                        "marca",
                        "CATEGORIA_TIPO_INCOMPATIBLE",
                        msg,
                    );
                    None
                }
            },
            None => None,
        };

        let existing_pid: Option<i64> = conn
            .query_row(
                "SELECT producto_id FROM producto_codigos WHERE codigo = ?1",
                [&prod.codigo_principal.codigo],
                |r| r.get(0),
            )
            .optional()?;

        let activo_i64: i64 = if prod.activo { 1 } else { 0 };
        let fraccion_i64: i64 = if prod.permite_fraccion { 1 } else { 0 };

        match (existing_pid, lote.modo) {
            (Some(_), ModoIngesta::CrearSolo) => {
                has_conflict = true;
                errors.push(
                    "productos",
                    prod.indice,
                    "codigo",
                    "CODIGO_EXISTENTE",
                    format!("El código '{}' ya existe", prod.codigo_principal.codigo),
                );
            }
            (Some(pid), ModoIngesta::Upsert) => {
                // Nunca pisar stock_mili en productos existentes
                conn.execute(
                    "UPDATE productos
                     SET categoria_id = COALESCE(?1, categoria_id),
                         marca_id = COALESCE(?2, marca_id),
                         nombre = ?3,
                         nombre_normalizado = ?4,
                         unidad_medida = ?5,
                         permite_fraccion = ?6,
                         stock_minimo_mili = ?7,
                         costo_neto_centavos = ?8,
                         ganancia_objetivo_bp = ?9,
                         precio_venta_centavos = ?10,
                         activo = ?11
                     WHERE id = ?12",
                    rusqlite::params![
                        rubro_id,
                        marca_id,
                        prod.nombre,
                        prod.nombre_normalizado,
                        prod.unidad_medida,
                        fraccion_i64,
                        prod.stock_minimo_mili,
                        prod.costo_neto_centavos,
                        prod.ganancia_objetivo_bp,
                        prod.precio_venta_centavos,
                        activo_i64,
                        pid
                    ],
                )?;

                for (s_idx, sec) in prod.codigos_secundarios.iter().enumerate() {
                    let sec_pid: Option<i64> = conn
                        .query_row(
                            "SELECT producto_id FROM producto_codigos WHERE codigo = ?1",
                            [&sec.codigo],
                            |r| r.get(0),
                        )
                        .optional()?;
                    match sec_pid {
                        Some(other_pid) if other_pid != pid => {
                            has_conflict = true;
                            errors.push(
                                "productos",
                                prod.indice,
                                format!("codigos_secundarios[{s_idx}].codigo"),
                                "CODIGO_CRUZADO",
                                format!(
                                    "El código secundario '{}' ya pertenece a otro producto (#{other_pid})",
                                    sec.codigo
                                ),
                            );
                        }
                        Some(_) => {}
                        None => {
                            conn.execute(
                                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, ?3)",
                                rusqlite::params![pid, sec.codigo, sec.tipo.as_str()],
                            )?;
                        }
                    }
                }
                resumen.productos.actualizados += 1;
            }
            (None, _) => {
                conn.execute(
                    "INSERT INTO productos (
                        categoria_id, marca_id, nombre, nombre_normalizado, unidad_medida,
                        permite_fraccion, stock_mili, stock_minimo_mili, costo_neto_centavos,
                        ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                    rusqlite::params![
                        rubro_id,
                        marca_id,
                        prod.nombre,
                        prod.nombre_normalizado,
                        prod.unidad_medida,
                        fraccion_i64,
                        prod.stock_inicial_mili,
                        prod.stock_minimo_mili,
                        prod.costo_neto_centavos,
                        prod.ganancia_objetivo_bp,
                        prod.precio_venta_centavos,
                        activo_i64,
                        now
                    ],
                )?;
                let pid = conn.last_insert_rowid();

                conn.execute(
                    "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, ?3)",
                    rusqlite::params![
                        pid,
                        prod.codigo_principal.codigo,
                        prod.codigo_principal.tipo.as_str()
                    ],
                )?;

                for (s_idx, sec) in prod.codigos_secundarios.iter().enumerate() {
                    let sec_pid: Option<i64> = conn
                        .query_row(
                            "SELECT producto_id FROM producto_codigos WHERE codigo = ?1",
                            [&sec.codigo],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if sec_pid.is_some() {
                        has_conflict = true;
                        errors.push(
                            "productos",
                            prod.indice,
                            format!("codigos_secundarios[{s_idx}].codigo"),
                            "CODIGO_EXISTENTE",
                            format!("El código secundario '{}' ya existe", sec.codigo),
                        );
                    } else {
                        conn.execute(
                            "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, ?3)",
                            rusqlite::params![pid, sec.codigo, sec.tipo.as_str()],
                        )?;
                    }
                }

                if prod.stock_inicial_mili > 0 {
                    conn.execute(
                        "INSERT INTO stock_movimientos (
                            producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts
                         ) VALUES (?1, ?2, 'INGESTA_API', 'INGESTA_LOTE', NULL, ?3, ?4)",
                        rusqlite::params![pid, prod.stock_inicial_mili, usuario_id, now],
                    )?;
                }

                resumen.productos.creados += 1;
            }
        }
    }

    if !errors.is_empty() {
        return if has_conflict {
            Err(IngestaRepoError::Conflicto(errors.items))
        } else {
            Err(IngestaRepoError::Validacion(errors.items))
        };
    }

    let resumen_json = serde_json::to_string(&resumen).unwrap_or_else(|_| "{}".to_string());
    conn.execute(
        "INSERT INTO ingesta_lotes (
            idempotency_key, payload_hash, modo, usuario_id, token_id, total_filas, resumen_json, creado_ts
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            lote.idempotency_key,
            lote.payload_hash,
            lote.modo.as_str(),
            usuario_id,
            token_id,
            lote.total_filas as i64,
            resumen_json,
            now
        ],
    )?;

    Ok(IngestaLoteResponse {
        idempotency_key: lote.idempotency_key.clone(),
        dry_run: false,
        idempotente: false,
        modo: lote.modo,
        resumen,
    })
}

/// Consulta un lote confirmado desde `DbReader` (`query_only = ON`).
pub async fn obtener_lote_ingesta(
    db: &Database,
    idempotency_key: &str,
) -> Result<Option<IngestaLoteDetalle>, IngestaRepoError> {
    let key = idempotency_key.trim().to_ascii_lowercase();
    let row = db
        .reader()
        .query(move |conn| {
            let res = conn
                .query_row(
                    "SELECT idempotency_key, payload_hash, modo, usuario_id, token_id, total_filas, resumen_json, creado_ts
                     FROM ingesta_lotes
                     WHERE idempotency_key = ?1",
                    [key],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, Option<i64>>(4)?,
                            r.get::<_, i64>(5)?,
                            r.get::<_, String>(6)?,
                            r.get::<_, i64>(7)?,
                        ))
                    },
                )
                .optional()?;
            Ok(res)
        })
        .await?;

    match row {
        Some((
            idempotency_key,
            payload_hash,
            modo,
            usuario_id,
            token_id,
            total_filas,
            resumen_json,
            creado_ts,
        )) => {
            let resumen: IngestaResumen = serde_json::from_str(&resumen_json).unwrap_or(IngestaResumen {
                categorias: IngestaConteoEntidad::default(),
                proveedores: IngestaConteoEntidad::default(),
                clientes: IngestaConteoEntidad::default(),
                productos: IngestaConteoEntidad::default(),
            });
            Ok(Some(IngestaLoteDetalle {
                idempotency_key,
                payload_hash,
                modo,
                usuario_id,
                token_id,
                total_filas,
                resumen,
                creado_ts,
            }))
        }
        None => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::session::reset_admin;
    use crate::domain::ingesta::{
        validar_y_normalizar_lote, CategoriaIngestaDto, CodigoSecundarioDto, IngestaLoteRequest,
        ProductoIngestaDto, ProveedorIngestaDto,
    };
    use tempfile::TempDir;

    #[tokio::test]
    async fn crear_solo_dry_run_commit_upsert_e_idempotencia() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("ingesta.db"), 5000).unwrap();
        reset_admin(&db, "admin", "secret").unwrap();
        let admin_id: i64 = db
            .reader()
            .query(|conn| Ok(conn.query_row("SELECT id FROM usuarios WHERE username = 'admin'", [], |r| r.get(0))?))
            .await
            .unwrap();

        let key1 = "11111111-1111-4111-8111-111111111111";
        let req_dry = IngestaLoteRequest {
            idempotency_key: key1.to_string(),
            modo: ModoIngesta::CrearSolo,
            dry_run: true,
            categorias: vec![CategoriaIngestaDto {
                nombre: "Herramientas".to_string(),
                tipo: "RUBRO".to_string(),
            }],
            proveedores: vec![ProveedorIngestaDto {
                razon_social: "Distribuidora Sur".to_string(),
                cuit: Some("20-12345678-9".to_string()),
                telefono: None,
                activo: Some(true),
            }],
            clientes: vec![],
            productos: vec![ProductoIngestaDto {
                codigo: "TAL-01".to_string(),
                tipo_codigo: "SKU".to_string(),
                codigos_secundarios: vec![CodigoSecundarioDto {
                    codigo: "7791234567890".to_string(),
                    tipo: "EAN13".to_string(),
                }],
                nombre: "Taladro Percutor".to_string(),
                rubro: Some("Herramientas".to_string()),
                marca: None,
                unidad_medida: "UN".to_string(),
                permite_fraccion: false,
                costo_neto_centavos: 3000,
                ganancia_objetivo_bp: 3000,
                precio_venta_centavos: None,
                calcular_precio_desde_costo: true,
                flete_bp: 500,
                iva_bp: 2100,
                stock_inicial_mili: 5000,
                stock_minimo_mili: 1000,
                activo: true,
            }],
        };

        let dry_res = simular_lote_ingesta(&db, validar_y_normalizar_lote(&req_dry).unwrap())
            .await
            .unwrap();
        assert!(dry_res.dry_run);
        assert_eq!(dry_res.resumen.productos.creados, 1);

        // Verificar que dry_run no escribió nada
        let count_prods: i64 = db
            .reader()
            .query(|conn| Ok(conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?))
            .await
            .unwrap();
        assert_eq!(count_prods, 0);

        // Commit real
        let mut req_commit = req_dry.clone();
        req_commit.dry_run = false;
        let valid_commit = validar_y_normalizar_lote(&req_commit).unwrap();
        let commit_res = ejecutar_lote_ingesta(&db, valid_commit.clone(), admin_id, None)
            .await
            .unwrap();
        assert!(!commit_res.idempotente);
        assert_eq!(commit_res.resumen.productos.creados, 1);

        // Reintento idempotente
        let retry_res = ejecutar_lote_ingesta(&db, valid_commit, admin_id, None)
            .await
            .unwrap();
        assert!(retry_res.idempotente);

        // Upsert no pisa stock_mili
        let key2 = "22222222-2222-4222-8222-222222222222";
        let req_upsert = IngestaLoteRequest {
            idempotency_key: key2.to_string(),
            modo: ModoIngesta::Upsert,
            dry_run: false,
            categorias: vec![],
            proveedores: vec![],
            clientes: vec![],
            productos: vec![ProductoIngestaDto {
                codigo: "TAL-01".to_string(),
                tipo_codigo: "SKU".to_string(),
                codigos_secundarios: vec![CodigoSecundarioDto {
                    codigo: "7798887776665".to_string(),
                    tipo: "EAN13".to_string(),
                }],
                nombre: "Taladro Percutor".to_string(),
                rubro: Some("Herramientas".to_string()),
                marca: None,
                unidad_medida: "UN".to_string(),
                permite_fraccion: false,
                costo_neto_centavos: 4000,
                ganancia_objetivo_bp: 2000,
                precio_venta_centavos: Some(9500),
                calcular_precio_desde_costo: false,
                flete_bp: 0,
                iva_bp: 0,
                stock_inicial_mili: 99000,
                stock_minimo_mili: 1000,
                activo: true,
            }],
        };
        let upsert_res = ejecutar_lote_ingesta(
            &db,
            validar_y_normalizar_lote(&req_upsert).unwrap(),
            admin_id,
            None,
        )
        .await
        .unwrap();
        assert_eq!(upsert_res.resumen.productos.actualizados, 1);

        let (precio, stock): (i64, i64) = db
            .reader()
            .query(|conn| {
                Ok(conn.query_row(
                    "SELECT precio_venta_centavos, stock_mili FROM productos LIMIT 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(precio, 9500);
        assert_eq!(stock, 5000);
    }

    #[tokio::test]
    async fn simular_lote_con_impacto_calcula_variacion_bp_y_preserva_stock() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("impacto.db"), 5000).unwrap();
        reset_admin(&db, "admin", "secret").unwrap();
        let admin_id: i64 = db
            .reader()
            .query(|conn| Ok(conn.query_row("SELECT id FROM usuarios WHERE username = 'admin'", [], |r| r.get(0))?))
            .await
            .unwrap();

        let req_init = IngestaLoteRequest {
            idempotency_key: "11111111-1111-4111-8111-111111111112".to_string(),
            modo: ModoIngesta::CrearSolo,
            dry_run: false,
            categorias: vec![],
            proveedores: vec![],
            clientes: vec![],
            productos: vec![ProductoIngestaDto {
                codigo: "CAB-25".to_string(),
                tipo_codigo: "SKU".to_string(),
                codigos_secundarios: vec![],
                nombre: "Cable 2.5mm".to_string(),
                rubro: None,
                marca: None,
                unidad_medida: "UN".to_string(),
                permite_fraccion: false,
                costo_neto_centavos: 10_000,
                ganancia_objetivo_bp: 5_000,
                precio_venta_centavos: Some(15_000),
                calcular_precio_desde_costo: false,
                flete_bp: 0,
                iva_bp: 0,
                stock_inicial_mili: 8_000,
                stock_minimo_mili: 1_000,
                activo: true,
            }],
        };
        ejecutar_lote_ingesta(&db, validar_y_normalizar_lote(&req_init).unwrap(), admin_id, None)
            .await
            .unwrap();

        let req_sim = IngestaLoteRequest {
            idempotency_key: "22222222-2222-4222-8222-222222222223".to_string(),
            modo: ModoIngesta::Upsert,
            dry_run: true,
            categorias: vec![],
            proveedores: vec![],
            clientes: vec![],
            productos: vec![ProductoIngestaDto {
                codigo: "CAB-25".to_string(),
                tipo_codigo: "SKU".to_string(),
                codigos_secundarios: vec![],
                nombre: "Cable 2.5mm".to_string(),
                rubro: None,
                marca: None,
                unidad_medida: "UN".to_string(),
                permite_fraccion: false,
                costo_neto_centavos: 13_000,
                ganancia_objetivo_bp: 5_000,
                precio_venta_centavos: Some(19_500),
                calcular_precio_desde_costo: false,
                flete_bp: 0,
                iva_bp: 0,
                stock_inicial_mili: 99_000,
                stock_minimo_mili: 1_000,
                activo: true,
            }],
        };

        let (resp, impacto) = simular_lote_con_impacto(&db, validar_y_normalizar_lote(&req_sim).unwrap())
            .await
            .unwrap();
        assert!(!resp.idempotente);
        assert_eq!(impacto.stock_preservado_productos, 1);
        assert_eq!(impacto.variaciones_precio.len(), 1);
        assert_eq!(impacto.variaciones_precio[0].variacion_bp, Some(3_000));
        assert_eq!(impacto.max_variacion_precio_bp, Some(3_000));

        let (precio_db, stock_db): (i64, i64) = db
            .reader()
            .query(|conn| {
                Ok(conn.query_row(
                    "SELECT precio_venta_centavos, stock_mili FROM productos WHERE nombre = 'Cable 2.5mm'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .await
            .unwrap();
        assert_eq!(precio_db, 15_000);
        assert_eq!(stock_db, 8_000);
    }
}
