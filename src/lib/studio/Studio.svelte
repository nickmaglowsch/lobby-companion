<script lang="ts">
  // Estúdio de temas: a lista à esquerda, a prévia de todas as telas no meio e os campos à direita.
  // Não veste o tema: continua usável mesmo com um tema ilegível.
  import { onMount } from "svelte";
  import { api } from "$lib/api";
  import { t } from "$lib/i18n/index.svelte";
  import { assetUrl } from "$lib/theme/apply";
  import { CUSTOM_LOOK, cssProblem, isFont, normalize, OVERLAY_STYLE, SPEC, WIDGETS, compact, type Field, type Node, type Section, type Theme, type Values } from "$lib/theme/schema";
  import FieldInput from "./FieldInput.svelte";
  import Frame from "./Frame.svelte";
  import { SCREENS } from "./screens";
  import { studio } from "./state.svelte";
  import { MIN_DESCRIPTION, store } from "./store.svelte";
  import StoreGrid from "./StoreGrid.svelte";

  // `raw`: os botões comparam pela identidade com os objetos de `SCREENS`, e um proxy nunca é igual.
  let current = $state.raw(SCREENS[0]);
  let gallery = $state(false);
  let move = $state(false);
  let scene = $state(0);
  let filter = $state("");
  let panel = $state<"look" | "overlay" | "code" | "ai">("look");
  let dropping = $state<string | null>(null);
  let importing = $state(false);
  let pasted = $state("");
  let request = $state("");
  let answer = $state("");
  let json = $state("");
  let jsonError = $state("");

  const size = $derived<[number, number]>(((studio.trial ?? studio.draft).app.window as [number, number] | null) ?? [720, 636]);
  const groups = ["window", "draft", "overlay"] as const;

  onMount(() => {
    void studio.init();
    // Uma IA pode estar salvando na pasta: olha de novo enquanto a janela está à vista.
    const poll = setInterval(() => document.visibilityState === "visible" && studio.ready && void studio.refresh(), 1500);
    const onMessage = (e: MessageEvent) => {
      // A prévia do overlay manda a posição arrastada ("lc-pos") e o tamanho da alça do canto ("lc-scale").
      const kind = e.data?.kind;
      if (e.origin !== location.origin || (kind !== "lc-pos" && kind !== "lc-scale") || studio.trial) return;
      const { place, pos, scale } = e.data as { place: string; pos?: [number, number]; scale?: number };
      const custom = place.startsWith("custom:") ? studio.draft.overlay.custom.find((x) => `custom:${x.id}` === place) : undefined;
      const target = custom ?? (Object.hasOwn(WIDGETS, place) ? studio.draft.overlay.widgets[place] : undefined);
      if (!target) return;
      if (kind === "lc-pos" && pos) target.pos = pos;
      else if (kind === "lc-scale" && typeof scale === "number" && Number.isFinite(scale)) (custom ? custom.style : (target as Values)).scale =Math.min(2.5, Math.max(0.5, scale));
    };
    window.addEventListener("message", onMessage);
    const key = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.key.toLowerCase() === "s") (e.preventDefault(), store.open || void studio.save());
    };
    window.addEventListener("keydown", key);
    const leave = (e: BeforeUnloadEvent) => studio.dirty && e.preventDefault();
    window.addEventListener("beforeunload", leave);
    return () => {
      clearInterval(poll);
      window.removeEventListener("message", onMessage);
      window.removeEventListener("keydown", key);
      window.removeEventListener("beforeunload", leave);
    };
  });

  // Cada mudança vai para as prévias (no máximo uma vez por quadro).
  let raf = 0;
  $effect(() => {
    void studio.trial;
    JSON.stringify(studio.draft);
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(() => studio.send());
  });
  $effect(() => {
    if (store.open && studio.rows) void store.hashes();
  });
  // O JSON acompanha o rascunho enquanto você não está escrevendo nele.
  let jsonFocus = $state(false);
  $effect(() => {
    const now = JSON.stringify(compact($state.snapshot(studio.draft) as Theme), null, 2);
    if (!jsonFocus) json = now;
  });
  function applyJson(text: string) {
    try {
      const r = normalize(JSON.parse(text));
      jsonError = [...r.errors, ...r.warnings].join("\n");
      // O nome do arquivo é o id: trocar o id é duplicar.
      if (r.theme) studio.draft = { ...r.theme, id: studio.draft.id };
    } catch (e) {
      jsonError = String(e);
    }
  }

  const shown = (spec: Section, prefix: string) =>
    Object.entries(spec).filter(([k, f]) => !filter.trim() || `${prefix} ${k} ${f.doc}`.toLowerCase().includes(filter.trim().toLowerCase()));
  const values = (k: string) => (studio.draft as unknown as Record<string, Values>)[k];
  /** Campos digitados errado não entram (o validador devolve o padrão; aqui fica o valor de antes). */
  function setField(target: Values, k: string, f: Field, v: unknown) {
    if (f.kind === "css" && (typeof v !== "string" || !v.trim() || cssProblem(v, true))) return studio.say(t("themes.invalid"));
    const probe = normalize({ format: studio.draft.format, id: "x", name: "x", overlay: { style: {}, widgets: {} }, ...wrap(k, f, v) });
    if (probe.warnings.length && !/clamped|added/.test(probe.warnings.join())) return studio.say(probe.warnings[0]);
    target[k] = (f.kind === "number" ? Math.min(f.max, Math.max(f.min, Number(v) || 0)) : v) as Values[string];
  }
  /** Põe o valor no primeiro lugar da `SPEC` que tem este mesmo campo, para o validador olhar. */
  function wrap(k: string, f: Field, v: unknown): object {
    for (const [s, spec] of Object.entries(SPEC)) if (spec[k] === f) return { [s]: { [k]: v } };
    if (OVERLAY_STYLE[k] === f) return { overlay: { style: { [k]: v } } };
    for (const [w, spec] of Object.entries(WIDGETS)) if (spec[k] === f) return { overlay: { widgets: { [w]: { [k]: v } } } };
    return { overlay: { custom: [{ id: "x", style: { [k]: v }, node: { type: "text", text: "x" } }] } };
  }

  // ----- janelinhas próprias -----
  const PRESETS: Record<string, Node> = {
    text: { type: "text", text: "{cs.perMin} CS/min · {time}" },
    ring: { type: "row", gap: 8, children: [{ type: "ring", value: "cs.perMin", max: 10, size: 52 }, { type: "col", gap: 0, children: [{ type: "text", text: "CS/min", size: 10, color: "muted", upper: true }, { type: "text", text: "{cs.total}", size: 18, weight: 800 }] }] },
    versus: { type: "col", gap: 3, children: [{ type: "text", text: "{versus.tier}", size: 10, color: "accent", upper: true }, { type: "row", gap: 10, children: [{ type: "text", text: "CS {versus.cs.mine}/{versus.cs.reference}" }, { type: "bar", value: "versus.cs.mine", max: 200, width: 70 }] }] },
    gold: { type: "row", gap: 8, children: [{ type: "text", text: "{gold.diff}", color: "gold", size: 18 }, { type: "line", width: 110, height: 30 }] },
  };
  function addWidget(preset: string) {
    let n = 1;
    while (studio.draft.overlay.custom.some((c) => c.id === `${preset}-${n}`)) n++;
    const style = Object.fromEntries(Object.entries(CUSTOM_LOOK).map(([k, f]) => [k, f.def])) as Values;
    studio.draft.overlay.custom.push({ id: `${preset}-${n}`, when: preset === "gold" ? "tab" : "always", pos: [0.4, 0.1 + 0.06 * studio.draft.overlay.custom.length], style, node: structuredClone(PRESETS[preset]) });
    current = SCREENS.find((s) => s.id === "ov-tab")!;
    gallery = false;
  }
  function setNode(i: number, text: string) {
    try {
      const r = normalize({ format: studio.draft.format, id: "x", name: "x", assets: $state.snapshot(studio.draft.assets), overlay: { custom: [{ id: "x", node: JSON.parse(text) }] } });
      const n = r.theme?.overlay.custom[0]?.node;
      if (n && !r.warnings.length) studio.draft.overlay.custom[i].node = n;
      else studio.say(r.warnings[0] ?? t("themes.invalid"));
    } catch (e) {
      studio.say(String(e));
    }
  }

  // ----- arquivos do tema e de fora -----
  async function addAsset(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    const svg = file.name.toLowerCase().endsWith(".svg");
    const data = svg ? (await file.text()).replace(/^\s*<\?xml[^>]*>\s*/, "").trim() : await new Promise<string>((ok) => {
      const r = new FileReader();
      r.onload = () => ok(String(r.result).replace(/^data:[^;]*;/, /\.woff2$/i.test(file.name) ? "data:font/woff2;" : `data:${file.type};`));
      r.readAsDataURL(file);
    });
    const id = file.name.toLowerCase().replace(/\.[^.]*$/, "").replace(/[^a-z0-9]+/g, "-").replace(/^[^a-z]+|-+$/g, "").slice(0, 24) || "asset";
    const r = normalize({ format: studio.draft.format, id: "x", name: "x", assets: { [id]: data } });
    if (r.theme?.assets[id]) studio.draft.assets[id] = r.theme.assets[id];
    else studio.say(r.warnings[0] ?? t("themes.invalid"));
  }
  async function openFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (file) await studio.receive(file.size > 4_000_000 ? "" : await file.text());
  }
  function setCss(k: "css" | "overlayCss", text: string) {
    const p = text.trim() ? cssProblem(text) : null;
    if (p) studio.say(`${k}: ${p}`);
    else studio.draft[k] = text.trim() ? text : "";
  }
  /** Trocar de tema com mudanças por salvar pede um segundo clique. */
  let leaving = $state("");
  function open(id: string, th: Theme | null) {
    if (!th) return;
    // Voltar da loja para o tema que já estava aberto não perde nada.
    if (store.open && id === studio.draft.id) return store.close();
    if (studio.dirty && leaving !== id) {
      leaving = id;
      return studio.say(t("themes.unsaved"));
    }
    leaving = "";
    store.close();
    studio.load(th);
  }
</script>

{#snippet section(title: string, spec: Section, target: Values, prefix: string, isOpen = false)}
  {@const list = shown(spec, prefix)}
  {#if list.length}
    <details open={isOpen || !!filter.trim()}>
      <summary>{title}</summary>
      {#each list as [k, f] (k)}<FieldInput name={k} {f} value={target[k]} set={(v) => setField(target, k, f, v)} />{/each}
    </details>
  {/if}
{/snippet}

<div class="studio" class:wide={store.open && !studio.trial}>
  <aside>
    <h1>{t("themes.title")}</h1>
    <button class="shop" class:on={store.open} aria-pressed={store.open} onclick={() => (store.open && !studio.trial ? store.close() : store.show())}>{t("store.title")}</button>
    <div class="list">
      {#each studio.rows as r (r.id)}
        {@const c = r.theme?.colors}
        <div class="row" class:on={!store.open && studio.draft.id === r.id}>
          <button class="pick" onclick={() => open(r.id, r.theme)} disabled={!r.theme} title={r.errors.join("\n") || r.theme?.description}>
            <span class="swatch">{#if c}{#each ["bg", "panel", "accent", "good", "bad"] as k (k)}<i style:background={c[k] as string}></i>{/each}{/if}</span>
            <span class="nm"><b>{r.theme?.name ?? r.id}</b>
              <small class:err={!r.theme}>{r.errors[0] ?? [studio.active === r.id ? t("themes.active") : "", r.builtin ? t("themes.builtin") : r.theme?.author].filter(Boolean).join(" · ")}</small></span>
          </button>
          {#if !r.builtin}
            <button class="x" aria-label={t("parts.delete")} title={t("parts.delete")} onclick={() => (dropping === r.id ? ((dropping = null), studio.remove(r.id)) : (dropping = r.id))}>{dropping === r.id ? t("settings.deleteConfirm") : "✕"}</button>
          {/if}
        </div>
      {/each}
    </div>
    <div class="acts">
      <button onclick={() => (store.close(), studio.blank())}>{t("themes.new")}</button>
      <button disabled={store.open} onclick={() => studio.duplicate()}>{t("themes.duplicate")}</button>
      <button onclick={() => (importing = !importing)} aria-expanded={importing}>{t("themes.import")}</button>
      <button onclick={() => api.openThemesFolder()}>{t("themes.folder")}</button>
    </div>
    {#if importing}
      <div class="import">
        <textarea rows="4" bind:value={pasted} placeholder={t("themes.pasteHint")} spellcheck="false"></textarea>
        <div class="acts">
          <button disabled={!pasted.trim()} onclick={() => studio.receive(pasted).then(() => (pasted = ""))}>{t("themes.read")}</button>
          <label class="file">{t("themes.fromFile")}<input type="file" accept=".json,.lctheme,.txt" onchange={openFile} /></label>
        </div>
      </div>
    {/if}
  </aside>

  <main class:grid={store.open && !studio.trial}>
    {#if store.open && !studio.trial}
      <StoreGrid />
    {:else}
    <div class="bar">
      {#each groups as g (g)}
        <div class="tabs" role="group" aria-label={t(`themes.group.${g}`)}>
          <span>{t(`themes.group.${g}`)}</span>
          {#each SCREENS.filter((s) => s.group === g) as s (s.id)}
            <button class:on={!gallery && current === s} aria-pressed={!gallery && current === s} onclick={() => ((current = s), (gallery = false))}>{s.label()}</button>
          {/each}
        </div>
      {/each}
      <div class="tabs">
        <button class:on={gallery} aria-pressed={gallery} onclick={() => (gallery = !gallery)}>{t("themes.gallery")}</button>
        <button onclick={() => (scene = (scene + 1) % 3)}>{t("themes.scene")}</button>
        {#if !gallery && current.movable && !studio.trial}<label><input type="checkbox" bind:checked={move} /> {t("themes.move")}</label>{/if}
      </div>
    </div>
    {#if studio.ready}
      {#if gallery}
        <div class="gallery">
          {#each SCREENS as s (s.id)}
            <button class="thumb" onclick={() => ((current = s), (gallery = false))}><Frame {s} {size} {scene} fit="width" clickable={false} lazy /><span>{t(`themes.group.${s.group}`)} · {s.label()}</span></button>
          {/each}
        </div>
      {:else}
        <div class="stage"><Frame s={current} {size} {scene} move={move && !studio.trial} /></div>
      {/if}
    {/if}
    {/if}
    <footer>
      <span class="msg" role="status">{studio.message}</span>
      {#if studio.trial && store.item}
        {@const status = store.status(store.item)}
        <button onclick={() => store.back()}>{t("store.back")}</button>
        {#if status !== "same"}<button onclick={() => store.add(false, true)}>{t(store.replacing ? "store.replace" : status === "differs" ? "store.update" : "store.get")}</button>{/if}
        {#if !store.replacing}<button class="go" disabled={status === "same" && studio.active === store.item.id} onclick={() => store.add(true, true)}>{t(status === "same" ? "themes.use" : "store.getUse")}</button>{/if}
      {:else if !store.open}
      {#if studio.dirty}<span class="dot">● {t("themes.dirty")}</span>{/if}
      <button disabled={!studio.dirty} onclick={() => studio.revert()}>{t("themes.revert")}</button>
      <button onclick={() => studio.copyCode()}>{t("themes.share")}</button>
      <button onclick={() => studio.exportFile()}>{t("themes.export")}</button>
      {#if !studio.isBuiltin}<button onclick={() => store.startPublish()}>{t("store.publish")}</button>{/if}
      <button disabled={!studio.dirty && !studio.isBuiltin} onclick={() => studio.save()}>{studio.isBuiltin ? t("themes.saveCopy") : t("themes.save")}</button>
      <button class="go" disabled={studio.active === studio.draft.id && !studio.dirty} onclick={() => studio.use()}>{t("themes.use")}</button>
      {/if}
    </footer>
  </main>

  {#if studio.trial && store.item}
    {@const th = studio.trial}
    <section class="edit">
      <div class="body about">
        <h2>{th.name}</h2>
        <p class="hint">{t("store.by", { author: th.author })}{store.item.updated ? ` · ${store.item.updated}` : ""}</p>
        <p>{th.description}</p>
        {#if store.status(store.item) !== "new"}<p class="hint">{t(store.status(store.item) === "same" ? "store.installed" : "store.differs")}</p>{/if}
        {#if th.css || th.overlayCss}
          <p class="warn">{t("themes.cssWarn")}</p>
          <details><summary>CSS</summary><pre>{[th.css, th.overlayCss].filter(Boolean).join("\n\n")}</pre></details>
          <div class="acts"><button onclick={() => store.add(false, false)}>{t(store.replacing ? "store.replace" : "themes.addNoCss")}</button></div>
        {/if}
        <p><button class="lnk" onclick={() => store.report()}>{t("store.report")}</button></p>
      </div>
    </section>
  {:else if !store.open}
  <section class="edit">
    <div class="modes" role="tablist">
      {#each ["look", "overlay", "code", "ai"] as const as p (p)}<button role="tab" aria-selected={panel === p} class:on={panel === p} onclick={() => (panel = p)}>{t(`themes.panel.${p}`)}</button>{/each}
    </div>
    <div class="body">
      {#if panel === "look" || panel === "overlay"}
        <input class="filter" placeholder={t("themes.filter")} aria-label={t("themes.filter")} bind:value={filter} />
      {/if}
      {#if panel === "look"}
        <div class="meta">
          <label>{t("themes.name")}<input maxlength="40" value={studio.draft.name} onchange={(e) => (studio.draft.name = e.currentTarget.value.trim() || studio.draft.name)} /></label>
          <label>{t("themes.author")}<input maxlength="40" bind:value={studio.draft.author} /></label>
          <label>{t("themes.description")}<input maxlength="200" bind:value={studio.draft.description} /></label>
        </div>
        {#each Object.entries(SPEC) as [k, spec] (k)}{@render section(t(`themes.sec.${k}`), spec, values(k), k, k === "colors")}{/each}
      {:else if panel === "overlay"}
        <p class="hint">{t("themes.overlayHint")} <button class="lnk" onclick={() => api.resetOverlayPos().then(() => studio.say(t("themes.posReset")))}>{t("themes.usePos")}</button></p>
        {@render section(t("themes.sec.style"), OVERLAY_STYLE, studio.draft.overlay.style, "style", true)}
        {#each Object.entries(WIDGETS) as [k, spec] (k)}{@render section(t(`themes.widget.${k}`), spec, studio.draft.overlay.widgets[k], k)}{/each}
        <details open>
          <summary>{t("themes.custom")}</summary>
          <p class="hint">{t("themes.customHint")}</p>
          <div class="acts">{#each Object.keys(PRESETS) as p (p)}<button onclick={() => addWidget(p)}>+ {p}</button>{/each}</div>
          {#each studio.draft.overlay.custom as c, i (c.id)}
            <div class="own">
              <div class="ohead"><b>{c.id}</b>
                <select bind:value={c.when} aria-label="when"><option value="always">always</option><option value="tab">tab</option></select>
                <button aria-label={t("parts.delete")} onclick={() => studio.draft.overlay.custom.splice(i, 1)}>✕</button></div>
              <textarea rows="5" spellcheck="false" aria-label="node" value={JSON.stringify(c.node, null, 1)} onchange={(e) => setNode(i, e.currentTarget.value)}></textarea>
              {@render section(t("themes.sec.style"), CUSTOM_LOOK, c.style, c.id)}
            </div>
          {/each}
        </details>
      {:else if panel === "code"}
        <details open>
          <summary>{t("themes.assets")}</summary>
          <p class="hint">{t("themes.assetsHint")}</p>
          {#each Object.entries(studio.draft.assets) as [k, a] (k)}
            <div class="asset">{#if !isFont(a)}<img src={assetUrl(a)} alt="" />{/if}<code>{isFont(a) ? `font-family: "${k}"` : `var(--asset-${k})`}</code><span>{Math.ceil(a.length / 1000)} KB</span>
              <button aria-label={t("parts.delete")} onclick={() => delete studio.draft.assets[k]}>✕</button></div>
          {/each}
          <label class="file">{t("themes.addAsset")}<input type="file" accept=".png,.jpg,.jpeg,.webp,.gif,.avif,.svg,.woff2" onchange={addAsset} /></label>
        </details>
        <details open><summary>{t("themes.cssWindow")}</summary><textarea rows="9" spellcheck="false" aria-label="css" value={studio.draft.css} onchange={(e) => setCss("css", e.currentTarget.value)}></textarea></details>
        <details><summary>{t("themes.cssOverlay")}</summary><textarea rows="9" spellcheck="false" aria-label="overlayCss" value={studio.draft.overlayCss} onchange={(e) => setCss("overlayCss", e.currentTarget.value)}></textarea></details>
        <details open>
          <summary>JSON</summary>
          <textarea rows="16" spellcheck="false" aria-label="JSON" bind:value={json} onfocus={() => (jsonFocus = true)} onblur={() => (jsonFocus = false)} oninput={(e) => applyJson(e.currentTarget.value)}></textarea>
          {#if jsonError}<pre class="err">{jsonError}</pre>{/if}
        </details>
      {:else}
        <ol class="ai">
          <li><b>{t("themes.ai1")}</b><textarea rows="4" bind:value={request} placeholder={t("themes.aiExample")}></textarea></li>
          <li><b>{t("themes.ai2")}</b><button class="go" onclick={() => studio.copyPrompt(request)}>{t("themes.aiCopy")}</button><p class="hint">{t("themes.aiCopyHint")}</p></li>
          <li><b>{t("themes.ai3")}</b><textarea rows="5" bind:value={answer} placeholder={t("themes.aiPaste")} spellcheck="false"></textarea>
            <button disabled={!answer.trim()} onclick={() => studio.receive(answer).then(() => (answer = ""))}>{t("themes.read")}</button></li>
        </ol>
        <h2>{t("themes.skillTitle")}</h2>
        <p class="hint">{t("themes.skillHint")}</p>
        <div class="acts"><button onclick={() => studio.downloadSkill()}>{t("themes.skillGet")}</button><button onclick={() => api.openThemesFolder()}>{t("themes.folder")}</button></div>
      {/if}
    </div>
  </section>
  {/if}
</div>

{#if store.publishing}
  <div class="backdrop"></div>
  <div class="dialog" role="dialog" aria-label={t("store.publish")}>
    <h2>{t("store.publish")}: {studio.draft.name}</h2>
    <div class="meta">
      <label>{t("themes.author")}<input maxlength="40" bind:value={studio.draft.author} /></label>
      <label>{t("themes.description")}<input maxlength="200" bind:value={studio.draft.description} /></label>
    </div>
    <p>{t("store.publishHint")}</p>
    <p class="hint">{t("store.publishTerms")}</p>
    {#if store.taken}<p class="warn">{t("store.taken", { id: studio.draft.id })}</p>
    {:else if !store.noPictures}<p class="warn">{t("store.noPictures")}</p>
    {:else if !studio.draft.author.trim() || studio.draft.description.trim().length < MIN_DESCRIPTION}<p class="warn">{t("store.needInfo")}</p>{/if}
    <div class="acts end">
      <button onclick={() => (store.publishing = false)}>{t("themes.cancel")}</button>
      <button class="go" disabled={!store.ready} onclick={() => store.publish()}>{t("store.publishGo")}</button>
    </div>
  </div>
{/if}

{#if studio.incoming}
  {@const inc = studio.incoming}
  <div class="backdrop"></div>
  <div class="dialog" role="dialog" aria-label={t("themes.import")}>
    {#if inc.theme}
      <h2>{inc.theme.name}</h2>
      <p>{inc.theme.author} {#if inc.theme.description}<span class="hint">{inc.theme.description}</span>{/if}</p>
      {#if inc.css}
        <p class="warn">{t("themes.cssWarn")}</p>
        <details><summary>CSS</summary><pre>{[inc.theme.css, inc.theme.overlayCss].filter(Boolean).join("\n\n")}</pre></details>
      {/if}
    {:else}
      <h2>{t("themes.cannotRead")}</h2>
    {/if}
    {#if inc.errors.length || inc.warnings.length}
      <pre class="err">{[...inc.errors, ...inc.warnings].slice(0, 40).join("\n")}</pre>
      <button class="lnk" onclick={() => studio.copy(`The theme has problems. Fix them and send the complete JSON again:\n${[...inc.errors, ...inc.warnings].join("\n")}`)}>{t("themes.copyErrors")}</button>
    {/if}
    <div class="acts end">
      <button onclick={() => (studio.incoming = null)}>{t("themes.cancel")}</button>
      {#if inc.theme && inc.css}<button onclick={() => studio.accept(false)}>{t("themes.addNoCss")}</button>{/if}
      {#if inc.theme}<button class="go" onclick={() => studio.accept(true)}>{t("themes.add")}</button>{/if}
    </div>
  </div>
{/if}

<style>
  .studio { height: 100vh; display: grid; grid-template-columns: 214px minmax(0, 1fr) 340px; overflow: hidden; background: #0f1218; color: #e8eaf0; font: 13px/1.4 "Segoe UI", system-ui, sans-serif; }
  .studio, .dialog { --panel: #181c24; --panel-2: #12151b; --text: #e8eaf0; --muted: #8d94a1; --btn-bg: #20252f; --btn-border: #323946; --gold: #5aa2ff; --r-sm: 5px; }
  .studio.wide { grid-template-columns: 214px minmax(0, 1fr); }
  .shop { padding: 7px 9px; font-weight: 600; }
  .shop.on { background: #2f6fd0; border-color: #2f6fd0; color: #fff; }
  aside, .edit { display: flex; flex-direction: column; min-height: 0; background: #14171e; }
  aside { border-inline-end: 1px solid #252a34; padding: 10px; gap: 10px; }
  h1 { font-size: 15px; margin: 2px 4px; }
  h2 { font-size: 13px; margin: 12px 0 4px; }
  .list { flex: 1; min-height: 0; overflow-y: auto; display: grid; align-content: start; gap: 4px; }
  .row { display: flex; align-items: stretch; border-radius: 6px; border: 1px solid transparent; }
  .row.on { background: #20252f; border-color: #3a4250; }
  .pick { flex: 1; min-width: 0; display: grid; gap: 3px; text-align: start; border: none; background: none; padding: 6px 8px; }
  .swatch { display: flex; height: 8px; border-radius: 4px; overflow: hidden; background: #2b303a; }
  .swatch i { flex: 1; }
  .nm { display: grid; min-width: 0; line-height: 1.25; }
  .nm b, .nm small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .nm small { color: #8d94a1; }
  .x { border: none; background: none; color: #8d94a1; padding: 0 8px; font-size: 11px; }
  .acts { display: flex; flex-wrap: wrap; gap: 5px; }
  .acts.end { justify-content: flex-end; margin-top: 12px; }
  button, .file { font-size: 12px; padding: 4px 9px; }
  .file { display: inline-block; background: #20252f; border: 1px solid #323946; border-radius: 5px; cursor: pointer; }
  .file:hover, .file:focus-within { border-color: #5aa2ff; }
  .file input { position: absolute; width: 1px; height: 1px; opacity: 0; padding: 0; border: 0; }
  .go { background: #2f6fd0; border-color: #2f6fd0; color: #fff; font-weight: 600; }
  .lnk { border: none; background: none; color: #5aa2ff; padding: 0 2px; }
  textarea { width: 100%; box-sizing: border-box; resize: vertical; font: 11px/1.45 Consolas, monospace; }
  .import { display: grid; gap: 6px; }
  main { display: grid; grid-template-rows: auto minmax(0, 1fr) auto; min-width: 0; min-height: 0; }
  main.grid { grid-template-rows: minmax(0, 1fr) auto; }
  .about p { margin: 4px 0; overflow-wrap: anywhere; }
  .about h2 { font-size: 17px; margin: 0; }
  .bar { padding: 8px 12px; display: grid; gap: 3px; border-bottom: 1px solid #252a34; }
  .tabs { display: flex; flex-wrap: wrap; gap: 2px; align-items: center; }
  .tabs > span { width: 74px; color: #8d94a1; font-size: 11px; }
  .tabs button { border: none; background: none; color: #a9b0bd; padding: 2px 8px; }
  .tabs .on { background: #2a3140; color: #fff; }
  .tabs label { font-size: 12px; display: flex; gap: 4px; align-items: center; margin-inline-start: 8px; }
  .stage { padding: 16px; min-height: 0; overflow: hidden; background: repeating-conic-gradient(#12151b 0 25%, #14181f 0 50%) 0 0 / 24px 24px; }
  .gallery { overflow-y: auto; padding: 14px; display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 14px; align-content: start; }
  .thumb { display: grid; gap: 6px; padding: 8px; align-content: space-between; background: #181c24; }
  .thumb > span { font-size: 11px; color: #a9b0bd; }
  footer { display: flex; gap: 6px; align-items: center; padding: 8px 12px; border-top: 1px solid #252a34; flex-wrap: wrap; }
  .msg { flex: 1; min-width: 0; color: #a9b0bd; font-size: 12px; overflow: hidden; text-overflow: ellipsis; }
  .dot { color: #f4af25; font-size: 11px; }
  .edit { border-inline-start: 1px solid #252a34; }
  .modes { display: flex; border-bottom: 1px solid #252a34; }
  .modes button { flex: 1; border: none; border-radius: 0; background: none; color: #8d94a1; padding: 10px 2px; }
  .modes .on { color: #fff; box-shadow: inset 0 -2px 0 #5aa2ff; }
  .body { flex: 1; min-height: 0; overflow-y: auto; padding: 10px 12px 24px; scrollbar-gutter: stable; }
  .filter { width: 100%; box-sizing: border-box; margin-bottom: 8px; }
  .meta { display: grid; gap: 4px; margin-bottom: 8px; }
  .meta label { display: grid; grid-template-columns: 92px 1fr; gap: 6px; align-items: center; font-size: 11px; color: #8d94a1; }
  .meta input { font-size: 12px; min-width: 0; padding: 2px 5px; }
  details { border-top: 1px solid #252a34; padding: 4px 0; }
  details[open] { padding-bottom: 10px; }
  summary { cursor: pointer; padding: 5px 0; font-weight: 600; }
  .hint { color: #8d94a1; font-size: 11px; margin: 2px 0 6px; }
  .own { border: 1px solid #252a34; border-radius: 6px; padding: 6px 8px; margin-top: 8px; }
  .ohead { display: flex; gap: 6px; align-items: center; margin-bottom: 4px; }
  .ohead b { flex: 1; font-family: Consolas, monospace; font-size: 11px; }
  .asset { display: flex; gap: 6px; align-items: center; font-size: 11px; margin-bottom: 4px; }
  .asset img { width: 28px; height: 28px; object-fit: contain; background: #0f1218; }
  .asset code { flex: 1; overflow: hidden; text-overflow: ellipsis; }
  pre { white-space: pre-wrap; overflow-wrap: anywhere; font: 11px/1.45 Consolas, monospace; max-height: 180px; overflow-y: auto; margin: 6px 0; background: #0f1218; padding: 6px 8px; border-radius: 5px; }
  .err { color: #ff7b8c; }
  .warn { color: #f4af25; }
  .ai { padding-inline-start: 18px; margin: 4px 0; display: grid; gap: 12px; }
  .ai li { display: list-item; }
  .ai li > * { margin-top: 4px; }
  .ai b { display: block; }
  .ai textarea { font: 12px/1.4 "Segoe UI", system-ui, sans-serif; }
  .backdrop { position: fixed; inset: 0; background: rgb(0 0 0 / 0.6); z-index: 5; }
  .dialog { position: fixed; z-index: 6; top: 10vh; left: 50%; transform: translateX(-50%); width: min(520px, 92vw); max-height: 80vh; overflow-y: auto; background: #181c24; border: 1px solid #323946; border-radius: 10px; padding: 16px 18px; color: #e8eaf0; font: 13px/1.45 "Segoe UI", system-ui, sans-serif; }
  .dialog h2 { margin: 0 0 4px; font-size: 16px; }
  .dialog p { margin: 4px 0; }
</style>
