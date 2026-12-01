<script lang="ts">
  // Uma linha por campeão ao longo da partida: a escolhida em destaque, as outras apagadas na cor do
  // time, o campeão no fim de cada uma e a lista dos dois times ao lado.
  import { championIcon, type Review, type ReviewRow, type SeriesId } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { num, t } from "$lib/i18n/index.svelte";
  import { at, compact } from "./profile";

  let { r, id }: { r: Review; id: SeriesId } = $props();

  const LEFT = 34, RIGHT = 34, TOP = 10, BOTTOM = 20;
  let width = $state(420);
  let height = $state(280);
  let chosen = $state<number | null>(null);
  let over = $state<number | null>(null);
  let hover = $state<number | null>(null);
  const me = $derived(r.rows.findIndex((x) => x.me));
  const focus = $derived(over ?? chosen ?? me);
  const values = (x: ReviewRow) => x.series[id];
  const last = (x: ReviewRow) => values(x).at(-1) ?? 0;
  const times = $derived(r.points.map((p) => p.t));
  const end = $derived(times.at(-1) ?? 1);
  const step = $derived.by(() => {
    const top = Math.max(1, ...r.rows.map(last));
    const raw = top / 4;
    const mag = 10 ** Math.floor(Math.log10(raw));
    return Math.max(1, [1, 2, 2.5, 5, 10].map((x) => x * mag).find((x) => x >= raw) ?? raw);
  });
  const max = $derived(Math.max(step, Math.ceil(Math.max(1, ...r.rows.map(last)) / step) * step));
  const ticks = $derived(Array.from({ length: Math.round(max / step) + 1 }, (_, i) => i * step));
  const minutes = $derived.by(() => {
    const out: number[] = [];
    for (let m = 5; m * 60000 <= end - 30000; m += 5) out.push(m);
    return out;
  });
  const sx = $derived((x: number) => LEFT + (x / Math.max(1, end)) * (width - LEFT - RIGHT));
  const sy = $derived((y: number) => TOP + (1 - y / max) * (height - TOP - BOTTOM));
  const path = (x: ReviewRow) => values(x).map((v, i) => `${i ? "L" : "M"}${sx(times[i]).toFixed(1)} ${sy(v).toFixed(1)}`).join("");
  // Ícones no fim das linhas, afastados para não se cobrirem.
  const ends = $derived.by(() => {
    const SIZE = 17;
    const list = r.rows.map((x, i) => ({ i, y: sy(last(x)) })).sort((a, b) => a.y - b.y);
    for (let k = 1; k < list.length; k++) list[k].y = Math.max(list[k].y, list[k - 1].y + SIZE);
    const floor = height - BOTTOM + 4;
    for (let k = list.length - 1; k >= 0; k--) list[k].y = Math.min(list[k].y, floor - (list.length - 1 - k) * SIZE);
    return list;
  });
  const sides = $derived([true, false].map((ally) => {
    const rows = r.rows.map((x, i) => ({ x, i })).filter(({ x }) => x.ally === ally);
    return { ally, rows, total: rows.reduce((a, { x }) => a + last(x), 0) };
  }));
  const short = (v: number) => (id === "level" ? num(v) : compact(v));

  function move(e: PointerEvent) {
    const x = e.clientX - (e.currentTarget as Element).getBoundingClientRect().left;
    let best = 0;
    for (let i = 1; i < times.length; i++) if (Math.abs(sx(times[i]) - x) < Math.abs(sx(times[best]) - x)) best = i;
    hover = times.length ? best : null;
  }
</script>

<div class="players" data-ui="match-graph">
  <div class="plot" dir="ltr" bind:clientWidth={width} bind:clientHeight={height} role="img" aria-label={t(`stat.${id}Total`)}
    onpointermove={move} onpointerleave={() => (hover = null)}>
    <svg {width} {height} aria-hidden="true">
      {#each ticks as y (y)}
        <line class="grid" x1={LEFT} x2={width - RIGHT} y1={sy(y)} y2={sy(y)} />
        <text class="tick" x={LEFT - 6} y={sy(y) + 3} text-anchor="end">{short(y)}</text>
      {/each}
      {#each minutes as m (m)}<text class="tick" x={sx(m * 60000)} y={height - 5} text-anchor="middle">{m}′</text>{/each}
      {#each r.rows as x, i (i)}{#if i !== focus}<path class="line {x.ally ? 'ally' : 'enemy'}" d={path(x)} />{/if}{/each}
      {#each ends as p (p.i)}<line class="lead" x1={sx(end)} y1={sy(last(r.rows[p.i]))} x2={width - RIGHT + 10} y2={p.y} />{/each}
      {#if r.rows[focus]}
        <path class="line on" d={path(r.rows[focus])} />
        {#if hover !== null}<circle class="dot" cx={sx(times[hover])} cy={sy(values(r.rows[focus])[hover] ?? 0)} r="4" />{/if}
      {/if}
    </svg>
    {#each ends as p (p.i)}
      <img class="end {r.rows[p.i].ally ? 'ally' : 'enemy'}" class:on={p.i === focus} src={championIcon(r.rows[p.i].champion)} alt="" style="left: {width - RIGHT + 10}px; top: {p.y - 8}px" />
    {/each}
    {#if hover !== null && r.rows[focus]}
      {@const x = sx(times[hover])}
      <div class="tip" class:flip={x > width / 2} style="left: {x}px; top: {Math.max(0, sy(values(r.rows[focus])[hover] ?? 0) - 32)}px">{at(times[hover])} · {app.champName(r.rows[focus].champion)} {num(values(r.rows[focus])[hover] ?? 0)}</div>
    {/if}
  </div>
  <div class="list">
    {#each sides as s (s.ally)}
      <div class="head"><b class={s.ally ? "ally" : "enemy"}>{t(s.ally ? "review.ally" : "review.enemy")}</b>{#if id !== "level"}<span>{short(s.total)}</span>{/if}</div>
      {#each s.rows as { x, i } (i)}
        <button class:on={i === focus} aria-pressed={i === focus} title={app.champName(x.champion)} onclick={() => (chosen = i)} onpointerenter={() => (over = i)} onpointerleave={() => (over = null)}>
          <img src={championIcon(x.champion)} alt={app.champName(x.champion)} /><span>{short(last(x))}</span>
        </button>
      {/each}
    {/each}
  </div>
</div>

<style>
  .players { display: grid; grid-template-columns: minmax(0, 1fr) 118px; gap: 10px; min-height: 0; }
  .plot { position: relative; min-width: 0; min-height: 260px; overflow: hidden; }
  svg { position: absolute; inset: 0; }
  .grid { stroke: var(--line); }
  .tick { fill: var(--muted); font-size: calc(10px * var(--fs)); font-variant-numeric: tabular-nums; }
  .line { fill: none; stroke-width: 1.5; stroke-linejoin: round; }
  .line.ally { stroke: var(--ally); opacity: 0.28; }
  .line.enemy { stroke: var(--enemy); opacity: 0.28; }
  .line.on { stroke: var(--gold); stroke-width: 2.5; }
  .lead { stroke: var(--muted); opacity: 0.25; }
  .dot { fill: var(--gold); stroke: var(--panel); stroke-width: 2; }
  .end { position: absolute; width: 16px; height: 16px; box-sizing: border-box; border-radius: var(--r-icon); border: 1px solid; opacity: 0.6; }
  .end.ally { border-color: var(--ally); }
  .end.enemy { border-color: var(--enemy); }
  .end.on { border-color: var(--gold); opacity: 1; }
  .tip { position: absolute; z-index: 2; transform: translateX(8px); background: var(--bg); border: 1px solid var(--gold-dim); border-radius: var(--r-sm); padding: 2px 6px; font-size: calc(11px * var(--fs)); white-space: nowrap; pointer-events: none; }
  .tip.flip { transform: translateX(calc(-100% - 8px)); }
  .list { display: grid; align-content: start; gap: 2px; }
  .head { display: flex; justify-content: space-between; font-size: calc(11px * var(--fs)); color: var(--muted); padding: 2px 8px; }
  .head + button { margin-top: 0; }
  button + .head { margin-top: 6px; }
  .head .ally { color: var(--ally); }
  .head .enemy { color: var(--enemy); }
  .list button { display: flex; justify-content: space-between; align-items: center; border: none; background: var(--panel-2); color: var(--muted); padding: 2px 8px 2px 6px; font-size: calc(11px * var(--fs)); font-variant-numeric: tabular-nums; }
  .list button.on { background: color-mix(in srgb, var(--gold) 22%, transparent); color: var(--text); font-weight: 700; }
  .list img { width: 18px; height: 18px; border-radius: 50%; }
  @media (max-width: 640px) { .players { grid-template-columns: minmax(0, 1fr); } .list { grid-template-columns: repeat(5, 1fr); } .head { grid-column: 1 / -1; } .plot { height: 260px; } }
</style>
