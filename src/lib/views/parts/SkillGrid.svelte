<script lang="ts">
  // Ordem de habilidades por nível (até o 18) com a prioridade de cima.
  import { pct } from "$lib/api";
  import { app } from "$lib/app.svelte";

  let { cell = 12, numbers = false }: { cell?: number; numbers?: boolean } = $props();
  const b = $derived(app.build);
  const letters = ["Q", "W", "E", "R"];
</script>

{#if b}
  {#if b.skillPriority[0]}
    <div class="prio">{b.skillPriority[0].ids.join(" › ")} <span class="muted">{pct(b.skillPriority[0].wr)}</span></div>
  {/if}
  {#if b.skillOrder}
    <div class="grid" style="--c: {cell}px">
      {#each letters as k (k)}
        <div class="row">
          <span class="k">{k}</span>
          {#each b.skillOrder.split("") as s, lvl (lvl)}<span class="cell" class:on={s === k}>{numbers && s === k ? lvl + 1 : ""}</span>{/each}
        </div>
      {/each}
    </div>
  {/if}
{/if}

<style>
  .prio { font-weight: 600; font-size: calc(13px * var(--fs)); margin-bottom: 4px; }
  .muted { color: var(--muted); font-weight: normal; font-size: calc(11px * var(--fs)); }
  .grid { display: grid; gap: 2px; }
  .row { display: flex; gap: 2px; align-items: center; }
  .k { width: 14px; font-size: calc(11px * var(--fs)); color: var(--gold); font-weight: 600; }
  .cell { width: var(--c); height: var(--c); background: var(--line); border-radius: 2px; font-size: calc(9px * var(--fs)); display: grid; place-items: center; color: var(--on-accent); }
  .cell.on { background: var(--gold); }
</style>
