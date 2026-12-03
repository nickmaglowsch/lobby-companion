<script lang="ts">
  // Botões da janela (minimizar, maximizar, fechar) no lugar da moldura do Windows: a janela principal
  // nasce sem ela (`decorations(false)` em `lib.rs`) e a barra do topo (`TopBar`) é a área de arrasto.
  // Fica fora da barra e com `data-lc-safe`: um tema pode mexer na barra inteira, mas não sumir com o
  // fechar nem esticar um botão daqui por cima da janela. Fechar = o X de antes (a janela vai para a
  // bandeja). No navegador e nas prévias do estúdio não aparece (`?janela=1` mostra no navegador).
  import { onMount } from "svelte";
  import { devBrowser, mocked, query } from "$lib/env";
  import { t } from "$lib/i18n/index.svelte";

  const shown = !mocked || (devBrowser && query.has("janela"));
  let maximized = $state(false);

  // Só carregado no app: no navegador o pacote do Tauri não tem com quem falar.
  const win = shown && !mocked ? import("@tauri-apps/api/window").then((m) => m.getCurrentWindow()) : null;

  onMount(() => {
    if (!shown) return;
    const root = document.documentElement;
    root.dataset.caption = "";
    let un: (() => void) | undefined;
    let gone = false;
    win?.then(async (w) => {
      const sync = async () => (maximized = await w.isMaximized());
      await sync();
      const u = await w.onResized(sync);
      if (gone) u();
      else un = u;
    });
    return () => {
      gone = true;
      un?.();
      delete root.dataset.caption;
    };
  });

  const act = (f: "minimize" | "toggleMaximize" | "close") => win?.then((w) => w[f]());
</script>

{#if shown}
  <div class="caption" data-lc-safe>
    <div class="drag" data-tauri-drag-region></div>
    <button title={t("window.minimize")} aria-label={t("window.minimize")} onclick={() => act("minimize")}>
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5.5h10" /></svg>
    </button>
    <button title={t(maximized ? "window.restore" : "window.maximize")} aria-label={t(maximized ? "window.restore" : "window.maximize")} onclick={() => act("toggleMaximize")}>
      {#if maximized}
        <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M2.5 2.5V1.5a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1h-1" /><rect x=".5" y="2.5" width="7" height="7" rx="1" /></svg>
      {:else}
        <svg viewBox="0 0 10 10" aria-hidden="true"><rect x=".5" y=".5" width="9" height="9" rx="1" /></svg>
      {/if}
    </button>
    <button class="close" title={t("window.close")} aria-label={t("window.close")} onclick={() => act("close")}>
      <svg viewBox="0 0 10 10" aria-hidden="true"><path d="M.5.5l9 9M9.5.5l-9 9" /></svg>
    </button>
  </div>
{/if}

<style>
  /* Do tamanho da barra do topo (44 px), colado no canto como os botões do Windows. Tamanho, cores e
     tempos fixos, sem `var()` do tema: um tema que zerasse `--caption-h` ou deixasse `--muted`
     transparente sumiria com o fechar (o resto do que se herda é fixado em `+page.svelte`). O cinza
     dos ícones serve em tema escuro e claro. */
  .caption { position: fixed; z-index: 20; inset-block-start: 0; inset-inline-end: 0; display: flex; height: 44px; color: #898d94; pointer-events: auto; }
  .drag { display: none; }
  button { width: 46px; height: 100%; padding: 0; border: none; border-radius: 0; background: transparent; color: inherit; display: grid; place-items: center; transition: background-color 0.15s, color 0.15s; }
  button:hover:not(:disabled) { background: rgb(137 141 148 / 0.2); color: inherit; }
  button:active:not(:disabled) { background: rgb(137 141 148 / 0.12); }
  /* O vermelho do fechar do Windows (igual em qualquer tema). */
  .close:hover:not(:disabled) { background: #c42b1c; color: #fff; }
  .close:active:not(:disabled) { background: #b22a1b; color: #fff; }
  svg { width: 10px; height: 10px; fill: none; stroke: currentColor; stroke-width: 1; shape-rendering: geometricPrecision; }
  /* Menu ao lado: não há barra em cima, então uma faixa fina no topo arrasta a janela e segura os botões. */
  @media (min-width: 641px) {
    /* O trilho do tema não empurra os botões para fora da janela. */
    :global([data-nav="side"]) .caption { inset-inline-start: clamp(0px, var(--rail, 0px), calc(100vw - 138px)); height: 32px; }
    :global([data-nav="side"]) .drag { display: block; flex: 1; }
  }
  :global(html[data-caption]) { --caption-h: 44px; --caption-w: 138px; }
  /* Janela estreita (layout clássico): botões um pouco menores, para sobrar espaço para a busca. */
  @media (max-width: 520px) {
    button { width: 40px; }
    :global(html[data-caption]) { --caption-w: 120px; }
  }
  @media (min-width: 641px) {
    :global(html[data-caption][data-nav="side"]) { --caption-h: 32px; }
    :global(html[data-caption][data-nav="side"] body) { padding-block-start: var(--caption-h); }
  }
</style>
