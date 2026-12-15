// Textos das telas inicial e de fim de partida: elo, fila, duração, métricas e pontos a melhorar.
import { i18n, fixed, laneName, num, pct, pts, t } from "$lib/i18n/index.svelte";
import type { Averages, DeathKind, Habit, MatchLine, Objective, Review, ReviewDeath, ReviewMetric, ReviewRow, ReviewTip } from "$lib/types";

const ROMAN = ["", "I", "II", "III", "IV", "V"];
const TIERS = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER"];

/** "GOLD" ou "gold" → "Ouro"; "master_plus" → "Mestre+". */
export const tierName = (tier: string) => (tier.includes("_") ? t(`tier.${tier}`) : t(`rank.${tier.toUpperCase()}`));
/** "Ouro III". */
export const rankName = (r: { tier: string; division: number }) =>
  r.division ? `${tierName(r.tier)} ${ROMAN[r.division]}` : tierName(r.tier);
/** Elo em que os pontos caem (para o eixo do gráfico): a cada 100, uma divisão. */
export function pointsName(p: number): string {
  if (p >= 2800) return tierName("MASTER");
  const tier = Math.max(0, Math.floor(p / 400));
  return `${tierName(TIERS[tier])} ${ROMAN[4 - Math.floor((p % 400) / 100)]}`;
}
/** Elo ("EMERALD") em que os pontos caem; do Mestre para cima, "MASTER". */
export const pointsTier = (p: number) => TIERS[Math.min(7, Math.max(0, Math.floor(p / 400)))];
/** Nome curto para o eixo, como no Blitz: "E2", "P4"; no Mestre, só a inicial, e acima dele (não há
 *  divisões) com o PdL: "M300". As iniciais são as do inglês em todos os idiomas (em português,
 *  Prata e Platina começariam com P). */
export function pointsShort(p: number): string {
  const first = pointsTier(p)[0];
  if (p >= 2800) return p > 2800 ? `${first}${p - 2800}` : first;
  return `${first}${4 - Math.floor((Math.max(0, p) % 400) / 100)}`;
}
/** Elo como número, igual ao `profile::points` do Rust: 100 por divisão, 400 por elo. A V (até 2018)
 *  fica 100 abaixo da IV; no Ferro, que nunca a teve, vale a IV. */
export function rankPoints(r: { tier: string; division: number; lp: number }): number {
  const tier = TIERS.indexOf(r.tier.toUpperCase());
  const at = tier < 0 ? 7 : tier;
  const lowest = at === 0 ? 4 : 5;
  return at * 400 + (at < 7 ? (4 - Math.min(lowest, Math.max(1, r.division))) * 100 : 0) + r.lp;
}

/** Largura do maior texto, na fonte do tema (espaço dos nomes no eixo do gráfico). */
export function textWidth(list: string[], px: number): number {
  const c = document.createElement("canvas").getContext("2d");
  const css = getComputedStyle(document.documentElement);
  if (c) c.font = `${px * (parseFloat(css.getPropertyValue("--fs")) || 1)}px ${css.getPropertyValue("--font") || "sans-serif"}`;
  return Math.ceil(Math.max(0, ...list.map((s) => c?.measureText(s).width ?? 0)));
}

export function queueName(queue: number): string {
  if (queue === 420) return t("scout.solo");
  if (queue === 440) return t("scout.flex");
  if ([400, 430, 480, 490].includes(queue)) return t("queue.normal");
  if (queue === 450) return t("mode.aram");
  if ([2400, 2401, 2403, 2405, 2410].includes(queue)) return t("mode.mayhem");
  return t("queue.other");
}

/** Segundos → "27:26". */
export const clock = (sec: number) => `${Math.floor(sec / 60)}:${String(Math.floor(sec % 60)).padStart(2, "0")}`;
/** Milissegundos → "27:26". */
export const at = (ms: number) => clock(Math.floor(ms / 1000));

/** "há 2 horas" no idioma da janela. */
export function ago(ms: number): string {
  const f = new Intl.RelativeTimeFormat(i18n.tag, { numeric: "auto", style: "short" });
  const min = Math.round((ms - Date.now()) / 60000);
  if (min > -60) return f.format(Math.min(min, 0), "minute");
  const h = Math.round(min / 60);
  return h > -24 ? f.format(h, "hour") : f.format(Math.round(h / 24), "day");
}
/** "hoje", "ontem", "há 3 dias" (dia do calendário); depois de uma semana, a data. */
export function dayName(ms: number): string {
  const midnight = (x: number) => new Date(x).setHours(0, 0, 0, 0);
  const days = Math.round((midnight(Date.now()) - midnight(ms)) / 86_400_000);
  return days < 7 ? new Intl.RelativeTimeFormat(i18n.tag, { numeric: "auto" }).format(-Math.max(0, days), "day") : date(ms);
}
export const date = (ms: number) => new Intl.DateTimeFormat(i18n.tag, { day: "numeric", month: "short" }).format(ms);
/** Com o ano: "6 de jan. de 2026". */
export const fullDate = (ms: number) => new Intl.DateTimeFormat(i18n.tag, { day: "numeric", month: "short", year: "numeric" }).format(ms);
export const day = (ms: number) => new Intl.DateTimeFormat(i18n.tag, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }).format(ms);

const SHARES = ["kp", "damageShare"];
const RATES = ["cs", "vision"];
/** Número de uma métrica, do jeito dela. */
export function statValue(id: string, v: number): string {
  if (SHARES.includes(id)) return pct(v * 100);
  if (RATES.includes(id)) return fixed(v, 1);
  if (id === "deaths" || id === "takedowns") return Number.isInteger(v) ? num(v) : fixed(v, 1);
  return num(Math.round(v));
}
export const statName = (id: string) => t(`stat.${id}`);
export const kda = (k: number, d: number, a: number) => fixed((k + a) / Math.max(1, d), 2);
export const objectiveName = (o: Objective) => t(`objective.${o}`);
export const zoneName = (z: string) => (["top", "middle"].includes(z) ? laneName(z) : t(`zone.${z}`));

/** Objetivos repetidos juntos: "Dragão, Torre ×2". */
export function objectiveList(list: Objective[]): string {
  const n = new Map<Objective, number>();
  for (const o of list) n.set(o, (n.get(o) ?? 0) + 1);
  return [...n].map(([o, c]) => objectiveName(o) + (c > 1 ? ` ×${c}` : "")).join(", ");
}

/** Com o que um ponto se compara: "média de Platina", "sua média", "oponente de rota". */
export const againstName = (r: Review, against: ReviewTip["against"]) =>
  against === "reference" && r.reference ? t("review.vsReference", { tier: tierName(r.reference.tier) }) : t(`review.vs.${against}`);

/** Métricas comparadas (o resto são momentos da partida, cada um com o seu texto). */
const COMPARED = ["cs", "damage", "deaths", "kp", "vision"];
/** [título, explicação] de um ponto. */
/** Pontos que falam das suas mortes (`TipId::about_deaths`): levam ao mapa das mortes. */
export const DEATH_TIPS = ["deaths", "costlyDeath", "earlyDeaths", "objectiveDeaths", "caught"];
export const deathKindName = (k: DeathKind) => t(`review.kind.${k}`);
/** Ouro com sinal ("−1.259 de ouro") e a chance em pontos ("−11,1% de chance"). */
export const goldText = (n: number) => t("review.gold", { n: pts(n, 0) });
export const chanceText = (n: number) => t("review.chance", { n: `${pts(n * 100, 1)}%` });

/** O que uma morte entregou, item por item ("abate 495", "~7 tropas 139"…). */
export function lossParts(d: ReviewDeath): string[] {
  const l = d.loss;
  const g = (n: number) => num(Math.round(n));
  return [
    l.kill ? t("review.loss.kill", { n: g(l.kill) }) : "",
    l.csGold ? t("review.loss.cs", { n: fixed(l.cs, 0), gold: g(l.csGold) }) : "",
    l.towers ? t("review.loss.towers", { n: l.towers, gold: g(l.towerGold) }) : "",
    l.allies ? t("review.loss.allies", { n: l.allies, gold: g(l.alliesGold) }) : "",
    d.lost ? `→ ${objectiveName(d.lost)}` : "",
  ].filter(Boolean);
}

export function tipText(r: Review, tip: ReviewTip, good: boolean): [string, string] {
  if (COMPARED.includes(tip.id)) {
    const title = t("review.compare", {
      stat: statName(tip.id), value: statValue(tip.id, tip.value), target: statValue(tip.id, tip.target), against: againstName(r, tip.against),
    });
    const missing = Math.round((tip.target - tip.value) * (r.duration / 60));
    return [title, good ? "" : t(`review.hint.${tip.id}`, { n: missing })];
  }
  const times = tip.times.map(at).join(", ");
  switch (tip.id) {
    case "thrown": return [t("review.tip.thrown", { win: pct(tip.value * 100), time: times }), t("review.hint.thrown")];
    case "costlyDeath": {
      const d = r.deaths.find((x) => x.t === tip.times[0]);
      return [t("review.tip.costlyDeath", { time: times, kind: d ? deathKindName(d.kind) : "" }), ""];
    }
    case "farmDrop": return [t("review.tip.farmDrop", { before: fixed(tip.target, 1), after: fixed(tip.value, 1) }), t("review.hint.farmDrop")];
    case "controlWards": return [t("review.tip.controlWards", { n: tip.target }), t("review.hint.controlWards")];
    case "laneGold": return [t("review.tip.laneGold", { diff: pts(tip.value, 0) }), good ? "" : t("review.hint.laneGold")];
    case "laneCs": return [t("review.tip.laneCs", { diff: pts(tip.value, 0) }), good ? "" : t("review.hint.laneCs")];
    default: return [t(`review.tip.${tip.id}`, { n: tip.value, total: tip.target, times }), t(`review.hint.${tip.id}`)];
  }
}

/** Partidas a menos que isto uma da outra são a mesma sessão; acabada há mais que isto, ela já passou. */
export const SESSION_GAP = 60 * 60_000;
/** Derrotas ranqueadas seguidas na sessão que já levam à sugestão de pausa. */
export const STREAK_MIN = 3;
const RANKED_QUEUES = [420, 440];
/** A sessão de agora: W–L (sem refeitas), saldo de PdL (das que têm o aviso) e as derrotas ranqueadas seguidas no fim dela. */
export interface Session { games: MatchLine[]; wins: number; losses: number; lp: number | null; streak: number }

/** A sessão de agora: as partidas mais novas em que cada uma começou menos de `SESSION_GAP` depois
 *  do fim da anterior, se a última acabou há menos que isso (atravessa a meia-noite, ao contrário
 *  dos dias do histórico). `null` = não há sessão agora. Só os seus números, sem nota. */
export function session(games: MatchLine[], now: number): Session | null {
  const end = (g: MatchLine) => g.created + g.duration * 1000;
  const sorted = games.toSorted((a, b) => b.created - a.created);
  if (!sorted.length || now - end(sorted[0]) >= SESSION_GAP) return null;
  const list = [sorted[0]];
  for (const g of sorted.slice(1)) {
    if (list.at(-1)!.created - end(g) >= SESSION_GAP) break;
    list.push(g);
  }
  const played = list.filter((g) => !g.remake);
  if (!played.length) return null;
  const wins = played.filter((g) => g.win).length;
  const withLp = played.filter((g) => g.lp);
  let streak = 0;
  for (const g of played.filter((x) => RANKED_QUEUES.includes(x.queue))) {
    if (g.win) break;
    streak++;
  }
  return { games: list, wins, losses: played.length - wins, lp: withLp.length ? withLp.reduce((a, g) => a + g.lp!.delta, 0) : null, streak };
}

/** Hábitos na tela inicial: os mais frequentes (`review::recurring` já manda em ordem). */
export const HOME_HABITS = 2;
/** O hábito do mesmo tipo de um ponto da análise: o ponto se repete nas últimas partidas. */
export const habitFor = (list: Habit[] | undefined, id: string) => list?.find((h) => h.id === id && h.games > 0);
/** "Em 6 das suas últimas 15 partidas". */
export const habitText = (h: Habit) => t("home.habitIn", { n: h.games, total: h.total });
export const habitName = (id: string) => t(`home.habit.${id}`);

/** 12.345 → "12,3k"; até 999, o número inteiro. */
export const compact = (v: number) => (Math.abs(v) < 1000 ? num(Math.round(v)) : `${fixed(v / 1000, Math.abs(v) < 100000 ? 1 : 0)}k`);

export type Base = "reference" | "opponent" | "usual";
/** Diferença (em fração) que já conta, a mesma de `review.rs` (`MARGIN`). */
export const MARGIN = 0.12;
/** Diferença que já conta, a mesma de `review.rs` (12%; nas mortes, também mais de 1,5). */
export function against(m: ReviewMetric, base: Base): "good" | "even" | "bad" {
  const other = m[base];
  if (other === null || other <= 0) return "even";
  if (m.id === "deaths" && Math.abs(m.mine - other) < 1.5) return "even";
  const gain = (m.mine / other - 1) * (m.lowerBetter ? -1 : 1);
  return gain >= MARGIN ? "good" : gain <= -MARGIN ? "bad" : "even";
}

/** Seus campeões: linha com menos partidas que isto fica de fora; cor só a partir de `POOL_COLOR`. */
export const POOL_MIN = 3;
export const POOL_COLOR = 5;
/** Números de um grupo de partidas suas. `wr` de 0 a 1; `lp` = saldo das que têm o aviso de PdL. */
export interface PoolStats { games: number; wins: number; losses: number; wr: number; kda: number; csMin: number; lp: number | null }
/** Um campeão numa rota, com a cor de cada número contra a sua média nas mesmas partidas. */
export interface PoolRow extends PoolStats { champion: number; lane: string; tone: Record<"wr" | "kda" | "csMin", "up" | "down" | "">; }

function poolStats(list: MatchLine[]): PoolStats {
  const sum = (f: (g: MatchLine) => number) => list.reduce((a, g) => a + f(g), 0);
  const wins = list.filter((g) => g.win).length;
  const withLp = list.filter((g) => g.lp);
  return {
    games: list.length, wins, losses: list.length - wins, wr: list.length ? wins / list.length : 0,
    // Sem mortes, divide por 1 (como o `kda` da janela).
    kda: (sum((g) => g.kills) + sum((g) => g.assists)) / Math.max(1, sum((g) => g.deaths)),
    csMin: sum((g) => g.cs) / Math.max(1, sum((g) => g.duration) / 60),
    lp: withLp.length ? withLp.reduce((a, g) => a + g.lp!.delta, 0) : null,
  };
}

/** Cor de um número contra a sua média: só com `POOL_COLOR` partidas e `MARGIN` de diferença. */
function poolTone(mine: number, all: number, games: number): "up" | "down" | "" {
  if (games < POOL_COLOR || all <= 0) return "";
  const gain = mine / all - 1;
  return gain >= MARGIN ? "up" : gain <= -MARGIN ? "down" : "";
}

/** Seus campeões × rota nas ranqueadas guardadas da fila (Rift, sem refeitas), das que acabaram
 *  entre `from` (exclusive) e `to` (null = sem limite). Cada número contra a sua média nas mesmas
 *  partidas (`all`): você contra você mesmo, nada de nota. Das mais jogadas para as menos. */
export function championPool(games: MatchLine[], queue: number, from: number | null, to: number | null): { rows: PoolRow[]; all: PoolStats } {
  const list = games.filter((g) => {
    const end = g.created + g.duration * 1000;
    return g.queue === queue && !g.remake && g.map === 11 && !!g.lane && (from === null || end > from) && (to === null || end <= to);
  });
  const all = poolStats(list);
  const by = new Map<string, MatchLine[]>();
  for (const g of list) {
    const key = `${g.champion}:${g.lane}`;
    by.set(key, [...(by.get(key) ?? []), g]);
  }
  const rows = [...by.values()]
    .filter((x) => x.length >= POOL_MIN)
    .map((x): PoolRow => {
      const s = poolStats(x);
      const tone = (k: "wr" | "kda" | "csMin") => poolTone(s[k], all[k], s.games);
      return { ...s, champion: x[0].champion, lane: x[0].lane, tone: { wr: tone("wr"), kda: tone("kda"), csMin: tone("csMin") } };
    })
    .sort((a, b) => b.games - a.games || b.wins - a.wins || a.champion - b.champion);
  return { rows, all };
}

/** Quanto cada total cresce com a duração (`Stat::growth` em `lola/averages.rs`): total ∝ minutos^expoente. */
const GROWTH = { cs: 0.94, gold: 1.11, damage: 1.64, takedowns: 1.18, deaths: 1.18 } as const;
/** Total médio do elo numa partida de `minutes` minutos (o mesmo que `Averages::expected`). */
export function expected(a: Averages, stat: keyof typeof GROWTH, minutes: number): number {
  const total = stat === "takedowns" ? a.kills + a.assists : a[stat];
  return minutes <= 0 ? 0 : total * (minutes / Math.max(a.minutes, 1)) ** GROWTH[stat];
}

/** Peso de cada número na colocação. */
const PLACING: [number, (x: ReviewRow, r: Review, team: number) => number][] = [
  [0.22, (x) => (x.kills + x.assists) / Math.max(1, x.deaths)],
  [0.18, (x) => x.kp],
  [0.18, (x, _r, team) => x.damage / Math.max(1, team)],
  [0.08, (x, r) => x.gold / Math.max(1, r.duration / 60)],
  [0.08, (x, r) => x.cs / Math.max(1, r.duration / 60)],
  [0.08, (x, r) => x.vision / Math.max(1, r.duration / 60)],
  // `turrets` é dano a torres, que o dano a objetivos já inclui: somar contaria duas vezes.
  [0.08, (x) => x.objectives],
  [0.05, (x) => x.taken + x.mitigated],
  [0.05, (x) => -x.deaths],
];
/** Vitória pesa como meio desvio a mais: o MVP costuma sair do time que ganhou. */
const WIN_BONUS = 0.6;

/** Colocação na partida, 1 (MVP) a 10, pela conta do app (pedido do usuário em 2026-12-02, "como o
 *  Blitz"): média ponderada dos desvios de cada número em relação aos dez, mais um bônus pela vitória.
 *  Não é nota nem dado da Riot, e não sai desta partida (nada de ranking entre jogadores). */
export function placing(r: Review): Map<ReviewRow, number> {
  const teamDamage = (ally: boolean) => r.rows.filter((x) => x.ally === ally).reduce((a, x) => a + x.damage, 0);
  const score = new Map<ReviewRow, number>(r.rows.map((x) => [x, (x.ally === r.win ? WIN_BONUS : 0)]));
  for (const [w, f] of PLACING) {
    const v = r.rows.map((x) => f(x, r, teamDamage(x.ally)));
    const mean = v.reduce((a, b) => a + b, 0) / v.length;
    const sd = Math.sqrt(v.reduce((a, b) => a + (b - mean) ** 2, 0) / v.length);
    if (!sd) continue;
    r.rows.forEach((x, i) => score.set(x, score.get(x)! + (w * (v[i] - mean)) / sd));
  }
  const order = [...r.rows].sort((a, b) => score.get(b)! - score.get(a)!);
  return new Map(order.map((x, i) => [x, i + 1]));
}
