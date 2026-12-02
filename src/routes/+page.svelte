<script lang="ts">
  // Janela principal (`$lib/views/Main.svelte`), do overlay na partida, que abre em `/#overlay` (no
  // navegador: `?overlay=1`), ou do estúdio de temas, em `/#themes` (`?estudio=1`). Cada janela
  // carrega só o código dela. O tema entra antes da primeira tela (`theme/apply.ts` põe as variáveis).
  import type { Component } from "svelte";
  import { screen } from "$lib/env";
  import { startTheme } from "$lib/theme/theme.svelte";

  // Um `import()` por função: num ternário o Vite só liga o CSS de um deles no build
  // (`scripts/check-build.mjs` confere).
  const views: Record<typeof screen, () => Promise<{ default: Component }>> = {
    main: () => import("$lib/views/Main.svelte"),
    overlay: () => import("$lib/overlay/Overlay.svelte"),
    studio: () => import("$lib/studio/Studio.svelte"),
  };
  const view = startTheme().then(() => views[screen]());
</script>

{#await view then m}<m.default />{/await}

<style>
  :global(:root) {
    color-scheme: var(--scheme, dark);
    /* Escala de texto: todo `font-size` da janela sai daqui (o tema mexe pelo `--fs`). */
    --t-2xs: calc(10px * var(--fs)); --t-xs: calc(11px * var(--fs)); --t-sm: calc(12px * var(--fs)); --t-md: calc(13px * var(--fs));
    --t-base: calc(14px * var(--fs)); --t-lg: calc(16px * var(--fs)); --t-xl: calc(19px * var(--fs)); --t-2xl: calc(24px * var(--fs)); --t-3xl: calc(32px * var(--fs));
  }
  /* O overlay é transparente: num iframe de outro esquema ele ganharia fundo branco. */
  :global(html.overlay) { color-scheme: dark; }
  :global(body) { margin: 0; background: var(--bg, #010a13) center / cover fixed; background-image: var(--bg-image); color: var(--text); font: var(--t-base)/1.4 var(--font); font-variant-numeric: tabular-nums; font-optical-sizing: auto; text-rendering: optimizeLegibility; }
  :global(input), :global(select), :global(textarea) { background: var(--panel); color: var(--text); border: 1px solid var(--btn-border); border-radius: var(--r-sm); padding: 4px 6px; font: inherit; }
  :global(button) { background: var(--btn-bg); color: var(--text); border: 1px solid var(--btn-border); border-radius: var(--r-sm); padding: 4px 10px; font: inherit; cursor: pointer; transition: border-color var(--speed), background-color var(--speed); }
  :global(button:hover:not(:disabled)) { border-color: var(--gold); }
  :global(button:disabled) { opacity: 0.5; cursor: default; }
  :global(button.primary) { background: var(--primary-bg); background-image: var(--primary-image); border-color: var(--primary-text); color: var(--primary-text); font-weight: 600; }
  :global(button.link) { border: none; background: none; color: var(--gold); }
  /* Cores de texto usadas em quase todo componente (antes repetidas em cada um). */
  :global(.muted) { color: var(--muted); }
  :global(.up) { color: var(--good); }
  :global(.down) { color: var(--bad); }
</style>
