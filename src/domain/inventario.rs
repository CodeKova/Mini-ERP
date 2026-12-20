use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::db::DbError;
use crate::domain::catalogo::normalizar_texto_busqueda;

/// Estado operativo de stock calculado en enteros `i64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstadoStockFiltro {
    Todos,
    Negativo,
    Critico,
    Normal,
    Inactivo,
}

impl EstadoStockFiltro {
    pub fn from_query(raw: Option<&str>) -> Self {
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("negativo") => Self::Negativo,
            Some("critico") | Some("crítico") | Some("bajo") => Self::Critico,
            Some("normal") | Some("ok") => Self::Normal,
            Some("inactivo") => Self::Inactivo,
            _ => Self::Todos,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Todos => "todos",
            Self::Negativo => "negativo",
            Self::Critico => "critico",
            Self::Normal => "normal",
            Self::Inactivo => "inactivo",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InventarioFiltro {
    pub q: Option<String>,
    pub categoria_id: Option<i64>,
    pub estado: Option<String>,
}

impl InventarioFiltro {
    pub fn q_normalizada(&self) -> Option<String> {
        self.q
            .as_deref()
            .map(normalizar_texto_busqueda)
            .filter(|s| !s.is_empty())
    }

    pub fn estado_enum(&self) -> EstadoStockFiltro {
        EstadoStockFiltro::from_query(self.estado.as_deref())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventarioResumen {
    pub total_productos: i64,
    pub stock_negativo: i64,
    pub stock_critico: i64,
    pub stock_normal: i64,
    pub inactivos: i64,
    pub valorizacion_costo_centavos: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductoInventarioRow {
    pub id: i64,
    pub nombre: String,
    pub categoria_id: Option<i64>,
    pub categoria_nombre: Option<String>,
    pub unidad_medida: String,
    pub permite_fraccion: bool,
    pub stock_mili: i64,
    pub stock_minimo_mili: i64,
    pub costo_neto_centavos: i64,
    pub precio_venta_centavos: i64,
    pub activo: bool,
    pub estado_stock: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MovimientoStockRow {
    pub id: i64,
    pub producto_id: i64,
    pub producto_nombre: String,
    pub cantidad_mili: i64,
    pub motivo: String,
    pub referencia_tipo: Option<String>,
    pub usuario_nombre: String,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventarioVista {
    pub resumen: InventarioResumen,
    pub productos: Vec<ProductoInventarioRow>,
    pub movimientos: Vec<MovimientoStockRow>,
    pub categorias: Vec<crate::domain::catalogo::CategoriaItem>,
    pub filtro_q: String,
    pub filtro_categoria_id: Option<i64>,
    pub filtro_estado: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AjusteStockInput {
    pub producto_id: i64,
    pub cantidad_mili: i64,
    pub motivo: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AjusteStockResult {
    pub producto_id: i64,
    pub producto_nombre: String,
    pub stock_anterior_mili: i64,
    pub cantidad_mili: i64,
    pub stock_nuevo_mili: i64,
    pub movimiento_id: i64,
    pub auditoria_id: i64,
}

#[derive(Debug, Error)]
pub enum InventarioError {
    #[error("producto_id inválido")]
    ProductoIdInvalido,
    #[error("cantidad_mili debe ser distinta de cero")]
    CantidadCero,
    #[error("el motivo debe tener entre 3 y 240 caracteres")]
    MotivoInvalido,
    #[error("producto no encontrado: {0}")]
    ProductoNoEncontrado(i64),
    #[error("desbordamiento aritmético al calcular el nuevo stock")]
    OverflowStock,
    #[error("error de base de datos: {0}")]
    Db(#[from] DbError),
}

pub fn validar_ajuste_input(input: &AjusteStockInput) -> Result<String, InventarioError> {
    if input.producto_id <= 0 {
        return Err(InventarioError::ProductoIdInvalido);
    }
    if input.cantidad_mili == 0 {
        return Err(InventarioError::CantidadCero);
    }
    let motivo = input.motivo.trim();
    let len = motivo.chars().count();
    if !(3..=240).contains(&len) {
        return Err(InventarioError::MotivoInvalido);
    }
    Ok(motivo.to_string())
}

pub fn clasificar_estado_stock(activo: bool, stock_mili: i64, stock_minimo_mili: i64) -> &'static str {
    if !activo {
        "INACTIVO"
    } else if stock_mili < 0 {
        "NEGATIVO"
    } else if stock_minimo_mili > 0 && stock_mili <= stock_minimo_mili {
        "CRITICO"
    } else {
        "NORMAL"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validacion_ajuste_manual_rechaza_delta_cero_y_motivo_corto() {
        let cero = AjusteStockInput {
            producto_id: 1,
            cantidad_mili: 0,
            motivo: "Conteo físico".to_string(),
        };
        assert!(matches!(
            validar_ajuste_input(&cero),
            Err(InventarioError::CantidadCero)
        ));

        let motivo_corto = AjusteStockInput {
            producto_id: 1,
            cantidad_mili: 1000,
            motivo: "  ok ".to_string(),
        };
        assert!(matches!(
            validar_ajuste_input(&motivo_corto),
            Err(InventarioError::MotivoInvalido)
        ));

        let ok = AjusteStockInput {
            producto_id: 1,
            cantidad_mili: -2000,
            motivo: "  Conteo físico por merma  ".to_string(),
        };
        assert_eq!(
            validar_ajuste_input(&ok).unwrap(),
            "Conteo físico por merma"
        );
    }

    #[test]
    fn clasificar_estado_stock_y_filtro_funcionan_con_enteros() {
        assert_eq!(clasificar_estado_stock(false, 5000, 1000), "INACTIVO");
        assert_eq!(clasificar_estado_stock(true, -1, 1000), "NEGATIVO");
        assert_eq!(clasificar_estado_stock(true, 1000, 1000), "CRITICO");
        assert_eq!(clasificar_estado_stock(true, 0, 1000), "CRITICO");
        assert_eq!(clasificar_estado_stock(true, 0, 0), "NORMAL");
        assert_eq!(clasificar_estado_stock(true, 5000, 1000), "NORMAL");
        assert_eq!(
            EstadoStockFiltro::from_query(Some("crítico")),
            EstadoStockFiltro::Critico
        );
    }
}
