<script lang="ts">
  // Anel aberto com um número seu no meio. É a estatística, nunca uma nota: o traço é quanto ela
  // preenche da escala e a marca é a comparação escolhida.
  let { value, mark = null, text, label, tone = "even" }: {
    /** 0 a 1. */
    value: number;
    /** Onde cai a comparação, 0 a 1. */
    mark?: number | null;
    text: string;
    label: string;
    tone?: "good" | "even" | "bad";
  } = $props();

  const R = 42;
  const START = 135, SWEEP = 270;
  const clamp = (x: number) => Math.min(1, Math.max(0, x));
  const at = (f: number, r: number) => {
    const a = ((START + clamp(f) * SWEEP) * Math.PI) / 180;
    return [50 + r * Math.cos(a), 50 + r * Math.sin(a)];
  };
  const arc = (f: number) => {
    const [x0, y0] = at(0, R);
    const [x1, y1] = at(f, R);
    return `M${x0.toFixed(2)} ${y0.toFixed(2)}A${R} ${R} 0 ${f * SWEEP > 180 ? 1 : 0} 1 ${x1.toFixed(2)} ${y1.toFixed(2)}`;
  };
  const TICKS = Array.from({ length: 46 }, (_, i) => i / 45);
</script>

<div class="gauge {tone}">
  <svg viewBox="0 0 100 92" aria-hidden="true">
    {#each TICKS as f (f)}
      {@const a = at(f, 39.5)}
      {@const b = at(f, 44.5)}
      <line class="tick" x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} />
    {/each}
    {#if value > 0.004}<path class="arc" d={arc(clamp(value))} />{/if}
    {#if mark !== null}
      {@const a = at(mark, 36)}
      {@const b = at(mark, 48)}
      <line class="mark" x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} />
    {/if}
  </svg>
  <div class="in"><b>{text}</b><span>{label}</span></div>
</div>

<style>
  .gauge { position: relative; width: 112px; margin-inline: auto; color: var(--text); }
  .good { color: var(--good); }
  .bad { color: var(--bad); }
  svg { display: block; width: 100%; overflow: visible; }
  .tick { stroke: var(--muted); stroke-width: 1; opacity: 0.35; }
  .arc { fill: none; stroke: currentColor; stroke-width: 6; }
  .mark { stroke: var(--gold); stroke-width: 2; }
  .in { position: absolute; inset: 0; display: grid; align-content: center; justify-items: center; text-align: center; }
  .in b { color: var(--text); font-size: calc(24px * var(--fs)); line-height: 1.1; font-variant-numeric: tabular-nums; }
  .in span { color: var(--muted); font-size: calc(10px * var(--fs)); line-height: 1.2; max-width: 74px; }
</style>
