// Tema em uso nesta janela. O backend guarda os arquivos e diz qual está escolhido; quem confere e
// aplica é sempre a janela (`normalize` → `applyTheme`), mesmo com um arquivo trocado à mão na pasta.
import { api } from "$lib/api";
import { mocked, preview, screen } from "$lib/env";
import { applyTheme } from "./apply";
import { official, officialTheme } from "./official.svelte";
import { normalize, type Theme } from "./schema";

class ThemeState {
  t = $state.raw<Theme>(official.main);
  /** Tema com CSS próprio que não é um dos oficiais: ele poderia disfarçar ou esticar um botão, então os
   *  cliques que agem no cliente (ban e pré-seleção) pedem confirmação. */
  confirmActions = $derived(!!this.t.css && !official.list.includes(this.t));

  set(t: Theme) {
    this.t = t;
    // O estúdio não veste o tema: continua legível com qualquer um.
    applyTheme(screen === "studio" ? official.main : t, screen === "overlay");
  }

  /** Tema escolhido → um dos oficiais (da loja) ou o arquivo do usuário; inválido ou apagado, o principal. */
  async load() {
    // Os dois pedidos juntos: a primeira tela espera por eles.
    const active = api.activeTheme();
    active.catch(() => {});
    await official.load();
    try {
      const { id, theme } = await active;
      this.set(officialTheme(id) ?? (theme ? normalize(theme).theme : null) ?? official.main);
    } catch {
      this.set(official.main);
    }
  }
}
export const theme = new ThemeState();

const BLANK = `data:image/svg+xml,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="#808080" fill-opacity=".35" d="M0 0h8v8H0z"/></svg>')}`;

/** Aplica o tema antes da primeira tela e acompanha as trocas. */
export async function startTheme() {
  theme.set(official.main);
  if (preview) {
    const take = (raw: unknown) => {
      const t = normalize(raw).theme;
      if (t) theme.set(t);
    };
    window.addEventListener("message", (e) => {
      if (e.origin === location.origin && e.source === window.parent && e.data?.kind === "lc-theme") take(e.data.theme);
    });
    // Sem a cópia dos ícones do cliente (app recém-instalado), um quadrado no lugar de imagem quebrada.
    document.addEventListener("error", (e) => {
      if (e.target instanceof HTMLImageElement && !e.target.src.startsWith("data:")) e.target.src = BLANK;
    }, true);
    take((window.parent as unknown as { __lcTheme?: unknown }).__lcTheme);
    return;
  }
  if (screen === "studio") {
    // O estúdio veste o principal e lista os oficiais: acompanha a loja como as outras janelas.
    const refresh = () => official.load().then(() => theme.set(official.main));
    await refresh();
    if (!mocked) api.onTheme(() => void refresh());
    return;
  }
  await theme.load();
  if (!mocked) api.onTheme(() => void theme.load());
}
