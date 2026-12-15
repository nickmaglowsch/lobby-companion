<script lang="ts">
  // Escolha da build: cada opção é um núcleo (`builtBootSet3`), pelo estilo, e a última é o build
  // contra um inimigo (seletor como o do elo na tela da partida: os inimigos visíveis primeiro,
  // depois todos os campeões). O conjunto de itens, o lembrete do overlay e as posições na janela
  // seguem a escolhida; sem escolha, vale o núcleo mais jogado do build geral.
  import type { CoreSet } from "$lib/buildRules";
  import { laneName, pct, t } from "$lib/i18n/index.svelte";
  import { championIcon } from "$lib/icons";
  import { app } from "$lib/app.svelte";
  import { matchupWpa, pp, scoreText } from "$lib/metric";
  import { vsOptions } from "$lib/vs";

  /** `bare`: só os botões, sem rótulo nem o número (WR ou WPA, pela métrica) (a linha em volta põe o rótulo, layout em grade). */
  let { bare = false }: { bare?: boolean } = $props();

  // O <select> invisível fica sobre o botão do inimigo, onde quer que ele caia (a fileira quebra
  // em colunas estreitas).
  let face = $state<HTMLButtonElement>();
  let box = $state({ left: 0, top: 0, width: 0, height: 0 });
  $effect(() => {
    const f = face;
    if (!f) return;
    const ro = new ResizeObserver(() => (box = { left: f.offsetLeft, top: f.offsetTop, width: f.offsetWidth, height: f.offsetHeight }));
    ro.observe(f);
    if (f.parentElement) ro.observe(f.parentElement);
    return () => ro.disconnect();
  });
  const b = $derived(app.build);
  const vsId = $derived(app.snap?.vsChampionId || null);
  const options = $derived(vsOptions(app.snap?.enemyPicks ?? [], app.champions, app.snap?.championId));
  // Com o build do confronto em tela: o WPA dele (a chance contra o inimigo, amostra pequena conta
  // menos, menos o seu WR geral) ou o WR, pela métrica, como os núcleos ao lado.
  const vs = $derived(b?.vs && b.vs.championId === vsId ? b.vs : null);
  const vsScore = $derived(b && vs ? scoreText(app.metric, b.wr, matchupWpa(vs.usualWr, b.wr, b.n)) : "");
  const vsTip = $derived(
    b && vs
      ? `${t("vsPicker.buildVs", { name: app.champName(vs.championId) })} (${laneName(vs.lane)}) · WPA ${t("metric.pointsPp", { value: pp(matchupWpa(vs.usualWr, b.wr, b.n)) })} · WR ${pct(b.wr)} ${t("vsPicker.vsRest", { base: pct(vs.usualWr), count: b.n })}\n${t("vsPicker.wpaTip")}`
      : t("vsPicker.hint"),
  );
  // Um núcleo só aparece escolhido sem confronto (com ele, quem vale é o build contra o inimigo).
  const isOn = (c: CoreSet) => !vsId && c.combo.ids.join() === app.core?.combo.ids.join();
  const tip = (c: CoreSet) =>
    `${c.ids.map((id) => app.assets?.items[id]?.name ?? id).join(" › ")} · PR ${pct(c.combo.pr)} · ${t("common.games", { count: c.combo.n })}\n${t("coreChoice.tip")}`;
</script>

{#if app.buildOptions.length > 1 || app.canVs}
  <div class="pick">
    {#if !bare}<span class="lc-label">{t("coreChoice.label")}</span>{/if}
    <div class="lc-seg" role="group" aria-label={t("coreChoice.label")}>
      {#each app.buildOptions as c (c.combo.ids.join())}
        <button aria-pressed={isOn(c)} title={tip(c)} onclick={() => app.chooseCore(c)}>
          {app.buildOptions.length > 1 ? app.coreName(c) : t("vsPicker.generalShort")}{#if !bare}&nbsp;<span class="score">{app.coreText(c.combo)}</span>{/if}
        </button>
      {:else}
        {#if app.canVs}<button aria-pressed={!vsId} title={t("vsPicker.backToGeneral")} onclick={() => app.chooseVs(null)}>{t("vsPicker.generalShort")}</button>{/if}
      {/each}
      {#if app.canVs}
        <!-- O botão é só a cara (pega o estilo do tema); quem recebe o clique é o <select> transparente por cima. -->
        <button class="face" class:on={!!vsId} aria-hidden="true" tabindex="-1" bind:this={face}>
          {#if vsId}<img src={championIcon(vsId)} alt="" /><span class="name">{app.champName(vsId)}</span>{#if !bare && vsScore}&nbsp;<span class="score">{vsScore}</span>{/if}{:else}{t("vsPicker.enemy")}{/if}<i>▾</i>
        </button>
        <select aria-label={t("vsPicker.chooseLabel")} title={vsTip} value={vsId ?? ""} style:left="{box.left}px" style:top="{box.top}px" style:width="{box.width}px" style:height="{box.height}px" disabled={!app.assets}
          onchange={(e) => app.chooseVs(Number(e.currentTarget.value) || null)}>
          <option value="" disabled={!vsId}>{vsId ? t("vsPicker.backToGeneral") : t("vsPicker.chooseLabel")}</option>
          <optgroup label={t("vsPicker.groupVisible")}>
            {#each options.enemies as c (c.id)}<option value={c.id}>{c.name}</option>{:else}<option disabled>{t("vsPicker.noEnemy")}</option>{/each}
          </optgroup>
          <optgroup label={t("vsPicker.groupAll")}>
            {#each options.rest as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
          </optgroup>
        </select>
      {/if}
    </div>
  </div>
{/if}

<style>
  .pick { display: flex; align-items: center; gap: 8px; min-width: 0; padding: 4px 0; }
  .lc-seg { min-width: 0; }
  .score { font-weight: 400; color: var(--muted); font-variant-numeric: tabular-nums; }
  /* O inimigo: um botão do .lc-seg com o <select> por cima, como o elo na tela da partida. */
  .lc-seg { position: relative; }
  .face { display: flex; align-items: center; justify-content: center; gap: 6px; min-width: 0; max-width: 100%; }
  .face img { width: 16px; height: 16px; border-radius: 50%; flex: none; }
  .face .name { overflow: hidden; text-overflow: ellipsis; }
  .face i { font-style: normal; font-size: var(--t-2xs); opacity: 0.7; }
  select { position: absolute; opacity: 0; padding: 0; cursor: pointer; font-size: var(--t-xs); }
  .lc-seg:has(select:hover) .face:not(.on) { color: var(--text); }
  .lc-seg:has(select:focus-visible) .face { outline: 2px solid var(--gold); outline-offset: 1px; }
  option, optgroup { color: var(--text); background: var(--bg); }
</style>
