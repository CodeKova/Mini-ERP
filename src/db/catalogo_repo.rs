use rusqlite::{params, Connection, OptionalExtension};

use crate::db::caja_repo::with_savepoint;
use crate::db::{Database, DbError};
use crate::domain::catalogo::{
    calcular_cantidad_mili_balanza, normalizar_texto_busqueda, normalizar_y_validar_codigo,
    parsear_ean13_balanza, ActualizarProductoCatalogoInput, AsignarCategoriasInput, CatalogoError,
    CategoriaItem, CodigoProductoDetalle, CrearProductoRapidoInput, EditarCodigoInput,
    ModoBalanza, NuevaCategoriaInput, NuevoCodigoInput, ProductoBusquedaItem, ProductoCategorias,
    ProductoConCodigos, TipoCategoria, DEFAULT_SEARCH_LIMIT,
};

fn escape_like_pattern(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            c => out.push(c),
        }
    }
    out
}

/// Construye una consulta FTS5 segura envolviendo cada token entre comillas dobles.
pub fn construir_query_fts5(tokens: &[&str]) -> String {
    tokens
        .iter()
        .filter(|t| !t.is_empty())
        .map(|t| {
            let escaped = t.replace('"', "\"\"");
            format!("\"{escaped}\"")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn map_busqueda_row(
    row: &rusqlite::Row<'_>,
    es_match_exacto: bool,
) -> rusqlite::Result<ProductoBusquedaItem> {
    let permite_fraccion_int: i64 = row.get(5)?;
    Ok(ProductoBusquedaItem {
        id: row.get(0)?,
        nombre: row.get(1)?,
        precio_venta_centavos: row.get(2)?,
        stock_mili: row.get(3)?,
        unidad_medida: row.get(4)?,
        permite_fraccion: permite_fraccion_int != 0,
        codigo_match: row.get(6)?,
        es_match_exacto,
        cantidad_mili_sugerida: None,
    })
}

/// Búsqueda síncrona en `DbReader` (`query_only = ON`).
pub fn buscar_productos_sync(
    conn: &Connection,
    query: &str,
    solo_activos: bool,
    limit: usize,
) -> Result<Vec<ProductoBusquedaItem>, CatalogoError> {
    let norm = normalizar_texto_busqueda(query);
    if norm.is_empty() {
        return Ok(Vec::new());
    }

    let max_limit = limit.clamp(1, DEFAULT_SEARCH_LIMIT);
    let mut results = Vec::new();
    let codigo_exacto = query.trim().to_ascii_uppercase();

    // 1. Prioridad absoluta: coincidencia exacta de código en `producto_codigos`
    let exact_sql = if solo_activos {
        "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.unidad_medida, p.permite_fraccion, pc.codigo
         FROM producto_codigos pc
         JOIN productos p ON p.id = pc.producto_id
         WHERE pc.codigo = ?1 AND p.activo = 1
         LIMIT 1"
    } else {
        "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.unidad_medida, p.permite_fraccion, pc.codigo
         FROM producto_codigos pc
         JOIN productos p ON p.id = pc.producto_id
         WHERE pc.codigo = ?1
         LIMIT 1"
    };

    let exact_hit = conn
        .query_row(exact_sql, [codigo_exacto.as_str()], |row| {
            map_busqueda_row(row, true)
        })
        .optional()?;

    let exact_id = if let Some(hit) = exact_hit {
        let id = hit.id;
        results.push(hit);
        if results.len() >= max_limit {
            return Ok(results);
        }
        Some(id)
    } else {
        None
    };

    let remaining = (max_limit - results.len()) as i64;
    let tokens: Vec<&str> = norm.split_whitespace().collect();
    let fts_tokens: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|t| t.chars().count() >= 3)
        .collect();
    let short_tokens: Vec<&str> = tokens
        .iter()
        .copied()
        .filter(|t| t.chars().count() < 3)
        .collect();

    if fts_tokens.is_empty() {
        // Fallback LIKE para consultas cortas (< 3 caracteres)
        let like_sub = format!("%{}%", escape_like_pattern(&norm));
        let like_prefix = format!("{}%", escape_like_pattern(&norm));
        let code_sub = format!("%{}%", escape_like_pattern(&codigo_exacto));
        let code_prefix = format!("{}%", escape_like_pattern(&codigo_exacto));
        let exclude_id = exact_id.unwrap_or(-1);
        let activo_flag = if solo_activos { 1 } else { 0 };

        let mut stmt = conn.prepare(
            "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.unidad_medida, p.permite_fraccion,
                    (SELECT pc.codigo FROM producto_codigos pc WHERE pc.producto_id = p.id ORDER BY pc.id ASC LIMIT 1) AS primer_codigo
             FROM productos p
             WHERE (?1 = 0 OR p.activo = 1)
               AND p.id != ?2
               AND (
                   p.nombre_normalizado LIKE ?3 ESCAPE '\\'
                   OR EXISTS (
                       SELECT 1 FROM producto_codigos pc
                       WHERE pc.producto_id = p.id AND pc.codigo LIKE ?4 ESCAPE '\\'
                   )
               )
             ORDER BY
               CASE
                 WHEN EXISTS (
                   SELECT 1 FROM producto_codigos pc
                   WHERE pc.producto_id = p.id AND pc.codigo LIKE ?5 ESCAPE '\\'
                 ) THEN 0
                 WHEN p.nombre_normalizado LIKE ?6 ESCAPE '\\' THEN 1
                 ELSE 2
               END,
               p.nombre ASC
             LIMIT ?7",
        )?;

        let rows = stmt.query_map(
            params![
                activo_flag,
                exclude_id,
                like_sub,
                code_sub,
                code_prefix,
                like_prefix,
                remaining
            ],
            |row| map_busqueda_row(row, false),
        )?;

        for row in rows {
            results.push(row?);
        }
    } else {
        // Búsqueda FTS5 trigram con tokens escapados
        let fts_query = construir_query_fts5(&fts_tokens);
        let exclude_id = exact_id.unwrap_or(-1);
        let activo_flag = if solo_activos { 1 } else { 0 };

        let mut stmt = conn.prepare(
            "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.unidad_medida, p.permite_fraccion,
                    (SELECT pc.codigo FROM producto_codigos pc WHERE pc.producto_id = p.id ORDER BY pc.id ASC LIMIT 1) AS primer_codigo
             FROM productos_fts f
             JOIN productos p ON p.id = f.producto_id
             WHERE productos_fts MATCH ?1
               AND (?2 = 0 OR p.activo = 1)
               AND p.id != ?3
             ORDER BY bm25(productos_fts), p.nombre ASC
             LIMIT ?4",
        )?;

        let fetch_limit = if short_tokens.is_empty() {
            remaining
        } else {
            (DEFAULT_SEARCH_LIMIT * 2) as i64
        };

        let rows = stmt.query_map(
            params![fts_query, activo_flag, exclude_id, fetch_limit],
            |row| map_busqueda_row(row, false),
        )?;

        for row in rows {
            let item = row?;
            if !short_tokens.is_empty() {
                let item_norm = normalizar_texto_busqueda(&item.nombre);
                let code_norm = item
                    .codigo_match
                    .as_deref()
                    .map(normalizar_texto_busqueda)
                    .unwrap_or_default();
                let all_short_match = short_tokens
                    .iter()
                    .all(|t| item_norm.contains(t) || code_norm.contains(t));
                if !all_short_match {
                    continue;
                }
            }
            results.push(item);
            if results.len() >= max_limit {
                break;
            }
        }
    }

    Ok(results)
}

pub async fn buscar_productos(
    db: &Database,
    query: &str,
    solo_activos: bool,
    limit: usize,
) -> Result<Vec<ProductoBusquedaItem>, CatalogoError> {
    let q = query.to_string();
    db.reader()
        .query(move |conn| {
            buscar_productos_sync(conn, &q, solo_activos, limit)
                .map_err(|e| crate::db::DbError::Migration(e.to_string()))
        })
        .await
        .map_err(CatalogoError::Db)
}

pub fn buscar_por_codigo_exacto_sync(
    conn: &Connection,
    codigo: &str,
    solo_activos: bool,
) -> Result<ProductoBusquedaItem, CatalogoError> {
    buscar_por_codigo_exacto_con_modo_sync(conn, codigo, solo_activos, ModoBalanza::Gramos)
}

pub fn buscar_por_codigo_exacto_con_modo_sync(
    conn: &Connection,
    codigo: &str,
    solo_activos: bool,
    modo_default: ModoBalanza,
) -> Result<ProductoBusquedaItem, CatalogoError> {
    let norm = codigo.trim().to_ascii_uppercase();
    if norm.is_empty() {
        return Err(CatalogoError::CodigoInvalido(
            "el código no puede estar vacío".to_string(),
        ));
    }

    let sql = if solo_activos {
        "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.unidad_medida, p.permite_fraccion, pc.codigo
         FROM producto_codigos pc
         JOIN productos p ON p.id = pc.producto_id
         WHERE pc.codigo = ?1 AND p.activo = 1
         LIMIT 1"
    } else {
        "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.unidad_medida, p.permite_fraccion, pc.codigo
         FROM producto_codigos pc
         JOIN productos p ON p.id = pc.producto_id
         WHERE pc.codigo = ?1
         LIMIT 1"
    };

    // 1. Estrategia exact-first: si el código literal (ej. 2x...) está cargado, tiene prioridad absoluta.
    if let Some(exacto) = conn
        .query_row(sql, [norm.as_str()], |row| map_busqueda_row(row, true))
        .optional()?
    {
        return Ok(exacto);
    }

    // 2. Fallback EAN-13 de balanza (2xPPPPVVVVVV): valida dígito verificador y resuelve PLU.
    let Some(balanza) = parsear_ean13_balanza(&norm, modo_default)? else {
        return Err(CatalogoError::ProductoNoEncontrado);
    };

    let mut item = conn
        .query_row(sql, [balanza.plu.as_str()], |row| map_busqueda_row(row, true))
        .optional()?;

    if item.is_none() {
        let plu_sin_ceros = balanza.plu.trim_start_matches('0');
        if !plu_sin_ceros.is_empty() && plu_sin_ceros != balanza.plu {
            item = conn
                .query_row(sql, [plu_sin_ceros], |row| map_busqueda_row(row, true))
                .optional()?;
        }
    }

    let mut encontrado = item.ok_or(CatalogoError::ProductoNoEncontrado)?;
    let cantidad_mili = calcular_cantidad_mili_balanza(&balanza, encontrado.precio_venta_centavos)?;
    encontrado.cantidad_mili_sugerida = Some(cantidad_mili);
    Ok(encontrado)
}

pub async fn buscar_por_codigo_exacto(
    db: &Database,
    codigo: &str,
    solo_activos: bool,
) -> Result<ProductoBusquedaItem, CatalogoError> {
    buscar_por_codigo_exacto_con_modo(db, codigo, solo_activos, ModoBalanza::Gramos).await
}

pub async fn buscar_por_codigo_exacto_con_modo(
    db: &Database,
    codigo: &str,
    solo_activos: bool,
    modo_default: ModoBalanza,
) -> Result<ProductoBusquedaItem, CatalogoError> {
    let code = codigo.to_string();
    let res = db
        .reader()
        .query(move |conn| {
            match buscar_por_codigo_exacto_con_modo_sync(conn, &code, solo_activos, modo_default) {
                Ok(item) => Ok(Ok(item)),
                Err(CatalogoError::Db(db_err)) => Err(db_err),
                Err(cat_err) => Ok(Err(cat_err)),
            }
        })
        .await?;
    res
}

const ADMIN_CATALOGO_LIMIT: usize = 200;

fn map_producto_con_codigos(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProductoConCodigos> {
    let permite_fraccion_int: i64 = row.get(6)?;
    let activo_int: i64 = row.get(11)?;
    Ok(ProductoConCodigos {
        id: row.get(0)?,
        nombre: row.get(1)?,
        precio_venta_centavos: row.get(2)?,
        stock_mili: row.get(3)?,
        stock_minimo_mili: row.get(4)?,
        unidad_medida: row.get(5)?,
        permite_fraccion: permite_fraccion_int != 0,
        rubro_id: row.get(7)?,
        rubro_nombre: row.get(8)?,
        marca_id: row.get(9)?,
        marca_nombre: row.get(10)?,
        activo: activo_int != 0,
        codigos: Vec::new(),
    })
}

fn cargar_codigos_producto_sync(
    conn: &Connection,
    producto_id: i64,
) -> rusqlite::Result<Vec<CodigoProductoDetalle>> {
    let mut code_stmt = conn.prepare(
        "SELECT id, producto_id, codigo, tipo
         FROM producto_codigos
         WHERE producto_id = ?1
         ORDER BY id ASC",
    )?;
    let rows = code_stmt.query_map([producto_id], |row| {
        Ok(CodigoProductoDetalle {
            id: row.get(0)?,
            producto_id: row.get(1)?,
            codigo: row.get(2)?,
            tipo: row.get(3)?,
        })
    })?;
    rows.collect()
}

fn cargar_producto_con_codigos_sync(
    conn: &Connection,
    producto_id: i64,
) -> Result<Option<ProductoConCodigos>, rusqlite::Error> {
    let prod = conn
        .query_row(
            "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.stock_minimo_mili,
                    p.unidad_medida, p.permite_fraccion, p.categoria_id, cr.nombre, p.marca_id,
                    cm.nombre, p.activo
             FROM productos p
             LEFT JOIN categorias cr ON cr.id = p.categoria_id
             LEFT JOIN categorias cm ON cm.id = p.marca_id
             WHERE p.id = ?1",
            [producto_id],
            map_producto_con_codigos,
        )
        .optional()?;

    let Some(mut prod) = prod else {
        return Ok(None);
    };
    prod.codigos = cargar_codigos_producto_sync(conn, prod.id)?;
    Ok(Some(prod))
}

fn validar_categoria_tipo_sync(
    conn: &Connection,
    cat_id: i64,
    tipo_esperado: &str,
) -> Result<(), CatalogoError> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT nombre, tipo FROM categorias WHERE id = ?1",
            [cat_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match row {
        None => Err(CatalogoError::CategoriaNoEncontrado),
        Some((nom, tipo)) if tipo != tipo_esperado => {
            Err(CatalogoError::CategoriaTipoIncompatible(format!(
                "la categoría '{nom}' es de tipo {tipo}, se esperaba {tipo_esperado}"
            )))
        }
        Some(_) => Ok(()),
    }
}

pub async fn obtener_producto_con_codigos(
    db: &Database,
    producto_id: i64,
) -> Result<ProductoConCodigos, CatalogoError> {
    let res: Result<ProductoConCodigos, CatalogoError> = db
        .reader()
        .query(move |conn| {
            match cargar_producto_con_codigos_sync(conn, producto_id)? {
                Some(prod) => Ok(Ok(prod)),
                None => Ok(Err(CatalogoError::ProductoNoEncontrado)),
            }
        })
        .await?;
    res
}

pub async fn listar_productos_con_codigos(
    db: &Database,
    filtro: Option<&str>,
) -> Result<Vec<ProductoConCodigos>, CatalogoError> {
    let raw_filtro = filtro.unwrap_or_default().to_string();
    let filtro_norm = normalizar_texto_busqueda(&raw_filtro);
    let filtro_code = raw_filtro.trim().to_ascii_uppercase();

    db.reader()
        .query(move |conn| {
            let mut productos: Vec<ProductoConCodigos> = if filtro_norm.is_empty() {
                let mut stmt = conn.prepare(
                    "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.stock_minimo_mili,
                            p.unidad_medida, p.permite_fraccion, p.categoria_id, cr.nombre, p.marca_id,
                            cm.nombre, p.activo
                     FROM productos p
                     LEFT JOIN categorias cr ON cr.id = p.categoria_id
                     LEFT JOIN categorias cm ON cm.id = p.marca_id
                     ORDER BY p.activo DESC, p.nombre ASC
                     LIMIT ?1",
                )?;
                let rows = stmt
                    .query_map([ADMIN_CATALOGO_LIMIT as i64], map_producto_con_codigos)?
                    .collect::<Result<Vec<_>, _>>()?;
                rows
            } else {
                let mut results = Vec::new();
                let exact_hit = conn
                    .query_row(
                        "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.stock_minimo_mili,
                                p.unidad_medida, p.permite_fraccion, p.categoria_id, cr.nombre, p.marca_id,
                                cm.nombre, p.activo
                         FROM producto_codigos pc
                         JOIN productos p ON p.id = pc.producto_id
                         LEFT JOIN categorias cr ON cr.id = p.categoria_id
                         LEFT JOIN categorias cm ON cm.id = p.marca_id
                         WHERE pc.codigo = ?1
                         LIMIT 1",
                        [filtro_code.as_str()],
                        map_producto_con_codigos,
                    )
                    .optional()?;

                let exact_id = if let Some(hit) = exact_hit {
                    let id = hit.id;
                    results.push(hit);
                    id
                } else {
                    -1
                };

                let remaining = (ADMIN_CATALOGO_LIMIT.saturating_sub(results.len())) as i64;
                if remaining > 0 {
                    let tokens: Vec<&str> = filtro_norm.split_whitespace().collect();
                    let fts_tokens: Vec<&str> = tokens
                        .iter()
                        .copied()
                        .filter(|t| t.chars().count() >= 3)
                        .collect();
                    let short_tokens: Vec<&str> = tokens
                        .iter()
                        .copied()
                        .filter(|t| t.chars().count() < 3)
                        .collect();

                    if fts_tokens.is_empty() {
                        let like_n = format!("%{}%", escape_like_pattern(&filtro_norm));
                        let like_c = format!("%{}%", escape_like_pattern(&filtro_code));
                        let mut stmt = conn.prepare(
                            "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.stock_minimo_mili,
                                    p.unidad_medida, p.permite_fraccion, p.categoria_id, cr.nombre, p.marca_id,
                                    cm.nombre, p.activo
                             FROM productos p
                             LEFT JOIN categorias cr ON cr.id = p.categoria_id
                             LEFT JOIN categorias cm ON cm.id = p.marca_id
                             WHERE p.id != ?1
                               AND (
                                   p.nombre_normalizado LIKE ?2 ESCAPE '\\'
                                   OR EXISTS (
                                       SELECT 1 FROM producto_codigos pc
                                       WHERE pc.producto_id = p.id AND pc.codigo LIKE ?3 ESCAPE '\\'
                                   )
                               )
                             ORDER BY p.activo DESC, p.nombre ASC
                             LIMIT ?4",
                        )?;
                        let rows = stmt.query_map(
                            params![exact_id, like_n, like_c, remaining],
                            map_producto_con_codigos,
                        )?;
                        for row in rows {
                            results.push(row?);
                        }
                    } else {
                        let fts_query = construir_query_fts5(&fts_tokens);
                        let fetch_limit = if short_tokens.is_empty() {
                            remaining
                        } else {
                            (ADMIN_CATALOGO_LIMIT * 2) as i64
                        };
                        let mut stmt = conn.prepare(
                            "SELECT p.id, p.nombre, p.precio_venta_centavos, p.stock_mili, p.stock_minimo_mili,
                                    p.unidad_medida, p.permite_fraccion, p.categoria_id, cr.nombre, p.marca_id,
                                    cm.nombre, p.activo
                             FROM productos_fts f
                             JOIN productos p ON p.id = f.producto_id
                             LEFT JOIN categorias cr ON cr.id = p.categoria_id
                             LEFT JOIN categorias cm ON cm.id = p.marca_id
                             WHERE productos_fts MATCH ?1
                               AND p.id != ?2
                             ORDER BY p.activo DESC, bm25(productos_fts), p.nombre ASC
                             LIMIT ?3",
                        )?;
                        let rows = stmt.query_map(
                            params![fts_query, exact_id, fetch_limit],
                            map_producto_con_codigos,
                        )?;
                        for row in rows {
                            let mut item = row?;
                            if !short_tokens.is_empty() {
                                item.codigos = cargar_codigos_producto_sync(conn, item.id)?;
                                let nom_norm = normalizar_texto_busqueda(&item.nombre);
                                let all_short_match = short_tokens.iter().all(|t| {
                                    nom_norm.contains(t)
                                        || item
                                            .codigos
                                            .iter()
                                            .any(|c| normalizar_texto_busqueda(&c.codigo).contains(t))
                                });
                                if !all_short_match {
                                    continue;
                                }
                            }
                            results.push(item);
                            if results.len() >= ADMIN_CATALOGO_LIMIT {
                                break;
                            }
                        }
                    }
                }
                results
            };

            for p in &mut productos {
                if p.codigos.is_empty() {
                    p.codigos = cargar_codigos_producto_sync(conn, p.id)?;
                }
            }

            Ok(productos)
        })
        .await
        .map_err(CatalogoError::Db)
}

pub async fn crear_producto_rapido(
    db: &Database,
    usuario_id: i64,
    input: CrearProductoRapidoInput,
) -> Result<ProductoConCodigos, CatalogoError> {
    let nombre = input.nombre.trim().to_string();
    if nombre.is_empty() {
        return Err(CatalogoError::ProductoInvalido(
            "el nombre del producto no puede estar vacío".to_string(),
        ));
    }
    if input.precio_venta_centavos < 0 {
        return Err(CatalogoError::ProductoInvalido(
            "el precio no puede ser negativo".to_string(),
        ));
    }
    if input.stock_mili < 0 || input.stock_minimo_mili < 0 {
        return Err(CatalogoError::ProductoInvalido(
            "el stock y stock mínimo no pueden ser negativos".to_string(),
        ));
    }

    let codigo_inicial = match input.codigo_inicial {
        Some(cod) => {
            let norm = normalizar_y_validar_codigo(&cod.codigo, cod.tipo)?;
            Some((norm, cod.tipo.as_str().to_string()))
        }
        None => None,
    };

    let nombre_norm = normalizar_texto_busqueda(&nombre);
    let unidad_medida = if input.permite_fraccion { "KG" } else { "UN" };
    let permite_fraccion_int = if input.permite_fraccion { 1_i64 } else { 0_i64 };
    let activo_int = if input.activo { 1_i64 } else { 0_i64 };

    let res: ProductoConCodigos = db
        .writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_crear_producto_rapido", |c| -> Result<ProductoConCodigos, CatalogoError> {
                if let Some(rubro_id) = input.rubro_id {
                    validar_categoria_tipo_sync(c, rubro_id, "RUBRO")?;
                }
                if let Some(marca_id) = input.marca_id {
                    validar_categoria_tipo_sync(c, marca_id, "MARCA")?;
                }

                c.execute(
                    "INSERT INTO productos (
                        nombre, nombre_normalizado, unidad_medida, permite_fraccion,
                        stock_mili, stock_minimo_mili, precio_venta_centavos,
                        categoria_id, marca_id, activo, creado_ts
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, unixepoch())",
                    params![
                        nombre,
                        nombre_norm,
                        unidad_medida,
                        permite_fraccion_int,
                        input.stock_mili,
                        input.stock_minimo_mili,
                        input.precio_venta_centavos,
                        input.rubro_id,
                        input.marca_id,
                        activo_int
                    ],
                )?;
                let producto_id = c.last_insert_rowid();

                if input.stock_mili > 0 {
                    c.execute(
                        "INSERT INTO stock_movimientos (
                            producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts
                         ) VALUES (?1, ?2, 'ALTA_CATALOGO', 'PRODUCTO', ?1, ?3, unixepoch())",
                        params![producto_id, input.stock_mili, usuario_id],
                    )?;
                }

                if let Some((codigo_norm, tipo_str)) = codigo_inicial {
                    let owner: Option<(i64, String)> = c
                        .query_row(
                            "SELECT pc.producto_id, p.nombre
                             FROM producto_codigos pc
                             JOIN productos p ON p.id = pc.producto_id
                             WHERE pc.codigo = ?1
                             LIMIT 1",
                            [codigo_norm.as_str()],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()?;
                    if let Some((owner_id, owner_nombre)) = owner {
                        return Err(CatalogoError::CodigoDuplicado {
                            codigo: codigo_norm,
                            producto_id: owner_id,
                            producto_nombre: owner_nombre,
                        });
                    }
                    c.execute(
                        "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, ?3)",
                        params![producto_id, codigo_norm, tipo_str],
                    )?;
                }

                let prod = cargar_producto_con_codigos_sync(c, producto_id)?
                    .ok_or(CatalogoError::ProductoNoEncontrado)?;
                Ok(prod)
            })
        })
        .await??;

    Ok(res)
}

pub async fn actualizar_producto_catalogo(
    db: &Database,
    producto_id: i64,
    input: ActualizarProductoCatalogoInput,
) -> Result<ProductoConCodigos, CatalogoError> {
    let nombre = input.nombre.trim().to_string();
    if nombre.is_empty() {
        return Err(CatalogoError::ProductoInvalido(
            "el nombre del producto no puede estar vacío".to_string(),
        ));
    }
    if input.precio_venta_centavos < 0 {
        return Err(CatalogoError::ProductoInvalido(
            "el precio no puede ser negativo".to_string(),
        ));
    }
    if input.stock_mili < 0 || input.stock_minimo_mili < 0 {
        return Err(CatalogoError::ProductoInvalido(
            "el stock y stock mínimo no pueden ser negativos".to_string(),
        ));
    }

    let nombre_norm = normalizar_texto_busqueda(&nombre);
    let unidad_medida = if input.permite_fraccion { "KG" } else { "UN" };
    let permite_fraccion_int = if input.permite_fraccion { 1_i64 } else { 0_i64 };
    let activo_int = if input.activo { 1_i64 } else { 0_i64 };

    let res: ProductoConCodigos = db
        .writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_actualizar_producto", |c| -> Result<ProductoConCodigos, CatalogoError> {
                let stock_actual: Option<i64> = c
                    .query_row(
                        "SELECT stock_mili FROM productos WHERE id = ?1",
                        [producto_id],
                        |r| r.get(0),
                    )
                    .optional()?;
                let Some(stock_actual) = stock_actual else {
                    return Err(CatalogoError::ProductoNoEncontrado);
                };

                if let Some(rubro_id) = input.rubro_id {
                    validar_categoria_tipo_sync(c, rubro_id, "RUBRO")?;
                }
                if let Some(marca_id) = input.marca_id {
                    validar_categoria_tipo_sync(c, marca_id, "MARCA")?;
                }

                c.execute(
                    "UPDATE productos
                     SET nombre = ?1,
                         nombre_normalizado = ?2,
                         precio_venta_centavos = ?3,
                         permite_fraccion = ?4,
                         unidad_medida = ?5,
                         stock_mili = ?6,
                         stock_minimo_mili = ?7,
                         categoria_id = ?8,
                         marca_id = ?9,
                         activo = ?10
                     WHERE id = ?11",
                    params![
                        nombre,
                        nombre_norm,
                        input.precio_venta_centavos,
                        permite_fraccion_int,
                        unidad_medida,
                        input.stock_mili,
                        input.stock_minimo_mili,
                        input.rubro_id,
                        input.marca_id,
                        activo_int,
                        producto_id
                    ],
                )?;

                let delta_stock = input.stock_mili - stock_actual;
                if delta_stock != 0 {
                    c.execute(
                        "INSERT INTO stock_movimientos (
                            producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts
                         ) VALUES (?1, ?2, 'AJUSTE_CATALOGO', 'PRODUCTO', ?1, ?3, unixepoch())",
                        params![producto_id, delta_stock, input.usuario_id],
                    )?;
                }

                let prod = cargar_producto_con_codigos_sync(c, producto_id)?
                    .ok_or(CatalogoError::ProductoNoEncontrado)?;
                Ok(prod)
            })
        })
        .await??;

    Ok(res)
}

pub async fn editar_codigo_producto(
    db: &Database,
    producto_id: i64,
    codigo_id: i64,
    input: EditarCodigoInput,
) -> Result<CodigoProductoDetalle, CatalogoError> {
    let codigo_norm = normalizar_y_validar_codigo(&input.codigo, input.tipo)?;
    let tipo_str = input.tipo.as_str().to_string();

    let res: CodigoProductoDetalle = db
        .writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_editar_codigo", |c| -> Result<CodigoProductoDetalle, CatalogoError> {
                let owner_id: Option<i64> = c
                    .query_row(
                        "SELECT producto_id FROM producto_codigos WHERE id = ?1",
                        [codigo_id],
                        |r| r.get(0),
                    )
                    .optional()?;

                match owner_id {
                    None => return Err(CatalogoError::CodigoNoEncontrado),
                    Some(owner) if owner != producto_id => {
                        return Err(CatalogoError::CodigoNoPertenece);
                    }
                    Some(_) => {}
                }

                let conflict: Option<(i64, String)> = c
                    .query_row(
                        "SELECT pc.producto_id, p.nombre
                         FROM producto_codigos pc
                         JOIN productos p ON p.id = pc.producto_id
                         WHERE pc.codigo = ?1 AND pc.id != ?2
                         LIMIT 1",
                        params![codigo_norm, codigo_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;

                if let Some((conflict_id, conflict_nombre)) = conflict {
                    return Err(CatalogoError::CodigoDuplicado {
                        codigo: codigo_norm,
                        producto_id: conflict_id,
                        producto_nombre: conflict_nombre,
                    });
                }

                c.execute(
                    "UPDATE producto_codigos SET codigo = ?1, tipo = ?2 WHERE id = ?3 AND producto_id = ?4",
                    params![codigo_norm, tipo_str, codigo_id, producto_id],
                )?;

                Ok(CodigoProductoDetalle {
                    id: codigo_id,
                    producto_id,
                    codigo: codigo_norm,
                    tipo: tipo_str,
                })
            })
        })
        .await??;

    Ok(res)
}

pub async fn agregar_codigo_producto(
    db: &Database,
    producto_id: i64,
    input: NuevoCodigoInput,
) -> Result<CodigoProductoDetalle, CatalogoError> {
    let codigo_norm = normalizar_y_validar_codigo(&input.codigo, input.tipo)?;
    let tipo_str = input.tipo.as_str().to_string();

    let res: CodigoProductoDetalle = db
        .writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_agregar_codigo", |c| {
                let prod_exists: bool = c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM productos WHERE id = ?1)",
                    [producto_id],
                    |r| r.get(0),
                )?;
                if !prod_exists {
                    return Ok::<_, DbError>(Err(CatalogoError::ProductoNoEncontrado));
                }

                let owner: Option<(i64, String)> = c
                    .query_row(
                        "SELECT pc.producto_id, p.nombre
                         FROM producto_codigos pc
                         JOIN productos p ON p.id = pc.producto_id
                         WHERE pc.codigo = ?1
                         LIMIT 1",
                        [codigo_norm.as_str()],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?;

                if let Some((owner_id, owner_nombre)) = owner {
                    return Ok(Err(CatalogoError::CodigoDuplicado {
                        codigo: codigo_norm,
                        producto_id: owner_id,
                        producto_nombre: owner_nombre,
                    }));
                }

                c.execute(
                    "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, ?3)",
                    params![producto_id, codigo_norm, tipo_str],
                )?;
                let id = c.last_insert_rowid();

                Ok(Ok(CodigoProductoDetalle {
                    id,
                    producto_id,
                    codigo: codigo_norm,
                    tipo: tipo_str,
                }))
            })
        })
        .await???;

    Ok(res)
}

pub async fn eliminar_codigo_producto(
    db: &Database,
    producto_id: i64,
    codigo_id: i64,
) -> Result<(), CatalogoError> {
    let res: () = db
        .writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_eliminar_codigo", |c| {
                let owner_id: Option<i64> = c
                    .query_row(
                        "SELECT producto_id FROM producto_codigos WHERE id = ?1",
                        [codigo_id],
                        |r| r.get(0),
                    )
                    .optional()?;

                match owner_id {
                    None => return Ok::<_, DbError>(Err(CatalogoError::CodigoNoEncontrado)),
                    Some(owner) if owner != producto_id => {
                        return Ok(Err(CatalogoError::CodigoNoPertenece))
                    }
                    Some(_) => {}
                }

                c.execute(
                    "DELETE FROM producto_codigos WHERE id = ?1 AND producto_id = ?2",
                    params![codigo_id, producto_id],
                )?;
                Ok(Ok(()))
            })
        })
        .await???;

    Ok(res)
}

pub async fn listar_categorias(
    db: &Database,
    tipo: Option<TipoCategoria>,
) -> Result<Vec<CategoriaItem>, CatalogoError> {
    let tipo_str = tipo.map(|t| t.as_str().to_string());
    db.reader()
        .query(move |conn| {
            let mut items = Vec::new();
            if let Some(ref t) = tipo_str {
                let mut stmt = conn.prepare(
                    "SELECT id, nombre, tipo FROM categorias WHERE tipo = ?1 ORDER BY nombre ASC",
                )?;
                let rows = stmt.query_map([t], |r| {
                    Ok(CategoriaItem {
                        id: r.get(0)?,
                        nombre: r.get(1)?,
                        tipo: r.get(2)?,
                    })
                })?;
                for r in rows {
                    items.push(r?);
                }
            } else {
                let mut stmt =
                    conn.prepare("SELECT id, nombre, tipo FROM categorias ORDER BY tipo ASC, nombre ASC")?;
                let rows = stmt.query_map([], |r| {
                    Ok(CategoriaItem {
                        id: r.get(0)?,
                        nombre: r.get(1)?,
                        tipo: r.get(2)?,
                    })
                })?;
                for r in rows {
                    items.push(r?);
                }
            }
            Ok(items)
        })
        .await
        .map_err(CatalogoError::Db)
}

pub async fn crear_categoria(
    db: &Database,
    input: NuevaCategoriaInput,
) -> Result<CategoriaItem, CatalogoError> {
    let nombre = input.nombre.trim().to_string();
    if nombre.is_empty() {
        return Err(CatalogoError::CategoriaInvalida(
            "el nombre de la categoría no puede estar vacío".to_string(),
        ));
    }
    let tipo_str = input.tipo.as_str().to_string();

    let res: CategoriaItem = db
        .writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_crear_categoria", |c| {
                let exists: bool = c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM categorias WHERE LOWER(nombre) = LOWER(?1))",
                    [nombre.as_str()],
                    |r| r.get(0),
                )?;
                if exists {
                    return Ok::<_, DbError>(Err(CatalogoError::CategoriaDuplicada(nombre)));
                }

                c.execute(
                    "INSERT INTO categorias (nombre, tipo) VALUES (?1, ?2)",
                    params![nombre, tipo_str],
                )?;
                let id = c.last_insert_rowid();
                Ok(Ok(CategoriaItem {
                    id,
                    nombre,
                    tipo: tipo_str,
                }))
            })
        })
        .await???;

    Ok(res)
}

pub async fn eliminar_categoria(db: &Database, id: i64) -> Result<(), CatalogoError> {
    let res: () = db
        .writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_eliminar_categoria", |c| {
                let nombre: Option<String> = c
                    .query_row(
                        "SELECT nombre FROM categorias WHERE id = ?1",
                        [id],
                        |r| r.get(0),
                    )
                    .optional()?;
                let Some(nombre) = nombre else {
                    return Ok::<_, DbError>(Err(CatalogoError::CategoriaNoEncontrado));
                };

                let en_uso: bool = c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM productos WHERE categoria_id = ?1 OR marca_id = ?1)",
                    [id],
                    |r| r.get(0),
                )?;
                if en_uso {
                    return Ok(Err(CatalogoError::CategoriaEnUso(nombre)));
                }

                match c.execute("DELETE FROM categorias WHERE id = ?1", [id]) {
                    Ok(_) => Ok(Ok(())),
                    Err(e) if e.to_string().contains("categoria en uso") => {
                        Ok(Err(CatalogoError::CategoriaEnUso(nombre)))
                    }
                    Err(e) => Err(DbError::Sqlite(e)),
                }
            })
        })
        .await???;

    Ok(res)
}

pub async fn asignar_categorias_producto(
    db: &Database,
    producto_id: i64,
    input: AsignarCategoriasInput,
) -> Result<ProductoCategorias, CatalogoError> {
    let res: ProductoCategorias = db
        .writer()
        .execute(move |conn| {
            with_savepoint(conn, "sp_asignar_cats", |c| {
                let prod_exists: bool = c.query_row(
                    "SELECT EXISTS(SELECT 1 FROM productos WHERE id = ?1)",
                    [producto_id],
                    |r| r.get(0),
                )?;
                if !prod_exists {
                    return Ok::<_, DbError>(Err(CatalogoError::ProductoNoEncontrado));
                }

                let mut rubro_nombre = None;
                if let Some(rubro_id) = input.rubro_id {
                    let row: Option<(String, String)> = c
                        .query_row(
                            "SELECT nombre, tipo FROM categorias WHERE id = ?1",
                            [rubro_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()?;
                    match row {
                        None => return Ok(Err(CatalogoError::CategoriaNoEncontrado)),
                        Some((nom, tipo)) if tipo != "RUBRO" => {
                            return Ok(Err(CatalogoError::CategoriaTipoIncompatible(format!(
                                "la categoría '{nom}' es de tipo {tipo}, se esperaba RUBRO"
                            ))));
                        }
                        Some((nom, _)) => rubro_nombre = Some(nom),
                    }
                }

                let mut marca_nombre = None;
                if let Some(marca_id) = input.marca_id {
                    let row: Option<(String, String)> = c
                        .query_row(
                            "SELECT nombre, tipo FROM categorias WHERE id = ?1",
                            [marca_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()?;
                    match row {
                        None => return Ok(Err(CatalogoError::CategoriaNoEncontrado)),
                        Some((nom, tipo)) if tipo != "MARCA" => {
                            return Ok(Err(CatalogoError::CategoriaTipoIncompatible(format!(
                                "la categoría '{nom}' es de tipo {tipo}, se esperaba MARCA"
                            ))));
                        }
                        Some((nom, _)) => marca_nombre = Some(nom),
                    }
                }

                c.execute(
                    "UPDATE productos SET categoria_id = ?1, marca_id = ?2 WHERE id = ?3",
                    params![input.rubro_id, input.marca_id, producto_id],
                )?;

                Ok(Ok(ProductoCategorias {
                    producto_id,
                    rubro_id: input.rubro_id,
                    rubro_nombre,
                    marca_id: input.marca_id,
                    marca_nombre,
                }))
            })
        })
        .await???;

    Ok(res)
}

pub async fn obtener_categorias_producto(
    db: &Database,
    producto_id: i64,
) -> Result<ProductoCategorias, CatalogoError> {
    let res: ProductoCategorias = db
        .reader()
        .query(move |conn| {
            let row: Option<ProductoCategorias> = conn
                .query_row(
                    "SELECT p.categoria_id, cr.nombre, p.marca_id, cm.nombre
                     FROM productos p
                     LEFT JOIN categorias cr ON cr.id = p.categoria_id
                     LEFT JOIN categorias cm ON cm.id = p.marca_id
                     WHERE p.id = ?1",
                    [producto_id],
                    |r| {
                        Ok(ProductoCategorias {
                            producto_id,
                            rubro_id: r.get(0)?,
                            rubro_nombre: r.get(1)?,
                            marca_id: r.get(2)?,
                            marca_nombre: r.get(3)?,
                        })
                    },
                )
                .optional()?;
            match row {
                None => Ok(Err(CatalogoError::ProductoNoEncontrado)),
                Some(cats) => Ok(Ok(cats)),
            }
        })
        .await??;
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::catalogo::TipoCodigo;
    use tempfile::TempDir;

    async fn seed_producto(
        db: &Database,
        nombre: &str,
        codigo_sku: Option<&str>,
        activo: bool,
        permite_fraccion: bool,
        precio_centavos: i64,
        stock_mili: i64,
    ) -> i64 {
        let nombre_s = nombre.to_string();
        let nombre_norm = normalizar_texto_busqueda(nombre);
        let sku_s = codigo_sku.map(|s| s.to_ascii_uppercase());
        db.writer()
            .execute(move |conn| {
                with_savepoint(conn, "sp_seed_prod", |c| {
                    c.execute(
                        "INSERT INTO productos (nombre, nombre_normalizado, unidad_medida, permite_fraccion, stock_mili, precio_venta_centavos, activo, creado_ts)
                         VALUES (?1, ?2, 'UN', ?3, ?4, ?5, ?6, 1700000000)",
                        params![
                            nombre_s,
                            nombre_norm,
                            if permite_fraccion { 1 } else { 0 },
                            stock_mili,
                            precio_centavos,
                            if activo { 1 } else { 0 }
                        ],
                    )?;
                    let pid = c.last_insert_rowid();
                    if let Some(sku) = sku_s {
                        c.execute(
                            "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, 'SKU')",
                            params![pid, sku],
                        )?;
                    }
                    Ok::<i64, DbError>(pid)
                })
            })
            .await
            .unwrap()
            .unwrap()
    }

    #[tokio::test]
    async fn busqueda_fts5_sin_tildes_enie_simbolos_y_cortos() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("cat.db"), 5000).unwrap();

        seed_producto(&db, "Caño Térmofusión 20mm", Some("CAN-20"), true, false, 1500, 5000).await;
        seed_producto(&db, "Tornillo A4 Inox", Some("A4-10"), true, false, 200, 10000).await;
        seed_producto(&db, "Codo 1/2\" M8-20", Some("M8-20"), true, false, 900, 4000).await;
        seed_producto(&db, "Adhesivo Discontinuado", Some("DISC-01"), false, false, 500, 1000).await;

        let r1 = buscar_productos(&db, "termo", true, 20).await.unwrap();
        assert_eq!(r1.len(), 1);
        assert_eq!(r1[0].nombre, "Caño Térmofusión 20mm");

        let r2 = buscar_productos(&db, "cano", true, 20).await.unwrap();
        assert_eq!(r2.len(), 1);
        assert_eq!(r2[0].nombre, "Caño Térmofusión 20mm");

        let r_short = buscar_productos(&db, "A4", true, 20).await.unwrap();
        assert_eq!(r_short.len(), 1);
        assert_eq!(r_short[0].nombre, "Tornillo A4 Inox");

        let r_sym = buscar_productos(&db, "1/2\" M8-20", true, 20).await.unwrap();
        assert_eq!(r_sym.len(), 1);
        assert_eq!(r_sym[0].nombre, "Codo 1/2\" M8-20");

        let r_inact = buscar_productos(&db, "Discontinuado", true, 20).await.unwrap();
        assert!(r_inact.is_empty());
    }

    #[tokio::test]
    async fn prioridad_exacta_duplicados_y_eliminacion_fts5() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("cat2.db"), 5000).unwrap();

        let p1 = seed_producto(&db, "Llave Combinada 10mm", Some("LLAVE-99"), true, false, 3000, 2000).await;
        let p2 = seed_producto(&db, "Producto Especial ABC-123", Some("OTRO-1"), true, false, 4000, 2000).await;

        let det = agregar_codigo_producto(
            &db,
            p1,
            NuevoCodigoInput {
                codigo: "abc-123".to_string(),
                tipo: TipoCodigo::Otro,
            },
        )
        .await
        .unwrap();
        assert_eq!(det.codigo, "ABC-123");

        let res = buscar_productos(&db, "ABC-123", true, 20).await.unwrap();
        assert!(!res.is_empty());
        assert_eq!(res[0].nombre, "Llave Combinada 10mm");
        assert!(res[0].es_match_exacto);

        let dup = agregar_codigo_producto(
            &db,
            p2,
            NuevoCodigoInput {
                codigo: "ABC-123".to_string(),
                tipo: TipoCodigo::Otro,
            },
        )
        .await;
        assert!(matches!(
            dup,
            Err(CatalogoError::CodigoDuplicado { producto_id, .. }) if producto_id == p1
        ));

        eliminar_codigo_producto(&db, p1, det.id).await.unwrap();
        let after_del = buscar_por_codigo_exacto(&db, "ABC-123", true).await;
        assert!(matches!(after_del, Err(CatalogoError::ProductoNoEncontrado)));
    }

    #[tokio::test]
    async fn categorias_rubro_marca_validacion_y_bloqueo_eliminacion() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("cats.db"), 5000).unwrap();

        let rubro = crear_categoria(
            &db,
            NuevaCategoriaInput {
                nombre: "Pinturería".to_string(),
                tipo: TipoCategoria::Rubro,
            },
        )
        .await
        .unwrap();
        let marca = crear_categoria(
            &db,
            NuevaCategoriaInput {
                nombre: "Alba".to_string(),
                tipo: TipoCategoria::Marca,
            },
        )
        .await
        .unwrap();

        let pid = seed_producto(&db, "Látex 10L", Some("LAT-10"), true, false, 15000, 3000).await;

        let asignado = asignar_categorias_producto(
            &db,
            pid,
            AsignarCategoriasInput {
                rubro_id: Some(rubro.id),
                marca_id: Some(marca.id),
            },
        )
        .await
        .unwrap();
        assert_eq!(asignado.rubro_id, Some(rubro.id));
        assert_eq!(asignado.marca_id, Some(marca.id));

        // Tipo incompatible: asignar marca como rubro
        let bad_tipo = asignar_categorias_producto(
            &db,
            pid,
            AsignarCategoriasInput {
                rubro_id: Some(marca.id),
                marca_id: None,
            },
        )
        .await;
        assert!(matches!(bad_tipo, Err(CatalogoError::CategoriaTipoIncompatible(_))));

        // Bloqueo al eliminar categoría en uso
        let del_uso = eliminar_categoria(&db, rubro.id).await;
        assert!(matches!(del_uso, Err(CatalogoError::CategoriaEnUso(_))));
    }

    #[tokio::test]
    async fn alta_rapida_edicion_ajuste_stock_y_editar_codigo_fts5() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("cat_admin.db"), 5000).unwrap();
        let admin = crate::auth::session::create_user(&db, "admin_cat", "Admin1234!", None, crate::auth::rbac::Role::Admin)
            .await
            .unwrap();

        let prod = crear_producto_rapido(
            &db,
            admin,
            CrearProductoRapidoInput {
                nombre: "Pan Lactal Artesanal".to_string(),
                precio_venta_centavos: 400_000,
                permite_fraccion: true,
                stock_mili: 1500,
                stock_minimo_mili: 500,
                rubro_id: None,
                marca_id: None,
                activo: true,
                codigo_inicial: Some(NuevoCodigoInput {
                    codigo: "7791234567890".to_string(),
                    tipo: TipoCodigo::Ean13,
                }),
            },
        )
        .await
        .unwrap();

        assert_eq!(prod.unidad_medida, "KG");
        assert!(prod.permite_fraccion);
        assert_eq!(prod.codigos.len(), 1);
        let cod_id = prod.codigos[0].id;

        // Rollback atómico por código duplicado
        let dup = crear_producto_rapido(
            &db,
            admin,
            CrearProductoRapidoInput {
                nombre: "Esmalte 1L".to_string(),
                precio_venta_centavos: 100_000,
                permite_fraccion: false,
                stock_mili: 1000,
                stock_minimo_mili: 0,
                rubro_id: None,
                marca_id: None,
                activo: true,
                codigo_inicial: Some(NuevoCodigoInput {
                    codigo: "7791234567890".to_string(),
                    tipo: TipoCodigo::Ean13,
                }),
            },
        )
        .await;
        assert!(matches!(dup, Err(CatalogoError::CodigoDuplicado { .. })));
        let no_creado = listar_productos_con_codigos(&db, Some("Esmalte")).await.unwrap();
        assert!(no_creado.is_empty());

        // Editar código dispara trigger FTS5
        let editado = editar_codigo_producto(
            &db,
            prod.id,
            cod_id,
            EditarCodigoInput {
                codigo: "  pan-alt-1  ".to_string(),
                tipo: TipoCodigo::Otro,
            },
        )
        .await
        .unwrap();
        assert_eq!(editado.codigo, "PAN-ALT-1");

        assert!(buscar_por_codigo_exacto(&db, "7791234567890", true).await.is_err());
        assert_eq!(
            buscar_por_codigo_exacto(&db, "PAN-ALT-1", true).await.unwrap().id,
            prod.id
        );

        // Actualizar producto y desactivar -> sigue visible en admin
        let act = actualizar_producto_catalogo(
            &db,
            prod.id,
            ActualizarProductoCatalogoInput {
                nombre: "Pan Lactal Integral".to_string(),
                precio_venta_centavos: 450_000,
                permite_fraccion: false,
                stock_mili: 25_000,
                stock_minimo_mili: 5_000,
                rubro_id: None,
                marca_id: None,
                activo: false,
                usuario_id: admin,
            },
        )
        .await
        .unwrap();
        assert!(!act.activo);
        assert_eq!(act.unidad_medida, "UN");

        let en_admin = listar_productos_con_codigos(&db, Some("PAN-ALT-1")).await.unwrap();
        assert_eq!(en_admin.len(), 1);
        assert!(!en_admin[0].activo);

        let pid = prod.id;
        let mov_delta: i64 = db
            .reader()
            .query(move |c| {
                c.query_row(
                    "SELECT cantidad_mili FROM stock_movimientos WHERE producto_id = ?1 AND motivo = 'AJUSTE_CATALOGO'",
                    [pid],
                    |r| r.get(0),
                )
                .map_err(DbError::Sqlite)
            })
            .await
            .unwrap();
        assert_eq!(mov_delta, 23_500);
    }
}
