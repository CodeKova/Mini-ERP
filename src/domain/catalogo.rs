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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cantidad_mili_sugerida: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ModoBalanza {
    Gramos,
    Importe,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanzaEan13 {
    pub prefijo: String,
    pub plu: String,
    pub valor: i64,
    pub modo: ModoBalanza,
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

/// Valida el dígito verificador estándar EAN-13 (módulo 10: impares ×1, pares ×3 desde la izquierda).
pub fn validar_digito_verificador_ean13(codigo: &str) -> bool {
    let bytes = codigo.as_bytes();
    if bytes.len() != 13 || !bytes.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let suma: u32 = bytes[..12]
        .iter()
        .enumerate()
        .map(|(idx, &b)| {
            let digito = u32::from(b - b'0');
            if idx % 2 == 0 { digito } else { digito * 3 }
        })
        .sum();
    let verificador_esperado = ((10 - (suma % 10)) % 10) as u8;
    (bytes[12] - b'0') == verificador_esperado
}

/// Parsea un código EAN-13 de balanza (`20PPPPGGGGGGV` o `21PPPPIIIIIIV`).
///
/// Retorna `Ok(None)` si el código no tiene 13 dígitos numéricos o no comienza con `'2'`.
/// Retorna `Err(CatalogoError::CodigoInvalido)` si comienza con `'2'` y tiene 13 dígitos pero falla
/// el dígito verificador o el valor de peso/importe es cero.
pub fn parsear_ean13_balanza(
    codigo: &str,
    modo_default: ModoBalanza,
) -> Result<Option<BalanzaEan13>, CatalogoError> {
    let trimmed = codigo.trim();
    if trimmed.len() != 13 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    if !trimmed.starts_with('2') {
        return Ok(None);
    }
    if !validar_digito_verificador_ean13(trimmed) {
        return Err(CatalogoError::CodigoInvalido(
            "dígito verificador EAN-13 de balanza inválido".to_string(),
        ));
    }

    let prefijo = &trimmed[0..2];
    let plu = &trimmed[2..6];
    let valor: i64 = trimmed[6..12].parse().map_err(|_| {
        CatalogoError::CodigoInvalido("valor de balanza EAN-13 inválido".to_string())
    })?;
    if valor <= 0 {
        return Err(CatalogoError::CodigoInvalido(
            "el peso o importe del código de balanza debe ser mayor a cero".to_string(),
        ));
    }

    let modo = match prefijo {
        "21" => ModoBalanza::Importe,
        _ => modo_default,
    };

    Ok(Some(BalanzaEan13 {
        prefijo: prefijo.to_string(),
        plu: plu.to_string(),
        valor,
        modo,
    }))
}

/// Calcula la cantidad en `Mili-unidad` (`i64`) a partir de un `BalanzaEan13` y el precio de venta.
/// Preserva `INV-MONEY-01` e `INV-MONEY-02` usando enteros / `rust_decimal` con `MidpointAwayFromZero`.
pub fn calcular_cantidad_mili_balanza(
    parsed: &BalanzaEan13,
    precio_venta_centavos: i64,
) -> Result<i64, CatalogoError> {
    if parsed.valor <= 0 {
        return Err(CatalogoError::CodigoInvalido(
            "el valor del código de balanza debe ser positivo".to_string(),
        ));
    }
    match parsed.modo {
        ModoBalanza::Gramos => Ok(parsed.valor),
        ModoBalanza::Importe => {
            if precio_venta_centavos <= 0 {
                return Err(CatalogoError::ProductoInvalido(
                    "el producto debe tener precio de venta mayor a cero para calcular peso por importe"
                        .to_string(),
                ));
            }
            let numerador = Decimal::from(parsed.valor)
                .checked_mul(Decimal::from(1000_i64))
                .ok_or_else(|| {
                    CatalogoError::ProductoInvalido("importe de balanza fuera de rango".to_string())
                })?;
            let cantidad = (numerador / Decimal::from(precio_venta_centavos))
                .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
                .to_i64()
                .ok_or_else(|| {
                    CatalogoError::ProductoInvalido(
                        "cantidad calculada de balanza fuera de rango".to_string(),
                    )
                })?;
            if cantidad <= 0 {
                return Err(CatalogoError::ProductoInvalido(
                    "la cantidad calculada desde el importe resulta en 0 Mili-unidad".to_string(),
                ));
            }
            Ok(cantidad)
        }
    }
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

    #[test]
    fn ean13_balanza_valida_digito_y_calcula_mili_unidades() {
        assert!(validar_digito_verificador_ean13("2000420003504"));
        assert!(validar_digito_verificador_ean13("2101050020005"));
        assert!(!validar_digito_verificador_ean13("2000420003509"));
        assert!(!validar_digito_verificador_ean13("12345"));

        // Código no de balanza o longitud distinta -> Ok(None)
        assert_eq!(
            parsear_ean13_balanza("7791234567890", ModoBalanza::Gramos).unwrap(),
            None
        );
        assert_eq!(
            parsear_ean13_balanza("0042", ModoBalanza::Gramos).unwrap(),
            None
        );

        // Prefijo 20 -> gramos (1 g = 1 Mili-unidad)
        let gramos = parsear_ean13_balanza("2000420003504", ModoBalanza::Gramos)
            .unwrap()
            .unwrap();
        assert_eq!(gramos.prefijo, "20");
        assert_eq!(gramos.plu, "0042");
        assert_eq!(gramos.valor, 350);
        assert_eq!(gramos.modo, ModoBalanza::Gramos);
        assert_eq!(calcular_cantidad_mili_balanza(&gramos, 400_000).unwrap(), 350);

        // Prefijo 21 -> importe con redondeo MidpointAwayFromZero
        let importe = parsear_ean13_balanza("2101050020005", ModoBalanza::Gramos)
            .unwrap()
            .unwrap();
        assert_eq!(importe.prefijo, "21");
        assert_eq!(importe.plu, "0105");
        assert_eq!(importe.valor, 2000);
        assert_eq!(importe.modo, ModoBalanza::Importe);
        assert_eq!(calcular_cantidad_mili_balanza(&importe, 80_000).unwrap(), 25);

        // MidpointAwayFromZero: (1000 * 1000) / 2000000? Mejor: valor=1, precio=2 -> (1*1000)/2 = 500;
        // valor=3, precio=2000 -> 3000/2000 = 1.5 -> 2
        let half_up = BalanzaEan13 {
            prefijo: "21".to_string(),
            plu: "0001".to_string(),
            valor: 3,
            modo: ModoBalanza::Importe,
        };
        assert_eq!(calcular_cantidad_mili_balanza(&half_up, 2_000).unwrap(), 2);

        // Checksum inválido y valor 0 -> Err
        assert!(matches!(
            parsear_ean13_balanza("2000420003509", ModoBalanza::Gramos),
            Err(CatalogoError::CodigoInvalido(_))
        ));
        assert!(matches!(
            parsear_ean13_balanza("2000420000008", ModoBalanza::Gramos),
            Err(CatalogoError::CodigoInvalido(_))
        ));
        assert!(matches!(
            calcular_cantidad_mili_balanza(&importe, 0),
            Err(CatalogoError::ProductoInvalido(_))
        ));
    }
}
