// Busca de campeão pelo nome: acentos e pontuação não importam ("kaisa" acha Kai'Sa), vale o nome
// interno do cliente ("monkeyking" acha Wukong) e as iniciais ("mf" acha Miss Fortune).

export interface Named { name: string; alias: string }

/** Só letras e números, sem acento: "Kai'Sa" → "kaisa". */
export const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");
const words = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);

/** Palavras do nome interno do cliente, pelas maiúsculas: "MissFortune" → miss, fortune; "JarvanIV" → jarvan, iv. */
const aliasWords = (alias: string) => words(alias.replace(/(\p{Ll})(\p{Lu})/gu, "$1 $2"));
/** Iniciais de um nome de mais de uma palavra; o "IV" do Jarvan vale 4 ("j4"). */
const initials = (ws: string[]) => (ws.length > 1 ? ws.map((w) => (w === "iv" ? "4" : w[0])).join("") : "");

/** Apelidos que as iniciais não dão, pelo nome interno do cliente (vale em qualquer idioma).
 *  Só os bem conhecidos. */
const NICKNAMES: Record<string, string[]> = {
  Warwick: ["ww"],
  Leblanc: ["lb"],
  Gangplank: ["gp"],
  AurelionSol: ["asol"],
  Ezreal: ["ez"],
};

/** Quanto o campeão combina com a busca já em `plain` (menor = melhor; `null` = não combina). */
export function score(c: Named, q: string): number | null {
  if (!q) return null;
  const name = plain(c.name);
  const alias = plain(c.alias);
  if (name === q || alias === q) return 0;
  if (name.startsWith(q)) return 1;
  const ws = words(c.name);
  if (ws.some((w) => w.startsWith(q))) return 2;
  if (alias.startsWith(q)) return 3;
  // Iniciais do nome no idioma ou do nome interno ("mf" acha 厄运小姐 pelo MissFortune) e apelidos.
  if (q.length >= 2 && [initials(ws), initials(aliasWords(c.alias)), ...(NICKNAMES[c.alias] ?? [])].some((s) => s && s.startsWith(q))) return 4;
  if (name.includes(q)) return 5;
  return null;
}

/** Combina com o texto digitado (filtro de lista: texto vazio deixa todos). */
export const matches = (c: Named, text: string) => {
  const q = plain(text);
  return !q || score(c, q) !== null;
};

/** O melhor para o texto digitado (Enter numa busca), ou nenhum. */
export const findChampion = <T extends Named>(list: T[], text: string): T | undefined => searchChampions(list, text, 1)[0];

/** Os que combinam, do melhor para o pior (empate: a ordem da lista, que já vem por nome). */
export function searchChampions<T extends Named>(list: T[], text: string, max: number): T[] {
  const q = plain(text);
  if (!q) return [];
  return list
    .map((c, i) => ({ c, i, s: score(c, q) }))
    .filter((r): r is { c: T; i: number; s: number } => r.s !== null)
    .sort((a, b) => a.s - b.s || a.i - b.i)
    .slice(0, max)
    .map((r) => r.c);
}
