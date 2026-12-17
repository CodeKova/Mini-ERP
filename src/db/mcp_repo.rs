use rusqlite::Connection;

use crate::domain::catalogo::normalizar_texto_busqueda;
use crate::domain::mcp::{
    CatalogoCategoriaItem, CatalogoClienteItem, CatalogoCodigoItem, CatalogoConsultarArgs,
    CatalogoConsultarResponse, CatalogoProductoItem, CatalogoProveedorItem, EntidadCatalogo,
};

use super::{Database, DbError};

/// Consulta maestros existentes exclusivamente sobre `DbReader` (`query_only = ON`).
pub async fn consultar_catalogo(
    db: &Database,
    args: &CatalogoConsultarArgs,
    limit: usize,
) -> Result<CatalogoConsultarResponse, DbError> {
    let entidad = args.entidad;
    let query = args
        .query
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let solo_activos = args.solo_activos.unwrap_or(false);

    db.reader()
        .query(move |conn| match entidad {
            EntidadCatalogo::Productos => {
                let items = consultar_productos(conn, query.as_deref(), solo_activos, limit)?;
                Ok(CatalogoConsultarResponse::Productos {
                    total: items.len(),
                    items,
                })
            }
            EntidadCatalogo::Categorias => {
                let items = consultar_categorias(conn, query.as_deref(), limit)?;
                Ok(CatalogoConsultarResponse::Categorias {
                    total: items.len(),
                    items,
                })
            }
            EntidadCatalogo::Proveedores => {
                let items = consultar_proveedores(conn, query.as_deref(), solo_activos, limit)?;
                Ok(CatalogoConsultarResponse::Proveedores {
                    total: items.len(),
                    items,
                })
            }
            EntidadCatalogo::Clientes => {
                let items = consultar_clientes(conn, query.as_deref(), solo_activos, limit)?;
                Ok(CatalogoConsultarResponse::Clientes {
                    total: items.len(),
                    items,
                })
            }
        })
        .await
}

fn consultar_productos(
    conn: &Connection,
    query: Option<&str>,
    solo_activos: bool,
    limit: usize,
) -> Result<Vec<CatalogoProductoItem>, rusqlite::Error> {
    let mut items = Vec::new();
    let limit_i64 = limit as i64;

    if let Some(q) = query {
        let q_upper = q.to_ascii_uppercase();
        let like_code = format!("%{q_upper}%");
        let q_norm = normalizar_texto_busqueda(q);
        let like_name = format!("%{q_norm}%");

        let mut stmt = conn.prepare(
            "SELECT DISTINCT p.id, p.nombre, c_rubro.nombre, c_marca.nombre,
                    p.unidad_medida, p.permite_fraccion, p.costo_neto_centavos,
                    p.ganancia_objetivo_bp, p.precio_venta_centavos,
                    p.stock_mili, p.stock_minimo_mili, p.activo,
                    CASE WHEN EXISTS(
                        SELECT 1 FROM producto_codigos pc2
                        WHERE pc2.producto_id = p.id AND UPPER(pc2.codigo) = ?1
                    ) THEN 0 ELSE 1 END AS exact_rank
             FROM productos p
             LEFT JOIN categorias c_rubro ON c_rubro.id = p.categoria_id
             LEFT JOIN categorias c_marca ON c_marca.id = p.marca_id
             LEFT JOIN producto_codigos pc ON pc.producto_id = p.id
             WHERE (?2 = 0 OR p.activo = 1)
               AND (UPPER(COALESCE(pc.codigo, '')) LIKE ?3 OR p.nombre_normalizado LIKE ?4)
             ORDER BY exact_rank ASC, p.nombre ASC
             LIMIT ?5",
        )?;

        let activo_flag: i64 = if solo_activos { 1 } else { 0 };
        let rows = stmt.query_map(
            rusqlite::params![q_upper, activo_flag, like_code, like_name, limit_i64],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)? != 0,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, i64>(10)?,
                    r.get::<_, i64>(11)? != 0,
                ))
            },
        )?;

        for row in rows {
            let (
                id,
                nombre,
                rubro,
                marca,
                unidad_medida,
                permite_fraccion,
                costo_neto_centavos,
                ganancia_objetivo_bp,
                precio_venta_centavos,
                stock_mili,
                stock_minimo_mili,
                activo,
            ) = row?;
            let codigos = cargar_codigos_producto(conn, id)?;
            items.push(CatalogoProductoItem {
                id,
                nombre,
                codigos,
                rubro,
                marca,
                unidad_medida,
                permite_fraccion,
                costo_neto_centavos,
                ganancia_objetivo_bp,
                precio_venta_centavos,
                stock_mili,
                stock_minimo_mili,
                activo,
            });
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT p.id, p.nombre, c_rubro.nombre, c_marca.nombre,
                    p.unidad_medida, p.permite_fraccion, p.costo_neto_centavos,
                    p.ganancia_objetivo_bp, p.precio_venta_centavos,
                    p.stock_mili, p.stock_minimo_mili, p.activo
             FROM productos p
             LEFT JOIN categorias c_rubro ON c_rubro.id = p.categoria_id
             LEFT JOIN categorias c_marca ON c_marca.id = p.marca_id
             WHERE (?1 = 0 OR p.activo = 1)
             ORDER BY p.nombre ASC
             LIMIT ?2",
        )?;

        let activo_flag: i64 = if solo_activos { 1 } else { 0 };
        let rows = stmt.query_map(rusqlite::params![activo_flag, limit_i64], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, i64>(5)? != 0,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
                r.get::<_, i64>(8)?,
                r.get::<_, i64>(9)?,
                r.get::<_, i64>(10)?,
                r.get::<_, i64>(11)? != 0,
            ))
        })?;

        for row in rows {
            let (
                id,
                nombre,
                rubro,
                marca,
                unidad_medida,
                permite_fraccion,
                costo_neto_centavos,
                ganancia_objetivo_bp,
                precio_venta_centavos,
                stock_mili,
                stock_minimo_mili,
                activo,
            ) = row?;
            let codigos = cargar_codigos_producto(conn, id)?;
            items.push(CatalogoProductoItem {
                id,
                nombre,
                codigos,
                rubro,
                marca,
                unidad_medida,
                permite_fraccion,
                costo_neto_centavos,
                ganancia_objetivo_bp,
                precio_venta_centavos,
                stock_mili,
                stock_minimo_mili,
                activo,
            });
        }
    }

    Ok(items)
}

fn cargar_codigos_producto(
    conn: &Connection,
    producto_id: i64,
) -> Result<Vec<CatalogoCodigoItem>, rusqlite::Error> {
    let mut stmt = conn.prepare(
        "SELECT codigo, tipo FROM producto_codigos WHERE producto_id = ?1 ORDER BY id ASC",
    )?;
    let rows = stmt.query_map([producto_id], |r| {
        Ok(CatalogoCodigoItem {
            codigo: r.get(0)?,
            tipo: r.get(1)?,
        })
    })?;
    let mut codigos = Vec::new();
    for row in rows {
        codigos.push(row?);
    }
    Ok(codigos)
}

fn consultar_categorias(
    conn: &Connection,
    query: Option<&str>,
    limit: usize,
) -> Result<Vec<CatalogoCategoriaItem>, rusqlite::Error> {
    let like = query.map(|q| format!("%{}%", q.to_lowercase()));
    let mut stmt = conn.prepare(
        "SELECT id, nombre, tipo
         FROM categorias
         WHERE (?1 IS NULL OR LOWER(nombre) LIKE ?1)
         ORDER BY nombre ASC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(rusqlite::params![like, limit as i64], |r| {
        Ok(CatalogoCategoriaItem {
            id: r.get(0)?,
            nombre: r.get(1)?,
            tipo: r.get(2)?,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

fn consultar_proveedores(
    conn: &Connection,
    query: Option<&str>,
    solo_activos: bool,
    limit: usize,
) -> Result<Vec<CatalogoProveedorItem>, rusqlite::Error> {
    let like = query.map(|q| format!("%{}%", q.to_lowercase()));
    let activo_flag: i64 = if solo_activos { 1 } else { 0 };
    let mut stmt = conn.prepare(
        "SELECT id, razon_social, cuit, telefono, activo
         FROM proveedores
         WHERE (?1 = 0 OR activo = 1)
           AND (?2 IS NULL OR LOWER(razon_social) LIKE ?2 OR LOWER(COALESCE(cuit, '')) LIKE ?2)
         ORDER BY razon_social ASC
         LIMIT ?3",
    )?;
    let rows = stmt.query_map(rusqlite::params![activo_flag, like, limit as i64], |r| {
        Ok(CatalogoProveedorItem {
            id: r.get(0)?,
            razon_social: r.get(1)?,
            cuit: r.get(2)?,
            telefono: r.get(3)?,
            activo: r.get::<_, i64>(4)? != 0,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

fn consultar_clientes(
    conn: &Connection,
    query: Option<&str>,
    solo_activos: bool,
    limit: usize,
) -> Result<Vec<CatalogoClienteItem>, rusqlite::Error> {
    let like = query.map(|q| format!("%{}%", q.to_lowercase()));
    let activo_flag: i64 = if solo_activos { 1 } else { 0 };
    let mut stmt = conn.prepare(
        "SELECT id, nombre, documento, telefono, limite_credito_centavos, activo
         FROM clientes
         WHERE (?1 = 0 OR activo = 1)
           AND (?2 IS NULL OR LOWER(nombre) LIKE ?2 OR LOWER(COALESCE(documento, '')) LIKE ?2)
         ORDER BY nombre ASC
         LIMIT ?3",
    )?;
    let rows = stmt.query_map(rusqlite::params![activo_flag, like, limit as i64], |r| {
        Ok(CatalogoClienteItem {
            id: r.get(0)?,
            nombre: r.get(1)?,
            documento: r.get(2)?,
            telefono: r.get(3)?,
            limite_credito_centavos: r.get(4)?,
            activo: r.get::<_, i64>(5)? != 0,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::session::reset_admin;
    use crate::db::ingesta_repo::ejecutar_lote_ingesta;
    use crate::domain::ingesta::{
        validar_y_normalizar_lote, CategoriaIngestaDto, ClienteIngestaDto, IngestaLoteRequest,
        ModoIngesta, ProductoIngestaDto, ProveedorIngestaDto,
    };
    use tempfile::TempDir;

    #[tokio::test]
    async fn consultar_catalogo_en_db_reader_cubre_cuatro_entidades() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("mcp_repo.db"), 5000).unwrap();
        reset_admin(&db, "admin", "secret").unwrap();
        let admin_id: i64 = db
            .reader()
            .query(|conn| Ok(conn.query_row("SELECT id FROM usuarios WHERE username = 'admin'", [], |r| r.get(0))?))
            .await
            .unwrap();

        let req = IngestaLoteRequest {
            idempotency_key: "44444444-4444-4444-8444-444444444444".to_string(),
            modo: ModoIngesta::CrearSolo,
            dry_run: false,
            categorias: vec![CategoriaIngestaDto {
                nombre: "Electricidad".to_string(),
                tipo: "RUBRO".to_string(),
            }],
            proveedores: vec![ProveedorIngestaDto {
                razon_social: "Proveedora Norte".to_string(),
                cuit: Some("30-71112223-4".to_string()),
                telefono: None,
                activo: Some(true),
            }],
            clientes: vec![ClienteIngestaDto {
                nombre: "Juan Perez".to_string(),
                documento: Some("30123456".to_string()),
                telefono: None,
                limite_credito_centavos: Some(50_000),
                activo: Some(true),
            }],
            productos: vec![ProductoIngestaDto {
                codigo: "CAB-25".to_string(),
                tipo_codigo: "SKU".to_string(),
                codigos_secundarios: vec![],
                nombre: "Cable 2.5mm".to_string(),
                rubro: Some("Electricidad".to_string()),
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
        ejecutar_lote_ingesta(&db, validar_y_normalizar_lote(&req).unwrap(), admin_id, None)
            .await
            .unwrap();

        let res_prod = consultar_catalogo(
            &db,
            &CatalogoConsultarArgs {
                entidad: EntidadCatalogo::Productos,
                query: Some("CAB-25".to_string()),
                limit: Some(10),
                solo_activos: Some(true),
            },
            10,
        )
        .await
        .unwrap();
        match res_prod {
            CatalogoConsultarResponse::Productos { total, items } => {
                assert_eq!(total, 1);
                assert_eq!(items[0].nombre, "Cable 2.5mm");
                assert_eq!(items[0].precio_venta_centavos, 15_000);
                assert_eq!(items[0].codigos[0].codigo, "CAB-25");
            }
            _ => panic!("se esperaba Productos"),
        }

        let res_cat = consultar_catalogo(
            &db,
            &CatalogoConsultarArgs {
                entidad: EntidadCatalogo::Categorias,
                query: Some("electr".to_string()),
                limit: None,
                solo_activos: None,
            },
            25,
        )
        .await
        .unwrap();
        assert!(matches!(res_cat, CatalogoConsultarResponse::Categorias { total: 1, .. }));

        let res_prov = consultar_catalogo(
            &db,
            &CatalogoConsultarArgs {
                entidad: EntidadCatalogo::Proveedores,
                query: Some("norte".to_string()),
                limit: None,
                solo_activos: Some(true),
            },
            25,
        )
        .await
        .unwrap();
        assert!(matches!(res_prov, CatalogoConsultarResponse::Proveedores { total: 1, .. }));

        let res_cli = consultar_catalogo(
            &db,
            &CatalogoConsultarArgs {
                entidad: EntidadCatalogo::Clientes,
                query: Some("30123456".to_string()),
                limit: None,
                solo_activos: Some(true),
            },
            25,
        )
        .await
        .unwrap();
        assert!(matches!(res_cli, CatalogoConsultarResponse::Clientes { total: 1, .. }));
    }
}
