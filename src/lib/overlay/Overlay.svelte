<script lang="ts">
  // Janela do overlay na partida (transparente, por cima do jogo, deixa o clique passar).
  // Só desenha o `OverlayFrame` que o Rust calcula (`overlay.rs`): posições em pixels físicos da
  // área do jogo, convertidas aqui para a janela (`r`). No modo de ajuste, o CS/min e o próximo item
  // se arrastam e a posição é salva em fração da tela.
  import { onMount } from "svelte";
  import { api, championIcon, icon, type Assets, type Cards, type Offered, type OverlayFrame, type Rank, type ScoutRow } from "$lib/api";
  import { fixed, num, setLocale, t } from "$lib/i18n/index.svelte";
  import { tierName } from "$lib/views/parts/profile";

  type Widget = "cs" | "item" | "cards" | "spells" | "scout";
  // As cartas e o scout ficam à esquerda do placar (em 16:9 cabem sem encostar nele), o scout em cima.
  const DEFAULT_POS: Record<Widget, [number, number]> = { cs: [0.885, 0.055], item: [0.6, 0.8], cards: [0.008, 0.28], spells: [0.885, 0.155], scout: [0.004, 0.06] };
  const MARK = { strong: "★", combo: "◆", build: "●", class: "▲", popular: "" } as const;
  /** Quantas cartas por raridade cabem na janelinha. */
  const CARDS = 5;
  const rarities = (c: Cards) => [["prismatic", c.prismatic], ["gold", c.gold], ["silver", c.silver]] as const;

  let frame = $state<OverlayFrame | null>(null);
  let tab = $state(false);
  /** Cartas oferecidas agora (o Rust lê os nomes na tela e manda quando mudam). */
  let offered = $state<Offered[]>([]);
  const TAG = { strong: "cards.tagStrong", combo: "cards.tagCombo", build: "cards.tagBuild", class: "cards.tagClass", popular: "cards.tagPopular" } as const;
  let assets = $state<Assets | null>(null);
  let vw = $state(typeof window === "undefined" ? 1920 : window.innerWidth);
  /** Posições arrastadas nesta sessão (antes de o próximo quadro trazer as salvas). */
  let moved = $state<Partial<Record<Widget, [number, number]>>>({});
  let drag: { widget: Widget; dx: number; dy: number } | null = null;

  onMount(() => {
    document.documentElement.classList.add("overlay");
    if (!("__TAURI_INTERNALS__" in window)) {
      // Navegador (`npm run dev`): placar "segurado", a não ser com &tab=0.
      document.documentElement.classList.add("overlay-dev");
      const q = new URLSearchParams(location.search);
      tab = q.get("tab") !== "0";
      // ?ofertas=1: três cartas oferecidas de exemplo (1920×1080).
      if (q.get("ofertas") === "1") {
        offered = [
          { x: 596, y: 213, name: "Manopla Adornada", place: 2, tag: "build", avoid: false, off: false },
          { x: 960, y: 213, name: "Golias", place: 1, tag: "strong", avoid: false, off: false },
          { x: 1324, y: 213, name: "Shake Proteico", place: 3, tag: "popular", avoid: false, off: true },
        ];
      }
    }
    api.snapshot().then((s) => setLocale(s.locale)).catch(() => {});
    api.assets().then((a) => (assets = a)).catch(() => {});
    const uns = [api.onOverlay((f) => (frame = f)), api.onOverlayTab((d) => (tab = d)), api.onOverlayOffered((o) => (offered = o)),
      // O clique aparece na hora; o próximo quadro (1 s) traz o mesmo.
      api.onOverlaySpells((v) => void (frame && (frame.spells = v)))];
    // Último quadro já calculado; um que chegou pelo evento nesse meio-tempo é mais novo e fica.
    api.overlayFrame().then((f) => void (f && !frame && (frame = f)), () => {});
    const resize = () => (vw = window.innerWidth);
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("resize", resize);
      uns.forEach((u) => u.then((f) => f()));
    };
  });

  /** Pixels da janela por pixel do jogo. */
  const r = $derived(frame && frame.width > 0 ? vw / frame.width : 1);
  /** Tamanho base das janelinhas, acompanhando a escala do HUD do jogo. */
  const k = $derived(frame ? Math.max(frame.scale, 0.5) * r : 1);
  const s = $derived(frame?.settings);
  const editing = $derived(!!frame && (frame.edit || frame.preview));
  const showTab = $derived(!!frame && (tab || editing));

  function pos(w: Widget): [number, number] {
    const saved = w === "cs" ? s?.csPos : w === "item" ? s?.itemPos : w === "cards" ? s?.cardsPos : w === "scout" ? s?.scoutPos : s?.spellsPos;
    return moved[w] ?? saved ?? DEFAULT_POS[w];
  }

  const STAT = { cs: "stat.csTotal", takedowns: "stat.takedowns", deaths: "stat.deaths" } as const;
  const mmss = (sec: number) => {
    const x = Math.max(0, Math.ceil(sec));
    return `${Math.floor(x / 60)}:${String(x % 60).padStart(2, "0")}`;
  };

  /** "E2", "M 120": sigla do elo com a divisão, ou com os PdL de Mestre para cima. */
  const TIERS: Record<string, string> = { IRON: "I", BRONZE: "B", SILVER: "S", GOLD: "G", PLATINUM: "P", EMERALD: "E", DIAMOND: "D", MASTER: "M", GRANDMASTER: "GM", CHALLENGER: "C" };
  const rankName = (x: Rank) => `${TIERS[x.tier] ?? x.tier[0]}${x.division || ` ${num(x.lp)}`}`;
  const whole = (wins: number, n: number) => `${Math.round((wins / n) * 100)}%`;
  const short = (n: number) => (n >= 1e6 ? `${fixed(n / 1e6, 1)}M` : n >= 1000 ? `${Math.round(n / 1000)}k` : num(n));
  /** Cor do WR com o campeão, só com amostra. */
  const wrColor = (n: number, w: number, min: number) => (n < min ? "" : w * 100 >= n * 55 ? "good" : w * 100 <= n * 45 ? "bad" : "");
  /** Vitórias e derrotas na solo: do OP.GG, senão do cliente, se ele der as derrotas. */
  const soloRecord = (x: ScoutRow, q: Rank): [number, number] | null => x.season?.solo ?? (q.losses > 0 ? [q.wins, q.losses] : null);

  function down(e: PointerEvent, w: Widget) {
    if (!editing) return;
    const el = e.currentTarget as HTMLElement;
    const box = el.getBoundingClientRect();
    drag = { widget: w, dx: e.clientX - box.left, dy: e.clientY - box.top };
    el.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const x = (e.clientX - drag.dx) / window.innerWidth;
    const y = (e.clientY - drag.dy) / window.innerHeight;
    moved = { ...moved, [drag.widget]: [clamp(x), clamp(y)] };
  }
  function up() {
    if (!drag) return;
    const [x, y] = pos(drag.widget);
    api.saveOverlayPos(drag.widget, x, y);
    drag = null;
  }
  const clamp = (v: number) => Math.min(0.98, Math.max(0, v));

  /** Caminho do gráfico: x pelo tempo (0 → agora), y simétrico pelo maior valor. */
  function graphPaths(points: [number, number][], w: number, h: number) {
    const end = Math.max(60, points.at(-1)?.[0] ?? 60);
    const top = Math.max(1000, ...points.map(([, v]) => Math.abs(v)));
    const pad = 6;
    const X = (t: number) => (t / end) * w;
    const Y = (v: number) => h / 2 - (v / top) * (h / 2 - pad);
    const line = points.map(([t, v], i) => `${i ? "L" : "M"}${X(t).toFixed(1)},${Y(v).toFixed(1)}`).join(" ");
    const area = points.length ? `${line} L${X(points.at(-1)![0]).toFixed(1)},${h / 2} L${X(points[0][0]).toFixed(1)},${h / 2} Z` : "";
    return { line, area, top, mid: h / 2 };
  }
</script>

{#snippet scoutRow(e: ScoutRow, opgg: boolean)}
  <img src={championIcon(e.championId)} alt="" />
  {#if e.hidden}
    <span class="muted wide">{t("scout.private")}</span>
  {:else}
    <!-- Sem o OP.GG, o WR só com derrotas: o cliente parece mandar 0 nas dos outros, e tudo viraria 100%. -->
    {#each [e.solo, e.flex] as q, i (i)}
      <span>
        {#if q}<b class="rank {q.tier.toLowerCase()}">{rankName(q)}</b>{#if i === 0}{@const wl = soloRecord(e, q)}{#if wl}&nbsp;<span class="muted">{whole(wl[0], wl[0] + wl[1])}</span>{/if}{/if}
        {:else}<span class="muted">{e.loading && e.mastery === null ? "…" : "—"}</span>{/if}
      </span>
    {/each}
    <span>
      {#if e.season?.champion}{@const [n, w] = e.season.champion}{n}× <span class={wrColor(n, w, 10)}>{whole(w, n)}</span>
      {:else if e.games}{e.games}×{opgg ? "*" : ""} <span class={wrColor(e.games, e.wins, 4)}>{whole(e.wins, e.games)}</span>{:else if e.loading}<span class="muted">…</span>{/if}
      {#if e.mastery !== null}<small class="muted">{short(e.mastery)}</small>{/if}
    </span>
    <span class="pills">
      {#if Math.abs(e.streak) >= 2}<i class={e.streak > 0 ? "good" : "bad"}>{e.streak > 0 ? "▲" : "▼"}{Math.abs(e.streak)}</i>{/if}
      {#if e.offRole}<i class="off">{t("scout.off")}</i>{/if}
      {#if e.habit}<i class={e.habit}>{t(`scout.${e.habit}`)}</i>{/if}
    </span>
  {/if}
{/snippet}

<svelte:window onpointermove={move} onpointerup={up} />

{#if frame && frame.visible && s && (s.enabled || editing)}
  {@const f = frame}
  <div class="root" style:--k={k}>
    {#if editing}
      <!-- Onde o app acha que o jogo desenha o minimapa e o placar (para conferir o cálculo). -->
      {#if f.minimap}<div class="guide" style:left="{f.minimap.x * r}px" style:top="{f.minimap.y * r}px" style:width="{f.minimap.w * r}px" style:height="{f.minimap.h * r}px"></div>{/if}
      {#if f.scoreboard && showTab}<div class="guide" style:left="{f.scoreboard.x * r}px" style:top="{f.scoreboard.y * r}px" style:width="{f.scoreboard.w * r}px" style:height="{f.scoreboard.h * r}px"></div>{/if}
      <div class="edit-bar">
        <span>{t("overlay.editHint")}</span>
        <button onclick={() => api.overlayEdit(false)}>{t("overlay.done")}</button>
      </div>
    {/if}

    {#if s.inhibitors}
      {#each f.inhibitors as inh, i (i)}
        <div class="inhib" class:ally={inh.ally} style:left="{inh.x * r}px" style:top="{inh.y * r}px">{mmss(inh.seconds)}</div>
      {/each}
    {/if}

    {#if s.spells && f.spells.length}
      {@const [x, y] = pos("spells")}
      <div class="widget spells" class:movable={editing} style:left="{x * 100}%" style:top="{y * 100}%" role="presentation" onpointerdown={(e) => down(e, "spells")}>
        {#each f.spells as sp (`${sp.championId}:${sp.spell}`)}
          {@const it = assets?.spells[String(sp.spell)]}
          <img class="champ" src={championIcon(sp.championId)} alt="" />
          {#if it?.icon}<img src={icon(it.icon)} alt="" />{:else}<span>{it?.name ?? ""}</span>{/if}
          <b>{mmss(sp.seconds)}</b>
          <span class="muted">~{mmss(sp.ready)}</span>
        {/each}
      </div>
      {#if showTab}
        {#each f.spells as sp (`${sp.championId}:${sp.spell}`)}
          <div class="spell" style:left="{sp.x * r}px" style:top="{sp.y * r}px">{mmss(sp.seconds)}</div>
        {/each}
      {/if}
    {/if}

    {#if (s.csPerMin && f.cs) || (s.versus && f.versus)}
      {@const [x, y] = pos("cs")}
      <div class="widget cs" class:movable={editing} style:left="{x * 100}%" style:top="{y * 100}%" role="presentation" onpointerdown={(e) => down(e, "cs")}>
        {#if s.csPerMin && f.cs}
          <span><b>{fixed(f.cs.perMin, 1)}</b> {t("overlay.csPerMin")}{#if !(s.versus && f.versus)} <span class="muted">({num(f.cs.total)})</span>{/if}</span>
        {/if}
        <!-- Você agora contra a média de outro elo no mesmo minuto; colorido só o que foge do normal. -->
        {#if s.versus && f.versus}
          <div class="versus">
            <span class="h wide">{t("overlay.versus", { tier: tierName(f.versus.tier) })}</span>
            {#each f.versus.lines as l (l.id)}
              <span class="muted">{t(STAT[l.id])}</span>
              <span class="n {l.verdict}">{num(l.mine)}</span>
              <span class="n muted">{l.id === "cs" ? num(Math.round(l.reference)) : fixed(l.reference, 1)}</span>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    {#if s.nextItem && f.nextItem}
      {@const [x, y] = pos("item")}
      {@const it = assets?.items[String(f.nextItem.id)]}
      <div class="widget item" class:movable={editing} style:left="{x * 100}%" style:top="{y * 100}%" role="presentation" onpointerdown={(e) => down(e, "item")}>
        {#if it?.icon}<img src={icon(it.icon)} alt="" />{/if}
        <span class="txt">
          <span class="label">{t("overlay.buy")}</span>
          <span class="name">{it?.name ?? `#${f.nextItem.id}`}</span>
        </span>
        <span class="gold">{num(f.nextItem.cost)}</span>
      </div>
    {/if}

    <!-- Scout dos dois times: no carregamento e com a tecla do placar. -->
    {#if s.scout && f.scout && (f.loading || showTab)}
      {@const [x, y] = pos("scout")}
      {@const opgg = [...f.scout.enemies, ...f.scout.allies].some((e) => e.season)}
      <div class="widget scout" class:movable={editing} style:left="{x * 100}%" style:top="{y * 100}%" role="presentation" onpointerdown={(e) => down(e, "scout")}>
        {#each [{ ally: false, rows: f.scout.enemies, hidden: f.scout.hiddenEnemies }, { ally: true, rows: f.scout.allies, hidden: f.scout.hiddenAllies }] as side (side.ally)}
          {#if side.rows.length || side.hidden}
            <span class="h team" class:ally={side.ally}>{t(side.ally ? "damageMix.allies" : "damageMix.enemy")}</span>
          {/if}
          {#each side.rows as e, i (e.championId)}
            {#if !i && !(side.ally && f.scout.enemies.length)}<span class="h"></span><span class="h">{t("scout.solo")}</span><span class="h">{t("scout.flex")}</span><span class="h">{t("scout.champion")}</span><span class="h"></span>{/if}
            {@render scoutRow(e, opgg)}
          {/each}
          {#if side.hidden}<span class="muted foot">{t("scout.hidden", { n: side.hidden })}</span>{/if}
        {/each}
        {#if opgg}<span class="muted foot">{t("scout.opgg")}</span>{/if}
      </div>
    {/if}

    <!-- Cartas oferecidas agora: a posição entre elas e o motivo, em cima de cada carta. -->
    {#if s.offered}
      {#each offered as o, i (i)}
        {#if o.place !== null}
          <div class="offer" class:best={o.place === 1 && !o.avoid && !o.off} class:bad={o.avoid || o.off} style:left="{o.x * r}px" style:top="{o.y * r}px">
            <b>#{o.place}</b> <span><i class={o.tag}>{MARK[o.tag]}</i> {o.avoid ? t("cards.avoid") : o.off ? t("cards.offBuild") : t(TAG[o.tag])}</span>
          </div>
        {/if}
      {/each}
    {/if}

    <!-- Cartas do ARAM: Desordem: a lista fixa do campeão (sem WR), com a tecla do placar. -->
    {#if showTab && s.cards && f.cards}
      {@const [x, y] = pos("cards")}
      <div class="widget cards" class:movable={editing} style:left="{x * 100}%" style:top="{y * 100}%" role="presentation" onpointerdown={(e) => down(e, "cards")}>
        {#each rarities(f.cards) as [rarity, list] (rarity)}
          <div class="rar {rarity}">
            <span class="r-name">{t(`cards.${rarity}`)}</span>
            {#each list.slice(0, CARDS) as c (c.name)}
              <span class="c">{#if c.icon}<img src={icon(c.icon)} alt="" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = "hidden")} />{:else}<span class="noimg"></span>{/if}<span class="c-name">{c.name}</span><i class={c.tag}>{MARK[c.tag]}</i></span>
            {/each}
          </div>
        {/each}
        {#if f.cards.avoid.length}
          <div class="rar avoid"><span class="r-name">{t("cards.avoid")}</span><span class="c-name">{f.cards.avoid.map((c) => c.name).join(", ")}</span></div>
        {/if}
        <span class="src">{f.cards.style ? `${t("cards.build")} ${t(`cards.style.${f.cards.style}`)} · ` : ""}arammayhem.com</span>
      </div>
    {/if}

    {#if showTab && s.goldDiff}
      {#each f.lanes as lane, i (i)}
        <div class="lane" class:ally={lane.allyAhead} style:left="{lane.x * r}px" style:top="{lane.y * r}px">
          {#if lane.allyAhead}<span class="arrow">◀</span>{/if}
          <span>{num(lane.gold)}</span>
          {#if !lane.allyAhead}<span class="arrow">▶</span>{/if}
        </div>
      {/each}
    {/if}

    {#if showTab && s.goldGraph && f.graph}
      {@const g = f.graph}
      {@const w = g.rect.w * r}
      {@const h = g.rect.h * r}
      {@const p = graphPaths(g.points, w, h)}
      <div class="graph" style:left="{g.rect.x * r}px" style:top="{g.rect.y * r}px" style:width="{w}px" style:height="{h}px">
        <svg width={w} height={h} viewBox="0 0 {w} {h}" aria-hidden="true">
          <defs>
            <clipPath id="above"><rect x="0" y="0" width={w} height={p.mid} /></clipPath>
            <clipPath id="below"><rect x="0" y={p.mid} width={w} height={h - p.mid} /></clipPath>
          </defs>
          <line x1="0" x2={w} y1={p.mid} y2={p.mid} class="zero" />
          <path d={p.area} class="area ally" clip-path="url(#above)" />
          <path d={p.area} class="area enemy" clip-path="url(#below)" />
          <path d={p.line} class="line" />
        </svg>
        <span class="g-title">{t("overlay.graph")}</span>
        <span class="g-top">+{num(Math.round(p.top))}</span>
        <span class="g-bottom">−{num(Math.round(p.top))}</span>
      </div>
    {/if}
  </div>
{/if}

<style>
  :global(html.overlay), :global(html.overlay body) { background: transparent !important; overflow: hidden; }
  :global(html.overlay-dev body) { background: #2a2f36 !important; }
  .root { position: fixed; inset: 0; pointer-events: none; font: 600 calc(13px * var(--k)) / 1.2 "Segoe UI", system-ui, sans-serif; color: #f0e6d2; }
  .guide { position: absolute; border: 1px dashed rgba(200, 170, 110, 0.7); pointer-events: none; }
  .edit-bar {
    position: absolute; top: 12px; left: 50%; transform: translateX(-50%); display: flex; gap: 10px; align-items: center;
    background: rgba(1, 10, 19, 0.92); border: 1px solid #c8aa6e; border-radius: 6px; padding: 6px 10px;
    font: 13px/1.3 "Segoe UI", system-ui, sans-serif; pointer-events: auto; max-width: 90vw;
  }
  .edit-bar button { pointer-events: auto; }
  .inhib {
    position: absolute; transform: translate(-50%, -50%); padding: 0 calc(3px * var(--k)); border-radius: 3px;
    background: rgba(0, 0, 0, 0.75); color: #7fc4ff; font-size: calc(12px * var(--k)); text-shadow: 0 0 2px #000;
  }
  .inhib.ally { color: #ff6b7d; }
  .widget {
    position: absolute; display: flex; align-items: center; gap: calc(6px * var(--k)); white-space: nowrap;
    background: rgba(1, 10, 19, 0.78); border: 1px solid rgba(200, 170, 110, 0.55); border-radius: 4px;
    padding: calc(3px * var(--k)) calc(7px * var(--k)); text-shadow: 0 0 2px #000;
  }
  .widget.movable { pointer-events: auto; cursor: grab; outline: 1px dashed #c8aa6e; }
  .widget.cs { display: grid; justify-items: start; gap: calc(2px * var(--k)); }
  .versus { display: grid; grid-template-columns: auto auto auto; column-gap: calc(8px * var(--k)); font-size: calc(12px * var(--k)); }
  .versus .wide { grid-column: 1 / -1; }
  .versus .n { text-align: end; font-variant-numeric: tabular-nums; }
  .cs b { color: #c8aa6e; font-size: calc(15px * var(--k)); }
  .muted { color: #a09b8c; font-weight: 400; }
  .spells { display: grid; grid-template-columns: repeat(4, auto); row-gap: calc(3px * var(--k)); }
  .spells img { width: calc(20px * var(--k)); height: calc(20px * var(--k)); border-radius: 3px; }
  .spells .champ { border-radius: 50%; }
  .spells b { color: #ff6b7d; text-align: end; }
  .spell {
    position: absolute; transform: translate(-50%, -50%); padding: 0 calc(2px * var(--k)); border-radius: 3px;
    background: rgba(0, 0, 0, 0.82); color: #ff6b7d; font-size: calc(12px * var(--k)); text-shadow: 0 0 2px #000;
  }
  .widget.scout {
    display: grid; grid-template-columns: auto auto auto auto auto; gap: calc(3px * var(--k)) calc(7px * var(--k)); padding: calc(4px * var(--k)) calc(6px * var(--k));
    background: rgba(1, 10, 19, 0.86); font-size: calc(12px * var(--k));
  }
  .scout img { width: calc(18px * var(--k)); height: calc(18px * var(--k)); border-radius: 50%; }
  .scout .h, .versus .h { color: #c8aa6e; font-size: calc(9px * var(--k)); text-transform: uppercase; }
  .scout .team { grid-column: 1 / -1; color: #ff6b7d; font-weight: 700; line-height: 1.1; }
  .scout .team.ally { color: #5cb8ff; padding-top: calc(2px * var(--k)); border-top: 1px solid rgba(200, 170, 110, 0.35); }
  .scout .wide { grid-column: 2 / -1; }
  .scout .foot { grid-column: 1 / -1; font-size: calc(10px * var(--k)); }
  .scout small { font-size: calc(10px * var(--k)); }
  .good { color: #2fbf71; }
  .bad { color: #ff6b7d; }
  .pills { display: flex; gap: calc(3px * var(--k)); }
  .pills i { font-style: normal; font-size: calc(10px * var(--k)); line-height: 1.4; padding: 0 calc(3px * var(--k)); border: 1px solid currentColor; border-radius: 3px; }
  .pills .off { color: #ff9d5c; }
  .pills .main { color: #e5c76b; }
  .pills .new { color: #5cb8ff; }
  .rank { font-weight: 700; color: #a09b8c; }
  .rank.bronze { color: #c08457; }
  .rank.silver { color: #b8c4cc; }
  .rank.gold { color: #e5c76b; }
  .rank.platinum { color: #4fc3b0; }
  .rank.emerald { color: #2fbf71; }
  .rank.diamond { color: #7fa8ff; }
  .rank.master { color: #c77dff; }
  .rank.grandmaster { color: #ff6b6b; }
  .rank.challenger { color: #7fe0ff; }
  .item { border-color: #2fbf71; box-shadow: 0 0 calc(8px * var(--k)) rgba(47, 191, 113, 0.5); }
  .item img { width: calc(30px * var(--k)); height: calc(30px * var(--k)); border-radius: 3px; }
  .item .txt { display: grid; }
  .item .label { color: #2fbf71; font-size: calc(10px * var(--k)); text-transform: uppercase; }
  .item .gold { color: #e5c76b; }
  .widget.cards { display: grid; gap: calc(6px * var(--k)); width: calc(220px * var(--k)); align-items: start; padding: calc(7px * var(--k)); background: rgba(1, 10, 19, 0.88); white-space: normal; }
  .prismatic { --r: #b98cff; }
  .gold:not(span) { --r: #e5c76b; }
  .silver { --r: #b8c4cc; }
  .avoid { --r: #ff6b7d; }
  .rar { display: grid; gap: calc(2px * var(--k)); border-inline-start: 2px solid var(--r); padding-inline-start: calc(6px * var(--k)); }
  .r-name { color: var(--r); font-size: calc(10px * var(--k)); text-transform: uppercase; }
  .c { display: grid; grid-template-columns: calc(22px * var(--k)) 1fr auto; gap: calc(5px * var(--k)); align-items: center; }
  .c img, .c .noimg { width: calc(22px * var(--k)); height: calc(22px * var(--k)); }
  .c-name { font-size: calc(12px * var(--k)); line-height: 1.15; }
  .c i { font-style: normal; font-size: calc(11px * var(--k)); }
  .c i.strong { color: #e5c76b; }
  .c i.combo { color: #2fbf71; }
  .c i.build { color: #ff9d5c; }
  .c i.class { color: #5cb8ff; }
  .offer {
    position: absolute; transform: translate(-50%, calc(-100% - 6px * var(--k))); display: flex; align-items: center; gap: calc(7px * var(--k));
    background: rgba(1, 10, 19, 0.92); border: 1px solid #a09b8c; border-radius: 5px; padding: calc(3px * var(--k)) calc(9px * var(--k));
    font-size: calc(13px * var(--k)); white-space: nowrap; max-width: calc(340px * var(--k));
  }
  .offer b { font-size: calc(19px * var(--k)); color: #a09b8c; }
  .offer.best { border-color: #2fbf71; box-shadow: 0 0 calc(10px * var(--k)) rgba(47, 191, 113, 0.55); }
  .offer.best b { color: #2fbf71; }
  .offer.bad { border-color: #ff6b7d; color: #ff6b7d; }
  .offer i { font-style: normal; }
  .offer i.strong { color: #e5c76b; }
  .offer i.combo { color: #2fbf71; }
  .offer i.build { color: #ff9d5c; }
  .offer i.class { color: #5cb8ff; }
  .src { color: #a09b8c; font-weight: 400; font-size: calc(9px * var(--k)); }
  .lane {
    position: absolute; transform: translate(-50%, -50%); display: flex; gap: calc(2px * var(--k)); align-items: center;
    color: #ff6b7d; font-size: calc(14px * var(--k)); text-shadow: 0 0 3px #000, 0 0 2px #000;
    background: rgba(0, 0, 0, 0.55); border-radius: 3px; padding: 0 calc(3px * var(--k));
  }
  .lane.ally { color: #5cb8ff; }
  .arrow { font-size: calc(11px * var(--k)); }
  .graph { position: absolute; background: rgba(1, 10, 19, 0.85); border: 1px solid rgba(200, 170, 110, 0.45); border-radius: 6px; }
  .graph svg { display: block; }
  .zero { stroke: rgba(160, 155, 140, 0.6); stroke-dasharray: 4 4; }
  .area.ally { fill: rgba(92, 184, 255, 0.25); }
  .area.enemy { fill: rgba(255, 107, 125, 0.25); }
  .line { fill: none; stroke: #c8aa6e; stroke-width: 2; }
  .g-title { position: absolute; left: 8px; top: 4px; font-size: calc(11px * var(--k)); color: #c8aa6e; text-transform: uppercase; }
  .g-top, .g-bottom { position: absolute; right: 6px; font-size: calc(10px * var(--k)); color: #a09b8c; font-weight: 400; }
  .g-top { top: 4px; }
  .g-bottom { bottom: 4px; }
</style>
