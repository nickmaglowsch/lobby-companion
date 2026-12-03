// Tema conferido (`normalize`) → CSS da página. Os valores dos campos já passaram pelo validador; o
// CSS próprio entra dentro de `@scope`, que não alcança o que tem `data-lc-safe`. Mesmo assim cada
// valor é conferido de novo aqui, sozinho: nenhum pode fechar a regra `:root{…}` nem abrir um texto
// que o valor seguinte fecharia.
import { cssProblem, isFont, OVERLAY_STYLE, SPEC, type Field, type Theme, type Values } from "./schema";

/** Sem desfoque não há filtro: mesmo zerado, ele muda o desenho do texto. */
const unit = (f: Field, v: unknown) => (f.v === "--backdrop" ? (v ? `blur(${v}px)` : "none") : f.kind === "number" ? `${v}${f.unit ?? ""}` : String(v));

/** Cores vazias ("herda"): o que vale no lugar. */
const INHERIT: Record<string, string> = {
  "--h-color": "var(--gold)", "--primary-bg": "var(--active)", "--primary-text": "var(--gold)", "--btn-bg": "var(--panel)",
  "--btn-border": "var(--gold-dim)", "--card-border": "var(--line)", "--topbar-bg": "var(--panel)",
  "--sb-thumb": "color-mix(in srgb, var(--muted) 35%, transparent)", "--sb-hover": "color-mix(in srgb, var(--muted) 60%, transparent)",
  "--sb-track": "transparent", "--focus": "var(--gold)", "--selection": "color-mix(in srgb, var(--gold) 35%, transparent)",
  "--input-bg": "var(--panel)", "--control-accent": "var(--gold)",
  "--o-bg": "var(--bg)", "--o-border": "color-mix(in srgb, var(--o-accent) 55%, transparent)", "--o-text": "var(--text)", "--o-muted": "var(--muted)",
  "--o-accent": "var(--gold)", "--o-good": "var(--good)", "--o-bad": "var(--enemy)", "--o-ally": "var(--ally)", "--o-enemy": "var(--enemy)", "--o-gold": "var(--card-gold)",
};

const value = (f: Field, v: unknown) => (v === "" ? INHERIT[f.v!] : unit(f, v));

function vars(spec: Record<string, Field>, values: Values): string[] {
  return Object.entries(spec)
    .filter(([, f]) => f.v)
    .map(([k, f]) => {
      const v = value(f, values[k]);
      return `${f.v}:${typeof v === "string" && !cssProblem(v, true) ? v : value(f, f.def)}`;
    });
}

/** Data URI que pode ir entre aspas num `url("…")`: só os caracteres do base64 e do `encodeURIComponent`. */
const safeUri = (s: string) => /^data:[a-z0-9/+.-]+(?:;base64)?,[\w%.!~*+/=-]*$/i.test(s);

/** SVG solto → data URI (o resto já vem como data URI conferida). */
export const assetUrl = (s: string) => (s.startsWith("<svg") ? `data:image/svg+xml,${encodeURIComponent(s).replace(/['()]/g, (c) => `%${c.charCodeAt(0).toString(16)}`)}` : s);

export function cssFor(t: Theme, overlay: boolean): string {
  const root = [
    ...Object.entries(SPEC).flatMap(([k, s]) => vars(s, (t as unknown as Record<string, Values>)[k])),
    ...vars(OVERLAY_STYLE, t.overlay.style),
    ...Object.entries(t.assets).filter(([, a]) => !isFont(a) && safeUri(assetUrl(a))).map(([k, a]) => `--asset-${k}:url("${assetUrl(a)}")`),
  ];
  const fonts = Object.entries(t.assets).filter(([, a]) => isFont(a) && safeUri(a))
    .map(([k, a]) => `@font-face{font-family:"${k}";src:url("${a}") format("woff2");font-display:swap}`);
  const own = overlay ? t.overlayCss : t.css;
  return [`:root{${root.join(";")}}`, ...fonts, own && `@scope (:root) to ([data-lc-safe]) {\n${own}\n}`].filter(Boolean).join("\n");
}

const STYLE_ID = "lc-theme";

/** Põe o tema na página (uma folha só, no fim do `head`). */
export function applyTheme(t: Theme, overlay: boolean) {
  let el = document.getElementById(STYLE_ID);
  if (!el) {
    el = document.createElement("style");
    el.id = STYLE_ID;
  }
  // Sempre a última: as folhas dos componentes carregam depois.
  document.head.appendChild(el);
  el.textContent = cssFor(t, overlay);
  const d = document.documentElement.dataset;
  d.nav = t.app.nav as string;
  d.navStyle = t.app.navStyle as string;
}
