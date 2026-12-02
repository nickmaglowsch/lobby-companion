<script lang="ts">
  // Troca de tela: inicial, tier list, build e (com uma partida aberta) a análise.
  import { app, type Screen } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { theme } from "$lib/theme/theme.svelte";
  import NavIcon from "./NavIcon.svelte";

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

<nav data-ui="nav">
  {#each items as [s, label] (s)}
    <button class:on={app.screen === s || (s === "home" && app.screen === "rank")} aria-current={app.screen === s ? "page" : undefined} title={icons === "only" ? t(label) : undefined} aria-label={t(label)} onclick={() => go(s)}>{#if icons !== "none"}<NavIcon name={s} />{/if}{#if icons !== "only"}<span>{t(label)}</span>{/if}</button>
  {/each}
</nav>

<style>
  /* Janela estreita: o menu rola de lado em vez de empurrar a engrenagem para fora. */
  nav { display: flex; gap: 4px; min-width: 0; overflow-x: auto; scrollbar-width: none; }
  button { border: none; background: none; color: var(--muted); padding: 4px 10px; border-radius: var(--r-pill); white-space: nowrap; display: flex; align-items: center; gap: 8px; flex: none; }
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
