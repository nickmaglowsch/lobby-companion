<script lang="ts">
  // Layout "Clássico": a coluna completa com rolagem (a interface original).
  import { api } from "$lib/api";
  import { pct, laneName, phaseName, t, i18n } from "$lib/i18n/index.svelte";
  import { championIcon, icon } from "$lib/icons";
  import { LANE_IDS } from "$lib/options";
  import type { BanPick, RuneChoice } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import Runes from "$lib/Runes.svelte";
  import ItemRow from "$lib/ItemRow.svelte";
  import Trend from "$lib/Trend.svelte";
  import DamageBar from "$lib/DamageBar.svelte";
  import CoreBuild from "$lib/CoreBuild.svelte";
  import SkillPaths from "$lib/SkillPaths.svelte";
  import RuneAlternatives from "$lib/RuneAlternatives.svelte";
  import Composition from "$lib/Composition.svelte";
  import PickSuggest from "$lib/PickSuggest.svelte";
  import OwnRunes from "./parts/OwnRunes.svelte";
  import { signed } from "./parts/fmt";
  import MetricToggle from "./parts/MetricToggle.svelte";
  import TopBar from "./parts/TopBar.svelte";
  import BenchList from "./parts/BenchList.svelte";
  import CardList from "./parts/CardList.svelte";
  import TeamList from "./parts/TeamList.svelte";
  import DraftInsights from "./parts/DraftInsights.svelte";
  import { banExplain, gainText, itemLegend, itemsSub } from "$lib/metric";

  const snap = $derived(app.snap);
  const assets = $derived(app.assets);
  const build = $derived(app.build);
  const champ = $derived(app.champ);
  const champions = $derived(app.champions);
  const runeTab = $derived(app.runeTab);
  const runeSet = $derived(app.runeSet);
  const minGames = $derived(app.minGames);
  const vsLane = $derived(app.vsLane);
  const importing = $derived(app.importing);
  const importError = $derived(app.importError);
  const defHighlight = $derived(app.defHighlight);
  const skillLetters = ["Q", "W", "E", "R"];
  const champName = (id: number) => app.champName(id);
  /** Divide um texto traduzido em volta de `{name}`, para pôr o valor em negrito sem `{@html}`. */
  function around(text: string, name: string): [string, string] {
    const mark = `{${name}}`;
    const i = text.indexOf(mark);
    return i < 0 ? [text, ""] : [text.slice(0, i), text.slice(i + mark.length)];
  }
  let vsSearch = $state("");

  const findChampion = (text: string) => app.findChampion(text);
  function chooseVs(id: number | null) {
    vsSearch = "";
    app.chooseVs(id);
  }
  const changeVsLane = (lane: string) => app.changeVsLane(lane);
  const changeLane = (lane: string) => app.changeLane(lane);
  const importNow = () => app.importNow();
  const chooseRunes = (c: RuneChoice) => app.chooseRunes(c);
</script>

<div class="top"><TopBar sub /></div>
<main data-ui="draft">
  <datalist id="champs">
    {#each champions as c (c.id)}<option value={c.name}></option>{/each}
  </datalist>
  {#if app.pickError}<p class="msg bad">{app.pickError}</p>{/if}

  {#if snap?.error}<p class="msg bad">{snap.error}</p>{/if}
  {#if snap?.warning}<p class="msg warn">{snap.warning}</p>{/if}
  {#if app.mode === "other"}<p class="msg warn">{t("mode.other")}</p>{/if}
  {#if snap?.borderlessSwitched}<p class="msg warn">{t("notices.borderless")}</p>{/if}

  {#if !build && !snap?.loading}
    <section class="empty">
      {#if snap?.inChampSelect}
        <p>{t("common.emptyLocked")}</p>
      {:else}
        <p>{t("vClassic.emptyIdle")}</p>
        <p class="muted">{t("vClassic.emptyIdleHint")}</p>
      {/if}
    </section>
  {/if}

  {#if snap?.loading}<p class="msg">{t("vClassic.fetching")}</p>{/if}

  {#if app.mode === "mayhem"}
    <section class="card">
      <h2>{t("cards.title")}{#if champ}<small class="muted">{" · "}{champ.name}</small>{/if}</h2>
      <CardList />
    </section>
  {/if}

  {#if app.aram && snap?.inChampSelect}
    <section class="card">
      <h2>{t("bench.title")}</h2>
      <BenchList />
      <p class="muted small">{t("bench.hint")}</p>
    </section>
  {/if}

  {#if snap?.bans}
    {@const bans = snap.bans}
    <section class="card">
      <div class="card-head">
        <h2>{t("vClassic.banSuggest")}</h2>
        <MetricToggle />
        {#if bans.loading}<span class="muted small">{t("common.calculating")}</span>{/if}
      </div>
      {#if snap.canBan}<p class="turn small">{t("vClassic.yourBanTurn")}</p>{/if}
      {#if app.banError}<p class="msg bad">{app.banError}</p>{/if}
      {#snippet banList(list: BanPick[])}
        {#each list as p (p.championId)}
          <svelte:element this={snap?.canBan ? "button" : "div"} class="ban" data-ui="ban-card" class:act={snap?.canBan} role={snap?.canBan ? undefined : "listitem"}
            onclick={() => snap?.canBan && app.ban(p.championId)} title={snap?.canBan ? t("vClassic.clickToBan", { champ: champName(p.championId) }) : undefined}>
            <img class="ban-icon" src={championIcon(p.championId)} alt={champName(p.championId)} />
            <div>
              <div><b>{champName(p.championId)}</b> <span class="gain" title={bans.metric === "wr" ? t("vClassic.gainTitle") : banExplain(bans.metric, bans.byTier)}>{gainText(bans.metric, signed(p.gain))}</span></div>
              {#if p.tier}
                <div class="reason muted small">{t("vClassic.tierReason", { wr: pct(p.tier.wr), pr: pct(p.tier.pr), br: pct(p.tier.br), count: p.tier.games })}</div>
              {/if}
              {#each p.reasons as r (r.allyChampionId + r.lane)}
                <div class="reason muted small">
                  <img class="mini" src={championIcon(r.allyChampionId)} alt={champName(r.allyChampionId)} />
                  {t("vClassic.banReason", { champ: champName(r.allyChampionId), wr: pct(r.wr), lane: laneName(r.lane), base: pct(r.baseWr), count: r.n })}
                </div>
              {/each}
            </div>
          </svelte:element>
        {/each}
      {/snippet}

      <h3 class="ban-group">{t("views.byTeam")}</h3>
      {#if bans.byTier}
        <div class="based muted small">{bans.lane ? t("vClassic.noneDeclaredLane", { lane: laneName(bans.lane) }) : t("vClassic.noneDeclared")}</div>
      {/if}
      {#if bans.basedOn.length}
        <div class="based muted small">
          {snap.inChampSelect ? t("vClassic.yourTeam") : t("vClassic.for")}
          {#each bans.basedOn as a (a.championId)}
            <img class="mini" class:me={a.me} src={championIcon(a.championId)} alt={champName(a.championId)}
              title="{champName(a.championId)}{a.lane ? ` (${laneName(a.lane)})` : ''}{a.me ? ` · ${t('common.you')}` : ''}" />
          {/each}
        </div>
      {/if}
      {@render banList(bans.picks)}
      {#if bans.note}<p class="muted small">{bans.note}</p>{/if}

      <h3 class="ban-group">
        {#if bans.laneFor}{t("vClassic.vsYourPickColon")} <img class="mini me" src={championIcon(bans.laneFor.championId)} alt={champName(bans.laneFor.championId)} />
        {champName(bans.laneFor.championId)}{bans.laneFor.lane ? ` (${laneName(bans.laneFor.lane)})` : ""}{:else}{t("views.vsYourPick")}{/if}
      </h3>
      {#if bans.lanePicks.length}
        <div class="based muted small">{t("vClassic.laneOpponentsHint")}</div>
      {/if}
      {@render banList(bans.lanePicks)}
      {#if bans.laneNote}<p class="muted small">{bans.laneNote}</p>{/if}
      {#if bans.picks.length && bans.byTier}
        <p class="muted small">{banExplain(bans.metric, true)}
          {#if bans.pageUrl}<button class="link" onclick={() => api.openUrl(bans.pageUrl!)}>{t("vClassic.tierListLink")}</button>{/if}
        </p>
      {:else if bans.picks.length || bans.lanePicks.length}
        <p class="muted small">{banExplain(bans.metric, false)}</p>
      {/if}
    </section>
  {/if}

  {#if snap?.inChampSelect && (snap.picks || snap.synergy)}
    <PickSuggest advice={snap.picks} synergy={snap.synergy} {assets} locked={snap.locked} canPick={snap.canPick} mine={snap.myChampion} onPick={(id, lane) => app.pick(id, lane)} />
  {/if}

  {#if snap?.inChampSelect && app.insights}
    <section class="card"><DraftInsights /></section>
  {/if}

  {#if build && snap}
    <section class="hero">
      <img class="champ" src={championIcon(snap.championId)} alt={champ?.name} />
      <div>
        <h1>{champ?.name ?? build.slug} <small>{app.place(build)} · {build.patch}{app.mode === "mayhem" ? ` · ${t("cards.aramBuild")}` : ""}</small></h1>
        <div class="stats">
          <span>WR <b>{pct(build.wr)}</b></span>
          <span>PR {pct(build.pr)}</span>
          <span>BR {pct(build.br)}</span>
          {#if build.rank}<span>#{build.rank}/{build.rankTotal}</span>{/if}
          <span class="muted">{t("common.games", { count: build.n })}</span>
        </div>
        <div class="lanes">
          {#each app.lanes as [lane, p] (lane)}
            <button class:active={lane === build.lane} onclick={() => changeLane(lane)}>{laneName(lane)} {Math.round(p)}%</button>
          {/each}
        </div>
        <Trend trend={build.trend} />
        <DamageBar damage={build.damage} />
      </div>
    </section>

    <section class="actions">
      <button class="primary" onclick={importNow} disabled={importing || !snap.connected}>
        {importing ? t("vClassic.importing") : t("vClassic.import")}
      </button>
      {#if snap.pageUrl}
        <button class="link" onclick={() => api.openUrl(snap!.pageUrl!)}>{t("views.openLolalytics")}</button>
      {/if}
    </section>
    {#if importError}<p class="msg bad">{importError}</p>{/if}
    {#if snap.import}
      <div class="chips">
        {#each [[t("common.runes"), snap.import.runes], [t("common.items"), snap.import.items], [t("common.spells"), snap.import.spells]] as [label, o] (label)}
          {#if o && typeof o === "object"}
            <span class="chip" class:ok={o.ok} class:bad={!o.ok} title={o.msg}>{o.ok ? "✓" : "✗"} {label}: {o.msg}</span>
          {/if}
        {/each}
      </div>
    {/if}

    {#if snap.lineup || snap.allyPicks.length || snap.enemyPicks.length}
      <section class="card">
        <h2>{t("team.title")}</h2>
        <TeamList />
      </section>
    {/if}

    {#if !build.aram}
    <section class="card">
      <div class="card-head">
        <h2>{t("views.matchup")}</h2>
        {#if snap.vsChampionId}<button class="link" onclick={() => chooseVs(null)}>{t("vClassic.backToGeneral")}</button>{/if}
      </div>
      {#if snap.enemyPicks.length}
        <div class="picks">
          {#each snap.enemyPicks as id (id)}
            <button class="pick" class:active={id === snap.vsChampionId} onclick={() => chooseVs(id)} title={t("vClassic.buildVsTitle", { champ: champName(id) })}>
              <img src={championIcon(id)} alt={champName(id)} />
            </button>
          {/each}
        </div>
      {/if}
      <form class="vs-form" onsubmit={(e) => { e.preventDefault(); const c = findChampion(vsSearch); if (c) chooseVs(c.id); }}>
        <input list="champs" placeholder={t("vClassic.vsPlaceholder")} aria-label={t("vClassic.vsPlaceholder")} bind:value={vsSearch} disabled={!assets} />
        <select value={vsLane ?? ""} onchange={(e) => changeVsLane(e.currentTarget.value)} title={t("vClassic.vsLaneTitle")}>
          {#each LANE_IDS as v (v)}<option value={v}>{laneName(v)}</option>{/each}
        </select>
      </form>
      {#if build.vs}
        {@const [vsBefore, vsAfter] = around(t("vClassic.vsLine", { lane: laneName(build.vs.lane) }), "champ")}
        <p class="vs-line">
          <img class="mini" src={championIcon(build.vs.championId)} alt={champName(build.vs.championId)} />
          {vsBefore}<b>{champName(build.vs.championId)}</b>{vsAfter}
          WR <b class:up={build.wr - build.vs.usualWr >= 1} class:down={build.wr - build.vs.usualWr <= -1}>{pct(build.wr)}</b>
          <span class="muted">{t("vClassic.vsStats", { usual: pct(build.vs.usualWr), count: build.n })}</span>
        </p>
        {#if build.n < 1000}<p class="muted small">{t("vClassic.smallSample", { count: minGames })}</p>{/if}
      {:else if !snap.vsChampionId}
        <p class="muted small">{t("vClassic.pickVsHint")}</p>
      {/if}
    </section>
    {/if}

    <Composition />

    <section class="card">
      <div class="card-head">
        <h2>{t("common.runes")}</h2>
        <div class="tabs">
          {#each app.championPages as p (p.id)}<button class="own-tab" class:active={runeTab === `own:${p.id}`} onclick={() => chooseRunes(`own:${p.id}`)} title={t("parts.ownTabTip", { name: p.name })}>{p.name}</button>{/each}
          <button class:active={runeTab === "pick"} onclick={() => chooseRunes("pick")}>{t("vClassic.mostPlayed")}</button>
          <button class:active={runeTab === "win"} onclick={() => chooseRunes("win")}>{t("vClassic.highestWr")}</button>
        </div>
      </div>
      {#if runeSet}<Runes set={runeSet} {assets} />{:else}<p class="muted">{t("vClassic.noRunes")}</p>{/if}
      {#if app.ownPage}<p class="muted small own-meta">{t("parts.ownSavedOn", { name: app.ownPage.name, date: new Date(app.ownPage.savedAt * 1000).toLocaleDateString(i18n.tag) })}</p>{/if}
      <OwnRunes compact={false} />
      {#if runeSet}<RuneAlternatives set={runeSet} stats={build.runeStats} {assets} {minGames} />{/if}
    </section>

    <section class="card row2">
      <div>
        <h2>{t("common.spells")}</h2>
        {#each build.spells.slice(0, 2) as c (c.ids.join())}
          <div class="combo">
            {#each c.ids as id (id)}<img src={icon(assets?.spells[id]?.icon)} alt={assets?.spells[id]?.name} title={assets?.spells[id]?.name} />{/each}
            <span>{pct(c.wr)}</span><span class="muted">{pct(c.pr)}</span>
          </div>
        {/each}
      </div>
      <div>
        <h2>{t("common.skills")}</h2>
        {#if build.skillPriority[0]}
          <p class="prio">{build.skillPriority[0].ids.join(" › ")} <span class="muted">{pct(build.skillPriority[0].wr)}</span></p>
        {/if}
        {#if build.skillOrder}
          <div class="skills">
            {#each skillLetters as k (k)}
              <div class="skill-row">
                <span class="k">{k}</span>
                {#each build.skillOrder.split("") as s, lvl (lvl)}<span class="cell" class:on={s === k}>{s === k ? lvl + 1 : ""}</span>{/each}
              </div>
            {/each}
          </div>
        {/if}
        <SkillPaths {build} {minGames} />
      </div>
    </section>

    <section class="card">
      <h2>{t("common.items")} <small class="muted">{itemsSub(app.metric)}</small> <MetricToggle /></h2>
      <!-- O alternativo só com a amostra mínima, como no conjunto de itens importado. -->
      {#each build.startSets.slice(0, 2).filter((s, i) => i === 0 || s.n >= minGames) as s, i (i)}
        <div class="start">
          <span class="label">{i === 0 ? t("common.start") : t("vClassic.alt")}</span>
          <div class="combo">
            {#each s.ids as id, j (j)}<img src={icon(assets?.items[id]?.icon)} alt={assets?.items[id]?.name} title={assets?.items[id]?.name} />{/each}
            <span>{app.startText(i)}</span><span class="muted">{pct(s.pr)}</span>
          </div>
        </div>
      {/each}
      <CoreBuild {build} />
      <ItemRow label={t("common.firstBack")} items={app.firstBackItems} from={build.earlyItems} slot={false} {assets} avgWr={build.wr} {minGames} />
      <ItemRow label={t("common.boots")} items={build.boots} {assets} avgWr={build.wr} {minGames} highlight={defHighlight} />
      {#each build.slots as slot, i (i)}
        <ItemRow label={t("common.itemN", { n: i + 1 })} items={app.slotItems(slot)} from={slot} {assets} avgWr={build.wr} {minGames} highlight={defHighlight} />
      {/each}
      <ItemRow label={t("common.situationalShort")} items={app.situational} from={build.winningItems} slot={false} {assets} avgWr={build.wr} {minGames} />
      <p class="muted small">{itemLegend(app.metric, minGames)}</p>
    </section>
  {/if}

  <button onclick={() => (app.settingsOpen = true)}>{t("views.settings")}</button>

</main>

<style>
  main { padding: 10px 12px 16px; display: grid; grid-template-columns: minmax(0, 1fr); gap: 10px; }
  .top { position: sticky; top: 0; z-index: 5; }
  button.active { border-color: var(--gold); color: var(--gold); }
  .msg { margin: 0; padding: 6px 8px; border-radius: var(--r-sm); background: var(--panel); }
  .msg.bad { color: var(--bad); }
  .msg.warn { color: var(--warn); }
  .empty { padding: 24px 8px; text-align: center; }
  .small { font-size: var(--t-sm); }
  .hero { display: flex; gap: 12px; align-items: center; }
  .champ { width: 64px; height: 64px; border: 2px solid var(--gold); border-radius: var(--r-md); }
  h1 { margin: 0; font-size: var(--t-xl); }
  h1 small { font-size: var(--t-md); color: var(--muted); font-weight: normal; }
  h2 { margin: 0 0 6px; font-size: calc(var(--t-base) * var(--hs)); color: var(--h-color); font-family: var(--font-head); }
  .stats { display: flex; gap: 10px; flex-wrap: wrap; font-size: var(--t-md); }
  .lanes { display: flex; gap: 4px; margin-top: 6px; flex-wrap: wrap; }
  .lanes button { padding: 1px 6px; font-size: var(--t-sm); }
  .actions { display: flex; gap: 8px; align-items: center; }
  .chips { display: flex; gap: 6px; flex-wrap: wrap; }
  .chip { font-size: var(--t-sm); padding: 2px 6px; border-radius: var(--r-pill); background: var(--panel); max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chip.ok { color: var(--good); }
  .chip.bad { color: var(--bad); }
  .card { background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); padding: 10px; background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .card-head { display: flex; justify-content: space-between; align-items: center; }
  .tabs { display: flex; gap: 4px; }
  .tabs button { padding: 1px 8px; font-size: var(--t-sm); }
  .own-meta { margin: 4px 0; }
  .tabs { flex-wrap: wrap; justify-content: flex-end; }
  .own-tab { max-width: 120px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row2 { display: flex; flex-wrap: wrap; gap: 8px 16px; }
  .combo { display: flex; align-items: center; gap: 6px; margin-bottom: 4px; font-variant-numeric: tabular-nums; }
  .combo img { width: 28px; height: 28px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .prio { margin: 0 0 6px; font-weight: 600; }
  .skills { display: grid; gap: 2px; }
  .skill-row { display: flex; gap: 2px; }
  .k { width: 14px; color: var(--gold); font-weight: 600; font-size: var(--t-sm); }
  .cell { width: 15px; height: 15px; font-size: var(--t-2xs); display: grid; place-items: center; background: var(--line); border-radius: 2px; color: var(--on-accent); }
  .cell.on { background: var(--gold); }
  .start { display: grid; grid-template-columns: 64px 1fr; gap: 8px; align-items: center; padding: 4px 0; }
  .start .label { color: var(--muted); font-size: var(--t-sm); }
  .mini { width: 18px; height: 18px; border-radius: var(--r-icon); vertical-align: middle; border: var(--ibw) solid var(--gold-dim); }
  .mini.me { border-color: var(--gold); }
  .based { display: flex; align-items: center; gap: 4px; flex-wrap: wrap; margin-bottom: 6px; }
  .ban-group { margin: 10px 0 4px; font-size: var(--t-md); color: var(--text); display: flex; align-items: center; gap: 4px; flex-wrap: wrap; }
  .ban-group:first-of-type { margin-top: 0; }
  button.ban { font: inherit; color: inherit; text-align: start; background: none; border: none; border-top: 1px solid var(--line); border-radius: 0; padding: 6px 0; width: 100%; }
  .ban.act { cursor: pointer; }
  button.ban:hover { border-color: var(--gold); }
  .ban.act:hover .ban-icon { box-shadow: 0 0 0 2px var(--bad); }
  .turn { color: var(--gold); margin: 0 0 6px; }
  .ban { display: grid; grid-template-columns: 36px 1fr; gap: 8px; align-items: start; padding: 6px 0; border-top: 1px solid var(--line); }
  .ban-icon { width: 36px; height: 36px; border-radius: var(--r-icon); border: var(--ibw) solid var(--bad); }
  .gain { color: var(--good); font-size: var(--t-sm); font-variant-numeric: tabular-nums; }
  .reason { display: flex; align-items: center; gap: 4px; }
  .picks { display: flex; gap: 4px; flex-wrap: wrap; margin-bottom: 6px; }
  .pick { padding: 0; line-height: 0; }
  .pick img { width: 32px; height: 32px; border-radius: var(--r-icon); }
  .vs-form { display: flex; gap: 6px; }
  .vs-form input { flex: 1; min-width: 0; }
  .vs-line { margin: 8px 0 0; display: flex; align-items: center; gap: 4px; flex-wrap: wrap; }
</style>
