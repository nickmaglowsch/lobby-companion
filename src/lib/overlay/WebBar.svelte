<script lang="ts">
  // Barra de um widget de navegador (`web.rs`): esta página fica em cima da página externa, na mesma
  // janela, e só aparece com o mouse em cima (ou no modo de ajuste). Arrastar pelo nome; voltar,
  // início, recarregar, volume, fixar/só no placar, esconder e a alça do tamanho (as bordas da janela
  // também mudam o tamanho). `data-lc-safe` com cores fixas: tema nenhum some com os botões.
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import type { WebBarState } from "$lib/types";
  import { mocked, webId } from "$lib/env";
  import { setLocale, t } from "$lib/i18n/index.svelte";

  let s = $state<WebBarState | null>(null);
  let volume = $state(50);
  /** Último volume com som (o botão de mudo volta para ele). */
  let lastVolume = 50;
  let sliding = false;
  const win = mocked ? null : import("@tauri-apps/api/window").then((m) => m.getCurrentWindow());

  function take(x: WebBarState) {
    s = x;
    if (!sliding) volume = x.volume;
    if (x.volume > 0) lastVolume = x.volume;
  }

  onMount(() => {
    document.documentElement.classList.add("overlay", "webbar");
    api.snapshot().then((x) => setLocale(x.locale)).catch(() => {});
    const un = api.onWebState((x) => void (x.id === webId && take(x)));
    api.webState(webId).then((x) => void (x && !s && take(x))).catch(() => {});
    return () => void un.then((f) => f());
  });

  /** Volume mandado no máximo a cada 80 ms enquanto arrasta. */
  let timer: ReturnType<typeof setTimeout> | null = null;
  function sendVolume(v: number) {
    volume = v;
    if (v > 0) lastVolume = v;
    if (timer) return;
    timer = setTimeout(() => {
      timer = null;
      api.webSet(webId, { volume }).catch(() => {});
    }, 80);
  }
  const togglePin = () => s && api.webSet(webId, { pinned: !s.pinned }).catch(() => {});
  const act = (a: "back" | "home" | "reload" | "hide") => api.webAction(webId, a).catch(() => {});
  function resize(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    win?.then((w) => w.startResizeDragging("SouthEast"));
  }
  const host = $derived.by(() => {
    try {
      return s ? new URL(s.url).hostname.replace(/^www\./, "") : "";
    } catch {
      return "";
    }
  });
  const label = $derived(s ? s.name || s.title || host : "");
  const ICON = {
    back: "M10 3.5L5.5 8l4.5 4.5",
    home: "M2.5 7.5L8 3l5.5 4.5M4 6.5V13h3V9.5h2V13h3V6.5",
    reload: "M13 8a5 5 0 11-1.5-3.5M13 2v3h-3",
    pin: "M6 2.5h4l-.6 4 2.1 2H4.5l2.1-2zM8 8.5v5",
    hide: "M3.5 3.5l9 9M12.5 3.5l-9 9",
    speaker: "M2.5 6h2.5l3-2.5v9L5 10H2.5z",
    wave: "M10.5 5.5a3.5 3.5 0 010 5M12.3 3.8a6 6 0 010 8.4",
    muted: "M10.5 6l3.5 4M14 6l-3.5 4",
    grip: "M13 7l-6 6M13 10.5L10.5 13",
  } as const;
</script>

<!-- Sem o menu do WebView2 no botão direito, como no overlay. -->
<svelte:window oncontextmenu={(e) => e.preventDefault()} />

{#if s}
  <div class="bar" class:on={s.hover || s.edit} data-lc-safe dir="ltr">
    <span class="drag" data-tauri-drag-region="deep" title={`${t("web.drag")}\n${s.url}`}>
      <svg class="dots" viewBox="0 0 16 16" aria-hidden="true"><path d="M6 4h.01M10 4h.01M6 8h.01M10 8h.01M6 12h.01M10 12h.01" /></svg>
      <span class="name">{label}</span>
    </span>
    <button onclick={() => act("back")} title={t("web.back")} aria-label={t("web.back")}><svg viewBox="0 0 16 16"><path d={ICON.back} /></svg></button>
    <button class="wide" onclick={() => act("home")} title={t("web.home")} aria-label={t("web.home")}><svg viewBox="0 0 16 16"><path d={ICON.home} /></svg></button>
    <button class="wide" onclick={() => act("reload")} title={t("web.reload")} aria-label={t("web.reload")}><svg viewBox="0 0 16 16"><path d={ICON.reload} /></svg></button>
    <span class="vol">
      <button onclick={() => sendVolume(volume > 0 ? 0 : lastVolume || 50)} title={t("web.mute")} aria-label={t("web.mute")}>
        <svg viewBox="0 0 16 16"><path d={ICON.speaker} /><path d={volume > 0 ? ICON.wave : ICON.muted} /></svg>
      </button>
      <input type="range" min="0" max="100" step="1" value={volume} title={`${t("web.volume")}: ${volume}`} aria-label={t("web.volume")}
        oninput={(e) => sendVolume(+e.currentTarget.value)}
        onpointerdown={() => (sliding = true)} onpointerup={() => (sliding = false)} />
    </span>
    <button class:pinned={s.pinned} onclick={togglePin} title={t(s.pinned ? "web.pinned" : "web.tabOnly")} aria-label={t(s.pinned ? "web.pinned" : "web.tabOnly")} aria-pressed={s.pinned}>
      <svg viewBox="0 0 16 16"><path d={ICON.pin} /></svg>
    </button>
    <button onclick={() => act("hide")} title={t("web.hide")} aria-label={t("web.hide")}><svg viewBox="0 0 16 16"><path d={ICON.hide} /></svg></button>
    <span class="grip" role="separator" aria-label={t("web.resize")} title={t("web.resize")} onpointerdown={resize}><svg viewBox="0 0 16 16"><path d={ICON.grip} /></svg></span>
  </div>
{/if}

<style>
  /* A janela é transparente: sem a barra à vista, nada aparece por cima da página. */
  :global(html.webbar), :global(html.webbar body) { background: transparent !important; overflow: hidden; margin: 0; }
  .bar {
    position: fixed; inset: 0 0 auto; height: 28px; display: flex; align-items: center; gap: 2px; padding: 0 2px 0 4px; box-sizing: border-box;
    background: rgb(9 13 19 / 0.94); border: 1px solid rgb(200 170 110 / 0.5); border-bottom: none; border-radius: 6px 6px 0 0;
    color: #e6dfd0; font: 12px/1 "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif; user-select: none;
    opacity: 0; transition: opacity 120ms;
  }
  .bar.on { opacity: 1; }
  .drag { flex: 1 1 auto; min-width: 0; height: 100%; display: flex; align-items: center; gap: 4px; cursor: grab; }
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: #c8aa6e; font-weight: 600; }
  svg { width: 14px; height: 14px; fill: none; stroke: currentColor; stroke-width: 1.4; stroke-linecap: round; stroke-linejoin: round; flex: none; }
  .dots { stroke-width: 2.4; color: #8a8576; }
  button {
    flex: none; display: grid; place-items: center; width: 24px; height: 22px; padding: 0; margin: 0;
    background: none; border: 1px solid transparent; border-radius: 4px; color: #cfc8b8; cursor: pointer; font: inherit;
  }
  button:hover { background: rgb(255 255 255 / 0.08); border-color: rgb(200 170 110 / 0.6); color: #f0e6d2; }
  button.pinned { color: #c8aa6e; background: rgb(200 170 110 / 0.16); }
  button:focus-visible { outline: 2px solid #c8aa6e; outline-offset: 0; }
  .vol { flex: none; display: flex; align-items: center; }
  .vol input { width: 64px; height: 14px; margin: 0 4px 0 0; padding: 0; accent-color: #c8aa6e; background: none; border: none; cursor: pointer; }
  .grip { flex: none; display: grid; place-items: center; width: 20px; height: 100%; color: #8a8576; cursor: nwse-resize; }
  .grip:hover { color: #c8aa6e; }
  /* Estreito: sai primeiro o que tem outro caminho (o início e o recarregar ficam com o voltar). */
  @media (max-width: 300px) { .wide { display: none; } .vol input { width: 44px; } }
</style>
