// Partes puras do estúdio de temas: telas da prévia, texto do arquivo e as regras da loja para publicar.
import { beforeEach, describe, expect, it } from "vitest";
import type { StoreItem } from "$lib/types";
import { compact, DEFAULT, normalize, type Theme } from "$lib/theme/schema";
import { SCREENS } from "./screens";
import { studio, text } from "./state.svelte";
import { MIN_DESCRIPTION, store } from "./store.svelte";

const item = (over: Partial<StoreItem>): StoreItem => ({
  id: "x", name: "X", author: "alguém", description: "", colors: [], css: false, file: "x.json", hash: "0", image: "", added: "", updated: "", ...over,
});
const draft = (over: Partial<Theme>): Theme => ({ ...structuredClone(DEFAULT), id: "meu", name: "Meu", author: "eu", description: "Um tema de teste", ...over });

describe("SCREENS", () => {
  it("ids únicos e nome traduzido em toda tela", () => {
    expect(new Set(SCREENS.map((s) => s.id)).size).toBe(SCREENS.length);
    for (const s of SCREENS) {
      expect(s.label()).not.toMatch(/(^|· )[a-zA-Z]+\.[a-zA-Z.]+$/);
      expect(s.label().length).toBeGreaterThan(0);
    }
  });
  it("as do overlay pedem o overlay; as outras não", () => {
    for (const s of SCREENS) {
      const q = new URLSearchParams(s.query);
      expect(q.has("overlay"), s.id).toBe(s.group === "overlay");
      if (s.movable) expect(s.group).toBe("overlay");
    }
  });
});

describe("text", () => {
  it("é o JSON compacto, legível e de volta igual", () => {
    const th = normalize({ ...compact(DEFAULT), id: "t", colors: { bg: "#000000" } }).theme!;
    const s = text(th);
    expect(JSON.parse(s)).toEqual(compact(th));
    expect(s).toContain('\n  "colors": {\n    "bg": "#000000"\n  }');
    expect(normalize(JSON.parse(s)).theme).toEqual(th);
  });
});

describe("loja", () => {
  beforeEach(() => {
    store.items = [];
    store.query = "";
    studio.draft = draft({});
  });

  it("filtra pelo nome, autor ou descrição, sem diferença de maiúsculas", () => {
    store.items = [item({ id: "a", name: "Neon" }), item({ id: "b", author: "NeonFan" }), item({ id: "c", description: "tons de azul" })];
    store.query = "  NEON ";
    expect(store.shown.map((i) => i.id)).toEqual(["a", "b"]);
    store.query = "azul";
    expect(store.shown.map((i) => i.id)).toEqual(["c"]);
    store.query = "";
    expect(store.shown).toHaveLength(3);
  });
  it("publicar pede autor e uma descrição mínima", () => {
    expect(store.ready).toBe(true);
    studio.draft = draft({ author: "  " });
    expect(store.ready).toBe(false);
    studio.draft = draft({ description: "x".repeat(MIN_DESCRIPTION - 1) });
    expect(store.ready).toBe(false);
    studio.draft = draft({ description: `  ${"x".repeat(MIN_DESCRIPTION)}  ` });
    expect(store.ready).toBe(true);
  });
  it("a loja recusa imagens; desenhos SVG e fontes woff2 passam", () => {
    studio.draft = draft({ assets: { a: "<svg></svg>", f: "data:font/woff2;base64,AA" } });
    expect(store.noPictures).toBe(true);
    studio.draft = draft({ assets: { a: "data:image/png;base64,AA" } });
    expect(store.noPictures).toBe(false);
    expect(store.ready).toBe(false);
  });
  it("id já publicado por outra pessoa não pode ser usado", () => {
    store.items = [item({ id: "meu", author: "outra pessoa" })];
    expect(store.taken).toBe(true);
    expect(store.ready).toBe(false);
    store.items = [item({ id: "meu", author: " eu " })];
    expect(store.taken).toBe(false);
  });
});
