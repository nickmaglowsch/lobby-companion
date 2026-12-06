// Validador dos temas (`schema.ts`): temas vêm de outras pessoas, então o que pode entrar é regra de
// segurança (nada que busque endereço, feche o bloco do CSS ou se esconda atrás de escape).
import { describe, expect, it } from "vitest";
import {
  bindingsIn, compact, contrastNotes, cssProblem, CUSTOM_LOOK, DEFAULT, FORMAT, isColor, isFont, isFontStack, MOVABLE, nodeBindings, normalize,
  OVERLAY_STYLE, SPEC, WIDGETS, type Node, type Section, type Theme,
} from "./schema";

const base = { format: FORMAT, id: "meu-tema", name: "Meu tema" };
const ok = (raw: Record<string, unknown>) => {
  const r = normalize({ ...base, ...raw });
  expect(r.errors).toEqual([]);
  return r;
};
const PNG = "data:image/png;base64,iVBORw0KGgo=";
const SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path d="M0 0h8v8H0z"/></svg>';

describe("padrões", () => {
  it("o tema padrão sai do schema sem erro nem aviso", () => {
    const r = normalize({ format: FORMAT, id: "hextec", name: "Hextec", author: "Lobby Companion" });
    expect(r.errors).toEqual([]);
    expect(r.warnings).toEqual([]);
    expect(r.theme).toEqual(DEFAULT);
  });
  it("todo padrão do schema passa no próprio validador (campo novo entra com padrão válido)", () => {
    const defs = (s: Section) => Object.fromEntries(Object.entries(s).map(([k, f]) => [k, f.def]));
    const raw = {
      ...base,
      ...Object.fromEntries(Object.entries(SPEC).map(([k, s]) => [k, defs(s)])),
      overlay: { style: defs(OVERLAY_STYLE), widgets: Object.fromEntries(Object.entries(WIDGETS).map(([k, s]) => [k, defs(s)])) },
    };
    const r = normalize(raw);
    expect(r.errors).toEqual([]);
    expect(r.warnings).toEqual([]);
  });
  it("todo campo com variável CSS usa um nome de variável válido e único", () => {
    const vars = [...Object.values(SPEC).flatMap((s) => Object.values(s)), ...Object.values(OVERLAY_STYLE)].filter((f) => f.v).map((f) => f.v!);
    for (const v of vars) expect(v).toMatch(/^--[a-z][a-z0-9-]*$/);
    expect(new Set(vars).size).toBe(vars.length);
  });
  it("o padrão não tem par de cores difícil de ler", () => {
    expect(contrastNotes(DEFAULT)).toEqual([]);
  });
  it("janelinhas que se movem têm posição; a aparência comum vale para as próprias", () => {
    for (const w of MOVABLE) expect(WIDGETS[w].pos.kind).toBe("pos");
    expect(Object.keys(CUSTOM_LOOK)).toEqual(["show", "skin", "scale", "opacity", "bg", "border", "text", "accent"]);
  });
});

describe("normalize: o que impede o tema", () => {
  const fatal = (raw: unknown) => {
    const r = normalize(raw);
    expect(r.theme).toBeNull();
    expect(r.errors.length).toBeGreaterThan(0);
    return r.errors.join("\n");
  };
  it("não é um objeto", () => {
    expect(fatal(null)).toContain("JSON object");
    expect(fatal([])).toContain("JSON object");
    expect(fatal("tema")).toContain("JSON object");
  });
  it("formato errado", () => {
    expect(fatal({ ...base, format: "outro/1" })).toContain("format");
  });
  it("id fora da regra", () => {
    for (const id of ["", "-abc", "ABC", "a b", "a".repeat(41), 7]) expect(fatal({ ...base, id })).toContain("id:");
    expect(ok({ id: "a".repeat(40) }).theme?.id).toBe("a".repeat(40));
  });
  it("sem nome (ou só espaços e caracteres de controle)", () => {
    expect(fatal({ ...base, name: undefined })).toContain("name");
    expect(fatal({ ...base, name: " \u0000\u200e " })).toContain("name");
  });
  it("CSS próprio com algo proibido", () => {
    expect(fatal({ ...base, css: "body { background: url(https://x.example/a.png) }" })).toMatch(/^css: url\(\)/);
    expect(fatal({ ...base, overlayCss: "@import 'x.css';" })).toMatch(/^overlayCss: @import/);
  });
});

describe("normalize: o que vira aviso", () => {
  it("limpa e corta nome, autor e descrição", () => {
    const t = ok({ name: "  Nome\u202ecom\ttab  ", author: "x".repeat(60), description: 42 }).theme!;
    expect(t.name).toBe("Nome com tab");
    expect(t.author).toHaveLength(40);
    expect(t.description).toBe("");
    expect(normalize({ ...base, name: "n".repeat(60) }).theme?.name).toHaveLength(40);
  });
  it("campo desconhecido é ignorado com aviso", () => {
    const r = ok({ extra: 1, colors: { nada: "#fff" }, overlay: { widgets: { nenhum: {} }, foo: 1 } });
    expect(r.warnings).toEqual(expect.arrayContaining([
      "extra: unknown field; ignored",
      "colors.nada: unknown field; ignored",
      "overlay.foo: unknown field; ignored",
      "overlay.widgets.nenhum: unknown widget; ignored",
    ]));
  });
  it("cor inválida volta ao padrão; cor vazia só onde o padrão é vazio (herda)", () => {
    const r = ok({ colors: { bg: "red", panel: " #123456 ", text: "" }, type: { headColor: "" } });
    expect(r.theme!.colors.bg).toBe(DEFAULT.colors.bg);
    expect(r.theme!.colors.panel).toBe("#123456");
    expect(r.theme!.colors.text).toBe(DEFAULT.colors.text);
    expect(r.theme!.type.headColor).toBe("");
    expect(r.warnings.filter((w) => w.startsWith("colors."))).toHaveLength(2);
  });
  it("número fora da faixa é preso; não número volta ao padrão", () => {
    const r = ok({ shape: { radius: 99, border: -1, gap: "1", icon: Number.NaN } });
    expect(r.theme!.shape).toMatchObject({ radius: 28, border: 0, gap: DEFAULT.shape.gap, icon: DEFAULT.shape.icon });
    expect(r.warnings).toContain("shape.radius: 99 is outside 0 to 28; clamped");
  });
  it("opção, booleano e fonte inválidos voltam ao padrão", () => {
    const r = ok({ app: { scheme: "neon" }, match: { splash: "sim" }, type: { family: "Arial; color: red" } });
    expect(r.theme!.app.scheme).toBe("dark");
    expect(r.theme!.match.splash).toBe(true);
    expect(r.theme!.type.family).toBe(DEFAULT.type.family);
    expect(r.warnings).toHaveLength(3);
  });
  it("valor de CSS de um campo só pode ser um valor", () => {
    const r = ok({ effects: { background: "red; } body { display: none", shadow: "0 0 4px var(--gold)" } });
    expect(r.theme!.effects.background).toBe("none");
    expect(r.theme!.effects.shadow).toBe("0 0 4px var(--gold)");
  });
  it("listas ordenadas: tira repetidos e desconhecidos e devolve os obrigatórios", () => {
    const r = ok({ tiers: { columns: ["wr", "wr", "nada", "rank"] } });
    expect(r.theme!.tiers.columns).toEqual(["wr", "rank", "name"]);
    expect(r.warnings).toEqual(expect.arrayContaining([expect.stringContaining('"name" cannot be left out')]));
    expect(ok({ home: { sections: [] } }).theme!.home.sections).toEqual(DEFAULT.home.sections);
  });
  it("tamanho e posição", () => {
    const t = ok({ app: { window: [10_000, 1.4] }, overlay: { widgets: { cs: { pos: [0.5, 0.25] }, goal: { pos: [2, 0] } } } }).theme!;
    expect(Array.isArray(t.app.window)).toBe(true);
    expect((t.app.window as number[]).every(Number.isInteger)).toBe(true);
    expect(t.overlay.widgets.cs.pos).toEqual([0.5, 0.25]);
    expect(t.overlay.widgets.goal.pos).toBeNull();
  });
  it(":root e html no CSS próprio não valem dentro do @scope: avisa para usar :scope", () => {
    expect(ok({ css: ":root { --x: 1px }" }).warnings).toEqual([expect.stringContaining(":scope")]);
    expect(ok({ css: "a, html { color: red }" }).warnings).toEqual([expect.stringContaining(":scope")]);
    expect(ok({ css: ".x { content: \":root\" } [data-ui=x] { color: red }" }).warnings).toEqual([]);
    expect(ok({ css: ":scope { --x: 1px }" }).warnings).toEqual([]);
  });
});

describe("assets", () => {
  it("aceita SVG solto, PNG e fonte woff2 em base64", () => {
    const t = ok({ assets: { logo: SVG, bg: PNG, fonte: "data:font/woff2;base64,d09GMgAB" } }).theme!;
    expect(Object.keys(t.assets)).toEqual(["logo", "bg", "fonte"]);
    expect(isFont(t.assets.fonte)).toBe(true);
    expect(isFont(t.assets.bg)).toBe(false);
  });
  it("recusa SVG com script, evento, imagem ou link externo", () => {
    const bad = [
      '<svg><script>alert(1)</script></svg>',
      '<svg onload="x()"></svg>',
      '<svg><image href="a.png"/></svg>',
      '<svg><use href="https://x.example/a.svg#i"/></svg>',
      '<svg><foreignObject></foreignObject></svg>',
      '<svg><style>@import "x.css";</style></svg>',
      '<svg><path fill="url(https://x.example/#a)"/></svg>',
      '<svg xmlns="http://www.w3.org/2000/svg">',
    ];
    for (const s of bad) {
      const r = ok({ assets: { a: s } });
      expect(r.theme!.assets).toEqual({});
      expect(r.warnings[0]).toMatch(/^assets\.a: /);
    }
  });
  it("aceita referência interna (#id) e o namespace do SVG", () => {
    const s = '<svg xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="g"/></defs><use href="#g"/><path fill="url(#g)"/></svg>';
    expect(ok({ assets: { a: s } }).theme!.assets).toEqual({ a: s });
  });
  it("recusa outros formatos, nomes ruins e mais de 12", () => {
    expect(ok({ assets: { a: "data:image/svg+xml;base64,AAAA" } }).theme!.assets).toEqual({});
    expect(ok({ assets: { a: "https://x.example/a.png" } }).theme!.assets).toEqual({});
    expect(ok({ assets: { "Nome Ruim": PNG } }).theme!.assets).toEqual({});
    const many = Object.fromEntries(Array.from({ length: 14 }, (_, i) => [`a${i}`, PNG]));
    expect(Object.keys(ok({ assets: many }).theme!.assets)).toHaveLength(12);
  });
});

describe("janelinhas próprias", () => {
  const widget = (node: unknown, extra: Record<string, unknown> = {}) => ({ overlay: { custom: [{ id: "w", node, ...extra }] } });

  it("aceita uma árvore válida e guarda os campos", () => {
    const node = { type: "col", gap: 100, children: [{ type: "text", text: "CS {cs.total} ({cs.perMin})", size: 2 }, { type: "bar", value: "cs.perMin" }] };
    const t = ok(widget(node, { when: "tab", pos: [0.1, 0.2] })).theme!;
    const c = t.overlay.custom[0];
    expect(c).toMatchObject({ id: "w", when: "tab", pos: [0.1, 0.2] });
    expect(c.node.gap).toBe(60);
    expect(c.node.children![0].size).toBe(6);
    expect(c.node.children![1].max).toBe(10);
    expect(nodeBindings(c.node)).toEqual(["cs.total", "cs.perMin"]);
  });
  it("recusa dado desconhecido no texto e valor não numérico na barra", () => {
    expect(ok(widget({ type: "text", text: "{senha}" })).theme!.overlay.custom).toEqual([]);
    expect(ok(widget({ type: "bar", value: "item.name" })).theme!.overlay.custom).toEqual([]);
    expect(ok(widget({ type: "ring", value: "time" })).theme!.overlay.custom).toEqual([]);
  });
  it("imagem só de um asset de imagem do tema", () => {
    expect(ok(widget({ type: "image", asset: "logo" })).theme!.overlay.custom).toEqual([]);
    expect(ok({ assets: { logo: PNG }, ...widget({ type: "image", asset: "logo" }) }).theme!.overlay.custom).toHaveLength(1);
  });
  it("limita profundidade (6) e tamanho (40 nós)", () => {
    let deep: Record<string, unknown> = { type: "text", text: "x" };
    for (let i = 0; i < 8; i++) deep = { type: "row", children: [deep] };
    const d = ok(widget(deep));
    expect(d.warnings.some((w) => w.includes("nested more than 6"))).toBe(true);
    const wide = { type: "row", children: Array.from({ length: 50 }, () => ({ type: "text", text: "x" })) };
    const w = ok(widget(wide)).theme!.overlay.custom[0];
    expect(w.node.children!.length).toBeLessThan(40);
  });
  it("ids únicos e no máximo 12", () => {
    const node = { type: "text", text: "x" };
    const dup = ok({ overlay: { custom: [{ id: "a", node }, { id: "a", node }, { id: "B", node }] } });
    expect(dup.theme!.overlay.custom.map((c) => c.id)).toEqual(["a"]);
    const many = ok({ overlay: { custom: Array.from({ length: 15 }, (_, i) => ({ id: `w${i}`, node })) } });
    expect(many.theme!.overlay.custom).toHaveLength(12);
  });
  it("bindingsIn e nodeBindings", () => {
    expect(bindingsIn("a {cs.total} b {gold.diff}")).toEqual(["cs.total", "gold.diff"]);
    expect(bindingsIn("sem nada")).toEqual([]);
    const n: Node = { type: "row", children: [{ type: "icon" }, { type: "line" }, { type: "text", text: "{time}" }] };
    expect(nodeBindings(n)).toEqual(["item.name", "gold.diff", "time"]);
  });
});

describe("cssProblem", () => {
  it("deixa CSS comum", () => {
    expect(cssProblem("[data-ui=card] { border: 1px solid var(--gold); background: var(--asset-bg) }")).toBeNull();
    expect(cssProblem("@media (min-width: 600px) { .a { color: red } } @keyframes x { from { opacity: 0 } }")).toBeNull();
    expect(cssProblem("@supports (display: grid) { @layer a { .b { color: red } } }")).toBeNull();
    expect(cssProblem(".a::before { content: \"★ url(x)\" }")).toBeNull();
    expect(cssProblem("/* url(x) e @import */ .a { color: red }")).toBeNull();
  });
  it("recusa buscar endereço por qualquer função", () => {
    for (const f of ["url(", "URL (", "image-set(", "-webkit-image-set(", "cross-fade(", "image(", "element(", "src(", "expression("]) {
      expect(cssProblem(`.a { background: ${f}x) }`)).toMatch(/is not allowed/);
    }
    // Funções que só terminam com o nome proibido valem.
    expect(cssProblem(".a { width: my-url(1) }")).toBeNull();
  });
  it("recusa at-rules fora de media, supports, container, keyframes e layer", () => {
    for (const at of ["@import 'a';", "@font-face { }", "@namespace x;", "@charset 'utf-8';", "@property --x { }"]) {
      expect(cssProblem(at)).toMatch(/^@[\w-]+ is not allowed/);
    }
  });
  it("recusa escape, \"<\", controle, comentário e texto sem fim", () => {
    expect(cssProblem(".a { content: \"\\41\" }")).toMatch(/backslash/);
    expect(cssProblem(".a { color: r\\65 d }")).toMatch(/backslash/);
    expect(cssProblem("@media (width < 600px) { }")).toMatch(/"<"/);
    expect(cssProblem("</style><script>")).toMatch(/"<"/);
    expect(cssProblem(".a { color: red }\u0001")).toMatch(/control/);
    expect(cssProblem("/* sem fim")).toMatch(/unterminated comment/);
    expect(cssProblem("/* \\ */")).toMatch(/comments/);
    expect(cssProblem(".a { content: \"sem fim }")).toMatch(/unterminated string/);
    expect(cssProblem(".a { content: \"a\nb\" }")).toMatch(/line break/);
  });
  it("recusa chaves e parênteses desbalanceados (fecharia o bloco em que o tema é posto)", () => {
    expect(cssProblem("} body { color: red")).toMatch(/unbalanced "}"/);
    expect(cssProblem(".a { color: red")).toMatch(/unclosed "\{"/);
    expect(cssProblem(".a { width: calc(1px + (2px) }")).toMatch(/unbalanced "}"/);
    expect(cssProblem("[x")).toMatch(/unclosed "\["/);
  });
  it("recusa behavior, -moz-binding e o data-lc-safe", () => {
    expect(cssProblem(".a { behavior: x }")).toMatch(/behavior/);
    expect(cssProblem(".a { -moz-binding: x }")).toMatch(/behavior/);
    expect(cssProblem("[data-lc-safe] { display: none }")).toMatch(/data-lc-safe/);
    expect(cssProblem(".a { content: \"data-lc-safe\" }")).toMatch(/data-lc-safe/);
  });
  it("num campo, só um valor", () => {
    expect(cssProblem("1px solid red", true)).toBeNull();
    expect(cssProblem("linear-gradient(#000, #fff)", true)).toBeNull();
    for (const v of ["red; color: blue", "red !important", "{ }", "@media"]) expect(cssProblem(v, true)).not.toBeNull();
  });
});

describe("isColor e isFontStack", () => {
  it("cores em hex, funções de cor e transparent", () => {
    for (const c of ["#fff", "#ffff", "#a1b2c3", "#a1b2c3d4", "rgb(0 0 0 / 50%)", "rgba(1,2,3,0.5)", "hsl(200 50% 50%)", "oklch(70% 0.1 200)", "transparent"]) {
      expect(isColor(c)).toBe(true);
    }
  });
  it("recusa nome de cor, hex errado e o que não é cor", () => {
    for (const c of ["red", "#ggg", "#12345", "url(x)", "rgb(0 0 0); x", "var(--gold)", "rgb()", ""]) expect(isColor(c)).toBe(false);
  });
  it("pilha de fontes: famílias com ou sem aspas, separadas por vírgula", () => {
    expect(isFontStack('"Segoe UI", sans-serif')).toBe(true);
    expect(isFontStack("'Noto Sans JP', Arial")).toBe(true);
    expect(isFontStack("inherit")).toBe(true);
    for (const f of ["Arial;", 'a"b', "Arial, ", ",Arial", "x".repeat(201), "url(x)", "Arial !important"]) expect(isFontStack(f)).toBe(false);
  });
});

describe("compact", () => {
  it("do padrão, só a identificação", () => {
    expect(compact(DEFAULT)).toEqual({ format: FORMAT, id: "hextec", name: "Hextec", author: "Lobby Companion" });
  });
  it("guarda só o que difere e volta igual pelo normalize", () => {
    const t = ok({
      description: "Tema de teste",
      colors: { bg: "#000000", text: "#ffffff" },
      shape: { radius: 10 },
      tiers: { columns: ["rank", "name", "wr"] },
      overlay: { style: { skin: "glass" }, widgets: { cs: { variant: "ring", pos: [0.1, 0.1] } }, custom: [{ id: "x", node: { type: "text", text: "{time}" } }] },
      assets: { bg: PNG },
      css: ".a { color: red }",
      overlayCss: ".b { color: blue }",
    }).theme!;
    const c = compact(t);
    expect(c.colors).toEqual({ bg: "#000000", text: "#ffffff" });
    expect(c.shape).toEqual({ radius: 10 });
    expect(c).not.toHaveProperty("type");
    expect(c.overlay).toEqual({
      style: { skin: "glass" },
      widgets: { cs: { variant: "ring", pos: [0.1, 0.1] } },
      custom: [{ id: "x", node: { type: "text", text: "{time}" } }],
    });
    const back = normalize(c);
    expect(back.errors).toEqual([]);
    expect(back.warnings).toEqual([]);
    expect(back.theme).toEqual(t);
  });
});

describe("contrastNotes", () => {
  const theme = (colors: Record<string, string>, overlay: Record<string, string> = {}): Theme =>
    ok({ colors, overlay: { style: overlay } }).theme!;
  it("avisa texto ilegível sobre o fundo", () => {
    const notes = contrastNotes(theme({ text: "#101010", bg: "#000000" }));
    expect(notes).toContain("contrast: colors.text on colors.bg is 1.1:1; aim for 7:1");
  });
  it("mede o overlay com as cores dele ou as do tema", () => {
    expect(contrastNotes(theme({}, { text: "#000000", bg: "#000000" }))).toContain("contrast: overlay text on overlay bg is 1.0:1; aim for 7:1");
  });
  it("não mede cores que não sabe (hsl, fundo transparente)", () => {
    expect(contrastNotes(theme({ text: "hsl(0 0% 5%)", bg: "#000000" }))).toEqual([]);
    expect(contrastNotes(theme({ text: "#000000", bg: "rgb(0 0 0 / 50%)" })).some((n) => n.includes("colors.text on colors.bg"))).toBe(false);
  });
  it("cor semitransparente é misturada ao fundo antes de medir", () => {
    const notes = contrastNotes(theme({ text: "#ffffff10", bg: "#000000" }));
    expect(notes.some((n) => n.startsWith("contrast: colors.text on colors.bg"))).toBe(true);
  });
});
