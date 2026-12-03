<script lang="ts">
  // Janela principal: escolhe o layout pela configuração (Por fase, Grade, Abas ou Clássico).
  // O estado e as ações ficam em `$lib/app.svelte.ts`, compartilhados pelos layouts.
  import { onMount } from "svelte";
  import { app } from "$lib/app.svelte";
  import { api } from "$lib/api";
  import UpdateBanner from "$lib/UpdateBanner.svelte";
  import Classic from "./Classic.svelte";
  import Grid from "./Grid.svelte";
  import Tabs from "./Tabs.svelte";
  import Phase from "./Phase.svelte";
  import Home from "./Home.svelte";
  import RankPage from "./Rank.svelte";
  import Tiers from "./Tiers.svelte";
  import Match from "./Match.svelte";
  import Progress from "./Progress.svelte";
  import SettingsDialog from "./parts/SettingsDialog.svelte";
  import RuneEditor from "./parts/RuneEditor.svelte";
  import AskDialog from "./parts/AskDialog.svelte";
  import WindowControls from "./parts/WindowControls.svelte";

  onMount(() => {
    let un: (() => void) | undefined;
    let gone = false;
    // Desmontada antes de o `init` terminar: para de ouvir assim que ele devolver.
    const init = app.init().then((u) => (gone ? u() : (un = u)));
    // A janela nasce escondida: aparece depois do primeiro desenho com os dados (ou do erro).
    init.catch(() => {}).then(() => requestAnimationFrame(() => setTimeout(() => void api.mainReady().catch(() => {}))));
    return () => {
      gone = true;
      un?.();
    };
  });
</script>

{#if app.settings}
  {#if app.screen !== "live"}
    {#if app.screen === "home"}<Home />{:else if app.screen === "rank"}<RankPage />{:else if app.screen === "tiers"}<Tiers />{:else if app.screen === "progress"}<Progress />{:else}<Match />{/if}
    <UpdateBanner inChampSelect={app.snap?.inChampSelect ?? false} floating />
    <SettingsDialog />
  {:else if app.layout === "classic"}
    <div class="classic-banner"><UpdateBanner inChampSelect={app.snap?.inChampSelect ?? false} /></div>
    <Classic />
    <SettingsDialog />
  {:else}
    {#if app.layout === "grid"}<Grid />{:else if app.layout === "tabs"}<Tabs />{:else}<Phase />{/if}
    <UpdateBanner inChampSelect={app.snap?.inChampSelect ?? false} floating />
    <SettingsDialog />
  {/if}
  <RuneEditor />
  <AskDialog />
{/if}
<WindowControls />

<style>
  .classic-banner { padding: 10px 12px 0; }
  .classic-banner:empty { display: none; }
</style>
