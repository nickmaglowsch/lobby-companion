<script lang="ts">
  // Linhazinha de uma série (uma partida por ponto), com a média móvel de 5 por cima dos pontos.
  // Sem eixo: o número ao lado diz o valor; isto só mostra para onde vai.
  let { values, tone = "even", width = 72, height = 22, lowerBetter = false }: {
    values: number[]; tone?: "good" | "even" | "bad"; width?: number; height?: number; lowerBetter?: boolean;
  } = $props();
  const smooth = $derived(values.map((_, i) => {
    const w = values.slice(Math.max(0, i - 4), i + 1);
    return w.reduce((a, b) => a + b, 0) / w.length;
  }));
  const lo = $derived(Math.min(...values));
  const hi = $derived(Math.max(...values));
  const x = (i: number) => (values.length < 2 ? width / 2 : 2 + (i * (width - 4)) / (values.length - 1));
  // Menor é melhor: o gráfico vira de cabeça para baixo, para "subir" ser sempre bom.
  const y = (v: number) => {
    const f = hi === lo ? 0.5 : (v - lo) / (hi - lo);
    return 2 + (lowerBetter ? f : 1 - f) * (height - 4);
  };
  const line = $derived(smooth.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join(""));
</script>

{#if values.length}
  <svg {width} {height} viewBox="0 0 {width} {height}" class={tone} aria-hidden="true">
    {#each values as v, i (i)}<circle cx={x(i)} cy={y(v)} r="1.2" />{/each}
    <path d={line} />
  </svg>
{/if}

<style>
  svg { flex: none; display: block; overflow: visible; --c: color-mix(in srgb, var(--text) 72%, var(--muted)); }
  .good { --c: var(--good); }
  .bad { --c: var(--bad); }
  circle { fill: var(--muted); opacity: 0.45; }
  path { fill: none; stroke: var(--c); stroke-width: 1.75; stroke-linecap: round; stroke-linejoin: round; filter: drop-shadow(0 0 3px color-mix(in srgb, var(--c) 40%, transparent)); }
</style>
