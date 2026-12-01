<script lang="ts">
  // Lista de bans em três tamanhos: "strip" (só ícones e pontos), "rows" (linha com nome) e
  // "cards" (cartão com o motivo). O porquê completo fica no tooltip.
  import { championIcon, pct, laneName, type BanPick } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { app } from "$lib/app.svelte";
  import { signed } from "./fmt";
  import { gainText } from "$lib/metric";

  let { list, variant = "rows" }: { list: BanPick[]; variant?: "strip" | "rows" | "cards" } = $props();

  function why(p: BanPick): string {
    if (p.tier) return t("banList.tierWhy", { wr: pct(p.tier.wr), pr: pct(p.tier.pr), br: pct(p.tier.br), count: p.tier.games });
    return p.reasons
      .map((r) =>
        t("banList.reason", { name: app.champName(r.allyChampionId), wr: pct(r.wr), lane: laneName(r.lane), base: pct(r.baseWr), count: r.n }),
      )
      .join("\n");
  }
  function short(p: BanPick): string {
    if (p.tier) return t("banList.tierShort", { wr: pct(p.tier.wr), pr: pct(p.tier.pr) });
    const r = p.reasons[0];
    return r ? t("banList.reasonShort", { name: app.champName(r.allyChampionId), wr: pct(r.wr), n: r.n }) : "";
  }
  const shown = $derived(list.slice(0, 5));
  /** Na sua vez de banir, cada sugestão vira um botão que bane no cliente. */
  const can = $derived(!!app.snap?.canBan);
  const tag = $derived(can ? "button" : "div");
  const act = (p: BanPick) => (can ? `${t("banList.clickToBan", { name: app.champName(p.championId) })}\n` : "");
</script>

{#if variant === "strip"}
  <div class="strip">
    {#each shown as p (p.championId)}
      <svelte:element this={tag} class="s" data-ui="ban-card" class:act={can} class:busy={app.banBusy === p.championId} role={can ? undefined : "listitem"}
        onclick={() => can && app.ban(p.championId)} title="{act(p)}{app.snap?.bans?.metric === 'wr' ? t('banList.gain', { name: app.champName(p.championId), gain: signed(p.gain) }) : `${app.champName(p.championId)} ${gainText('wpa', signed(p.gain))}`}&#10;{why(p)}">
        <img src={championIcon(p.championId)} alt={app.champName(p.championId)} />
        <span class="up">{signed(p.gain)}</span>
      </svelte:element>
    {/each}
  </div>
{:else if variant === "rows"}
  {#each shown as p (p.championId)}
    <svelte:element this={tag} class="row" data-ui="ban-card" class:act={can} class:busy={app.banBusy === p.championId} role={can ? undefined : "listitem"}
      onclick={() => can && app.ban(p.championId)} title="{act(p)}{why(p)}">
      <img src={championIcon(p.championId)} alt="" />
      <span class="nm">{app.champName(p.championId)}</span>
      <span class="up">{signed(p.gain)}</span>
    </svelte:element>
  {/each}
{:else}
  {#each shown as p, i (p.championId)}
    <svelte:element this={tag} class="card" data-ui="ban-card" class:top={i === 0} class:act={can} class:busy={app.banBusy === p.championId} role={can ? undefined : "listitem"}
      onclick={() => can && app.ban(p.championId)} title="{act(p)}{why(p)}">
      <img src={championIcon(p.championId)} alt="" />
      <div>
        <div class="bn">{app.champName(p.championId)} <span class="up">{signed(p.gain)}</span></div>
        <div class="muted small">{short(p)}</div>
      </div>
      {#if can}<span class="ban-tag">{app.banBusy === p.championId ? t("banList.banning") : t("banList.ban")}</span>{/if}
    </svelte:element>
  {/each}
{/if}

<style>
  /* Botão (sua vez de banir) com a mesma cara do item normal. */
  button { font: inherit; color: inherit; text-align: start; background: none; border: none; padding: 0; margin: 0; width: 100%; }
  .act { cursor: pointer; }
  .act:hover img { box-shadow: 0 0 0 2px var(--bad); }
  .busy { opacity: 0.6; }
  .ban-tag { margin-inline-start: auto; font-size: calc(11px * var(--fs)); color: var(--bad); border: 1px solid var(--bad); border-radius: var(--r-sm); padding: 1px 6px; }
  .strip { display: flex; gap: 4px; }
  .s { display: grid; justify-items: center; width: 40px; font-size: calc(11px * var(--fs)); font-variant-numeric: tabular-nums; }
  .s img { width: 38px; height: 38px; border-radius: var(--r-icon); border: var(--ibw) solid var(--bad); }
  .row { display: grid; grid-template-columns: 26px 1fr auto; gap: 6px; align-items: center; padding: 2px 0; font-size: calc(13px * var(--fs)); }
  .row img { width: 26px; height: 26px; border-radius: var(--r-icon); border: var(--ibw) solid var(--bad); }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  button.s { width: 40px; }
  button.card { width: 100%; }
  .card { display: flex; gap: 10px; align-items: center; padding: 6px 8px; margin-bottom: 6px; background: var(--panel); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .card.top { border-color: var(--gold-dim); }
  .card img { width: 42px; height: 42px; border-radius: var(--r-icon); }
  .bn { font-weight: 600; font-size: calc(15px * var(--fs)); }
  .up { color: var(--good); font-variant-numeric: tabular-nums; }
  .small { font-size: calc(11px * var(--fs)); }
</style>
