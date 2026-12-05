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
    web: () => import("$lib/overlay/WebBar.svelte"),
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
  :global(input), :global(select), :global(textarea) { background: var(--input-bg, var(--panel)); color: var(--text); caret-color: var(--focus, var(--gold)); border: 1px solid var(--btn-border); border-radius: var(--r-sm); padding: 4px 6px; font: inherit; }
  :global(button) { background: var(--btn-bg); color: var(--text); border: 1px solid var(--btn-border); border-radius: var(--r-sm); padding: 4px 10px; font: inherit; cursor: pointer; transition: border-color var(--speed), background-color var(--speed); }
  :global(button:hover:not(:disabled)) { border-color: var(--gold); }
  :global(button:disabled) { opacity: 0.5; cursor: default; }
  :global(button.primary) { background: var(--primary-bg); background-image: var(--primary-image); border-color: var(--primary-text); color: var(--primary-text); font-weight: 600; transition: filter var(--speed), border-color var(--speed); }
  :global(button.primary:hover:not(:disabled)) { filter: brightness(1.12); }
  :global(button.link) { border: none; background: none; color: var(--gold); }
  :global(button.link:hover:not(:disabled)) { text-decoration: underline; text-underline-offset: 3px; }
  /* Peças do sistema, nas cores do tema (`effects.scrollbar*`, `focus`, `selection`, `inputBg`, `control`).
     Barras pelo `::-webkit-scrollbar` (WebView2 é Chromium): `scrollbar-width`/`scrollbar-color` num
     elemento desligam isso nele, então só `scrollbar-width: none` (esconder) é usado nos componentes. */
  :global(:root) { accent-color: var(--control-accent, var(--gold)); }
  :global(:focus-visible) { outline: 2px solid var(--focus, var(--gold)); outline-offset: 2px; }
  :global(:focus:not(:focus-visible)) { outline: none; }
  :global(::selection) { background: var(--selection, color-mix(in srgb, var(--gold) 35%, transparent)); color: var(--text); }
  :global(::-webkit-scrollbar) { width: var(--sb-size, 8px); height: var(--sb-size, 8px); }
  :global(::-webkit-scrollbar-track), :global(::-webkit-scrollbar-corner) { background: var(--sb-track, transparent); }
  :global(::-webkit-scrollbar-thumb) { min-height: 24px; background: var(--sb-thumb, color-mix(in srgb, var(--muted) 35%, transparent)); background-clip: padding-box; border: 1px solid transparent; border-radius: var(--sb-radius, 8px); }
  :global(::-webkit-scrollbar-thumb:hover), :global(::-webkit-scrollbar-thumb:active) { background-color: var(--sb-hover, color-mix(in srgb, var(--muted) 60%, transparent)); }
  :global(::-webkit-scrollbar-button) { display: none; }
  /* Cartão comum (mesmo visual dos cartões de cada componente). */
  :global(.lc-card) { background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); }
  /* Rótulo de seção pequeno, em cima de um bloco (o `h2` do tema fica para os títulos de verdade). */
  :global(.lc-label) { font-size: var(--t-2xs); font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; color: var(--muted); }
  /* Controle segmentado (uma escolha entre poucas opções: filtros, abas pequenas, runas). Os botões
     marcam a escolhida com `.on` ou `aria-pressed="true"`. Ver `docs/ui.md`. */
  :global(.lc-seg) { display: inline-flex; flex-wrap: wrap; gap: 2px; padding: 2px; background: var(--panel-2); border: var(--bw) solid var(--card-border); border-radius: var(--r-sm); }
  :global(.lc-seg > button) { flex: 1 1 auto; font-size: var(--t-xs); font-weight: 600; line-height: 1.4; padding: 3px 10px; border: none; border-radius: max(0px, calc(var(--r-sm) - 2px)); background: none; color: var(--muted); white-space: nowrap; }
  :global(.lc-seg > button:hover:not(:disabled)) { color: var(--text); }
  :global(.lc-seg > button.on), :global(.lc-seg > button[aria-pressed="true"]) { background: var(--active); color: var(--gold); box-shadow: 0 1px 2px rgb(0 0 0 / 0.25); }
  /* Faixa de números: valor grande em cima, rótulo pequeno embaixo, divisórias entre eles. */
  :global(.lc-stats) { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); align-items: center; }
  :global(.lc-stats > *) { display: grid; justify-items: center; gap: 1px; min-width: 0; padding: 0 8px; text-align: center; }
  :global(.lc-stats > * + *) { border-inline-start: 1px solid var(--line); }
  :global(.lc-stats b) { font-size: var(--t-lg); font-weight: 700; line-height: 1.15; color: var(--text); white-space: nowrap; }
  :global(.lc-stats b.up) { color: var(--good); }
  :global(.lc-stats b.down) { color: var(--bad); }
  :global(.lc-stats > * > span) { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--t-2xs); color: var(--muted); letter-spacing: 0.04em; }
  /* Peças que o tema não alcança (`data-lc-safe`: botões da janela, confirmação, créditos). O `@scope`
     do CSS do tema só barra seletores; o que se herda e as variáveis passam. Por isso a raiz de cada uma
     fixa aqui o que se herda e poderia esconder ou trocar o texto, e cada peça fixa cor, fonte e
     `pointer-events` com valores próprios, sem `var()` do tema. A direção vem do atributo `dir` da
     página (o idioma), que CSS nenhum muda. */
  :global([data-lc-safe]) {
    visibility: visible; opacity: 1; direction: ltr; writing-mode: horizontal-tb; cursor: default;
    -webkit-text-fill-color: currentColor; -webkit-text-stroke: 0; -webkit-text-security: none; text-shadow: none;
    letter-spacing: normal; word-spacing: normal; text-indent: 0; text-transform: none; font-feature-settings: normal; font-variation-settings: normal;
  }
  :global(:root[dir="rtl"] [data-lc-safe]) { direction: rtl; }
  /* Cores de texto usadas em quase todo componente (antes repetidas em cada um). */
  :global(.muted) { color: var(--muted); }
  :global(.up) { color: var(--good); }
  :global(.down) { color: var(--bad); }
</style>
