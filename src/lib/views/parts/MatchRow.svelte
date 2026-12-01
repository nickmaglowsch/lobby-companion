<script lang="ts">
  // Uma partida do histórico. Clicar abre a análise.
  import { championIcon, icon, laneName, type MatchLine } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { fixed, num, pts, t } from "$lib/i18n/index.svelte";
  import { ago, clock, day, kda, queueName, rankName } from "./profile";

  let { g, look = "row" }: { g: MatchLine; look?: string } = $props();
  const kind = $derived(g.remake ? "remake" : g.win ? "win" : "loss");
  const item = (id: number) => app.assets?.items[id];
</script>

<button class="row {kind} {look}" data-ui="match-row" onclick={() => app.openMatch(g.id)} disabled={g.remake} title={day(g.created)}>
  <span class="champ"><img src={championIcon(g.champion)} alt={app.champName(g.champion)} title={app.champName(g.champion)} /><span class="lvl">{g.level}</span></span>
  <span class="col what">
    <b class:up={kind === "win"} class:down={kind === "loss"}>{t(`result.${kind}`)}
      {#if g.lp}<span class="lp" title={rankName(g.lp)}>{pts(g.lp.delta, 0)} {t("home.lpShort")}</span>{/if}</b>
    <span class="muted">{queueName(g.queue)}{g.lane ? ` · ${laneName(g.lane)}` : ""}</span>
    <span class="muted">{clock(g.duration)} · {ago(g.created)}</span>
  </span>
  <span class="col num">
    <b dir="ltr">{g.kills} / <span class="down">{g.deaths}</span> / {g.assists}</b>
    <span class="muted">{kda(g.kills, g.deaths, g.assists)} KDA{#if g.detail}{" · "}{t("home.kp", { n: Math.round(g.detail.kp * 100) })}{/if}</span>
    <span class="muted">{g.cs} CS ({fixed(g.cs / Math.max(1, g.duration / 60), 1)}) · {num(Math.round(g.gold / 100) / 10)}k</span>
  </span>
  <span class="items">
    {#each [...g.items.slice(0, 6), g.items[6] ?? 0] as id, i (i)}
      {#if id && item(id)}<img src={icon(item(id)?.icon)} alt={item(id)?.name} title={item(id)?.name} />{:else}<i></i>{/if}
    {/each}
  </span>
</button>

<style>
  .row { display: grid; grid-template-columns: 40px minmax(84px, 1fr) minmax(96px, 1fr) auto; gap: 8px; align-items: center; width: 100%; text-align: start; padding: 5px 8px;
    border: var(--bw) solid var(--card-border); border-inline-start: 3px solid var(--muted); border-radius: var(--r-sm); background: var(--panel); font-size: calc(11px * var(--fs)); line-height: 1.3; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .row.win { border-inline-start-color: var(--good); }
  .row.loss { border-inline-start-color: var(--bad); }
  .champ { position: relative; height: 38px; }
  .champ img { width: 38px; height: 38px; border-radius: var(--r-icon); }
  .lvl { position: absolute; bottom: -3px; inset-inline-end: -1px; background: var(--bg); border-radius: var(--r-sm); padding: 0 3px; font-size: calc(9px * var(--fs)); }
  .col { display: grid; min-width: 0; }
  .col > * { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .col b { font-size: calc(12px * var(--fs)); }
  .num b { justify-self: start; }
  .lp { color: var(--text); font-weight: 400; font-size: calc(11px * var(--fs)); }
  .num { font-variant-numeric: tabular-nums; }
  .items { display: grid; grid-template-columns: repeat(4, 18px); gap: 2px; }
  .items img, .items i { width: 18px; height: 18px; border-radius: var(--r-icon); background: var(--panel-2); }
  .row.compact { grid-template-columns: 26px minmax(84px, 1fr) minmax(96px, 1fr) auto; padding: 2px 8px; }
  .compact .champ, .compact .champ img { width: 26px; height: 26px; }
  .compact .lvl, .compact .col .muted:last-child { display: none; }
  .compact .items { grid-template-columns: repeat(7, 18px); }
  .row.tile { padding: 10px 12px; border-inline-start-width: 0; box-shadow: var(--shadow); }
  .tile.win { background: var(--panel) linear-gradient(90deg, color-mix(in srgb, var(--good) 16%, transparent), transparent 55%); }
  .tile.loss { background: var(--panel) linear-gradient(90deg, color-mix(in srgb, var(--bad) 16%, transparent), transparent 55%); }
</style>
