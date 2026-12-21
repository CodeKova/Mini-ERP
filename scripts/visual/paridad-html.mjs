#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright-core";

const MAIN_STITCH_FALLBACK =
  "c:\\Users\\codek\\Documents\\Dev\\Mini-ERP\\stitch_professional_erp_frontend_interface";

function resolveRefPath(rawRef) {
  if (fs.existsSync(rawRef)) return path.resolve(rawRef);

  const normalized = rawRef.replace(/\\/g, "/");
  const marker = "stitch_professional_erp_frontend_interface/";
  const idx = normalized.indexOf(marker);
  if (idx !== -1) {
    const rel = normalized.slice(idx + marker.length);
    const candidate = path.join(MAIN_STITCH_FALLBACK, rel);
    if (fs.existsSync(candidate)) {
      console.log(`[paridad-html] Fallback Stitch -> ${candidate}`);
      return candidate;
    }
  }

  const directFallback = path.join(MAIN_STITCH_FALLBACK, rawRef);
  if (fs.existsSync(directFallback)) {
    console.log(`[paridad-html] Fallback Stitch -> ${directFallback}`);
    return directFallback;
  }

  throw new Error(`No se encontró archivo de referencia: ${rawRef}`);
}

function parseArgs(argv) {
  const args = {
    ref: null,
    url: null,
    out: null,
    anon: false,
    user: process.env.ERP_VISUAL_USER || "admin",
    pass: process.env.ERP_VISUAL_PASS || "Paridad-Visual-1920",
    waitMs: 1200,
  };

  for (let i = 2; i < argv.length; i++) {
    const k = argv[i];
    if (k === "--ref") args.ref = argv[++i];
    else if (k === "--url") args.url = argv[++i];
    else if (k === "--out") args.out = argv[++i];
    else if (k === "--anon") args.anon = true;
    else if (k === "--user") args.user = argv[++i];
    else if (k === "--pass") args.pass = argv[++i];
    else if (k === "--wait-ms") args.waitMs = Number(argv[++i]);
    else if (k === "--help" || k === "-h") {
      console.log(
        "Uso: node scripts/visual/paridad-html.mjs --ref <code.html> --url http://127.0.0.1:3101/login [--anon] --out <json>"
      );
      process.exit(0);
    }
  }

  if (!args.ref || !args.url || !args.out) {
    console.error("Error: --ref, --url y --out son obligatorios.");
    process.exit(1);
  }
  return args;
}

function normalizeText(text) {
  return String(text || "")
    .replace(/\s+/g, " ")
    .trim();
}

async function extractStructuralTexts(page) {
  return page.evaluate(() => {
    const selector = "h1,h2,h3,th,label,button,nav a";
    const nodes = Array.from(document.querySelectorAll(selector));
    const items = [];
    const seen = new Set();

    for (const node of nodes) {
      const clone = node.cloneNode(true);
      clone
        .querySelectorAll(".material-symbols-outlined, .material-symbols-rounded, .material-symbols-sharp, .material-icons, svg, kbd")
        .forEach((el) => el.remove());
      const text = (clone.innerText || clone.textContent || "")
        .replace(/\s+/g, " ")
        .trim();
      if (!text || text.length < 2) continue;
      const key = text.toLowerCase();
      if (seen.has(key)) continue;
      seen.add(key);
      items.push(text);
    }

    return items;
  });
}

async function main() {
  const args = parseArgs(process.argv);
  const refPath = resolveRefPath(args.ref);
  const outPath = path.resolve(args.out);
  fs.mkdirSync(path.dirname(outPath), { recursive: true });

  const browser = await chromium.launch({
    channel: "msedge",
    headless: true,
  });

  try {
    const context = await browser.newContext({
      viewport: { width: 1920, height: 1080 },
      deviceScaleFactor: 1,
      colorScheme: "dark",
    });

    const refPage = await context.newPage();
    await refPage.goto(pathToFileURL(refPath).href, { waitUntil: "load", timeout: 20000 });
    await refPage.waitForTimeout(300);
    const refTexts = await extractStructuralTexts(refPage);
    await refPage.close();

    const actPage = await context.newPage();
    const targetUrl = new URL(args.url);
    if (!args.anon) {
      await actPage.goto(`${targetUrl.origin}/login`, { waitUntil: "load", timeout: 20000 });
      await actPage.fill("#username", args.user);
      await actPage.fill("#password", args.pass);
      await Promise.all([
        actPage.waitForURL((u) => !u.pathname.startsWith("/login"), { timeout: 15000 }).catch(() => {}),
        actPage.click("button[type='submit']"),
      ]);
      await actPage.waitForTimeout(600);
    }

    await actPage.goto(args.url, { waitUntil: "load", timeout: 20000 });
    await actPage.waitForTimeout(args.waitMs);

    const bodyText = await actPage.evaluate(() =>
      (document.body.innerText || "").replace(/\s+/g, " ").trim().toLowerCase()
    );
    const actTexts = await extractStructuralTexts(actPage);
    await actPage.close();

    const presentes = [];
    const faltantes = [];

    for (const raw of refTexts) {
      const clean = normalizeText(raw);
      const needle = clean.toLowerCase();
      if (bodyText.includes(needle)) {
        presentes.push(clean);
      } else {
        faltantes.push(clean);
      }
    }

    const total = refTexts.length;
    const coberturaPct = total === 0 ? 100 : Math.round((presentes.length / total) * 1000) / 10;

    const result = {
      referencia: refPath,
      url: args.url,
      anon: args.anon,
      total,
      presentes_count: presentes.length,
      faltantes_count: faltantes.length,
      cobertura_pct: coberturaPct,
      presentes,
      faltantes,
      actual_structural_texts: actTexts,
      generated_at: new Date().toISOString(),
    };

    fs.writeFileSync(outPath, JSON.stringify(result, null, 2) + "\n", "utf8");
    console.log(
      `[paridad-html] ${presentes.length}/${total} (${coberturaPct}%) -> ${outPath}`
    );
    if (faltantes.length > 0) {
      console.log(`[paridad-html] Faltantes (${faltantes.length}): ${faltantes.join(" | ")}`);
    }
  } finally {
    await browser.close();
  }
}

main().catch((err) => {
  console.error("[paridad-html] ERROR:", err.message || err);
  process.exit(1);
});
