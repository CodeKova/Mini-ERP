use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use thiserror::Error;

use crate::db::DbError;

pub const MAX_CODIGO_LEN: usize = 64;
pub const DEFAULT_SEARCH_LIMIT: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TipoCodigo {
    Sku,
    Ean13,
    Otro,
}

impl TipoCodigo {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sku => "SKU",
            Self::Ean13 => "EAN13",
            Self::Otro => "OTRO",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CatalogoError> {
        match s.trim().to_ascii_uppercase().as_str() {
            "SKU" => Ok(Self::Sku),
            "EAN13" | "EAN-13" => Ok(Self::Ean13),
            "OTRO" => Ok(Self::Otro),
            other => Err(CatalogoError::CodigoInvalido(format!(
                "tipo de código inválido: '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductoBusquedaItem {
    pub id: i64,
    pub nombre: String,
    pub precio_venta_centavos: i64,
    pub stock_mili: i64,
    pub unidad_medida: String,
    pub permite_fraccion: bool,
    pub codigo_match: Option<String>,
    pub es_match_exacto: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodigoProductoDetalle {
    pub id: i64,
    pub producto_id: i64,
    pub codigo: String,
    pub tipo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductoConCodigos {
    pub id: i64,
    pub nombre: String,
    pub precio_venta_centavos: i64,
    pub stock_mili: i64,
    pub stock_minimo_mili: i64,
    pub unidad_medida: String,
    pub permite_fraccion: bool,
    pub rubro_id: Option<i64>,
    pub rubro_nombre: Option<String>,
    pub marca_id: Option<i64>,
    pub marca_nombre: Option<String>,
    pub activo: bool,
    pub codigos: Vec<CodigoProductoDetalle>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrearProductoRapidoInput {
    pub nombre: String,
    pub precio_venta_centavos: i64,
    pub permite_fraccion: bool,
    pub stock_mili: i64,
    pub stock_minimo_mili: i64,
    pub rubro_id: Option<i64>,
    pub marca_id: Option<i64>,
    pub activo: bool,
    pub codigo_inicial: Option<NuevoCodigoInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActualizarProductoCatalogoInput {
    pub nombre: String,
    pub precio_venta_centavos: i64,
    pub permite_fraccion: bool,
    pub stock_mili: i64,
    pub stock_minimo_mili: i64,
    pub rubro_id: Option<i64>,
    pub marca_id: Option<i64>,
    pub activo: bool,
    pub usuario_id: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditarCodigoInput {
    pub codigo: String,
    pub tipo: TipoCodigo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevoCodigoInput {
    pub codigo: String,
    pub tipo: TipoCodigo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum TipoCategoria {
    Rubro,
    Marca,
}

impl TipoCategoria {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rubro => "RUBRO",
            Self::Marca => "MARCA",
        }
    }

    pub fn parse(s: &str) -> Result<Self, CatalogoError> {
        match s.trim().to_ascii_uppercase().as_str() {
            "RUBRO" => Ok(Self::Rubro),
            "MARCA" => Ok(Self::Marca),
            other => Err(CatalogoError::CategoriaInvalida(format!(
                "tipo de categoría inválido: '{other}'"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoriaItem {
    pub id: i64,
    pub nombre: String,
    pub tipo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NuevaCategoriaInput {
    pub nombre: String,
    pub tipo: TipoCategoria,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsignarCategoriasInput {
    pub rubro_id: Option<i64>,
    pub marca_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductoCategorias {
    pub producto_id: i64,
    pub rubro_id: Option<i64>,
    pub rubro_nombre: Option<String>,
    pub marca_id: Option<i64>,
    pub marca_nombre: Option<String>,
}

#[derive(Debug, Error)]
pub enum CatalogoError {
    #[error("producto no encontrado o inactivo")]
    ProductoNoEncontrado,
    #[error("datos de producto inválidos: {0}")]
    ProductoInvalido(String),
    #[error("código no encontrado")]
    CodigoNoEncontrado,
    #[error("código inválido: {0}")]
    CodigoInvalido(String),
    #[error("el código '{codigo}' ya pertenece al producto #{producto_id} ({producto_nombre})")]
    CodigoDuplicado {
        codigo: String,
        producto_id: i64,
        producto_nombre: String,
    },
    #[error("el código no pertenece al producto indicado")]
    CodigoNoPertenece,
    #[error("categoría no encontrada")]
    CategoriaNoEncontrado,
    #[error("categoría duplicada: {0}")]
    CategoriaDuplicada(String),
    #[error("la categoría '{0}' está en uso y no puede eliminarse")]
    CategoriaEnUso(String),
    #[error("incompatibilidad de tipo de categoría: {0}")]
    CategoriaTipoIncompatible(String),
    #[error("categoría inválida: {0}")]
    CategoriaInvalida(String),
    #[error("error de persistencia: {0}")]
    Db(#[from] DbError),
}

impl From<rusqlite::Error> for CatalogoError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Db(DbError::Sqlite(err))
    }
}

/// Normaliza texto de búsqueda a minúsculas, sin tildes ni `ñ`, colapsando espacios.
pub fn normalizar_texto_busqueda(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_space = true;

    for ch in input.to_lowercase().chars() {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_whitespace() => {
                if !prev_space {
                    out.push(' ');
                    prev_space = true;
                }
                continue;
            }
            c => c,
        };
        out.push(mapped);
        prev_space = false;
    }

    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// Normaliza (`trim` + mayúsculas ASCII) y valida longitud/formato del código.
pub fn normalizar_y_validar_codigo(codigo: &str, tipo: TipoCodigo) -> Result<String, CatalogoError> {
    let norm = codigo.trim().to_ascii_uppercase();
    if norm.is_empty() {
        return Err(CatalogoError::CodigoInvalido(
            "el código no puede estar vacío".to_string(),
        ));
    }
    if norm.len() > MAX_CODIGO_LEN {
        return Err(CatalogoError::CodigoInvalido(format!(
            "el código supera el máximo de {MAX_CODIGO_LEN} caracteres"
        )));
    }
    if tipo == TipoCodigo::Ean13 && (norm.len() != 13 || !norm.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(CatalogoError::CodigoInvalido(
            "un código EAN13 debe tener exactamente 13 dígitos numéricos".to_string(),
        ));
    }
    Ok(norm)
}

fn normalizar_numero_humano(raw: &str) -> Result<Decimal, CatalogoError> {
    let cleaned = raw.trim().trim_start_matches('$').trim();
    if cleaned.is_empty() {
        return Err(CatalogoError::ProductoInvalido(
            "el valor numérico no puede estar vacío".to_string(),
        ));
    }

    let last_dot = cleaned.rfind('.');
    let last_comma = cleaned.rfind(',');
    let normalized = match (last_dot, last_comma) {
        (Some(d), Some(c)) if c > d => cleaned.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => cleaned.replace(',', ""),
        (None, Some(_)) => cleaned.replace(',', "."),
        _ => cleaned.to_string(),
    };

    Decimal::from_str(&normalized)
        .map_err(|_| CatalogoError::ProductoInvalido(format!("número inválido: '{raw}'")))
}

/// Parsea un precio humano en `$ ARS` (ej. `"1.500,50"` o `"1500.50"`) a centavos (`i64`) sin floats.
pub fn parsear_precio_ars(raw: &str) -> Result<i64, CatalogoError> {
    let dec = normalizar_numero_humano(raw)?;
    if dec.is_sign_negative() {
        return Err(CatalogoError::ProductoInvalido(
            "el precio no puede ser negativo".to_string(),
        ));
    }
    let scaled = dec
        .checked_mul(Decimal::from(100_i64))
        .ok_or_else(|| CatalogoError::ProductoInvalido("precio fuera de rango".to_string()))?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    scaled
        .to_i64()
        .ok_or_else(|| CatalogoError::ProductoInvalido("precio fuera de rango".to_string()))
}

/// Parsea la modalidad de venta humana (`"UN"` vs `"Por peso g"` / `"KG"` / `"g"`).
pub fn parsear_modalidad_catalogo(raw: &str) -> Result<bool, CatalogoError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "UN" | "UNIDAD" | "POR UNIDAD" | "POR UNIDAD (UN)" | "FALSE" | "0" => Ok(false),
        "KG" | "G" | "GR" | "GRAMOS" | "FRACCION" | "POR PESO" | "POR PESO G"
        | "POR PESO (G)" | "TRUE" | "1" => Ok(true),
        other => Err(CatalogoError::ProductoInvalido(format!(
            "modalidad inválida: '{other}'"
        ))),
    }
}

/// Parsea una cantidad de stock humano según modalidad (`UN` -> `* 1000`, `Por peso g` -> `1:1`) sin floats.
pub fn parsear_stock_humano(raw: &str, permite_fraccion: bool) -> Result<i64, CatalogoError> {
    let dec = normalizar_numero_humano(raw)?;
    if dec.is_sign_negative() {
        return Err(CatalogoError::ProductoInvalido(
            "el stock no puede ser negativo".to_string(),
        ));
    }
    let factor = if permite_fraccion { 1_i64 } else { 1000_i64 };
    let scaled = dec
        .checked_mul(Decimal::from(factor))
        .ok_or_else(|| CatalogoError::ProductoInvalido("stock fuera de rango".to_string()))?
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero);
    scaled
        .to_i64()
        .ok_or_else(|| CatalogoError::ProductoInvalido("stock fuera de rango".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizacion_quita_tildes_enie_y_espacios() {
        assert_eq!(
            normalizar_texto_busqueda("  Caño   Térmofusión  20mm  "),
            "cano termofusion 20mm"
        );
        assert_eq!(
            normalizar_texto_busqueda("Codo 1/2\" M8-20"),
            "codo 1/2\" m8-20"
        );
        assert_eq!(normalizar_texto_busqueda("ÁÉÍÓÚÜ Ñ"), "aeiouu n");
    }

    #[test]
    fn validacion_codigos_preserva_ceros_y_valida_ean13() {
        assert_eq!(
            normalizar_y_validar_codigo("  00abc-9  ", TipoCodigo::Otro).unwrap(),
            "00ABC-9"
        );
        assert_eq!(
            normalizar_y_validar_codigo("7791234567890", TipoCodigo::Ean13).unwrap(),
            "7791234567890"
        );
        assert!(matches!(
            normalizar_y_validar_codigo("   ", TipoCodigo::Sku),
            Err(CatalogoError::CodigoInvalido(_))
        ));
        assert!(matches!(
            normalizar_y_validar_codigo("12345", TipoCodigo::Ean13),
            Err(CatalogoError::CodigoInvalido(_))
        ));
        assert!(matches!(
            normalizar_y_validar_codigo(&"A".repeat(65), TipoCodigo::Otro),
            Err(CatalogoError::CodigoInvalido(_))
        ));
    }

    #[test]
    fn parseo_precio_modalidad_y_stock_humano_sin_floats() {
        assert_eq!(parsear_precio_ars("4000,00").unwrap(), 400_000);
        assert_eq!(parsear_precio_ars("$ 1.500,50").unwrap(), 150_050);
        assert_eq!(parsear_precio_ars("250.50").unwrap(), 25_050);
        assert!(matches!(
            parsear_precio_ars("-10,00"),
            Err(CatalogoError::ProductoInvalido(_))
        ));

        assert!(!parsear_modalidad_catalogo("UN").unwrap());
        assert!(parsear_modalidad_catalogo("Por peso g").unwrap());
        assert!(parsear_modalidad_catalogo("KG").unwrap());

        assert_eq!(parsear_stock_humano("25", false).unwrap(), 25_000);
        assert_eq!(parsear_stock_humano("1500", true).unwrap(), 1_500);
        assert!(matches!(
            parsear_stock_humano("-1", false),
            Err(CatalogoError::ProductoInvalido(_))
        ));
    }
}
