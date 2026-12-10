// Prints da janela para o site (`site/img/s/<tela>-1440.jpg` e `-800.jpg`), tirados do modo navegador
// (`vite dev`, dados de exemplo, tema principal) com o Chromium do Playwright em 720 × 636.
//   node .github/scripts/site-shots.mjs            → todas as telas
//   node .github/scripts/site-shots.mjs inicio fim → só essas
// (em .github/scripts/: mexer nele não lança versão do app)
// Precisa da internet para os ícones do jogo (CommunityDragon) e do tema principal em
// src/lib/theme/official/ (o `npm run dev` baixa). Sobe o vite sozinho se ele não estiver na porta 1420.
import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const OUT = join(ROOT, "site", "img", "s");
const PORT = Number(process.env.PORT || 1420);
const BASE = `http://127.0.0.1:${PORT}`;

/** Nome do arquivo → parâmetros do modo navegador (ver "Modo navegador" em .claude/rules/interface.md). */
const SCREENS = {
  grade: "layout=grid&fase=build",
  "fase-bans": "fase=bans",
  "fase-escolha": "fase=picks",
  "fase-build": "fase=build",
  "fase-plano": "fase=picks",  // + rolada até o "Seu plano" (SCROLL)
  inicio: "tela=inicio",
  progresso: "tela=progresso&aba=overview",
  fim: "tela=partida&aba=summary",
  aram: "modo=aram",  // + a etapa da escolha, com o banco (CLICK)
  desordem: "modo=mayhem",  // + a etapa das cartas (CLICK)
  config: "tela=inicio&dialogo=config&secao=overlay",
  estudio: "estudio=1",
};
/** Telas que não têm parâmetro: o botão (nome em pt-BR) clicado antes do print. */
const CLICK = { aram: /escolha$/i, desordem: /^cartas$/i };
/** Telas que mostram um bloco mais abaixo: o seletor rolado até o meio da janela antes do print. */
const SCROLL = { "fase-plano": '[data-ui="own-plan"]' };
/** A janela do app; o estúdio é maior. */
const SIZE = { estudio: [1200, 746] };
const WIDTHS = [1440, 800];

const require = createRequire(import.meta.url);
let pw;
try {
  pw = require("playwright");
} catch {
  pw = require("playwright-core");
}

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const up = () => fetch(`${BASE}/`).then((r) => r.ok, () => false);

let vite = null;
if (!(await up())) {
  vite = spawn(process.execPath, [join(ROOT, "node_modules/vite/bin/vite.js"), "--port", String(PORT), "--strictPort", "--host", "127.0.0.1"], { cwd: ROOT, stdio: "ignore" });
  for (let i = 0; !(await up()); i++) {
    if (i > 200) throw new Error("o vite não subiu");
    await wait(300);
  }
}

const only = process.argv.slice(2);
const browser = await pw.chromium.launch(process.env.CHROME_CHANNEL ? { channel: process.env.CHROME_CHANNEL } : {});
let failed = 0;
try {
  for (const [name, query] of Object.entries(SCREENS)) {
    if (only.length && !only.includes(name)) continue;
    const [w, h] = SIZE[name] ?? [720, 636];
    for (const width of WIDTHS) {
      const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: width / w });
      const broken = [];
      page.on("requestfailed", (r) => broken.push(r.url()));
      // A arte do campeão vem do cdn.communitydragon.org; o mesmo arquivo está no raw (o único dos dois que
      // algumas redes liberam), no caminho do champions/<id>.json. A página lê o JSON (mesma rede e proxy
      // do navegador) e a resposta redireciona para o arquivo.
      await page.route(/cdn\.communitydragon\.org\/latest\/champion\/\d+\/splash-art\/centered/, async (route) => {
        const id = route.request().url().match(/champion\/(\d+)\//)[1];
        const raw = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default";
        try {
          const splash = await page.evaluate((u) => fetch(u).then((r) => r.json()).then((c) => c.skins[0].splashPath), `${raw}/v1/champions/${id}.json`);
          await route.fulfill({ status: 302, headers: { location: raw + splash.replace("/lol-game-data/assets/", "/").toLowerCase() } });
        } catch {
          await route.continue();
        }
      });
      try {
        await page.goto(`${BASE}/?${query}`, { waitUntil: "networkidle", timeout: 120_000 });
        if (CLICK[name]) {
          await page.getByRole("button", { name: CLICK[name] }).first().click();
          await page.waitForLoadState("networkidle");
        }
        if (SCROLL[name]) await page.locator(SCROLL[name]).first().evaluate((e) => e.scrollIntoView({ block: "center" }));
        await page.evaluate(() => document.fonts.ready);
        // Ícones decodificados e animações de entrada paradas.
        await page.waitForFunction(() => [...document.images].every((i) => i.complete), null, { timeout: 30_000 }).catch(() => {});
        await wait(1500);
        await page.screenshot({ path: join(OUT, `${name}-${width}.jpg`), type: "jpeg", quality: 84 });
        console.log(`${name}-${width}.jpg${broken.length ? ` (${broken.length} pedidos falharam: ${broken[0]})` : ""}`);
        if (broken.length) failed++;
      } catch (e) {
        failed++;
        console.error(`${name}: ${e.message}`);
      } finally {
        await page.close();
      }
    }
  }
} finally {
  await browser.close();
  vite?.kill();
}
if (failed) process.exitCode = 1;
