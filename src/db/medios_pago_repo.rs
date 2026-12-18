use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::db::{Database, DbError};
use crate::domain::medios_pago::{
    normalizar_codigo, validar_campos_medio_pago, ActualizarMedioPagoInput, CrearMedioPagoInput,
    MedioPagoConfig, MedioPagoError, TipoBaseMedioPago,
};

fn map_medio_pago_row(r: &Row<'_>) -> rusqlite::Result<MedioPagoConfig> {
    let tipo_str: String = r.get(3)?;
    let tipo_base = TipoBaseMedioPago::parse(&tipo_str).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(MedioPagoConfig {
        id: r.get(0)?,
        codigo: r.get(1)?,
        nombre: r.get(2)?,
        tipo_base,
        recargo_bp: r.get(4)?,
        costo_fijo_centavos: r.get(5)?,
        cuotas: r.get(6)?,
        requiere_cuenta_transferencia: r.get::<_, i64>(7)? != 0,
        requiere_cliente: r.get::<_, i64>(8)? != 0,
        activo: r.get::<_, i64>(9)? != 0,
        orden: r.get(10)?,
    })
}

const SELECT_MEDIOS_COLS: &str = "id, codigo, nombre, tipo_base, recargo_bp, costo_fijo_centavos, cuotas,
    requiere_cuenta_transferencia, requiere_cliente, activo, orden";

pub fn obtener_medio_por_id(
    conn: &Connection,
    id: i64,
) -> Result<Option<MedioPagoConfig>, MedioPagoError> {
    let sql = format!("SELECT {SELECT_MEDIOS_COLS} FROM medios_pago WHERE id = ?1");
    conn.query_row(&sql, [id], map_medio_pago_row)
        .optional()
        .map_err(|e| MedioPagoError::Db(DbError::from(e)))
}

pub fn obtener_medio_por_codigo(
    conn: &Connection,
    codigo: &str,
) -> Result<Option<MedioPagoConfig>, MedioPagoError> {
    let codigo_norm = normalizar_codigo(codigo)?;
    let sql = format!("SELECT {SELECT_MEDIOS_COLS} FROM medios_pago WHERE codigo = ?1");
    conn.query_row(&sql, [codigo_norm], map_medio_pago_row)
        .optional()
        .map_err(|e| MedioPagoError::Db(DbError::from(e)))
}

pub fn listar_medios_pago_conn(
    conn: &Connection,
    solo_activos: bool,
) -> Result<Vec<MedioPagoConfig>, MedioPagoError> {
    let where_clause = if solo_activos { "WHERE activo = 1" } else { "" };
    let sql = format!(
        "SELECT {SELECT_MEDIOS_COLS} FROM medios_pago {where_clause} ORDER BY orden ASC, id ASC"
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| MedioPagoError::Db(DbError::from(e)))?;
    let rows = stmt
        .query_map([], map_medio_pago_row)
        .map_err(|e| MedioPagoError::Db(DbError::from(e)))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| MedioPagoError::Db(DbError::from(e)))?);
    }
    Ok(out)
}

pub async fn listar_medios_pago(
    db: &Database,
    solo_activos: bool,
) -> Result<Vec<MedioPagoConfig>, MedioPagoError> {
    db.reader()
        .query(move |conn| {
            listar_medios_pago_conn(conn, solo_activos)
                .map_err(|e| DbError::Migration(e.to_string()))
        })
        .await
        .map_err(MedioPagoError::from)
}

pub async fn obtener_medio_pago_por_codigo(
    db: &Database,
    codigo: String,
) -> Result<Option<MedioPagoConfig>, MedioPagoError> {
    let codigo_norm = normalizar_codigo(&codigo)?;
    let sql = format!("SELECT {SELECT_MEDIOS_COLS} FROM medios_pago WHERE codigo = ?1");
    db.reader()
        .query(move |conn| {
            conn.query_row(&sql, [codigo_norm], map_medio_pago_row)
                .optional()
                .map_err(DbError::from)
        })
        .await
        .map_err(MedioPagoError::from)
}

pub async fn crear_medio_pago(
    db: &Database,
    input: CrearMedioPagoInput,
) -> Result<MedioPagoConfig, MedioPagoError> {
    let codigo = normalizar_codigo(&input.codigo)?;
    let nombre = validar_campos_medio_pago(
        &input.nombre,
        input.recargo_bp,
        input.costo_fijo_centavos,
        input.cuotas,
    )?;

    db.writer()
        .execute(move |conn| {
            Ok((|| -> Result<MedioPagoConfig, MedioPagoError> {
                let exists: bool = conn
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM medios_pago WHERE codigo = ?1)",
                        [&codigo],
                        |r| r.get(0),
                    )
                    .map_err(|e| MedioPagoError::Db(DbError::from(e)))?;
                if exists {
                    return Err(MedioPagoError::CodigoDuplicado(codigo));
                }

                conn.execute(
                    "INSERT INTO medios_pago (
                        codigo, nombre, tipo_base, recargo_bp, costo_fijo_centavos, cuotas,
                        requiere_cuenta_transferencia, requiere_cliente, activo, orden
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        codigo,
                        nombre,
                        input.tipo_base.as_str(),
                        input.recargo_bp,
                        input.costo_fijo_centavos,
                        input.cuotas,
                        i64::from(input.requiere_cuenta_transferencia),
                        i64::from(input.requiere_cliente),
                        i64::from(input.activo),
                        input.orden,
                    ],
                )
                .map_err(|e| MedioPagoError::Db(DbError::from(e)))?;

                let id = conn.last_insert_rowid();
                obtener_medio_por_id(conn, id)?
                    .ok_or_else(|| MedioPagoError::NoEncontrado(id.to_string()))
            })())
        })
        .await
        .map_err(MedioPagoError::from)?
}

pub async fn actualizar_medio_pago(
    db: &Database,
    id: i64,
    input: ActualizarMedioPagoInput,
) -> Result<MedioPagoConfig, MedioPagoError> {
    let nombre = validar_campos_medio_pago(
        &input.nombre,
        input.recargo_bp,
        input.costo_fijo_centavos,
        input.cuotas,
    )?;

    db.writer()
        .execute(move |conn| {
            Ok((|| -> Result<MedioPagoConfig, MedioPagoError> {
                let actual = obtener_medio_por_id(conn, id)?
                    .ok_or_else(|| MedioPagoError::NoEncontrado(id.to_string()))?;

                if actual.tipo_base == TipoBaseMedioPago::Efectivo && actual.activo && !input.activo {
                    let otros_efectivos_activos: i64 = conn
                        .query_row(
                            "SELECT COUNT(*) FROM medios_pago WHERE tipo_base = 'EFECTIVO' AND activo = 1 AND id != ?1",
                            [id],
                            |r| r.get(0),
                        )
                        .map_err(|e| MedioPagoError::Db(DbError::from(e)))?;
                    if otros_efectivos_activos == 0 {
                        return Err(MedioPagoError::UltimoEfectivoActivo);
                    }
                }

                let orden = input.orden.unwrap_or(actual.orden);
                conn.execute(
                    "UPDATE medios_pago
                     SET nombre = ?1,
                         recargo_bp = ?2,
                         costo_fijo_centavos = ?3,
                         cuotas = ?4,
                         requiere_cuenta_transferencia = ?5,
                         requiere_cliente = ?6,
                         activo = ?7,
                         orden = ?8
                     WHERE id = ?9",
                    params![
                        nombre,
                        input.recargo_bp,
                        input.costo_fijo_centavos,
                        input.cuotas,
                        i64::from(input.requiere_cuenta_transferencia),
                        i64::from(input.requiere_cliente),
                        i64::from(input.activo),
                        orden,
                        id,
                    ],
                )
                .map_err(|e| MedioPagoError::Db(DbError::from(e)))?;

                obtener_medio_por_id(conn, id)?
                    .ok_or_else(|| MedioPagoError::NoEncontrado(id.to_string()))
            })())
        })
        .await
        .map_err(MedioPagoError::from)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[tokio::test]
    async fn crud_y_proteccion_ultimo_efectivo_activo() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("medios.db"), 5000).unwrap();

        let medios = listar_medios_pago(&db, true).await.unwrap();
        assert_eq!(medios.len(), 7);

        let efectivo = medios
            .iter()
            .find(|m| m.codigo == "EFECTIVO")
            .expect("EFECTIVO semilla");

        // Intentar desactivar el único EFECTIVO activo debe fallar
        let err = actualizar_medio_pago(
            &db,
            efectivo.id,
            ActualizarMedioPagoInput {
                nombre: efectivo.nombre.clone(),
                recargo_bp: 0,
                costo_fijo_centavos: 0,
                cuotas: None,
                requiere_cuenta_transferencia: false,
                requiere_cliente: false,
                activo: false,
                orden: Some(10),
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(err, MedioPagoError::UltimoEfectivoActivo));

        // Crear un nuevo medio con recargo negativo y costo fijo
        let creado = crear_medio_pago(
            &db,
            CrearMedioPagoInput {
                codigo: "EFECTIVO_DESC".to_string(),
                nombre: "Efectivo Descuento".to_string(),
                tipo_base: TipoBaseMedioPago::Efectivo,
                recargo_bp: -500,
                costo_fijo_centavos: 100,
                cuotas: None,
                requiere_cuenta_transferencia: false,
                requiere_cliente: false,
                activo: true,
                orden: 15,
            },
        )
        .await
        .unwrap();
        assert_eq!(creado.recargo_bp, -500);
        assert_eq!(creado.costo_fijo_centavos, 100);

        // Ahora sí permite desactivar uno de los dos EFECTIVO activos
        let desactivado = actualizar_medio_pago(
            &db,
            creado.id,
            ActualizarMedioPagoInput {
                nombre: creado.nombre.clone(),
                recargo_bp: -500,
                costo_fijo_centavos: 100,
                cuotas: None,
                requiere_cuenta_transferencia: false,
                requiere_cliente: false,
                activo: false,
                orden: Some(15),
            },
        )
        .await
        .unwrap();
        assert!(!desactivado.activo);
    }
}
