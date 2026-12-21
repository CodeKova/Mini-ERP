#!/usr/bin/env node
import fs from "node:fs";
import path from "node:path";
import { chromium } from "playwright-core";

function parseArgs(argv) {
  const args = {
    base: null,
    ruta: "/",
    out: null,
    anon: false,
    user: process.env.ERP_VISUAL_USER || "admin",
    pass: process.env.ERP_VISUAL_PASS || "Paridad-Visual-1920",
    waitMs: 1500,
    width: 1920,
    height: 1080,
  };

  for (let i = 2; i < argv.length; i++) {
    const k = argv[i];
    if (k === "--base") args.base = argv[++i];
    else if (k === "--ruta") args.ruta = argv[++i];
    else if (k === "--out") args.out = argv[++i];
    else if (k === "--anon") args.anon = true;
    else if (k === "--user") args.user = argv[++i];
    else if (k === "--pass") args.pass = argv[++i];
    else if (k === "--wait-ms") args.waitMs = Number(argv[++i]);
    else if (k === "--width") args.width = Number(argv[++i]);
    else if (k === "--height") args.height = Number(argv[++i]);
    else if (k === "--help" || k === "-h") {
      console.log(
        "Uso: node scripts/visual/capture-ui.mjs --base http://127.0.0.1:3101 --ruta /login --out actual.png [--anon] [--user admin] [--pass ...]"
      );
      process.exit(0);
    }
  }

  if (!args.base || !args.out) {
    console.error("Error: --base y --out son obligatorios.");
    process.exit(1);
  }
  return args;
}

async function main() {
  const args = parseArgs(process.argv);
  const base = args.base.replace(/\/+$/, "");
  const ruta = args.ruta.startsWith("/") ? args.ruta : `/${args.ruta}`;
  const outPath = path.resolve(args.out);
  fs.mkdirSync(path.dirname(outPath), { recursive: true });

  const browser = await chromium.launch({
    channel: "msedge",
    headless: true,
  });

  try {
    const context = await browser.newContext({
      viewport: { width: args.width, height: args.height },
      deviceScaleFactor: 1,
      colorScheme: "dark",
    });
    const page = await context.newPage();

    if (!args.anon) {
      await page.goto(`${base}/login`, { waitUntil: "load", timeout: 20000 });
      await page.fill("#username", args.user);
      await page.fill("#password", args.pass);
      await Promise.all([
        page.waitForURL((url) => !url.pathname.startsWith("/login"), { timeout: 15000 }).catch(() => {}),
        page.click("button[type='submit']"),
      ]);
      await page.waitForTimeout(800);
    }

    await page.goto(`${base}${ruta}`, { waitUntil: "load", timeout: 20000 });
    await page.waitForTimeout(args.waitMs);

    await page.screenshot({
      path: outPath,
      fullPage: false,
    });

    console.log(`[capture-ui] OK -> ${outPath} (${args.width}x${args.height}, anon=${args.anon})`);
  } finally {
    await browser.close();
  }
}

main().catch((err) => {
  console.error("[capture-ui] ERROR:", err.message || err);
  process.exit(1);
});
