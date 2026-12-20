use rusqlite::{params, Connection, OptionalExtension};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::db::caja_repo::with_savepoint;
use crate::db::{Database, DbError};
use crate::domain::catalogo::CategoriaItem;
use crate::domain::inventario::{
    clasificar_estado_stock, validar_ajuste_input, AjusteStockInput, AjusteStockResult,
    EstadoStockFiltro, InventarioError, InventarioFiltro, InventarioResumen, InventarioVista,
    MovimientoStockRow, ProductoInventarioRow,
};

fn now_unix_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Consulta el inventario filtrado, KPIs agregados y últimos movimientos en `DbReader` (`query_only = ON`).
pub async fn consultar_inventario(
    db: &Database,
    filtro: InventarioFiltro,
) -> Result<InventarioVista, InventarioError> {
    db.reader()
        .query(move |conn| Ok(consultar_inventario_sync(conn, &filtro)))
        .await
        .map_err(InventarioError::Db)?
}

pub fn consultar_inventario_sync(
    conn: &Connection,
    filtro: &InventarioFiltro,
) -> Result<InventarioVista, InventarioError> {
    let q_norm = filtro.q_normalizada();
    let estado = filtro.estado_enum();
    let categoria_id = filtro.categoria_id.filter(|id| *id > 0);

    let (total_productos, stock_negativo, stock_critico, stock_normal, inactivos, valorizacion): (
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
    ) = conn
        .query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN activo = 1 AND stock_mili < 0 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN activo = 1 AND stock_minimo_mili > 0 AND stock_mili >= 0 AND stock_mili <= stock_minimo_mili THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN activo = 1 AND (stock_mili >= 0 AND (stock_minimo_mili <= 0 OR stock_mili > stock_minimo_mili)) THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN activo = 0 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN activo = 1 AND stock_mili > 0 THEN (stock_mili * costo_neto_centavos) / 1000 ELSE 0 END), 0)
             FROM productos",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .map_err(DbError::from)?;

    let resumen = InventarioResumen {
        total_productos,
        stock_negativo,
        stock_critico,
        stock_normal,
        inactivos,
        valorizacion_costo_centavos: valorizacion,
    };

    let mut stmt_cats = conn
        .prepare_cached("SELECT id, nombre, tipo FROM categorias ORDER BY nombre ASC")
        .map_err(DbError::from)?;
    let categorias = stmt_cats
        .query_map([], |r| {
            Ok(CategoriaItem {
                id: r.get(0)?,
                nombre: r.get(1)?,
                tipo: r.get(2)?,
            })
        })
        .map_err(DbError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(DbError::from)?;

    // Leemos los productos con JOIN opcional a categorías y filtramos texto Unicode es-AR en Rust
    // para evitar limitaciones ASCII de LOWER() en SQLite.
    let mut stmt = conn
        .prepare_cached(
            "SELECT
                p.id,
                p.nombre,
                p.nombre_normalizado,
                p.categoria_id,
                c.nombre,
                p.unidad_medida,
                p.permite_fraccion,
                p.stock_mili,
                p.stock_minimo_mili,
                p.costo_neto_centavos,
                p.precio_venta_centavos,
                p.activo
             FROM productos p
             LEFT JOIN categorias c ON c.id = p.categoria_id
             WHERE (?1 IS NULL OR p.categoria_id = ?1)
             ORDER BY
                CASE
                    WHEN p.activo = 1 AND p.stock_mili < 0 THEN 0
                    WHEN p.activo = 1 AND p.stock_minimo_mili > 0 AND p.stock_mili <= p.stock_minimo_mili THEN 1
                    WHEN p.activo = 1 THEN 2
                    ELSE 3
                END ASC,
                p.nombre ASC,
                p.id ASC
             LIMIT 300",
        )
        .map_err(DbError::from)?;

    let mut productos = Vec::new();
    let rows = stmt
        .query_map(params![categoria_id], |r| {
            let activo_i64: i64 = r.get(11)?;
            let permite_i64: i64 = r.get(6)?;
            Ok((
                r.get::<_, String>(2)?,
                ProductoInventarioRow {
                    id: r.get(0)?,
                    nombre: r.get(1)?,
                    categoria_id: r.get(3)?,
                    categoria_nombre: r.get(4)?,
                    unidad_medida: r.get(5)?,
                    permite_fraccion: permite_i64 != 0,
                    stock_mili: r.get(7)?,
                    stock_minimo_mili: r.get(8)?,
                    costo_neto_centavos: r.get(9)?,
                    precio_venta_centavos: r.get(10)?,
                    activo: activo_i64 != 0,
                    estado_stock: String::new(),
                },
            ))
        })
        .map_err(DbError::from)?;

    for item in rows {
        let (nombre_norm, mut row) = item.map_err(DbError::from)?;
        let estado_row = clasificar_estado_stock(row.activo, row.stock_mili, row.stock_minimo_mili);

        let coincide_estado = match estado {
            EstadoStockFiltro::Todos => true,
            EstadoStockFiltro::Negativo => estado_row == "NEGATIVO",
            EstadoStockFiltro::Critico => estado_row == "CRITICO",
            EstadoStockFiltro::Normal => estado_row == "NORMAL",
            EstadoStockFiltro::Inactivo => estado_row == "INACTIVO",
        };
        if !coincide_estado {
            continue;
        }

        if let Some(ref q) = q_norm {
            let nombre_lower = row.nombre.to_lowercase();
            let norm_lower = nombre_norm.to_lowercase();
            let norm_busqueda = crate::domain::catalogo::normalizar_texto_busqueda(&row.nombre);
            let coincide_q = norm_lower.contains(q.as_str())
                || norm_busqueda.contains(q.as_str())
                || nombre_lower.contains(q.as_str());
            if !coincide_q {
                continue;
            }
        }

        row.estado_stock = estado_row.to_string();
        productos.push(row);
    }

    let mut stmt_movs = conn
        .prepare_cached(
            "SELECT
                sm.id,
                sm.producto_id,
                p.nombre,
                sm.cantidad_mili,
                sm.motivo,
                sm.referencia_tipo,
                u.username,
                sm.creado_ts
             FROM stock_movimientos sm
             JOIN productos p ON p.id = sm.producto_id
             JOIN usuarios u ON u.id = sm.usuario_id
             ORDER BY sm.creado_ts DESC, sm.id DESC
             LIMIT 25",
        )
        .map_err(DbError::from)?;

    let movimientos = stmt_movs
        .query_map([], |r| {
            Ok(MovimientoStockRow {
                id: r.get(0)?,
                producto_id: r.get(1)?,
                producto_nombre: r.get(2)?,
                cantidad_mili: r.get(3)?,
                motivo: r.get(4)?,
                referencia_tipo: r.get(5)?,
                usuario_nombre: r.get(6)?,
                creado_ts: r.get(7)?,
            })
        })
        .map_err(DbError::from)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(DbError::from)?;

    Ok(InventarioVista {
        resumen,
        productos,
        movimientos,
        categorias,
        filtro_q: filtro.q.clone().unwrap_or_default(),
        filtro_categoria_id: categoria_id,
        filtro_estado: estado.as_str().to_string(),
    })
}

/// Ejecuta un ajuste manual de stock atómico (`SAVEPOINT`) con movimiento y auditoría inmutable.
pub async fn ajustar_stock_manual(
    db: &Database,
    usuario_id: i64,
    input: AjusteStockInput,
) -> Result<AjusteStockResult, InventarioError> {
    let motivo = validar_ajuste_input(&input)?;
    let producto_id = input.producto_id;
    let cantidad_mili = input.cantidad_mili;
    let ts = now_unix_ts();

    db.writer()
        .execute(move |conn| {
            let res: Result<AjusteStockResult, InventarioError> =
                with_savepoint(conn, "sp_inv_ajuste", |c| {
                    let row: Option<(String, i64)> = c
                        .query_row(
                            "SELECT nombre, stock_mili FROM productos WHERE id = ?1",
                            params![producto_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .optional()
                        .map_err(DbError::from)?;

                    let Some((producto_nombre, stock_anterior_mili)) = row else {
                        return Err(InventarioError::ProductoNoEncontrado(producto_id));
                    };

                    let stock_nuevo_mili = stock_anterior_mili
                        .checked_add(cantidad_mili)
                        .ok_or(InventarioError::OverflowStock)?;

                    c.execute(
                        "UPDATE productos SET stock_mili = ?1 WHERE id = ?2",
                        params![stock_nuevo_mili, producto_id],
                    )
                    .map_err(DbError::from)?;

                    c.execute(
                        "INSERT INTO stock_movimientos (
                            producto_id, cantidad_mili, motivo, referencia_tipo, referencia_id, usuario_id, creado_ts
                        ) VALUES (?1, ?2, ?3, 'AJUSTE_MANUAL', NULL, ?4, ?5)",
                        params![producto_id, cantidad_mili, motivo, usuario_id, ts],
                    )
                    .map_err(DbError::from)?;
                    let movimiento_id = c.last_insert_rowid();

                    let detalle = format!(
                        "delta_mili={cantidad_mili} anterior_mili={stock_anterior_mili} nuevo_mili={stock_nuevo_mili} motivo={motivo}"
                    );
                    c.execute(
                        "INSERT INTO admin_auditoria (
                            usuario_id, accion, objetivo_tipo, objetivo_id, detalle, creado_ts
                        ) VALUES (?1, 'INVENTARIO_AJUSTE_MANUAL', 'producto', ?2, ?3, ?4)",
                        params![usuario_id, producto_id.to_string(), detalle, ts],
                    )
                    .map_err(DbError::from)?;
                    let auditoria_id = c.last_insert_rowid();

                    Ok(AjusteStockResult {
                        producto_id,
                        producto_nombre,
                        stock_anterior_mili,
                        cantidad_mili,
                        stock_nuevo_mili,
                        movimiento_id,
                        auditoria_id,
                    })
                })?;
            Ok(res)
        })
        .await
        .map_err(InventarioError::Db)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::create_user;
    use tempfile::TempDir;

    #[tokio::test]
    async fn busqueda_unicode_es_ar_y_ajuste_manual_atomico() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("inv.db"), 5000).unwrap();
        let admin = create_user(&db, "admin_inv", "secret123", None, Role::Admin)
            .await
            .unwrap();

        let prod_id: i64 = db
            .writer()
            .execute(|conn| {
                conn.execute(
                    "INSERT INTO productos (
                        nombre, nombre_normalizado, unidad_medida, permite_fraccion,
                        stock_mili, stock_minimo_mili, costo_neto_centavos,
                        ganancia_objetivo_bp, precio_venta_centavos, activo, creado_ts
                    ) VALUES (?1, ?2, 'UN', 0, 5000, 1000, 2000, 3000, 2600, 1, 1000)",
                    params![
                        "Caño Ñandú Eléctrico Ávila",
                        crate::domain::catalogo::normalizar_texto_busqueda(
                            "Caño Ñandú Eléctrico Ávila"
                        )
                    ],
                )?;
                Ok(conn.last_insert_rowid())
            })
            .await
            .unwrap();

        let vista = consultar_inventario(
            &db,
            InventarioFiltro {
                q: Some("caño ñandú eléctrico ávila".to_string()),
                categoria_id: None,
                estado: Some("todos".to_string()),
            },
        )
        .await
        .unwrap();
        assert_eq!(vista.productos.len(), 1);
        assert_eq!(vista.productos[0].id, prod_id);

        let res = ajustar_stock_manual(
            &db,
            admin,
            AjusteStockInput {
                producto_id: prod_id,
                cantidad_mili: -2000,
                motivo: "Conteo físico por merma".to_string(),
            },
        )
        .await
        .unwrap();
        assert_eq!(res.stock_anterior_mili, 5000);
        assert_eq!(res.stock_nuevo_mili, 3000);

        let (stock, mov_cnt, aud_cnt): (i64, i64, i64) = db
            .reader()
            .query(move |conn| {
                let s: i64 = conn.query_row(
                    "SELECT stock_mili FROM productos WHERE id = ?1",
                    params![prod_id],
                    |r| r.get(0),
                )?;
                let m: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM stock_movimientos WHERE producto_id = ?1 AND referencia_tipo = 'AJUSTE_MANUAL' AND cantidad_mili = -2000",
                    params![prod_id],
                    |r| r.get(0),
                )?;
                let a: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM admin_auditoria WHERE accion = 'INVENTARIO_AJUSTE_MANUAL' AND objetivo_id = ?1",
                    params![prod_id.to_string()],
                    |r| r.get(0),
                )?;
                Ok((s, m, a))
            })
            .await
            .unwrap();
        assert_eq!(stock, 3000);
        assert_eq!(mov_cnt, 1);
        assert_eq!(aud_cnt, 1);

        // Verificar EXPLAIN QUERY PLAN sobre la consulta de alertas de stock
        let plan: Vec<String> = db
            .reader()
            .query(|conn| {
                let mut stmt = conn.prepare(
                    "EXPLAIN QUERY PLAN SELECT id, nombre, stock_mili, stock_minimo_mili
                     FROM productos
                     WHERE stock_mili < 0
                     ORDER BY stock_mili ASC, id ASC
                     LIMIT 100",
                )?;
                let rows = stmt
                    .query_map([], |r| r.get::<_, String>(3))?
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(rows)
            })
            .await
            .unwrap();
        assert!(!plan.is_empty(), "EXPLAIN QUERY PLAN no debe estar vacío");
    }
}
