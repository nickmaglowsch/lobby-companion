// Conquistas do app: moram no repositório `lobby-companion-achievements`, não aqui. Este script baixa
// a versão publicada (GitHub Pages) para `src-tauri/official/achievements.json` (fora do git), e o
// `build.rs` embute como reserva para a primeira abertura sem internet. Com o app aberto,
// `achievements.rs` acompanha a publicada e a cópia baixada vence a embutida.
//   node scripts/official-achievements.mjs              → baixa; sem internet, fica a cópia que já houver
//   node scripts/official-achievements.mjs --required   → falha sem nenhuma cópia (o build do app)
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "src-tauri", "official");
const FILE = join(OUT, "achievements.json");
/** O mesmo de `FORMAT` e `URL` em `src-tauri/src/achievements.rs`. */
const FORMAT = "lobby-companion-achievements/1";
const URL = process.env.LC_ACHIEVEMENTS ?? "https://nickmaglowsch.github.io/lobby-companion-achievements/achievements.json";
const MAX_BYTES = 512 * 1024;
const required = process.argv.includes("--required");

try {
  const r = await fetch(URL, { redirect: "error", signal: AbortSignal.timeout(20_000) });
  if (!r.ok) throw new Error(`${r.status}`);
  const text = await r.text();
  if (Buffer.byteLength(text) > MAX_BYTES) throw new Error("grande demais");
  const data = JSON.parse(text);
  // A conferência inteira é a do Rust (e a do CI de lá); aqui só o que impede embutir lixo.
  if (data?.format !== FORMAT || !Array.isArray(data.achievements) || !data.achievements.length) {
    throw new Error(`não é um catálogo ${FORMAT}`);
  }
  mkdirSync(OUT, { recursive: true });
  const before = existsSync(FILE) ? readFileSync(FILE, "utf8") : "";
  if (before !== text) writeFileSync(FILE, text);
  console.log(`conquistas: ${data.achievements.length}${before === text ? "" : " (atualizado)"}`);
} catch (e) {
  const kept = existsSync(FILE);
  console.warn(`conquistas: ${e.message}${kept ? " (fica a cópia anterior)" : ""}`);
  if (required && !kept) {
    console.error("conquistas: falta o catálogo para embutir no build");
    process.exitCode = 1;
  }
}
