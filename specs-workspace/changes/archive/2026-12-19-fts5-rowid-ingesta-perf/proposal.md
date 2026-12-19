# Propuesta de Reconciliación (Lane 0): `fts5-rowid-ingesta-perf`

Risk Tier: Tier 2

## Contexto y Origen
Reconciliación inversa del hotfix Lane 0 aplicado en la rama `hotfix/fts5-rowid-ingesta-perf` (commit `a4aed7f6a5a81700818c3c7d6236322bc83eabbc`, trailer `needs-spec-reconcile: true`) para eliminar el *full table scan* $O(N^2)$ en los triggers de `productos_fts` durante ingestas masivas y optimizar la resolución case-insensitive de categorías.

## Alcance Reconciliado
- `migrations/0013_fts5_rowid_y_categorias_lower_idx.sql`: recreación de triggers FTS5 usando `WHERE rowid = ...`, re-backfill idempotente garantizando `rowid = producto_id` e índice funcional `idx_categorias_nombre_lower` sobre `categorias(LOWER(nombre))`.
- `src/db/migrations.rs`: registro de la migración v13 y test `migracion_0013_usa_rowid_en_fts5_e_indice_lower_en_categorias`.
- `src/db/ingesta_repo.rs`: caché por transacción `cat_cache` (`HashMap<String, (i64, String)>`) en `ejecutar_en_tx` y `resolve_or_create_categoria` preservando la validación de conflicto de tipo.
- `tests/api_ingesta_integration.rs`: test de regresión `ingesta_lotes_consecutivos_mantiene_fts5_y_rendimiento_estable`.
- `specs-workspace/specs/api-ingesta-datos.feature`: incorporación de la regla de sincronía FTS5 y resolución consistente de categorías en lotes consecutivos e índice dedicado.
