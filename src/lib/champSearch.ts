// Busca de campeão pelo nome: acentos e pontuação não importam ("kaisa" acha Kai'Sa), vale o nome
// interno do cliente ("monkeyking" acha Wukong) e as iniciais ("mf" acha Miss Fortune).

export interface Named { name: string; alias: string }

/** Só letras e números, sem acento: "Kai'Sa" → "kaisa". */
export const plain = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]+/gu, "");
const words = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);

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
  // Iniciais; o "IV" do Jarvan vale 4 ("j4").
  if (ws.length > 1 && q.length >= 2 && ws.map((w) => (w === "iv" ? "4" : w[0])).join("").startsWith(q)) return 4;
  if (name.includes(q)) return 5;
  return null;
}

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
