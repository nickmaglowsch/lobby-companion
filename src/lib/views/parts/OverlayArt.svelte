<script lang="ts">
  // Desenho de cada recurso do overlay na galeria das configurações: formas simples nas cores do tema
  // (nada de imagem do jogo). Sem texto traduzível: só números.
  let { id }: { id: string } = $props();
</script>

<svg viewBox="0 0 200 100" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
  <rect class="ground" width="200" height="100" />
  <path class="lane" d="M-10 92C40 84 60 40 110 34S190 20 214 -8" />
  <circle class="bush" cx="26" cy="24" r="22" /><circle class="bush" cx="178" cy="82" r="26" /><circle class="bush" cx="150" cy="94" r="18" />
  {#if id === "inhibitors"}
    <rect class="box" x="56" y="10" width="88" height="80" rx="3" />
    <path class="grid" d="M60 86L140 14M60 60V14H108M92 86H140V42" />
    <circle class="enemy" cx="118" cy="34" r="5" /><rect class="box solid" x="88" y="24" width="26" height="15" rx="3" /><text x="101" y="35">2:34</text>
    <circle class="ally" cx="80" cy="68" r="5" /><rect class="box solid" x="86" y="62" width="26" height="15" rx="3" /><text x="99" y="73">0:48</text>
  {:else if id === "nextItem"}
    <rect class="box" x="46" y="32" width="108" height="36" rx="5" />
    <rect class="item" x="53" y="38" width="24" height="24" rx="4" /><path class="sword" d="M58 57L70 45M57 53l5 5" />
    <rect class="bar" x="85" y="41" width="56" height="7" rx="3" /><circle class="coin" cx="89" cy="57" r="4" /><text class="gold" x="113" y="61">1300</text>
  {:else if id === "goals"}
    <rect class="box" x="58" y="12" width="84" height="30" rx="5" /><text x="100" y="26">58 <tspan class="dim">/62</tspan></text>
    <rect class="track" x="66" y="32" width="68" height="4" rx="2" /><rect class="good" x="66" y="32" width="58" height="4" rx="2" />
    <rect class="box solid" x="58" y="50" width="84" height="34" rx="5" />
    <path class="gold" d="M76 56l9 5v10l-9 5-9-5V61Z" /><rect class="bar" x="92" y="61" width="42" height="6" rx="3" /><rect class="bar" x="92" y="71" width="30" height="5" rx="2" />
  {:else if id === "skillOrder"}
    <rect class="box" x="56" y="30" width="88" height="40" rx="5" />
    <rect class="key" x="64" y="37" width="26" height="26" rx="4" /><text class="ally big" x="77" y="56">Q</text>
    <rect class="bar" x="98" y="40" width="36" height="6" rx="3" /><text class="dim" x="116" y="62">Q›E›W</text>
  {:else if id === "stats"}
    <rect class="box" x="30" y="34" width="140" height="32" rx="5" />
    <text x="62" y="54">5.5 <tspan class="dim">KDA</tspan></text><text class="good" x="108" y="54">61%</text><text x="146" y="54">1.1</text>
  {:else if id === "opponent"}
    <rect class="box" x="30" y="32" width="140" height="36" rx="5" /><circle class="enemy" cx="46" cy="50" r="8" />
    <text class="good" x="76" y="54">+12</text><text class="good" x="108" y="54">+1</text><text class="bad" x="144" y="54">−450</text>
  {:else if id === "objectives"}
    <rect class="box" x="60" y="20" width="80" height="60" rx="5" />
    <path class="gold" d="M74 30l8 4-2 8 6 6-10-2-6 6 0-10-6-6z" /><text class="gold" x="114" y="44">0:48</text>
    <circle class="prism" cx="76" cy="64" r="7" /><text x="114" y="68">3:35</text>
  {:else if id === "spawns"}
    <rect class="box" x="56" y="20" width="88" height="60" rx="5" />
    <circle class="prism" cx="74" cy="38" r="7" /><circle class="prism" cx="68" cy="44" r="3" /><circle class="prism" cx="80" cy="44" r="3" /><text class="gold" x="114" y="42">0:48</text>
    <path class="prism" d="M68 58h12l-2 10h-8z" /><text x="114" y="68">7:12</text>
  {:else if id === "waves"}
    <rect class="box" x="46" y="26" width="108" height="48" rx="5" />
    {#each [60, 72, 84] as x (x)}<circle class="ally" cx={x} cy="50" r="4" />{/each}
    <rect class="item" x="92" y="44" width="16" height="12" rx="2" /><circle class="item" cx="96" cy="58" r="2.5" /><circle class="item" cx="104" cy="58" r="2.5" /><path class="sword" d="M108 48h8" />
    <text class="gold" x="136" y="54">0:22</text>
  {:else if id === "counterItems"}
    <rect class="box" x="46" y="20" width="108" height="60" rx="5" />
    <rect class="item" x="53" y="26" width="20" height="20" rx="3" /><rect class="bar" x="80" y="30" width="44" height="6" rx="3" /><text class="gold" x="138" y="40">650</text>
    <path class="grid" d="M52 52H148" />
    <rect class="item" x="53" y="56" width="20" height="20" rx="3" /><path class="cross" d="M58 66h10M63 61v10" /><rect class="bar" x="80" y="60" width="36" height="6" rx="3" /><text class="gold" x="138" y="70">800</text>
  {:else if id === "trinket"}
    <rect class="box warnbox" x="50" y="34" width="100" height="32" rx="5" /><circle class="warn" cx="66" cy="50" r="8" />
    <text class="onwarn" x="66" y="54">!</text><rect class="bar" x="80" y="47" width="60" height="6" rx="3" />
  {:else if id === "csPerMin"}
    <rect class="box" x="58" y="32" width="84" height="36" rx="5" /><text class="big" x="100" y="56">7.2 <tspan class="dim">CS/min</tspan></text>
  {:else if id === "versus"}
    <rect class="box" x="46" y="18" width="108" height="64" rx="5" />
    {#each [[34, 74, 60, "good"], [52, 42, 58, "bad"], [70, 66, 50, "good"]] as [y, w, m, c] (y)}
      <rect class="track" x="56" y={y} width="88" height="6" rx="3" /><rect class={c as string} x="56" y={y} width={w} height="6" rx="3" /><rect class="gold" x={56 + (m as number)} y={(y as number) - 3} width="2" height="12" />
    {/each}
  {:else if id === "goldDiff" || id === "spells"}
    <rect class="box" x="20" y="10" width="160" height="80" rx="4" />
    {#each [22, 40, 58, 76] as y, i (y)}
      <circle class="ally" cx="36" cy={y} r="6" /><rect class="bar" x="48" y={y - 3} width="30" height="6" rx="2" />
      <circle class="enemy" cx="164" cy={y} r="6" /><rect class="bar" x="122" y={y - 3} width="30" height="6" rx="2" />
      {#if id === "goldDiff"}
        {#if i % 2}<path class="enemy" d="M113 {y - 4}l6 4-6 4z" />{:else}<path class="ally" d="M87 {y - 4}l-6 4 6 4z" />{/if}
        <text class={i % 2 ? "enemy" : "ally"} x="100" y={y + 4}>{[650, 1200, 320, 90][i]}</text>
      {:else}
        <rect class="item" x="92" y={y - 7} width="12" height="14" rx="2" /><rect class="item" x="106" y={y - 7} width="12" height="14" rx="2" />
        {#if i === 1}<rect class="box solid" x="85" y={y - 8} width="30" height="16" rx="3" /><text class="gold" x="100" y={y + 4}>~4:12</text>{/if}
      {/if}
    {/each}
  {:else if id === "goldGraph"}
    <rect class="box" x="32" y="18" width="136" height="64" rx="5" /><path class="grid" d="M38 50H162" />
    <path class="fill" d="M38 50L54 46 70 52 86 40 102 34 118 42 134 30 150 28 162 24V50Z" /><path class="line" d="M38 50L54 46 70 52 86 40 102 34 118 42 134 30 150 28 162 24" />
  {:else if id === "cards" || id === "offered"}
    {#each [42, 80, 118] as x, i (x)}
      <rect class="box" x={x} y="26" width="34" height="56" rx="4" /><path class={["silver", "gold", "prism"][i]} d="M{x + 17} 36l9 9-9 12-9-12z" /><rect class="bar" x={x + 7} y="66" width="20" height="5" rx="2" />
      {#if id === "offered"}<rect class="box solid" x={x + 4} y="10" width="26" height="14" rx="7" /><text class={i === 1 ? "gold" : ""} x={x + 17} y="20.500">#{[2, 1, 3][i]}</text>{/if}
    {/each}
  {:else if id === "scout"}
    <rect class="box" x="30" y="10" width="140" height="80" rx="5" />
    {#each [22, 36, 50, 64, 78] as y, i (y)}
      <circle class="champ" cx="42" cy={y} r="5" /><rect class={["gold", "plat", "silver", "gold", "plat"][i]} x="53" y={y - 3} width="22" height="6" rx="3" /><rect class="bar" x="82" y={y - 3} width={[40, 30, 46, 26, 36][i]} height="6" rx="2" /><rect class={i % 2 ? "bad" : "good"} x="140" y={y - 3} width="20" height="6" rx="3" />
    {/each}
  {/if}
</svg>

<style>
  svg { display: block; width: 100%; height: 100%; }
  .ground { fill: color-mix(in srgb, var(--good) 14%, var(--panel-2)); }
  .lane { fill: none; stroke: color-mix(in srgb, var(--muted) 24%, var(--panel-2)); stroke-width: 30; }
  .bush { fill: color-mix(in srgb, var(--good) 24%, var(--panel-2)); opacity: 0.7; }
  .box { fill: color-mix(in srgb, var(--bg) 82%, transparent); stroke: var(--gold-dim); }
  .box.solid { fill: var(--bg); }
  .grid { fill: none; stroke: color-mix(in srgb, var(--muted) 45%, transparent); stroke-width: 2; }
  .bar { fill: color-mix(in srgb, var(--text) 45%, transparent); }
  .track { fill: color-mix(in srgb, var(--muted) 30%, transparent); }
  .item { fill: var(--panel); stroke: var(--gold-dim); }
  .sword { stroke: var(--text); stroke-width: 2; fill: none; }
  .ally { fill: var(--ally); }
  .enemy { fill: var(--enemy); }
  .good { fill: var(--good); }
  .bad { fill: var(--bad); }
  .cross { fill: none; stroke: var(--bad); stroke-width: 3; stroke-linecap: round; }
  .gold, .coin { fill: var(--card-gold); }
  .prism { fill: var(--prismatic); }
  .silver { fill: var(--card-silver); }
  .plat { fill: var(--rank-platinum); }
  .champ { fill: color-mix(in srgb, var(--text) 60%, transparent); }
  .fill { fill: color-mix(in srgb, var(--ally) 25%, transparent); }
  .line { fill: none; stroke: var(--ally); stroke-width: 2; }
  text { fill: var(--text); font: 700 10px var(--font); text-anchor: middle; }
  text.ally { fill: var(--ally); }
  text.enemy { fill: var(--enemy); }
  text.gold { fill: var(--card-gold); }
  text.big { font-size: 16px; }
  .dim { fill: var(--muted); font-size: 10px; }
  .key { fill: var(--bg); stroke: var(--ally); }
  text.good { fill: var(--good); }
  text.bad { fill: var(--bad); }
  .warn { fill: var(--warn); }
  .warnbox { stroke: var(--warn); }
  text.onwarn { fill: var(--bg); }
</style>
