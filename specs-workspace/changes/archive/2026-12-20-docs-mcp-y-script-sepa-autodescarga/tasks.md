# Tareas: `docs-mcp-y-script-sepa-autodescarga`

- **Change ID:** `docs-mcp-y-script-sepa-autodescarga`
- **Risk Tier:** `Tier 2`

## Tareas de Implementación y Verificación

- [x] **T1 — Documentación operativa MCP (`docs/mcp.md` y `README.md`)**
  - Crear `docs/mcp.md` en `es-AR` cubriendo:
    - Arquitectura `Streamable HTTP` en `POST /mcp` (`GET /mcp` → `405 Allow: POST`).
    - Autenticación `ADMIN` (`Authorization: Bearer <token>` o cookie `erp_session`) y creación/revocación con `erp-mini token`.
    - Variable `ERP_MCP_CONFIRM_TTL_SECS` (default `900`).
    - Las 5 herramientas (`ingesta_esquema`, `catalogo_consultar`, `ingesta_simular`, `ingesta_confirmar`, `ingesta_consultar_lote`).
    - Flujo obligatorio en 2 pasos (`simular` → `confirmar`), idempotencia (`idempotency_key` UUIDv4), errores típicos y plantilla `.mcp.json` sin secretos.
  - Enlazar `docs/mcp.md` desde `README.md` y documentar la ruta versionada `scripts/sepa/`.
  - **Verify:** `Test-Path docs/mcp.md; Select-String -Path docs/mcp.md -Pattern "ingesta_esquema","catalogo_consultar","ingesta_simular","ingesta_confirmar","ingesta_consultar_lote","ERP_MCP_CONFIRM_TTL_SECS"`

- [x] **T2 — Versionado del script SEPA en `scripts/sepa/`**
  - Copiar y adaptar el motor local a `scripts/sepa/sepa_importer.py` (Python `>= 3.9`, solo biblioteca estándar), preservando `ROUND_HALF_UP`, normalización no-ASCII `es-AR`, idempotencia y soporte `rest`/`mcp`.
  - Crear `scripts/sepa/sepa-import.sh` (bash) y `scripts/sepa/sepa-import.ps1` (PowerShell) apuntando a `scripts/sepa/sepa_importer.py` y usando `.sepa-import/config.json` como config local por defecto (ignorada en Git).
  - Crear `scripts/sepa/config.example.json` con `"token": ""` sin secretos.
  - Verificar que `.gitignore` siga excluyendo `/.sepa-import/`, `/*.zip`, `.mcp.json` y `.env`.
  - Asegurar que ningún log ni archivo de error `failed_batch_*.json` imprima o persista el API token.
  - **Verify:** `git check-ignore -q .sepa-import/config.json; git check-ignore -q test.zip; git check-ignore -q .mcp.json; Test-Path scripts/sepa/sepa_importer.py,scripts/sepa/sepa-import.sh,scripts/sepa/sepa-import.ps1,scripts/sepa/config.example.json`

- [x] **T3 — Autodescarga atómica del último ZIP SEPA y fallback explícito**
  - Implementar en `scripts/sepa/sepa_importer.py` el descubrimiento del último recurso `.zip` desde `https://datos.produccion.gob.ar/dataset/sepa-precios` vía API CKAN (`package_show?id=sepa-precios`), con fallback a parsing HTML de enlaces `.zip`.
  - Descargar por streaming hacia un archivo temporal `.part`, validar tamaño `> 0` y `zipfile.is_zipfile()`, y reemplazar el destino atómicamente con `os.replace`.
  - Ante error de red, timeout, HTTP `>= 400`, cambio de estructura o archivo corrupto: borrar `.part`, no sobrescribir un ZIP válido previo y salir con código `!= 0` indicando `--zip <ruta-local>` (o usar un ZIP local solo cuando se pase `--fallback-local`).
  - Exponer flags `--auto-download`, `--download-dir`, `--dataset-url`, `--fallback-local` y `--download-timeout` en CLI y wrappers.
  - **Verify:** `python -m py_compile scripts/sepa/sepa_importer.py`

- [x] **T4 — Tests unitarios offline deterministas (Python)**
  - Crear `tests/sepa/test_sepa_importer.py` (`unittest`, solo stdlib + servidor HTTP local efímero) cubriendo:
    1. Descubrimiento CKAN válido y descarga atómica sin dejar `.part`.
    2. Fallback a parsing HTML cuando cambia/falla el JSON CKAN.
    3. Rechazo de ZIP corrupto sin sobrescribir un ZIP previo válido.
    4. Falla explícita ante HTTP `503` / timeout con código `!= 0` y mensaje que mencione `--zip`.
    5. Normalización no-ASCII `es-AR` (`Ñ`, `Á`, `É`) en marcas/texto y ausencia de fuga del token Bearer en salida/errores.
  - **Verify:** `python -m unittest discover -s tests/sepa -v`

- [x] **T5 — Step definitions BDD (`tests/steps/`) y compuertas Unchained**
  - Implementar los pasos BDD en `tests/steps/docs_sepa_steps.rs` (registrado en `tests/steps/mod.rs`) para `docs-mcp-y-script-sepa-autodescarga.feature`, ejecutando el harness `cucumber-rs` (`tests/bdd.rs`) sin dependencias de internet.
  - Ejecutar compuertas del repositorio: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `npx unchained check-invariants` y `npx unchained lint specs-workspace/changes/docs-mcp-y-script-sepa-autodescarga --corpus`.
  - **Verify:** `cargo clippy --all-targets -- -D warnings; cargo test; npx unchained check-invariants`

## Must-Be-True

- `docs/mcp.md` documenta exactamente las 5 herramientas MCP reales (`ingesta_esquema`, `catalogo_consultar`, `ingesta_simular`, `ingesta_confirmar`, `ingesta_consultar_lote`), autenticación `ADMIN`, `ERP_MCP_CONFIRM_TTL_SECS` y flujo en 2 pasos sin secretos reales.
- `scripts/sepa/` contiene únicamente código y plantilla sin secretos (`sepa_importer.py`, `sepa-import.sh`, `sepa-import.ps1`, `config.example.json`), mientras `.gitignore` sigue bloqueando `/.sepa-import/`, `/*.zip`, `.mcp.json` y `.env`.
- La autodescarga SEPA escribe primero en `.part`, valida `zipfile.is_zipfile()` y tamaño `> 0`, y usa `os.replace` sin dejar archivos temporales ni pisar un ZIP previo válido ante error.
- Ante HTTP `503`, timeout o cambio de formato remoto, el script termina con código distinto de cero e instruye usar `--zip <ruta-local>` (sin degradar silenciosamente).
- La normalización de texto/marcas preserva consistencia con casos no-ASCII `es-AR` (`Ñ`, `Á`, `É`) y nunca expone el API token en stdout, stderr ni JSON de fallo.
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, `python -m unittest discover -s tests/sepa -v` y `npx unchained check-invariants` pasan en verde.
