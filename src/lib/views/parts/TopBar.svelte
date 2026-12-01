<script lang="ts">
  // Barra do topo, igual em todas as telas e layouts: conexão, menu, busca e configurações. As telas
  // da seleção têm uma segunda linha, com o que é do layout (`children`) e o modo de jogo.
  import type { Snippet } from "svelte";
  import { phaseName } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import ModeSelect from "./ModeSelect.svelte";
  import Nav from "./Nav.svelte";
  import Search from "./Search.svelte";

  let { children, sub = false, search = true }: { children?: Snippet; sub?: boolean; search?: boolean } = $props();
  const status = $derived(app.snap?.connected ? phaseName(app.snap.phase) : t("common.clientClosed"));
</script>

<header>
  <div class="bar">
    <span class="dot" class:on={app.snap?.connected} title={app.snap?.connected ? `${t("topBar.connected")} · ${status}` : t("common.clientClosedLong")}></span>
    <Nav />
    <span class="grow"></span>
    {#if search}<Search width={118} />{/if}
    <button class="icon" title={t("parts.settings")} aria-label={t("parts.settings")} onclick={() => (app.settingsOpen = true)}>⚙</button>
  </div>
  {#if sub}
    <div class="sub">
      {#if children}{@render children()}{:else}<span class="phase">{status}</span>{/if}
      <span class="grow"></span>
      <ModeSelect />
    </div>
  {/if}
</header>

<style>
  header { background: var(--panel); border-bottom: 1px solid var(--line); min-width: 0; }
  .bar, .sub { display: flex; align-items: center; gap: 8px; padding: 0 12px; min-width: 0; }
  .bar { height: 44px; }
  .sub { height: 34px; padding-bottom: 4px; box-sizing: border-box; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--bad); flex: none; }
  .dot.on { background: var(--good); }
  .phase { color: var(--muted); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .grow { flex: 1; }
  .icon { width: 28px; height: 28px; padding: 0; font-size: 15px; flex: none; }
</style>
