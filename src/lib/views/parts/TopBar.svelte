<script lang="ts">
  // Barra do topo, igual em todas as telas e layouts: conexão, menu, busca e configurações. As telas
  // da seleção têm uma segunda linha, com o que é do layout (`children`) e o modo de jogo.
  // A janela não tem a moldura do Windows: a barra arrasta a janela (clique duplo maximiza; botões,
  // campos e itens de lista não arrastam) e guarda o canto dos botões da janela (`WindowControls`).
  import type { Snippet } from "svelte";
  import { api, phaseName } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import ModeSelect from "./ModeSelect.svelte";
  import Nav from "./Nav.svelte";
  import NavIcon from "./NavIcon.svelte";
  import Search from "./Search.svelte";

  let { children, sub = false, search = true }: { children?: Snippet; sub?: boolean; search?: boolean } = $props();
  const status = $derived(app.snap?.connected ? phaseName(app.snap.phase) : t("common.clientClosed"));
</script>

<header>
  <div class="bar" data-ui="topbar" data-tauri-drag-region="deep">
    <span class="dot" class:on={app.snap?.connected} title={app.snap?.connected ? `${t("topBar.connected")} · ${status}` : t("common.clientClosedLong")}></span>
    <Nav />
    <span class="grow"></span>
    {#if search}<Search width={150} />{/if}
    <button class="icon" title={t("themes.open")} aria-label={t("themes.open")} onclick={() => api.openStudio()}><NavIcon name="themes" size={15} /></button>
    <button class="icon" title={t("parts.settings")} aria-label={t("parts.settings")} onclick={() => (app.settingsOpen = true)}>⚙</button>
  </div>
  {#if sub}
    <div class="sub" data-ui="subbar">
      {#if children}{@render children()}{:else}<span class="phase">{status}</span>{/if}
      <span class="grow"></span>
      <ModeSelect />
    </div>
  {/if}
</header>

<style>
  header { background: var(--topbar-bg); background-image: var(--topbar-image); border-bottom: 1px solid var(--line); min-width: 0; }
  .bar, .sub { display: flex; align-items: center; gap: 8px; padding: 0 12px; min-width: 0; }
  .bar { height: 44px; }
  :global(html[data-caption]) .bar { padding-inline-end: calc(4px + var(--caption-w)); }
  .sub { height: 34px; padding-bottom: 4px; box-sizing: border-box; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--bad); flex: none; }
  .dot.on { background: var(--good); }
  .phase { color: var(--muted); font-size: var(--t-sm); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .grow { flex: 1; }
  .icon { display: grid; place-items: center; width: 28px; height: 28px; padding: 0; font-size: var(--t-lg); flex: none; }
  /* Menu ao lado: a barra vira uma coluna fixa e a página recua (na janela estreita continua em cima). */
  @media (min-width: 641px) {
    :global(html[data-nav="side"] body) { padding-inline-start: var(--rail); }
    :global([data-nav="side"]) header { background: none; }
    :global([data-nav="side"]) header:not(:has(.sub)) { border: none; }
    :global([data-nav="side"]) .bar, :global(html[data-caption][data-nav="side"]) .bar { position: fixed; z-index: 6; inset-block: 0; inset-inline-start: 0; width: var(--rail); height: auto; box-sizing: border-box; flex-direction: column; align-items: flex-start; padding: 16px 10px 12px; gap: 10px; background: var(--topbar-bg); background-image: var(--topbar-image); border-inline-end: 1px solid var(--line); }
    :global([data-nav="side"]) .bar .dot { margin-inline-start: 10px; }
    :global([data-nav="side"]) .sub { height: 40px; padding-top: 4px; }
  }
</style>
