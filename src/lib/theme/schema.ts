// Formato dos temas: a tabela `SPEC` é a única fonte. Dela saem o validador (`normalize`), o CSS
// (`apply.ts`), o editor do estúdio, o JSON Schema e a referência da skill (`scripts/theme-skill.mjs`).
// Sem imports e só com TypeScript apagável: o Node carrega este arquivo direto (skill e testes).
// Textos e mensagens em inglês: são para a LLM e para quem escreve tema à mão.

export const FORMAT = "lobby-companion-theme/1";
/** Tamanho máximo do JSON de um tema (e do que sai de um código de compartilhamento). */
export const MAX_BYTES = 3_000_000;
const MAX_CSS = 64_000;
const MAX_ASSET = 1_500_000;
const MAX_ASSETS = 12;

/** Campo de um tema. `v` = variável CSS que recebe o valor. */
export type Field = { doc: string; v?: string } & (
  | { kind: "color"; def: string }
  | { kind: "number"; def: number; min: number; max: number; step: number; unit?: string }
  | { kind: "enum"; def: string; options: string[] }
  | { kind: "bool"; def: boolean }
  | { kind: "font"; def: string }
  | { kind: "css"; def: string }
  | { kind: "order"; def: string[]; options: string[]; required?: string[] }
  | { kind: "pos"; def: null }
  | { kind: "size"; def: null; min: [number, number]; max: [number, number] }
);
export type Section = Record<string, Field>;

const color = (def: string, v: string, doc: string): Field => ({ kind: "color", def, v, doc });
const number = (def: number, min: number, max: number, step: number, doc: string, v?: string, unit?: string): Field =>
  ({ kind: "number", def, min, max, step, doc, v, unit });
const pick = (options: string[], doc: string, def = options[0]): Field => ({ kind: "enum", def, options, doc });
const bool = (def: boolean, doc: string): Field => ({ kind: "bool", def, doc });
const css = (def: string, v: string, doc: string): Field => ({ kind: "css", def, v, doc });
const order = (options: string[], doc: string, required?: string[]): Field => ({ kind: "order", def: options, options, required, doc });

export const SKINS = ["panel", "flat", "glass", "outline", "edge", "bare"];

/** Aparência comum a toda janelinha do overlay ("" e null = herda do overlay). */
const look = (): Section => ({
  show: bool(true, "false hides the widget. A theme can only hide: it never turns on a feature the player disabled."),
  skin: pick(["", ...SKINS], "Box style. Empty = `overlay.style.skin`."),
  scale: number(1, 0.5, 2.5, 0.05, "Size multiplier of the whole widget: this is how to make one bigger or smaller."),
  opacity: number(1, 0, 1, 0.05, "Background opacity multiplier (text stays opaque)."),
  bg: color("", "", "Box background. Empty = inherit."),
  border: color("", "", "Border color. Empty = inherit."),
  text: color("", "", "Text color. Empty = inherit."),
  accent: color("", "", "Highlight color. Empty = inherit."),
});
const pos = (): Field => ({ kind: "pos", def: null, doc: "[x, y] of the top-left corner, as fractions of the game screen (0 to 1). null = default place. A position the player dragged wins over it." });
const widget = (variants: string[], doc: string, movable: boolean): Section => ({
  variant: pick(variants, doc),
  ...(movable ? { pos: pos() } : {}),
  ...look(),
});

/** Janelinhas do overlay: nome → campos. As presas a algo do jogo não têm `pos`. */
export const WIDGETS: Record<string, Section> = {
  cs: {
    ...widget(["line", "stack", "ring", "bar"], "CS per minute: one line, a big number over its label, a ring (full at 10/min) or a bar.", true),
    versus: pick(["table", "bars", "chips"], "Format of the live comparison shown under the CS."),
  },
  item: widget(["row", "stack", "icon", "text"], "Next item reminder; the item against the enemy team (anti-heal, armor or magic resist) shows under it, in its own line (`.counter`).", true),
  goal: widget(["bar", "line"], "Focus goal (with a progress bar or one line) and the achievement pop-up under it.", true),
  spells: widget(["rows", "icons"], "Enemy summoner spell timers (opt-in feature).", true),
  scout: widget(["table", "compact", "cards"], "Both teams' ranks, in the loading screen and while holding the scoreboard key.", true),
  cards: widget(["list", "compact", "icons"], "ARAM: Mayhem augment list, while holding the scoreboard key.", true),
  graph: {
    ...widget(["area", "line", "bars"], "Team item-gold graph, under the scoreboard (or at `pos`).", true),
    thickness: number(2, 1, 6, 0.5, "Line width in px."),
  },
  inhib: widget(["box", "pill", "ring", "text"], "Inhibitor timers, over the minimap.", false),
  lane: widget(["box", "pill", "text", "bar"], "Gold difference per lane, in the middle of the scoreboard.", false),
  offer: widget(["chip", "banner", "badge"], "Offered augment marks, above each card (opt-in feature).", false),
  skill: widget(["key", "line"], "Next ability to level up from the imported build's skill order (only with a point to spend): a key box or one line.", true),
  objectives: widget(["list", "line"], "Map timers, highlighted in the last minute: Dragon and Baron respawn after a kill, Voidgrubs and Rift Herald spawn, and the next cannon wave (each one has its own setting). One per line or all in one line.", true),
  opponent: widget(["line", "stack"], "You minus your lane opponent: CS, level and item gold, in one line or stacked.", true),
  stats: widget(["line", "stack"], "Your KDA, kill participation and vision per minute, in one line or stacked.", true),
  trinket: widget(["line", "icon"], "Warning when you have no trinket: icon and text, or just the icon.", true),
};
export const MOVABLE = Object.keys(WIDGETS).filter((w) => "pos" in WIDGETS[w]);

export const SPEC: Record<string, Section> = {
  colors: {
    bg: color("#010a13", "--bg", "Window background."),
    panel: color("#0a1428", "--panel", "Cards, bars, buttons."),
    panel2: color("#091428", "--panel-2", "Recessed areas: table headers, inputs, icon placeholders."),
    line: color("#1e2328", "--line", "Dividers and card borders."),
    active: color("#1e282d", "--active", "Background of the selected tab, hovered row, primary button."),
    text: color("#f0e6d2", "--text", "Main text."),
    muted: color("#a09b8c", "--muted", "Secondary text."),
    accent: color("#c8aa6e", "--gold", "Accent: headings, selection, chart line."),
    accentDim: color("#785a28", "--gold-dim", "Muted accent: input, button and icon borders."),
    onAccent: color("#010a13", "--on-accent", "Text on top of the accent color."),
    good: color("#2fbf71", "--good", "Positive: win, up, above average."),
    bad: color("#e84057", "--bad", "Negative: loss, down, below average."),
    warn: color("#e5a93b", "--warn", "Warnings."),
    physical: color("#e07a3f", "--physical", "Physical damage."),
    magic: color("#4a9fe8", "--magic", "Magic damage."),
    mixed: color("#b07ae0", "--mixed", "Mixed damage champions."),
    trueDamage: color("#e8e8e8", "--true", "True damage."),
    ally: color("#5cb8ff", "--ally", "Your team."),
    enemy: color("#ff6b7d", "--enemy", "Enemy team."),
    tierS: color("#e5c76b", "--tier-s", "Tier list grade S."),
    tierA: color("#2fbf71", "--tier-a", "Tier list grade A."),
    tierB: color("#5cb8ff", "--tier-b", "Tier list grade B."),
    tierC: color("#a09b8c", "--tier-c", "Tier list grade C."),
    tierD: color("#ff6b7d", "--tier-d", "Tier list grade D."),
    prismatic: color("#b98cff", "--prismatic", "Prismatic augments."),
    goldCard: color("#e5c76b", "--card-gold", "Gold augments and gold amounts."),
    silver: color("#b8c4cc", "--card-silver", "Silver augments."),
    build: color("#ff9d5c", "--build", "\"Fits your build\" and off-role marks."),
    iron: color("#a09b8c", "--rank-iron", "Rank: Iron and unranked."),
    bronze: color("#c08457", "--rank-bronze", "Rank: Bronze."),
    silverRank: color("#b8c4cc", "--rank-silver", "Rank: Silver."),
    goldRank: color("#e5c76b", "--rank-gold", "Rank: Gold."),
    platinum: color("#4fc3b0", "--rank-platinum", "Rank: Platinum."),
    emerald: color("#2fbf71", "--rank-emerald", "Rank: Emerald."),
    diamond: color("#7fa8ff", "--rank-diamond", "Rank: Diamond."),
    master: color("#c77dff", "--rank-master", "Rank: Master."),
    grandmaster: color("#ff6b6b", "--rank-grandmaster", "Rank: Grandmaster."),
    challenger: color("#7fe0ff", "--rank-challenger", "Rank: Challenger."),
  },
  shape: {
    radius: number(6, 0, 28, 1, "Corner radius of cards and dialogs.", "--r-md", "px"),
    control: number(4, 0, 28, 1, "Corner radius of buttons, inputs and rows.", "--r-sm", "px"),
    icon: number(4, 0, 50, 1, "Corner radius of champion, item and spell icons.", "--r-icon", "px"),
    pill: number(14, 0, 28, 1, "Corner radius of navigation and filter pills.", "--r-pill", "px"),
    border: number(1, 0, 4, 0.5, "Card border width.", "--bw", "px"),
    iconBorder: number(1, 0, 4, 0.5, "Icon border width.", "--ibw", "px"),
    gap: number(1, 0.6, 1.6, 0.05, "Spacing multiplier between cards and rows.", "--gap"),
  },
  type: {
    family: { kind: "font", def: "\"Segoe UI Variable Text\", \"Segoe UI\", system-ui, sans-serif", v: "--font", doc: "Text font stack. Installed fonts, generic families or a font asset's name." },
    headFamily: { kind: "font", def: "inherit", v: "--font-head", doc: "Heading font stack (\"inherit\" = same as text)." },
    scale: number(1, 0.85, 1.25, 0.01, "Text size multiplier.", "--fs"),
    headScale: number(1, 0.8, 1.6, 0.05, "Extra multiplier for headings.", "--hs"),
    headTransform: { ...pick(["uppercase", "none", "lowercase", "capitalize"], "Heading letter case."), v: "--h-case" } as Field,
    headSpacing: number(0.04, -0.05, 0.3, 0.01, "Heading letter spacing.", "--h-space", "em"),
    headWeight: number(700, 300, 900, 100, "Heading weight.", "--h-weight"),
    headColor: color("", "--h-color", "Heading color. Empty = accent."),
  },
  effects: {
    background: css("none", "--bg-image", "`background-image` of the window: gradients or var(--asset-name)."),
    panel: css("none", "--panel-image", "`background-image` of cards."),
    topbar: css("none", "--topbar-image", "`background-image` of the top bar or side rail."),
    logo: css("none", "--logo-image", "`background-image` of the app mark at the start of the top bar (or side rail): var(--asset-name) of an image asset, e.g. a crest. \"none\" = the Lobby Companion icon. It turns gray while the League client is closed."),
    logoSize: number(22, 12, 40, 1, "Size of the app mark (a square; the image is fitted inside it).", "--logo-size", "px"),
    shadow: css("none", "--shadow", "`box-shadow` of cards."),
    dialogShadow: css("0 6px 24px rgb(0 0 0 / 0.6)", "--dialog-shadow", "`box-shadow` of dialogs and floating notices."),
    primary: css("none", "--primary-image", "`background-image` of the primary button."),
    primaryBg: color("", "--primary-bg", "Primary button background. Empty = active."),
    primaryText: color("", "--primary-text", "Primary button text. Empty = accent."),
    buttonBg: color("", "--btn-bg", "Button background. Empty = panel."),
    buttonBorder: color("", "--btn-border", "Button and input border. Empty = accentDim."),
    cardBorder: color("", "--card-border", "Card border. Empty = line."),
    topbarBg: color("", "--topbar-bg", "Top bar or side rail background. Empty = panel."),
    blur: number(0, 0, 30, 1, "Backdrop blur of cards (visible when `panel` is translucent).", "--backdrop"),
    speed: number(0.15, 0, 1, 0.05, "Hover transition time.", "--speed", "s"),
    // Peças do sistema (barras de rolagem, foco, seleção, campos): também são do tema.
    scrollbar: color("", "--sb-thumb", "Scrollbar thumb. Empty = muted at 35%."),
    scrollbarHover: color("", "--sb-hover", "Scrollbar thumb while hovered or dragged. Empty = muted at 60%."),
    scrollbarTrack: color("", "--sb-track", "Scrollbar track (the groove behind the thumb). Empty = transparent."),
    scrollbarSize: number(8, 0, 16, 1, "Scrollbar width. 0 hides them (the content still scrolls with the wheel).", "--sb-size", "px"),
    scrollbarRadius: number(8, 0, 8, 1, "Corner radius of the scrollbar thumb.", "--sb-radius", "px"),
    focus: color("", "--focus", "Keyboard focus ring. Empty = accent."),
    selection: color("", "--selection", "Background of selected text. Empty = accent at 35%."),
    inputBg: color("", "--input-bg", "Background of inputs, selects and their drop-down lists. Empty = panel."),
    control: color("", "--control-accent", "Checkboxes, radio buttons and sliders. Empty = accent."),
  },
  app: {
    scheme: { ...pick(["dark", "light"], "Scrollbars, menus and other system controls. Use \"light\" when `bg` is light."), v: "--scheme" } as Field,
    nav: pick(["top", "side"], "Menu in the top bar or in a side rail. With \"side\", set `window` to at least [860, 640]."),
    navStyle: pick(["pill", "underline", "block", "text"], "How the selected menu entry is marked (\"pill\" uses `shape.pill`, \"block\" uses `shape.control`)."),
    navIcons: pick(["none", "both", "only"], "Icons in the menu: none, with the text, or icons only."),
    railWidth: number(148, 56, 240, 4, "Side rail width (with nav \"side\").", "--rail", "px"),
    window: { kind: "size", def: null, min: [720, 636], max: [1600, 1000], doc: "[width, height] of the main window. null = 720 × 636. Ignored in the classic layout." },
  },
  home: {
    side: pick(["left", "right"], "Side of the profile column."),
    sideWidth: number(276, 230, 460, 2, "Width of the profile column.", "--home-side", "px"),
    sections: order(["profile", "ranks", "progress", "evolution", "versus"], "Profile column blocks, in order. Leave one out to hide it."),
    ranks: pick(["columns", "stack", "hero"], "Solo and Flex rank cards: side by side, stacked, or big."),
    chart: pick(["area", "line"], "Rank evolution chart."),
    rows: pick(["row", "compact", "tile"], "Match history row format."),
    summary: bool(true, "Summary bar above the history."),
  },
  tiers: {
    view: pick(["table", "rows", "cards", "groups"], "Tier list format: table, separated rows, a grid of cards, or one band per grade (S, A, B…)."),
    columns: order(["rank", "name", "wr", "delta", "pr", "br", "pctLane", "games"], "Columns, in order (table and rows).", ["rank", "name"]),
    grade: pick(["text", "badge", "shield", "hex"], "Grade (S+, A…) style."),
    icon: number(24, 16, 56, 2, "Champion icon size.", "--tier-icon", "px"),
  },
  match: {
    hero: pick(["bar", "banner", "card"], "Post-game header: slim bar, tall banner or card."),
    splash: bool(true, "Champion art in the header and in the summary cards."),
    cardArt: pick(["icons", "glow", "plain", "splash"], "Background of the Economy and Map summary cards (Combat shows the champion art when `splash` is on): drawings of coins and a ward with a glow of the topic's color, only the glow, plain, or the champion art too."),
    cards: pick(["ring", "number", "bar"], "Main number of each summary card: inside a ring, big and alone, or over a thick bar."),
    // O desempenho virou parte do resumo: "performance" continua na lista (e no padrão) para o hash dos temas
    // não mudar, e na tela vale como "summary".
    tabs: order(["performance", "progress", "summary", "scoreboard", "stats", "graphs", "timeline"], "Post-game tabs, in order. \"performance\" is an old name for \"summary\" (the performance chart is now inside it): either one shows that tab.", ["summary", "timeline", "scoreboard"]),
    tabStyle: pick(["underline", "pill", "block"], "How the selected tab is marked."),
    tips: pick(["edge", "card", "plain"], "Format of the \"what you could improve\" lines."),
    mirror: bool(false, "Swap the two columns under the summary cards."),
    chart: pick(["area", "line"], "Timeline chart."),
  },
  draft: {
    layout: pick(["", "phase", "grid", "tabs"], "Champ select layout. Empty = the player's setting (the classic layout always wins)."),
    mirror: bool(false, "Swap the build columns."),
    steps: pick(["pill", "bar", "dots"], "Bans → pick → build steps format."),
  },
};

export const OVERLAY_STYLE: Section = {
  skin: pick(SKINS, "Default box style: panel (border), flat, glass (light sheen; the game behind cannot be blurred), outline (no fill), edge (accent on one side), bare (text only)."),
  bg: color("", "--o-bg", "Box background. Empty = colors.bg."),
  border: color("", "--o-border", "Box border. Empty = accent at 55%."),
  text: color("", "--o-text", "Text. Empty = colors.text."),
  muted: color("", "--o-muted", "Secondary text. Empty = colors.muted."),
  accent: color("", "--o-accent", "Highlight. Empty = colors.accent."),
  good: color("", "--o-good", "Positive. Empty = colors.good."),
  bad: color("", "--o-bad", "Negative. Empty = colors.enemy (brighter than colors.bad, for text over the game)."),
  ally: color("", "--o-ally", "Your team. Empty = colors.ally."),
  enemy: color("", "--o-enemy", "Enemy team. Empty = colors.enemy."),
  gold: color("", "--o-gold", "Gold amounts. Empty = colors.goldCard."),
  radius: number(4, 0, 28, 1, "Corner radius of the boxes.", "--o-r"),
  borderWidth: number(1, 0, 4, 0.5, "Border width.", "--o-bw"),
  opacity: number(1, 0, 1.3, 0.05, "Background opacity multiplier.", "--o-op"),
  shadow: css("none", "--o-shadow", "`box-shadow` of the boxes."),
  family: { kind: "font", def: "\"Segoe UI\", system-ui, sans-serif", v: "--o-font", doc: "Font stack." },
  weight: number(600, 300, 900, 100, "Text weight.", "--o-weight"),
  scale: number(1, 0.6, 2, 0.05, "Size multiplier of every widget.", "--o-scale"),
};

/** Janelinhas próprias: quanto vale cada dado. Todos já estão no quadro do overlay; `needs` é o
 *  recurso que o jogador precisa ter ligado e `tab` diz o que só aparece com a tecla do placar. */
export const BINDINGS: Record<string, { needs: string; tab?: boolean; sample: string; doc: string }> = {
  time: { needs: "", sample: "14:18", doc: "Game time (mm:ss)." },
  "cs.total": { needs: "csPerMin", sample: "85", doc: "Your CS." },
  "cs.perMin": { needs: "csPerMin", sample: "5.9", doc: "Your CS per minute." },
  "item.name": { needs: "nextItem", sample: "Sunfire Aegis", doc: "Next item you can afford." },
  "item.cost": { needs: "nextItem", sample: "650", doc: "Its remaining cost." },
  "versus.tier": { needs: "versus", sample: "Platinum", doc: "Rank of the live comparison." },
  "versus.cs.mine": { needs: "versus", sample: "85", doc: "Your CS in the comparison." },
  "versus.cs.reference": { needs: "versus", sample: "94", doc: "Average CS at this minute." },
  "versus.takedowns.mine": { needs: "versus", sample: "9", doc: "Your kills + assists." },
  "versus.takedowns.reference": { needs: "versus", sample: "4.9", doc: "Average kills + assists." },
  "versus.deaths.mine": { needs: "versus", sample: "2", doc: "Your deaths." },
  "versus.deaths.reference": { needs: "versus", sample: "1.7", doc: "Average deaths." },
  "inhib.next": { needs: "inhibitors", sample: "2:34", doc: "Time until the next inhibitor respawns." },
  "gold.diff": { needs: "goldGraph", tab: true, sample: "+2,800", doc: "Team item-gold difference (only while the scoreboard key is held)." },
};

export const NODE_TYPES = ["row", "col", "text", "bar", "ring", "icon", "image", "line"];
export const COLOR_TOKENS = ["text", "muted", "accent", "good", "bad", "ally", "enemy", "gold"];

/** Ganchos estáveis para o CSS próprio (`[data-ui="..."]`): `scripts/theme-skill.mjs` confere que
 *  cada um existe no código. */
export const HOOKS: Record<string, string> = {
  topbar: "top bar (or side rail) of every screen", logo: "app mark at the start of the top bar (gray while the client is closed: [data-ui=\"logo\"][data-off])", nav: "menu", subbar: "second line of the bar in champ select",
  search: "champion search box and its result list",
  home: "home screen", "home-profile": "player name and icon", "home-ranks": "rank cards", "home-evolution": "rank chart card",
  "home-versus": "you vs the next rank", "home-progress": "focus goals card", "next-rule": "home card with the rule (one focus) for your next game", "stop-rule": "home line when your stop rule is reached (top of the session)", progress: "progress screen", "progress-focus": "focus card",
  "progress-goal": "one focus goal", "progress-weeks": "goals per week card", "progress-pillars": "pillars card", "progress-achievement": "one achievement",
  "progress-records": "personal records", "match-progress": "post-game progress tab", "home-history": "match history column", "home-summary": "history summary bar", "match-row": "one match of the history",
  rank: "rank screen (opened from the rank chart)", "rank-seasons": "season list of the rank screen", "rank-chart": "selected season: tiles and chart",
  "team-list": "both teams next to the build (champions; player names in game)", "live-rule": "this game's rule, above the teams while the game loads and runs",
  tiers: "tier list screen", "tiers-filters": "lane, name and rank filters", "tiers-list": "tier list body", "tier-grade": "grade (S+, A…)",
  match: "post-game screen", "match-hero": "post-game header", "match-tabs": "post-game tabs", "match-performance": "post-game chart of the chosen summary card (you against the comparison, minute by minute)", "match-focus": "focus for the next game (one rule, top of the summary tab)", "match-rule": "rule you took into this game and whether you kept it (top of the summary tab)", "match-lost": "line with where the game was lost and the \"worth rewatching\" seal (summary tab)", "match-replay": "moments to rewatch in the replay (timeline tab)", "match-missed": "objectives and fights without you (timeline tab)", "match-tip": "one \"improve\" or \"went well\" line", "match-death-map": "map of your deaths (timeline tab)", "death-tags": "cause pills of one death (improve line and timeline)",
  "match-card": "one summary card (ring and bars)", "match-table": "stats table of the ten champions", "match-team": "one team of the scoreboard", "match-graph": "graph card",
  "settings-nav": "settings sections menu", "settings-row": "one setting", "backup-cloud": "history backup: cloud block in the settings", "backup-folder": "history backup: synced folder block", "backup-file": "history backup: export/import block", "settings-card": "one overlay feature in the settings",
  draft: "champ select screen (any layout)", "draft-steps": "bans → pick → build steps", "draft-build": "build area", "draft-bans": "bans area", "draft-picks": "pick suggestions area", "draft-insights": "game plan (which phase each team is stronger in) and your history against each enemy", "own-plan": "your plan: rules and stats from your own saved games, inside the game plan area", "own-rule": "your rule for the next game, top of your plan",
  "pick-card": "one pick suggestion", "ban-card": "one ban suggestion", runes: "rune page", item: "one item", augments: "ARAM: Mayhem augment list", bench: "ARAM bench",
  dialog: "settings and rune editor dialogs", settings: "settings form", notice: "notices", update: "update banner",
};
/** Ganchos das janelinhas no overlay. */
export const OVERLAY_HOOKS: Record<string, string> = Object.fromEntries([
  ...Object.keys(WIDGETS).map((w) => [`o-${w}`, `overlay widget \`${w}\``]),
  ["o-custom", "any custom widget (also has data-id=\"<its id>\")"],
]);

// ----- tipos -----

type Value = string | number | boolean | string[] | [number, number] | null;
export type Values = Record<string, Value>;
export interface Node {
  type: string;
  children?: Node[]; gap?: number; align?: string;
  text?: string; size?: number; color?: string; weight?: number; upper?: boolean;
  value?: string; max?: number; width?: number; height?: number;
  asset?: string;
}
export interface CustomWidget { id: string; when: "always" | "tab"; pos: [number, number] | null; style: Values; node: Node }
export interface Theme {
  format: string;
  id: string; name: string; author: string; description: string;
  colors: Values; shape: Values; type: Values; effects: Values;
  app: Values; home: Values; tiers: Values; match: Values; draft: Values;
  overlay: { style: Values; widgets: Record<string, Values>; custom: CustomWidget[] };
  assets: Record<string, string>;
  css: string; overlayCss: string;
}
export interface Result { theme: Theme | null; errors: string[]; warnings: string[] }

// ----- validação -----

const HEX = /^#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i;
const COLOR_FN = /^(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\([0-9a-z%.,/ +-]{1,60}\)$/i;
export const isColor = (s: string) => HEX.test(s) || COLOR_FN.test(s) || s === "transparent";
export const ID = /^[a-z0-9][a-z0-9-]{0,39}$/;
// Pilha de fontes: famílias separadas por vírgula, cada uma entre aspas (sem aspas dentro) ou um nome sem aspas.
const FAMILY = String.raw`(?:"[\p{L}\p{N} _-]+"|'[\p{L}\p{N} _-]+'|[\p{L}\p{N}_-]+(?: +[\p{L}\p{N}_-]+)*)`;
const FONT = new RegExp(`^ *${FAMILY}(?: *, *${FAMILY})* *$`, "u");
export const isFontStack = (s: string) => s.length <= 200 && FONT.test(s) && !cssProblem(s, true);

/**
 * Por que este CSS não pode entrar num tema (null = pode). Temas vêm de outras pessoas: nada que
 * busque um endereço, nada que feche o bloco em que o CSS é posto (`apply.ts`) e nada escondido
 * atrás de um escape. Imagens e fontes só pelos `assets`, que o app põe em `var(--asset-…)`.
 */
export function cssProblem(text: string, declarationOnly = false): string | null {
  const open: string[] = [];
  const PAIR: Record<string, string> = { ")": "(", "]": "[", "}": "{" };
  // Cópia sem comentários nem textos entre aspas: é nela que as palavras proibidas são procuradas.
  let bare = "";
  for (let i = 0; i < text.length; i++) {
    const c = text[i];
    if (c === "\\") return "backslash escapes are not allowed (type the character itself, e.g. content: \"★\")";
    if (c === "<") return "\"<\" is not allowed (write range media queries with min-width/max-width)";
    const code = text.charCodeAt(i);
    if (code < 32 && c !== "\n" && c !== "\t" && c !== "\r") return "control characters are not allowed";
    if (c === "/" && text[i + 1] === "*") {
      const end = text.indexOf("*/", i + 2);
      if (end < 0) return "unterminated comment";
      if (/[\\<]/.test(text.slice(i, end))) return "backslashes and \"<\" are not allowed, not even in comments";
      i = end + 1;
      bare += " ";
      continue;
    }
    if (c === "\"" || c === "'") {
      let j = i + 1;
      while (j < text.length && text[j] !== c) {
        if (text[j] === "\n" || text[j] === "\r" || text[j] === "\f") return "line break inside a string";
        if (text[j] === "\\" || text[j] === "<") return "backslashes and \"<\" are not allowed in strings";
        j++;
      }
      if (j >= text.length) return "unterminated string";
      i = j;
      bare += "\"\"";
      continue;
    }
    if (c === "(" || c === "[" || c === "{") open.push(c);
    else if (c in PAIR && open.pop() !== PAIR[c]) return `unbalanced "${c}"`;
    bare += c;
  }
  if (open.length) return `unclosed "${open[open.length - 1]}"`;
  const bad = /(?:^|[^\w-])((?:-webkit-)?(?:image-set|cross-fade)|url|src|element|image|expression)\s*\(/i.exec(bare);
  if (bad) return `${bad[1]}() is not allowed; put the file in "assets" and use var(--asset-name)`;
  const at = /@([\w-]+)/g;
  for (let m = at.exec(bare); m; m = at.exec(bare)) {
    if (!["media", "supports", "container", "keyframes", "layer"].includes(m[1].toLowerCase())) return `@${m[1]} is not allowed`;
  }
  if (/(?:^|[^\w-])(?:behavior|-moz-binding)\s*:/i.test(bare)) return "behavior and -moz-binding are not allowed";
  if (/data-lc-safe/i.test(text)) return "data-lc-safe marks the areas themes cannot touch; it cannot be used in a selector";
  if (declarationOnly && /[;{}@!]/.test(bare)) return "only a single value is allowed here (no \";\", \"{\", \"}\", \"@\" or \"!\")";
  return null;
}

function assetProblem(s: string): string | null {
  if (s.length > MAX_ASSET) return `larger than ${MAX_ASSET / 1000} KB`;
  if (s.startsWith("<svg")) {
    if (/<script|<foreignobject|<image|<use[^>]*href\s*=\s*["'](?!#)|\bon\w+\s*=|@import|url\(\s*["']?(?!#|["']?#)|https?:\/\/(?!www\.w3\.org\/)/i.test(s)) {
      return "SVG may not have scripts, events, foreignObject, <image> or external links";
    }
    return s.includes("</svg>") ? null : "unterminated <svg>";
  }
  if (/^data:image\/(?:png|jpeg|webp|gif|avif);base64,[A-Za-z0-9+/]+=*$/.test(s)) return null;
  if (/^data:font\/woff2;base64,[A-Za-z0-9+/]+=*$/.test(s)) return null;
  return "must be inline \"<svg …>\", data:image/(png|jpeg|webp|gif|avif);base64,… or data:font/woff2;base64,…";
}
export const isFont = (asset: string) => asset.startsWith("data:font/");

type Report = (path: string, msg: string, fatal?: boolean) => void;

function check(f: Field, v: unknown, path: string, report: Report): Value {
  const fail = (msg: string) => (report(path, msg), f.def as Value);
  const show = JSON.stringify(v)?.slice(0, 60);
  switch (f.kind) {
    case "color":
      if (v === "" && f.def === "") return "";
      return typeof v === "string" && isColor(v.trim()) ? v.trim() : fail(`${show} is not a color (#rgb, #rrggbb, #rrggbbaa, rgb(), hsl(), oklch(), transparent)`);
    case "number":
      if (typeof v !== "number" || !Number.isFinite(v)) return fail(`${show} is not a number`);
      if (v < f.min || v > f.max) report(path, `${v} is outside ${f.min} to ${f.max}; clamped`);
      return Math.min(f.max, Math.max(f.min, v));
    case "enum":
      return typeof v === "string" && f.options.includes(v) ? v : fail(`${show} is not one of ${f.options.map((o) => JSON.stringify(o)).join(", ")}`);
    case "bool":
      return typeof v === "boolean" ? v : fail(`${show} is not true or false`);
    case "font":
      return typeof v === "string" && isFontStack(v) ? v : fail(`${show} is not a font stack (comma-separated families, each "quoted" or a plain name)`);
    case "css": {
      if (typeof v !== "string" || v.length > 4000 || !v.trim()) return fail("must be a non-empty CSS value of up to 4000 characters");
      const p = cssProblem(v, true);
      return p ? fail(p) : v;
    }
    case "order": {
      if (!Array.isArray(v)) return fail("must be a list");
      const out = [...new Set(v.filter((x): x is string => typeof x === "string" && f.options.includes(x)))];
      if (out.length !== v.length) report(path, `unknown or repeated entries removed; the options are ${f.options.join(", ")}`);
      for (const r of f.required ?? []) if (!out.includes(r)) (report(path, `"${r}" cannot be left out; added`), out.push(r));
      return out.length ? out : fail("cannot be empty");
    }
    case "pos":
      if (v === null) return null;
      return Array.isArray(v) && v.length === 2 && v.every((x) => typeof x === "number" && x >= 0 && x <= 1) ? [v[0], v[1]] : fail("must be null or [x, y] with values from 0 to 1");
    case "size":
      if (v === null) return null;
      if (!Array.isArray(v) || v.length !== 2 || !v.every((x) => typeof x === "number" && Number.isFinite(x))) return fail("must be null or [width, height]");
      return [0, 1].map((i) => Math.round(Math.min(f.max[i], Math.max(f.min[i], v[i])))) as [number, number];
  }
}

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

function section(spec: Section, raw: unknown, path: string, report: Report): Values {
  const out: Values = {};
  if (raw !== undefined && !isObject(raw)) report(path, "must be an object");
  const o = isObject(raw) ? raw : {};
  for (const k of Object.keys(o)) if (!Object.hasOwn(spec, k)) report(`${path}.${k}`, "unknown field; ignored");
  for (const [k, f] of Object.entries(spec)) out[k] = Object.hasOwn(o, k) ? check(f, o[k], `${path}.${k}`, report) : structuredCopy(f.def as Value);
  return out;
}
const structuredCopy = (v: Value): Value => (Array.isArray(v) ? ([...v] as Value) : v);

/** Nomes entre chaves de um texto de janelinha própria. */
export const bindingsIn = (text: string) => [...text.matchAll(/\{([\w.]+)\}/g)].map((m) => m[1]);

/** Dados que uma janelinha própria usa. */
export function nodeBindings(n: Node): string[] {
  return [...new Set([
    ...(n.text ? bindingsIn(n.text) : []),
    ...(n.value ? [n.value] : []),
    ...(n.type === "icon" ? ["item.name"] : []),
    ...(n.type === "line" ? ["gold.diff"] : []),
    ...(n.children ?? []).flatMap(nodeBindings),
  ])];
}

function node(raw: unknown, path: string, depth: number, count: { n: number }, assets: Record<string, string>, report: Report): Node | null {
  if (!isObject(raw)) return report(path, "must be an object"), null;
  if (++count.n > 40) return report(path, "more than 40 nodes in a widget"), null;
  if (depth > 6) return report(path, "nested more than 6 levels deep"), null;
  const type = String(raw.type);
  if (!NODE_TYPES.includes(type)) return report(`${path}.type`, `must be one of ${NODE_TYPES.join(", ")}`), null;
  const n: Node = { type };
  const range = (k: "gap" | "size" | "weight" | "max" | "width" | "height", min: number, max: number) => {
    const v = raw[k];
    if (v === undefined) return;
    if (typeof v !== "number" || !Number.isFinite(v)) return report(`${path}.${k}`, "must be a number");
    n[k] = Math.min(max, Math.max(min, v));
  };
  range("gap", 0, 60);
  range("size", 6, 96);
  range("weight", 300, 900);
  range("max", 0.001, 1e6);
  range("width", 1, 800);
  range("height", 1, 400);
  if (raw.upper === true) n.upper = true;
  if (raw.align !== undefined) {
    if (["start", "center", "end"].includes(String(raw.align))) n.align = String(raw.align);
    else report(`${path}.align`, "must be start, center or end");
  }
  if (raw.color !== undefined) {
    const c = String(raw.color);
    if (COLOR_TOKENS.includes(c) || isColor(c)) n.color = c;
    else report(`${path}.color`, `must be a color or one of ${COLOR_TOKENS.join(", ")}`);
  }
  if (type === "row" || type === "col") {
    if (!Array.isArray(raw.children)) return report(`${path}.children`, "must be a list"), null;
    n.children = raw.children.map((c, i) => node(c, `${path}.children[${i}]`, depth + 1, count, assets, report)).filter((c): c is Node => !!c);
  } else if (type === "text") {
    if (typeof raw.text !== "string" || raw.text.length > 120) return report(`${path}.text`, "must be a text of up to 120 characters"), null;
    for (const b of bindingsIn(raw.text)) if (!Object.hasOwn(BINDINGS, b)) return report(`${path}.text`, `unknown data {${b}}; the options are ${Object.keys(BINDINGS).join(", ")}`), null;
    n.text = raw.text;
  } else if (type === "bar" || type === "ring") {
    const v = String(raw.value);
    if (!Object.hasOwn(BINDINGS, v) || v === "time" || v.endsWith(".name") || v.endsWith(".tier")) return report(`${path}.value`, "must be the name of a numeric data field, without braces"), null;
    n.value = v;
    n.max ??= 10;
  } else if (type === "image") {
    const a = String(raw.asset);
    if (!Object.hasOwn(assets, a) || isFont(assets[a])) return report(`${path}.asset`, `there is no image asset "${a}"`), null;
    n.asset = a;
  }
  return n;
}

/** Se o CSS usa `:root` ou `html` num seletor (antes de um `{`, sem `}` no meio). Uma passada só: a
 *  próxima chave é guardada e só procurada de novo depois de passar dela. */
function rootSelector(css: string): boolean {
  const word = /(?:^|[},\s])(?::root|html)(?![\w-])/g;
  const brace = /[{}]/g;
  let next = -1;
  for (let m = word.exec(css); m; m = word.exec(css)) {
    const from = m.index + m[0].length;
    if (next < from) {
      brace.lastIndex = from;
      const b = brace.exec(css);
      if (!b) return false;
      next = b.index;
    }
    if (css[next] === "{") return true;
  }
  return false;
}

/** Confere um tema qualquer e completa o que falta com o padrão. Erro fatal (`theme` null) só quando
 *  não há o que aproveitar; o resto vira aviso com o caminho do campo. */
export function normalize(raw: unknown): Result {
  const errors: string[] = [];
  const warnings: string[] = [];
  const report: Report = (path, msg) => void warnings.push(`${path}: ${msg}`);
  const no = (msg: string): Result => ({ theme: null, errors: [...errors, msg], warnings });
  if (!isObject(raw)) return no("a theme must be a JSON object");
  if (raw.format !== FORMAT) return no(`format: must be "${FORMAT}"`);
  if (typeof raw.id !== "string" || !ID.test(raw.id)) return no("id: must have 1 to 40 characters, only a-z, 0-9 and -, and not start with -");
  const line = (k: string, max: number) => {
    const v = raw[k];
    if (v === undefined) return "";
    if (typeof v !== "string") return report(k, "must be text"), "";
    // Sem caracteres de controle nem de direção: o nome aparece na lista e nos avisos.
    return v.replace(/[\p{Cc}\p{Cf}]/gu, " ").trim().slice(0, max);
  };
  const name = line("name", 40);
  if (!name) return no("name: is required");
  const known = ["$schema", "format", "id", "name", "author", "description", ...Object.keys(SPEC), "overlay", "assets", "css", "overlayCss"];
  for (const k of Object.keys(raw)) if (!known.includes(k)) report(k, "unknown field; ignored");

  const assets: Record<string, string> = {};
  if (raw.assets !== undefined && !isObject(raw.assets)) report("assets", "must be an object");
  for (const [k, v] of Object.entries(isObject(raw.assets) ? raw.assets : {})) {
    if (!/^[a-z][a-z0-9-]{0,23}$/.test(k)) report(`assets.${k.slice(0, 30)}`, "the name must be a-z, 0-9 and -, up to 24 characters; ignored");
    else if (Object.keys(assets).length >= MAX_ASSETS) report(`assets.${k}`, `more than ${MAX_ASSETS} assets; ignored`);
    else {
      const s = typeof v === "string" ? v.trim() : "";
      const p = assetProblem(s);
      if (p) report(`assets.${k}`, `${p}; ignored`);
      else assets[k] = s;
    }
  }

  const sheet = (k: "css" | "overlayCss") => {
    const v = raw[k];
    if (v === undefined || v === "") return "";
    if (typeof v !== "string" || v.length > MAX_CSS) return report(k, `must be text of up to ${MAX_CSS / 1000} KB`), "";
    const p = cssProblem(v);
    if (p) errors.push(`${k}: ${p}`);
    // Dentro de `@scope` um seletor sem `:scope` vale só para o que está dentro da raiz.
    if (!p && rootSelector(v)) report(k, "\":root\" and \"html\" do not match here; write \":scope\" for the page root");
    return p ? "" : v;
  };
  const style = sheet("css");
  const overlayStyle = sheet("overlayCss");
  if (errors.length) return { theme: null, errors, warnings };

  const sections = Object.fromEntries(Object.entries(SPEC).map(([k, s]) => [k, section(s, raw[k], k, report)])) as Record<string, Values>;
  const o = isObject(raw.overlay) ? raw.overlay : {};
  if (raw.overlay !== undefined && !isObject(raw.overlay)) report("overlay", "must be an object");
  for (const k of Object.keys(o)) if (!["style", "widgets", "custom"].includes(k)) report(`overlay.${k}`, "unknown field; ignored");
  const w = isObject(o.widgets) ? o.widgets : {};
  for (const k of Object.keys(w)) if (!Object.hasOwn(WIDGETS, k)) report(`overlay.widgets.${k}`, "unknown widget; ignored");
  const widgets = Object.fromEntries(Object.entries(WIDGETS).map(([k, s]) => [k, section(s, w[k], `overlay.widgets.${k}`, report)]));
  const custom: CustomWidget[] = [];
  if (o.custom !== undefined && !Array.isArray(o.custom)) report("overlay.custom", "must be a list");
  for (const [i, c] of (Array.isArray(o.custom) ? o.custom : []).entries()) {
    const path = `overlay.custom[${i}]`;
    if (custom.length >= 12) { report(path, "more than 12 custom widgets; ignored"); break; }
    if (!isObject(c) || typeof c.id !== "string" || !ID.test(c.id) || custom.some((x) => x.id === c.id)) { report(path, "needs a unique id (a-z, 0-9, -); ignored"); continue; }
    for (const k of Object.keys(c)) if (!["id", "when", "pos", "style", "node"].includes(k)) report(`${path}.${k}`, "unknown field; ignored");
    const n = node(c.node, `${path}.node`, 0, { n: 0 }, assets, report);
    if (!n) continue;
    const when = c.when === undefined || c.when === "always" ? "always" : c.when === "tab" ? "tab" : (report(`${path}.when`, "must be \"always\" or \"tab\""), "always");
    custom.push({ id: c.id, when, pos: check(pos(), c.pos ?? null, `${path}.pos`, report) as [number, number] | null, style: section(look(), c.style, `${path}.style`, report), node: n });
  }
  const theme: Theme = {
    format: FORMAT, id: raw.id, name, author: line("author", 40), description: line("description", 200),
    colors: sections.colors, shape: sections.shape, type: sections.type, effects: sections.effects,
    app: sections.app, home: sections.home, tiers: sections.tiers, match: sections.match, draft: sections.draft,
    overlay: { style: section(OVERLAY_STYLE, o.style, "overlay.style", report), widgets, custom },
    assets, css: style, overlayCss: overlayStyle,
  };
  return { theme, errors, warnings };
}

/** Só o que difere do padrão: é o que vai para o arquivo e para o código de compartilhamento. */
export function compact(t: Theme): Record<string, unknown> {
  const diff = (spec: Section, v: Values) =>
    Object.fromEntries(Object.entries(spec).filter(([k, f]) => JSON.stringify(v[k]) !== JSON.stringify(f.def)).map(([k]) => [k, v[k]]));
  const some = (o: object) => Object.keys(o).length > 0;
  const out: Record<string, unknown> = { format: FORMAT, id: t.id, name: t.name };
  if (t.author) out.author = t.author;
  if (t.description) out.description = t.description;
  for (const [k, s] of Object.entries(SPEC)) {
    const d = diff(s, (t as unknown as Record<string, Values>)[k]);
    if (some(d)) out[k] = d;
  }
  const overlay: Record<string, unknown> = {};
  const style = diff(OVERLAY_STYLE, t.overlay.style);
  if (some(style)) overlay.style = style;
  const widgets = Object.fromEntries(Object.entries(WIDGETS).map(([k, s]) => [k, diff(s, t.overlay.widgets[k])]).filter(([, d]) => some(d as object)));
  if (some(widgets)) overlay.widgets = widgets;
  if (t.overlay.custom.length) {
    overlay.custom = t.overlay.custom.map((c) => {
      const st = diff(look(), c.style);
      return { id: c.id, ...(c.when === "tab" ? { when: c.when } : {}), ...(c.pos ? { pos: c.pos } : {}), ...(some(st) ? { style: st } : {}), node: c.node };
    });
  }
  if (some(overlay)) out.overlay = overlay;
  if (some(t.assets)) out.assets = t.assets;
  if (t.css) out.css = t.css;
  if (t.overlayCss) out.overlayCss = t.overlayCss;
  return out;
}

// ----- contraste -----

/** [r, g, b, a] de 0 a 1, ou null se a cor não é `#hex` nem `rgb()` (as outras não são medidas). */
function rgba(s: string): [number, number, number, number] | null {
  const h = /^#([0-9a-f]{3,8})$/i.exec(s)?.[1];
  if (h) {
    const full = h.length < 6 ? [...h].map((c) => c + c).join("") : h;
    const at = (i: number) => parseInt(full.slice(i, i + 2), 16) / 255;
    return [at(0), at(2), at(4), full.length > 6 ? at(6) : 1];
  }
  const n = /^rgba?\(([^)]*)\)$/i.exec(s)?.[1].split(/[\s,/]+/).filter(Boolean);
  if (!n || n.length < 3 || n.slice(0, 3).some((x) => !/^[\d.]+$/.test(x))) return null;
  const a = n[3] === undefined ? 1 : n[3].endsWith("%") ? parseFloat(n[3]) / 100 : parseFloat(n[3]);
  return [Number(n[0]) / 255, Number(n[1]) / 255, Number(n[2]) / 255, a];
}
function contrast(front: string, back: string): number | null {
  const f = rgba(front);
  const b = rgba(back);
  if (!f || !b || b[3] < 1) return null;
  const light = (c: number[]) => {
    const [r, g, bl] = c.map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * bl;
  };
  const x = light([0, 1, 2].map((i) => f[i] * f[3] + b[i] * (1 - f[3])));
  const y = light(b.slice(0, 3));
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** Pares difíceis de ler (só aviso: o tema vale assim mesmo). Cores em hsl()/oklch() ficam de fora. */
export function contrastNotes(t: Theme): string[] {
  const c = t.colors as Record<string, string>;
  const o = t.overlay.style as Record<string, string>;
  const pairs: [string, string, string, string, number][] = [
    ...["bg", "panel"].flatMap((b): [string, string, string, string, number][] => [
      ["colors.text", c.text, `colors.${b}`, c[b], 7],
      ["colors.muted", c.muted, `colors.${b}`, c[b], 4.5],
      ...["accent", "good", "bad"].map((k): [string, string, string, string, number] => [`colors.${k}`, c[k], `colors.${b}`, c[b], 3]),
    ]),
    ["colors.onAccent", c.onAccent, "colors.accent", c.accent, 4.5],
    ["overlay text", o.text || c.text, "overlay bg", o.bg || c.bg, 7],
    ["overlay muted", o.muted || c.muted, "overlay bg", o.bg || c.bg, 4.5],
    ...(["accent", "good", "bad", "ally", "enemy", "gold"] as const).map((k): [string, string, string, string, number] =>
      [`overlay ${k}`, o[k] || c[k === "bad" ? "enemy" : k === "gold" ? "goldCard" : k], "overlay bg", o.bg || c.bg, 3]),
  ];
  return pairs.flatMap(([a, front, b, back, min]) => {
    const r = contrast(front, back);
    return r !== null && r < min ? [`contrast: ${a} on ${b} is ${r.toFixed(1)}:1; aim for ${min}:1`] : [];
  });
}

/** Tema com tudo no padrão (a aparência de sempre do app). */
export const DEFAULT: Theme = normalize({ format: FORMAT, id: "hextec", name: "Hextec", author: "Lobby Companion" }).theme!;
export const CUSTOM_LOOK: Section = look();
