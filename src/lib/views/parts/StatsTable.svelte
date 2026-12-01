<script lang="ts">
  // Os dez campeões lado a lado, número por número: o maior de cada linha em branco, o seu no acento.
  // Só estatística do jogo: nada de nota, colocação ou melhor da partida.
  import { championIcon, type Review, type ReviewRow } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { num, t } from "$lib/i18n/index.svelte";
  import { compact, statName } from "./profile";

  let { r }: { r: Review } = $props();

  type Line = { id: string; get: (x: ReviewRow) => number; text?: (x: ReviewRow) => string; rift?: boolean };
  const GROUPS: { id: string; lines: Line[] }[] = [
    { id: "combat", lines: [
      { id: "kda", get: (x) => x.kills + x.assists, text: (x) => `${x.kills}/${x.deaths}/${x.assists}` },
      { id: "kp", get: (x) => x.kp, text: (x) => `${Math.round(x.kp * 100)}%` },
      { id: "spree", get: (x) => x.spree }, { id: "multi", get: (x) => x.multi }, { id: "cc", get: (x) => x.cc },
    ] },
    { id: "damage", lines: [
      { id: "damageTotal", get: (x) => x.damage }, { id: "physical", get: (x) => x.physical }, { id: "magic", get: (x) => x.magic }, { id: "trueDamage", get: (x) => x.trueDamage },
    ] },
    { id: "defense", lines: [{ id: "taken", get: (x) => x.taken }, { id: "mitigated", get: (x) => x.mitigated }, { id: "heal", get: (x) => x.heal }] },
    { id: "farm", lines: [
      { id: "goldTotal", get: (x) => x.gold }, { id: "goldSpent", get: (x) => x.goldSpent }, { id: "csTotal", get: (x) => x.cs }, { id: "levelTotal", get: (x) => x.level },
    ] },
    { id: "map", lines: [
      { id: "visionTotal", get: (x) => x.vision, rift: true }, { id: "wards", get: (x) => x.wards, rift: true }, { id: "wardsKilled", get: (x) => x.wardsKilled, rift: true },
      { id: "controlWards", get: (x) => x.controlWards, rift: true }, { id: "objectives", get: (x) => x.objectives, rift: true }, { id: "turrets", get: (x) => x.turrets },
    ] },
  ];
  const groups = $derived(GROUPS.map((g) => ({ ...g, lines: g.lines.filter((l) => r.rift || !l.rift) })));
  const rows = $derived([...r.rows.filter((x) => x.ally), ...r.rows.filter((x) => !x.ally)]);
  const best = (l: Line) => Math.max(...rows.map(l.get));
</script>

<div class="wrap" data-ui="match-table">
  <table>
    {#each groups as g (g.id)}
      <thead><tr><th scope="rowgroup">{t(`review.group.${g.id}`)}</th>
        {#each rows as x, i (i)}<th class:first={!x.ally && rows[i - 1]?.ally}>{#if g.id === "combat"}<img class={x.ally ? "ally" : "enemy"} src={championIcon(x.champion)} alt={app.champName(x.champion)} title={app.champName(x.champion)} />{/if}</th>{/each}</tr></thead>
      <tbody>
        {#each g.lines as l (l.id)}
          {@const top = best(l)}
          <tr><td class="nm">{l.id === "kda" ? "KDA" : statName(l.id)}</td>
            {#each rows as x, i (i)}<td class:first={!x.ally && rows[i - 1]?.ally} class:top={top > 0 && l.get(x) === top} class:me={x.me} title={l.text ? undefined : num(l.get(x))}>{l.text ? l.text(x) : compact(l.get(x))}</td>{/each}</tr>
        {/each}
      </tbody>
    {/each}
  </table>
</div>

<style>
  .wrap { overflow-x: auto; }
  table { width: 100%; border-collapse: separate; border-spacing: 0; font-size: calc(11px * var(--fs)); font-variant-numeric: tabular-nums; }
  th { background: var(--panel); padding: 5px 4px; text-align: center; height: 24px; }
  thead th:first-child { text-align: start; padding-inline-start: 10px; border-start-start-radius: var(--r-sm); border-end-start-radius: var(--r-sm); white-space: nowrap; }
  thead th:last-child { border-start-end-radius: var(--r-sm); border-end-end-radius: var(--r-sm); }
  thead:not(:first-child) th { border-top: 6px solid var(--bg); background-clip: padding-box; }
  th img { width: 22px; height: 22px; border-radius: 50%; border: 1px solid; vertical-align: middle; }
  th img.ally { border-color: var(--ally); }
  th img.enemy { border-color: var(--enemy); }
  td { text-align: center; padding: 3px 4px; color: var(--muted); white-space: nowrap; }
  td.nm { text-align: start; padding-inline-start: 10px; color: var(--text); opacity: 0.85; max-width: 150px; overflow: hidden; text-overflow: ellipsis; }
  td.first, th.first { border-inline-start: 1px solid var(--line); }
  td.top { color: var(--text); font-weight: 700; }
  td.me { color: var(--gold); font-weight: 600; background: color-mix(in srgb, var(--gold) 7%, transparent); }
  tr:hover td { background: var(--active); }
</style>
