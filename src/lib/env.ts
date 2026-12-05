// Onde a página está rodando: no app, no navegador (`npm run dev`) ou numa prévia do estúdio de temas.

const browser = typeof window !== "undefined";
const q = browser ? new URLSearchParams(location.search) : new URLSearchParams();

/** Prévia do estúdio: um iframe desta mesma origem, com dados de exemplo e sem falar com o backend. */
export const preview = browser && q.has("previa") && window.parent !== window;
/** Fora do Tauri (navegador com `npm run dev`). Na prévia, quem diz é a página do estúdio. */
export const devBrowser = import.meta.env.DEV && browser && !("__TAURI_INTERNALS__" in (preview ? window.parent : window));
/** Dados sintéticos (`mock.ts`) no lugar do backend. No build o mock só é usado pelas prévias. */
export const mocked = preview || devBrowser;
/** Parâmetros do endereço que escolhem a tela: só valem no navegador e na prévia. */
export const query = mocked ? q : new URLSearchParams();

export type Screen = "main" | "overlay" | "studio" | "web";
export const screen: Screen = !browser ? "main"
  : location.hash === "#overlay" || query.has("overlay") ? "overlay"
  : location.hash === "#themes" || query.has("estudio") ? "studio"
  : location.hash.startsWith("#web=") || query.has("web") ? "web" : "main";
/** Barra de um widget de navegador (`web.rs`): o id dele (`#web=<id>`; no navegador, `?web=<id>`). */
export const webId = screen === "web" ? Number(location.hash.startsWith("#web=") ? location.hash.slice(5) : query.get("web")) || 0 : 0;
