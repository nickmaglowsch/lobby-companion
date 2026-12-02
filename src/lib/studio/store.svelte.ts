// Loja de temas (`store.rs`): o catálogo do repositório lobby-companion-themes. Só é lido com a loja
// aberta. O tema baixado passa pelo mesmo `normalize` de qualquer outro antes de ser mostrado ou guardado.
import { api, type StoreItem } from "$lib/api";
import { t } from "$lib/i18n/index.svelte";
import { isOfficialId } from "$lib/theme/official.svelte";
import { compact, normalize, type Theme } from "$lib/theme/schema";
import { studio, text } from "./state.svelte";

const REPO = "https://github.com/nickmaglowsch/lobby-companion-themes";
export const MIN_DESCRIPTION = 10;

/** Igual ao `hashOf` do repositório de temas: os 16 primeiros dígitos do SHA-256 do JSON compacto. */
async function hashOf(th: Theme): Promise<string> {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(JSON.stringify(compact(th))));
  return [...new Uint8Array(d)].slice(0, 8).map((b) => b.toString(16).padStart(2, "0")).join("");
}

class Store {
  open = $state(false);
  items = $state.raw<StoreItem[]>([]);
  loading = $state(false);
  error = $state("");
  query = $state("");
  /** Tema da loja em prévia, ainda não guardado (o desenho dele é o `studio.trial`). */
  item = $state.raw<StoreItem | null>(null);
  busy = $state("");
  /** Pediu para trocar um tema seu: só no segundo clique. */
  replacing = $state(false);
  publishing = $state(false);
  /** Hash de cada tema seu, para saber o que já está aí. */
  private own = $state.raw<Record<string, string>>({});

  shown = $derived.by(() => {
    const q = this.query.trim().toLowerCase();
    return this.items.filter((i) => !q || `${i.name} ${i.author} ${i.description}`.toLowerCase().includes(q));
  });

  async show() {
    this.open = true;
    this.back();
    await this.load(false);
  }
  close() {
    this.open = false;
    this.back();
  }
  back() {
    this.item = null;
    this.replacing = false;
    studio.trial = null;
  }

  async load(force: boolean) {
    this.loading = true;
    this.error = "";
    try {
      const items = await api.storeItems(force);
      this.items = items.filter((i) => !isOfficialId(i.id)).sort((a, b) => b.added.localeCompare(a.added) || a.name.localeCompare(b.name));
    } catch (e) {
      this.error = String(e);
    }
    this.loading = false;
  }

  /** Chamado quando a lista dos seus temas muda. */
  async hashes() {
    const own = studio.rows.filter((r) => !r.builtin && r.theme);
    this.own = Object.fromEntries(await Promise.all(own.map(async (r) => [r.id, await hashOf(r.theme!)] as const)));
  }
  status(i: StoreItem): "new" | "same" | "differs" {
    if (!studio.rows.some((r) => r.id === i.id)) return "new";
    return this.own[i.id] === i.hash ? "same" : "differs";
  }

  async preview(i: StoreItem) {
    this.busy = i.id;
    try {
      const r = normalize(await api.storeTheme(i.id));
      if (!r.theme || r.theme.id !== i.id) studio.say(t("themes.cannotRead"));
      else if (this.open) {
        this.item = i;
        this.replacing = false;
        studio.trial = r.theme;
      }
    } catch (e) {
      studio.say(String(e));
    }
    this.busy = "";
  }

  async add(use: boolean, withCss: boolean) {
    const i = this.item;
    if (!i || !studio.trial) return;
    const th: Theme = withCss ? studio.trial : { ...studio.trial, css: "", overlayCss: "" };
    const row = studio.rows.find((r) => r.id === i.id);
    // Um tema seu com o mesmo id (editado, de outra versão ou um arquivo quebrado) não some sem avisar.
    const same = row?.theme && text(row.theme) === text(th);
    if (row && !same && !this.replacing) {
      this.replacing = true;
      return;
    }
    this.replacing = false;
    if (same || (await studio.keep(th))) {
      if (use || studio.active === th.id) await studio.choose(th);
      else studio.say(t("themes.savedAs", { name: th.name }));
    }
  }

  /** Abre uma denúncia no repositório, no navegador: quem escreve e manda é a pessoa. */
  report() {
    if (this.item) api.openUrl(`${REPO}/issues/new?title=${encodeURIComponent(`Report: ${this.item.id}`)}`);
  }

  // ----- publicar -----
  startPublish() {
    this.publishing = true;
    if (!this.items.length) void this.load(false);
  }
  private published = $derived(this.items.find((i) => i.id === studio.draft.id));
  /** Outro tema da loja, de outra pessoa, já usa este id: publicar seria mexer no dela. */
  taken = $derived(!!this.published && this.published.author.trim() !== studio.draft.author.trim());
  /** A loja só aceita desenhos SVG: ninguém olha o tema antes, e foto ou fonte um robô não julga. */
  /** A loja recusa imagens; desenhos SVG e fontes woff2 passam (`rules.mjs` do repositório de temas). */
  noPictures = $derived(Object.values(studio.draft.assets).every((a) => a.startsWith("<svg") || a.startsWith("data:font/woff2;")));
  ready = $derived(!!studio.draft.author.trim() && studio.draft.description.trim().length >= MIN_DESCRIPTION && !this.taken && this.noPictures);
  /** Só copia e abre a página: quem cola e manda é a pessoa, com a conta dela. */
  async publish() {
    const th = $state.snapshot(studio.draft) as Theme;
    const { theme } = normalize(compact(th));
    if (!theme || !this.ready) return studio.say(t("themes.invalid"));
    await studio.copy(`${text(theme)}\n`);
    const file = `themes/${theme.id}.json`;
    api.openUrl(this.published ? `${REPO}/edit/main/${file}` : `${REPO}/new/main?filename=${file}`);
    this.publishing = false;
  }
}

export const store = new Store();

// ----- fotos: poucas por vez, e só as que aparecem na tela -----
const images = new Map<string, Promise<string>>();
let running = 0;
const waiting: (() => void)[] = [];
export function image(i: StoreItem): Promise<string> {
  const key = `${i.id}.${i.hash}`;
  let p = images.get(key);
  if (!p) {
    p = (async () => {
      if (running >= 4) await new Promise<void>((r) => waiting.push(r));
      running++;
      try {
        return await api.storeImage(i.id);
      } catch {
        images.delete(key);
        return "";
      } finally {
        running--;
        waiting.shift()?.();
      }
    })();
    images.set(key, p);
  }
  return p;
}
