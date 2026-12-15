<script lang="ts">
  // Os dois times ao lado da build. Na seleção, só os campeões (a Riot esconde os nomes e o app nunca
  // os lê); com a partida começando, o backend (`lineup.rs`) manda o Riot ID de quem o jogo mostra, e
  // o nome abre o perfil no OP.GG no navegador. Nada aqui é buscado: o link só abre com o clique.
  import { api } from "$lib/api";
  import { championIcon } from "$lib/icons";
  import type { LineupMember } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { knownRule, ruleText } from "./focus";

  const snap = $derived(app.snap);
  const lineup = $derived(snap?.lineup ?? null);
  const draft = (ids: number[], mine = 0): LineupMember[] =>
    ids.filter((id) => id > 0).map((id) => ({ championId: id, lane: null, me: id === mine, name: null, opgg: null }));
  const sides = $derived<[string, LineupMember[], number, "ally" | "enemy"][]>([
    [t("review.ally"), lineup?.allies ?? draft(snap?.allyPicks ?? [], snap?.myChampion), lineup?.hiddenAllies ?? 0, "ally"],
    [t("review.enemy"), lineup?.enemies ?? draft(snap?.enemyPicks ?? []), lineup?.hiddenEnemies ?? 0, "enemy"],
  ]);
  /** A regra desta partida (a ativa, a mesma da seleção), na tela de carregamento e durante a partida. */
  const rule = $derived(knownRule(snap?.liveRule));
  const any = $derived(sides.some(([, list, hidden]) => list.length || hidden));
  /** Só o nome, sem a tag (o Riot ID inteiro fica na dica). */
  const short = (name: string) => name.split("#")[0] || name;
</script>

{#if rule}
  <div class="live-rule" data-ui="live-rule" title={ruleText(rule)}>
    <span class="key">{t("team.rule")}</span>
    <p>{ruleText(rule)}</p>
  </div>
{/if}
{#if any}
  <div class="team" class:game={!!lineup} data-ui="team-list">
    {#each sides as [label, list, hidden, side] (side)}
      <div class="side {side}">
        <span class="lbl">{label}</span>
        <div class="list">
          {#each list as m, i (i)}
            <div class="row" class:me={m.me}>
              <img src={championIcon(m.championId)} alt={app.champName(m.championId)} title={app.champName(m.championId)} />
              {#if lineup}
                {#if m.name && m.opgg}
                  <button class="link name" title={t("team.opgg", { name: m.name })} onclick={() => api.openUrl(m.opgg!)}>{short(m.name)}</button>
                {:else if m.name}
                  <span class="name" title={m.name}>{short(m.name)}</span>
                {:else}
                  <span class="name muted">{app.champName(m.championId)}</span>
                {/if}
              {/if}
            </div>
          {/each}
        </div>
        {#if hidden}<span class="muted hidden">{t("scout.hidden", { n: hidden })}</span>{/if}
      </div>
    {/each}
    {#if !lineup && snap?.inChampSelect}<p class="muted hint">{t("team.inGame")}</p>{/if}
  </div>
{/if}

<style>
  .team { display: grid; grid-template-columns: 1fr 1fr; gap: 6px 10px; min-width: 0; }
  .side { display: grid; gap: 4px; align-content: start; min-width: 0; }
  .lbl { font-size: var(--t-xs); color: var(--muted); }
  .ally .lbl { color: var(--ally); }
  .enemy .lbl { color: var(--enemy); }
  .list { display: flex; flex-wrap: wrap; gap: 4px; }
  .game .list { display: grid; gap: 1px; }
  .row { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .row img { width: 22px; height: 22px; border-radius: var(--r-icon); flex: none; }
  .row.me img { box-shadow: 0 0 0 1px var(--gold); }
  .game .row img { width: 18px; height: 18px; }
  .name { font-size: var(--t-xs); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: start; padding: 0; }
  .row.me .name { color: var(--gold); }
  .hidden, .hint { font-size: var(--t-2xs); }
  .hint { grid-column: 1 / -1; margin: 0; }
  .live-rule { display: grid; gap: 2px; min-width: 0; margin-bottom: 8px; padding-inline-start: 8px; border-inline-start: 2px solid var(--gold); }
  .live-rule .key { font-size: var(--t-xs); color: var(--gold); font-weight: 600; }
  .live-rule p { margin: 0; font-size: var(--t-sm); font-weight: 600; line-height: 1.35;
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
</style>
