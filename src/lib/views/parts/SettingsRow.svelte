<script lang="ts">
  // Uma configuração: nome e explicação à esquerda, o controle à direita. Com `checked` ela é uma
  // chave de liga/desliga (a linha inteira clica); senão o controle vem em `children`.
  import type { Snippet } from "svelte";

  let { title, desc = "", note = "", bad = "", checked = $bindable(), name, disabled = false, sub = false, onchange, children }: {
    title: string;
    desc?: string;
    /** Segunda linha da explicação, só quando importa agora. */
    note?: string;
    /** Erro da última tentativa. */
    bad?: string;
    checked?: boolean;
    name?: string;
    disabled?: boolean;
    /** Depende da linha de cima. */
    sub?: boolean;
    onchange?: (e: Event) => void;
    children?: Snippet;
  } = $props();
</script>

{#snippet text()}
  <span class="text"><b>{title}</b>{#if desc}<span>{desc}</span>{/if}{#if note}<span>{note}</span>{/if}{#if bad}<span class="bad">{bad}</span>{/if}</span>
{/snippet}

{#if checked !== undefined}
  <label class="row" class:on={checked} class:sub data-ui="settings-row">
    {@render text()}
    <input type="checkbox" role="switch" {name} {disabled} bind:checked {onchange} />
  </label>
{:else}
  <div class="row" class:sub data-ui="settings-row">{@render text()}<span class="control">{@render children?.()}</span></div>
{/if}

<style>
  .row { display: flex; align-items: center; gap: 16px; padding: 10px 14px; border-top: 1px solid var(--line); min-height: 24px; }
  .row:first-child { border-top: none; }
  .row.on { background: color-mix(in srgb, var(--good) 6%, transparent); }
  label.row { cursor: pointer; }
  .row.sub { padding-inline-start: 30px; }
  .text { flex: 1; min-width: 0; display: grid; gap: 1px; }
  b { font-size: calc(13px * var(--fs)); font-weight: 600; line-height: 1.3; }
  .text span { color: var(--muted); font-size: calc(11.5px * var(--fs)); line-height: 1.35; }
  .text .bad { color: var(--bad); }
  .control { flex: none; display: flex; align-items: center; gap: 8px; max-width: 55%; }
  .control :global(select), .control :global(input) { max-width: 100%; font-size: calc(12px * var(--fs)); padding: 5px 8px; background: var(--panel-2); }
  .control :global(input[type="number"]) { width: 74px; }
  input[type="checkbox"] { appearance: none; flex: none; position: relative; width: 34px; height: 18px; margin: 0; padding: 0; border: none; border-radius: 9px; background: color-mix(in srgb, var(--muted) 35%, transparent); cursor: pointer; transition: background-color var(--speed); }
  input[type="checkbox"]::after { content: ""; position: absolute; top: 3px; inset-inline-start: 3px; width: 12px; height: 12px; border-radius: 50%; background: var(--muted); transition: inset-inline-start var(--speed), background-color var(--speed); }
  input[type="checkbox"]:checked { background: color-mix(in srgb, var(--good) 40%, transparent); }
  input[type="checkbox"]:checked::after { inset-inline-start: 19px; background: var(--good); }
  input[type="checkbox"]:disabled { opacity: 0.5; cursor: default; }
  input[type="checkbox"]:focus-visible { outline: 2px solid var(--gold); outline-offset: 2px; }
</style>
