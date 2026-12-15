<script lang="ts">
  // Formulário de configurações, uma seção por vez (o menu fica em `SettingsDialog.svelte`).
  import { api } from "$lib/api";
  import { championIcon } from "$lib/icons";
  import { tiers, regions, patches, RANK_IDS } from "$lib/options";
  import { app, layouts } from "$lib/app.svelte";
  import { compare, LOCALES, t } from "$lib/i18n/index.svelte";
  import { theme } from "$lib/theme/theme.svelte";
  import BackupSettings from "./BackupSettings.svelte";
  import OverlayCard from "./OverlayCard.svelte";
  import { chime } from "./progress";
  import SettingsRow from "./SettingsRow.svelte";
  import WebWidgets from "./WebWidgets.svelte";
  import { tierName } from "./profile";
  import { STOP_LOSSES_MAX, STOP_LOSSES_MIN, stopMinutes } from "./stopRule";

  let { section }: { section: string } = $props();

  /** Toda mudança no formulário grava (o `change` de cada campo sobe até aqui); ligar a procura
   *  de atualizações já procura uma. */
  async function changed(e: Event) {
    await app.save();
    if ((e.target as HTMLInputElement).name === "checkUpdates" && app.settings?.checkUpdates) app.checkUpdateNow();
  }
  /** A caixa volta ao valor em uso se o cliente recusar. */
  async function toggleTimers(e: Event) {
    e.stopPropagation();
    const box = e.target as HTMLInputElement;
    await app.setJungleTimers(box.checked);
    box.checked = !!app.snap?.jungleTimers;
  }
  /** "campeão:id" da página própria esperando a confirmação para apagar. */
  let confirmDelete = $state<string | null>(null);
  /** Nome nativo de um locale do cliente ("pt_BR" → "Português (Brasil)"). */
  const localeName = (l: string) => LOCALES.find(([v]) => v === l)?.[1] ?? l;
  /** Campo vazio = esse critério não vale; fora de 1–10, o mais perto. */
  const lossesOf = (v: unknown): number | null => {
    if (v === "" || v === null || v === undefined) return null;
    const n = Math.round(Number(v));
    return Number.isFinite(n) ? Math.min(STOP_LOSSES_MAX, Math.max(STOP_LOSSES_MIN, n)) : null;
  };
</script>

{#if app.settings}
  {@const settings = app.settings}
  {@const overlay = app.settings.overlay}
  <div class="form" data-ui="settings" onchange={changed}>
    {#if section === "app"}
      <div class="group">
        <SettingsRow title={t("themes.theme")} desc={theme.t.name} note={theme.t.draft.layout && settings.layout !== "classic" ? t("themes.layoutNote") : ""}>
          <button onclick={() => api.openStudio()}>{t("themes.open")}</button>
        </SettingsRow>
        <SettingsRow title={t("settings.layout")}>
          <select bind:value={settings.layout}>{#each layouts() as [v, l] (v)}<option value={v}>{l}</option>{/each}</select>
        </SettingsRow>
        <SettingsRow title={t("settings.language")} desc={settings.language ? "" : settings.clientLocale ? t("settings.languageDetected", { name: localeName(settings.clientLocale) }) : t("settings.languageNoClient")}>
          <select bind:value={settings.language}>
            <option value="">{t("settings.languageAuto")}</option>
            {#each LOCALES as [v, l] (v)}<option value={v}>{l}</option>{/each}
          </select>
        </SettingsRow>
      </div>
      <div class="group">
        <SettingsRow title={t("settings.postGame")} desc={t("settings.d.postGame")} bind:checked={settings.postGame} />
        <SettingsRow title={t("settings.t.checkUpdates")} desc={t("settings.checkUpdates")} name="checkUpdates" bind:checked={settings.checkUpdates} />
      </div>
      <!-- Regra de parada: decidida antes de jogar; a inicial só lembra quando a sessão chega nela. -->
      {#if settings.stopRule}
      <div class="group">
        <SettingsRow title={t("settings.t.stopRule")} desc={t("settings.stopRule")} bind:checked={settings.stopRule.enabled} />
        {#if settings.stopRule.enabled}
          <SettingsRow sub title={t("settings.stopLosses")} desc={t("settings.stopLossesHint")}>
            <input type="number" min={STOP_LOSSES_MIN} max={STOP_LOSSES_MAX} step="1" placeholder="–" aria-label={t("settings.stopLosses")}
              bind:value={() => settings.stopRule.losses ?? "", (v) => (settings.stopRule.losses = lossesOf(v))} />
          </SettingsRow>
          <SettingsRow sub title={t("settings.stopUntil")} desc={t("settings.stopUntilHint")}>
            <input type="time" aria-label={t("settings.stopUntil")}
              bind:value={() => settings.stopRule.until ?? "", (v) => (settings.stopRule.until = stopMinutes(v) === null ? null : v)} />
          </SettingsRow>
        {/if}
      </div>
      {/if}
    {:else if section === "data"}
      <div class="group">
        <SettingsRow title={t("settings.tier")} desc={t("settings.d.tier")}><select bind:value={settings.tier}>{#each tiers() as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></SettingsRow>
        <SettingsRow title={t("settings.region")}><select bind:value={settings.region}>{#each regions() as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></SettingsRow>
        <SettingsRow title={t("settings.period")}><select bind:value={settings.patch}>{#each patches() as [v, l] (v)}<option value={v}>{l}</option>{/each}</select></SettingsRow>
        <SettingsRow title={t("settings.minGames")} desc={t("settings.d.minGames")}><input type="number" min="0" step="50" bind:value={settings.minGames} /></SettingsRow>
      </div>
      <div class="group">
        <SettingsRow title={t("metric.setting")} desc={t("metric.settingTip")}>
          <select bind:value={settings.metric}><option value="wpa">{t("metric.optWpa")}</option><option value="wr">{t("metric.optWr")}</option></select>
        </SettingsRow>
      </div>
    {:else if section === "import"}
      <div class="group">
        <SettingsRow title={t("settings.t.autoImport")} desc={t("settings.autoImport")} bind:checked={settings.autoImport} />
        <SettingsRow title={t("settings.importRunes")} desc={t("settings.d.runes")} bind:checked={settings.importRunes} />
        {#if settings.importRunes}
          <SettingsRow sub title={t("common.runes")} desc={t("settings.runesTip")}><select bind:value={settings.runeChoice}><option value="pick">{t("parts.mostPlayed")}</option><option value="win">{t("parts.highestWr")}</option></select></SettingsRow>
          <SettingsRow sub title={t("settings.replaceCurrentPage")} bind:checked={settings.replaceCurrentPage} />
        {/if}
        <SettingsRow title={t("settings.importItems")} desc={t("settings.d.items")} bind:checked={settings.importItems} />
        <SettingsRow title={t("common.spells")} desc={t("settings.d.spells")} bind:checked={settings.importSpells} />
        {#if settings.importSpells}
          <SettingsRow sub title={t("settings.flashKey")}><select bind:value={settings.flashSlot}><option value={1}>D</option><option value={2}>F</option></select></SettingsRow>
        {/if}
      </div>
    {:else if section === "draft"}
      <div class="group">
        <SettingsRow title={t("settings.t.suggestBans")} desc={t("settings.suggestBans")} bind:checked={settings.suggestBans} />
        <SettingsRow title={t("settings.t.suggestPicks")} desc={t("settings.suggestPicks")} bind:checked={settings.suggestPicks} />
        {#if settings.suggestPicks}
          <SettingsRow sub title={t("settings.pickPool")}><select bind:value={settings.pickPool}><option value="mastery">{t("settings.poolMastery")}</option><option value="tier">{t("settings.poolTier")}</option></select></SettingsRow>
        {/if}
      </div>
      <div class="group">
        <SettingsRow title={t("settings.t.gamePlan")} desc={t("settings.gamePlan")} bind:checked={settings.gamePlan} />
        <SettingsRow title={t("settings.t.ownPlan")} desc={t("settings.ownPlan")} bind:checked={settings.ownPlan} />
        <SettingsRow title={t("settings.t.matchupHistory")} desc={t("settings.matchupHistory")} bind:checked={settings.matchupHistory} />
      </div>
    {:else if section === "overlay"}
      <div class="group">
        <SettingsRow title={t("settings.overlayEnabled")} desc={t("settings.overlayBorderless")} bind:checked={overlay.enabled} />
        {#if overlay.enabled}
          <SettingsRow title={t("settings.overlayKey")} desc={t("settings.overlayKeyHint")}><select bind:value={overlay.scoreboardKey}><option value={9}>Tab</option><option value={192}>`</option></select><button onclick={() => api.overlayEdit(true)}>{t("settings.overlayAdjust")}</button></SettingsRow>
        {/if}
        {#if app.snap && app.snap.jungleTimers !== null}
          <!-- Opção do jogo, não do app: não passa pelo `save` do formulário (o `change` para aqui). -->
          <SettingsRow title={t("settings.jungleTimers")} desc={t("settings.jungleTimersHint")} bad={app.timersError ?? ""} bind:checked={() => !!app.snap?.jungleTimers, () => {}} disabled={!app.canSetTimers} onchange={toggleTimers} />
        {/if}
      </div>
      {#if overlay.enabled}
        <div class="gallery">
          <OverlayCard id="nextItem" title={t("settings.t.nextItem")} desc={t("settings.overlayNextItem")} bind:checked={overlay.nextItem} />
          <OverlayCard id="counterItems" title={t("settings.t.counterItems")} desc={t("settings.overlayCounterItems")} hint={t("settings.overlayCounterItemsHint")} bind:checked={overlay.counterItems} />
          <OverlayCard id="skillOrder" title={t("settings.t.skill")} desc={t("settings.overlaySkill")} bind:checked={overlay.skillOrder} />
          <OverlayCard id="csPerMin" title={t("settings.overlayCs")} desc={t("settings.d.cs")} bind:checked={overlay.csPerMin} />
          <OverlayCard id="stats" title={t("settings.t.stats")} desc={t("settings.overlayStats")} bind:checked={overlay.stats} />
          <OverlayCard id="opponent" title={t("settings.t.opponent")} desc={t("settings.overlayOpponent")} bind:checked={overlay.opponent} />
          <OverlayCard id="objectives" title={t("settings.t.objectives")} desc={t("settings.overlayObjectives")} bind:checked={overlay.objectives} />
          <OverlayCard id="spawns" title={t("settings.t.spawns")} desc={t("settings.overlaySpawns")} bind:checked={overlay.spawns} />
          <OverlayCard id="waves" title={t("settings.t.waves")} desc={t("settings.overlayWaves")} hint={t("settings.overlayWavesHint")} bind:checked={overlay.waves} />
          <OverlayCard id="trinket" title={t("settings.t.trinket")} desc={t("settings.overlayTrinket")} bind:checked={overlay.trinket} />
          <OverlayCard id="goals" title={t("settings.overlayGoals")} desc={t("settings.overlayGoalsHint")} bind:checked={overlay.goals}>
            <label class="opt check"><input type="checkbox" bind:checked={overlay.sound} /> {t("settings.overlaySound")}</label>
            {#if overlay.sound}
              <label class="opt vol">{t("settings.overlayVolume")}
                <input type="range" min="5" max="100" step="5" bind:value={overlay.volume} aria-label={t("settings.overlayVolume")} />
                <button type="button" class="link" onclick={() => chime(overlay.volume, 2)}>{t("settings.overlayTest")}</button></label>
            {/if}
          </OverlayCard>
          <OverlayCard id="inhibitors" title={t("settings.t.inhibitors")} desc={t("settings.overlayInhibitors")} bind:checked={overlay.inhibitors} />
          <OverlayCard id="goldDiff" title={t("settings.t.goldDiff")} desc={t("settings.overlayGoldDiff")} bind:checked={overlay.goldDiff} />
          <OverlayCard id="goldGraph" title={t("settings.t.graph")} desc={t("settings.overlayGraph")} bind:checked={overlay.goldGraph} />
          <OverlayCard id="cards" title={t("settings.t.cards")} desc={t("settings.overlayCards")} bind:checked={overlay.cards} />
          <OverlayCard id="versus" title={t("settings.t.versus")} desc={t("settings.overlayVersus")} hint={t("settings.overlayVersusHint")} bind:checked={overlay.versus}>
            <label class="opt">{t("settings.overlayVersusTier")}
              <select bind:value={overlay.versusTier}><option value="">{t("settings.overlayVersusNext")}</option><option value="same">{t("settings.overlayVersusSame")}</option>{#each RANK_IDS as r (r)}<option value={r}>{tierName(r)}</option>{/each}</select></label>
          </OverlayCard>
          <OverlayCard id="scout" title={t("settings.t.scout")} desc={t("settings.overlayScout")} hint={t("settings.overlayScoutHint")} bind:checked={overlay.scout}>
            <label class="opt check"><input type="checkbox" bind:checked={overlay.opgg} /> {t("settings.overlayOpgg")}</label>
            <span class="warn">{t("settings.overlayOpggHint")}</span>
          </OverlayCard>
          <OverlayCard id="offered" title={t("settings.t.offered")} desc={t("settings.overlayOffered")} hint={t("settings.overlayOfferedHint")} bind:checked={overlay.offered} />
          <OverlayCard id="spells" title={t("settings.t.spells")} desc={t("settings.overlaySpells")} hint={t("settings.overlaySpellsHint")} bind:checked={overlay.spells}>
            <label class="opt check"><input type="checkbox" bind:checked={overlay.spellsCopy} /> {t("settings.overlaySpellsCopy")}</label>
          </OverlayCard>
        </div>
      {/if}
    {:else if section === "backup"}
      <BackupSettings />
    {:else if section === "webs"}
      <WebWidgets />
    {:else if section === "runes"}
      <div class="group">
        {#each [...app.ownPages].sort((a, b) => compare(app.champName(a.championId), app.champName(b.championId)) || a.id - b.id) as p (`${p.championId}:${p.id}`)}
          {@const key = `${p.championId}:${p.id}`}
          <div class="own" data-ui="settings-row">
            <img src={championIcon(p.championId)} alt="" />
            <span class="who"><b>{p.name}</b><span class="muted">{app.champName(p.championId)}</span></span>
            {#if p.active}<span class="chip">{t("settings.ownActive")}</span>{/if}
            {#if confirmDelete === key}
              <button class="danger" onclick={() => { confirmDelete = null; app.deleteOwnRunes(p.championId, p.id); }}>{t("settings.deleteConfirm")}</button>
              <button onclick={() => (confirmDelete = null)}>{t("parts.no")}</button>
            {:else}
              <button onclick={() => (confirmDelete = key)}>{t("parts.delete")}</button>
            {/if}
          </div>
        {:else}
          <p class="none">{t("settings.ownEmptyNamed", { new: t("parts.newPage"), copy: t("parts.copyFromClient"), mostPlayed: t("parts.mostPlayed"), highestWr: t("parts.highestWr") })}</p>
        {/each}
      </div>
    {:else}
      <div class="group">
        <SettingsRow title="Lobby Companion" desc={t("settings.version", { version: app.version })} note={app.updateCheck ?? ""}>
          <button onclick={() => app.checkUpdateNow()}>{t("settings.checkNow")}</button>
        </SettingsRow>
        <SettingsRow title="lolalytics.com" desc={t("settings.footer")} />
      </div>
    {/if}
  </div>
{/if}

<style>
  .form { display: grid; gap: 14px; align-content: start; }
  .group { background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); overflow: hidden; }
  .gallery { display: grid; grid-template-columns: repeat(auto-fill, minmax(210px, 1fr)); gap: 12px; }
  .opt { display: grid; gap: 4px; color: var(--muted); }
  .opt.check { display: flex; gap: 8px; align-items: baseline; color: var(--text); cursor: pointer; }
  .opt.vol { grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 8px; }
  .opt.vol input { min-width: 0; padding: 0; }
  .warn { color: var(--muted); font-size: var(--t-xs); line-height: 1.35; }
  .own { display: flex; align-items: center; gap: 12px; padding: 8px 14px; border-top: 1px solid var(--line); }
  .own:first-child { border-top: none; }
  .own img { width: 32px; height: 32px; border-radius: var(--r-icon); }
  .who { flex: 1; min-width: 0; display: grid; font-size: var(--t-md); line-height: 1.3; }
  .who .muted { font-size: var(--t-sm); }
  .chip { font-size: var(--t-xs); color: var(--good); background: color-mix(in srgb, var(--good) 16%, transparent); border-radius: var(--r-pill); padding: 1px 8px; }
  .own button { font-size: var(--t-sm); }
  .danger { color: var(--bad); border-color: var(--bad); }
  .none { margin: 0; padding: 14px; color: var(--muted); font-size: var(--t-sm); }
</style>
