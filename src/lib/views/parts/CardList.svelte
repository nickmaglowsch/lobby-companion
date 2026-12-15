<script lang="ts">
  // Cartas (augments) do ARAM: Desordem para o campeão em tela, por raridade, da melhor para a pior.
  // Sem win rate: a Riot não permite para augments. `compact` = as melhores de
  // cada raridade numa linha (os ícones do jogo se repetem muito: sem o nome não dizem nada).
  import { api } from "$lib/api";
  import { pct, t } from "$lib/i18n/index.svelte";
  import { icon } from "$lib/icons";
  import { BUILD_STYLES, type Augment, type BuildStyle, type Cards } from "$lib/types";
  import { app } from "$lib/app.svelte";

  let { compact = false }: { compact?: boolean } = $props();
  const advice = $derived(app.snap?.cards ?? null);
  const cards = $derived(advice?.cards ?? null);
  const groups = (c: Cards) => [["prismatic", c.prismatic], ["gold", c.gold], ["silver", c.silver]] as const;
  const TAG = { strong: "cards.tagStrong", combo: "cards.tagCombo", build: "cards.tagBuild", class: "cards.tagClass", popular: "cards.tagPopular" } as const;
  const MARK = { strong: "★", combo: "◆", build: "●", class: "▲", popular: "" } as const;
  const tip = (a: Augment) => `${a.name}\n${t(a.off ? "cards.offBuild" : TAG[a.tag])} · ${t("cards.pickRate", { pr: pct(a.pickRate) })}`;
  // "Evite": o porquê é da base (combo de uma carta só marcado como armadilha para o campeão).
  const avoidTip = (a: Augment) => `${a.name}\n${t("cards.avoidTip", { champ: advice ? app.champName(advice.championId) : "" })}`;
</script>

{#snippet pic(a: Augment)}
  {#if a.icon}<img src={icon(a.icon)} alt="" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = "hidden")} />{:else}<span class="noimg" aria-hidden="true">◆</span>{/if}
{/snippet}

{#if !advice}
  <p class="muted small">{t("cards.none")}</p>
{:else if advice.loading}
  <p class="muted small">{t("common.calculating")}</p>
{:else if !cards}
  <p class="muted small">{advice.note ?? "—"}</p>
{:else if compact}
  {#each groups(cards) as [rarity, list] (rarity)}
    <div class="strip {rarity}" data-ui="augments" title={t(`cards.${rarity}`)}>
      {#each list.slice(0, 3) as a (a.name)}<span class="s" title={tip(a)}>{#if MARK[a.tag]}<i class={a.tag}>{MARK[a.tag]}</i>{/if}{a.name}</span>{/each}
    </div>
  {/each}
{:else}
  <label class="style small">{t("cards.build")}
    <select value={advice.choice ?? ""} onchange={(e) => api.setCardStyle((e.currentTarget.value || null) as BuildStyle | null)}>
      <option value="">{t("cards.styleAuto")}{cards.byBuild && cards.style && !advice.choice ? ` (${t(`cards.style.${cards.style}`)})` : ""}</option>
      {#each BUILD_STYLES as s (s)}<option value={s}>{t(`cards.style.${s}`)}</option>{/each}
    </select>
    <span class="muted">{t("cards.buildHint")}</span>
  </label>
  <div class="cols" data-ui="augments">
    {#each groups(cards) as [rarity, list] (rarity)}
      <section class={rarity}>
        <h3>{t(`cards.${rarity}`)}</h3>
        {#each list as a (a.name)}
          <div class="card" class:strong={a.tag === "strong"} class:off={a.off} title={tip(a)}>
            {@render pic(a)}
            <span class="nm">{a.name}</span>
            {#if MARK[a.tag]}<i class={a.tag}>{MARK[a.tag]}</i>{/if}
          </div>
        {/each}
      </section>
    {/each}
  </div>
  <p class="legend muted small">
    <span><i class="strong">★</i> {t("cards.tagStrong")}</span>
    <span><i class="combo">◆</i> {t("cards.tagCombo")}</span>
    <span>{#if cards.byBuild}<i class="build">●</i> {t("cards.tagBuild")}{:else}<i class="class">▲</i> {t("cards.tagClass")}{/if}</span>
  </p>
  <div class="extra">
    {#if cards.combos.length}
      <div>
        <h3>{t("cards.combos")}</h3>
        {#each cards.combos as c, i (i)}
          <div class="combo-line" class:strong={c.strong}>
            {#if c.strong}<i class="strong" title={t("cards.tagStrong")}>★</i>{/if}
            {#each c.cards as a, j (j)}{#if j}<span class="muted">+</span>{/if}<span class="piece {a.rarity}" title={tip(a)}>{@render pic(a)}{a.name}</span>{/each}
          </div>
        {/each}
      </div>
    {/if}
    {#if cards.avoid.length}
      <div>
        <h3 class="down">{t("cards.avoid")}</h3>
        {#each cards.avoid as a (a.name)}<div class="combo-line"><span class="piece {a.rarity}" title={avoidTip(a)}>{@render pic(a)}{a.name}</span></div>{/each}
      </div>
    {/if}
  </div>
  <p class="muted small foot">{t("cards.explain")}
    <button class="link credit" data-lc-safe onclick={() => api.openUrl("https://arammayhem.com/")}>{t("cards.source", { patch: cards.patch, date: cards.date })} ↗</button>
  </p>
{/if}

<style>
  p { margin: 0; }
  .small { font-size: var(--t-xs); }
  .prismatic { --r: var(--prismatic); }
  .gold { --r: var(--card-gold); }
  .silver { --r: var(--card-silver); }
  .cols { display: grid; grid-template-columns: repeat(3, 1fr); gap: 10px; }
  section { min-width: 0; }
  h3 { margin: 0 0 4px; font-size: var(--t-sm); color: var(--r, var(--gold)); }
  h3.down { color: var(--bad); }
  .card { display: grid; grid-template-columns: 30px 1fr auto; gap: 6px; align-items: center; min-height: 34px; margin-bottom: 4px; padding: 1px 6px 1px 2px; background: var(--panel); border: var(--bw) solid var(--card-border); border-inline-start: 2px solid var(--r); border-radius: var(--r-sm); font-size: var(--t-sm); background-image: var(--panel-image); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  .card.strong { border-color: var(--r); }
  .card.off { opacity: 0.5; }
  .style { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; margin-bottom: 8px; }
  .style select { font-size: var(--t-xs); padding: 1px 4px; color: var(--gold); }
  .nm { overflow: hidden; line-height: 1.3; max-height: 2.6em; }
  img { width: 30px; height: 30px; }
  .noimg { width: 30px; text-align: center; color: var(--r); }
  i { font-style: normal; font-size: var(--t-xs); }
  i.strong { color: var(--gold); }
  i.combo { color: var(--good); }
  i.build { color: var(--build); }
  i.class { color: var(--ally); }
  .legend { display: flex; gap: 12px; flex-wrap: wrap; margin: 2px 0 8px; }
  .extra { display: flex; gap: 24px; flex-wrap: wrap; }
  .combo-line { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; font-size: var(--t-sm); margin-bottom: 2px; }
  .piece { display: inline-flex; gap: 4px; align-items: center; color: var(--r); }
  .piece img, .piece .noimg { width: 20px; height: 20px; }
  .foot { margin-top: 8px; }
  .link { font-size: var(--t-xs); padding: 0 2px; }
  /* Crédito obrigatório (CC BY, `data-lc-safe`; o que se herda é fixado em `+page.svelte`): cor e fonte
     fixas, sem `var()` do tema. O cinza serve em tema escuro e claro. */
  .link.credit { font: 400 max(11px, var(--t-xs)) / 1.4 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif; color: #898d94; pointer-events: auto; }
  .strip { display: flex; flex-wrap: wrap; gap: 0 10px; padding-inline-start: 6px; margin-bottom: 4px; border-inline-start: 2px solid var(--r); font-size: var(--t-sm); line-height: 1.4; }
  .s i { margin-inline-end: 4px; font-size: var(--t-2xs); }
</style>
