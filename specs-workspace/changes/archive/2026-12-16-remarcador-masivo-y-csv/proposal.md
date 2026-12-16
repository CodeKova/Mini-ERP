# Propuesta: `remarcador-masivo-y-csv`

> **Tier de riesgo:** Tier 2 — Internal / Operational Flow (categorización Rubro/Marca, remarcador masivo porcentual con vista previa/auditoría e importación/exportación CSV de catálogo y puente contable).

## Why

El comercio necesita organizar el catálogo por Rubro y Marca, actualizar precios masivamente ante cambios inflacionarios sin errores ni dobles aplicaciones, e intercambiar planillas CSV tanto para carga/actualización de catálogo como para el estudio contable. Hoy la tabla `categorias` no tiene lógica productiva, `productos` admite una sola categoría y no existen rutas ni servicios de remarcación o CSV.

## What Changes

- **Migración `0007_remarcador_y_categorias.sql` (`src/db/migrations.rs`):** Agrega `productos.marca_id` (`categoria_id` queda como Rubro) con triggers que validan `tipo = 'RUBRO'` / `'MARCA'` e impiden borrar categorías en uso; crea `remarcaciones` y `remarcacion_items` *append-only* inmutables.
- **Dependencias (`Cargo.toml`):** Incorpora `csv = "1"` y feature `multipart` en `axum`.
- **Dominio (`src/domain/money.rs`, `catalogo.rs`, `remarcador.rs`, `csv_bridge.rs`):** Aritmética exacta con `rust_decimal` y redondeo Half-Up a centena (`aplicar_remarcacion_bp_half_up`), rango `-5000..=30000` Basis Points (excluyendo `0`), parseo decimal sin `f32`/`f64`, auto-detección `,`/`;`, UTF-8 BOM y sanitización anti-*CSV Formula Injection*.
- **Repositorios (`src/db/catalogo_repo.rs`, `remarcador_repo.rs`, `csv_repo.rs`):** Lecturas y vista previa en `DbReader` (`query_only = ON`); confirmación atómica en `DbWriter` (`BEGIN IMMEDIATE`) con `idempotency_key` + `payload_hash`. Importación CSV todo-o-nada (upsert por código preservando `stock_mili` en existentes; stock inicial solo en altas vía `stock_movimientos`, sincronizado con `FTS5`).
- **Web SSR/HTMX (`src/web/`, `templates/admin/`):** Rutas `RequireAdmin` para categorías, remarcador y CSV (negociando `HX-Request` vs JSON/CSV descargable).

## Non-goals

- Listas de precios diferenciadas (Mostrador / Gremio / Mayorista).
- Recálculo de `costo_neto_centavos` o fórmula en cascada dentro del remarcador masivo.
- Sobrescritura de stock en productos existentes o importación parcial *best-effort* en CSV.
- Emisión fiscal directa ARCA.

## Falsified by

1. Un producto no puede asociar simultáneamente Rubro y Marca, o es posible eliminar una categoría asignada a un producto.
2. El remarcador masivo usa `f32`/`f64`, no aplica redondeo Half-Up a centena, permite `0` o porcentajes fuera de `[-50 %, +300 %]`, o duplica aumentos ante reintento con igual `idempotency_key`.
3. Una fila inválida en CSV muta parcialmente el catálogo o pisa `stock_mili` de un producto existente.
4. La exportación CSV omite BOM UTF-8, permite inyección de fórmulas (`=`, `+`, `-`, `@`) o expone endpoints administrativos a roles distintos de `ADMIN`.

## Open Questions

- ¿Requiere el estudio contable piloto desglosar alícuotas de IVA por comprobante en futuras versiones del CSV de ventas? (`owner: Producto`, `trigger: Tras primera entrega piloto del CSV v1`)
