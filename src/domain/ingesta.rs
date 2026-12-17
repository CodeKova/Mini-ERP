use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

use super::catalogo::{
    normalizar_texto_busqueda, normalizar_y_validar_codigo, TipoCategoria, TipoCodigo,
};
use super::money::{calcular_precio_cascada_half_up, BasisPoints, Centavos};

pub const MAX_FILAS_LOTE: usize = 1_000;
pub const MAX_PAYLOAD_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_ERRORES_AGREGADOS: usize = 100;

fn default_true() -> bool {
    true
}

fn default_unidad_medida() -> String {
    "UN".to_string()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModoIngesta {
    #[default]
    CrearSolo,
    Upsert,
}

impl ModoIngesta {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CrearSolo => "crear_solo",
            Self::Upsert => "upsert",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoriaIngestaDto {
    pub nombre: String,
    pub tipo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProveedorIngestaDto {
    pub razon_social: String,
    #[serde(default)]
    pub cuit: Option<String>,
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(default)]
    pub activo: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClienteIngestaDto {
    pub nombre: String,
    #[serde(default)]
    pub documento: Option<String>,
    #[serde(default)]
    pub telefono: Option<String>,
    #[serde(default)]
    pub limite_credito_centavos: Option<i64>,
    #[serde(default)]
    pub activo: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodigoSecundarioDto {
    pub codigo: String,
    pub tipo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductoIngestaDto {
    pub codigo: String,
    pub tipo_codigo: String,
    #[serde(default)]
    pub codigos_secundarios: Vec<CodigoSecundarioDto>,
    pub nombre: String,
    #[serde(default)]
    pub rubro: Option<String>,
    #[serde(default)]
    pub marca: Option<String>,
    #[serde(default = "default_unidad_medida")]
    pub unidad_medida: String,
    #[serde(default)]
    pub permite_fraccion: bool,
    #[serde(default)]
    pub costo_neto_centavos: i64,
    #[serde(default)]
    pub ganancia_objetivo_bp: i64,
    #[serde(default)]
    pub precio_venta_centavos: Option<i64>,
    #[serde(default)]
    pub calcular_precio_desde_costo: bool,
    #[serde(default)]
    pub flete_bp: i64,
    #[serde(default)]
    pub iva_bp: i64,
    #[serde(default)]
    pub stock_inicial_mili: i64,
    #[serde(default)]
    pub stock_minimo_mili: i64,
    #[serde(default = "default_true")]
    pub activo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaLoteRequest {
    pub idempotency_key: String,
    #[serde(default)]
    pub modo: ModoIngesta,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub categorias: Vec<CategoriaIngestaDto>,
    #[serde(default)]
    pub proveedores: Vec<ProveedorIngestaDto>,
    #[serde(default)]
    pub clientes: Vec<ClienteIngestaDto>,
    #[serde(default)]
    pub productos: Vec<ProductoIngestaDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaErrorItem {
    pub entidad: String,
    pub indice: usize,
    pub campo: String,
    pub codigo_error: String,
    pub mensaje: String,
}

#[derive(Debug, Clone, Default)]
pub struct ErrorCollector {
    pub items: Vec<IngestaErrorItem>,
}

impl ErrorCollector {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    pub fn push(
        &mut self,
        entidad: impl Into<String>,
        indice: usize,
        campo: impl Into<String>,
        codigo_error: impl Into<String>,
        mensaje: impl Into<String>,
    ) {
        if self.items.len() < MAX_ERRORES_AGREGADOS {
            self.items.push(IngestaErrorItem {
                entidad: entidad.into(),
                indice,
                campo: campo.into(),
                codigo_error: codigo_error.into(),
                mensaje: mensaje.into(),
            });
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaConteoEntidad {
    pub creados: usize,
    pub actualizados: usize,
    pub sin_cambios: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaResumen {
    pub categorias: IngestaConteoEntidad,
    pub proveedores: IngestaConteoEntidad,
    pub clientes: IngestaConteoEntidad,
    pub productos: IngestaConteoEntidad,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaLoteResponse {
    pub idempotency_key: String,
    pub dry_run: bool,
    pub idempotente: bool,
    pub modo: ModoIngesta,
    pub resumen: IngestaResumen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaLoteDetalle {
    pub idempotency_key: String,
    pub payload_hash: String,
    pub modo: String,
    pub usuario_id: i64,
    pub token_id: Option<i64>,
    pub total_filas: i64,
    pub resumen: IngestaResumen,
    pub creado_ts: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CategoriaValidada {
    pub indice: usize,
    pub nombre: String,
    pub nombre_lower: String,
    pub tipo: TipoCategoria,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProveedorValidado {
    pub indice: usize,
    pub razon_social: String,
    pub cuit: Option<String>,
    pub telefono: Option<String>,
    pub activo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClienteValidado {
    pub indice: usize,
    pub nombre: String,
    pub documento: Option<String>,
    pub telefono: Option<String>,
    pub limite_credito_centavos: i64,
    pub activo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodigoValidado {
    pub codigo: String,
    pub tipo: TipoCodigo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProductoValidado {
    pub indice: usize,
    pub codigo_principal: CodigoValidado,
    pub codigos_secundarios: Vec<CodigoValidado>,
    pub nombre: String,
    pub nombre_normalizado: String,
    pub rubro: Option<String>,
    pub marca: Option<String>,
    pub unidad_medida: String,
    pub permite_fraccion: bool,
    pub costo_neto_centavos: i64,
    pub ganancia_objetivo_bp: i64,
    pub precio_venta_centavos: i64,
    pub stock_inicial_mili: i64,
    pub stock_minimo_mili: i64,
    pub activo: bool,
}

#[derive(Debug, Clone)]
pub struct IngestaLoteValidado {
    pub idempotency_key: String,
    pub modo: ModoIngesta,
    pub dry_run: bool,
    pub total_filas: usize,
    pub payload_hash: String,
    pub categorias: Vec<CategoriaValidada>,
    pub proveedores: Vec<ProveedorValidado>,
    pub clientes: Vec<ClienteValidado>,
    pub productos: Vec<ProductoValidado>,
}

#[derive(Serialize)]
struct CanonicalPayload<'a> {
    idempotency_key: &'a str,
    modo: &'a str,
    categorias: &'a [CategoriaValidada],
    proveedores: &'a [ProveedorValidado],
    clientes: &'a [ClienteValidado],
    productos: &'a [ProductoValidado],
}

/// Valida formato estricto UUIDv4 (`8-4-4-4-12` hex, versión `4` y variante RFC 4122).
pub fn validar_uuid_v4(raw: &str) -> bool {
    let bytes = raw.trim().as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (i, &b) in bytes.iter().enumerate() {
        match i {
            8 | 13 | 18 | 23 => {
                if b != b'-' {
                    return false;
                }
            }
            14 => {
                if b != b'4' {
                    return false;
                }
            }
            19 => {
                if !matches!(b, b'8' | b'9' | b'a' | b'b' | b'A' | b'B') {
                    return false;
                }
            }
            _ => {
                if !b.is_ascii_hexdigit() {
                    return false;
                }
            }
        }
    }
    true
}

pub fn normalizar_cuit(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_ascii_uppercase()
}

pub fn normalizar_documento(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '.')
        .collect::<String>()
        .to_ascii_uppercase()
}

fn validar_opt_non_empty(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Valida y normaliza un lote completo en memoria, acumulando hasta `MAX_ERRORES_AGREGADOS` errores.
pub fn validar_y_normalizar_lote(
    req: &IngestaLoteRequest,
) -> Result<IngestaLoteValidado, Vec<IngestaErrorItem>> {
    let mut errors = ErrorCollector::new();

    let idempotency_key = req.idempotency_key.trim().to_ascii_lowercase();
    if !validar_uuid_v4(&idempotency_key) {
        errors.push(
            "lote",
            0,
            "idempotency_key",
            "UUID_V4_INVALIDO",
            "idempotency_key debe ser un UUIDv4 válido",
        );
    }

    let total_filas = req.categorias.len()
        + req.proveedores.len()
        + req.clientes.len()
        + req.productos.len();

    if total_filas == 0 {
        errors.push(
            "lote",
            0,
            "lote",
            "LOTE_VACIO",
            "El lote debe contener al menos 1 fila entre categorias, proveedores, clientes o productos",
        );
    } else if total_filas > MAX_FILAS_LOTE {
        errors.push(
            "lote",
            0,
            "lote",
            "LIMITE_FILAS_EXCEDIDO",
            format!("El lote tiene {total_filas} filas y supera el máximo permitido de {MAX_FILAS_LOTE}"),
        );
    }

    let mut categorias_out = Vec::with_capacity(req.categorias.len());
    let mut seen_categorias: HashMap<String, TipoCategoria> = HashMap::new();

    for (idx, cat) in req.categorias.iter().enumerate() {
        let nombre = cat.nombre.trim().to_string();
        if nombre.is_empty() {
            errors.push(
                "categorias",
                idx,
                "nombre",
                "CAMPO_REQUERIDO",
                "El nombre de la categoría es obligatorio",
            );
        }
        let tipo_res = TipoCategoria::parse(&cat.tipo);
        if let Err(ref e) = tipo_res {
            errors.push("categorias", idx, "tipo", "TIPO_INVALIDO", e.to_string());
        }
        if !nombre.is_empty() {
            if let Ok(tipo) = tipo_res {
                let lower = nombre.to_lowercase();
                if let Some(prev_tipo) = seen_categorias.get(&lower) {
                    if *prev_tipo != tipo {
                        errors.push(
                            "categorias",
                            idx,
                            "tipo",
                            "CATEGORIA_TIPO_INCOMPATIBLE",
                            format!("La categoría '{nombre}' aparece repetida con distinto tipo en el lote"),
                        );
                    } else {
                        errors.push(
                            "categorias",
                            idx,
                            "nombre",
                            "DUPLICADO_INTRA_LOTE",
                            format!("La categoría '{nombre}' está duplicada en el lote"),
                        );
                    }
                } else {
                    seen_categorias.insert(lower.clone(), tipo);
                    categorias_out.push(CategoriaValidada {
                        indice: idx,
                        nombre,
                        nombre_lower: lower,
                        tipo,
                    });
                }
            }
        }
    }

    let mut proveedores_out = Vec::with_capacity(req.proveedores.len());
    let mut seen_cuits: HashSet<String> = HashSet::new();

    for (idx, prov) in req.proveedores.iter().enumerate() {
        let razon_social = prov.razon_social.trim().to_string();
        if razon_social.is_empty() {
            errors.push(
                "proveedores",
                idx,
                "razon_social",
                "CAMPO_REQUERIDO",
                "La razón social del proveedor es obligatoria",
            );
        }
        let cuit = prov
            .cuit
            .as_deref()
            .map(normalizar_cuit)
            .filter(|s| !s.is_empty());

        if req.modo == ModoIngesta::Upsert && cuit.is_none() {
            errors.push(
                "proveedores",
                idx,
                "cuit",
                "CLAVE_NATURAL_REQUERIDA",
                "El campo cuit es obligatorio para proveedores en modo upsert",
            );
        }
        if let Some(ref c) = cuit {
            if !seen_cuits.insert(c.clone()) {
                errors.push(
                    "proveedores",
                    idx,
                    "cuit",
                    "DUPLICADO_INTRA_LOTE",
                    format!("El CUIT '{c}' está duplicado en el lote"),
                );
            }
        }

        proveedores_out.push(ProveedorValidado {
            indice: idx,
            razon_social,
            cuit,
            telefono: validar_opt_non_empty(prov.telefono.as_deref()),
            activo: prov.activo.unwrap_or(true),
        });
    }

    let mut clientes_out = Vec::with_capacity(req.clientes.len());
    let mut seen_docs: HashSet<String> = HashSet::new();

    for (idx, cli) in req.clientes.iter().enumerate() {
        let nombre = cli.nombre.trim().to_string();
        if nombre.is_empty() {
            errors.push(
                "clientes",
                idx,
                "nombre",
                "CAMPO_REQUERIDO",
                "El nombre del cliente es obligatorio",
            );
        }
        let documento = cli
            .documento
            .as_deref()
            .map(normalizar_documento)
            .filter(|s| !s.is_empty());

        if req.modo == ModoIngesta::Upsert && documento.is_none() {
            errors.push(
                "clientes",
                idx,
                "documento",
                "CLAVE_NATURAL_REQUERIDA",
                "El campo documento es obligatorio para clientes en modo upsert",
            );
        }
        if let Some(ref d) = documento {
            if !seen_docs.insert(d.clone()) {
                errors.push(
                    "clientes",
                    idx,
                    "documento",
                    "DUPLICADO_INTRA_LOTE",
                    format!("El documento '{d}' está duplicado en el lote"),
                );
            }
        }
        let limite = cli.limite_credito_centavos.unwrap_or(0);
        if limite < 0 {
            errors.push(
                "clientes",
                idx,
                "limite_credito_centavos",
                "VALOR_NEGATIVO",
                "limite_credito_centavos no puede ser negativo",
            );
        }

        clientes_out.push(ClienteValidado {
            indice: idx,
            nombre,
            documento,
            telefono: validar_opt_non_empty(cli.telefono.as_deref()),
            limite_credito_centavos: limite,
            activo: cli.activo.unwrap_or(true),
        });
    }

    let mut productos_out = Vec::with_capacity(req.productos.len());
    let mut seen_codigos: HashSet<String> = HashSet::new();

    for (idx, prod) in req.productos.iter().enumerate() {
        let nombre = prod.nombre.trim().to_string();
        if nombre.is_empty() {
            errors.push(
                "productos",
                idx,
                "nombre",
                "CAMPO_REQUERIDO",
                "El nombre del producto es obligatorio",
            );
        }
        let unidad_medida = prod.unidad_medida.trim().to_ascii_uppercase();
        if unidad_medida.is_empty() {
            errors.push(
                "productos",
                idx,
                "unidad_medida",
                "CAMPO_REQUERIDO",
                "La unidad de medida es obligatoria",
            );
        }

        let codigo_principal = match TipoCodigo::parse(&prod.tipo_codigo) {
            Ok(tipo) => match normalizar_y_validar_codigo(&prod.codigo, tipo) {
                Ok(codigo_norm) => {
                    if !seen_codigos.insert(codigo_norm.clone()) {
                        errors.push(
                            "productos",
                            idx,
                            "codigo",
                            "CODIGO_DUPLICADO_INTRA_LOTE",
                            format!("El código '{codigo_norm}' está duplicado en el lote"),
                        );
                    }
                    Some(CodigoValidado {
                        codigo: codigo_norm,
                        tipo,
                    })
                }
                Err(e) => {
                    errors.push("productos", idx, "codigo", "CODIGO_INVALIDO", e.to_string());
                    None
                }
            },
            Err(e) => {
                errors.push(
                    "productos",
                    idx,
                    "tipo_codigo",
                    "TIPO_CODIGO_INVALIDO",
                    e.to_string(),
                );
                None
            }
        };

        let mut codigos_sec = Vec::with_capacity(prod.codigos_secundarios.len());
        for (s_idx, sec) in prod.codigos_secundarios.iter().enumerate() {
            match TipoCodigo::parse(&sec.tipo) {
                Ok(tipo) => match normalizar_y_validar_codigo(&sec.codigo, tipo) {
                    Ok(codigo_norm) => {
                        if !seen_codigos.insert(codigo_norm.clone()) {
                            errors.push(
                                "productos",
                                idx,
                                format!("codigos_secundarios[{s_idx}].codigo"),
                                "CODIGO_DUPLICADO_INTRA_LOTE",
                                format!("El código secundario '{codigo_norm}' está duplicado en el lote"),
                            );
                        } else {
                            codigos_sec.push(CodigoValidado {
                                codigo: codigo_norm,
                                tipo,
                            });
                        }
                    }
                    Err(e) => errors.push(
                        "productos",
                        idx,
                        format!("codigos_secundarios[{s_idx}].codigo"),
                        "CODIGO_INVALIDO",
                        e.to_string(),
                    ),
                },
                Err(e) => errors.push(
                    "productos",
                    idx,
                    format!("codigos_secundarios[{s_idx}].tipo"),
                    "TIPO_CODIGO_INVALIDO",
                    e.to_string(),
                ),
            }
        }

        for (campo, val) in [
            ("costo_neto_centavos", prod.costo_neto_centavos),
            ("ganancia_objetivo_bp", prod.ganancia_objetivo_bp),
            ("flete_bp", prod.flete_bp),
            ("iva_bp", prod.iva_bp),
            ("stock_inicial_mili", prod.stock_inicial_mili),
            ("stock_minimo_mili", prod.stock_minimo_mili),
        ] {
            if val < 0 {
                errors.push(
                    "productos",
                    idx,
                    campo,
                    "VALOR_NEGATIVO",
                    format!("El campo {campo} no puede ser negativo"),
                );
            }
        }

        let precio_venta_centavos = if prod.calcular_precio_desde_costo {
            if prod.costo_neto_centavos >= 0
                && prod.flete_bp >= 0
                && prod.ganancia_objetivo_bp >= 0
                && prod.iva_bp >= 0
            {
                match calcular_precio_cascada_half_up(
                    Centavos(prod.costo_neto_centavos),
                    BasisPoints(prod.flete_bp),
                    BasisPoints(prod.ganancia_objetivo_bp),
                    BasisPoints(prod.iva_bp),
                ) {
                    Ok(c) => c.0,
                    Err(e) => {
                        errors.push(
                            "productos",
                            idx,
                            "precio_venta_centavos",
                            "OVERFLOW_MONETARIO",
                            e.to_string(),
                        );
                        0
                    }
                }
            } else {
                0
            }
        } else {
            match prod.precio_venta_centavos {
                Some(p) if p >= 0 => p,
                Some(_) => {
                    errors.push(
                        "productos",
                        idx,
                        "precio_venta_centavos",
                        "VALOR_NEGATIVO",
                        "precio_venta_centavos no puede ser negativo",
                    );
                    0
                }
                None => {
                    errors.push(
                        "productos",
                        idx,
                        "precio_venta_centavos",
                        "CAMPO_REQUERIDO",
                        "precio_venta_centavos es obligatorio cuando calcular_precio_desde_costo es false",
                    );
                    0
                }
            }
        };

        if let Some(cp) = codigo_principal {
            productos_out.push(ProductoValidado {
                indice: idx,
                codigo_principal: cp,
                codigos_secundarios: codigos_sec,
                nombre_normalizado: normalizar_texto_busqueda(&nombre),
                nombre,
                rubro: validar_opt_non_empty(prod.rubro.as_deref()),
                marca: validar_opt_non_empty(prod.marca.as_deref()),
                unidad_medida,
                permite_fraccion: prod.permite_fraccion,
                costo_neto_centavos: prod.costo_neto_centavos,
                ganancia_objetivo_bp: prod.ganancia_objetivo_bp,
                precio_venta_centavos,
                stock_inicial_mili: prod.stock_inicial_mili,
                stock_minimo_mili: prod.stock_minimo_mili,
                activo: prod.activo,
            });
        }
    }

    if !errors.is_empty() {
        return Err(errors.items);
    }

    let canonical = CanonicalPayload {
        idempotency_key: &idempotency_key,
        modo: req.modo.as_str(),
        categorias: &categorias_out,
        proveedores: &proveedores_out,
        clientes: &clientes_out,
        productos: &productos_out,
    };
    let canonical_bytes = serde_json::to_vec(&canonical).unwrap_or_default();
    let digest = Sha256::digest(&canonical_bytes);
    let mut payload_hash = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut payload_hash, "{b:02x}");
    }

    Ok(IngestaLoteValidado {
        idempotency_key,
        modo: req.modo,
        dry_run: req.dry_run,
        total_filas,
        payload_hash,
        categorias: categorias_out,
        proveedores: proveedores_out,
        clientes: clientes_out,
        productos: productos_out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prod_basico(codigo: &str) -> ProductoIngestaDto {
        ProductoIngestaDto {
            codigo: codigo.to_string(),
            tipo_codigo: "SKU".to_string(),
            codigos_secundarios: vec![],
            nombre: "Taladro Percutor".to_string(),
            rubro: Some("Herramientas".to_string()),
            marca: Some("Bosch".to_string()),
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
        }
    }

    #[test]
    fn cascada_half_up_calcula_5000_centavos_y_mismo_hash_con_o_sin_dry_run() {
        let mut req = IngestaLoteRequest {
            idempotency_key: "11111111-1111-4111-8111-111111111111".to_string(),
            modo: ModoIngesta::CrearSolo,
            dry_run: true,
            categorias: vec![],
            proveedores: vec![],
            clientes: vec![],
            productos: vec![prod_basico("TAL-01")],
        };

        let val_dry = validar_y_normalizar_lote(&req).unwrap();
        assert_eq!(val_dry.productos[0].precio_venta_centavos, 5000);

        req.dry_run = false;
        let val_commit = validar_y_normalizar_lote(&req).unwrap();
        assert_eq!(val_dry.payload_hash, val_commit.payload_hash);
    }

    #[test]
    fn rechaza_valores_negativos_uuid_invalido_y_mas_de_1000_filas() {
        let mut p = prod_basico("TAL-01");
        p.costo_neto_centavos = -100;
        p.stock_inicial_mili = -50;
        let req = IngestaLoteRequest {
            idempotency_key: "no-es-uuid".to_string(),
            modo: ModoIngesta::CrearSolo,
            dry_run: false,
            categorias: vec![],
            proveedores: vec![],
            clientes: vec![],
            productos: vec![p],
        };
        let errs = validar_y_normalizar_lote(&req).unwrap_err();
        assert!(errs.iter().any(|e| e.campo == "idempotency_key"));
        assert!(errs.iter().any(|e| e.campo == "costo_neto_centavos"));
        assert!(errs.iter().any(|e| e.campo == "stock_inicial_mili"));

        let mut many = Vec::with_capacity(1001);
        for i in 0..1001 {
            many.push(prod_basico(&format!("SKU-{i}")));
        }
        let req_many = IngestaLoteRequest {
            idempotency_key: "11111111-1111-4111-8111-111111111111".to_string(),
            modo: ModoIngesta::CrearSolo,
            dry_run: false,
            categorias: vec![],
            proveedores: vec![],
            clientes: vec![],
            productos: many,
        };
        let errs_many = validar_y_normalizar_lote(&req_many).unwrap_err();
        assert!(errs_many
            .iter()
            .any(|e| e.codigo_error == "LIMITE_FILAS_EXCEDIDO"));
    }

    #[test]
    fn upsert_exige_cuit_en_proveedor_y_documento_en_cliente() {
        let req = IngestaLoteRequest {
            idempotency_key: "11111111-1111-4111-8111-111111111111".to_string(),
            modo: ModoIngesta::Upsert,
            dry_run: false,
            categorias: vec![],
            proveedores: vec![ProveedorIngestaDto {
                razon_social: "Prov Sin CUIT".to_string(),
                cuit: None,
                telefono: None,
                activo: None,
            }],
            clientes: vec![ClienteIngestaDto {
                nombre: "Cli Sin Doc".to_string(),
                documento: None,
                telefono: None,
                limite_credito_centavos: None,
                activo: None,
            }],
            productos: vec![],
        };
        let errs = validar_y_normalizar_lote(&req).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| e.entidad == "proveedores" && e.campo == "cuit"));
        assert!(errs
            .iter()
            .any(|e| e.entidad == "clientes" && e.campo == "documento"));
    }
}
