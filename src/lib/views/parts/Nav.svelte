<script lang="ts">
  // Troca de tela: inicial, tier list, build e (com uma partida aberta) a análise.
  import { app, type Screen } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { theme } from "$lib/theme/theme.svelte";
  import NavIcon from "./NavIcon.svelte";

  // `compact`: a barra do topo está sem espaço (`TopBar`, etapa 3) e as abas fora da atual ficam só
  // com o ícone, mesmo num tema sem ícones; o nome vai para a dica.
  let { compact = false }: { compact?: boolean } = $props();
  const icons = $derived(theme.t.app.navIcons);

  const items = $derived<[Screen, string][]>([
    ["home", "nav.home"],
    ["progress", "nav.progress"],
    ["tiers", "nav.tiers"],
    ["live", app.snap?.inChampSelect ? "vTabs.draft" : "nav.build"],
    ...(app.matchId ? [["match", "nav.match"] as [Screen, string]] : []),
  ]);
  const go = (s: Screen) => (s === "home" ? app.goHome() : s === "tiers" ? app.openTiers() : s === "progress" ? app.openProgress() : s === "match" ? app.openMatch(app.matchId) : (app.screen = s));
</script>

<nav data-ui="nav" data-icons={icons}>
  {#each items as [s, label] (s)}
    <button class:on={app.screen === s || (s === "home" && app.screen === "rank")} aria-current={app.screen === s ? "page" : undefined} title={icons === "only" || compact ? t(label) : undefined} aria-label={t(label)} onclick={() => go(s)}><span class="ico"><NavIcon name={s} /></span>{#if icons !== "only"}<span class="label">{t(label)}</span>{/if}</button>
  {/each}
</nav>

<style>
  /* Janela estreita: o menu rola de lado em vez de empurrar a engrenagem para fora. */
  nav { display: flex; gap: 4px; min-width: 0; overflow-x: auto; scrollbar-width: none; }
  button { border: none; background: none; color: var(--muted); padding: 4px 10px; border-radius: var(--r-pill); white-space: nowrap; display: flex; align-items: center; gap: 8px; flex: none; }
  .ico { display: contents; }
  nav[data-icons="none"] .ico { display: none; }
  /* Barra do topo em linha (`data-fit` do `TopBar`): o menu não encolhe (quem cede é a busca, e
     depois as etapas); 2 = abas mais justas, 3 = só o ícone nas abas fora da atual, 4 = a atual
     também encolhe, com reticências. */
  :global([data-fit]) nav { flex-shrink: 0; }
  :global([data-fit="4"]) nav { flex-shrink: 1; }
  :global([data-fit="2"]) nav, :global([data-fit="3"]) nav, :global([data-fit="4"]) nav { gap: 0; }
  :global([data-fit="2"]) button, :global([data-fit="3"]) button, :global([data-fit="4"]) button { padding-inline: 6px; }
  :global([data-fit="3"]) button:not(.on), :global([data-fit="4"]) button:not(.on) { padding-inline: 8px; }
  :global([data-fit="3"]) button:not(.on) .ico, :global([data-fit="4"]) button:not(.on) .ico { display: contents; }
  :global([data-fit="3"]) button:not(.on) .label, :global([data-fit="4"]) button:not(.on) .label { display: none; }
  :global([data-fit="4"]) button.on { flex: 0 1 auto; min-width: 0; }
  :global([data-fit="4"]) .on .label { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .on { color: var(--gold); background: var(--active); }
  :global([data-nav-style="underline"]) .on { background: radial-gradient(50% 28px at 50% 100%, color-mix(in srgb, var(--gold) 14%, transparent), transparent); color: var(--text); box-shadow: inset 0 -2px 0 var(--gold); border-radius: 0; }
  :global([data-nav-style="block"]) .on { background: var(--gold); color: var(--on-accent); border-radius: var(--r-sm); }
  :global([data-nav-style="text"]) .on { background: none; font-weight: 700; }
  @media (min-width: 641px) {
    :global([data-nav="side"]) nav { flex-direction: column; align-self: stretch; overflow: visible; }
    :global([data-nav="side"]) button { padding: 8px 10px; white-space: normal; text-align: start; }
    :global([data-nav="side"][data-nav-style="underline"]) .on { box-shadow: inset 2px 0 0 var(--gold); background: linear-gradient(90deg, color-mix(in srgb, var(--gold) 16%, transparent), transparent); }
  }
  @media (max-width: 520px) { nav { gap: 0; } button { padding-inline: 8px; font-size: var(--t-md); } }
</style>
