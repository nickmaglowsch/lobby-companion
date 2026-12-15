<script lang="ts">
  // Placar dos dois times, com o que o cliente mostra no fim da partida, a colocação (MVP a 10º, pela
  // conta do app) e, ao abrir, nome, elo e hábitos de cada jogador (`postgame.rs`; quem o jogo
  // escondia ou tem perfil fechado fica só com o campeão). O nome abre o OP.GG com o clique.
  import { api } from "$lib/api";
  import { championIcon, icon } from "$lib/icons";
  import type { MatchPlayer, Review, ReviewRow } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { fixed, num, pct, t } from "$lib/i18n/index.svelte";
  import ObjIcon from "./ObjIcon.svelte";
  import { compact, kda, placing, rankName, statName } from "./profile";

  let { r }: { r: Review } = $props();

  const place = $derived(placing(r));
  let players = $state<MatchPlayer[] | null>(null);
  /** Já chegaram elo e hábitos (antes, só os nomes). */
  let full = $state(false);
  let failed = $state(false);
  // Só a troca de partida busca de novo: a análise recarregada (PDL, elo da comparação) não apaga os
  // jogadores da tela.
  const matchId = $derived(r.id);
  $effect(() => {
    const id = matchId;
    players = null;
    full = false;
    failed = false;
    // Os nomes primeiro (segundos); o elo e o histórico, que o cliente demora a dar, depois.
    api.matchPlayers(id, true).then((p) => matchId === id && !full && (players = p)).catch(() => {});
    api
      .matchPlayers(id)
      .then((p) => matchId === id && ((players = p), (full = true)))
      .catch(() => matchId === id && (failed = true));
  });
  const who = (x: ReviewRow) => players?.find((p) => p.ally === x.ally && p.champion === x.champion) ?? null;
  /** Elo, WR (da solo quando o cliente dá as derrotas; senão das partidas recentes) e as marcas. */
  function about(p: MatchPlayer | null): { text: string; tip: string; tags: string[] } {
    const s = p?.scout;
    if (!s) return { text: full || failed || (players && !p?.name) ? "" : "…", tip: "", tags: [] };
    const elo = s.solo ? rankName(s.solo) : t("home.unranked");
    const round = (x: number) => `${Math.round(x)}%`;
    let wr = "";
    let tip = elo;
    if (s.solo && s.solo.losses > 0) {
      const x = (s.solo.wins / (s.solo.wins + s.solo.losses)) * 100;
      wr = round(x);
      tip += ` · ${pct(x)} · ${t("home.record", { wins: s.solo.wins, losses: s.solo.losses })}`;
    } else if (s.recent >= 5) {
      const x = (s.recentWins / s.recent) * 100;
      wr = round(x);
      tip += ` · ${t("scoreboard.recent", { wr: pct(x), n: s.recent })}`;
    }
    const tags = [s.habit === "main" ? t("scout.main") : s.habit === "new" ? t("scout.new") : "", s.offRole ? t("scout.off") : ""].filter(Boolean);
    return { text: [elo, wr].filter(Boolean).join(" · "), tip, tags };
  }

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
      {@const p = who(x)}
      {@const info = about(p)}
      <div class="row" class:me={x.me}>
        <span class="place" class:mvp={place.get(x) === 1} title={t("scoreboard.rankTip")}>{place.get(x) === 1 ? "MVP" : place.get(x)}</span>
        <span class="champ" title={app.champName(x.champion)}><img src={championIcon(x.champion)} alt={app.champName(x.champion)} /><i>{x.level}</i></span>
        <span class="kit">{#each kit(x) as k, i (i)}{#if k}<img class:rune={i % 2 === 1} src={icon(k.icon)} alt={k.name} title={k.name} />{:else}<i></i>{/if}{/each}</span>
        <span class="who">
          <span class="line">
            {#if p?.name && p.opgg}<button class="link nm" title={t("team.opgg", { name: p.name })} onclick={() => api.openUrl(p.opgg!)}>{p.name.split("#")[0]}</button>
            {:else if p?.name}<span class="nm" title={p.name}>{p.name.split("#")[0]}</span>
            {:else}<span class="nm">{app.champName(x.champion)}</span>{/if}
            {#each info.tags as tag (tag)}<em>{tag}</em>{/each}
          </span>
          {#if info.text}<small class="info" title={info.tip}>{info.text}</small>{/if}
        </span>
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
  header { display: flex; align-items: center; gap: 18px; padding: 4px 12px; font-size: var(--t-xs); color: var(--muted); background: var(--panel-2); font-variant-numeric: tabular-nums; }
  .side { color: var(--c); min-width: 92px; }
  .objs { display: flex; gap: 10px; margin-inline: auto; }
  .objs span { white-space: nowrap; }
  .row { display: grid; grid-template-columns: 30px 32px 32px minmax(70px, 1fr) 152px 74px 64px 78px; gap: 8px; align-items: center; padding: 4px 12px; border-top: 1px solid var(--line); font-size: var(--t-sm); line-height: 1.2; }
  .row.me { background: color-mix(in srgb, var(--gold) 9%, transparent); box-shadow: inset 3px 0 0 var(--gold); }
  .me .nm { color: var(--gold); }
  .champ { position: relative; width: 30px; height: 30px; }
  .champ img { width: 100%; height: 100%; box-sizing: border-box; border-radius: 50%; border: 2px solid var(--c); display: block; }
  .champ i { position: absolute; bottom: -2px; inset-inline-end: -4px; padding: 0 4px; border-radius: 6px; background: var(--bg); color: var(--text); font: 600 var(--t-2xs)/1.3 var(--font); }
  .kit { display: grid; grid-template-columns: 15px 15px; gap: 1px; }
  .kit img, .kit i { width: 15px; height: 15px; border-radius: 3px; background: var(--panel-2); display: block; }
  .kit img.rune { background: none; }
  .nm { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; display: block; max-width: 100%; text-align: start; padding: 0; font-size: inherit; }
  button.nm { color: var(--text); }
  button.nm:hover { color: var(--gold); text-decoration: underline; }
  .who { display: grid; min-width: 0; gap: 1px; }
  .info { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .line { display: flex; align-items: center; gap: 4px; min-width: 0; }
  .line em { flex: none; font: 600 var(--t-2xs)/1.4 var(--font); font-style: normal; padding: 0 4px; border-radius: var(--r-pill); background: var(--panel-2); color: var(--muted); }
  .place { justify-self: center; min-width: 22px; text-align: center; font: 700 var(--t-2xs)/1.6 var(--font); color: var(--muted); border-radius: var(--r-pill); background: var(--panel-2); font-variant-numeric: tabular-nums; }
  .place.mvp { color: var(--on-accent); background: var(--gold); padding: 0 4px; }
  .items { display: flex; gap: 2px; }
  .items img, .items i { width: 20px; height: 20px; border-radius: var(--r-icon); background: var(--panel-2); display: block; }
  .two, .dmg { display: grid; justify-items: center; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .two b, .dmg b { font-weight: 600; }
  small { color: var(--muted); font-size: var(--t-2xs); }
  .wide { display: none; }
  .dmg { justify-items: stretch; text-align: end; gap: 4px; }
  .track { height: 4px; background: var(--panel-2); border-radius: 2px; }
  .track i { display: block; height: 100%; background: var(--c); border-radius: 2px; }
  @media (min-width: 860px) {
    .wide { display: grid; }
    .row { grid-template-columns: 30px 32px 32px minmax(90px, 1fr) 166px 80px 70px 56px 44px 90px; }
    .aram .row { grid-template-columns: 30px 32px 32px minmax(90px, 1fr) 166px 80px 70px 56px 90px; }
    .items img, .items i { width: 22px; height: 22px; }
  }
  @media (max-width: 640px) {
    header { gap: 10px; flex-wrap: wrap; }
    .row { grid-template-columns: 30px 32px 32px minmax(0, 1fr) 66px 56px; gap: 8px; }
    .items, .dmg { display: none; }
  }
</style>
