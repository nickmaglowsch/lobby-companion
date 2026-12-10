<script lang="ts">
  // Barra do topo, igual em todas as telas e layouts: conexão, menu, busca e configurações. As telas
  // da seleção têm uma segunda linha, com o que é do layout (`children`) e o modo de jogo.
  // A janela não tem a moldura do Windows: a barra arrasta a janela (clique duplo maximiza; botões,
  // campos e itens de lista não arrastam) e guarda o canto dos botões da janela (`WindowControls`).
  import { onMount, type Snippet } from "svelte";
  import { api, phaseName } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import logo from "$lib/assets/logo.png";
  import { t } from "$lib/i18n/index.svelte";
  import { theme } from "$lib/theme/theme.svelte";
  import ModeSelect from "./ModeSelect.svelte";
  import Nav from "./Nav.svelte";
  import NavIcon from "./NavIcon.svelte";
  import Search from "./Search.svelte";

  let { children, sub = false, search = true }: { children?: Snippet; sub?: boolean; search?: boolean } = $props();
  // Cliente aberto e parado (fase `None`) não tem texto: a marca colorida já diz que está conectado.
  const idle = $derived(!!app.snap?.connected && (!app.snap.phase || app.snap.phase === "None"));
  const status = $derived(app.snap?.connected ? phaseName(app.snap.phase) : t("common.clientClosed"));
  const conn = $derived(!app.snap?.connected ? t("common.clientClosedLong") : idle ? t("topBar.connected") : `${t("topBar.connected")} · ${status}`);
  // Fora da seleção, a fase (na fila, partida encontrada, em jogo, cliente fechado) em texto ao lado
  // da marca. Na seleção, a segunda linha já mostra as etapas; sem `children`, ela já mostra a fase.
  const chip = $derived(!idle && !app.snap?.inChampSelect && !(sub && !children));

  // Quando o menu não cabe (janela estreita, botões da janela, idioma de palavras longas, tema de
  // letra maior), a barra se aperta por etapas até ele caber, sem cortar aba nenhuma:
  // 1 = a busca vira só a lupa (abre por cima do menu ao focar), 2 = abas mais justas,
  // 3 = as abas fora da atual ficam só com o ícone (nome na dica), 4 = reticências na atual.
  // Antes disso (0) a busca encolhe até 100 px. Sempre medido de novo a partir do 0: a janela pode
  // ter crescido. Com o menu ao lado (barra em coluna) não há etapa (`data-fit` some).
  // A fase ao lado da marca (`chip`) é a primeira a sair: no 0, se não couber com ela, tenta sem ela
  // (`data-chip` some); dali em diante, fica sem.
  let bar = $state<HTMLDivElement>();
  let fit = $state(0);
  const MAX_FIT = 4;
  // Cabe: o menu não rola e nada passa da área da barra (o fim dela é o vão dos botões da janela).
  function fits(el: HTMLElement, nav: HTMLElement) {
    if (nav.scrollWidth > nav.clientWidth) return false;
    const r = el.getBoundingClientRect();
    const cs = getComputedStyle(el);
    const start = r.left + parseFloat(cs.paddingLeft) - 0.5;
    const end = r.right - parseFloat(cs.paddingRight) + 0.5;
    return [...el.children].every((k) => {
      const b = k.getBoundingClientRect();
      // Escondido (a fase sem `data-chip`) não ocupa lugar.
      if (!b.width && !b.height) return true;
      return b.left >= start && b.right <= end;
    });
  }
  function measure() {
    const el = bar;
    const nav = el?.querySelector<HTMLElement>("[data-ui=nav]");
    if (!el || !nav) return;
    let level = -1;
    // Sem transição enquanto mede (um tema pode animar o tamanho das abas): a medida é a final.
    el.dataset.measuring = "";
    delete el.dataset.chip;
    if (getComputedStyle(el).flexDirection !== "column") {
      // A fase não pode custar largura à busca: com ela, a busca tem que ficar do tamanho que teria sem.
      const box = el.querySelector<HTMLElement>("[data-ui=search]");
      el.dataset.fit = "0";
      const alone = box?.getBoundingClientRect().width ?? 0;
      if (chip) el.dataset.chip = "";
      if (box && box.getBoundingClientRect().width < alone - 0.5) delete el.dataset.chip;
      for (level = 0; level < MAX_FIT; level++) {
        el.dataset.fit = String(level);
        if (fits(el, nav)) break;
        if (level === 0 && el.dataset.chip !== undefined) {
          delete el.dataset.chip;
          if (fits(el, nav)) break;
        }
      }
      el.dataset.fit = String(level);
    } else delete el.dataset.fit;
    delete el.dataset.measuring;
    fit = level;
  }
  // A fase muda de texto (ou aparece) sem a barra mudar de tamanho: mede de novo.
  $effect(() => {
    void chip;
    void status;
    measure();
  });
  onMount(() => {
    const el = bar;
    const nav = el?.querySelector<HTMLElement>("[data-ui=nav]");
    if (!el || !nav) return;
    // A barra muda com a janela; cada aba, com o idioma, o tema e as fontes; a lista, com a aba Partida.
    // Mede no próprio aviso do ResizeObserver (depois do layout, antes de desenhar): sem um quadro com
    // a etapa errada. A medida é estável, então trocar de etapa ali não gera outro aviso.
    const size = new ResizeObserver(measure);
    const watch = () => {
      size.disconnect();
      size.observe(el);
      for (const b of nav.children) size.observe(b);
    };
    const list = new MutationObserver(watch);
    list.observe(nav, { childList: true, subtree: true, characterData: true });
    watch();
    document.fonts?.ready.then(measure);
    return () => {
      size.disconnect();
      list.disconnect();
    };
  });
</script>

<header>
  <div class="bar" bind:this={bar} data-fit={fit < 0 ? undefined : fit} data-ui="topbar" data-tauri-drag-region="deep">
    <!-- Marca do app (o tema pode trocar, `effects.logo`); cinza com o cliente fechado. -->
    <span class="logo" data-ui="logo" data-off={app.snap?.connected ? undefined : ""} role="img" aria-label={conn} title={conn}>
      {#if theme.t.effects.logo === "none"}<img src={logo} alt="" draggable="false" />{/if}
    </span>
    {#if chip}<span class="state" title={conn}>{status}</span>{/if}
    <Nav compact={fit >= 3} />
    <span class="grow"></span>
    {#if search}<Search width={150} />{/if}
    <button class="icon" title={t("themes.open")} aria-label={t("themes.open")} onclick={() => api.openStudio()}><NavIcon name="themes" size={15} /></button>
    <button class="icon" title={t("parts.settings")} aria-label={t("parts.settings")} onclick={() => (app.settingsOpen = true)}>⚙</button>
  </div>
  {#if sub}
    <div class="sub" data-ui="subbar">
      {#if children}{@render children()}{:else}<span class="phase">{status}</span>{/if}
      <span class="grow"></span>
      <ModeSelect />
    </div>
  {/if}
</header>

<style>
  header { background: var(--topbar-bg); background-image: var(--topbar-image); border-bottom: 1px solid var(--line); min-width: 0; }
  .bar, .sub { display: flex; align-items: center; gap: 8px; padding: 0 12px; min-width: 0; }
  .bar { height: 44px; }
  :global(html[data-caption]) .bar { padding-inline-end: calc(4px + var(--caption-w)); }
  .sub { height: 34px; padding-bottom: 4px; box-sizing: border-box; }
  .logo { width: var(--logo-size); height: var(--logo-size); flex: none; background-image: var(--logo-image); background-position: center; background-size: contain; background-repeat: no-repeat; transition: filter var(--speed), opacity var(--speed); }
  .logo img { display: block; width: 100%; height: 100%; object-fit: contain; }
  .logo[data-off] { filter: grayscale(1); opacity: 0.5; }
  .phase { color: var(--muted); font-size: var(--t-sm); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .grow { flex: 1; }
  /* Fase ao lado da marca: só com `data-chip` (a medida da barra tira quando aperta). */
  .state { display: none; flex: none; max-width: 11em; color: var(--muted); font-size: var(--t-xs); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bar:global([data-chip]) .state { display: block; }
  :global([data-ui="topbar"][data-measuring]), :global([data-ui="topbar"][data-measuring] *) { transition: none !important; }
  .icon { display: grid; place-items: center; width: 28px; height: 28px; padding: 0; font-size: var(--t-lg); flex: none; }
  /* Menu ao lado: a barra vira uma coluna fixa e a página recua (na janela estreita continua em cima). */
  @media (min-width: 641px) {
    :global(html[data-nav="side"] body) { padding-inline-start: var(--rail); }
    :global([data-nav="side"]) header { background: none; }
    :global([data-nav="side"]) header:not(:has(.sub)) { border: none; }
    :global([data-nav="side"]) .bar, :global(html[data-caption][data-nav="side"]) .bar { position: fixed; z-index: 6; inset-block: 0; inset-inline-start: 0; width: var(--rail); height: auto; box-sizing: border-box; flex-direction: column; align-items: flex-start; padding: 16px 10px 12px; gap: 10px; background: var(--topbar-bg); background-image: var(--topbar-image); border-inline-end: 1px solid var(--line); }
    :global([data-nav="side"]) .bar .logo { margin-inline-start: 6px; }
    :global([data-nav="side"]) .sub { height: 40px; padding-top: 4px; }
  }
</style>
