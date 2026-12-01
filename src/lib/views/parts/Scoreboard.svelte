<script lang="ts">
  // Placar dos dois times: só campeões, com o que o cliente mostra no fim da partida.
  import { championIcon, icon, type Review, type ReviewRow } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { fixed, num, t } from "$lib/i18n/index.svelte";
  import ObjIcon from "./ObjIcon.svelte";
  import { compact, kda, statName } from "./profile";

  let { r }: { r: Review } = $props();

  const sides = $derived([[r.mine, true], [r.theirs, false]] as const);
  const rows = (ally: boolean) => r.rows.filter((x) => x.ally === ally);
  const sum = (ally: boolean, f: (x: ReviewRow) => number) => rows(ally).reduce((a, x) => a + f(x), 0);
  const max = $derived(Math.max(1, ...r.rows.map((x) => x.damage)));
  const OBJECTIVES = ["tower", "grubs", "herald", "dragon", "baron"] as const;
  const FIELD = { tower: "towers", grubs: "grubs", herald: "heralds", dragon: "dragons", baron: "barons" } as const;
  /** Feitiços em cima de runas: dois a dois, como no jogo. */
  const kit = (x: ReviewRow) => [
    app.assets?.spells[x.spells[0]], app.assets?.perks[x.keystone], app.assets?.spells[x.spells[1]], app.assets?.styles.find((s) => s.id === x.subStyle),
  ];
</script>

{#each sides as [side, ally] (ally)}
  <section class="team {ally ? 'ally' : 'enemy'}" class:aram={!r.rift} data-ui="match-team">
    <header>
      <b class="side">{t(ally ? "review.ally" : "review.enemy")}</b>
      <span dir="ltr">{side.kills} / {sum(ally, (x) => x.deaths)} / {sum(ally, (x) => x.assists)}</span>
      {#if r.rift}<span class="objs">{#each OBJECTIVES as o (o)}<span title={t(`objective.${o}`)}><ObjIcon kind={o} /> {side[FIELD[o]]}</span>{/each}</span>{/if}
      <span class="gold">{compact(side.gold)} {t("stat.goldShort")}</span>
      <span class="total">{compact(sum(ally, (x) => x.damage))} {t("stat.damageShort")}</span>
    </header>
    {#each rows(ally) as x (x.champion)}
      <div class="row" class:me={x.me}>
        <span class="champ"><img src={championIcon(x.champion)} alt="" /><i>{x.level}</i></span>
        <span class="kit">{#each kit(x) as k, i (i)}{#if k}<img class:rune={i % 2 === 1} src={icon(k.icon)} alt={k.name} title={k.name} />{:else}<i></i>{/if}{/each}</span>
        <span class="nm">{app.champName(x.champion)}</span>
        <span class="items">{#each x.items as id, i (i)}{#if id && app.assets?.items[id]}<img src={icon(app.assets.items[id].icon)} alt={app.assets.items[id].name} title={app.assets.items[id].name} />{:else}<i></i>{/if}{/each}</span>
        <span class="two"><b dir="ltr">{x.kills} / {x.deaths} / {x.assists}</b><small>{kda(x.kills, x.deaths, x.assists)} KDA</small></span>
        <span class="two"><b>{num(x.cs)} CS</b><small>{t("home.kp", { n: Math.round(x.kp * 100) })}</small></span>
        <span class="two wide"><b>{compact(x.gold)}</b><small>{fixed(x.gold / Math.max(1, r.duration / 60), 0)}/min</small></span>
        {#if r.rift}<span class="two wide" title={statName("visionTotal")}><b>{x.vision}</b><small>{t("stat.visionShort")}</small></span>{/if}
        <span class="dmg" title="{statName('damageTotal')}: {num(x.damage)}"><b>{num(x.damage)}</b><span class="track"><i style="width: {(x.damage / max) * 100}%"></i></span></span>
      </div>
    {/each}
  </section>
{/each}

<style>
  .team { background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); box-shadow: var(--shadow); overflow: hidden; --c: var(--enemy); }
  .team.ally { --c: var(--ally); }
  header { display: flex; align-items: center; gap: 18px; padding: 5px 12px; font-size: calc(11px * var(--fs)); color: var(--muted); background: var(--panel-2); font-variant-numeric: tabular-nums; }
  .side { color: var(--c); min-width: 92px; }
  .objs { display: flex; gap: 10px; margin-inline: auto; }
  .objs span { white-space: nowrap; }
  .row { display: grid; grid-template-columns: 32px 32px minmax(70px, 1fr) 152px 74px 64px 78px; gap: 9px; align-items: center; padding: 3px 12px; border-top: 1px solid var(--line); font-size: calc(12px * var(--fs)); line-height: 1.2; }
  .row.me { background: color-mix(in srgb, var(--gold) 9%, transparent); box-shadow: inset 3px 0 0 var(--gold); }
  .me .nm { color: var(--gold); }
  .champ { position: relative; width: 30px; height: 30px; }
  .champ img { width: 100%; height: 100%; box-sizing: border-box; border-radius: 50%; border: 2px solid var(--c); display: block; }
  .champ i { position: absolute; bottom: -2px; inset-inline-end: -4px; padding: 0 3px; border-radius: 6px; background: var(--bg); color: var(--text); font: 600 calc(9px * var(--fs))/1.3 var(--font); }
  .kit { display: grid; grid-template-columns: 15px 15px; gap: 1px; }
  .kit img, .kit i { width: 15px; height: 15px; border-radius: 3px; background: var(--panel-2); display: block; }
  .kit img.rune { background: none; }
  .nm { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .items { display: flex; gap: 2px; }
  .items img, .items i { width: 20px; height: 20px; border-radius: var(--r-icon); background: var(--panel-2); display: block; }
  .two, .dmg { display: grid; justify-items: center; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .two b, .dmg b { font-weight: 600; }
  small { color: var(--muted); font-size: calc(10px * var(--fs)); }
  .wide { display: none; }
  .dmg { justify-items: stretch; text-align: end; gap: 3px; }
  .track { height: 4px; background: var(--panel-2); border-radius: 2px; }
  .track i { display: block; height: 100%; background: var(--c); border-radius: 2px; }
  @media (min-width: 860px) {
    .wide { display: grid; }
    .row { grid-template-columns: 32px 32px minmax(90px, 1fr) 166px 80px 70px 56px 44px 90px; }
    .aram .row { grid-template-columns: 32px 32px minmax(90px, 1fr) 166px 80px 70px 56px 90px; }
    .items img, .items i { width: 22px; height: 22px; }
  }
  @media (max-width: 640px) {
    header { gap: 10px; flex-wrap: wrap; }
    .row { grid-template-columns: 32px 32px minmax(0, 1fr) 66px 56px; gap: 7px; }
    .items, .dmg { display: none; }
  }
</style>
