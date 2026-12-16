use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};

use crate::db::caja_repo::with_savepoint;
use crate::db::{Database, DbError};
use crate::domain::catalogo::normalizar_texto_busqueda;
use crate::domain::csv_bridge::{
    formatear_ts_yyyy_mm_dd, parsear_catalogo_csv, parsear_fecha_yyyy_mm_dd_fin_ts,
    parsear_fecha_yyyy_mm_dd_inicio_ts, sanitizar_celda_csv, CsvError, CsvFilaError,
    CsvImportResumen, UTF8_BOM,
};
use crate::domain::money::{
    formatear_bp_porcentaje, formatear_centavos_decimal, formatear_mili_decimal, BasisPoints,
    Centavos, MiliUnidades,
};

fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn resolver_o_crear_categoria(
    conn: &Connection,
    nombre: &str,
    tipo_esperado: &str,
    fila: usize,
    campo: &str,
) -> Result<i64, CsvError> {
    let existing: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, tipo FROM categorias WHERE LOWER(nombre) = LOWER(?1)",
            [nombre],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(DbError::from)?;

    if let Some((id, tipo_actual)) = existing {
        if tipo_actual != tipo_esperado {
            return Err(CsvError::Validacion(vec![CsvFilaError {
                fila,
                campo: campo.to_string(),
                mensaje: format!(
                    "la categoría '{nombre}' ya existe con tipo {tipo_actual}, se esperaba {tipo_esperado}"
                ),
            }]));
        }
        return Ok(id);
    }

    conn.execute(
        "INSERT INTO categorias (nombre, tipo) VALUES (?1, ?2)",
        params![nombre, tipo_esperado],
    )
    .map_err(DbError::from)?;
    Ok(conn.last_insert_rowid())
}

/// Importa un CSV de catálogo en una única transacción `BEGIN IMMEDIATE` (todo-o-nada).
/// En productos existentes preserva `stock_mili` intacto; en altas registra `stock_movimientos`.
pub async fn importar_catalogo_csv(
    db: &Database,
    usuario_id: i64,
    bytes: &[u8],
) -> Result<CsvImportResumen, CsvError> {
    let filas = parsear_catalogo_csv(bytes).map_err(CsvError::Validacion)?;
    let total_procesados = filas.len();

    let res: CsvImportResumen = db
        .writer()
        .execute(move |conn| {
            with_savepoint(
                conn,
                "sp_importar_csv",
                |c| -> Result<CsvImportResumen, CsvError> {
                    let mut creados = 0_usize;
                    let mut actualizados = 0_usize;
                    let ts = now_ts();

                    for fila in filas {
                        let rubro_id = match fila.rubro.as_deref() {
                            Some(r) => {
                                Some(resolver_o_crear_categoria(c, r, "RUBRO", fila.fila, "rubro")?)
                            }
                            None => None,
                        };
                        let marca_id = match fila.marca.as_deref() {
                            Some(m) => {
                                Some(resolver_o_crear_categoria(c, m, "MARCA", fila.fila, "marca")?)
                            }
                            None => None,
                        };

                        let existing_prod_id: Option<i64> = c
                            .query_row(
                                "SELECT producto_id FROM producto_codigos WHERE codigo = ?1 LIMIT 1",
                                [fila.codigo.as_str()],
                                |r| r.get(0),
                            )
                            .optional()
                            .map_err(DbError::from)?;

                        let nombre_norm = normalizar_texto_busqueda(&fila.nombre);

                        if let Some(prod_id) = existing_prod_id {
                            c.execute(
                                "UPDATE productos
                                 SET categoria_id = ?1,
                                     marca_id = ?2,
                                     nombre = ?3,
                                     nombre_normalizado = ?4,
                                     unidad_medida = ?5,
                                     permite_fraccion = ?6,
                                     costo_neto_centavos = ?7,
                                     ganancia_objetivo_bp = ?8,
                                     precio_venta_centavos = ?9,
                                     activo = ?10
                                 WHERE id = ?11",
                                params![
                                    rubro_id,
                                    marca_id,
                                    fila.nombre,
                                    nombre_norm,
                                    fila.unidad_medida,
                                    if fila.permite_fraccion { 1 } else { 0 },
                                    fila.costo_neto_centavos,
                                    fila.ganancia_objetivo_bp,
                                    fila.precio_venta_centavos,
                                    if fila.activo { 1 } else { 0 },
                                    prod_id
                                ],
                            )
                            .map_err(DbError::from)?;
                            actualizados += 1;
                        } else {
                            c.execute(
                                "INSERT INTO productos (
                                    categoria_id, marca_id, nombre, nombre_normalizado,
                                    unidad_medida, permite_fraccion, stock_mili,
                                    costo_neto_centavos, ganancia_objetivo_bp, precio_venta_centavos,
                                    activo, creado_ts
                                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                                params![
                                    rubro_id,
                                    marca_id,
                                    fila.nombre,
                                    nombre_norm,
                                    fila.unidad_medida,
                                    if fila.permite_fraccion { 1 } else { 0 },
                                    fila.stock_inicial_mili,
                                    fila.costo_neto_centavos,
                                    fila.ganancia_objetivo_bp,
                                    fila.precio_venta_centavos,
                                    if fila.activo { 1 } else { 0 },
                                    ts
                                ],
                            )
                            .map_err(DbError::from)?;
                            let prod_id = c.last_insert_rowid();

                            c.execute(
                                "INSERT INTO producto_codigos (producto_id, codigo, tipo) VALUES (?1, ?2, ?3)",
                                params![prod_id, fila.codigo, fila.tipo_codigo.as_str()],
                            )
                            .map_err(DbError::from)?;

                            if fila.stock_inicial_mili > 0 {
                                c.execute(
                                    "INSERT INTO stock_movimientos (
                                        producto_id, cantidad_mili, motivo, referencia_tipo,
                                        referencia_id, usuario_id, creado_ts
                                     ) VALUES (?1, ?2, 'IMPORTACION_CSV', 'CSV', NULL, ?3, ?4)",
                                    params![prod_id, fila.stock_inicial_mili, usuario_id, ts],
                                )
                                .map_err(DbError::from)?;
                            }
                            creados += 1;
                        }
                    }

                    Ok(CsvImportResumen {
                        creados,
                        actualizados,
                        total_procesados,
                    })
                },
            )
        })
        .await??;

    Ok(res)
}

fn finalizar_csv(writer: csv::Writer<Vec<u8>>) -> Result<String, CsvError> {
    let bytes = writer
        .into_inner()
        .map_err(|e| CsvError::Formato(e.to_string()))?;
    let body = String::from_utf8(bytes).map_err(|e| CsvError::Formato(e.to_string()))?;
    Ok(format!("{UTF8_BOM}{body}"))
}

/// Exporta el catálogo completo en UTF-8 con BOM, delimitador `;` y sanitización anti-fórmulas.
pub async fn exportar_catalogo_csv(db: &Database) -> Result<String, CsvError> {
    let rows_data = db
        .reader()
        .query(|conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    COALESCE((SELECT pc.codigo FROM producto_codigos pc WHERE pc.producto_id = p.id ORDER BY pc.id ASC LIMIT 1), ''),
                    COALESCE((SELECT pc.tipo FROM producto_codigos pc WHERE pc.producto_id = p.id ORDER BY pc.id ASC LIMIT 1), 'SKU'),
                    p.nombre,
                    COALESCE(cr.nombre, ''),
                    COALESCE(cm.nombre, ''),
                    p.unidad_medida,
                    p.permite_fraccion,
                    p.costo_neto_centavos,
                    p.ganancia_objetivo_bp,
                    p.precio_venta_centavos,
                    p.stock_mili,
                    p.activo
                 FROM productos p
                 LEFT JOIN categorias cr ON cr.id = p.categoria_id
                 LEFT JOIN categorias cm ON cm.id = p.marca_id
                 ORDER BY p.nombre ASC, p.id ASC",
            )?;
            let mapped = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, i64>(10)?,
                    r.get::<_, i64>(11)?,
                ))
            })?;
            let mut out = Vec::new();
            for row in mapped {
                out.push(row?);
            }
            Ok(out)
        })
        .await?;

    let mut wtr = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    wtr.write_record([
        "codigo",
        "tipo_codigo",
        "nombre",
        "rubro",
        "marca",
        "unidad_medida",
        "permite_fraccion",
        "costo_neto",
        "ganancia_objetivo_pct",
        "precio_venta",
        "stock",
        "activo",
    ])
    .map_err(|e| CsvError::Formato(e.to_string()))?;

    for (
        codigo,
        tipo_codigo,
        nombre,
        rubro,
        marca,
        unidad_medida,
        permite_fraccion,
        costo_neto,
        ganancia_bp,
        precio_venta,
        stock_mili,
        activo,
    ) in rows_data
    {
        wtr.write_record([
            sanitizar_celda_csv(&codigo),
            tipo_codigo,
            sanitizar_celda_csv(&nombre),
            sanitizar_celda_csv(&rubro),
            sanitizar_celda_csv(&marca),
            sanitizar_celda_csv(&unidad_medida),
            if permite_fraccion != 0 { "1" } else { "0" }.to_string(),
            formatear_centavos_decimal(Centavos(costo_neto)),
            formatear_bp_porcentaje(BasisPoints(ganancia_bp)),
            formatear_centavos_decimal(Centavos(precio_venta)),
            formatear_mili_decimal(MiliUnidades(stock_mili)),
            if activo != 0 { "1" } else { "0" }.to_string(),
        ])
        .map_err(|e| CsvError::Formato(e.to_string()))?;
    }

    finalizar_csv(wtr)
}

/// Exporta el puente contable v1 de ventas en UTF-8 con BOM, delimitador `;` y filtro opcional de fechas.
pub async fn exportar_ventas_csv(
    db: &Database,
    desde: Option<&str>,
    hasta: Option<&str>,
) -> Result<String, CsvError> {
    let desde_ts = match desde.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(parsear_fecha_yyyy_mm_dd_inicio_ts(s)?),
        None => None,
    };
    let hasta_ts = match hasta.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(parsear_fecha_yyyy_mm_dd_fin_ts(s)?),
        None => None,
    };

    let rows_data = db
        .reader()
        .query(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    v.creado_ts,
                    v.id,
                    COALESCE(c.nombre, 'Consumidor Final'),
                    COALESCE(c.documento, ''),
                    v.total_centavos,
                    COALESCE((
                        SELECT GROUP_CONCAT(vp.medio, ',')
                        FROM venta_pagos vp
                        WHERE vp.venta_id = v.id
                    ), ''),
                    v.requiere_factura_fiscal,
                    COALESCE(v.nro_comprobante_fiscal, '')
                 FROM ventas v
                 LEFT JOIN clientes c ON c.id = v.cliente_id
                 WHERE (?1 IS NULL OR v.creado_ts >= ?1)
                   AND (?2 IS NULL OR v.creado_ts <= ?2)
                 ORDER BY v.creado_ts ASC, v.id ASC",
            )?;
            let mapped = stmt.query_map(params![desde_ts, hasta_ts], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, String>(7)?,
                ))
            })?;
            let mut out = Vec::new();
            for row in mapped {
                out.push(row?);
            }
            Ok(out)
        })
        .await?;

    let mut wtr = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    wtr.write_record([
        "fecha",
        "venta_id",
        "cliente",
        "documento",
        "total",
        "medios_pago",
        "requiere_factura_fiscal",
        "nro_comprobante_fiscal",
    ])
    .map_err(|e| CsvError::Formato(e.to_string()))?;

    for (ts, venta_id, cliente, documento, total, medios_pago, req_fiscal, nro_fiscal) in rows_data
    {
        wtr.write_record([
            formatear_ts_yyyy_mm_dd(ts),
            venta_id.to_string(),
            sanitizar_celda_csv(&cliente),
            sanitizar_celda_csv(&documento),
            formatear_centavos_decimal(Centavos(total)),
            sanitizar_celda_csv(&medios_pago),
            if req_fiscal != 0 { "1" } else { "0" }.to_string(),
            sanitizar_celda_csv(&nro_fiscal),
        ])
        .map_err(|e| CsvError::Formato(e.to_string()))?;
    }

    finalizar_csv(wtr)
}

/// Exporta el puente contable v1 de compras en UTF-8 con BOM, delimitador `;` y filtro opcional de fechas.
pub async fn exportar_compras_csv(
    db: &Database,
    desde: Option<&str>,
    hasta: Option<&str>,
) -> Result<String, CsvError> {
    let desde_ts = match desde.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(parsear_fecha_yyyy_mm_dd_inicio_ts(s)?),
        None => None,
    };
    let hasta_ts = match hasta.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(parsear_fecha_yyyy_mm_dd_fin_ts(s)?),
        None => None,
    };

    let rows_data = db
        .reader()
        .query(move |conn| {
            let mut stmt = conn.prepare(
                "SELECT
                    fc.creado_ts,
                    fc.id,
                    fc.estado,
                    pr.razon_social,
                    COALESCE(pr.cuit, ''),
                    fc.tipo_comp,
                    fc.nro_comp,
                    fc.percepciones_centavos,
                    fc.total_centavos
                 FROM facturas_compra fc
                 JOIN proveedores pr ON pr.id = fc.proveedor_id
                 WHERE (?1 IS NULL OR fc.creado_ts >= ?1)
                   AND (?2 IS NULL OR fc.creado_ts <= ?2)
                 ORDER BY fc.creado_ts ASC, fc.id ASC",
            )?;
            let mapped = stmt.query_map(params![desde_ts, hasta_ts], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                ))
            })?;
            let mut out = Vec::new();
            for row in mapped {
                out.push(row?);
            }
            Ok(out)
        })
        .await?;

    let mut wtr = csv::WriterBuilder::new()
        .delimiter(b';')
        .from_writer(Vec::new());
    wtr.write_record([
        "fecha",
        "factura_id",
        "estado",
        "proveedor",
        "cuit",
        "tipo_comp",
        "nro_comp",
        "percepciones",
        "total",
    ])
    .map_err(|e| CsvError::Formato(e.to_string()))?;

    for (ts, factura_id, estado, proveedor, cuit, tipo_comp, nro_comp, percepciones, total) in
        rows_data
    {
        wtr.write_record([
            formatear_ts_yyyy_mm_dd(ts),
            factura_id.to_string(),
            estado,
            sanitizar_celda_csv(&proveedor),
            sanitizar_celda_csv(&cuit),
            tipo_comp,
            sanitizar_celda_csv(&nro_comp),
            formatear_centavos_decimal(Centavos(percepciones)),
            formatear_centavos_decimal(Centavos(total)),
        ])
        .map_err(|e| CsvError::Formato(e.to_string()))?;
    }

    finalizar_csv(wtr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::rbac::Role;
    use crate::auth::session::create_user;
    use crate::db::catalogo_repo::buscar_productos;
    use tempfile::TempDir;

    #[tokio::test]
    async fn importar_csv_todo_o_nada_preserva_stock_y_sincroniza_fts5() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("csv.db"), 5000).unwrap();
        let admin_id = create_user(&db, "admin_csv", "Pass#1234", None, Role::Admin)
            .await
            .unwrap();

        let csv_alta = "\u{FEFF}codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
PVC-110;SKU;Caño PVC 110mm;Plomería;Tigre;UN;0;1500.00;30.00;2540.50;12;1\n";
        let res = importar_catalogo_csv(&db, admin_id, csv_alta.as_bytes())
            .await
            .unwrap();
        assert_eq!(res.creados, 1);
        assert_eq!(res.actualizados, 0);

        let hits = buscar_productos(&db, "PVC", true, 10).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].stock_mili, 12_000);
        assert_eq!(hits[0].precio_venta_centavos, 254_050);

        // Actualización sin pisar stock
        let csv_upd = "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
PVC-110;SKU;Caño PVC 110mm;Plomería;Tigre;UN;0;1600.00;30.00;2800.00;99;1\n";
        let res2 = importar_catalogo_csv(&db, admin_id, csv_upd.as_bytes())
            .await
            .unwrap();
        assert_eq!(res2.actualizados, 1);

        let hits2 = buscar_productos(&db, "PVC", true, 10).await.unwrap();
        assert_eq!(hits2[0].precio_venta_centavos, 280_000);
        assert_eq!(hits2[0].stock_mili, 12_000);

        // Lote con error en fila 2 revierte todo
        let csv_bad = "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
PVC-110;SKU;Caño PVC 110mm;Plomería;Tigre;UN;0;1600.00;30.00;3000.00;99;1\n\
BAD-1;SKU;Malo;Plomería;;UN;0;100;20;-10;5;1\n";
        let err = importar_catalogo_csv(&db, admin_id, csv_bad.as_bytes())
            .await
            .unwrap_err();
        assert!(matches!(err, CsvError::Validacion(ref e) if e[0].fila == 2));

        let hits3 = buscar_productos(&db, "PVC", true, 10).await.unwrap();
        assert_eq!(hits3[0].precio_venta_centavos, 280_000);
    }

    #[tokio::test]
    async fn exportar_catalogo_con_bom_y_sanitizacion() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("csv_exp.db"), 5000).unwrap();
        let admin_id = create_user(&db, "admin_exp", "Pass#1234", None, Role::Admin)
            .await
            .unwrap();

        let csv_in = "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
FORM-1;SKU;\"=SUMA(1;2) Caño\";Plomería;;UN;0;100.00;20.00;150.00;1;1\n";
        importar_catalogo_csv(&db, admin_id, csv_in.as_bytes())
            .await
            .unwrap();

        let out = exportar_catalogo_csv(&db).await.unwrap();
        assert!(out.starts_with(UTF8_BOM));
        assert!(out.contains("'=SUMA(1;2) Caño"));
    }

    #[tokio::test]
    async fn importar_csv_revierte_todo_ante_conflicto_de_tipo_categoria_en_fila_2() {
        use crate::db::catalogo_repo::crear_categoria;
        use crate::domain::catalogo::{NuevaCategoriaInput, TipoCategoria};

        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("csv_rollback.db"), 5000).unwrap();
        let admin_id = create_user(&db, "admin_rb", "Pass#1234", None, Role::Admin)
            .await
            .unwrap();

        crear_categoria(
            &db,
            NuevaCategoriaInput {
                nombre: "Electricidad".to_string(),
                tipo: TipoCategoria::Rubro,
            },
        )
        .await
        .unwrap();

        // Fila 1 es válida (crea producto PROD-1 y rubro nuevo "Pinturería").
        // Fila 2 usa "Electricidad" (ya existente como RUBRO) en la columna marca.
        let csv_conflicto = "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
PROD-1;SKU;Rodillo 22cm;Pinturería;;UN;0;1000.00;20.00;1500.00;5;1\n\
PROD-2;SKU;Cable 2.5mm;;Electricidad;UN;0;2000.00;20.00;3000.00;3;1\n";

        let err = importar_catalogo_csv(&db, admin_id, csv_conflicto.as_bytes())
            .await
            .unwrap_err();
        assert!(
            matches!(err, CsvError::Validacion(ref e) if e[0].fila == 2),
            "se esperaba CsvError::Validacion en fila 2, got: {err:?}"
        );

        let (productos_count, pintureria_count): (i64, i64) = db
            .reader()
            .query(|conn| {
                let p: i64 =
                    conn.query_row("SELECT COUNT(*) FROM productos", [], |r| r.get(0))?;
                let c: i64 = conn.query_row(
                    "SELECT COUNT(*) FROM categorias WHERE nombre = 'Pinturería'",
                    [],
                    |r| r.get(0),
                )?;
                Ok((p, c))
            })
            .await
            .unwrap();
        assert_eq!(productos_count, 0, "la fila 1 debe haberse revertido");
        assert_eq!(
            pintureria_count, 0,
            "el rubro creado en la fila 1 debe haberse revertido"
        );
    }
}
