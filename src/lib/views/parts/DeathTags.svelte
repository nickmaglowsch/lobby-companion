<script lang="ts">
  // A causa de uma morte em pílulas curtas (`ReviewDeath.tags`), com a explicação na dica do mouse.
  import type { ReviewDeath } from "$lib/types";
  import { deathTags, tagHint, tagLabel } from "./focus";

  let { death }: { death: Pick<ReviewDeath, "tags" | "gold"> } = $props();
  const tags = $derived(deathTags(death));
</script>

{#if tags.length}
  <span class="tags" data-ui="death-tags">
    {#each tags as x (x)}<span class="tag" title={tagHint(x)}>{tagLabel(x, death.gold)}</span>{/each}
  </span>
{/if}

<style>
  .tags { display: flex; flex-wrap: wrap; gap: 4px; min-width: 0; }
  .tag { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-2xs); font-weight: 600; line-height: 1.5; padding: 0 6px; border-radius: var(--r-pill); color: var(--bad); border: 1px solid color-mix(in srgb, var(--bad) 45%, transparent); background: color-mix(in srgb, var(--bad) 10%, transparent); cursor: help; }
</style>
