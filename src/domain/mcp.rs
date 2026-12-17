use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::rngs::OsRng;
use rand::RngCore;
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use thiserror::Error;

use crate::auth::session::now_unix_ts;

use super::ingesta::{
    CategoriaIngestaDto, ClienteIngestaDto, IngestaLoteRequest, IngestaResumen, ModoIngesta,
    ProductoIngestaDto, ProveedorIngestaDto, MAX_FILAS_LOTE, MAX_PAYLOAD_BYTES,
};

pub const MCP_PROTOCOL_VERSION: &str = "2025-03-26";
pub const MAX_PENDING_CONFIRMATIONS: usize = 256;
pub const MAX_CONSUMED_HISTORY: usize = 512;
pub const DEFAULT_CATALOGO_LIMIT: usize = 25;
pub const MAX_CATALOGO_LIMIT: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntidadCatalogo {
    Productos,
    Categorias,
    Proveedores,
    Clientes,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CatalogoConsultarArgs {
    pub entidad: EntidadCatalogo,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub solo_activos: Option<bool>,
}

impl CatalogoConsultarArgs {
    pub fn effective_limit(&self) -> Result<usize, String> {
        let limit = self.limit.unwrap_or(DEFAULT_CATALOGO_LIMIT);
        if limit == 0 || limit > MAX_CATALOGO_LIMIT {
            return Err(format!(
                "limit debe estar entre 1 y {MAX_CATALOGO_LIMIT}, recibido {limit}"
            ));
        }
        Ok(limit)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogoCodigoItem {
    pub codigo: String,
    pub tipo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogoProductoItem {
    pub id: i64,
    pub nombre: String,
    pub codigos: Vec<CatalogoCodigoItem>,
    pub rubro: Option<String>,
    pub marca: Option<String>,
    pub unidad_medida: String,
    pub permite_fraccion: bool,
    pub costo_neto_centavos: i64,
    pub ganancia_objetivo_bp: i64,
    pub precio_venta_centavos: i64,
    pub stock_mili: i64,
    pub stock_minimo_mili: i64,
    pub activo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogoCategoriaItem {
    pub id: i64,
    pub nombre: String,
    pub tipo: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogoProveedorItem {
    pub id: i64,
    pub razon_social: String,
    pub cuit: Option<String>,
    pub telefono: Option<String>,
    pub activo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogoClienteItem {
    pub id: i64,
    pub nombre: String,
    pub documento: Option<String>,
    pub telefono: Option<String>,
    pub limite_credito_centavos: i64,
    pub activo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "entidad", rename_all = "snake_case")]
pub enum CatalogoConsultarResponse {
    Productos {
        total: usize,
        items: Vec<CatalogoProductoItem>,
    },
    Categorias {
        total: usize,
        items: Vec<CatalogoCategoriaItem>,
    },
    Proveedores {
        total: usize,
        items: Vec<CatalogoProveedorItem>,
    },
    Clientes {
        total: usize,
        items: Vec<CatalogoClienteItem>,
    },
}

/// Contrato de lote de ingesta para herramientas MCP (fuerza `dry_run` según herramienta).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaLoteSinDryRun {
    pub idempotency_key: String,
    #[serde(default)]
    pub modo: ModoIngesta,
    #[serde(default)]
    pub categorias: Vec<CategoriaIngestaDto>,
    #[serde(default)]
    pub proveedores: Vec<ProveedorIngestaDto>,
    #[serde(default)]
    pub clientes: Vec<ClienteIngestaDto>,
    #[serde(default)]
    pub productos: Vec<ProductoIngestaDto>,
}

impl IngestaLoteSinDryRun {
    pub fn into_ingesta_request(self, dry_run: bool) -> IngestaLoteRequest {
        IngestaLoteRequest {
            idempotency_key: self.idempotency_key,
            modo: self.modo,
            dry_run,
            categorias: self.categorias,
            proveedores: self.proveedores,
            clientes: self.clientes,
            productos: self.productos,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct IngestaConfirmarArgs {
    pub confirmation_token: String,
    pub lote: IngestaLoteSinDryRun,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IngestaConsultarLoteArgs {
    pub idempotency_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VariacionPrecioItem {
    pub codigo: String,
    pub nombre: String,
    pub precio_actual_centavos: i64,
    pub precio_nuevo_centavos: i64,
    pub diferencia_centavos: i64,
    pub variacion_bp: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaImpactoPreview {
    pub resumen: IngestaResumen,
    pub total_filas: usize,
    pub stock_preservado_productos: usize,
    pub variaciones_precio: Vec<VariacionPrecioItem>,
    pub max_variacion_precio_bp: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngestaSimularResponse {
    pub idempotency_key: String,
    pub modo: ModoIngesta,
    pub idempotente: bool,
    pub payload_hash: String,
    pub impacto: IngestaImpactoPreview,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmation_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expira_ts: Option<i64>,
}

/// Calcula la variación porcentual en Basis Points con redondeo Half-Up (`MidpointAwayFromZero`).
/// Devuelve `None` si `precio_actual_centavos <= 0` para evitar división por cero.
pub fn calcular_variacion_precio_bp(
    precio_actual_centavos: i64,
    precio_nuevo_centavos: i64,
) -> Option<i64> {
    if precio_actual_centavos <= 0 {
        return None;
    }
    let diff = Decimal::from(precio_nuevo_centavos) - Decimal::from(precio_actual_centavos);
    let raw_bp = (diff * Decimal::from(10_000i64)) / Decimal::from(precio_actual_centavos);
    raw_bp
        .round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
        .to_i64()
}

/// Devuelve la especificación estructurada del contrato de ingesta para agentes MCP.
pub fn construir_esquema_ingesta() -> Value {
    json!({
        "contrato_version": "1.0.0",
        "flujo_obligatorio": {
            "pasos": ["ingesta_simular", "confirmacion_humana", "ingesta_confirmar"],
            "nota": "ingesta_confirmar exige confirmation_token vigente de un solo uso emitido por ingesta_simular"
        },
        "limites": {
            "max_filas_lote": MAX_FILAS_LOTE,
            "max_payload_bytes": MAX_PAYLOAD_BYTES
        },
        "modos": ["crear_solo", "upsert"],
        "politica_unidades_enteras": {
            "sin_punto_flotante": true,
            "dinero_centavos": "Entero i64 en centavos (100 = $1,00)",
            "tasas_bp": "Entero i64 en Basis Points (2100 = 21,00%)",
            "cantidades_mili": "Entero i64 en mili-unidades (1000 = 1,000 unidad/kg/m)",
            "redondeo": "Half-Up (MidpointAwayFromZero)"
        },
        "reglas_upsert": {
            "stock_mili_preservado": true,
            "nota": "En modo upsert, stock_inicial_mili se ignora para productos existentes; el stock vigente nunca se pisa"
        },
        "entidades": {
            "categorias": {
                "requeridos": ["nombre", "tipo"],
                "opcionales": [],
                "valores_tipo": ["RUBRO", "MARCA"]
            },
            "proveedores": {
                "requeridos": ["razon_social"],
                "requeridos_en_upsert": ["cuit"],
                "opcionales": ["cuit", "telefono", "activo"]
            },
            "clientes": {
                "requeridos": ["nombre"],
                "requeridos_en_upsert": ["documento"],
                "opcionales": ["documento", "telefono", "limite_credito_centavos", "activo"]
            },
            "productos": {
                "requeridos": ["codigo", "tipo_codigo", "nombre"],
                "valores_tipo_codigo": ["SKU", "EAN13", "OTRO"],
                "opcionales": [
                    "codigos_secundarios", "rubro", "marca", "unidad_medida",
                    "permite_fraccion", "costo_neto_centavos", "ganancia_objetivo_bp",
                    "precio_venta_centavos", "calcular_precio_desde_costo",
                    "flete_bp", "iva_bp", "stock_inicial_mili", "stock_minimo_mili", "activo"
                ],
                "regla_precio": "Si calcular_precio_desde_costo es false, precio_venta_centavos es obligatorio"
            }
        }
    })
}

fn lote_json_schema() -> Value {
    json!({
        "type": "object",
        "required": ["idempotency_key"],
        "additionalProperties": false,
        "properties": {
            "idempotency_key": { "type": "string", "description": "UUIDv4 único del lote" },
            "modo": { "type": "string", "enum": ["crear_solo", "upsert"], "default": "crear_solo" },
            "categorias": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["nombre", "tipo"],
                    "properties": {
                        "nombre": { "type": "string" },
                        "tipo": { "type": "string", "enum": ["RUBRO", "MARCA"] }
                    }
                }
            },
            "proveedores": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["razon_social"],
                    "properties": {
                        "razon_social": { "type": "string" },
                        "cuit": { "type": "string" },
                        "telefono": { "type": "string" },
                        "activo": { "type": "boolean" }
                    }
                }
            },
            "clientes": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["nombre"],
                    "properties": {
                        "nombre": { "type": "string" },
                        "documento": { "type": "string" },
                        "telefono": { "type": "string" },
                        "limite_credito_centavos": { "type": "integer", "minimum": 0 },
                        "activo": { "type": "boolean" }
                    }
                }
            },
            "productos": {
                "type": "array",
                "items": {
                    "type": "object",
                    "required": ["codigo", "tipo_codigo", "nombre"],
                    "properties": {
                        "codigo": { "type": "string" },
                        "tipo_codigo": { "type": "string", "enum": ["SKU", "EAN13", "OTRO"] },
                        "codigos_secundarios": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "required": ["codigo", "tipo"],
                                "properties": {
                                    "codigo": { "type": "string" },
                                    "tipo": { "type": "string", "enum": ["SKU", "EAN13", "OTRO"] }
                                }
                            }
                        },
                        "nombre": { "type": "string" },
                        "rubro": { "type": "string" },
                        "marca": { "type": "string" },
                        "unidad_medida": { "type": "string", "default": "UN" },
                        "permite_fraccion": { "type": "boolean", "default": false },
                        "costo_neto_centavos": { "type": "integer", "minimum": 0 },
                        "ganancia_objetivo_bp": { "type": "integer", "minimum": 0 },
                        "precio_venta_centavos": { "type": "integer", "minimum": 0 },
                        "calcular_precio_desde_costo": { "type": "boolean", "default": false },
                        "flete_bp": { "type": "integer", "minimum": 0 },
                        "iva_bp": { "type": "integer", "minimum": 0 },
                        "stock_inicial_mili": { "type": "integer", "minimum": 0 },
                        "stock_minimo_mili": { "type": "integer", "minimum": 0 },
                        "activo": { "type": "boolean", "default": true }
                    }
                }
            }
        }
    })
}

/// Catálogo exacto de las 5 herramientas MCP expuestas en `POST /mcp`.
pub fn catalogo_herramientas_mcp() -> Vec<Value> {
    vec![
        json!({
            "name": "ingesta_esquema",
            "description": "Devuelve el contrato estructurado de ingesta: entidades, campos obligatorios, unidades enteras exactas, límites y flujo en 2 pasos.",
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {}
            }
        }),
        json!({
            "name": "catalogo_consultar",
            "description": "Consulta maestros existentes (productos, categorias, proveedores, clientes) en modo solo lectura sobre DbReader.",
            "inputSchema": {
                "type": "object",
                "required": ["entidad"],
                "additionalProperties": false,
                "properties": {
                    "entidad": { "type": "string", "enum": ["productos", "categorias", "proveedores", "clientes"] },
                    "query": { "type": "string", "description": "Filtro opcional por código, nombre, CUIT o documento" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 100, "default": 25 },
                    "solo_activos": { "type": "boolean", "default": false }
                }
            }
        }),
        json!({
            "name": "ingesta_simular",
            "description": "Valida y simula un lote en modo solo lectura sin escribir en SQLite; calcula variaciones de precio en Basis Points y emite un confirmation_token efímero de un solo uso.",
            "inputSchema": lote_json_schema()
        }),
        json!({
            "name": "ingesta_confirmar",
            "description": "Ejecuta atómicamente un lote previamente simulado exigiendo un confirmation_token vigente ligado al mismo administrador y payload.",
            "inputSchema": {
                "type": "object",
                "required": ["confirmation_token", "lote"],
                "additionalProperties": false,
                "properties": {
                    "confirmation_token": { "type": "string" },
                    "lote": lote_json_schema()
                }
            }
        }),
        json!({
            "name": "ingesta_consultar_lote",
            "description": "Consulta el registro inmutable de auditoría de un lote confirmado por su idempotency_key UUIDv4.",
            "inputSchema": {
                "type": "object",
                "required": ["idempotency_key"],
                "additionalProperties": false,
                "properties": {
                    "idempotency_key": { "type": "string" }
                }
            }
        }),
    ]
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum McpConfirmationError {
    #[error("El confirmation_token es inválido o inexistente")]
    Invalido,
    #[error("El confirmation_token ha expirado; vuelva a ejecutar ingesta_simular")]
    Expirado,
    #[error("El confirmation_token ya fue consumido")]
    Consumido,
    #[error("El confirmation_token pertenece a otro administrador o API token")]
    AutorInvalido,
    #[error("El payload o modo del lote difiere del lote simulado para este confirmation_token")]
    PayloadMismatch,
}

impl McpConfirmationError {
    pub fn codigo_error(&self) -> &'static str {
        match self {
            Self::Invalido => "CONFIRMATION_TOKEN_INVALIDO",
            Self::Expirado => "CONFIRMATION_TOKEN_EXPIRADO",
            Self::Consumido => "CONFIRMATION_TOKEN_CONSUMIDO",
            Self::AutorInvalido => "CONFIRMATION_TOKEN_AUTOR_INVALIDO",
            Self::PayloadMismatch => "CONFIRMATION_PAYLOAD_MISMATCH",
        }
    }
}

#[derive(Debug, Clone)]
struct PendingConfirmation {
    usuario_id: i64,
    token_id: Option<i64>,
    idempotency_key: String,
    modo: ModoIngesta,
    payload_hash: String,
    creado_ts: i64,
    expira_ts: i64,
}

#[derive(Debug, Default)]
struct McpConfirmationInner {
    pending: HashMap<String, PendingConfirmation>,
    consumed: HashMap<String, i64>,
}

/// Store efímero en memoria para tokens de confirmación *human-in-the-loop* de un solo uso.
#[derive(Debug, Clone)]
pub struct McpConfirmationStore {
    ttl_secs: u64,
    inner: Arc<Mutex<McpConfirmationInner>>,
}

impl Default for McpConfirmationStore {
    fn default() -> Self {
        Self::new(900)
    }
}

impl McpConfirmationStore {
    pub fn new(ttl_secs: u64) -> Self {
        Self {
            ttl_secs: ttl_secs.max(1),
            inner: Arc::new(Mutex::new(McpConfirmationInner::default())),
        }
    }

    pub fn issue(
        &self,
        usuario_id: i64,
        token_id: Option<i64>,
        idempotency_key: &str,
        modo: ModoIngesta,
        payload_hash: &str,
    ) -> (String, i64) {
        self.issue_at(
            usuario_id,
            token_id,
            idempotency_key,
            modo,
            payload_hash,
            now_unix_ts(),
        )
    }

    pub fn issue_at(
        &self,
        usuario_id: i64,
        token_id: Option<i64>,
        idempotency_key: &str,
        modo: ModoIngesta,
        payload_hash: &str,
        now_ts: i64,
    ) -> (String, i64) {
        let mut guard = self.inner.lock().expect("lock mcp_confirmations");
        purge_expired(&mut guard, now_ts);

        if guard.pending.len() >= MAX_PENDING_CONFIRMATIONS {
            if let Some(oldest_key) = guard
                .pending
                .iter()
                .min_by_key(|(_, v)| v.creado_ts)
                .map(|(k, _)| k.clone())
            {
                guard.pending.remove(&oldest_key);
            }
        }

        let mut raw = [0u8; 32];
        OsRng.fill_bytes(&mut raw);
        let token = format!("mcp_cfm_{}", URL_SAFE_NO_PAD.encode(raw));
        let expira_ts = now_ts + self.ttl_secs as i64;

        guard.pending.insert(
            token.clone(),
            PendingConfirmation {
                usuario_id,
                token_id,
                idempotency_key: idempotency_key.to_string(),
                modo,
                payload_hash: payload_hash.to_string(),
                creado_ts: now_ts,
                expira_ts,
            },
        );

        (token, expira_ts)
    }

    pub fn consume(
        &self,
        token: &str,
        usuario_id: i64,
        token_id: Option<i64>,
        idempotency_key: &str,
        modo: ModoIngesta,
        payload_hash: &str,
    ) -> Result<(), McpConfirmationError> {
        self.consume_at(
            token,
            usuario_id,
            token_id,
            idempotency_key,
            modo,
            payload_hash,
            now_unix_ts(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn consume_at(
        &self,
        token: &str,
        usuario_id: i64,
        token_id: Option<i64>,
        idempotency_key: &str,
        modo: ModoIngesta,
        payload_hash: &str,
        now_ts: i64,
    ) -> Result<(), McpConfirmationError> {
        let trimmed = token.trim();
        let mut guard = self.inner.lock().expect("lock mcp_confirmations");

        if let Some(&consumed_exp) = guard.consumed.get(trimmed) {
            if consumed_exp > now_ts {
                return Err(McpConfirmationError::Consumido);
            }
            guard.consumed.remove(trimmed);
        }

        let entry = match guard.pending.get(trimmed) {
            Some(e) => e.clone(),
            None => return Err(McpConfirmationError::Invalido),
        };

        if entry.expira_ts <= now_ts {
            guard.pending.remove(trimmed);
            return Err(McpConfirmationError::Expirado);
        }

        if entry.usuario_id != usuario_id || entry.token_id != token_id {
            return Err(McpConfirmationError::AutorInvalido);
        }

        if entry.idempotency_key != idempotency_key
            || entry.modo != modo
            || entry.payload_hash != payload_hash
        {
            return Err(McpConfirmationError::PayloadMismatch);
        }

        guard.pending.remove(trimmed);
        if guard.consumed.len() >= MAX_CONSUMED_HISTORY {
            purge_expired(&mut guard, now_ts);
            if guard.consumed.len() >= MAX_CONSUMED_HISTORY {
                if let Some(oldest_k) = guard
                    .consumed
                    .iter()
                    .min_by_key(|(_, exp)| **exp)
                    .map(|(k, _)| k.clone())
                {
                    guard.consumed.remove(&oldest_k);
                }
            }
        }
        guard.consumed.insert(trimmed.to_string(), entry.expira_ts);
        Ok(())
    }

    /// Fuerza expiración inmediata de un token pendiente (utilizado en pruebas deterministas).
    pub fn expirar_token(&self, token: &str) {
        let mut guard = self.inner.lock().expect("lock mcp_confirmations");
        if let Some(entry) = guard.pending.get_mut(token.trim()) {
            entry.expira_ts = 0;
        }
    }
}

fn purge_expired(guard: &mut McpConfirmationInner, now_ts: i64) {
    guard.pending.retain(|_, v| v.expira_ts > now_ts);
    guard.consumed.retain(|_, exp| *exp > now_ts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variacion_bp_calcula_half_up_y_evita_cero() {
        assert_eq!(calcular_variacion_precio_bp(15_000, 19_500), Some(3_000));
        assert_eq!(calcular_variacion_precio_bp(10_000, 8_500), Some(-1_500));
        assert_eq!(calcular_variacion_precio_bp(0, 1_000), None);
        // 1 / 20_000 * 10_000 = 0.5 -> Half-Up = 1 bp
        assert_eq!(calcular_variacion_precio_bp(20_000, 20_001), Some(1));
        assert_eq!(calcular_variacion_precio_bp(20_000, 19_999), Some(-1));
    }

    #[test]
    fn confirmation_store_ciclo_completo_y_rechazos() {
        let store = McpConfirmationStore::new(900);
        let key = "11111111-1111-4111-8111-111111111111";
        let (tok, exp) = store.issue_at(1, Some(10), key, ModoIngesta::CrearSolo, "hash-a", 1_000);
        assert!(tok.starts_with("mcp_cfm_"));
        assert_eq!(exp, 1_900);

        // Autor distinto no consume ni invalida el token
        assert_eq!(
            store.consume_at(&tok, 2, Some(10), key, ModoIngesta::CrearSolo, "hash-a", 1_100),
            Err(McpConfirmationError::AutorInvalido)
        );
        assert_eq!(
            store.consume_at(&tok, 1, Some(11), key, ModoIngesta::CrearSolo, "hash-a", 1_100),
            Err(McpConfirmationError::AutorInvalido)
        );

        // Payload alterado no consume el token
        assert_eq!(
            store.consume_at(&tok, 1, Some(10), key, ModoIngesta::CrearSolo, "hash-b", 1_100),
            Err(McpConfirmationError::PayloadMismatch)
        );
        assert_eq!(
            store.consume_at(&tok, 1, Some(10), key, ModoIngesta::Upsert, "hash-a", 1_100),
            Err(McpConfirmationError::PayloadMismatch)
        );

        // Consumo válido
        assert_eq!(
            store.consume_at(&tok, 1, Some(10), key, ModoIngesta::CrearSolo, "hash-a", 1_100),
            Ok(())
        );

        // Reutilización dentro del TTL
        assert_eq!(
            store.consume_at(&tok, 1, Some(10), key, ModoIngesta::CrearSolo, "hash-a", 1_200),
            Err(McpConfirmationError::Consumido)
        );

        // Token desconocido
        assert_eq!(
            store.consume_at(
                "mcp_cfm_inexistente",
                1,
                Some(10),
                key,
                ModoIngesta::CrearSolo,
                "hash-a",
                1_200
            ),
            Err(McpConfirmationError::Invalido)
        );
    }

    #[test]
    fn confirmation_store_expiracion_y_eviccion() {
        let store = McpConfirmationStore::new(100);
        let key = "22222222-2222-4222-8222-222222222222";
        let (tok, _) = store.issue_at(1, None, key, ModoIngesta::Upsert, "h1", 5_000);
        assert_eq!(
            store.consume_at(&tok, 1, None, key, ModoIngesta::Upsert, "h1", 5_100),
            Err(McpConfirmationError::Expirado)
        );

        let (first, _) = store.issue_at(1, None, key, ModoIngesta::Upsert, "h0", 6_000);
        for i in 1..=MAX_PENDING_CONFIRMATIONS {
            store.issue_at(
                1,
                None,
                key,
                ModoIngesta::Upsert,
                &format!("h-{i}"),
                6_000 + i as i64,
            );
        }
        assert_eq!(
            store.consume_at(&first, 1, None, key, ModoIngesta::Upsert, "h0", 6_050),
            Err(McpConfirmationError::Invalido)
        );
    }

    #[test]
    fn confirmation_store_concurrencia_consume_una_sola_vez() {
        let store = McpConfirmationStore::new(900);
        let key = "33333333-3333-4333-8333-333333333333";
        let (tok, _) = store.issue_at(1, None, key, ModoIngesta::CrearSolo, "h-conc", 10_000);

        let s1 = store.clone();
        let s2 = store.clone();
        let t1 = tok.clone();
        let t2 = tok.clone();

        let h1 = std::thread::spawn(move || {
            s1.consume_at(&t1, 1, None, key, ModoIngesta::CrearSolo, "h-conc", 10_010)
        });
        let h2 = std::thread::spawn(move || {
            s2.consume_at(&t2, 1, None, key, ModoIngesta::CrearSolo, "h-conc", 10_010)
        });

        let r1 = h1.join().unwrap();
        let r2 = h2.join().unwrap();
        let oks = [&r1, &r2].into_iter().filter(|r| r.is_ok()).count();
        let consumed = [&r1, &r2]
            .into_iter()
            .filter(|r| matches!(r, Err(McpConfirmationError::Consumido)))
            .count();
        assert_eq!(oks, 1);
        assert_eq!(consumed, 1);
    }
}
