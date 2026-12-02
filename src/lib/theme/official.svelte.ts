// Temas do próprio app: o principal (`hextec`) e o Voltagem. Não moram aqui: vêm do repositório
// `lobby-companion-themes`, onde só os code owners mudam os dois (`.github/CODEOWNERS` + `gate.mjs`).
// O build embute a cópia publicada na loja (`scripts/official-themes.mjs` → `./official/`, fora do
// git) para a primeira abertura sem internet; com o app aberto, o backend (`store.rs`) baixa a versão
// nova ao abrir e a cada 6 h, e a baixada vence a embutida. Sem nenhuma das duas, fica a base do schema.
import { api } from "$lib/api";
import { DEFAULT, normalize, type Theme } from "./schema";

/** Mesma lista do `store.rs` e do `scripts/official-themes.mjs`; o primeiro é o principal. */
export const OFFICIAL: readonly string[] = ["hextec", "voltagem"];
export const MAIN = OFFICIAL[0];

const files = import.meta.glob<unknown>("./official/*.json", { import: "default", eager: true });

/** Só temas válidos com um dos ids oficiais, na ordem da lista. */
function pick(raw: unknown[]): Theme[] {
  const list = raw.map((t) => normalize(t).theme).filter((t): t is Theme => !!t && OFFICIAL.includes(t.id));
  return OFFICIAL.map((id) => list.find((t) => t.id === id)).filter((t): t is Theme => !!t);
}

class Official {
  private got = $state.raw<Theme[]>(pick(Object.values(files)));
  /** O principal: o da loja, senão a base do schema (build sem a cópia). */
  main = $derived(this.got.find((t) => t.id === MAIN) ?? DEFAULT);
  /** Todos, o principal primeiro. */
  list = $derived([this.main, ...this.got.filter((t) => t.id !== MAIN)]);

  /** A cópia que o backend baixou da loja (vence a embutida). */
  async load() {
    const fresh = pick(await api.officialThemes().catch(() => []));
    if (fresh.length) this.got = pick([...fresh, ...this.got.filter((t) => !fresh.some((f) => f.id === t.id))]);
  }
}
export const official = new Official();

/** O tema oficial com este id (null = não é oficial ou ainda não chegou). */
export const officialTheme = (id: string) => official.list.find((t) => t.id === id) ?? null;
/** Id que pertence ao app: um arquivo seu com este nome não vale, mesmo antes de o tema chegar. */
export const isOfficialId = (id: string) => OFFICIAL.includes(id);
