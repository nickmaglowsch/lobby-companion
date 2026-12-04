// O validador e o CSS dos temas do app (src/lib/theme/schema.ts e apply.ts) em JS para o site
// (site/assets/theme/, fora do git): o seletor de temas do site usa exatamente o código do app.
// O pages.yml roda antes de publicar; para ver o site no seu PC, rode uma vez:
//   node .github/scripts/site-theme.mjs
// Só tira os tipos (os dois arquivos não podem ter TypeScript que não se apague: o Node já carrega o
// schema.ts direto) e põe a extensão no import.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

process.removeAllListeners("warning");
const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const SRC = join(ROOT, "src", "lib", "theme");
const OUT = join(ROOT, "site", "assets", "theme");
mkdirSync(OUT, { recursive: true });
for (const name of ["schema", "apply"]) {
  const js = stripTypeScriptTypes(readFileSync(join(SRC, `${name}.ts`), "utf8")).replace(/from "\.\/schema"/g, 'from "./schema.js"');
  if (/^import .* from "(?!\.\/schema\.js")/m.test(js)) throw new Error(`${name}.ts importa algo que o site não tem`);
  writeFileSync(join(OUT, `${name}.js`), `// Gerado por .github/scripts/site-theme.mjs a partir de src/lib/theme/${name}.ts: não editar.\n${js}`);
  console.log(`site/assets/theme/${name}.js`);
}
