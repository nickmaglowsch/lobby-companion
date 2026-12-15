// Skill de temas (`skills/lobby-companion-theme`): a referência, o JSON Schema, o validador e os
// exemplos saem daqui, a partir de `src/lib/theme/schema.ts`. O `SKILL.md` é escrito à mão.
//   node scripts/theme-skill.mjs          gera
//   node scripts/theme-skill.mjs --check  confere (CI): nada desatualizado, temas do app sem avisos,
//                                         ganchos que existem e o filtro de CSS
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const OUT = join(ROOT, "skills", "lobby-companion-theme");
const read = (...p) => readFileSync(join(ROOT, ...p), "utf8").replace(/\r\n/g, "\n");

const source = read("src", "lib", "theme", "schema.ts");
const code = stripTypeScriptTypes(source);
const S = await import(`data:text/javascript;base64,${Buffer.from(code).toString("base64")}`);

// ----- JSON Schema -----

const COLOR = "^$|^#[0-9a-fA-F]{3,8}$|^(rgba?|hsla?|hwb|lab|lch|oklab|oklch)\\([^;{}]*\\)$|^transparent$";
function schemaOf(f) {
  const base = { description: f.doc };
  switch (f.kind) {
    case "color": return { ...base, type: "string", pattern: COLOR, default: f.def };
    case "number": return { ...base, type: "number", minimum: f.min, maximum: f.max, default: f.def };
    case "enum": return { ...base, enum: f.options, default: f.def };
    case "bool": return { ...base, type: "boolean", default: f.def };
    case "font": return { ...base, type: "string", maxLength: 200, default: f.def };
    case "css": return { ...base, type: "string", maxLength: 4000, default: f.def };
    case "order": return { ...base, type: "array", items: { enum: f.options }, uniqueItems: true, minItems: 1, default: f.def };
    case "pos": return { ...base, type: ["array", "null"], items: { type: "number", minimum: 0, maximum: 1 }, minItems: 2, maxItems: 2 };
    case "size": return { ...base, type: ["array", "null"], items: { type: "number" }, minItems: 2, maxItems: 2 };
  }
}
const objectOf = (s) => ({ type: "object", additionalProperties: false, properties: Object.fromEntries(Object.entries(s).map(([k, f]) => [k, schemaOf(f)])) });
const schema = {
  $schema: "http://json-schema.org/draft-07/schema#",
  title: "Lobby Companion theme",
  type: "object",
  additionalProperties: false,
  required: ["format", "id", "name"],
  properties: {
    $schema: { type: "string" },
    format: { const: S.FORMAT },
    id: { type: "string", pattern: S.ID.source, description: "Same as the file name, without .json." },
    name: { type: "string", minLength: 1, maxLength: 40 },
    author: { type: "string", maxLength: 40 },
    description: { type: "string", maxLength: 200 },
    ...Object.fromEntries(Object.entries(S.SPEC).map(([k, s]) => [k, objectOf(s)])),
    overlay: {
      type: "object", additionalProperties: false,
      properties: {
        style: objectOf(S.OVERLAY_STYLE),
        widgets: { type: "object", additionalProperties: false, properties: Object.fromEntries(Object.entries(S.WIDGETS).map(([k, s]) => [k, objectOf(s)])) },
        custom: {
          type: "array", maxItems: 12,
          items: {
            type: "object", additionalProperties: false, required: ["id", "node"],
            properties: {
              id: { type: "string", pattern: S.ID.source }, when: { enum: ["always", "tab"] },
              pos: schemaOf(S.WIDGETS.cs.pos), style: objectOf(S.CUSTOM_LOOK), node: { $ref: "#/definitions/node" },
            },
          },
        },
      },
    },
    assets: { type: "object", propertyNames: { pattern: "^[a-z][a-z0-9-]{0,23}$" }, additionalProperties: { type: "string" }, description: "Inline <svg>, data:image/…;base64 or data:font/woff2;base64." },
    css: { type: "string", description: "Free CSS for the window." },
    overlayCss: { type: "string", description: "Free CSS for the overlay." },
  },
  definitions: {
    node: {
      type: "object", required: ["type"],
      properties: {
        type: { enum: S.NODE_TYPES }, children: { type: "array", items: { $ref: "#/definitions/node" } },
        gap: { type: "number" }, align: { enum: ["start", "center", "end"] }, text: { type: "string", maxLength: 120 }, size: { type: "number" },
        color: { type: "string" }, weight: { type: "number" }, upper: { type: "boolean" }, value: { enum: Object.keys(S.BINDINGS) }, max: { type: "number" },
        width: { type: "number" }, height: { type: "number" }, asset: { type: "string" },
      },
    },
  },
};

// ----- referência -----

const cell = (s) => String(s).replace(/\|/g, "\\|");
const kindOf = (f) =>
  f.kind === "number" ? `number ${f.min} to ${f.max}${f.unit ? ` (${f.unit})` : ""}`
  : f.kind === "enum" ? f.options.map((o) => `"${o}"`).join(" ")
  : f.kind === "order" ? `list of ${f.options.map((o) => `"${o}"`).join(" ")}`
  : f.kind === "pos" ? "[x, y] or null" : f.kind === "size" ? `[width, height] from [${f.min}] to [${f.max}], or null`
  : f.kind === "bool" ? "true / false" : f.kind === "css" ? "CSS value" : f.kind === "font" ? "font stack" : "color";
const table = (s) => [
  "| Field | Type | Default | What it does |", "| --- | --- | --- | --- |",
  ...Object.entries(s).map(([k, f]) => `| \`${k}\` | ${cell(kindOf(f))} | \`${cell(JSON.stringify(f.def))}\` | ${cell(f.doc)} |`),
].join("\n");
const list = (o) => Object.entries(o).map(([k, v]) => `- \`${k}\`: ${v}`).join("\n");
const own = (s) => Object.fromEntries(Object.entries(s).filter(([k]) => !(k in S.CUSTOM_LOOK) && k !== "pos"));

const reference = `# Theme reference

Generated from the app's own validator. Every field is optional: leave out what should stay at the default.

${Object.entries(S.SPEC).map(([k, s]) => `## \`${k}\`\n\n${table(s)}`).join("\n\n")}

## \`overlay.style\`

${table(S.OVERLAY_STYLE)}

## \`overlay.widgets\`

Every widget takes these fields:

${table(S.CUSTOM_LOOK)}

Movable widgets (${S.MOVABLE.map((w) => `\`${w}\``).join(", ")}) also take \`pos\`: ${S.WIDGETS.cs.pos.doc} The others follow something the game draws.

${Object.entries(S.WIDGETS).map(([k, s]) => `### \`overlay.widgets.${k}\`\n\n${table(own(s))}`).join("\n\n")}

## \`overlay.custom\`

A list of up to 12 widgets of your own: \`{ "id", "when", "pos", "style", "node" }\`. \`when\` is "always" or "tab" (only while the scoreboard key is held). \`style\` takes the fields every widget takes. A widget only shows while all the data it uses is available and the player keeps that feature on.

Node types (up to 40 nodes, 6 levels):

- \`row\`, \`col\`: \`children\`, \`gap\` (px), \`align\` (start, center, end)
- \`text\`: \`text\` with data in braces ("{cs.perMin} CS/min"), \`size\`, \`weight\`, \`color\`, \`upper\`
- \`bar\`: \`value\` (a data name without braces), \`max\`, \`width\`, \`height\`, \`color\`
- \`ring\`: \`value\`, \`max\`, \`size\`, \`color\` (shows the value in the middle)
- \`icon\`: icon of the next item; \`size\`
- \`image\`: \`asset\` (name of an image asset), \`width\`, \`height\`
- \`line\`: the team gold line; \`width\`, \`height\`, \`color\`

\`color\` is a color or one of ${S.COLOR_TOKENS.map((c) => `\`${c}\``).join(", ")}.

Data (there is no other):

${Object.entries(S.BINDINGS).map(([k, b]) => `- \`{${k}}\`: ${b.doc} E.g. "${b.sample}".`).join("\n")}

## CSS hooks

In \`css\`, select with \`[data-ui="name"]\`:

${list(S.HOOKS)}

In \`overlayCss\`:

${list(S.OVERLAY_HOOKS)}

Inside them, \`img\`, \`button\`, \`h2\`, \`b\`, \`svg\` and \`button[aria-pressed="true"]\` (selected) are stable. Class names are not: do not use them. Every color, shape and text field is also a variable:

${Object.entries(S.SPEC).flatMap(([s, spec]) => Object.entries(spec).filter(([, f]) => f.v).map(([k, f]) => `\`${s}.${k}\` = \`var(${f.v})\``)).join(", ")}.

Overlay: ${Object.entries(S.OVERLAY_STYLE).filter(([, f]) => f.v).map(([k, f]) => `\`${k}\` = \`var(${f.v})\``).join(", ")}. Sizes in the overlay should be multiplied by \`var(--k)\` (the game's HUD scale): \`font-size: calc(14px * var(--k))\`.
`;

// ----- validador -----

const validate = `#!/usr/bin/env node
// Validates a Lobby Companion theme with the app's own rules. Generated: do not edit.
//   node validate.mjs my-theme.json [--fix]
// Checks every field and the CSS, and measures contrast (advice: does not fail). It does not check
// where widgets sit on the screen. Exit code 0 = no problems. --fix rewrites the file without what the app would ignore.
import { readFileSync, writeFileSync } from "node:fs";

${code.replace(/[ \t]+$/gm, "").replace(/\n{3,}/g, "\n\n").trim()}

const [file, ...flags] = process.argv.slice(2);
if (file) {
  let raw;
  try {
    raw = JSON.parse(readFileSync(file, "utf8").replace(/^\\uFEFF/, ""));
  } catch (e) {
    console.error(String(e));
    process.exit(1);
  }
  const r = normalize(raw);
  for (const m of [...r.errors, ...r.warnings]) console.error(m);
  const name = file.split(/[\\\\/]/).pop();
  if (r.theme && name !== \`\${r.theme.id}.json\` && !name.endsWith(".lctheme.json")) console.error(\`file name: the app expects \${r.theme.id}.json\`);
  if (r.theme && flags.includes("--fix")) writeFileSync(file, JSON.stringify(compact(r.theme), null, 2) + "\\n");
  if (r.theme) for (const m of contrastNotes(r.theme)) console.log(m);
  if (r.errors.length || r.warnings.length) process.exit(1);
  console.log(\`OK: \${r.theme.name} (\${r.theme.id})\`);
} else {
  console.error("usage: node validate.mjs <theme.json> [--fix]");
  process.exit(2);
}
`;

// Os temas do app (o principal e o Voltagem) moram no repositório lobby-companion-themes; aqui só a cópia
// que o build baixa (`scripts/official-themes.mjs`, fora do git), conferida se existir.
const OFFICIAL_DIR = join(ROOT, "src", "lib", "theme", "official");
const themes = existsSync(OFFICIAL_DIR) ? readdirSync(OFFICIAL_DIR).filter((f) => f.endsWith(".json")) : [];
const files = {
  "reference.md": reference,
  "theme.schema.json": `${JSON.stringify(schema, null, 1)}\n`,
  "scripts/validate.mjs": validate,
};

if (!process.argv.includes("--check")) {
  for (const [name, text] of Object.entries(files)) {
    mkdirSync(dirname(join(OUT, name)), { recursive: true });
    writeFileSync(join(OUT, name), text);
  }
  console.log(`skill: ${Object.keys(files).length} arquivos gerados`);
} else {
  const problems = [];
  const expect = (ok, msg) => ok || problems.push(msg);
  for (const [name, text] of Object.entries(files)) {
    let now = "";
    try { now = read("skills", "lobby-companion-theme", name); } catch { /* falta */ }
    expect(now === text, `skills/lobby-companion-theme/${name} está desatualizado: rode "node scripts/theme-skill.mjs"`);
  }
  for (const f of themes) {
    const raw = JSON.parse(readFileSync(join(OFFICIAL_DIR, f), "utf8"));
    const r = S.normalize(raw);
    expect(r.theme && !r.errors.length && !r.warnings.length, `themes/${f}: ${[...r.errors, ...r.warnings].join("; ")}`);
    expect(f === `${raw.id}.json`, `themes/${f}: o nome do arquivo tem que ser o id`);
    if (r.theme) expect(!S.contrastNotes(r.theme).length, `themes/${f}: ${S.contrastNotes(r.theme).join("; ")}`);
    // Guardar e ler de novo dá o mesmo tema.
    if (r.theme) expect(JSON.stringify(S.normalize(S.compact(r.theme)).theme) === JSON.stringify(r.theme), `themes/${f}: compact/normalize não é reversível`);
  }
  expect(Object.keys(S.compact(S.DEFAULT)).join() === "format,id,name,author", "o tema padrão tem campos fora do padrão");
  // Ganchos: cada um existe num componente, e todo data-ui do código está na lista.
  const walk = (d) => readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(d, e.name)) : e.name.endsWith(".svelte") ? [readFileSync(join(d, e.name), "utf8")] : []));
  // As janelinhas do overlay saem do snippet `widget`, com o gancho por extenso no começo da chamada.
  const used = new Set(walk(join(ROOT, "src", "lib")).flatMap((s) => [...s.matchAll(/data-ui="([\w-]+)"|\{@render widget\("([\w-]+)"/g)].map((m) => m[1] ?? m[2])));
  const known = { ...S.HOOKS, ...S.OVERLAY_HOOKS };
  for (const h of Object.keys(known)) expect(used.has(h), `gancho sem componente: ${h}`);
  for (const h of used) expect(Object.hasOwn(known, h), `data-ui fora da lista de ganchos: ${h}`);
  // `effects.*` aceita várias camadas: no atalho `background`, a cor antes da vírgula invalida a regra e o fundo some.
  const css = walk(join(ROOT, "src"));
  for (const m of css.flatMap((s) => [...s.matchAll(/(?<![\w-])background:[^;}]*var\(--[\w-]*-image\)/g)])) expect(false, `imagem do tema no atalho (use background-image): ${m[0]}`);
  // Variáveis da SPEC: nenhuma repetida.
  const vars = [...Object.values(S.SPEC), S.OVERLAY_STYLE].flatMap((s) => Object.values(s).map((f) => f.v).filter(Boolean));
  expect(new Set(vars).size === vars.length, `variável repetida: ${vars.filter((v, i) => vars.indexOf(v) !== i)}`);
  // Filtro do CSS: nada que busque um endereço, feche o bloco ou se esconda atrás de um escape.
  const bad = [
    "a{b:url(x)}", "a{b:URL ( x )}", "a{b:u\\72l(x)}", "a{b:image-set(\"x\" 1x)}", "a{b:-webkit-image-set(\"x\" 1x)}", "a{b:src(\"x\")}", "a{b:cross-fade(x)}",
    "@import \"x\";", "@IMPORT 'x';", "@font-face{src:local(x)}", "@namespace x;", "@property --x{}", "@scope(a){}", "}a{", "a{}}b{", "a{", "a{b:(c}", "a[b{}", "/* x", "\"x", "a{b:'x\n'}",
    "</style>", "a{b:\"<\"}", "[data-lc-safe]{}", "[DATA-LC-SAFE]{}", "a{behavior:x}", "a{-moz-binding:x}", "a{b:\u0000}",
  ];
  for (const c of bad) expect(S.cssProblem(c), `o filtro de CSS deixou passar: ${c}`);
  for (const c of ["a{b:c}", "a{content:\"}\"}", "/* } */a{}", "@media(min-width:9px){a{b:c}}", "@keyframes k{to{opacity:1}}", "a{b:var(--asset-bg)}", "a:has(b):nth-child(2n+1)::before{}"]) {
    expect(!S.cssProblem(c), `o filtro de CSS recusou: ${c} (${S.cssProblem(c)})`);
  }
  for (const c of ["red;x:y", "a}b", "x!important", "@x"]) expect(S.cssProblem(c, true), `valor de CSS aceito: ${c}`);
  for (const c of ["red;", "url(x)", "#12", "rgb(0,0,0);x", "var(--x)", "expression(1)"]) expect(!S.isColor(c), `cor aceita: ${c}`);
  const base = { format: S.FORMAT, id: "x", name: "X" };
  const assets = { a: "<svg onload=x></svg>", b: "<svg><script></script></svg>", c: "data:text/html;base64,AA", d: "https://x/y.png", e: "<svg><image href='http://x'/></svg>", f: "data:image/png;base64,AA\");}", g: "<svg><style>@import 'x'</style></svg>" };
  expect(!Object.keys(S.normalize({ ...base, assets }).theme.assets).length, "asset perigoso aceito");
  for (const id of ["", "../x", "A", "x y", "-x", "a".repeat(41)]) expect(!S.normalize({ ...base, id }).theme, `id aceito: ${id}`);
  expect(S.normalize({ ...base, css: "a{b:url(x)}" }).theme === null, "CSS recusado não invalida o tema");
  // Pilha de fontes: só famílias bem formadas.
  for (const f of ["Inter", "inherit", "my-font", "\"Segoe UI Variable Text\", \"Segoe UI\", system-ui, sans-serif", "'Fira Code',monospace", " A  B , serif "]) expect(S.isFontStack(f), `pilha de fonte recusada: ${f}`);
  for (const f of ["", "Inter\"", "\"Inter", "'Inter\"", "a,,b", "\"a\"b", "a,", "\"\"", "a;b", "a{b}", "a".repeat(201)]) expect(!S.isFontStack(f), `pilha de fonte aceita: ${f}`);
  expect(S.normalize({ ...base, type: { family: "Inter\"" } }).theme.type.family !== "Inter\"", "pilha de fonte malformada aceita no tema");
  // Aviso de `:root`/`html`: certo e em tempo linear.
  const warns = (css) => S.normalize({ ...base, css }).warnings.some((w) => w.startsWith("css:"));
  for (const c of ["html{a:b}", ":root{a:b}", "a, html b{a:b}", "x{}html{a:b}"]) expect(warns(c), `sem aviso de :root/html: ${c}`);
  for (const c of ["a{b:c}", ":rootx{a:b}", "a{content:\"html\"}", ".html{a:b}", "html-x{a:b}"]) expect(!warns(c), `aviso de :root/html à toa: ${c}`);
  const t0 = performance.now();
  S.normalize({ ...base, css: " html".repeat(12799), overlayCss: " html".repeat(12799) });
  expect(performance.now() - t0 < 100, `normalize lento com muitos seletores: ${Math.round(performance.now() - t0)} ms`);
  expect(!S.contrastNotes(S.DEFAULT).length, `padrão: ${S.contrastNotes(S.DEFAULT).join("; ")}`);
  expect(S.contrastNotes(S.normalize({ ...base, colors: { text: "#333" } }).theme).length, "contraste ruim sem aviso");
  // Um tema nunca traz dado novo para o overlay.
  expect(!S.normalize({ ...base, overlay: { custom: [{ id: "a", node: { type: "text", text: "{enemy.ult}" } }] } }).theme.overlay.custom.length, "dado desconhecido aceito");
  if (problems.length) {
    console.error(problems.join("\n"));
    process.exit(1);
  }
  console.log("temas e skill: tudo certo");
}
