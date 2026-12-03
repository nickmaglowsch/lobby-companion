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
  // Gradiente do traço: id próprio por anel (há três na tela).
  const uid = $props.id();
  const id = `g${uid}`;
  const [gx0, gy0] = at(0, R);
  const [gx1, gy1] = at(1, R);
</script>

<div class="gauge {tone}">
  <svg viewBox="0 0 100 92" aria-hidden="true">
    <defs>
      <linearGradient {id} gradientUnits="userSpaceOnUse" x1={gx0} y1={gy0} x2={gx1} y2={gy1}>
        <stop offset="0" stop-color="currentColor" stop-opacity="0.45" />
        <stop offset="1" stop-color="currentColor" />
      </linearGradient>
    </defs>
    <!-- Trilho translúcido do anel inteiro, o traço com degradê e brilho, e a comparação como um ponto. -->
    <path class="rail" d={arc(1)} />
    {#if value > 0.004}<path class="arc" d={arc(clamp(value))} stroke="url(#{id})" />{/if}
    {#if mark !== null}
      {@const p = at(mark, R)}
      <circle class="mark" cx={p[0]} cy={p[1]} r="3.6" />
    {/if}
  </svg>
  <div class="in"><b>{text}</b><span title={label}>{label}</span></div>
</div>

<style>
  .gauge { position: relative; width: 116px; margin-inline: auto; color: color-mix(in srgb, var(--text) 80%, var(--muted)); }
  .good { color: var(--good); }
  .bad { color: var(--bad); }
  svg { display: block; width: 100%; overflow: visible; }
  .rail { fill: none; stroke: color-mix(in srgb, var(--text) 10%, transparent); stroke-width: 6; stroke-linecap: round; }
  .arc { fill: none; stroke-width: 6; stroke-linecap: round; filter: drop-shadow(0 0 4px color-mix(in srgb, currentColor 55%, transparent)); }
  .mark { fill: var(--gold); stroke: var(--panel); stroke-width: 1.6; }
  .in { position: absolute; inset: 0; display: grid; align-content: center; justify-items: center; text-align: center; }
  .in b { color: var(--text); font-size: var(--t-2xl); font-weight: 700; line-height: 1.1; letter-spacing: -0.01em; font-variant-numeric: tabular-nums; text-shadow: 0 1px 8px rgb(0 0 0 / 0.35); }
  /* Cabe dentro do arco: várias palavras quebram em linhas; uma palavra maior que a largura termina em
     reticências (o nome inteiro fica na dica). Só o eixo x é cortado, para não comer acentos. */
  .in span { color: var(--muted); font-size: var(--t-2xs); line-height: 1.2; max-width: 74px; overflow-x: clip; text-overflow: ellipsis; }
</style>
