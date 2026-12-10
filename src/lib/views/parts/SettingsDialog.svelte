<script lang="ts">
  // Configurações por cima de qualquer tela: as seções num menu ao lado, uma por vez.
  import { app } from "$lib/app.svelte";
  import { query } from "$lib/env";
  import { t } from "$lib/i18n/index.svelte";
  import SettingsForm from "./SettingsForm.svelte";

  // Ícones do menu (traço, 16×16).
  const SECTIONS: [string, string, string][] = [
    ["app", "settings.sec.app", "M2.500 3.500h11v9h-11zM2.500 6h11M5 4.750h.01M7 4.750h.01"],
    ["data", "settings.sec.data", "M3 13V8.500M6.500 13V5M10 13V7M13.500 13V3"],
    ["import", "settings.sec.import", "M8 2.500v7M5 7l3 3 3-3M2.500 11v2.500h11V11"],
    ["draft", "settings.sec.draft", "M5.500 7.500a2 2 0 100-4 2 2 0 000 4zM2 13c0-2.500 1.500-4 3.500-4S9 10.500 9 13M11 4l3 3M14 4l-3 3"],
    ["overlay", "settings.overlay", "M8 2.500l6 3-6 3-6-3zM2 8.200l6 3 6-3M2 10.900l6 3 6-3"],
    ["webs", "settings.sec.webs", "M8 14A6 6 0 108 2a6 6 0 000 12zM2 8h12M8 2c-2.200 2.200-2.200 9.800 0 12M8 2c2.200 2.200 2.200 9.800 0 12"],
    ["backup", "settings.sec.backup", "M4.500 12.500h7a3 3 0 00.400-5.970A4 4 0 004.200 7 2.800 2.800 0 004.500 12.500zM8 6.500v4M6.500 9L8 10.500 9.500 9"],
    ["runes", "settings.ownPages", "M8 2l4.500 6L8 14 3.500 8zM8 5.500L10 8l-2 2.500L6 8z"],
    ["about", "settings.sec.about", "M8 14A6 6 0 108 2a6 6 0 000 12zM8 7.200v3.800M8 5h.01"],
  ];
  // No navegador, `?secao=overlay` abre direto nela (prints do site).
  let section = $state(query.get("secao") ?? "app");
  const label = $derived(SECTIONS.find(([id]) => id === section)?.[1] ?? "parts.settings");
  let body = $state<HTMLElement>();

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") app.settingsOpen = false;
  }
  function go(id: string) {
    section = id;
    body?.scrollTo(0, 0);
  }
</script>

<svelte:window onkeydown={onKey} />

{#if app.settingsOpen}
  <div class="backdrop" role="presentation" onclick={() => (app.settingsOpen = false)}></div>
  <div class="dialog" data-ui="dialog" role="dialog" aria-label={t("parts.settings")}>
    <nav data-ui="settings-nav">
      <h2>{t("parts.settings")}</h2>
      {#each SECTIONS as [id, name, d] (id)}
        <button class:on={section === id} aria-current={section === id ? "page" : undefined} onclick={() => go(id)}><svg viewBox="0 0 16 16" aria-hidden="true"><path {d} /></svg><span>{t(name)}</span></button>
      {/each}
    </nav>
    <div class="page">
      <div class="head">
        <b>{t(label)}</b>
        <button class="close" onclick={() => (app.settingsOpen = false)} title={t("parts.closeEsc")} aria-label={t("parts.closeEsc")}>✕</button>
      </div>
      <div class="body" bind:this={body}><SettingsForm {section} /></div>
    </div>
  </div>
{/if}

<style>
  .backdrop { position: fixed; inset: 0; background: rgb(0 0 0 / 0.6); z-index: 20; }
  .dialog { position: fixed; z-index: 21; inset: 0; margin: auto; width: min(960px, calc(100vw - 32px)); height: min(720px, calc(100vh - 32px)); display: grid; grid-template-columns: 182px minmax(0, 1fr);
    background: var(--bg); border: 1px solid var(--card-border); border-radius: calc(var(--r-md) + 2px); box-shadow: var(--dialog-shadow); overflow: hidden; }
  nav { display: flex; flex-direction: column; gap: 2px; padding: 16px 10px; background: var(--panel); border-inline-end: 1px solid var(--line); overflow-y: auto; }
  h2 { margin: 0 0 8px; padding: 0 10px; font-size: calc(var(--t-xs) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); }
  nav button { display: flex; align-items: center; gap: 10px; border: none; background: none; color: var(--muted); padding: 8px 10px; border-radius: var(--r-sm); text-align: start; font-size: var(--t-md); line-height: 1.25; }
  nav button:hover { color: var(--text); }
  nav .on { background: var(--active); color: var(--text); font-weight: 600; }
  svg { width: 16px; height: 16px; flex: none; fill: none; stroke: currentColor; stroke-width: 1.3; stroke-linecap: round; stroke-linejoin: round; }
  .on svg { color: var(--gold); }
  .page { display: grid; grid-template-rows: auto minmax(0, 1fr); min-width: 0; min-height: 0; }
  .head { display: flex; justify-content: space-between; align-items: center; padding: 8px 12px 8px 18px; border-bottom: 1px solid var(--line); font-size: var(--t-md); }
  .close { border: none; background: none; color: var(--muted); font-size: var(--t-lg); padding: 2px 8px; }
  .body { padding: 16px 18px 20px; overflow-y: auto; scrollbar-gutter: stable; }
  /* Janela estreita (clássico): o menu vira uma linha em cima. */
  @media (max-width: 640px) {
    .dialog { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); width: calc(100vw - 16px); height: calc(100vh - 16px); }
    nav { flex-direction: row; padding: 8px; border: none; border-bottom: 1px solid var(--line); overflow: auto hidden; }
    nav h2 { display: none; }
    nav button { flex: none; padding: 6px 8px; }
    .body { padding: 12px; }
  }
</style>
