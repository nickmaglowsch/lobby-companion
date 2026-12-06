// Tema → CSS da página (`apply.ts`): cada valor é conferido de novo, sozinho, antes de entrar no `:root`.
import { describe, expect, it } from "vitest";
import { assetUrl, cssFor } from "./apply";
import { DEFAULT, FORMAT, normalize, OVERLAY_STYLE, SPEC, type Theme } from "./schema";

const make = (raw: Record<string, unknown>): Theme => {
  const r = normalize({ format: FORMAT, id: "t", name: "T", ...raw });
  expect(r.errors).toEqual([]);
  return r.theme!;
};
/** Declarações do `:root{…}`, como mapa variável → valor. */
const rootVars = (css: string) => {
  const m = /^:root\{(.*?)\}$/m.exec(css);
  expect(m).not.toBeNull();
  const out = new Map<string, string>();
  // Valores podem ter ";" só dentro de data URI entre aspas (que não têm ";" fora do "base64").
  for (const d of m![1].split(/;(?=--)/)) {
    const i = d.indexOf(":");
    out.set(d.slice(0, i), d.slice(i + 1));
  }
  return out;
};

describe("cssFor", () => {
  it("põe toda variável do schema no :root, uma vez", () => {
    const vars = rootVars(cssFor(DEFAULT, false));
    const expected = [...Object.values(SPEC).flatMap((s) => Object.values(s)), ...Object.values(OVERLAY_STYLE)].filter((f) => f.v).map((f) => f.v!);
    expect([...vars.keys()].sort()).toEqual([...expected].sort());
  });
  it("usa os valores do tema, com a unidade do campo", () => {
    const vars = rootVars(cssFor(make({ colors: { bg: "#123456" }, shape: { radius: 10, gap: 1.2 }, effects: { speed: 0.3 } }), false));
    expect(vars.get("--bg")).toBe("#123456");
    expect(vars.get("--r-md")).toBe("10px");
    expect(vars.get("--gap")).toBe("1.2");
    expect(vars.get("--speed")).toBe("0.3s");
  });
  it("cor vazia herda da cor que vale no lugar", () => {
    const vars = rootVars(cssFor(DEFAULT, false));
    expect(vars.get("--h-color")).toBe("var(--gold)");
    expect(vars.get("--btn-border")).toBe("var(--gold-dim)");
    expect(vars.get("--sb-track")).toBe("transparent");
    // Nenhuma variável fica vazia ou "undefined".
    for (const [k, v] of vars) {
      expect(v, k).toMatch(/\S/);
      expect(v, k).not.toContain("undefined");
    }
  });
  it("desfoque zero desliga o filtro", () => {
    expect(rootVars(cssFor(DEFAULT, false)).get("--backdrop")).toBe("none");
    expect(rootVars(cssFor(make({ effects: { blur: 8 } }), false)).get("--backdrop")).toBe("blur(8px)");
  });
  it("valor adulterado (que passou por fora do validador) não fecha a regra: vira o padrão", () => {
    const t = structuredClone(DEFAULT);
    t.colors.bg = "red;}body{display:none";
    t.effects.shadow = "0 0 1px red} :root{--x:url(https://x.example/)";
    t.type.family = "x;}@import 'y'";
    const css = cssFor(t, false);
    const vars = rootVars(css);
    expect(vars.get("--bg")).toBe(DEFAULT.colors.bg);
    expect(vars.get("--shadow")).toBe(DEFAULT.effects.shadow);
    expect(vars.get("--font")).toBe(DEFAULT.type.family);
    expect(css).not.toContain("display:none");
    expect(css).not.toContain("url(https");
    expect(css).not.toContain("@import");
  });
  it("o CSS próprio entra dentro do @scope, que não alcança o data-lc-safe", () => {
    const t = make({ css: ".a { color: red }", overlayCss: ".b { color: blue }" });
    expect(cssFor(t, false)).toContain("@scope (:root) to ([data-lc-safe]) {\n.a { color: red }\n}");
    expect(cssFor(t, true)).toContain("@scope (:root) to ([data-lc-safe]) {\n.b { color: blue }\n}");
    expect(cssFor(t, false)).not.toContain(".b {");
    expect(cssFor(DEFAULT, false)).not.toContain("@scope");
  });
  it("o overlay usa as cores dele", () => {
    const vars = rootVars(cssFor(make({ overlay: { style: { bg: "#111111" } } }), true));
    expect(vars.get("--o-bg")).toBe("#111111");
    expect(rootVars(cssFor(DEFAULT, true)).get("--o-bg")).toBe("var(--bg)");
  });
});

describe("assets", () => {
  const SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path d="M0 0h8v8H0z" fill="#fff"/><text>(\'a\')</text></svg>';
  const PNG = "data:image/png;base64,iVBORw0KGgo=";
  const FONT = "data:font/woff2;base64,d09GMgAB";

  it("assetUrl transforma SVG solto em data URI sem aspas simples nem parênteses", () => {
    const u = assetUrl(SVG);
    expect(u.startsWith("data:image/svg+xml,")).toBe(true);
    expect(u).not.toMatch(/['()"<> ]/);
    expect(decodeURIComponent(u.slice("data:image/svg+xml,".length))).toBe(SVG);
    expect(assetUrl(PNG)).toBe(PNG);
  });
  it("imagens viram --asset-<nome> e fontes viram @font-face", () => {
    const css = cssFor(make({ assets: { logo: SVG, bg: PNG, letra: FONT } }), false);
    const vars = rootVars(css);
    expect(vars.get("--asset-logo")).toBe(`url("${assetUrl(SVG)}")`);
    expect(vars.get("--asset-bg")).toBe(`url("${PNG}")`);
    expect(vars.has("--asset-letra")).toBe(false);
    expect(css).toContain(`@font-face{font-family:"letra";src:url("${FONT}") format("woff2");font-display:swap}`);
  });
  it("asset adulterado que sairia das aspas não entra", () => {
    const t = structuredClone(DEFAULT);
    t.assets = { a: 'data:image/png;base64,AAAA") } body { display:none } x("', b: 'data:font/woff2;base64,AA"' };
    const css = cssFor(t, false);
    expect(css).not.toContain("--asset-a");
    expect(css).not.toContain("@font-face");
    expect(css).not.toContain("display:none");
  });
});
