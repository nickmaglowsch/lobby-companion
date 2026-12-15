<script lang="ts">
  // A loja de temas: um cartão por tema, com a foto tirada no repositório. Nome, autor e descrição são
  // de outras pessoas: só entram como texto.
  import type { StoreItem } from "$lib/types";
  import { t } from "$lib/i18n/index.svelte";
  import { image, store } from "./store.svelte";

  /** Baixa a foto quando o cartão aparece. */
  function lazy(node: HTMLImageElement, i: StoreItem) {
    const seen = new IntersectionObserver((entries) => {
      if (!entries.some((e) => e.isIntersecting)) return;
      seen.disconnect();
      void image(i).then((src) => src && (node.src = src));
    }, { rootMargin: "200px" });
    seen.observe(node);
    return { destroy: () => seen.disconnect() };
  }
</script>

<div class="store">
  <div class="head">
    <div><h2>{t("store.title")}</h2><p>{t("store.intro")}</p></div>
    <input type="search" placeholder={t("store.search")} aria-label={t("store.search")} bind:value={store.query} />
    <button disabled={store.loading} onclick={() => store.load(true)}>{t("store.refresh")}</button>
  </div>
  {#if store.error}<p class="err" role="alert">{store.error}</p>{/if}
  <div class="grid" aria-busy={store.loading}>
    {#each store.shown as i (`${i.id}.${i.hash}`)}
      {@const status = store.status(i)}
      <button class="card" aria-label="{t('store.preview')}: {i.name}" disabled={store.busy !== ""} onclick={() => store.preview(i)}>
        <span class="pic" class:busy={store.busy === i.id}>
          {#if i.image}<img alt="" use:lazy={i} />{/if}
        </span>
        <span class="swatch">{#each i.colors as c, n (n)}<i style:background={c}></i>{/each}</span>
        <span class="txt">
          <b>{i.name}</b>
          {#if status !== "new"}<em class={status}>{t(status === "same" ? "store.installed" : "store.differs")}</em>{/if}
          <small>{t("store.by", { author: i.author })}{i.css ? ` · ${t("store.cssNote")}` : ""}</small>
          <span class="desc">{i.description}</span>
        </span>
      </button>
    {:else}
      {#if !store.error}<p>{t(store.loading ? "store.loading" : "store.empty")}</p>{/if}
    {/each}
  </div>
</div>

<style>
  .store { display: grid; grid-template-rows: auto auto minmax(0, 1fr); min-height: 0; }
  .head { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; padding: 10px 16px; border-bottom: 1px solid #252a34; }
  .head div { flex: 1; min-width: 220px; }
  h2 { margin: 0; font-size: 15px; }
  p { margin: 0; color: #8d94a1; font-size: 12px; }
  .err { color: #ff7b8c; padding: 10px 16px; }
  input { width: 220px; }
  .grid { grid-row: 3; grid-auto-rows: max-content; overflow-y: auto; padding: 16px; display: grid; gap: 14px; grid-template-columns: repeat(auto-fill, minmax(250px, 1fr)); align-content: start; }
  .card { display: flex; flex-direction: column; padding: 0; text-align: start; overflow: hidden; background: #181c24; border: 1px solid #252a34; border-radius: 10px; font-size: 12px; color: #e8eaf0; }
  .card:hover, .card:focus-visible { border-color: #5aa2ff; }
  .pic { flex: none; aspect-ratio: 4 / 3; background: #12151b; overflow: hidden; display: block; }
  .pic img { width: 100%; height: 100%; object-fit: cover; object-position: top; display: block; }
  .pic img:not([src]) { visibility: hidden; }
  .busy { opacity: 0.5; }
  .swatch { flex: none; display: flex; height: 6px; }
  .swatch i { flex: 1; }
  .txt { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 2px 8px; padding: 9px 12px 12px; }
  .txt b { font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .txt small, .desc { grid-column: 1 / -1; color: #8d94a1; }
  .desc { color: #b4bac6; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; overflow-wrap: anywhere; }
  em { font-style: normal; font-size: 11px; align-self: center; padding: 0 7px; border-radius: 9px; background: #20352a; color: #7ddc9f; white-space: nowrap; }
  em.differs { background: #3a2f17; color: #f4c264; }
</style>
