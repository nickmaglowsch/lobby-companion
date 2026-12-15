<script lang="ts">
  // Widgets de navegador do overlay (`web.rs`) nas configurações: endereço, nome, quando aparece, tecla,
  // tamanho e volume. Os campos de texto gravam no `change` (sobe até o formulário); botões gravam aqui.
  // Lugar, tamanho, fixar e volume também mudam pela barra do widget, que manda a lista nova.
  import { api } from "$lib/api";
  import { WEB_LIMIT, WEB_MAX, WEB_MIN, type WebWidget } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";

  const overlay = $derived(app.settings!.overlay);
  /** Widget esperando a tecla nova. */
  let capturing = $state<number | null>(null);
  /** Widget esperando a confirmação para remover. */
  let confirm = $state<number | null>(null);

  /** O endereço como o backend vai abrir (`web::parse_url`), ou null. */
  function webUrl(raw: string): string | null {
    const s = raw.trim();
    if (!s || /\s/.test(s)) return null;
    try {
      const u = new URL(s.includes("://") ? s : `https://${s}`);
      const h = u.hostname.replace(/\.$/, "").toLowerCase();
      if (!["http:", "https:"].includes(u.protocol) || u.username || u.password) return null;
      return !h || h === "localhost" || h.endsWith(".localhost") ? null : u.href;
    } catch {
      return null;
    }
  }

  const NAMES: Record<number, string> = { 8: "Backspace", 9: "Tab", 13: "Enter", 19: "Pause", 20: "Caps Lock", 32: "Space", 33: "Page Up", 34: "Page Down", 35: "End", 36: "Home", 45: "Insert", 46: "Delete", 106: "Num *", 107: "Num +", 109: "Num -", 110: "Num .", 111: "Num /", 144: "Num Lock", 145: "Scroll Lock", 186: ";", 187: "=", 188: ",", 189: "-", 190: ".", 191: "/", 192: "`", 219: "[", 220: "\\", 221: "]", 222: "'" };
  /** Nome da tecla (código virtual do Windows) com os modificadores. */
  function keyName(vk: number, mods: number): string {
    if (!vk) return t("web.hotkeyNone");
    const key = vk >= 112 && vk <= 135 ? `F${vk - 111}`
      : (vk >= 65 && vk <= 90) || (vk >= 48 && vk <= 57) ? String.fromCharCode(vk)
      : vk >= 96 && vk <= 105 ? `Num ${vk - 96}`
      : NAMES[vk] ?? `#${vk}`;
    return [mods & 1 && "Ctrl", mods & 2 && "Shift", mods & 4 && "Alt", key].filter(Boolean).join("+");
  }

  function add() {
    if (overlay.webs.length >= WEB_LIMIT) return;
    // O id sai daqui: o formulário guarda a lista que mandou, e um 0 viraria um id novo a cada gravação.
    const id = Math.max(0, ...overlay.webs.map((w) => w.id)) + 1;
    const w: WebWidget = { id, name: "", url: "", hotkey: 0, hotkeyMods: 0, pinned: true, volume: 50, pos: null, width: 400, height: 260 };
    overlay.webs.push(w);
    app.save();
  }
  function remove(id: number) {
    confirm = null;
    overlay.webs = overlay.webs.filter((w) => w.id !== id);
    app.save();
  }
  function setPinned(w: WebWidget, pinned: boolean) {
    w.pinned = pinned;
    app.save();
  }
  /** Endereço digitado: vira o que o widget abre (com `https://`), se for válido. */
  function fixUrl(w: WebWidget) {
    const u = webUrl(w.url);
    if (u) w.url = u;
  }
  function size(w: WebWidget) {
    const fit = (v: number, i: 0 | 1) => Math.round(Math.min(WEB_MAX[i], Math.max(WEB_MIN[i], Number.isFinite(v) ? v : WEB_MIN[i])));
    w.width = fit(w.width, 0);
    w.height = fit(w.height, 1);
  }
  function captureKey(e: KeyboardEvent, w: WebWidget) {
    if (capturing !== w.id) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") {
      capturing = null;
      return;
    }
    // Só o modificador: espera a tecla.
    if ([16, 17, 18, 91, 92].includes(e.keyCode)) return;
    const clear = e.keyCode === 8 || e.keyCode === 46;
    w.hotkey = clear ? 0 : e.keyCode;
    w.hotkeyMods = clear ? 0 : (e.ctrlKey ? 1 : 0) | (e.shiftKey ? 2 : 0) | (e.altKey ? 4 : 0);
    capturing = null;
    app.save();
  }
</script>

<div class="webs">
  <div class="head lc-card">
    <p>{t("web.intro")}</p>
    {#if !overlay.enabled}<p class="warn">{t("web.overlayOff")}</p>{/if}
    <p class="muted">{t("web.note")}</p>
    <div class="actions">
      <button class="primary" onclick={add} disabled={overlay.webs.length >= WEB_LIMIT} title={overlay.webs.length >= WEB_LIMIT ? t("web.limit", { n: WEB_LIMIT }) : ""}>{t("web.add")}</button>
      {#if overlay.webs.length}<button onclick={() => api.overlayEdit(true)}>{t("settings.overlayAdjust")}</button>{/if}
    </div>
  </div>
  {#each overlay.webs as w (w.id)}
    {@const bad = w.url.trim() !== "" && !webUrl(w.url)}
    <section class="web lc-card">
      <label class="field"><span class="lc-label">{t("web.url")}</span>
        <input type="url" bind:value={w.url} placeholder="https://open.spotify.com" spellcheck="false" autocomplete="off" class:bad onchange={() => fixUrl(w)} /></label>
      {#if bad}<span class="error">{t("web.badUrl")}</span>{/if}
      <div class="row">
        <label class="field"><span class="lc-label">{t("web.name")}</span>
          <input type="text" bind:value={w.name} maxlength="24" placeholder={webUrl(w.url) ? new URL(webUrl(w.url)!).hostname : ""} /></label>
        <div class="field"><span class="lc-label">{t("web.hotkey")}</span>
          <button type="button" class="key" class:on={capturing === w.id} onclick={() => (capturing = capturing === w.id ? null : w.id)} onkeydown={(e) => captureKey(e, w)} onblur={() => capturing === w.id && (capturing = null)}>
            {capturing === w.id ? t("web.hotkeyPress") : keyName(w.hotkey, w.hotkeyMods)}</button></div>
      </div>
      <div class="field"><span class="lc-label">{t("web.show")}</span>
        <div class="lc-seg show">
          <button type="button" aria-pressed={w.pinned} onclick={() => setPinned(w, true)}>{t("web.pinnedOpt")}</button>
          <button type="button" aria-pressed={!w.pinned} onclick={() => setPinned(w, false)}>{t("web.tabOpt")}</button>
        </div></div>
      <div class="row">
        <div class="field"><span class="lc-label">{t("web.size")}</span>
          <span class="size"><input type="number" min={WEB_MIN[0]} max={WEB_MAX[0]} step="10" bind:value={w.width} onchange={() => size(w)} aria-label={t("web.width")} />
            <span class="muted">×</span>
            <input type="number" min={WEB_MIN[1]} max={WEB_MAX[1]} step="10" bind:value={w.height} onchange={() => size(w)} aria-label={t("web.height")} /></span></div>
        <label class="field vol"><span class="lc-label">{t("web.volume")} · {w.volume}</span>
          <input type="range" min="0" max="100" step="5" bind:value={w.volume} /></label>
      </div>
      <div class="end">
        {#if confirm === w.id}
          <button class="danger" onclick={() => remove(w.id)}>{t("settings.deleteConfirm")}</button><button onclick={() => (confirm = null)}>{t("parts.no")}</button>
        {:else}
          <button onclick={() => (confirm = w.id)}>{t("web.remove")}</button>
        {/if}
      </div>
    </section>
  {/each}
</div>

<style>
  .webs { display: grid; gap: 12px; }
  .head { display: grid; gap: 8px; padding: 12px 14px; }
  .head p { margin: 0; font-size: var(--t-sm); line-height: 1.45; }
  .muted { color: var(--muted); }
  .warn { color: var(--bad); }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
  .web { display: grid; gap: 10px; padding: 12px 14px; min-width: 0; }
  .row { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 12px; align-items: end; }
  .show { display: flex; flex-wrap: nowrap; justify-self: start; max-width: 100%; }
  .show > button { overflow: hidden; text-overflow: ellipsis; }
  .field { display: grid; gap: 4px; min-width: 0; }
  .field input[type="url"], .field input[type="text"] { min-width: 0; width: 100%; box-sizing: border-box; }
  input.bad { border-color: var(--bad); }
  .error { color: var(--bad); font-size: var(--t-xs); margin-top: -6px; }
  .key { justify-self: start; min-width: 120px; text-align: start; font-variant-numeric: tabular-nums; }
  .key.on { border-color: var(--gold); color: var(--gold); }
  .size { display: flex; align-items: center; gap: 6px; }
  .size input { width: 76px; min-width: 0; }
  .vol input { padding: 0; min-width: 0; }
  .end { display: flex; justify-content: flex-end; gap: 6px; }
  .danger { color: var(--bad); border-color: var(--bad); }
  @media (max-width: 560px) { .row { grid-template-columns: minmax(0, 1fr); } }
</style>
