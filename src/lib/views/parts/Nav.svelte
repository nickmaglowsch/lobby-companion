<script lang="ts">
  // Troca de tela: inicial, build e (com uma partida aberta) a análise.
  import { app, type Screen } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  const items = $derived<[Screen, string][]>([
    ["home", "nav.home"],
    ["live", "nav.build"],
    ...(app.matchId ? [["match", "nav.match"] as [Screen, string]] : []),
  ]);
  const go = (s: Screen) => (s === "home" ? app.goHome() : s === "match" ? app.openMatch(app.matchId) : (app.screen = s));
</script>

<nav>
  {#each items as [s, label] (s)}
    <button class:on={app.screen === s} aria-current={app.screen === s ? "page" : undefined} onclick={() => go(s)}>{t(label)}</button>
  {/each}
</nav>

<style>
  nav { display: flex; gap: 4px; }
  button { border: none; background: none; color: var(--muted); padding: 4px 10px; border-radius: 14px; white-space: nowrap; }
  .on { color: var(--gold); background: #1e282d; }
</style>
