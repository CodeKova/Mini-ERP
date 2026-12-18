---
trigger: model_decision
description: Uso obligatorio de /codemode-graphify (panorama graph-first del código primero y tool calling encadenado) al ejecutar /spec-apply o /spec-verify sobre cambios de código
---

# Uso Obligatorio de `/codemode-graphify` en `/spec-apply` y `/spec-verify`

- En toda ejecución de `/spec-apply` o `/spec-verify` que involucre cambios de código (`src/`, `tests/`, `migrations/`, `templates/`, `static/`, `Cargo.toml`), es **obligatorio** aplicar el flujo `/codemode-graphify` (`.agents/skills/codemode-graphify/SKILL.md`) mediante `call_mcp_tool(ServerName="codemode", ToolName="execute_code", ...)`.
- **1. Panorama del código primero (obligatorio antes de abrir o editar archivos):** prohibido hacer escaneos amplios de disco o lecturas secuenciales a ciegas antes de consultar Graphify. El primer paso debe ser un único script en `codemode` que construya el mapa de impacto del cambio:
  - **Pre-flight + warm-up secuencial:** verificar que `GET http://localhost:3001/mcp/servers` incluya `"graphify-mini-erp"` y llamar primero `graph_stats()` (`isError: false`) antes de lanzar llamadas paralelas.
  - **Mapa global y del área afectada (en `Promise.all`):**
    - `god_nodes(top_n)` para ubicar los ejes centrales/acoplados del proyecto.
    - `query_graph(question, mode="bfs"|"dfs", depth, token_budget)` para descubrir los módulos, funciones y tests impactados por el cambio (`bfs` para panorama amplio, `dfs` para trazar un flujo puntual).
    - `get_neighbors(label)`, `shortest_path(source, target)` y `get_community(community_id)` cuando haga falta verificar dependencias directas, caminos entre capas o límites de comunidad antes de editar.
    - Si se necesita contexto macro de comunidades, revisar `graphify-out/GRAPH_REPORT.md` en el mismo script.
- **2. Encadenamiento de lecturas y ediciones (`>= 3` archivos):** una vez identificados los archivos relevantes desde el grafo, encadenar su lectura filtrada o edición atómica en el mismo script (`Promise.all` + `Deno.readTextFile`/`Deno.writeTextFile`), imprimiendo un resumen acotado a `<= 120` líneas (sin volcar archivos enteros ni JSON crudo).
- **3. Herramientas nativas acotadas:** reservar `read_file`, `edit_file` y `write_file` para `1–2` archivos ya ubicados por el grafo o cuando Deno carezca de permiso `--allow-write`.
- **4. Respeto de bloqueos Unchained:** respetar estrictamente `.unchained/.apply-lock.json` y `locked_paths_during_apply`; nunca realizar escrituras por lote sobre specs, tests o gobernanza bloqueados durante `/spec-apply`.
- **5. Refresco del grafo:** al terminar ediciones de código en `/spec-apply` (y antes de `/spec-verify`), ejecutar `graphify update .` para mantener actualizado `graphify-out/graph.json`.
- **6. Fallback fail-loud:** si `codemode` o `graphify-mini-erp` fallan, reportar el error exacto primero (nunca degradar en silencio) y recién entonces obtener el panorama del código con la CLI (`graphify query`, `graphify path`, `graphify explain`).
