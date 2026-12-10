<script lang="ts">
  // Progresso do jogador (gamificação, por enquanto com dados de exemplo): o foco (1 ou 2 pilares com
  // uma meta calibrada pela sua mediana), cada pilar agora contra antes, conquistas com medalhas e
  // recordes pessoais. Sempre contra você mesmo: nada de nota, nível ou ranking entre jogadores.
  import type { Pillar } from "$lib/api";
  import { championIcon, championSplash } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { query } from "$lib/env";
  import { laneName, t } from "$lib/i18n/index.svelte";
  import TopBar from "./parts/TopBar.svelte";
  import FocusGoal from "./parts/FocusGoal.svelte";
  import Medal from "./parts/Medal.svelte";
  import Spark from "./parts/Spark.svelte";
  import { ago } from "./parts/profile";
  import { i18n } from "$lib/i18n/index.svelte";
  import { achName, achText, better, change, medalName, metricName, nextStep, pillarName, PILLARS, value } from "./parts/progress";

  type Tab = "overview" | "achievements" | "records";
  let tab = $state<Tab>((query.get("aba") as Tab) ?? "overview");
  const p = $derived(app.progress);
  const won = $derived(p?.achievements.filter((a) => a.medal).length ?? 0);

  // ----- trocar o foco -----
  let choosing = $state(false);
  let picked = $state<Pillar[]>([]);
  function choose() {
    // Só os da rota: um pilar do foco que ela não tem (de antes) não teria botão para sair.
    picked = p?.focus.map((g) => g.pillar).filter((x) => p.pillars.some((y) => y.id === x)) ?? [];
    app.progressError = null;
    choosing = true;
  }
  function toggle(x: Pillar) {
    picked = picked.includes(x) ? picked.filter((y) => y !== x) : [...picked, x].slice(-2);
  }
  async function save() {
    await app.setFocus(picked);
    // Recusado: o seletor fica aberto, com o erro embaixo.
    if (!app.progressError) choosing = false;
  }
  // O pilar sugerido: o seu mais abaixo do próximo elo (o exemplo marca na meta).
  const suggested = $derived(p?.suggested);

  // ----- conquistas -----
  let filter = $state<Pillar | "all">("all");
  const recent = (ms: number | null) => ms !== null && Date.now() - ms < 86_400_000;
  const shownAch = $derived(
    (p?.achievements ?? [])
      .filter((a) => filter === "all" || a.pillar === filter)
      // As que acabaram de subir primeiro; depois as mais perto do próximo degrau; completas no fim.
      .toSorted(
        (a, b) =>
          Number(!nextStep(a)) - Number(!nextStep(b)) ||
          Number(recent(b.unlocked)) - Number(recent(a.unlocked)) ||
          (nextStep(b)?.part ?? 0) - (nextStep(a)?.part ?? 0),
      ),
  );

  // ----- recordes: o mais novo em destaque -----
  const records = $derived((p?.records ?? []).toSorted((a, b) => b.t - a.t));

  // ----- semanas -----
  /** "14/10": cabe embaixo de uma barra estreita. */
  const shortDate = (ms: number) => new Intl.DateTimeFormat(i18n.tag, { day: "numeric", month: "numeric" }).format(ms);
  const top = $derived(Math.max(1, ...(p?.weeks ?? []).map((w) => w.tried)));
  const week = $derived(p?.weeks.at(-1));
</script>

<div class="progress" data-ui="progress">
  <TopBar />
  {#if !p || !p.games}
    <p class="muted empty">{app.progressError ? app.progressError : t("progress.empty")}</p>
  {:else}
    <!-- Abas no meio e a sequência à direita (as duas pontas com a mesma largura: as abas ficam centradas). -->
    <div class="head">
      <span></span>
      <div class="lc-seg tabs" role="tablist" aria-label={t("progress.title")}>
        {#each ["overview", "achievements", "records"] as Tab[] as x (x)}
          <button role="tab" aria-selected={tab === x} class:on={tab === x} onclick={() => (tab = x)}>
            {t(`progress.${x}`)}{#if x === "achievements"}&nbsp;<span class="count">{won}/{p.achievements.length}</span>{/if}
          </button>
        {/each}
      </div>
      <span class="streak" title={t("progress.streakTip")}><i aria-hidden="true">▲</i><b>{p.streak}</b> {t("progress.streakShort")}</span>
    </div>

    <main class="t-{tab}">
      {#if tab === "overview"}
        <div class="cols">
          <section class="left">
            <div class="lc-card box" data-ui="progress-focus">
              <div class="row">
                <h2>{t("progress.focus")}</h2>
                {#if !choosing}<button class="link small" onclick={choose}>{t("progress.change")}</button>{/if}
              </div>
              {#if choosing}
                <p class="muted small">{t("progress.choose")}</p>
                <div class="chips">
                  <!-- Só os pilares da sua rota (`Pillar::fits`). -->
                  {#each p.pillars.map((y) => y.id) as x (x)}
                    <button class:on={picked.includes(x)} aria-pressed={picked.includes(x)} onclick={() => toggle(x)}>
                      {pillarName(x)}{#if x === suggested}<small>{" · "}{t("progress.suggested")}</small>{/if}
                    </button>
                  {/each}
                </div>
                {#if app.progressError}<p class="small bad" role="alert">{app.progressError}</p>{/if}
                <div class="actions">
                  <button onclick={() => (choosing = false)}>{t("progress.cancel")}</button>
                  <button class="primary" disabled={!picked.length} onclick={save}>{t("progress.save")}</button>
                </div>
              {:else}
                {#each p.focus as g, i (g.pillar)}
                  {#if i}<hr />{/if}
                  <FocusGoal goal={g} />
                {:else}<p class="muted small">{t("progress.noFocus")}</p>{/each}
                <p class="muted small note">{t("progress.focusHint")}</p>
              {/if}
            </div>

            <div class="lc-card box grow" data-ui="progress-weeks">
              <h2>{t("progress.weeks")}</h2>
              <div class="lc-stats">
                <div><b>{week ? `${week.hit}/${week.tried}` : "—"}</b><span>{t("progress.thisWeek")}</span></div>
                <div><b>{p.streak}</b><span>{t("progress.streak")}</span></div>
                <div><b>{p.bestStreak}</b><span>{t("progress.bestStreak")}</span></div>
              </div>
              <div class="weeks" role="img" aria-label={t("progress.weeks")}>
                {#each p.weeks as w, i (w.from)}
                  <span class="wk" class:now={i === p.weeks.length - 1} title={t("progress.weekTip", { hit: w.hit, n: w.tried })}>
                    <span class="col"><i class="tried" style:height="{(w.tried / top) * 100}%"><i class="hit" style:height="{(w.hit / Math.max(1, w.tried)) * 100}%"></i></i></span>
                    <small>{shortDate(w.from)}</small>
                  </span>
                {/each}
              </div>
            </div>
          </section>

          <section class="lc-card box pillars" data-ui="progress-pillars">
            <div class="row"><h2>{t("progress.pillars")}{#if p.lane}<span class="muted lane">{" · "}{laneName(p.lane)}</span>{/if}</h2><span class="muted small" title={t("progress.pillarsTip")}>{t("progress.pillarsHint")}</span></div>
            <div class="list">
              {#each p.pillars as s (s.id)}
                {@const up = s.now !== null && s.before !== null ? better(s.now, s.before, s.lowerBetter, s.step) : null}
                {@const focus = p.focus.some((g) => g.pillar === s.id)}
                <div class="pillar" class:focus>
                  <div class="name">
                    <b>{pillarName(s.id)}{#if focus}<i class="dot" title={t("progress.focus")}></i>{/if}</b>
                    <span class="muted" title={s.metric === "mapControl" ? t("progress.metricTip.mapControl") : metricName(s.metric)}>{metricName(s.metric)}</span>
                  </div>
                    <Spark values={s.series} tone={up === null ? "even" : up ? "good" : "bad"} lowerBetter={s.lowerBetter} />
                    <div class="val">
                      <b>{s.now === null ? "—" : value(s.metric, s.now)}</b>
                      {#if s.before !== null}
                        <span class:up={up === true} class:down={up === false} class:muted={up === null} title={t("progress.beforeTip", { value: value(s.metric, s.before) })}>
                          {up === null ? "=" : s.now! > s.before ? "▲" : "▼"} {change(s.metric, s.now! - s.before)}
                        </span>
                      {/if}
                    </div>
                </div>
              {/each}
            </div>
          </section>
        </div>
      {:else if tab === "achievements"}
        <!-- Pilares demais para um segmentado: uma lista, com quantas medalhas cada um tem. -->
        <div class="filters">
          <select bind:value={filter} aria-label={t("progress.pillar")}>
            <option value="all">{t("progress.all")} · {won}/{p.achievements.length}</option>
            {#each PILLARS.filter((x) => p.achievements.some((a) => a.pillar === x)) as x (x)}
              {@const list = p.achievements.filter((a) => a.pillar === x)}
              <option value={x}>{pillarName(x)} · {list.filter((a) => a.medal).length}/{list.length}</option>
            {/each}
          </select>
          <span class="muted small">{t("progress.achHint")}</span>
        </div>
        <div class="grid">
          {#each shownAch as a (a.id)}
            {@const next = nextStep(a)}
            <div class="lc-card ach" class:locked={!a.medal} class:fresh={recent(a.unlocked)} data-ui="progress-achievement">
              <Medal medal={a.medal} size={38} glow={recent(a.unlocked)} />
              <div class="body">
                <div class="row">
                  <b class="title" title={achName(a.id)}>{achName(a.id)}</b>
                  {#if a.live}<span class="live" title={t("progress.liveTip")} aria-label={t("progress.liveTip")}>⚡</span>{/if}
                </div>
                {#if next}
                  <span class="muted small desc" title={achText(a.id, next.at)}>{medalName(next.medal)}: {achText(a.id, next.at)}</span>
                  <span class="bar" style:--c={`var(--rank-${["", "bronze", "silver", "gold"][next.medal]})`}><i style:width="{next.part * 100}%"></i></span>
                  <span class="muted small">{value(a.id, a.value)} / {value(a.id, next.at)}{#if a.unlocked}&nbsp;·&nbsp;{t("progress.unlocked", { medal: medalName(a.medal), when: ago(a.unlocked) })}{/if}</span>
                {:else}
                  <span class="muted small desc">{achText(a.id, a.steps[2])}</span>
                  <span class="bar full" style:--c="var(--rank-gold)"><i style:width="100%"></i></span>
                  <span class="small up">{t("progress.maxed")}</span>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {:else}
        <!-- O recorde mais novo grande (2 × 2) e os outros em volta, com a arte do campeão. -->
        <div class="records" class:few={records.length < 5} style:--n={Math.max(1, records.length)} data-ui="progress-records">
          {#each records as r, i (r.id + r.champion)}
            <article class="lc-card rec" class:hero={i === 0 && records.length >= 5}>
              {#if r.champion}<i class="art" style="background-image: url({championSplash(r.champion)})"></i>{/if}
              <div class="rtop">
                <span class="lc-label">{t(i === 0 ? "progress.latestRecord" : "progress.newRecord")}</span>
                <svg class="cup" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4h10v4a5 5 0 0 1-10 0V4ZM7 6H4a3 3 0 0 0 3 4m10-4h3a3 3 0 0 1-3 4m-5 3v4m-4 3h8l-.8-3H8.8Z" /></svg>
              </div>
              <div class="big">
                <b class="num">{value(r.id, r.value)}</b>
                <span class="metric" title={metricName(r.id)}>{metricName(r.id)}</span>
              </div>
              {#if r.before !== null}
                <span class="gain"><b>▲ {change(r.id, r.value - r.before)}</b> <span class="muted">{t("progress.recordBefore", { value: value(r.id, r.before) })}</span></span>
              {/if}
              <div class="who">
                {#if r.champion}<img src={championIcon(r.champion)} alt="" />{/if}
                <span class="muted small">{#if r.champion}{t(i === 0 ? "progress.bestWith" : "progress.with", { champ: app.champName(r.champion) })}&nbsp;·&nbsp;{/if}{ago(r.t)}</span>
              </div>
            </article>
          {:else}<p class="muted small">{t("progress.noRecords")}</p>{/each}
        </div>
      {/if}
    </main>
  {/if}
</div>

<style>
  .progress { height: 100vh; display: grid; grid-template-rows: auto auto minmax(0, 1fr); grid-template-columns: minmax(0, 1fr); overflow: hidden; }
  .head { display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); align-items: center; gap: 12px; padding: 12px 16px 2px; min-width: 0; }
  .head .streak { justify-self: end; }
  /* Abas maiores que o segmentado comum: são a navegação da tela. */
  .tabs { padding: 3px; }
  .tabs > button { font-size: var(--t-md); padding: 6px 22px; letter-spacing: 0.02em; }
  .count { font-weight: 400; opacity: 0.75; }
  .streak { display: flex; align-items: baseline; gap: 4px; font-size: var(--t-xs); color: var(--muted); white-space: nowrap; }
  .streak i { color: var(--good); font-style: normal; font-size: var(--t-2xs); }
  .streak b { font-size: var(--t-lg); color: var(--text); }
  main { min-height: 0; overflow-y: auto; padding: 10px 16px 14px; display: grid; grid-template-columns: minmax(0, 1fr); gap: calc(10px * var(--gap)); align-content: start; scrollbar-gutter: stable both-edges; }
  /* Visão geral e recordes ocupam a altura toda (a linha estica até o fim da janela). */
  main.t-overview, main.t-records { align-content: stretch; }
  .bad { color: var(--bad); margin: 0; }
  h2 { margin: 0; font-size: calc(var(--t-sm) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); }
  .small { font-size: var(--t-xs); }
  .row { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; min-width: 0; }
  .row > .small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: calc(12px * var(--gap)); align-items: stretch; }
  .left { display: flex; flex-direction: column; gap: calc(10px * var(--gap)); min-width: 0; }
  .box.grow { flex: 1; display: flex; flex-direction: column; }
  .box { padding: 10px 12px; display: grid; gap: 8px; min-width: 0; }
  hr { border: none; border-top: 1px solid var(--line); margin: 2px 0; width: 100%; }
  .note { margin: 0; }
  .chips { display: flex; flex-wrap: wrap; gap: 4px; }
  .chips button { font-size: var(--t-xs); padding: 2px 10px; border-radius: var(--r-pill); white-space: nowrap; }
  .chips button.on { border-color: var(--gold); color: var(--gold); background: var(--active); }
  .chips small { color: var(--muted); font-size: inherit; }
  .actions { display: flex; justify-content: flex-end; gap: 6px; }
  .weeks { flex: 1; min-height: 46px; display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 6px; align-items: end; }
  .wk { height: 100%; display: grid; grid-template-rows: minmax(0, 1fr) auto; gap: 4px; min-width: 0; }
  .wk .col { display: flex; align-items: flex-end; min-height: 0; }
  .wk small { font-size: var(--t-2xs); color: var(--muted); text-align: center; white-space: nowrap; overflow: hidden; }
  .wk.now small { color: var(--gold); }
  .tried { position: relative; width: 100%; display: flex; align-items: flex-end; border-radius: 3px; background: color-mix(in srgb, var(--text) 9%, transparent); overflow: hidden; }
  .hit { display: block; width: 100%; background: linear-gradient(0deg, color-mix(in srgb, var(--good) 55%, transparent), var(--good)); }
  .wk.now .tried { outline: 1px solid var(--gold-dim); outline-offset: 1px; }
  .pillars { display: flex; flex-direction: column; }
  /* As linhas dividem a altura do cartão (a coluna da esquerda decide quanto é). */
  .pillars .list { flex: 1; display: grid; grid-auto-rows: minmax(min-content, 1fr); }
  .pillar { display: grid; grid-template-columns: minmax(0, 1fr) 72px 64px; gap: 10px; align-items: center; padding: 5px 0; border-top: 1px solid var(--line); }
  .pillar:first-child { border-top: none; padding-top: 0; }
  .name { display: grid; min-width: 0; }
  .name b { font-size: var(--t-sm); font-weight: 600; display: flex; align-items: center; gap: 6px; }
  .name > span { font-size: var(--t-2xs); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dot { width: 6px; height: 6px; border-radius: 50%; background: var(--gold); box-shadow: 0 0 6px var(--gold); }
  .val { display: grid; justify-items: end; }
  .val b { font-size: var(--t-base); line-height: 1.2; white-space: nowrap; }
  .val span { font-size: var(--t-2xs); white-space: nowrap; }
  .filters { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .filters select { flex: none; max-width: 60%; }
  .filters .small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: calc(8px * var(--gap)); }
  .ach { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 10px; align-items: center; padding: 10px 12px; position: relative; }
  .ach.fresh { border-color: var(--gold-dim); box-shadow: var(--shadow), inset 0 0 0 1px color-mix(in srgb, var(--gold) 25%, transparent); }
  .ach.locked .title { color: var(--muted); }
  .body { display: grid; gap: 3px; min-width: 0; }
  .title { font-size: var(--t-sm); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .desc { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .live { font-size: var(--t-xs); color: var(--ally); flex: none; cursor: help; }
  .bar { height: 5px; border-radius: 3px; background: color-mix(in srgb, var(--text) 10%, transparent); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: 3px; background: linear-gradient(90deg, color-mix(in srgb, var(--c) 55%, transparent), var(--c)); box-shadow: 0 0 6px color-mix(in srgb, var(--c) 45%, transparent); }
  .records { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); grid-auto-rows: minmax(150px, 1fr); gap: calc(10px * var(--gap)); }
  .rec { position: relative; isolation: isolate; overflow: hidden; display: flex; flex-direction: column; gap: 6px; padding: 12px 14px; min-width: 0;
    border-color: var(--gold-dim);
    background-image: radial-gradient(120% 70% at 0% 0%, color-mix(in srgb, var(--gold) 16%, transparent), transparent 60%), var(--panel-image); }
  .rec.hero { grid-column: span 2; grid-row: span 2; padding: 18px 22px; gap: 10px; }
  /* Menos de 5 recordes: uma fileira só, todos do mesmo tamanho, ocupando a tela. */
  .records.few { grid-template-columns: repeat(var(--n), minmax(0, 1fr)); grid-auto-rows: minmax(150px, 1fr); }
  .records.few .num { font-size: calc(var(--t-3xl) * 1.5); }
  .art { position: absolute; z-index: -1; inset: 0; background: 60% 20% / cover no-repeat; opacity: 0.22; mask-image: linear-gradient(180deg, #000 10%, transparent 85%); }
  .hero .art { opacity: 0.42; inset-inline-start: 25%; mask-image: linear-gradient(90deg, transparent, #000 45%), linear-gradient(180deg, #000 40%, transparent 95%); mask-composite: intersect; }
  :global([dir="rtl"]) .hero .art { mask-image: linear-gradient(270deg, transparent, #000 45%), linear-gradient(180deg, #000 40%, transparent 95%); }
  .rtop { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  .rtop .lc-label { color: var(--gold); }
  .cup { width: 18px; height: 18px; fill: none; stroke: var(--gold); stroke-width: 1.6; stroke-linejoin: round; stroke-linecap: round; filter: drop-shadow(0 0 6px color-mix(in srgb, var(--gold) 60%, transparent)); }
  .hero .cup { width: 30px; height: 30px; }
  .big { display: grid; gap: 2px; margin-top: auto; min-width: 0; }
  .num { font-size: var(--t-3xl); font-weight: 800; line-height: 1; letter-spacing: -0.01em; white-space: nowrap;
    background: linear-gradient(180deg, var(--text) 30%, var(--gold)); -webkit-background-clip: text; background-clip: text; color: transparent;
    filter: drop-shadow(0 0 10px color-mix(in srgb, var(--gold) 35%, transparent)); }
  .hero .num { font-size: calc(var(--t-3xl) * 2); }
  .metric { font-size: var(--t-sm); font-weight: 600; line-height: 1.25; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .hero .metric { font-size: var(--t-xl); }
  .gain { font-size: var(--t-xs); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .gain b { color: var(--good); }
  .hero .gain { font-size: var(--t-base); }
  .who { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .who img { width: 20px; height: 20px; border-radius: 50%; border: 1px solid var(--gold-dim); }
  .hero .who img { width: 28px; height: 28px; }
  .who span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* Um brilho que passa uma vez no recorde em destaque. */
  .hero::after { content: ""; position: absolute; inset: 0; z-index: -1; pointer-events: none; background: linear-gradient(105deg, transparent 35%, color-mix(in srgb, var(--gold) 18%, transparent) 50%, transparent 65%);
    transform: translateX(-100%); animation: sheen 1.6s 0.2s ease-out forwards; }
  @keyframes sheen { to { transform: translateX(100%); } }
  @media (prefers-reduced-motion: reduce) { .hero::after { animation: none; display: none; } }
  .empty { padding: 60px 24px; text-align: center; }
  @media (max-width: 640px) {
    .progress { overflow-y: auto; height: auto; min-height: 100vh; }
    .cols { grid-template-columns: minmax(0, 1fr); }
    .records { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .rec.hero { grid-row: span 1; }
    .tabs > button { padding-inline: 12px; }
    main { overflow: visible; }
  }
</style>
