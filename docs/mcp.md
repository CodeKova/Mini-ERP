# Guía Operativa del Servidor MCP (`erp-mini`)

Esta guía documenta cómo operar el servidor **MCP** (*Model Context Protocol*) embebido en `erp-mini serve` para la carga agéntica de maestros (`categorias`, `proveedores`, `clientes`, `productos`).

---

## 1. Arquitectura y Transporte

- **Transporte:** Streamable HTTP (`JSON-RPC 2.0`) en el único proceso servidor `erp-mini serve`.
- **Endpoint:** `POST /mcp`
  - `GET /mcp` responde `405 Method Not Allowed` con header `Allow: POST`.
  - Métodos JSON-RPC soportados: `initialize`, `ping`, `tools/list`, `tools/call` y notificaciones `notifications/*` (`202 Accepted`).
- **Versión de protocolo:** `2025-03-26` (`serverInfo.name = "erp-mini-mcp"`).
- **Límite de payload:** `2 MiB` (`413 Payload Too Large` si se supera) y hasta `1.000` filas por lote.
- **Unidades exactas (sin punto flotante):**
  - Dinero: enteros `i64` en **centavos** (`100` = `$1,00`).
  - Tasas: enteros `i64` en **Basis Points** (`2100` = `21,00%`).
  - Cantidades/stock: enteros `i64` en **mili-unidades** (`1000` = `1,000`).
  - Redondeo: **Half-Up** (`MidpointAwayFromZero`).

---

## 2. Autenticación `ADMIN` y Variables de Entorno

Todas las llamadas a `POST /mcp` exigen rol `ADMIN` mediante uno de dos mecanismos:

1. **API token revocable (recomendado para agentes y scripts):**
   ```text
   Authorization: Bearer <tu-token-admin>
   ```
2. **Cookie de sesión web:** `erp_session` emitida por `POST /login` para un usuario `ADMIN`.

Los roles operativos (`CAJA`) y tokens revocados o expirados son rechazados.

### Gestión de API tokens por CLI

```powershell
# Crear un token ADMIN (se muestra una sola vez; se almacena solo su hash SHA-256)
cargo run -- token create --username admin --nombre agente-mcp --ttl-dias 30

# Listar tokens registrados
cargo run -- token list

# Revocar un token
cargo run -- token revoke --id 1
```

También podés gestionarlos desde la vista web `GET /admin/tokens`. Ejecutar `erp-mini reset-admin` revoca automáticamente los tokens previos.

### Variables de entorno relevantes

| Variable | Por defecto | Descripción |
| :--- | :--- | :--- |
| `ERP_MCP_CONFIRM_TTL_SECS` | `900` | TTL en segundos de los tokens efímeros de confirmación (`confirmation_token`) emitidos por `ingesta_simular`. |

---

## 3. Las 5 Herramientas MCP

| Herramienta | Modo | Descripción |
| :--- | :--- | :--- |
| `ingesta_esquema` | Solo lectura | Devuelve el contrato estructurado de ingesta: entidades, campos requeridos/opcionales, reglas `upsert`, unidades enteras y límites de lote. |
| `catalogo_consultar` | Solo lectura (`query_only = ON`) | Consulta maestros existentes (`productos`, `categorias`, `proveedores`, `clientes`) con filtro `query`, `limit` (`1..100`, default `25`) y `solo_activos`. |
| `ingesta_simular` | Simulación (sin mutar SQLite) | Valida un lote (`crear_solo` o `upsert`), calcula el impacto económico (variación de precios en `Basis Points` y stock preservado) y emite un `confirmation_token` efímero de un solo uso. |
| `ingesta_confirmar` | Escritura atómica (`BEGIN IMMEDIATE`) | Aplica un lote previamente simulado exigiendo el `confirmation_token` vigente y el payload exacto. Audita la operación en `ingesta_lotes`. |
| `ingesta_consultar_lote` | Solo lectura | Consulta el resumen inmutable de auditoría de un lote por su `idempotency_key` (UUIDv4). |

---

## 4. Flujo Obligatorio en Dos Pasos (`simular` → `confirmar`)

Por política *human-in-the-loop*, **no** se permite persistir cambios sin una simulación previa aprobada:

1. **Introspección opcional:** invocar `ingesta_esquema` y `catalogo_consultar` para verificar el contrato y el estado actual del catálogo.
2. **Paso 1 — `ingesta_simular`:** enviar el lote con `idempotency_key` (UUIDv4) y `modo` (`"crear_solo"` o `"upsert"`).
   - Si hay errores de validación, responde `isError: true` con `codigo_error: "VALIDACION_LOTE"` y **no** emite `confirmation_token`.
   - Si el lote ya fue confirmado con ese `idempotency_key` y el mismo hash, devuelve `idempotente: true`.
   - Si es válido y nuevo, devuelve `impacto` (resumen, `variaciones_precio`, `max_variacion_precio_bp`, `stock_preservado_productos`), `confirmation_token` y `expira_ts`.
3. **Paso 2 — `ingesta_confirmar`:** enviar `{ "confirmation_token": "<token>", "lote": { ... } }` con el **mismo** payload simulado.
   - El `confirmation_token` es de **un solo uso**, está ligado al **usuario/admin emisor** y al **hash del payload**, y vence tras `ERP_MCP_CONFIRM_TTL_SECS` segundos.
   - Si se reintenta un lote ya confirmado con idéntico `idempotency_key` y payload, la operación es idempotente y no duplica entidades ni stock.
4. **Auditoría:** invocar `ingesta_consultar_lote` con el `idempotency_key` para inspeccionar el registro inmutable.

> **Importante en `upsert`:** el stock vigente (`stock_mili`) **nunca** se sobrescribe; `stock_inicial_mili` se ignora para productos existentes.

---

## 5. Errores Típicos

| Código / HTTP | Causa | Acción recomendada |
| :--- | :--- | :--- |
| `401 Unauthorized` / `403 Forbidden` | Token faltante, revocado, expirado o rol distinto de `ADMIN`. | Generar un API token `ADMIN` vigente con `erp-mini token create`. |
| `405 Method Not Allowed` | Petición `GET /mcp`. | Usar `POST /mcp` con JSON-RPC 2.0. |
| `413 Payload Too Large` | Lote superior a `2 MiB`. | Dividir en lotes más chicos (máximo `1.000` filas / `< 1.85 MiB`). |
| `-32700` / `-32600` / `-32601` / `-32602` | Errores de protocolo JSON-RPC (`Parse error`, `Invalid Request`, método/tool inexistente, parámetros inválidos). | Corregir el envelope JSON-RPC 2.0 o los argumentos. |
| `VALIDACION_LOTE` (`isError: true`) | Monto negativo, campo requerido faltante o formato inválido. | Revisar `structuredContent.errores`, corregir y volver a simular. |
| `CONFLICTO_LOTE` / `IDEMPOTENCY_KEY_CONFLICT` | Conflicto de integridad o reutilización de `idempotency_key` con otro payload. | Usar un nuevo UUIDv4 para lotes distintos. |
| `WRITER_BUSY_TIMEOUT` | Escritor SQLite ocupado momentáneamente. | Reintentar tras un breve backoff exponencial. |
| Token de confirmación inválido / expirado / reutilizado / alterado / autor distinto | Falla la validación *human-in-the-loop* en `ingesta_confirmar`. | Volver a ejecutar `ingesta_simular` con el mismo `ADMIN`. |

---

## 6. Plantilla `.mcp.json` (sin secretos)

Guardá tu configuración real en `.mcp.json` (ignorado por `.gitignore`) y **nunca** commitees tokens reales:

```json
{
  "mcpServers": {
    "erp-mini": {
      "type": "http",
      "url": "http://127.0.0.1:3000/mcp",
      "headers": {
        "Authorization": "Bearer ${ERP_API_TOKEN}"
      }
    }
  }
}
```

---

## 7. Ingesta Masiva SEPA

Para importar el catálogo público SEPA usando la API REST o el servidor MCP, consultá los scripts versionados en [`scripts/sepa/`](../scripts/sepa/):

- `scripts/sepa/sepa_importer.py` — Motor en Python `>= 3.9` (solo stdlib) con soporte `--transport rest|mcp`, `--auto-download` y `--fallback-local`.
- `scripts/sepa/sepa-import.sh` — Wrapper Bash (Linux/macOS/Git Bash).
- `scripts/sepa/sepa-import.ps1` — Wrapper PowerShell (Windows).
- `scripts/sepa/config.example.json` — Plantilla sin token para copiar a `.sepa-import/config.json` (ignorada en Git).
