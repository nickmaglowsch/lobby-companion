<script lang="ts">
  // Layout "Por fase": a tela inteira é da etapa atual da seleção (bans → escolha → build).
  // A etapa segue o cliente sozinha; dá para olhar outra clicando nos passos de cima.
  import { api } from "$lib/api";
  import { pct, laneName, t } from "$lib/i18n/index.svelte";
  import { championIcon, icon } from "$lib/icons";
  import { app, type Stage } from "$lib/app.svelte";
  import { theme } from "$lib/theme/theme.svelte";
  import TopBar from "./parts/TopBar.svelte";
  import Notices from "./parts/Notices.svelte";
  import BanList from "./parts/BanList.svelte";
  import PickList from "./parts/PickList.svelte";
  import MetricToggle from "./parts/MetricToggle.svelte";
  import CorePicker from "./parts/CorePicker.svelte";
  import RunePage from "./parts/RunePage.svelte";
  import Item from "./parts/Item.svelte";
  import ImportButton from "./parts/ImportButton.svelte";
  import DamageMix from "./parts/DamageMix.svelte";
  import DraftInsights from "./parts/DraftInsights.svelte";
  import TeamList from "./parts/TeamList.svelte";
  import BenchList from "./parts/BenchList.svelte";
  import CardList from "./parts/CardList.svelte";
  import { benchOnBuild, stepDone } from "./parts/bench";

  // ARAM: sem bans. Desordem: as cartas são mais uma etapa, também fora da seleção.
  const STEPS = $derived<[Stage, string][]>([
    ...(app.aram ? [] : [["bans", "views.bans"] as [Stage, string]]),
    ...(app.aram && !app.snap?.inChampSelect ? [] : [["picks", "vPhase.pick"] as [Stage, string]]),
    ["build", "views.build"],
    ...(app.mode === "mayhem" ? [["cards", "cards.title"] as [Stage, string]] : []),
  ]);
  let chosen = $state<Stage | null>(null);
  let lastStage = app.stage;
  $effect(() => {
    if (app.stage !== lastStage) {
      lastStage = app.stage;
      chosen = null;
    }
  });
  // Trocou de modo com uma etapa que não existe mais nele escolhida: volta à do cliente.
  const step = $derived<Stage>(chosen && STEPS.some(([s]) => s === chosen) ? chosen : app.stage);
  const stageIndex = $derived(STEPS.findIndex(([s]) => s === app.stage));
  const b = $derived(app.build);
  const core = $derived(app.core);
  const bans = $derived(app.snap?.bans ?? null);
  const item = (id: number | string) => app.assets?.items[String(id)];
  const me = $derived(bans?.laneFor ?? null);
  // ARAM: o campeão vem atribuído e a seleção cai no build, mas a troca pelo banco ainda é do jogador.
  const benchHere = $derived(benchOnBuild(app.mode, !!app.snap?.inChampSelect, app.snap?.bench?.options.length ?? 0));
</script>

<div class="phase-layout" data-ui="draft">
  <TopBar sub children={app.snap?.inChampSelect || app.mode === "mayhem" ? steps : undefined} />
  {#snippet steps()}
      <ol class={theme.t.draft.steps as string} data-ui="draft-steps">
        {#each STEPS as [id, label], i (id)}
          {@const done = stepDone(id, i, stageIndex, app.aram, !!app.snap?.inChampSelect)}
          <li class:on={step === id} class:done>
            <button onclick={() => (chosen = id)}><span class="n" class:hide={id === "cards"}>{done ? "✓" : i + 1}</span>{t(label)}</button>
          </li>
        {/each}
      </ol>
  {/snippet}
  <Notices />

  {#if step === "cards"}
    <main class="cards">
      <h2>{t("cards.title")}{#if app.champ} <span class="muted small">· {app.champ.name}</span>{/if}</h2>
      <CardList />
    </main>
  {:else if app.aram && step === "picks"}
    <main class="picks">
      <h2>{t("bench.title")} <span class="muted small">· {t(`mode.${app.mode}`)}</span></h2>
      <BenchList variant="cards" />
    </main>
  {:else if step === "bans"}
    <main class="bans" data-ui="draft-bans">
      {#if bans}
        <section>
          <h2>{bans.byTier ? t("vPhase.strongestInLane") : t("vPhase.byYourTeam")} <MetricToggle /> {#if bans.loading}<span class="muted small">{t("common.calculating")}</span>{/if}</h2>
          <p class="muted small sub">
            {#if bans.byTier}
              {bans.lane ? t("vPhase.noneDeclaredLane", { lane: laneName(bans.lane) }) : t("vPhase.noneDeclared")}
              {#if bans.pageUrl}<button class="link" onclick={() => api.openUrl(bans.pageUrl!)}>{t("vPhase.view")}</button>{/if}
            {:else}
              {#each bans.basedOn as a (a.championId)}<img class="mini" class:me={a.me} src={championIcon(a.championId)} alt="" title={app.champName(a.championId)} />{/each}
              {t("vPhase.dropsYourWr")}
            {/if}
          </p>
          {#if bans.picks.length}<BanList list={bans.picks} variant="cards" />{:else}<p class="muted small">{bans.note ?? "—"}</p>{/if}
        </section>
        <section>
          <h2>{t("views.vsYourPick")}</h2>
          <p class="muted small sub">
            {#if me}<img class="mini me" src={championIcon(me.championId)} alt="" /> {me.lane
              ? t("vPhase.badMatchupLane", { champ: app.champName(me.championId), lane: laneName(me.lane) })
              : t("vPhase.badMatchup", { champ: app.champName(me.championId) })}{:else}&nbsp;{/if}
          </p>
          {#if bans.lanePicks.length}<BanList list={bans.lanePicks} variant="cards" />{:else}<p class="muted small">{bans.laneNote ?? "—"}</p>{/if}
        </section>
      {:else}
        <p class="muted empty">{t("vPhase.noBans")}</p>
      {/if}
    </main>
  {:else if step === "picks"}
    <main class="picks" data-ui="draft-picks">
      {#if app.snap?.picks}
        {@const p = app.snap.picks}
        {@const laneLabel = laneName(p.lane)}
        <h2>{laneLabel ? t("vPhase.forLane", { lane: laneLabel }) : t("vPhase.forYourPosition")}
          <span class="muted small">· {p.enemies.length
            ? t(p.pool === "tier" ? "vPhase.poolTierVs" : "vPhase.poolOwnVs", { enemies: p.enemies.map(app.champName).join(", ") })
            : t(p.pool === "tier" ? "vPhase.poolTier" : "vPhase.poolOwn")}</span>
          <MetricToggle />
          {#if p.loading}<span class="muted small">{t("common.calculating")}</span>{/if}</h2>
        <PickList variant="cards" />
        <p class="muted small">{t(app.snap?.canPick ? "vPhase.pickHintSelect" : "vPhase.pickHint")}</p>
      {:else}
        <p class="muted empty">{t("vPhase.picksOff")}</p>
      {/if}
      {#if app.composition || app.snap?.synergy?.lines.length || app.insights}
        <div class="bottom">
          {#if app.composition}<DamageMix columns />{/if}
          {#if app.snap?.synergy?.lines.length}
            <div class="syn">
              <span class="muted small">{t("vPhase.synergyOf", { champ: app.champName(app.snap.synergy.championId) })}</span>
              {#each app.snap.synergy.lines as l (l.allyChampionId)}
                <span class="small"><img class="mini" src={championIcon(l.allyChampionId)} alt="" /> {t("views.withAlly", { champ: app.champName(l.allyChampionId) })} <b class:up={l.delta > 0} class:down={l.delta < 0}>{pct(l.wr)}</b></span>
              {/each}
            </div>
          {/if}
          <DraftInsights />
        </div>
      {/if}
    </main>
  {:else if !b}
    <main><p class="muted empty">{app.pending || t(app.snap?.inChampSelect ? "common.emptyLocked" : "common.emptyIdle")}</p></main>
  {:else}
    <main class="build" class:mirror={theme.t.draft.mirror} data-ui="draft-build">
      <section class="left">
        <div class="hero">
          <img src={championIcon(app.snap!.championId)} alt="" />
          <div class="who">
            <div class="bname">{app.champ?.name ?? b.slug}</div>
            <div class="muted small">
              {#if app.lanes.length > 1}
                <select class="lane" value={b.lane} onchange={(e) => app.changeLane(e.currentTarget.value)}>
                  {#each app.lanes as [lane, x] (lane)}<option value={lane}>{laneName(lane)} {Math.round(x)}%</option>{/each}
                </select>
              {:else}{app.place(b)}{/if}
            </div>
          </div>
        </div>
        <!-- Faixa de números: valor grande, rótulo pequeno embaixo. -->
        <div class="stats lc-card lc-stats">
          <div title={t("common.games", { count: b.n })}><b class:up={b.wr >= 51} class:down={b.wr < 49}>{pct(b.wr)}</b><span>WR</span></div>
          <div><b>{pct(b.pr)}</b><span>PR</span></div>
          <div title={b.rank && b.rankTotal ? `#${b.rank}/${b.rankTotal}` : ""}><b>{b.rank ? `#${b.rank}` : "—"}</b><span>{b.patch}</span></div>
        </div>
        <RunePage size={28} layout="key" />
        <div class="spells">
          {#each (b.spells[0]?.ids ?? []) as id (id)}<img src={icon(app.assets?.spells[id]?.icon)} alt="" title={app.assets?.spells[id]?.name} />{/each}
          {#if b.skillPriority[0]}<span class="prio" title="{t('common.skillOrder')} · {pct(b.skillPriority[0].wr)}">{b.skillPriority[0].ids.join(" › ")}</span>{/if}
        </div>
        <ImportButton big />
      </section>
      <section class="right">
        <!-- ARAM: a troca pelo banco é a decisão que sobra; em cima, para não ficar escondida pela rolagem. -->
        {#if benchHere}
          <div class="box lc-card">
            <h2>{t("bench.title")} <button class="link small" onclick={() => (chosen = "picks")}>{t("vPhase.view")}</button></h2>
            <BenchList variant="compact" />
          </div>
        {/if}
        <div class="box lc-card">
        <h2>{t("vPhase.path")} <MetricToggle /></h2>
        <CorePicker />
        <div class="path">
          {#if b.startSets[0]}
            <div class="pstep"><span class="lbl">{t("common.start")} · {app.startText(0)}</span>
              <div class="icons">{#each b.startSets[0].ids as id, i (i)}<img src={icon(item(id)?.icon)} alt="" title={item(id)?.name} />{/each}</div></div>
          {/if}
          {#if app.firstBackItems.length}
            <span class="arrow">›</span>
            <div class="pstep"><span class="lbl">{t("common.firstBack")}</span>
              <div class="icons">{#each app.firstBackItems.slice(0, 2) as it (it.id)}<img src={icon(item(it.id)?.icon)} alt="" title="{item(it.id)?.name} · {pct(it.wr)}" />{/each}</div></div>
          {/if}
          {#if core}
            <span class="arrow">›</span>
            <div class="pstep"><span class="lbl">{t("common.core")} · {app.coreText(core.combo)}</span>
              <div class="icons">{#each core.ids as id (id)}<img src={icon(item(id)?.icon)} alt="" title={item(id)?.name} />{/each}</div></div>
          {/if}
        </div>
        </div>
        <div class="box lc-card">
        <h2>{t("vPhase.later")}</h2>
        <div class="table">
          {#each [[t("common.boots"), b.boots, b.boots, true], [t("common.itemN", { n: 4 }), app.slotItems(b.slots[3] ?? []), b.slots[3] ?? [], true], [t("common.itemN", { n: 5 }), app.slotItems(b.slots[4] ?? []), b.slots[4] ?? [], true], [t("common.situationalShort"), app.situational, b.winningItems, false]] as const as [label, list, from, slot] (label)}
            {#if list.length}
              <span class="lbl">{label}</span>
              <div class="icons">{#each list.filter((i) => item(i.id)).slice(0, 3) as it (it.id)}<Item {it} {from} {slot} size={32} />{/each}</div>
            {/if}
          {/each}
        </div>
        {#if app.composition?.need}<DamageMix mode="def" />{/if}
        </div>
        {#if app.snap?.inChampSelect && app.insights}
          <div class="box lc-card"><DraftInsights compact /></div>
        {/if}
        {#if app.mode === "mayhem"}
          <h2>{t("cards.title")} <button class="link small" onclick={() => (chosen = "cards")}>{t("vPhase.view")}</button></h2>
          <CardList compact />
        {/if}
        <div class="foot">
          {#if app.mode === "mayhem"}<span class="muted small">{t("cards.aramBuild")}</span>{/if}
          {#if app.snap?.pageUrl}<button class="link" onclick={() => api.openUrl(app.snap!.pageUrl!)}>lolalytics ↗</button>{/if}
        </div>
        <div class="team"><TeamList /></div>
      </section>
    </main>
  {/if}
</div>

<style>
  .phase-layout { height: 100vh; display: grid; grid-template-rows: auto auto minmax(0, 1fr); overflow: hidden; }
  ol { display: flex; gap: 4px; list-style: none; margin: 0; padding: 0; }
  ol button { display: flex; align-items: center; gap: 6px; border: none; background: none; color: var(--muted); padding: 2px 10px; white-space: nowrap; border-radius: var(--r-pill); }
  .n { width: 18px; height: 18px; border-radius: 50%; border: 1px solid var(--muted); display: grid; place-items: center; font-size: var(--t-xs); }
  li.done .n { border-color: var(--good); color: var(--good); }
  li.on button { color: var(--gold); background: var(--active); }
  li.on .n { border-color: var(--gold); }
  ol.bar button { border-radius: 0; box-shadow: inset 0 -2px 0 var(--line); padding: 6px 14px; }
  ol.bar li.on button { background: none; box-shadow: inset 0 -2px 0 var(--gold); }
  ol.dots .n { width: 9px; height: 9px; font-size: 0; }
  ol.dots li.on .n { background: var(--gold); }
  ol.dots li.done .n { background: var(--good); }
  ol.dots li.on button { background: none; }
  main { min-height: 0; overflow: hidden; padding: 12px 16px; }
  h2 { margin: 0 0 8px; font-size: calc(var(--t-md) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }
  h2 .small { text-transform: none; letter-spacing: 0; font-weight: normal; }
  .sub { display: flex; align-items: center; gap: 4px; margin: -4px 0 8px; min-height: 18px; }
  .mini { width: 18px; height: 18px; border-radius: var(--r-icon); vertical-align: middle; }
  .mini.me { box-shadow: 0 0 0 1px var(--gold); }
  .n.hide { display: none; }
  main.cards { overflow-y: auto; }
  .bans { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  .picks { display: grid; grid-template-rows: auto auto auto minmax(0, 1fr); gap: 16px; align-content: start; }
  .picks p { margin: 0; }
  /* Composição, sinergia, plano e histórico podem passar da janela: só esta parte rola. */
  .bottom { display: grid; gap: 14px; padding-top: 16px; border-top: 1px solid var(--line); align-content: start; min-height: 0; overflow-y: auto; scrollbar-gutter: stable; }
  .syn { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  .build { display: grid; grid-template-columns: 250px 1fr; gap: 18px; }
  .left { display: grid; align-content: start; gap: 14px; padding-inline-end: 16px; border-inline-end: 1px solid var(--line); }
  .build.mirror { grid-template-columns: 1fr 250px; }
  .mirror .left { order: 1; padding-inline: 16px 0; border-inline: 1px solid var(--line) none; }
  /* Os times (na partida, com nomes) podem passar do fim: só esta coluna rola. */
  .right { display: grid; align-content: start; gap: 10px; min-width: 0; overflow-y: auto; }
  .box { padding: 8px 12px 10px; min-width: 0; }
  .box h2 { margin-bottom: 6px; }
  .box > :last-child { margin-bottom: 0; }
  .hero { display: flex; gap: 12px; align-items: center; }
  .hero img { width: 52px; height: 52px; border-radius: var(--r-icon); border: 2px solid var(--gold); box-shadow: 0 2px 10px rgb(0 0 0 / 0.35); }
  .who { display: grid; gap: 4px; min-width: 0; }
  .bname { font-weight: 700; font-size: var(--t-xl); line-height: 1.1; letter-spacing: -0.01em; }
  .lane { font-size: var(--t-xs); padding: 1px 4px; color: var(--gold); }
  .stats { padding: 8px 0; }
  .spells { display: flex; gap: 6px; align-items: center; }
  .spells img { width: 34px; height: 34px; border-radius: var(--r-icon); }
  .prio { margin-inline-start: 8px; font-size: var(--t-lg); font-weight: 600; color: var(--gold); letter-spacing: 0.06em; }
  .path { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .pstep { display: grid; gap: 4px; }
  .arrow { color: var(--gold-dim); font-size: var(--t-2xl); }
  .arrow:dir(rtl) { display: inline-block; transform: scaleX(-1); }
  .lbl { font-size: var(--t-xs); color: var(--muted); }
  .icons { display: flex; gap: 6px; }
  .icons img { width: 38px; height: 38px; border-radius: var(--r-icon); border: var(--ibw) solid var(--gold-dim); }
  .table { display: grid; grid-template-columns: minmax(60px, min-content) 1fr; align-items: center; gap: 4px 8px; margin-bottom: 8px; }
  .table .icons { gap: 10px; }
  .foot { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .team { padding-top: 8px; border-top: 1px solid var(--line); }
  .team:empty { display: none; }
  .empty { padding: 40px 24px; text-align: center; }
  .small { font-size: var(--t-xs); }
</style>
