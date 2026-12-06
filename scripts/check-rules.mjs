// Regras da interface conferidas no código (rodam no CI com `npm run rules`).
// Quebrou? Corrija o código ou, se a exceção for de propósito, ponha o arquivo na lista com o motivo.
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));
const rel = (p) => relative(root, p).split(sep).join("/");
const read = (p) => readFileSync(join(root, p), "utf8");

function walk(dir, ext, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) walk(p, ext, out);
    else if (p.endsWith(ext)) out.push(p);
  }
  return out;
}

const problems = [];

// 1. Texto da janela pela escala: todo `font-size` parte de `var(--t-…)` (10 a 32 px × `--fs`; pode
//    ser multiplicado, como `calc(var(--t-sm) * var(--hs))`), nunca px solto nem `calc(Npx * var(--fs))`.
//    Fora: o overlay (`--k`) e o estúdio, que têm escala própria.
const STEP = /var\(--t-(2xs|xs|sm|md|base|lg|xl|2xl|3xl)\)/;
const SCALE = { test: (v) => STEP.test(v) && !/\d\s*(px|rem|em|pt)\b/.test(v) };
const KEEP = new Set(["inherit", "0"]);
const SCALE_EXEMPT = {
  // `data-lc-safe`: tamanho fixo de propósito, para tema nenhum mexer no aviso de ban/pré-seleção.
  "src/lib/views/parts/AskDialog.svelte": true,
  // Desenho SVG nosso: o tamanho é em unidades do viewBox.
  "src/lib/views/parts/OverlayArt.svelte": true,
};
for (const file of walk(join(root, "src"), ".svelte")) {
  const r = rel(file);
  if (r.startsWith("src/lib/overlay/") || r.startsWith("src/lib/studio/") || SCALE_EXEMPT[r]) continue;
  readFileSync(file, "utf8")
    .split("\n")
    .forEach((line, i) => {
      for (const m of line.matchAll(/font-size\s*:\s*([^;}"]+)/g)) {
        const value = m[1].trim().replace(/\s*!important$/, "");
        if (!SCALE.test(value) && !KEEP.has(value)) {
          problems.push(`${r}:${i + 1}: font-size: ${value} (use var(--t-…))`);
        }
      }
    });
}

// 2. A lista dos temas oficiais é igual nos três lugares (o primeiro é o principal).
const lists = {
  "src/lib/theme/official.svelte.ts": /export const OFFICIAL[^=]*=\s*\[([^\]]*)\]/,
  "src-tauri/src/store.rs": /pub const OFFICIAL[^=]*=\s*\[([^\]]*)\]/,
  "scripts/official-themes.mjs": /const OFFICIAL\s*=\s*\[([^\]]*)\]/,
};
const found = Object.entries(lists).map(([file, re]) => {
  const m = read(file).match(re);
  if (!m) problems.push(`${file}: lista OFFICIAL não encontrada`);
  return [file, m ? [...m[1].matchAll(/"([^"]+)"/g)].map((x) => x[1]).join(",") : ""];
});
if (new Set(found.map(([, v]) => v)).size > 1) {
  problems.push(`OFFICIAL diferente: ${found.map(([f, v]) => `${f}=[${v}]`).join(" ")}`);
}

// 3. Esconder a barra de rolagem é o único uso de `scrollbar-width`/`scrollbar-color` num componente:
//    qualquer outro valor desliga o `::-webkit-scrollbar` do tema nele.
for (const file of walk(join(root, "src"), ".svelte")) {
  readFileSync(file, "utf8")
    .split("\n")
    .forEach((line, i) => {
      for (const m of line.matchAll(/scrollbar-(width|color)\s*:\s*([^;}"]+)/g)) {
        const value = m[2].trim().split(/\s/)[0].replace(/[`'"]/g, "");
        if (value !== "none") problems.push(`${rel(file)}:${i + 1}: scrollbar-${m[1]}: ${value}`);
      }
    });
}

if (problems.length) {
  console.error(problems.join("\n"));
  console.error(`\n${problems.length} problema(s).`);
  process.exit(1);
}
console.log("Regras da interface: ok.");
