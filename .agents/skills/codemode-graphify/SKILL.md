---
name: codemode-graphify
description: Mandatory graph-first query workflow via codemode (execute_code) and the Graphify knowledge graph to investigate architecture, module relationships, and batch read/edit (>= 3 files) in Mini-ERP.
---

# codemode + graphify

One script. Zero sequential MCP turns. Filter in memory. Print `<= 120` lines.

## 1. Invoke (`codemode` Lazy MCP)

Call via MCP tool invocation:
`call_mcp_tool(ServerName="codemode", ToolName="execute_code", Arguments={ code, typescript: true })`

Never assume `execute_code` is unavailable when omitted from the eager tool list; `codemode` tools are often lazy-loaded.

## 2. Proxy Endpoints (`http://localhost:3001`)

- `GET http://localhost:3001/mcp/servers` -> `string[]` (lists servers from `.mcp.json` across `codemode-config.json` `configDirectories`).
- `GET http://localhost:3001/mcp/<server>/tools` -> `{ tools: Tool[] }` (unwrap `raw.tools ?? raw`).
- `POST http://localhost:3001/mcp/call` -> body `{ server, tool, args }`, returns `{ content: [{ type: "text", text }], isError }`.

**Mini-ERP server resolution**:
Check `GET /mcp/servers` for `"graphify-mini-erp"` first (multi-repo disambiguation), then fall back to `"graphify"` (single active repo).

Proxy runs Deno (`30s` timeout) with `--allow-net --allow-read` and `--allow-write` scoped to directories permitted in `codemode-mcp`.

## 3. Graphify MCP Tools (`*` = required)

- `graph_stats()` — node/edge/community counts and confidence split (`EXTRACTED` / `INFERRED` / `AMBIGUOUS`).
- `god_nodes(top_n)` — highest-degree core abstractions.
- `query_graph(question*, mode, depth, token_budget)` — `mode`: `"bfs"` (broad) or `"dfs"` (trace), `depth` (default `2`), `token_budget` (e.g. `1200`).
- `get_node(label*)` — full node details (`source_file`, location, attributes) by label or ID.
- `get_neighbors(label*, relation_filter)` — direct neighbors + edge types/confidence.
- `get_community(community_id*)` — all nodes in a detected cluster.
- `shortest_path(source*, target*, max_hops)` — shortest relationship chain between two concepts.

## 4. Execution Rules

1. **Pre-flight**: verify `/mcp/servers` contains `"graphify-mini-erp"` (or `"graphify"`) and `graph_stats` succeeds (`isError: false`). If proxy or Graphify is down, report the exact error first (never silently degrade), then use CLI fallback (`graphify query "<q>"`, `graphify path "<A>" "<B>"`, `graphify explain "<X>"`).
2. **Graph-first**: query Graphify (`god_nodes`, `query_graph`, `get_neighbors`, `shortest_path`) or inspect `graphify-out/GRAPH_REPORT.md` / `graphify-out/wiki/index.md` before broad file scans.
3. **Single-script chain**: combine dependent Graphify calls + `Deno.readTextFile` / `Deno.readDir` (`>= 3` files) inside one `execute_code` script using `Promise.all`. Reserve native `read_file` / `edit_file` / `write_file` for 1–2 known files.
4. **Output cap (`<= 120` lines)**: filter and summarize in memory (paths, line numbers, signatures, digests). Never dump raw JSON, full source files, or `graphify-out/graph.json`.
5. **Atomic batch write (`>= 3` files)**:
   - Stay strictly inside workspace root (never write `.git/` or outside root).
   - Respect `.unchained/.apply-lock.json` and `locked_paths_during_apply` (never batch-write locked spec, test, or governance paths during `/spec-apply`).
   - Read and validate **every** target anchor/invariant in memory **before** calling `Deno.writeTextFile` or `Deno.mkdir`.
   - If Deno lacks `--allow-write` for the active workspace (permission error), fall back cleanly to native `edit_file` / `write_file`.
6. **Refresh after edits**: run `graphify update .` after code changes (AST-only, zero LLM cost). Use `/graphify --update` when new docs/architecture artifacts need semantic extraction.

## 5. Starter Recon Script (`typescript: true`)

```ts
const BASE = "http://localhost:3001";
const ROOT = "C:/Users/codek/Documents/Dev/Mini-ERP";
const SLUG = ROOT.split("/").filter(Boolean).pop()?.toLowerCase() ?? "";

const servers: string[] = await (await fetch(`${BASE}/mcp/servers`)).json();
const SERVER =
  servers.find((s) => s.toLowerCase() === `graphify-${SLUG}`) ??
  servers.find((s) => s === "graphify");
if (!SERVER) {
  throw new Error(`No graphify server in /mcp/servers (found: ${JSON.stringify(servers)})`);
}

async function graphify(tool: string, args: Record<string, unknown> = {}): Promise<string> {
  const res = await fetch(`${BASE}/mcp/call`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ server: SERVER, tool, args }),
  });
  const data = await res.json();
  if (!res.ok || data.isError) throw new Error(`${SERVER}.${tool}: ${JSON.stringify(data)}`);
  return (data.content ?? []).map((c: { text?: string }) => c.text ?? "").join("\n");
}

// 1. Warm-up sequential call (avoids concurrent cold-spawn race in getOrCreateMcpClient)
const stats = await graphify("graph_stats");

// 2. Parallel graph recon
const [gods, hits] = await Promise.all([
  graphify("god_nodes", { top_n: 10 }),
  graphify("query_graph", { question: "<topic>", mode: "bfs", depth: 2, token_budget: 1200 }),
]);

// 2. Batch read + filter in memory (>= 3 files)
const files = ["src/main.rs", "src/lib.rs", "src/config.rs"];
const sigRe = /^\s*(pub(\([^)]+\))?\s+)?(async\s+)?(fn|struct|enum|trait|impl|mod)\s+[^\n{;]+/gm;
const digests = await Promise.all(
  files.map(async (rel) => {
    const txt = await Deno.readTextFile(`${ROOT}/${rel}`);
    const matches = (txt.match(sigRe) ?? []).slice(0, 8).map((s) => s.trim());
    return `${rel} (${txt.split("\n").length}L): ${matches.join(" | ")}`;
  }),
);

console.log(`server=${SERVER} all=${JSON.stringify(servers)}`);
console.log(stats.trim());
console.log("--- god_nodes ---\n" + gods.split("\n").slice(0, 15).join("\n"));
console.log("--- query_graph ---\n" + hits.split("\n").slice(0, 35).join("\n"));
console.log("--- files ---\n" + digests.join("\n"));
```

## 6. Atomic Batch Write Pattern (`>= 3` files)

```ts
const ROOT = "C:/Users/codek/Documents/Dev/Mini-ERP";
const edits: Array<{ rel: string; find: string; replace: string }> = [
  { rel: "src/a.rs", find: "oldA", replace: "newA" },
  { rel: "src/b.rs", find: "oldB", replace: "newB" },
  { rel: "src/c.rs", find: "oldC", replace: "newC" },
];

// Phase 1: pre-validate ALL targets in memory (zero partial writes)
const staged = await Promise.all(
  edits.map(async ({ rel, find, replace }) => {
    if (rel.startsWith("..") || rel.includes("/../") || rel.startsWith(".git/")) {
      throw new Error(`Unsafe path: ${rel}`);
    }
    const full = `${ROOT}/${rel}`;
    const src = await Deno.readTextFile(full);
    if (!src.includes(find)) throw new Error(`Missing anchor in ${rel}`);
    return { rel, full, next: src.replace(find, replace) };
  }),
);

// Phase 2: commit atomically after all validations pass
for (const { rel, full, next } of staged) {
  await Deno.writeTextFile(full, next);
  console.log(`${rel} -> updated (${next.length} chars)`);
}
```

## 7. Validation Checklist

- Pre-flight resolves `SERVER` from `GET /mcp/servers` and `graph_stats` returns `isError: false`.
- Unknown tool arguments? Fetch `GET /mcp/${SERVER}/tools` inside the same script; never guess parameter names.
- Output stays `<= 120` lines with zero raw file or JSON dumps.
