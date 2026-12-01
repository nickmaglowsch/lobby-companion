<script lang="ts">
  // Uma peça de janelinha própria (`overlay.custom` do tema): linha, coluna, texto, barra, anel, ícone
  // do próximo item, imagem do tema ou a linha do ouro. Só dados que o overlay já tem.
  import { COLOR_TOKENS, type Node } from "$lib/theme/schema";
  import NodeView from "./NodeView.svelte";
  import Ring from "./Ring.svelte";

  let { n, data, numbers, itemIcon, points }: {
    n: Node; data: Record<string, string | number | null>; numbers: Record<string, number>; itemIcon: string; points: [number, number][];
  } = $props();
  const color = $derived(!n.color ? "" : n.color === "text" ? "var(--w-text, var(--o-text))" : n.color === "accent" ? "var(--hi)" : COLOR_TOKENS.includes(n.color) ? `var(--o-${n.color})` : n.color);
  const text = $derived((n.text ?? "").replace(/\{([\w.]+)\}/g, (_, k: string) => String(data[k] ?? "")));
  const part = $derived(Math.min(1, Math.max(0, (numbers[n.value ?? ""] ?? 0) / (n.max ?? 10))));
  const px = (v: number) => `calc(${v}px * var(--k))`;
  const path = $derived.by(() => {
    const end = Math.max(60, points.at(-1)?.[0] ?? 60);
    const top = Math.max(1000, ...points.map(([, v]) => Math.abs(v)));
    return points.map(([x, v], i) => `${i ? "L" : "M"}${((x / end) * 100).toFixed(1)} ${(50 - (v / top) * 46).toFixed(1)}`).join("");
  });
</script>

{#if n.type === "row" || n.type === "col"}
  <span class="box {n.type}" style:gap={px(n.gap ?? 4)} style:align-items={n.align ?? (n.type === "row" ? "center" : "start")}>
    {#each n.children ?? [] as c, i (i)}<NodeView n={c} {data} {numbers} {itemIcon} {points} />{/each}
  </span>
{:else if n.type === "text"}
  <span class:upper={n.upper} style:color={color || undefined} style:font-size={n.size ? px(n.size) : undefined} style:font-weight={n.weight}>{text}</span>
{:else if n.type === "bar"}
  <span class="bar" style:width={px(n.width ?? 80)} style:height={px(n.height ?? 5)}><i style:width="{part * 100}%" style:background={color || "var(--hi)"}></i></span>
{:else if n.type === "ring"}
  <Ring value={part} size={n.size ?? 44} thick={Math.max(2, (n.size ?? 44) / 11)} color={color || "var(--hi)"}>{data[n.value ?? ""]}</Ring>
{:else if n.type === "icon"}
  {#if itemIcon}<img src={itemIcon} alt="" style:width={px(n.size ?? 24)} style:height={px(n.size ?? 24)} />{/if}
{:else if n.type === "image"}
  <span class="image" style:width={px(n.width ?? 32)} style:height={px(n.height ?? 32)} style:background-image="var(--asset-{n.asset})"></span>
{:else if n.type === "line"}
  <svg viewBox="0 0 100 100" preserveAspectRatio="none" style:width={px(n.width ?? 90)} style:height={px(n.height ?? 28)} aria-hidden="true"><path d={path} style:stroke={color || "var(--hi)"} /></svg>
{/if}

<style>
  .box { display: flex; }
  .col { flex-direction: column; }
  .upper { text-transform: uppercase; letter-spacing: 0.05em; }
  .bar { display: block; border-radius: 99px; overflow: hidden; background: rgb(255 255 255 / 0.14); }
  .bar i { display: block; height: 100%; }
  img { border-radius: 3px; }
  .image { background: center / contain no-repeat; }
  path { fill: none; stroke-width: 2; vector-effect: non-scaling-stroke; }
</style>
