<script lang="ts">
  // Um recurso do overlay na galeria: desenho, nome, o que faz e o botão de ligar. As opções dele
  // (`children`) só aparecem com ele ligado.
  import type { Snippet } from "svelte";
  import { t } from "$lib/i18n/index.svelte";
  import OverlayArt from "./OverlayArt.svelte";

  let { id, title, desc, hint = "", checked = $bindable(), children }: { id: string; title: string; desc: string; hint?: string; checked: boolean; children?: Snippet } = $props();
</script>

<section class="card" class:on={checked} data-ui="settings-card">
  <div class="art"><OverlayArt {id} /></div>
  <div class="text"><b>{title}</b><span>{desc}</span>{#if checked && hint}<span class="hint">{hint}</span>{/if}</div>
  {#if checked && children}<div class="options">{@render children()}</div>{/if}
  <label><input type="checkbox" bind:checked aria-label={title} /><span>{t(checked ? "settings.on" : "settings.off")}</span></label>
</section>

<style>
  .card { display: flex; flex-direction: column; background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); overflow: hidden; min-width: 0; }
  .card.on { background: color-mix(in srgb, var(--good) 5%, var(--panel)); }
  .art { aspect-ratio: 200 / 88; opacity: 0.5; filter: saturate(0.4); transition: opacity var(--speed); }
  .on .art { opacity: 1; filter: none; }
  .text { flex: 1; display: grid; align-content: start; gap: 2px; padding: 9px 11px 4px; }
  b { font-size: calc(13px * var(--fs)); line-height: 1.3; }
  .text span { color: var(--muted); font-size: calc(11px * var(--fs)); line-height: 1.35; }
  .text .hint { margin-top: 3px; opacity: 0.85; }
  .options { display: grid; gap: 6px; padding: 4px 11px; font-size: calc(11.5px * var(--fs)); }
  label { display: block; position: relative; margin: 7px 11px 11px; }
  label input { position: absolute; inset: 0; opacity: 0; margin: 0; width: 100%; height: 100%; cursor: pointer; }
  label span { display: block; text-align: center; padding: 5px 8px; border-radius: var(--r-sm); background: var(--panel-2); color: var(--muted); font-size: calc(12px * var(--fs)); font-weight: 600; box-shadow: inset 0 0 0 1px var(--line); }
  .on label span { background: color-mix(in srgb, var(--good) 20%, transparent); color: var(--good); box-shadow: none; }
  label:hover span { box-shadow: inset 0 0 0 1px currentColor; }
  input:focus-visible + span { outline: 2px solid var(--gold); outline-offset: 1px; }
</style>
