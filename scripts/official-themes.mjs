// Temas do próprio app (o principal e o Voltagem): moram no repositório `lobby-companion-themes`, não
// aqui. Este script baixa a versão publicada na loja (GitHub Pages) para `src/lib/theme/official/`
// (fora do git), e o build embute como reserva para a primeira abertura sem internet. Com o app
// aberto, `store.rs` acompanha a loja e a cópia baixada vence a embutida.
//   node scripts/official-themes.mjs              → baixa; sem internet, fica a cópia que já houver
//   node scripts/official-themes.mjs --required   → falha se algum tema faltar (o build do app)
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "src", "lib", "theme", "official");
const S = await import(pathToFileURL(join(ROOT, "src", "lib", "theme", "schema.ts")).href);
/** Mesma lista de `OFFICIAL` em `src/lib/theme/official.svelte.ts` e `store.rs`; o primeiro é o principal. */
const OFFICIAL = ["hextec", "voltagem"];
const BASE = process.env.LC_STORE ?? "https://nickmaglowsch.github.io/lobby-companion-themes";
const required = process.argv.includes("--required");

async function get(path) {
  const r = await fetch(`${BASE}/${path}`, { redirect: "error", signal: AbortSignal.timeout(20_000) });
  if (!r.ok) throw new Error(`${path}: ${r.status}`);
  return r.json();
}

const problems = [];
let index = null;
try {
  index = await get("index.json");
} catch (e) {
  problems.push(`catálogo: ${e.message}`);
}
mkdirSync(OUT, { recursive: true });
for (const id of OFFICIAL) {
  const file = join(OUT, `${id}.json`);
  try {
    if (!index) throw new Error("sem catálogo");
    const item = (index.themes ?? []).find((t) => t.id === id);
    if (!item) throw new Error("não está na loja");
    if (item.file !== `themes/${id}.${item.hash}.json`) throw new Error("endereço inesperado no catálogo");
    const raw = await get(item.file);
    const r = S.normalize(raw);
    if (!r.theme || r.errors.length || r.theme.id !== id) throw new Error(`inválido: ${[...r.errors].join("; ")}`);
    const text = `${JSON.stringify(S.compact(r.theme), null, 2)}\n`;
    const before = existsSync(file) ? readFileSync(file, "utf8") : "";
    if (before !== text) writeFileSync(file, text);
    console.log(`tema ${id}: ${item.hash}${before === text ? "" : " (atualizado)"}`);
  } catch (e) {
    const kept = existsSync(file);
    problems.push(`${id}: ${e.message}${kept ? " (fica a cópia anterior)" : ""}`);
    if (required && !kept) process.exitCode = 1;
  }
}
for (const p of problems) console.warn(`temas oficiais: ${p}`);
if (process.exitCode) console.error("temas oficiais: faltam temas para embutir no build");
