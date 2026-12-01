// Loja de temas no navegador: temas inventados, com os mesmos casos da loja de verdade (com CSS, sem foto,
// já guardado, recusado pelo validador).
import type { StoreItem } from "./api";
import { compact, FORMAT, normalize } from "./theme/schema";

const make = (id: string, name: string, accent: string, extra: object = {}) =>
  ({ format: FORMAT, id, name, author: "Jogador", description: `Tema de exemplo ${name}.`, colors: { accent }, ...extra });
const THEMES: Record<string, ReturnType<typeof make>> = {
  "loja-azul": make("loja-azul", "Azul", "#4aa8ff", { app: { nav: "side", window: [960, 700] } }),
  "loja-verde": make("loja-verde", "Verde", "#4ad08a", { css: "[data-ui=\"match-row\"] { border-radius: 0; }" }),
  "loja-quebrado": make("loja-quebrado", "Quebrado", "#ff5a5a", { css: "a { background: url(x); }" }),
};

export async function mockStore(cmd: string, args: Record<string, unknown>): Promise<unknown> {
  if (cmd === "store_theme") return structuredClone(THEMES[args.id as string]);
  if (cmd === "store_image") return "";
  return Promise.all(Object.values(THEMES).map(async (th): Promise<StoreItem> => {
    const t = normalize(th).theme;
    const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(JSON.stringify(t ? compact(t) : th)));
    const hash = [...new Uint8Array(d)].slice(0, 8).map((b) => b.toString(16).padStart(2, "0")).join("");
    return { id: th.id, name: th.name, author: th.author, description: th.description, colors: ["#010a13", "#0a1428", th.colors.accent], css: "css" in th, file: `themes/${th.id}.${hash}.json`, hash, image: "", added: "2026-12-01", updated: "2026-12-01" };
  }));
}
