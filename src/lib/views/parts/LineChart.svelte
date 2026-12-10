<script lang="ts">
  // Linha ao longo do tempo com uma linha de base opcional e marcas de eventos. O valor aparece ao
  // passar o mouse (ou com as setas do teclado). Uma série, mais uma de comparação opcional (`ref`,
  // com a área pintada embaixo) e faixas de destaque no eixo do tempo.
  interface Pt { x: number; y: number }
  interface Tick { y: number; label: string; color?: string }
  interface Mark { x: number; label: string; good: boolean | null }
  let {
    points, ticks, label, tip, min, max, base = null, marks = [], xTicks = [], height = 120, step = false, left = 44, area: filled = true, dots = null,
    ref = null, refColor = "var(--muted)", bands = [], domain = null, dashed = null, cursor = null,
  }: {
    points: Pt[]; ticks: Tick[];
    /** Nome do gráfico para leitores de tela. */
    label: string;
    /** Texto do ponto em foco. */
    tip: (i: number) => string;
    min: number; max: number;
    /** Linha de base: acima em verde, abaixo em vermelho. */
    base?: number | null;
    marks?: Mark[];
    xTicks?: { x: number; label: string }[];
    height?: number;
    step?: boolean;
    /** Espaço dos nomes do eixo. */
    left?: number;
    /** Preenche a área embaixo da linha. */
    area?: boolean;
    /** Uma bolinha em cada ponto, com a cor dela (ex.: `var(--rank-emerald)`). */
    dots?: string[] | null;
    /** Série de comparação, nos mesmos `x` de `points` (ex.: a média do elo). */
    ref?: Pt[] | null;
    refColor?: string;
    /** Trechos do eixo x pintados: verde (`good`) ou vermelho. */
    bands?: { from: number; to: number; good: boolean }[];
    /** Começo e fim do eixo x (sem isso, o primeiro e o último ponto). */
    domain?: [number, number] | null;
    /** `dashed[i]`: o trecho que chega ao ponto `i` é tracejado (ex.: muito tempo sem registro). */
    dashed?: boolean[] | null;
    /** Um momento escolhido fora do gráfico (ex.: "para rever no replay"): uma linha tracejada em `--gold`. */
    cursor?: number | null;
  } = $props();
  // Com muitos pontos, bolinhas menores para não virarem uma faixa.
  const r = $derived(points.length > 120 ? 2 : points.length > 50 ? 2.75 : 3.5);

  const RIGHT = 8, TOP = 8;
  const LEFT = $derived(left);
  const bottom = $derived(xTicks.length ? 18 : 6);
  let width = $state(300);
  let hover = $state<number | null>(null);
  const x0 = $derived(domain?.[0] ?? points[0]?.x ?? 0);
  const x1 = $derived(domain?.[1] ?? points.at(-1)?.x ?? 1);
  // Pontas da linha (com `domain`, a área não passa delas).
  const p0 = $derived(points[0]?.x ?? x0);
  const p1 = $derived(points.at(-1)?.x ?? x1);
  const sx = $derived((x: number) => LEFT + (x1 > x0 ? (x - x0) / (x1 - x0) : 0.5) * (width - LEFT - RIGHT));
  const sy = $derived((y: number) => TOP + (1 - (y - min) / Math.max(max - min, 1e-9)) * (height - TOP - bottom));
  const path = $derived(
    points.map((p, i) => (i && step ? `H${sx(p.x).toFixed(1)}V${sy(p.y).toFixed(1)}` : `${i ? "L" : "M"}${sx(p.x).toFixed(1)} ${sy(p.y).toFixed(1)}`)).join(""),
  );
  const zero = $derived(base === null ? height - bottom : sy(base));
  const area = $derived(points.length && filled ? `${path}L${sx(p1).toFixed(1)} ${zero}L${sx(p0).toFixed(1)} ${zero}Z` : "");
  // Com `dashed`, a linha vira duas: a cheia e a dos trechos tracejados.
  const parts = $derived.by(() => {
    if (!dashed?.some(Boolean)) return null;
    let solid = "", dash = "";
    const xy = (p: Pt) => `${sx(p.x).toFixed(1)} ${sy(p.y).toFixed(1)}`;
    points.forEach((p, i) => {
      if (!i) solid += `M${xy(p)}`;
      else if (dashed[i]) { dash += `M${xy(points[i - 1])}L${xy(p)}`; solid += `M${xy(p)}`; }
      else solid += `L${xy(p)}`;
    });
    return { solid, dash };
  });
  const line = (list: Pt[]) => list.map((p, i) => `${i ? "L" : "M"}${sx(p.x).toFixed(1)} ${sy(p.y).toFixed(1)}`).join("");
  const refPath = $derived(ref?.length ? line(ref) : "");
  const refArea = $derived(ref?.length ? `${refPath}L${sx(ref.at(-1)!.x).toFixed(1)} ${height - bottom}L${sx(ref[0].x).toFixed(1)} ${height - bottom}Z` : "");
  const uid = `lc${Math.random().toString(36).slice(2, 8)}`;

  function nearest(e: PointerEvent) {
    const box = (e.currentTarget as Element).getBoundingClientRect();
    const px = e.clientX - box.left;
    let best = 0;
    for (let i = 1; i < points.length; i++) if (Math.abs(sx(points[i].x) - px) < Math.abs(sx(points[best].x) - px)) best = i;
    hover = points.length ? best : null;
  }
  function key(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const d = e.key === "ArrowLeft" ? -1 : 1;
    hover = Math.min(points.length - 1, Math.max(0, (hover ?? (d > 0 ? -1 : points.length)) + d));
  }
  const at = $derived(hover === null ? undefined : points[hover]);
  // A dica fica ao lado do ponto (à direita, ou à esquerda na metade direita), sempre dentro do gráfico.
  let tipWidth = $state(0);
  const tipLeft = (x: number) => {
    const want = x > width / 2 ? x - tipWidth - 8 : x + 8;
    return Math.max(0, Math.min(want, width - tipWidth));
  };
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div class="chart" dir="ltr" bind:clientWidth={width} role="img" aria-label={label} tabindex="0"
  onpointermove={nearest} onpointerleave={() => (hover = null)} onkeydown={key} onblur={() => (hover = null)}>
  <svg {width} {height} aria-hidden="true">
    {#if base !== null}
      <defs>
        <clipPath id="{uid}a"><rect x="0" y="0" {width} height={Math.max(0, zero)} /></clipPath>
        <clipPath id="{uid}b"><rect x="0" y={zero} {width} height={Math.max(0, height - zero)} /></clipPath>
      </defs>
    {/if}
    {#each ticks as tk (tk.y)}
      <line class="grid" x1={LEFT} x2={width - RIGHT} y1={sy(tk.y)} y2={sy(tk.y)} />
      <text class="tick" x={LEFT - 6} y={sy(tk.y) + 3} text-anchor="end" style:fill={tk.color ?? null}>{tk.label}</text>
    {/each}
    {#each bands as b, i (i)}<rect class="band" class:good={b.good} x={sx(b.from)} y={TOP} width={Math.max(0, sx(b.to) - sx(b.from))} height={height - TOP - bottom} />{/each}
    {#if ref?.length}<path class="ref-fill" d={refArea} style:fill={refColor} /><path class="ref" d={refPath} style:stroke={refColor} />{/if}
    {#each xTicks as tk (tk.x)}<text class="tick" x={sx(tk.x)} y={height - 4} text-anchor={tk.x === x0 ? "start" : tk.x === x1 ? "end" : "middle"}>{tk.label}</text>{/each}
    {#if base === null}
      <path class="fill" d={area} />
      {#if parts}<path class="line" d={parts.solid} /><path class="line gap" d={parts.dash} />{:else}<path class="line" d={path} />{/if}
    {:else}
      <path class="fill up" d={area} clip-path="url(#{uid}a)" />
      <path class="fill down" d={area} clip-path="url(#{uid}b)" />
      <line class="base" x1={LEFT} x2={width - RIGHT} y1={zero} y2={zero} />
      <path class="line" d={path} />
    {/if}
    {#each marks as m, i (i)}
      <g class:good={m.good === true} class:bad={m.good === false} class="mark">
        <title>{m.label}</title>
        <line x1={sx(m.x)} x2={sx(m.x)} y1={m.good === false ? height - bottom : TOP} y2={m.good === false ? height - bottom - 7 : TOP + 7} />
      </g>
    {/each}
    {#if cursor !== null && cursor >= x0 && cursor <= x1}<line class="pin" x1={sx(cursor)} x2={sx(cursor)} y1={TOP} y2={height - bottom} />{/if}
    {#if dots}
      {#each points as p, i (i)}<circle class="dot tier" cx={sx(p.x)} cy={sy(p.y)} {r} style:fill={dots[i]} />{/each}
    {:else if points.length === 1}<circle class="dot" cx={sx(points[0].x)} cy={sy(points[0].y)} r="4" />{/if}
    {#if at}
      <line class="cross" x1={sx(at.x)} x2={sx(at.x)} y1={TOP} y2={height - bottom} />
      {#if ref?.[hover ?? -1]}<circle class="dot" cx={sx(at.x)} cy={sy(ref[hover!].y)} r="3.5" style:fill={refColor} />{/if}
      <circle class="dot" cx={sx(at.x)} cy={sy(at.y)} r={dots ? r + 2 : 4} style:fill={dots && hover !== null ? dots[hover] : null} />
    {/if}
  </svg>
  {#if at && hover !== null}
    <div class="tip" bind:clientWidth={tipWidth} style="left: {tipLeft(sx(at.x))}px; top: {Math.max(0, sy(at.y) - 30)}px">{tip(hover)}</div>
  {/if}
</div>

<style>
  .chart { position: relative; min-width: 0; outline: none; }
  .chart:focus-visible { box-shadow: 0 0 0 1px var(--gold-dim); border-radius: var(--r-sm); }
  svg { display: block; }
  .grid { stroke: var(--line); }
  .tick { fill: var(--muted); font-size: var(--t-2xs); font-variant-numeric: tabular-nums; }
  .line { fill: none; stroke: var(--gold); stroke-width: 2; stroke-linejoin: round; }
  .line.gap { stroke-dasharray: 3 4; opacity: 0.55; }
  .fill { fill: var(--gold); opacity: 0.1; }
  .fill.up { fill: var(--good); opacity: 0.22; }
  .fill.down { fill: var(--bad); opacity: 0.22; }
  .base { stroke: var(--muted); stroke-dasharray: 3 3; opacity: 0.6; }
  .mark line { stroke: var(--muted); stroke-width: 2; }
  .mark.good line { stroke: var(--good); }
  .mark.bad line { stroke: var(--bad); }
  .ref { fill: none; stroke-width: 2; stroke-linejoin: round; }
  .ref-fill { opacity: 0.14; }
  .band { fill: var(--bad); opacity: 0.08; }
  .band.good { fill: var(--good); }
  .cross { stroke: var(--muted); opacity: 0.6; }
  .pin { stroke: var(--gold); stroke-width: 1.5; stroke-dasharray: 4 3; }
  .dot { fill: var(--gold); stroke: var(--panel); stroke-width: 2; }
  .dot.tier { stroke-width: 1; }
  .tip { position: absolute; z-index: 2; width: max-content; max-width: 100%; box-sizing: border-box; background: var(--bg); border: 1px solid var(--gold-dim); border-radius: var(--r-sm); padding: 2px 6px; font-size: var(--t-xs); pointer-events: none; }
</style>
