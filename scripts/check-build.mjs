// Depois do `npm run build`: todo CSS gerado tem que estar ligado a algum módulo. Uma janela cujo
// `import()` perdeu o CSS abre sem estilo, e isso só aparece no app empacotado.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const dir = join("build", "_app", "immutable");
const css = readdirSync(join(dir, "assets")).filter((f) => f.endsWith(".css"));
const walk = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(d, e.name)) : e.name.endsWith(".js") ? [readFileSync(join(d, e.name), "utf8")] : []));
const js = walk(dir).join("") + readFileSync(join("build", "index.html"), "utf8");
const lost = css.filter((f) => !js.includes(f));
for (const window of ["Main", "Overlay", "Studio"]) if (!css.some((f) => f.startsWith(window))) lost.push(`${window}.css`);
if (lost.length) {
  console.error(`CSS sem ligação no build: ${lost.join(", ")}`);
  process.exit(1);
}
console.log(`build: ${css.length} folhas de estilo ligadas`);
