<script lang="ts">
  // Uma tela do app dentro do estúdio: um iframe da própria página com dados de exemplo, no tamanho
  // de verdade e reduzido para caber. O overlay fica por cima de um cenário desenhado em CSS.
  import type { PreviewScreen } from "./screens";

  let { s, size, scene, move = false, fit = "contain", clickable = true, lazy = false }: {
    s: PreviewScreen; size: [number, number]; scene: number; move?: boolean;
    fit?: "contain" | "width"; clickable?: boolean; lazy?: boolean;
  } = $props();
  let cw = $state(0);
  let ch = $state(0);
  const [w, h] = $derived<[number, number]>(s.group === "overlay" ? [1920, 1080] : s.classic ? [480, 780] : size);
  const k = $derived(Math.max(0.05, Math.min(1, cw / w, fit === "contain" ? ch / h : 1)));
  const src = $derived(`/?previa=1&${s.query}${s.group === "overlay" ? `&edit=${move && s.movable ? 1 : 0}` : ""}`);
</script>

<div class="fit {fit}" bind:clientWidth={cw} bind:clientHeight={ch}>
  <div class="box" class:scene={s.group === "overlay"} data-scene={scene} style:width="{w * k}px" style:height="{h * k}px">
    {#key src}
      <iframe {src} title={s.label()} width={w} height={h} style:transform="scale({k})" class:off={!clickable} loading={lazy ? "lazy" : "eager"} inert={!clickable}></iframe>
    {/key}
  </div>
</div>

<style>
  .fit { min-width: 0; min-height: 0; width: 100%; display: grid; place-items: center; }
  .fit.contain { height: 100%; }
  .box { direction: ltr; overflow: hidden; border-radius: 6px; box-shadow: 0 0 0 1px #2b303a; background: #010a13; }
  iframe { border: 0; display: block; transform-origin: 0 0; color-scheme: dark; background: transparent; }
  .off { pointer-events: none; }
  /* Cenários inventados: médio, escuro e claro, para conferir o contraste do overlay. */
  .scene { background: radial-gradient(60% 70% at 30% 60%, #5d7f3f, transparent), radial-gradient(50% 60% at 75% 35%, #7a6a45, transparent), linear-gradient(160deg, #31512f, #4c4a30 60%, #2a3f33); }
  .scene[data-scene="1"] { background: radial-gradient(50% 60% at 60% 50%, #1b2740, transparent), linear-gradient(160deg, #0b1019, #151d2c); }
  .scene[data-scene="2"] { background: radial-gradient(60% 70% at 40% 50%, #e6ecf5, transparent), linear-gradient(160deg, #b8c9dd, #dfe7ef 60%, #a9bacd); }
</style>
