<script lang="ts">
  // Busca de campeão (mostra o build na janela; na seleção, só importa o do seu campeão). Lista
  // própria com a foto de cada um: acentos e pontuação não importam ("kaisa" acha Kai'Sa) e as
  // iniciais também valem ("mf", "tf"). Setas escolhem, Enter abre, Esc fecha; Ctrl+K foca.
  import { app } from "$lib/app.svelte";
  import { championIcon } from "$lib/icons";
  import type { Champion } from "$lib/types";
  import { t } from "$lib/i18n/index.svelte";
  import { plain, searchChampions } from "$lib/champSearch";

  let { width = 160 }: { width?: number } = $props();
  const MAX = 8;
  let text = $state("");
  let open = $state(false);
  let active = $state(0);
  let input = $state<HTMLInputElement>();
  const id = `champs-${Math.random().toString(36).slice(2, 8)}`;

  const results = $derived(searchChampions(app.champions, text, MAX));
  const shown = $derived(open && plain(text) !== "");
  $effect(() => {
    // Nova busca: volta para o primeiro.
    void results;
    active = 0;
  });

  function pick(c: Champion | undefined) {
    if (!c) return;
    app.lookup(c.id, null);
    text = "";
    open = false;
    input?.blur();
  }

  function key(e: KeyboardEvent) {
    // Teclado de composição (japonês, chinês, coreano): o Enter confirma o texto, não a busca.
    if (e.isComposing) return;
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (!results.length) return;
      e.preventDefault();
      open = true;
      const d = e.key === "ArrowDown" ? 1 : -1;
      active = (active + d + results.length) % results.length;
    } else if (e.key === "Enter") {
      e.preventDefault();
      pick(results[active]);
    } else if (e.key === "Escape") {
      if (text) text = "";
      else input?.blur();
      open = false;
    }
  }

  function global(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k" && input && !input.disabled) {
      e.preventDefault();
      input.focus();
      input.select();
    }
  }
</script>

<svelte:window onkeydown={global} />

<div class="search" class:open={shown} style="--w: {width}px" data-ui="search" data-tauri-drag-region="false">
  <svg class="glass" viewBox="0 0 16 16" width="13" height="13" aria-hidden="true">
    <circle cx="7" cy="7" r="4.75" fill="none" stroke="currentColor" stroke-width="1.6" />
    <line x1="10.6" y1="10.6" x2="14" y2="14" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" />
  </svg>
  <input
    bind:this={input}
    bind:value={text}
    type="search"
    role="combobox"
    aria-expanded={shown}
    aria-controls={id}
    aria-autocomplete="list"
    aria-activedescendant={shown && results.length ? `${id}-${active}` : undefined}
    autocomplete="off"
    spellcheck="false"
    placeholder={t("search.placeholder")}
    title="{t('search.placeholder')} (Ctrl+K)"
    disabled={!app.assets}
    onfocus={() => (open = true)}
    oninput={() => (open = true)}
    onblur={() => (open = false)}
    onkeydown={key}
  />
  {#if shown}
    <ul class="list" id={id} role="listbox" aria-label={t("search.placeholder")}>
      {#each results as c, i (c.id)}
        <!-- Clique no mousedown: o blur do campo fecharia a lista antes do click. -->
        <li id="{id}-{i}" role="option" aria-selected={i === active} class:on={i === active}
          onmousedown={(e) => { e.preventDefault(); pick(c); }} onmousemove={() => (active = i)}>
          <img src={championIcon(c.id)} alt="" loading="lazy" />
          <span class="name">{c.name}</span>
          {#if i === active}<kbd aria-hidden="true">↵</kbd>{/if}
        </li>
      {:else}
        <li class="none" role="presentation">{t("search.none")}</li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  /* A transição só ao crescer com o foco: a barra do topo mede a largura logo depois de trocar de etapa. */
  .search { position: relative; flex: 0 20 auto; min-width: 48px; width: var(--w); font-family: var(--font); }
  .search:focus-within { width: max(var(--w), 190px); transition: width 0.15s ease; }
  /* Na barra do topo em linha (`TopBar`, `data-fit`) a busca é a primeira a ceder, até 100 px. */
  :global([data-fit]) .search { flex: 0 1 auto; min-width: 100px; }
  :global([data-nav="side"]) .search { width: 100%; max-width: 100%; flex: none; }
  .glass { position: absolute; inset-inline-start: 10px; top: 50%; transform: translateY(-50%); color: var(--muted); pointer-events: none; }
  .search:focus-within .glass { color: var(--gold); }
  input {
    width: 100%; box-sizing: border-box; height: 28px; padding: 0 10px; padding-inline-start: 28px;
    background: var(--panel-2); color: var(--text); border: 1px solid var(--line); border-radius: var(--r-pill, 999px);
    font: inherit; font-size: var(--t-md); letter-spacing: 0.01em; outline: none; text-overflow: ellipsis;
    transition: border-color 0.15s ease, box-shadow 0.15s ease;
  }
  input::placeholder { color: var(--muted); opacity: 1; }
  input:hover:not(:disabled) { border-color: var(--gold-dim); }
  input:focus { border-color: var(--gold); box-shadow: 0 0 0 3px color-mix(in srgb, var(--gold) 18%, transparent); }
  input:disabled { opacity: 0.5; }
  input::-webkit-search-cancel-button { display: none; }
  /* Barra do topo sem espaço (`data-fit` 1 ou mais, `TopBar`): só a lupa, do tamanho dos outros
     botões; ao focar (clique ou Ctrl+K) o campo abre por cima do menu, para dentro da barra. */
  :global([data-fit]:not([data-fit="0"])) .search { flex: none; width: 28px; height: 28px; min-width: 0; }
  :global([data-fit]:not([data-fit="0"])) .glass { inset-inline-start: 7px; }
  :global([data-fit]:not([data-fit="0"])) input { padding: 0; color: transparent; cursor: pointer; }
  :global([data-fit]:not([data-fit="0"])) input::placeholder { color: transparent; }
  :global([data-fit]:not([data-fit="0"])) .search:focus-within input { position: absolute; z-index: 31; inset-block-start: 0; inset-inline-end: 0; width: 230px; padding: 0 10px; padding-inline-start: 28px; color: var(--text); cursor: text; }
  :global([data-fit]:not([data-fit="0"])) .search:focus-within input::placeholder { color: var(--muted); }
  :global([data-fit]:not([data-fit="0"])) .search:focus-within .glass { z-index: 32; inset-inline-start: calc(28px - 230px + 10px); }
  .list {
    position: absolute; z-index: 30; top: calc(100% + 6px); inset-inline-end: 0; width: max(100%, 230px);
    margin: 0; padding: 4px; list-style: none; box-sizing: border-box; max-height: min(380px, 70vh); overflow-y: auto;
    background: var(--bg); border: 1px solid var(--gold-dim); border-radius: var(--r-md);
    box-shadow: var(--dialog-shadow);
  }
  :global([data-nav="side"]) .list { inset-inline-end: auto; inset-inline-start: 0; }
  li { display: flex; align-items: center; gap: 10px; padding: 6px 8px; border-radius: var(--r-sm); cursor: pointer; }
  li.on { background: var(--active); }
  img { width: 30px; height: 30px; border-radius: var(--r-icon, 50%); border: 1px solid var(--gold-dim); flex: none; background: var(--panel-2); }
  li.on img { border-color: var(--gold); }
  .name { flex: 1; min-width: 0; font-size: var(--t-md); font-weight: 600; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  li.on .name { color: var(--gold); }
  kbd { font: inherit; font-size: var(--t-xs); color: var(--muted); border: 1px solid var(--line); border-radius: 4px; padding: 0 4px; }
  .none { cursor: default; color: var(--muted); font-size: var(--t-sm); padding: 8px; }
</style>
