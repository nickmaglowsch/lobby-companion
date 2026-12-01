<script lang="ts">
  // Troca de tela: inicial, tier list, build e (com uma partida aberta) a análise.
  import { app, type Screen } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  const items = $derived<[Screen, string][]>([
    ["home", "nav.home"],
    ["tiers", "nav.tiers"],
    ["live", app.snap?.inChampSelect ? "vTabs.draft" : "nav.build"],
    ...(app.matchId ? [["match", "nav.match"] as [Screen, string]] : []),
  ]);
  const go = (s: Screen) => (s === "home" ? app.goHome() : s === "tiers" ? app.openTiers() : s === "match" ? app.openMatch(app.matchId) : (app.screen = s));
</script>

<nav>
  {#each items as [s, label] (s)}
    <button class:on={app.screen === s} aria-current={app.screen === s ? "page" : undefined} onclick={() => go(s)}>{t(label)}</button>
  {/each}
</nav>

<style>
  /* Janela estreita: o menu rola de lado em vez de empurrar a engrenagem para fora. */
  nav { display: flex; gap: 4px; min-width: 0; overflow-x: auto; scrollbar-width: none; }
  button { border: none; background: none; color: var(--muted); padding: 4px 10px; border-radius: 14px; white-space: nowrap; }
  .on { color: var(--gold); background: #1e282d; }
  @media (max-width: 520px) { nav { gap: 0; } button { padding-inline: 7px; font-size: 13px; } }
</style>
