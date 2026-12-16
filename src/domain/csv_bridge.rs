use std::collections::{HashMap, HashSet};
use std::io::Cursor;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::catalogo::{normalizar_y_validar_codigo, TipoCodigo};
use crate::domain::money::{
    parsear_decimal_a_centavos, parsear_decimal_a_mili, parsear_porcentaje_a_bp,
};

pub const UTF8_BOM: &str = "\u{FEFF}";

pub const CABECERA_CATALOGO_CSV: [&str; 12] = [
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
    "stock_inicial",
    "activo",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvFilaError {
    pub fila: usize,
    pub campo: String,
    pub mensaje: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilaCatalogoCsv {
    pub fila: usize,
    pub codigo: String,
    pub tipo_codigo: TipoCodigo,
    pub nombre: String,
    pub rubro: Option<String>,
    pub marca: Option<String>,
    pub unidad_medida: String,
    pub permite_fraccion: bool,
    pub costo_neto_centavos: i64,
    pub ganancia_objetivo_bp: i64,
    pub precio_venta_centavos: i64,
    pub stock_inicial_mili: i64,
    pub activo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvImportResumen {
    pub creados: usize,
    pub actualizados: usize,
    pub total_procesados: usize,
}

#[derive(Debug, Error)]
pub enum CsvError {
    #[error("errores de validación en CSV")]
    Validacion(Vec<CsvFilaError>),
    #[error("fecha inválida: {0}")]
    FechaInvalida(String),
    #[error("conflicto de categoría: {0}")]
    CategoriaConflicto(String),
    #[error("formato CSV inválido: {0}")]
    Formato(String),
    #[error("error de persistencia: {0}")]
    Db(#[from] DbError),
}

impl From<rusqlite::Error> for CsvError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Db(DbError::Sqlite(err))
    }
}

/// Neutraliza fórmulas potencialmente peligrosas al abrir CSV en planillas (`=`, `+`, `-`, `@`, `\t`, `\r`).
pub fn sanitizar_celda_csv(valor: &str) -> String {
    if valor.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{valor}")
    } else {
        valor.to_string()
    }
}

/// Detecta delimitador `;` vs `,` inspeccionando la primera línea no vacía.
pub fn detectar_delimitador_csv(contenido_sin_bom: &str) -> u8 {
    let first_line = contenido_sin_bom
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    let semicolons = first_line.bytes().filter(|&b| b == b';').count();
    let commas = first_line.bytes().filter(|&b| b == b',').count();
    if semicolons >= commas && semicolons > 0 {
        b';'
    } else {
        b','
    }
}

fn parsear_bool_csv(raw: &str) -> Result<bool, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "si" | "sí" | "s" | "yes" | "y" => Ok(true),
        "0" | "false" | "no" | "n" => Ok(false),
        other => Err(format!("booleano inválido: '{other}'")),
    }
}

/// Parsea y valida un archivo CSV de catálogo completo.
/// Devuelve todas las filas normalizadas o el listado completo de errores por fila (1-based de datos).
pub fn parsear_catalogo_csv(bytes: &[u8]) -> Result<Vec<FilaCatalogoCsv>, Vec<CsvFilaError>> {
    let raw_str = match std::str::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => {
            return Err(vec![CsvFilaError {
                fila: 0,
                campo: "archivo".to_string(),
                mensaje: "el archivo debe estar codificado en UTF-8 válido".to_string(),
            }])
        }
    };

    let sin_bom = raw_str.strip_prefix(UTF8_BOM).unwrap_or(raw_str);
    if sin_bom.trim().is_empty() {
        return Err(vec![CsvFilaError {
            fila: 0,
            campo: "archivo".to_string(),
            mensaje: "el archivo CSV está vacío".to_string(),
        }]);
    }

    let delim = detectar_delimitador_csv(sin_bom);
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delim)
        .trim(csv::Trim::All)
        .flexible(false)
        .from_reader(Cursor::new(sin_bom.as_bytes()));

    let headers = match reader.headers() {
        Ok(h) => h.clone(),
        Err(e) => {
            return Err(vec![CsvFilaError {
                fila: 0,
                campo: "cabecera".to_string(),
                mensaje: format!("error leyendo cabecera CSV: {e}"),
            }])
        }
    };

    let mut header_idx: HashMap<String, usize> = HashMap::new();
    for (idx, name) in headers.iter().enumerate() {
        let key = name.trim().to_ascii_lowercase();
        if !key.is_empty() {
            header_idx.insert(key, idx);
        }
    }

    let missing: Vec<&str> = CABECERA_CATALOGO_CSV
        .iter()
        .copied()
        .filter(|col| !header_idx.contains_key(*col))
        .collect();
    if !missing.is_empty() {
        return Err(vec![CsvFilaError {
            fila: 0,
            campo: "cabecera".to_string(),
            mensaje: format!("faltan columnas requeridas: {}", missing.join(", ")),
        }]);
    }

    let mut filas = Vec::new();
    let mut errores = Vec::new();
    let mut codigos_vistos: HashSet<String> = HashSet::new();

    for (idx, record_res) in reader.records().enumerate() {
        let fila_num = idx + 1;
        let record = match record_res {
            Ok(r) => r,
            Err(e) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "fila".to_string(),
                    mensaje: format!("error de formato CSV: {e}"),
                });
                continue;
            }
        };

        let get_col = |name: &str| -> &str {
            header_idx
                .get(name)
                .and_then(|&i| record.get(i))
                .map(str::trim)
                .unwrap_or("")
        };

        let tipo_raw = get_col("tipo_codigo");
        let tipo_codigo = match TipoCodigo::parse(tipo_raw) {
            Ok(t) => Some(t),
            Err(e) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "tipo_codigo".to_string(),
                    mensaje: e.to_string(),
                });
                None
            }
        };

        let codigo_raw = get_col("codigo");
        let codigo_norm = match tipo_codigo {
            Some(t) => match normalizar_y_validar_codigo(codigo_raw, t) {
                Ok(c) => {
                    if !codigos_vistos.insert(c.clone()) {
                        errores.push(CsvFilaError {
                            fila: fila_num,
                            campo: "codigo".to_string(),
                            mensaje: format!("código duplicado en el mismo archivo: '{c}'"),
                        });
                        None
                    } else {
                        Some(c)
                    }
                }
                Err(e) => {
                    errores.push(CsvFilaError {
                        fila: fila_num,
                        campo: "codigo".to_string(),
                        mensaje: e.to_string(),
                    });
                    None
                }
            },
            None => None,
        };

        let nombre = get_col("nombre").to_string();
        if nombre.is_empty() {
            errores.push(CsvFilaError {
                fila: fila_num,
                campo: "nombre".to_string(),
                mensaje: "el nombre no puede estar vacío".to_string(),
            });
        }

        let rubro_raw = get_col("rubro");
        let rubro = if rubro_raw.is_empty() {
            None
        } else {
            Some(rubro_raw.to_string())
        };

        let marca_raw = get_col("marca");
        let marca = if marca_raw.is_empty() {
            None
        } else {
            Some(marca_raw.to_string())
        };

        let unidad_raw = get_col("unidad_medida");
        let unidad_medida = if unidad_raw.is_empty() {
            "UN".to_string()
        } else {
            unidad_raw.to_ascii_uppercase()
        };

        let permite_fraccion = match parsear_bool_csv(get_col("permite_fraccion")) {
            Ok(b) => Some(b),
            Err(m) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "permite_fraccion".to_string(),
                    mensaje: m,
                });
                None
            }
        };

        let costo_neto = match parsear_decimal_a_centavos(get_col("costo_neto")) {
            Ok(c) if c.0 >= 0 => Some(c.0),
            Ok(_) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "costo_neto".to_string(),
                    mensaje: "el costo neto no puede ser negativo".to_string(),
                });
                None
            }
            Err(e) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "costo_neto".to_string(),
                    mensaje: e.to_string(),
                });
                None
            }
        };

        let ganancia_bp = match parsear_porcentaje_a_bp(get_col("ganancia_objetivo_pct")) {
            Ok(bp) if bp.0 >= 0 => Some(bp.0),
            Ok(_) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "ganancia_objetivo_pct".to_string(),
                    mensaje: "la ganancia objetivo no puede ser negativa".to_string(),
                });
                None
            }
            Err(e) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "ganancia_objetivo_pct".to_string(),
                    mensaje: e.to_string(),
                });
                None
            }
        };

        let precio_venta = match parsear_decimal_a_centavos(get_col("precio_venta")) {
            Ok(c) if c.0 >= 0 => Some(c.0),
            Ok(_) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "precio_venta".to_string(),
                    mensaje: "el precio de venta no puede ser negativo".to_string(),
                });
                None
            }
            Err(e) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "precio_venta".to_string(),
                    mensaje: e.to_string(),
                });
                None
            }
        };

        let stock_inicial = match parsear_decimal_a_mili(get_col("stock_inicial")) {
            Ok(m) if m.0 >= 0 => Some(m.0),
            Ok(_) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "stock_inicial".to_string(),
                    mensaje: "el stock inicial no puede ser negativo".to_string(),
                });
                None
            }
            Err(e) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "stock_inicial".to_string(),
                    mensaje: e.to_string(),
                });
                None
            }
        };

        let activo = match parsear_bool_csv(get_col("activo")) {
            Ok(b) => Some(b),
            Err(m) => {
                errores.push(CsvFilaError {
                    fila: fila_num,
                    campo: "activo".to_string(),
                    mensaje: m,
                });
                None
            }
        };

        if let (
            Some(codigo),
            Some(tipo_codigo),
            false,
            Some(permite_fraccion),
            Some(costo_neto_centavos),
            Some(ganancia_objetivo_bp),
            Some(precio_venta_centavos),
            Some(stock_inicial_mili),
            Some(activo),
        ) = (
            codigo_norm,
            tipo_codigo,
            nombre.is_empty(),
            permite_fraccion,
            costo_neto,
            ganancia_bp,
            precio_venta,
            stock_inicial,
            activo,
        ) {
            filas.push(FilaCatalogoCsv {
                fila: fila_num,
                codigo,
                tipo_codigo,
                nombre,
                rubro,
                marca,
                unidad_medida,
                permite_fraccion,
                costo_neto_centavos,
                ganancia_objetivo_bp,
                precio_venta_centavos,
                stock_inicial_mili,
                activo,
            });
        }
    }

    if !errores.is_empty() {
        return Err(errores);
    }
    if filas.is_empty() {
        return Err(vec![CsvFilaError {
            fila: 0,
            campo: "archivo".to_string(),
            mensaje: "el CSV no contiene filas de datos".to_string(),
        }]);
    }

    Ok(filas)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y + if m <= 2 { 1 } else { 0 }, m as u32, d as u32)
}

fn parsear_fecha_componentes(raw: &str) -> Result<(i64, i64, i64), CsvError> {
    let s = raw.trim();
    let parts: Vec<&str> = s.split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return Err(CsvError::FechaInvalida(format!(
            "se esperaba formato YYYY-MM-DD, recibido '{s}'"
        )));
    }
    let y: i64 = parts[0]
        .parse()
        .map_err(|_| CsvError::FechaInvalida(s.to_string()))?;
    let m: i64 = parts[1]
        .parse()
        .map_err(|_| CsvError::FechaInvalida(s.to_string()))?;
    let d: i64 = parts[2]
        .parse()
        .map_err(|_| CsvError::FechaInvalida(s.to_string()))?;

    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return Err(CsvError::FechaInvalida(s.to_string()));
    }
    let days = days_from_civil(y, m, d);
    let (ry, rm, rd) = civil_from_days(days);
    if ry != y || rm as i64 != m || rd as i64 != d {
        return Err(CsvError::FechaInvalida(s.to_string()));
    }
    Ok((y, m, d))
}

pub fn parsear_fecha_yyyy_mm_dd_inicio_ts(raw: &str) -> Result<i64, CsvError> {
    let (y, m, d) = parsear_fecha_componentes(raw)?;
    Ok(days_from_civil(y, m, d) * 86_400)
}

pub fn parsear_fecha_yyyy_mm_dd_fin_ts(raw: &str) -> Result<i64, CsvError> {
    let (y, m, d) = parsear_fecha_componentes(raw)?;
    Ok(days_from_civil(y, m, d) * 86_400 + 86_399)
}

pub fn formatear_ts_yyyy_mm_dd(ts: i64) -> String {
    let days = ts.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitiza_formulas_csv() {
        assert_eq!(sanitizar_celda_csv("=SUMA(1;2) Caño"), "'=SUMA(1;2) Caño");
        assert_eq!(sanitizar_celda_csv("+123"), "'+123");
        assert_eq!(sanitizar_celda_csv("-A1"), "'-A1");
        assert_eq!(sanitizar_celda_csv("@cmd"), "'@cmd");
        assert_eq!(sanitizar_celda_csv("\t1"), "'\t1");
        assert_eq!(sanitizar_celda_csv("Caño PVC"), "Caño PVC");
    }

    #[test]
    fn detecta_delimitador_y_remueve_bom() {
        let csv_semi = "\u{FEFF}codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\nPVC-110;SKU;Caño PVC 110mm;Plomería;Tigre;UN;0;1500.00;30.00;2540.50;12;1\n";
        let filas = parsear_catalogo_csv(csv_semi.as_bytes()).unwrap();
        assert_eq!(filas.len(), 1);
        assert_eq!(filas[0].codigo, "PVC-110");
        assert_eq!(filas[0].precio_venta_centavos, 254_050);
        assert_eq!(filas[0].stock_inicial_mili, 12_000);

        let csv_comma = "codigo,tipo_codigo,nombre,rubro,marca,unidad_medida,permite_fraccion,costo_neto,ganancia_objetivo_pct,precio_venta,stock_inicial,activo\nCAB-25,SKU,Cable 2.5mm,Electricidad,,M,1,1000.00,20,1500.00,8.5,1\n";
        let filas2 = parsear_catalogo_csv(csv_comma.as_bytes()).unwrap();
        assert_eq!(filas2[0].stock_inicial_mili, 8_500);
        assert!(filas2[0].permite_fraccion);
    }

    #[test]
    fn reporta_fila_exacta_en_precio_negativo_y_duplicados() {
        let csv_bad = "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
TOR-1;SKU;Tornillo T1;Ferretería;;UN;0;100;20;500;5;1\n\
TOR-2;SKU;Tornillo T2;Ferretería;;UN;0;100;20;-10;5;1\n";
        let errs = parsear_catalogo_csv(csv_bad.as_bytes()).unwrap_err();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].fila, 2);
        assert_eq!(errs[0].campo, "precio_venta");

        let csv_dup = "codigo;tipo_codigo;nombre;rubro;marca;unidad_medida;permite_fraccion;costo_neto;ganancia_objetivo_pct;precio_venta;stock_inicial;activo\n\
TOR-1;SKU;Tornillo T1;Ferretería;;UN;0;100;20;500;5;1\n\
tor-1;SKU;Tornillo Dup;Ferretería;;UN;0;100;20;600;5;1\n";
        let errs_dup = parsear_catalogo_csv(csv_dup.as_bytes()).unwrap_err();
        assert_eq!(errs_dup[0].fila, 2);
        assert_eq!(errs_dup[0].campo, "codigo");
    }

    #[test]
    fn conversion_fechas_utc() {
        let ini = parsear_fecha_yyyy_mm_dd_inicio_ts("2026-03-15").unwrap();
        let fin = parsear_fecha_yyyy_mm_dd_fin_ts("2026-03-15").unwrap();
        assert_eq!(fin - ini, 86_399);
        assert_eq!(formatear_ts_yyyy_mm_dd(ini), "2026-03-15");
        assert!(parsear_fecha_yyyy_mm_dd_inicio_ts("2026-02-30").is_err());
    }
}
