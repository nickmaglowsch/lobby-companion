<script lang="ts">
  // Confirmação de um clique que age no cliente, quando o tema em uso tem CSS de outra pessoa. É um
  // `<dialog>` modal (camada de cima do navegador) e o CSS do tema não chega aqui (`data-lc-safe`).
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  let box = $state<HTMLDialogElement>();
  $effect(() => {
    if (app.ask && box && !box.open) box.showModal();
  });
  function answer(yes: boolean) {
    const run = app.ask?.run;
    box?.close();
    app.ask = null;
    if (yes) run?.();
  }
</script>

{#if app.ask}
  <dialog bind:this={box} data-lc-safe oncancel={(e) => (e.preventDefault(), answer(false))}>
    <p><b>{app.ask.text}</b></p>
    <p class="why">{t("themes.confirmWhy")}</p>
    <div><button onclick={() => answer(false)}>{t("parts.no")}</button><button class="yes" onclick={() => answer(true)}>{t("themes.confirmYes")}</button></div>
  </dialog>
{/if}

<style>
  /* Tudo fixo, sem `var()` do tema (o que se herda é fixado em `+page.svelte`). */
  dialog { border: 1px solid #c8aa6e; border-radius: 8px; padding: 16px 18px; width: min(380px, 90vw); background: #0a1428; color: #f0e6d2; font: 14px/1.4 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif; white-space: normal; text-align: start; pointer-events: auto; }
  dialog::backdrop { background: rgb(0 0 0 / 0.6); }
  p { margin: 0 0 8px; }
  .why { color: #a09b8c; font-size: 12px; }
  div { display: flex; gap: 8px; justify-content: flex-end; margin-top: 12px; }
  button { background: #0a1428; color: #f0e6d2; border: 1px solid #785a28; border-radius: 4px; padding: 4px 10px; font: inherit; cursor: pointer; transition: none; }
  button:hover { border-color: #c8aa6e; }
  .yes { background: #1e282d; color: #c8aa6e; border-color: #c8aa6e; }
</style>
