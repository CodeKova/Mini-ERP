# Propuesta: Documentación operativa MCP y script SEPA versionado con autodescarga (`docs-mcp-y-script-sepa-autodescarga`)

- **Change ID:** `docs-mcp-y-script-sepa-autodescarga`
- **Risk Tier:** `Tier 2` (Interno — tooling operativo y documentación; sin cambios en `src/`, `migrations/`, invariantes monetarias ni `source_of_truth.md`)
- **Horizonte:** `now` (promovido desde `next` `[V4-06]`)

## Why

El repositorio ya expone un servidor MCP (`mcp-carga-agentica-datasets`) y una API de ingesta por lotes (`api-ingesta-datos`), pero no cuenta con una guía operativa dedicada (`docs/mcp.md`). Además, el script de ingesta de precios SEPA hoy reside únicamente en archivos locales ignorados por `.gitignore` (`/sepa-import.sh` y `/.sepa-import/sepa_importer.py`) y exige descargar el archivo `.zip` manualmente desde `datos.produccion.gob.ar`.

## What Changes

1. **Documentación operativa MCP (`docs/mcp.md` + enlace en `README.md`):**
   - Guía práctica en `es-AR` fiel al contrato real: transporte Streamable HTTP (`POST /mcp`), autenticación `ADMIN` (`Bearer` token / cookie), `ERP_MCP_CONFIRM_TTL_SECS`, las 5 herramientas (`ingesta_esquema`, `catalogo_consultar`, `ingesta_simular`, `ingesta_confirmar`, `ingesta_consultar_lote`), flujo obligatorio en dos pasos (`simular` → `confirmar`), manejo de errores/idempotencia y plantilla `.mcp.json` sin secretos.
2. **Script SEPA versionado (`scripts/sepa/`):**
   - Versionar `scripts/sepa/sepa_importer.py` (Python `>= 3.9`, solo biblioteca estándar), wrappers `scripts/sepa/sepa-import.sh` (bash) y `scripts/sepa/sepa-import.ps1` (PowerShell), y `scripts/sepa/config.example.json` sin token.
   - Mantener `.gitignore` excluyendo `/.sepa-import/`, `/*.zip`, `.mcp.json` y `.env`.
3. **Autodescarga del último ZIP SEPA:**
   - Opción `--auto-download` (y fallback `--fallback-local`) que consulta el endpoint público CKAN `package_show?id=sepa-precios` (con fallback a parsing HTML de enlaces `.zip`), descarga por streaming a `.part`, valida integridad mínima (`zipfile.is_zipfile()` y tamaño `> 0`) y renombra atómicamente (`os.replace`).
   - Si el sitio remoto no responde, vence el timeout o cambia su estructura, el script aborta de forma explícita con código de salida distinto de cero indicando usar `--zip <ruta-local>`.
4. **Tests offline deterministas:**
   - Suite `tests/sepa/test_sepa_importer.py` (`unittest`) con servidor HTTP local efímero para cubrir descubrimiento CKAN, fallback HTML, descarga atómica, rechazo de ZIP corrupto, error explícito ante caída `503`/timeout, normalización no-ASCII `es-AR` (`Ñ`, `Á`, `É`) y ausencia de fuga de tokens en logs/errores.
   - Escenarios BDD en `tests/steps/` que verifican la presencia, estructura y limpieza de secretos de `docs/mcp.md` y `scripts/sepa/`.

## Non-goals

- Modificar `src/`, `migrations/`, `source_of_truth.md` o `.unchained/invariants.yaml`.
- Reescribir el importador SEPA en Rust o agregar dependencias externas de Python (`pip`).
- Descargar el ZIP real (~340 MB) durante `cargo test` o en CI.
- Commitear tokens, archivos `.zip`, cachés SQLite o `.mcp.json`.

## Falsified by

- Un archivo en `scripts/sepa/` o `docs/mcp.md` contiene un token real o `config.json` deja de estar ignorado en `.gitignore`.
- Ante un fallo `503`, timeout o ZIP corrupto en la autodescarga, el script termina con código `0`, deja archivos `.part` corruptos o reemplaza un ZIP local válido.
- `docs/mcp.md` omite alguna de las 5 herramientas MCP, el flujo en 2 pasos o contradice `specs-workspace/specs/mcp-carga-agentica-datasets.feature`.

## Open Questions

- `OQ-V4-06`: **Resuelto (`Opción A`, 2026-12-20)** en `specs-workspace/roadmap.md`. Owner: Tech Lead. Trigger: Cerrado previo a `/spec-propose`.
