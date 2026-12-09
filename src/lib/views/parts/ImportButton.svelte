<script lang="ts">
  // Botão "Importar" + o que foi importado (✓/✗ com o motivo no tooltip). Com a importação automática
  // ligada, um aviso ao lado: fora da seleção ela grava no cliente a cada busca, sem clique nenhum.
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  let { big = false, labels = true }: { big?: boolean; labels?: boolean } = $props();
  const parts = $derived(
    app.snap?.import
      ? ([[t("common.runes"), app.snap.import.runes], [t("common.items"), app.snap.import.items], [t("common.spells"), app.snap.import.spells]] as const)
          .filter(([, o]) => !!o)
          .map(([label, o]) => ({ label, ok: o!.ok, msg: o!.msg }))
      : [],
  );
  const auto = $derived(!!app.settings?.autoImport && !!app.snap?.connected);
</script>

<div class="imp" class:big>
  <button class="primary" onclick={() => app.importNow()} disabled={app.importing || !app.snap?.connected || !app.build}>
    {app.importing ? t("importButton.importing") : t("importButton.import")}
  </button>
  <span class="marks">
    {#each parts as p (p.label)}
      <span class:ok={p.ok} class:bad={!p.ok} title="{p.label}: {p.msg}">{p.ok ? "✓" : "✗"}{labels ? ` ${p.label}` : p.label[0]}</span>
    {/each}
    {#if auto}<span class="auto" title={t("settings.autoImport")}>{labels ? `⟳ ${t("settings.t.autoImport")}` : "⟳"}</span>{/if}
  </span>
</div>

<style>
  .imp { display: flex; align-items: center; gap: 8px; }
  .imp.big { display: grid; gap: 4px; }
  .imp.big button { padding: 8px; font-size: var(--t-lg); }
  .marks { display: flex; gap: 8px; font-size: var(--t-xs); white-space: nowrap; min-width: 0; }
  .big .marks { flex-wrap: wrap; row-gap: 2px; }
  .auto { color: var(--muted); overflow: hidden; text-overflow: ellipsis; }
  .ok { color: var(--good); }
  .bad { color: var(--bad); }
</style>
