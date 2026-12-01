<script lang="ts">
  // Busca de campeão (mostra o build na janela; na seleção, só importa o do seu campeão).
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  let { width = 160 }: { width?: number } = $props();
  let text = $state("");
  const id = `champs-${Math.random().toString(36).slice(2, 8)}`;
</script>

<form onsubmit={(e) => { e.preventDefault(); if (app.search(text)) text = ""; }}>
  <input list={id} placeholder={t("search.placeholder")} bind:value={text} disabled={!app.assets} style="width: {width}px" />
  <datalist {id}>{#each app.champions as c (c.id)}<option value={c.name}></option>{/each}</datalist>
</form>

<style>
  form { display: contents; }
  input { flex: 0 20 auto; min-width: 48px; background: var(--panel-2); color: var(--text); border: 1px solid var(--gold-dim); border-radius: 4px; padding: 3px 6px; font: inherit; font-size: 13px; }
</style>
