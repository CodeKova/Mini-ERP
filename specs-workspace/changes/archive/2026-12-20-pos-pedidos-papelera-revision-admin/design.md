# Diseño Técnico: Papelera de Pedidos POS con Revisión de Admin

- **Change ID:** `pos-pedidos-papelera-revision-admin`
- **Risk Tier:** `Tier 3`
- **Invariantes preservadas:** `INV-DB-01`, `INV-DB-02`, `INV-DB-03`, `INV-MONEY-01`, `INV-MONEY-02`, `INV-SEC-01`

## 1. Decisiones de Entrevista (`--fully-autonomous`, Opción A)

| # | Decisión | Opción elegida | Justificación |
| :--- | :--- | :--- | :--- |
| 1 | Estados enviables a papelera | `A`: `PENDIENTE` y `EN_PROCESO` (con validación de lock/TTL 10 min) | Preserva inmutabilidad de `COBRADO` y evita fricción de exigir liberación previa manual. |
| 2 | Motivo al descartar | `A`: obligatorio (`trim`, `3..=240` chars, texto libre con soporte Unicode `es-AR`) | Trazabilidad real sin crear tabla maestra de motivos innecesaria (Lean). |
| 3 | Acciones de `ADMIN` | `A`: auditar, marcar como `REVISADO` (nota opcional) y `RESTAURADO` a `PENDIENTE` | Permite recuperar errores operativos con pista completa en `admin_auditoria` y sin borrado físico. |
| 4 | Estrategia de migración SQLite | `A`: aditiva (`ALTER TABLE` + nueva tabla `pedidos_papelera`) | Evita recrear `pedidos` (con FKs activas desde `pedido_items` y `ventas`); 100% compatible con `pedidos-pos-a-caja.feature`. |
| 5 | Control de acceso RBAC | `A`: `CAJA`/`ADMIN` envían a papelera; solo `ADMIN` ve bandeja, revisa y restaura | Cumple `INV-SEC-01` sin exponer auditoría interna de terceros a operadores `CAJA`. |

## 2. Modelo de Datos (`migrations/0014_pedidos_papelera_auditoria.sql`)

```sql
ALTER TABLE pedidos
    ADD COLUMN en_papelera INTEGER NOT NULL DEFAULT 0
    CHECK (en_papelera IN (0, 1));

CREATE TABLE IF NOT EXISTS pedidos_papelera (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    pedido_id INTEGER NOT NULL REFERENCES pedidos(id),
    estado_anterior TEXT NOT NULL CHECK (estado_anterior IN ('PENDIENTE', 'EN_PROCESO')),
    motivo TEXT NOT NULL,
    enviado_por_id INTEGER NOT NULL REFERENCES usuarios(id),
    terminal_lock_id TEXT,
    enviado_ts INTEGER NOT NULL,
    estado_revision TEXT NOT NULL DEFAULT 'PENDIENTE_REVISION'
        CHECK (estado_revision IN ('PENDIENTE_REVISION', 'REVISADO', 'RESTAURADO')),
    revisado_por_id INTEGER REFERENCES usuarios(id),
    revisado_ts INTEGER,
    nota_revision TEXT
);

CREATE INDEX IF NOT EXISTS idx_pedidos_papelera_estado_ts
    ON pedidos_papelera(estado_revision, enviado_ts DESC, id DESC);

CREATE INDEX IF NOT EXISTS idx_pedidos_papelera_pedido_id
    ON pedidos_papelera(pedido_id, id DESC);
```

### Semántica de Transiciones

1. **Enviar a papelera (`PENDIENTE` / `EN_PROCESO` → `CANCELADO` + `en_papelera = 1`):**
   - Dentro de un `SAVEPOINT` en el escritor único serializado (`INV-DB-02`):
   - Valida `motivo.trim().chars().count()` en `3..=240`.
   - Si el pedido es `COBRADO` o ya está `CANCELADO` / `en_papelera = 1`: `409 Conflict`.
   - Si el pedido es `EN_PROCESO`: exige que `terminal_lock_id` coincida con el titular del bloqueo **o** que hayan transcurrido `>= LOCK_TTL_SECS` (`600 s`).
   - Actualiza `pedidos`: `estado = 'CANCELADO'`, `en_papelera = 1`, `terminal_lock_id = NULL`, `locked_at = NULL`.
   - Inserta fila en `pedidos_papelera` con `estado_anterior`, `motivo` (normalizado con `trim`), `enviado_por_id`, `terminal_lock_id` (si existía), `enviado_ts`, `estado_revision = 'PENDIENTE_REVISION'`.
   - No toca `productos.stock_mili`, `stock_movimientos`, `ventas` ni `caja_movimientos`.
2. **Marcar como revisado (`PENDIENTE_REVISION` → `REVISADO`):**
   - Solo `ADMIN` (`RequireAdmin`).
   - Si ya está `REVISADO` o `RESTAURADO`: `409 Conflict`.
   - Actualiza `pedidos_papelera` (`estado_revision = 'REVISADO'`, `revisado_por_id`, `revisado_ts`, `nota_revision`).
   - Inserta en `admin_auditoria` (`accion = 'PEDIDO_PAPELERA_REVISADO'`, `objetivo_tipo = 'pedido'`, `objetivo_id = pedido_id.to_string()`, `detalle = nota_revision_o_motivo`).
3. **Restaurar a cola (`PENDIENTE_REVISION` | `REVISADO` → `RESTAURADO`):**
   - Solo `ADMIN` (`RequireAdmin`).
   - Si ya está `RESTAURADO`: `409 Conflict`.
   - Verifica dentro del mismo `SAVEPOINT` que el pedido siga con `estado = 'CANCELADO'` y `en_papelera = 1`.
   - Actualiza `pedidos`: `estado = 'PENDIENTE'`, `en_papelera = 0`, `terminal_lock_id = NULL`, `locked_at = NULL`.
   - Actualiza `pedidos_papelera`: `estado_revision = 'RESTAURADO'`, `revisado_por_id`, `revisado_ts`, `nota_revision`.
   - Inserta en `admin_auditoria` (`accion = 'PEDIDO_PAPELERA_RESTAURADO'`, `objetivo_tipo = 'pedido'`, `objetivo_id = pedido_id.to_string()`, `detalle = nota_revision_o_motivo`).
   - Emite evento SSE `TipoEventoPedido::Liberado` / nuevo estado `PENDIENTE` para que las pantallas de Caja se refresquen.

### Búsqueda Case-Insensitive No-ASCII (`es-AR`) y Plan de Consulta

- Para filtrar la bandeja de papelera por motivo u operador con caracteres `es-AR` (`Ñ`, `Á`, `É`, `Ó`, `Ú`), el filtrado usa comparación Unicode normalizada (`to_lowercase()` en Rust o normalización sin depender únicamente de `LOWER()` ASCII de SQLite) sobre la página acotada devuelta por el índice `idx_pedidos_papelera_estado_ts` (evitando falsos negativos con `Ñ`/`ñ` o `Á`/`á`).
- En verificación se comprobará `EXPLAIN QUERY PLAN` sobre la consulta de bandeja ordenada por `estado_revision, enviado_ts DESC, id DESC` confirmando uso del índice `idx_pedidos_papelera_estado_ts` (`USING INDEX`) sin `TEMP B-TREE FOR ORDER BY`.

## 3. Contratos HTTP / HTML / HTMX

| Método y Ruta | Auth | Request | Respuesta |
| :--- | :--- | :--- | :--- |
| `POST /pos/pedidos/{id}/papelera` | `RequirePos` | `{ motivo, terminal_lock_id? }` | `200 OK` (`PedidoPapeleraRegistro`) / `409` / `422` |
| `POST /caja/pedidos/{id}/papelera` | `RequireCaja` | `{ motivo, terminal_lock_id? }` | `200 OK` (`PedidoPapeleraRegistro`) / `409` / `422` |
| `GET /admin/pedidos-papelera` | `RequireAdmin` | Query `?estado=PENDIENTE_REVISION\|REVISADO\|RESTAURADO\|TODOS&q=` | HTML Blueprint completo o fragmento HTMX (tabla `#papelera-tabla`) / `403` para `CAJA` |
| `POST /admin/pedidos-papelera/{id}/revisar` | `RequireAdmin` | `{ nota_revision? }` (JSON o Form) | `200 OK` (JSON o fragmento HTMX) / `409` / `403` |
| `POST /admin/pedidos-papelera/{id}/restaurar` | `RequireAdmin` | `{ nota_revision? }` (JSON o Form) | `200 OK` (JSON o fragmento HTMX) / `409` / `403` |

## 4. UI / UX (Blueprint Técnico + Modern Web Guidance)

- En `templates/partials/shell.html` (sección `Administración`, solo `ADMIN`): enlace `Papelera POS` → `/admin/pedidos-papelera` (`active_nav == "pedidos_papelera"`).
- Nueva plantilla `templates/admin/pedidos_papelera.html` usando `<search>`, tabla responsiva, `tabular-nums`, badges semánticos de estado (`Pendiente`, `Revisado`, `Restaurado`) y `<dialog>` nativo para confirmar restauración o agregar nota de revisión.
- En `static/pedidos-pos.js`: acción "Enviar a papelera" en cola de pedidos con modal/prompt de motivo obligatorio (`3..=240` chars) y anuncio en `aria-live`.

## 5. Impacto en `source_of_truth.md`

- Ninguno requerido: no altera invariantes de dominio, stack tecnológico, ni reglas de `Arqueo Ciego` / `Ledger` / `RBAC`.
