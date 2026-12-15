<script lang="ts">
  // Páginas de runas próprias (OTP, várias por campeão): o que a escolhida muda em relação à mais
  // jogada, em pontos de WR (estatística de cada runa naquele lugar da página), e os botões de
  // criar, editar, copiar do cliente e apagar. Copiar só LÊ a página atual do cliente.
  import { runeDiffs, ownRuneSet, type RuneDiff } from "$lib/buildRules";
  import { pts, i18n, t } from "$lib/i18n/index.svelte";
  import { icon } from "$lib/icons";
  import { app } from "$lib/app.svelte";

  /** `compact` = diferenças como ícones (Grade, Por fase); senão uma linha por runa (Abas, Clássico). */
  let { compact = true }: { compact?: boolean } = $props();

  const own = $derived(app.ownPage);
  const b = $derived(app.build);
  const showing = $derived(!!own);
  const diffs = $derived(own && b ? runeDiffs(ownRuneSet(own), b.runesPick, b.runeStats) : []);
  const perk = (id: number) => app.assets?.perks[id];
  const name = (id: number) => perk(id)?.name ?? `#${id}`;
  const champ = $derived(app.champ?.name ?? t("ownRunes.theChampion"));
  const saved = $derived(own ? new Date(own.savedAt * 1000).toLocaleDateString(i18n.tag) : "");
  let confirming = $state(false);

  const tip = (d: RuneDiff) =>
    d.delta === null
      ? t("ownRunes.tipNoData", { mine: name(d.mine), other: name(d.other) })
      : t("ownRunes.tip", { mine: name(d.mine), other: name(d.other), delta: pts(d.delta, 1), count: d.n ?? 0 });

  async function remove() {
    confirming = false;
    if (own) await app.deleteOwnRunes(own.championId, own.id);
  }
</script>

{#if b}
  <div class="own">
    {#if showing}
      {#if !diffs.length}
        <p class="line muted">{t("ownRunes.same")}</p>
      {:else if compact}
        <div class="chips">
          <span class="muted">{t("ownRunes.vsMostPlayed")}</span>
          {#each diffs as d, i (i)}
            <span class="chip" title={tip(d)}>
              <img src={icon(perk(d.mine)?.icon)} alt={name(d.mine)} />
              <b class:up={(d.delta ?? 0) > 0} class:down={(d.delta ?? 0) < 0}>{d.delta === null ? "?" : pts(d.delta, 1)}</b>
            </span>
          {/each}
        </div>
      {:else}
        {#each diffs as d, i (i)}
          <p class="line" title={tip(d)}>
            <img src={icon(perk(d.mine)?.icon)} alt="" /> {name(d.mine)} <span class="muted">{t("ownRunes.insteadOf", { other: name(d.other) })}</span>
            {#if d.delta === null}<span class="muted">{t("ownRunes.noData")}</span>
            {:else}<span class="nw"><b class:up={d.delta > 0} class:down={d.delta < 0}>{t("ownRunes.pts", { delta: pts(d.delta, 1) })}</b> <span class="muted">({t("common.games", { count: d.n ?? 0 })})</span></span>{/if}
          </p>
        {/each}
      {/if}
    {/if}
    <div class="acts">
      {#if confirming}
        <span>{t("ownRunes.confirmDeleteNamed", { page: own?.name ?? "", name: champ })}</span>
        <button class="link bad" onclick={remove}>{t("parts.delete")}</button>
        <button class="link" onclick={() => (confirming = false)}>{t("parts.no")}</button>
      {:else}
        <button class="link" onclick={() => app.openEditor(null)} disabled={app.ownBusy}
          title={t("ownRunes.newTip", { name: champ })}>
          {t("parts.newPage")}
        </button>
        {#if app.snap?.connected}
          <button class="link" onclick={() => app.copyFromClient()} disabled={app.ownBusy}
            title={t("ownRunes.copyTipNew", { name: champ })}>
            {t("parts.copyFromClient")}
          </button>
        {/if}
        {#if own}
          <!-- Editar e apagar viram ícones (com o texto no aria-label): a linha cabe sem quebrar. -->
          <span class="tools">
          <button class="link ico" onclick={() => app.openEditor(own.id)} disabled={app.ownBusy} title={t("ownRunes.editTip", { page: own.name })} aria-label={t("ownRunes.editPage")}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16v4ZM13.5 6.5l4 4" /></svg>
          </button>
          <button class="link ico" onclick={() => (confirming = true)} title="{t('parts.delete')} · {t('ownRunes.savedOn', { date: saved })}" aria-label={t("parts.delete")}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5" /></svg>
          </button>
          </span>
        {/if}
      {/if}
    </div>
    {#if app.ownError}<p class="line bad">{app.ownError}</p>{/if}
  </div>
{/if}

<style>
  .own { display: grid; gap: 4px; font-size: var(--t-xs); }
  .line { margin: 0; display: flex; align-items: center; gap: 4px; flex-wrap: wrap; }
  .line img { width: 16px; height: 16px; border-radius: 50%; }
  .chips { display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .chip { display: inline-flex; align-items: center; gap: 2px; font-variant-numeric: tabular-nums; }
  .chip img { width: 18px; height: 18px; border-radius: 50%; background: var(--panel-2); }
  .acts { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .acts button.link { border: none; background: none; color: var(--gold); padding: 0; font-size: var(--t-xs); cursor: pointer; }
  .acts button.link:disabled { opacity: 0.5; cursor: default; }
  .acts .tools { display: flex; gap: 2px; margin-inline-start: auto; }
  .acts button.ico { display: grid; place-items: center; width: 22px; height: 22px; border-radius: var(--r-sm); color: var(--muted); }
  .acts button.ico:hover:not(:disabled) { color: var(--gold); background: var(--active); }
  .acts svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .acts button.bad, .bad { color: var(--bad); }
  .nw { white-space: nowrap; }
</style>
