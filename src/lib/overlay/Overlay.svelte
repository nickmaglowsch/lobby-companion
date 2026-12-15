<script lang="ts">
  // Janela do overlay na partida (transparente, por cima do jogo, deixa o clique passar).
  // Só desenha o `OverlayFrame` que o Rust calcula (`overlay.rs`): posições em pixels físicos da
  // área do jogo, convertidas aqui para a janela (`r`). No modo de ajuste, as janelinhas se arrastam
  // (posição salva em fração da tela) e mudam de tamanho pela alça do canto (escala salva por janelinha).
  // Na partida, o mesmo vale com a tecla do placar segurada (`loose`).
  import { onMount, untrack } from "svelte";
  import { api } from "$lib/api";
  import { championIcon, icon } from "$lib/icons";
  import type { Assets, Cards, LiveToast, ObjectiveKind, Offered, OverlayFrame, OverlayWidget, Rank, ScoutRow } from "$lib/types";
  import { fixed, num, pct, pts, setLocale, t } from "$lib/i18n/index.svelte";
  import { devBrowser, preview, query } from "$lib/env";
  import { nodeBindings, BINDINGS, MOVABLE, type CustomWidget, type Values } from "$lib/theme/schema";
  import { theme } from "$lib/theme/theme.svelte";
  import { tierName } from "$lib/views/parts/profile";
  import NodeView from "./NodeView.svelte";
  import Ring from "./Ring.svelte";
  import Medal from "$lib/views/parts/Medal.svelte";
  import { achName, achText, chime, metricName, value as stat } from "$lib/views/parts/progress";
  import { knownRule, ruleText } from "$lib/views/parts/focus";

  type Widget = OverlayWidget;
  /** Janelinha que se arrasta: as de sempre, o gráfico e as próprias do tema ("custom:<id>"). */
  type Place = Widget | "graph" | `custom:${string}`;
  // As cartas e o scout ficam à esquerda do placar (em 16:9 cabem sem encostar nele), o scout em cima.
  // Suas estatísticas e o adversário da rota ficam à esquerda do CS; a próxima habilidade e o berloque,
  // à esquerda do próximo item (perto da barra de habilidades); os objetivos, em cima do minimapa.
  const DEFAULT_POS: Record<Widget, [number, number]> = {
    cs: [0.885, 0.055], item: [0.6, 0.8], cards: [0.008, 0.28], spells: [0.885, 0.155], scout: [0.004, 0.06], goal: [0.885, 0.205],
    stats: [0.7, 0.055], opponent: [0.7, 0.095], skill: [0.33, 0.8], trinket: [0.45, 0.8], objectives: [0.86, 0.68],
  };
  /** Onde fica a posição salva de cada janelinha (`OverlaySettings`). */
  const SAVED = {
    cs: "csPos", item: "itemPos", cards: "cardsPos", spells: "spellsPos", scout: "scoutPos", goal: "goalPos",
    skill: "skillPos", objectives: "objectivesPos", opponent: "opponentPos", stats: "statsPos", trinket: "trinketPos",
  } as const satisfies Record<Widget, string>;
  const MARK = { strong: "★", combo: "◆", build: "●", class: "▲", popular: "" } as const;
  /** Quantas cartas por raridade cabem na janelinha. */
  const CARDS = 5;
  const rarities = (c: Cards) => [["prismatic", c.prismatic], ["gold", c.gold], ["silver", c.silver]] as const;

  let frame = $state<OverlayFrame | null>(null);
  let tab = $state(false);
  /** Cartas oferecidas agora (o Rust lê os nomes na tela e manda quando mudam). */
  let offered = $state<Offered[]>([]);
  const TAG = { strong: "cards.tagStrong", combo: "cards.tagCombo", build: "cards.tagBuild", class: "cards.tagClass", popular: "cards.tagPopular" } as const;
  let assets = $state<Assets | null>(null);
  let vw = $state(typeof window === "undefined" ? 1920 : window.innerWidth);
  /** Posições arrastadas nesta sessão (antes de o próximo quadro trazer as salvas). */
  let moved = $state<Record<string, [number, number]>>({});
  let drag: { widget: Place; dx: number; dy: number } | null = null;
  /** Tamanhos mudados nesta sessão (no estúdio, até o tema voltar com o `scale` novo). */
  let sized = $state<Record<string, number>>({});
  let sizing: { widget: Place; x: number; y: number; w: number; h: number; f: number } | null = null;
  /** Uma janelinha está sendo arrastada ou mudando de tamanho. */
  let holding = $state(false);

  onMount(() => {
    document.documentElement.classList.add("overlay");
    if (devBrowser || preview) {
      // Navegador ou prévia do estúdio: placar "segurado", a não ser com &tab=0. Na prévia o fundo é o do estúdio.
      if (!preview) document.documentElement.classList.add("overlay-dev");
      const q = query;
      tab = q.get("tab") !== "0";
      // ?ofertas=1: três cartas oferecidas de exemplo (1920×1080).
      if (q.get("ofertas") === "1") {
        offered = [
          { x: 596, y: 213, name: "Manopla Adornada", place: 2, tag: "build", avoid: false, off: false },
          { x: 960, y: 213, name: "Golias", place: 1, tag: "strong", avoid: false, off: false },
          { x: 1324, y: 213, name: "Shake Proteico", place: 3, tag: "popular", avoid: false, off: true },
        ];
      }
    }
    api.snapshot().then((s) => setLocale(s.locale)).catch(() => {});
    api.assets().then((a) => (assets = a)).catch(() => {});
    const uns = [api.onOverlay((f) => (frame = f)), api.onOverlayTab((d) => (tab = d)), api.onOverlayOffered((o) => (offered = o)),
      // O clique aparece na hora; o próximo quadro (1 s) traz o mesmo.
      api.onOverlaySpells((v) => void (frame && (frame.spells = v)))];
    // Último quadro já calculado; um que chegou pelo evento nesse meio-tempo é mais novo e fica.
    api.overlayFrame().then((f) => void (f && !frame && (frame = f)), () => {});
    const resize = () => (vw = window.innerWidth);
    window.addEventListener("resize", resize);
    return () => {
      window.removeEventListener("resize", resize);
      uns.forEach((u) => u.then((f) => f()));
    };
  });

  /** Pixels da janela por pixel do jogo. */
  const r = $derived(frame && frame.width > 0 ? vw / frame.width : 1);
  /** Tamanho base das janelinhas, acompanhando a escala do HUD do jogo. */
  const k = $derived(frame ? Math.max(frame.scale, 0.5) * r : 1);
  const s = $derived(frame?.settings);
  const editing = $derived(!!frame && (frame.edit || frame.preview));
  const showTab = $derived(!!frame && (tab || editing));
  /** Na partida, com a tecla do placar segurada, as janelinhas também se arrastam e mudam de tamanho. A janela
   *  deixa o clique passar: o Rust só a deixa aceitar o mouse em cima das caixas mandadas aqui (`overlay_grab`). */
  const loose = $derived(!!frame && !editing && tab && frame.visible);

  // ----- tema -----
  /** Puxa para dentro da tela a janelinha que passaria da borda (posição ou tamanho de um tema). */
  function inside(el: HTMLElement, _style: string) {
    const fit = () => {
      el.style.translate = "none";
      const b = el.getBoundingClientRect();
      const dx = Math.max(-b.left, Math.min(0, window.innerWidth - b.right));
      const dy = Math.max(-b.top, Math.min(0, window.innerHeight - b.bottom));
      el.style.translate = dx || dy ? `${dx}px ${dy}px` : "none";
    };
    const watch = new ResizeObserver(fit);
    watch.observe(el);
    window.addEventListener("resize", fit);
    return {
      update: fit,
      destroy: () => {
        watch.disconnect();
        window.removeEventListener("resize", fit);
      },
    };
  }
  const look = $derived(theme.t.overlay);
  const w = $derived(look.widgets);
  /** Arrastar vale no ajuste; o que só existe no tema (gráfico e janelinhas próprias), só no estúdio. */
  const movable = (p: Place) => (editing ? (preview ? p.startsWith("custom:") || MOVABLE.includes(p) : p in DEFAULT_POS) : loose && p in DEFAULT_POS);

  /** Caixas das janelinhas que se arrastam, em pixels físicos da janela (com folga para a alça). */
  function grabBoxes() {
    const d = window.devicePixelRatio || 1;
    const m = 4;
    return [...document.querySelectorAll<HTMLElement>(".widget.movable")].map((el) => {
      const b = el.getBoundingClientRect();
      return { x: (b.left - m) * d, y: (b.top - m) * d, w: (b.width + 2 * m) * d, h: (b.height + 2 * m) * d };
    });
  }
  // Com a tecla segurada: as caixas depois de cada quadro, posição ou tamanho novos; arrastando, só o aviso.
  $effect(() => {
    if (!loose) return;
    if (holding) {
      api.overlayGrab([], true).catch(() => {});
      return;
    }
    void [frame, moved, sized];
    const id = requestAnimationFrame(() => void api.overlayGrab(grabBoxes(), false).catch(() => {}));
    return () => cancelAnimationFrame(id);
  });
  // Soltar a tecla solta a janelinha onde ela está (a janela volta a deixar o clique passar e o
  // `pointerup` não chegaria).
  let wasLoose = false;
  $effect(() => {
    const on = loose;
    if (on === wasLoose) return;
    wasLoose = on;
    if (!on)
      untrack(() => {
        if (drag || sizing) up();
        api.overlayGrab([], false).catch(() => {});
      });
  });

  function pos(p: Place): [number, number] | null {
    const saved = p in SAVED ? s?.[SAVED[p as Widget]] : null;
    const own = p.startsWith("custom:") ? look.custom.find((c) => `custom:${c.id}` === p)?.pos : (w[p]?.pos as [number, number] | null);
    return moved[p] ?? saved ?? own ?? (p in DEFAULT_POS ? DEFAULT_POS[p as Widget] : null);
  }
  /** Um tema novo na prévia traz as próprias posições. */
  $effect(() => {
    void theme.t;
    if (preview) (moved = {}), (sized = {});
  });
  /** Tamanho que o jogador deu à janelinha (multiplica o do tema). No estúdio vale o `scale` do tema. */
  function size(p: Place): number {
    return sized[p] ?? (!preview && p in DEFAULT_POS ? s?.sizes?.[p as Widget] : undefined) ?? 1;
  }

  const skin = (v: Values) => `skin-${v.skin || look.style.skin}`;
  const at = (p: Place, fallback: [number, number] = [0.45, 0.45]) => {
    const [x, y] = pos(p) ?? fallback;
    return `left:${x * 100}%;top:${y * 100}%;`;
  };
  /** Tamanho, opacidade e cores de uma janelinha (as vazias herdam do overlay). */
  const vars = (v: Values, p?: Place) =>
    [`--k:${(k * (look.style.scale as number) * (v.scale as number) * (p ? size(p) : 1)).toFixed(4)}`, `--wo:${v.opacity}`,
      ...(["bg", "border", "text", "accent"] as const).filter((c) => v[c]).map((c) => `--w-${c}:${v[c]}`)].join(";");

  /** Dados das janelinhas próprias: só o que o quadro traz e o jogador deixou ligado. */
  const data = $derived.by((): Record<string, string | number | null> => {
    const f = frame;
    if (!f || !s) return {};
    const v = s.versus ? f.versus : null;
    const stat = (id: string) => v?.lines.find((l) => l.id === id);
    const show = (x: number | undefined, digits: number) => (x === undefined ? null : digits ? fixed(x, digits) : num(Math.round(x)));
    const inhibs = s.inhibitors ? f.inhibitors.map((i) => i.seconds) : [];
    const gold = s.goldGraph ? f.graph?.points.at(-1)?.[1] : undefined;
    return {
      time: f.loading ? null : mmss(f.gameTime),
      "cs.total": s.csPerMin && f.cs ? num(f.cs.total) : null, "cs.perMin": s.csPerMin && f.cs ? fixed(f.cs.perMin, 1) : null,
      "item.name": s.nextItem && nextItem ? (assets?.items[String(buyNow(nextItem))]?.name ?? `#${buyNow(nextItem)}`) : null,
      "item.cost": s.nextItem && nextItem ? num(nextItem.cost) : null,
      "versus.tier": v ? tierName(v.tier) : null,
      "versus.cs.mine": show(stat("cs")?.mine, 0), "versus.cs.reference": show(stat("cs")?.reference, 0),
      "versus.takedowns.mine": show(stat("takedowns")?.mine, 0), "versus.takedowns.reference": show(stat("takedowns")?.reference, 1),
      "versus.deaths.mine": show(stat("deaths")?.mine, 0), "versus.deaths.reference": show(stat("deaths")?.reference, 1),
      "inhib.next": inhibs.length ? mmss(Math.min(...inhibs)) : null,
      "gold.diff": gold === undefined ? null : `${gold >= 0 ? "+" : "−"}${num(Math.abs(Math.round(gold)))}`,
    };
  });
  /** Os mesmos dados em número (barras e anéis). */
  const numbers = $derived.by((): Record<string, number> => {
    const f = frame;
    const stat = (id: string) => f?.versus?.lines.find((l) => l.id === id);
    return {
      "cs.total": f?.cs?.total ?? 0, "cs.perMin": f?.cs?.perMin ?? 0, "item.cost": nextItem?.cost ?? 0,
      ...Object.fromEntries(["cs", "takedowns", "deaths"].flatMap((id) => [[`versus.${id}.mine`, stat(id)?.mine ?? 0], [`versus.${id}.reference`, stat(id)?.reference ?? 0]])),
      "inhib.next": f?.inhibitors.length ? Math.min(...f.inhibitors.map((i) => i.seconds)) : 0,
      "gold.diff": Math.abs(f?.graph?.points.at(-1)?.[1] ?? 0),
    };
  });
  /** Com a tecla do placar só o que pede, e só com todos os dados que usa. */
  const customShown = (c: CustomWidget) => {
    const used = nodeBindings(c.node);
    const needsTab = c.when === "tab" || used.some((b) => BINDINGS[b]?.tab);
    return c.style.show && (!needsTab || showTab) && !frame?.loading && used.every((b) => data[b] !== null && data[b] !== undefined);
  };

  const STAT = { cs: "stat.csTotal", takedowns: "stat.takedowns", deaths: "stat.deaths" } as const;
  const OBJECTIVE = { dragon: "objective.dragon", elder: "objective.elder", dragonOrElder: "overlay.dragonOrElder", baron: "objective.baron", grubs: "objective.grubs", herald: "objective.herald", cannon: "overlay.cannon" } as const;
  /** Cada linha da janelinha dos objetivos tem a sua opção: volta de dragão e Barão, nascimentos e ondas. */
  const objectiveOn = (kind: ObjectiveKind) => !!s && (kind === "cannon" ? s.waves : kind === "grubs" || kind === "herald" ? s.spawns : s.objectives);
  /** Linhas dos objetivos ligadas e itens contra a composição: os prontos (o ouro dá) sempre, os outros com a tecla do placar. */
  const objectives = $derived(frame?.objectives.filter((o) => objectiveOn(o.kind)) ?? []);
  const counters = $derived(s?.counterItems && frame ? frame.counters.filter((c) => c.ready || showTab) : []);
  /** Próximo item: quando o ouro dá o item inteiro, sempre (é o sinal de voltar à base); o componente
   *  que o ouro já compra, só com a tecla do placar, como o item contra o time que ainda não dá. */
  const nextItem = $derived(frame?.nextItem && (!frame.nextItem.part || showTab) ? frame.nextItem : null);
  const COUNTER = { antiheal: "overlay.counterAntiheal", armor: "overlay.counterArmor", magicResist: "overlay.counterMr" } as const;
  /** Inteiro com sinal ("+12", "−450"). */
  const signed = (x: number) => pts(x, 0);
  const tone = (x: number) => (x > 0 ? "good" : x < 0 ? "bad" : "");
  /** Ícone do campeão pelo alias (a API da partida dá o alias, não o id). */
  const aliasIcon = (alias: string) => {
    const c = assets && Object.values(assets.champions).find((x) => x.alias.toLowerCase() === alias.toLowerCase());
    return c ? championIcon(c.id) : "";
  };
  /** O que comprar agora: o componente (`part`) quando o item todo ainda não dá, senão o item. */
  const buyNow = (n: { id: number; part?: number }) => n.part ?? n.id;
  const mmss = (sec: number) => {
    const x = Math.max(0, Math.ceil(sec));
    return `${Math.floor(x / 60)}:${String(x % 60).padStart(2, "0")}`;
  };

  /** "E2", "M 120": sigla do elo com a divisão, ou com os PdL de Mestre para cima. */
  const TIERS: Record<string, string> = { IRON: "I", BRONZE: "B", SILVER: "S", GOLD: "G", PLATINUM: "P", EMERALD: "E", DIAMOND: "D", MASTER: "M", GRANDMASTER: "GM", CHALLENGER: "C" };
  const rankName = (x: Rank) => `${TIERS[x.tier] ?? x.tier[0]}${x.division || ` ${num(x.lp)}`}`;
  const whole = (wins: number, n: number) => `${Math.round((wins / n) * 100)}%`;
  const short = (n: number) => (n >= 1e6 ? `${fixed(n / 1e6, 1)}M` : n >= 1000 ? `${Math.round(n / 1000)}k` : num(n));
  /** Cor do WR com o campeão, só com amostra. */
  const wrColor = (n: number, w: number, min: number) => (n < min ? "" : w * 100 >= n * 55 ? "good" : w * 100 <= n * 45 ? "bad" : "");
  /** Vitórias e derrotas na solo: do OP.GG, senão do cliente, se ele der as derrotas. */
  const soloRecord = (x: ScoutRow, q: Rank): [number, number] | null => x.season?.solo ?? (q.losses > 0 ? [q.wins, q.losses] : null);

  // ----- foco e avisos -----
  /** Aviso na tela: o Rust só manda em momento calmo; aqui ele fica uns segundos e some (no ajuste, fica).
   *  A regra da partida é texto: fica mais (`SHOW_RULE` do Rust, 10 s); os outros, como o `SHOW` (5 s). */
  const TOAST_MS = { rule: 9500, other: 4500 } as const;
  let toast = $state<LiveToast | null>(null);
  let toastKey = "";
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const raw = frame?.toast ?? null;
    // Regra que a janela não conhece (backend mais novo): sem aviso.
    const x = raw && (raw.kind !== "rule" || knownRule(raw.id)) ? raw : null;
    // Quadro sem aviso: o próximo igual (dois de ouro com o mesmo valor) é outro aviso.
    if (!raw) {
      toastKey = "";
      // O do ouro é um estado: gastou ou morreu, o Rust tira da fila e ele sai da tela na hora.
      if (!editing) untrack(() => toast?.kind === "gold" && (toast = null));
    }
    const key = x ? `${x.kind}:${x.id}:${x.medal}:${x.value}` : "";
    if (!x || key === toastKey) return;
    toastKey = key;
    toast = x;
    if (s?.goals && s.sound) chime(s.volume, x.medal);
    clearTimeout(toastTimer);
    if (!editing) toastTimer = setTimeout(() => (toast = null), x.kind === "rule" ? TOAST_MS.rule : TOAST_MS.other);
  });
  const TOAST_TITLE = {
    achievement: "overlay.toastAchievement", record: "overlay.toastRecord", goal: "overlay.toastGoal", rule: "overlay.toastRule", gold: "overlay.toastGold",
  } as const;

  function down(e: PointerEvent, w: Place) {
    if (!movable(w)) return;
    const el = e.currentTarget as HTMLElement;
    const box = el.getBoundingClientRect();
    drag = { widget: w, dx: e.clientX - box.left, dy: e.clientY - box.top };
    holding = true;
    el.setPointerCapture(e.pointerId);
  }
  /** Alça do canto: o tamanho acompanha o quanto o canto se afastou (a largura e a altura juntas). */
  function grab(e: PointerEvent, p: Place) {
    e.stopPropagation();
    const el = e.currentTarget as HTMLElement;
    const box = el.parentElement!.getBoundingClientRect();
    sizing = { widget: p, x: e.clientX, y: e.clientY, w: box.width, h: box.height, f: size(p) };
    holding = true;
    el.setPointerCapture(e.pointerId);
  }
  /** Escala do próprio tema para a janelinha (no estúdio, é ela que muda). */
  const themeScale = (p: Place) =>
    ((p.startsWith("custom:") ? look.custom.find((c) => `custom:${c.id}` === p)?.style.scale : w[p]?.scale) as number | undefined) ?? 1;
  function saveSize(p: Place, f: number) {
    if (preview) window.parent.postMessage({ kind: "lc-scale", place: p, scale: clampSize(Math.round(themeScale(p) * f * 20) / 20) }, location.origin);
    else if (p in DEFAULT_POS) api.saveOverlaySize(p as Widget, Math.round(f * 100) / 100);
  }
  /** Duplo clique na alça: o tamanho normal (no estúdio, o `scale` 1 do tema). */
  function resetSize(p: Place) {
    sized = { ...sized, [p]: preview ? 1 / themeScale(p) : 1 };
    saveSize(p, sized[p]);
  }
  /** Rodinha em cima da janelinha: 5% por passo (a alça fica pequena na prévia do estúdio). */
  let wheelSave = 0;
  function wheel(e: WheelEvent, p: Place) {
    if (!movable(p) || !e.deltaY) return;
    e.preventDefault();
    sized = { ...sized, [p]: clampSize(size(p) * (e.deltaY < 0 ? 1.05 : 1 / 1.05)) };
    clearTimeout(wheelSave);
    wheelSave = window.setTimeout(() => saveSize(p, sized[p]), 300);
  }
  function move(e: PointerEvent) {
    if (sizing) {
      const { widget, x, y, w: bw, h: bh, f } = sizing;
      const grow = (bw + bh + (e.clientX - x) + (e.clientY - y)) / Math.max(1, bw + bh);
      sized = { ...sized, [widget]: clampSize(f * grow) };
      return;
    }
    if (!drag) return;
    const x = (e.clientX - drag.dx) / window.innerWidth;
    const y = (e.clientY - drag.dy) / window.innerHeight;
    moved = { ...moved, [drag.widget]: [clamp(x), clamp(y)] };
  }
  function up() {
    holding = false;
    if (sizing) {
      saveSize(sizing.widget, sized[sizing.widget] ?? sizing.f);
      sizing = null;
      return;
    }
    if (!drag) return;
    const p = moved[drag.widget];
    if (p && preview) window.parent.postMessage({ kind: "lc-pos", place: drag.widget, pos: p.map((v) => Math.round(v * 10000) / 10000) }, location.origin);
    else if (p && drag.widget in DEFAULT_POS) api.saveOverlayPos(drag.widget as Widget, p[0], p[1]);
    drag = null;
  }
  const clamp = (v: number) => Math.min(0.98, Math.max(0, v));
  /** O mesmo intervalo do `scale` do tema (e do `settings::widget_scale`). */
  const clampSize = (v: number) => Math.min(2.5, Math.max(0.5, v));

  /** Caminho do gráfico: x pelo tempo (0 → agora), y simétrico pelo maior valor. */
  function graphPaths(points: [number, number][], w: number, h: number) {
    const end = Math.max(60, points.at(-1)?.[0] ?? 60);
    const top = Math.max(1000, ...points.map(([, v]) => Math.abs(v)));
    const pad = 6;
    const X = (t: number) => (t / end) * w;
    const Y = (v: number) => h / 2 - (v / top) * (h / 2 - pad);
    const line = points.map(([t, v], i) => `${i ? "L" : "M"}${X(t).toFixed(1)},${Y(v).toFixed(1)}`).join(" ");
    const area = points.length ? `${line} L${X(points.at(-1)![0]).toFixed(1)},${h / 2} L${X(points[0][0]).toFixed(1)},${h / 2} Z` : "";
    return { line, area, top, mid: h / 2 };
  }
  /** Barras do gráfico (até 40, a última de cada trecho). */
  function bars(points: [number, number][], w: number, h: number) {
    const top = Math.max(1000, ...points.map(([, v]) => Math.abs(v)));
    const n = Math.min(40, points.length);
    const step = w / Math.max(1, n);
    return Array.from({ length: n }, (_, i) => {
      const v = points[Math.floor(((i + 1) * points.length) / n) - 1][1];
      const size = (Math.abs(v) / top) * (h / 2 - 6);
      return { x: i * step + step * 0.15, y: v >= 0 ? h / 2 - size : h / 2, w: step * 0.7, h: size, ally: v >= 0 };
    });
  }
</script>

{#snippet scoutRow(e: ScoutRow, opgg: boolean, mode: string)}
  <img src={championIcon(e.championId)} alt="" />
  {#if e.hidden}
    <span class="muted wide">{t("scout.private")}</span>
  {:else}
    <!-- Sem o OP.GG, o WR só com derrotas: o cliente parece mandar 0 nas dos outros, e tudo viraria 100%. -->
    {#each mode === "compact" ? [e.solo] : [e.solo, e.flex] as q, i (i)}
      <span>
        {#if q}<b class="rank {q.tier.toLowerCase()}">{rankName(q)}</b>{#if i === 0}{@const wl = soloRecord(e, q)}{#if wl}&nbsp;<span class="muted">{whole(wl[0], wl[0] + wl[1])}</span>{/if}{/if}
        {:else}<span class="muted">{e.loading && e.mastery === null ? "…" : "—"}</span>{/if}
      </span>
    {/each}
    <span>
      {#if e.season?.champion}{@const [n, w] = e.season.champion}{n}× <span class={wrColor(n, w, 10)}>{whole(w, n)}</span>
      {:else if e.games}{e.games}×{opgg ? "*" : ""} <span class={wrColor(e.games, e.wins, 4)}>{whole(e.wins, e.games)}</span>{:else if e.loading}<span class="muted">…</span>{/if}
      {#if e.mastery !== null && mode !== "compact"}<small class="muted">{short(e.mastery)}</small>{/if}
    </span>
    <span class="pills">
      {#if Math.abs(e.streak) >= 2}<i class={e.streak > 0 ? "good" : "bad"}>{e.streak > 0 ? "▲" : "▼"}{Math.abs(e.streak)}</i>{/if}
      {#if e.offRole}<i class="off">{t("scout.off")}</i>{/if}
      {#if e.habit}<i class={e.habit}>{t(`scout.${e.habit}`)}</i>{/if}
    </span>
  {/if}
{/snippet}

{#snippet grip(p: Place)}
  {#if movable(p)}<span class="grip" role="presentation" onpointerdown={(e) => grab(e, p)} ondblclick={() => resetSize(p)}></span>{/if}
{/snippet}

<!-- Sem o menu do WebView2 (Voltar, Atualizar, Imprimir…) no botão direito: atrapalha no jogo. -->
<svelte:window onpointermove={move} onpointerup={up} oncontextmenu={(e) => e.preventDefault()} />

{#if frame && frame.visible && s && (s.enabled || editing)}
  {@const f = frame}
  <div class="root" class:loose style:--k={k}>
    {#if editing}
      <!-- Onde o app acha que o jogo desenha o minimapa e o placar (para conferir o cálculo). -->
      {#if f.minimap}<div class="guide" style:left="{f.minimap.x * r}px" style:top="{f.minimap.y * r}px" style:width="{f.minimap.w * r}px" style:height="{f.minimap.h * r}px"></div>{/if}
      {#if f.scoreboard && showTab}<div class="guide" style:left="{f.scoreboard.x * r}px" style:top="{f.scoreboard.y * r}px" style:width="{f.scoreboard.w * r}px" style:height="{f.scoreboard.h * r}px"></div>{/if}
      {#if !preview}
        <div class="edit-bar" data-lc-safe>
          <span>{t("overlay.editHint")}</span>
          <button onclick={() => api.overlayEdit(false)}>{t("overlay.done")}</button>
        </div>
      {/if}
    {/if}

    {#if s.inhibitors && w.inhib.show}
      {#each f.inhibitors as inh, i (i)}
        <div class="inhib {w.inhib.variant}" class:ally={inh.ally} data-ui="o-inhib" style="left:{inh.x * r}px;top:{inh.y * r}px;{vars(w.inhib)}">
          {#if w.inhib.variant === "ring"}<Ring value={inh.seconds / 300} size={26} thick={3}>{mmss(inh.seconds)}</Ring>{:else}{mmss(inh.seconds)}{/if}
        </div>
      {/each}
    {/if}

    {#if s.spells && f.spells.length && w.spells.show}
      <div class="widget spells {w.spells.variant} {skin(w.spells)}" class:movable={movable("spells")} data-ui="o-spells" style="{at('spells')}{vars(w.spells, "spells")}" use:inside={at('spells') + vars(w.spells, "spells")} role="presentation" onpointerdown={(e) => down(e, "spells")} onwheel={(e) => wheel(e, "spells")}>
        {#each f.spells as sp (`${sp.championId}:${sp.spell}`)}
          {@const it = assets?.spells[String(sp.spell)]}
          <img class="champ" src={championIcon(sp.championId)} alt="" />
          {#if w.spells.variant === "icons"}
            <span class="over">{#if it?.icon}<img src={icon(it.icon)} alt="" />{/if}<b>{mmss(sp.seconds)}</b></span>
          {:else}
            {#if it?.icon}<img src={icon(it.icon)} alt="" />{:else}<span>{it?.name ?? ""}</span>{/if}
            <b>{mmss(sp.seconds)}</b>
            <span class="muted">~{mmss(sp.ready)}</span>
          {/if}
        {/each}
        {@render grip("spells")}
      </div>
      {#if showTab}
        {#each f.spells as sp (`${sp.championId}:${sp.spell}`)}
          <div class="spell" data-ui="o-spells" style="left:{sp.x * r}px;top:{sp.y * r}px;{vars(w.spells)}">{mmss(sp.seconds)}</div>
        {/each}
      {/if}
    {/if}

    {#if ((s.csPerMin && f.cs) || (s.versus && f.versus)) && w.cs.show}
      <div class="widget cs {skin(w.cs)}" class:movable={movable("cs")} data-ui="o-cs" style="{at('cs')}{vars(w.cs, "cs")}" use:inside={at('cs') + vars(w.cs, "cs")} role="presentation" onpointerdown={(e) => down(e, "cs")} onwheel={(e) => wheel(e, "cs")}>
        {#if s.csPerMin && f.cs}
          <!-- O total sai daqui quando a comparação já mostra o CS (o suporte não tem essa linha). -->
          {@const total = !(s.versus && f.versus?.lines.some((l) => l.id === "cs"))}
          {#if w.cs.variant === "stack"}
            <span class="stack"><b>{fixed(f.cs.perMin, 1)}</b><span class="lbl">{t("overlay.csPerMin")}{#if total} · {num(f.cs.total)}{/if}</span></span>
          {:else if w.cs.variant === "ring"}
            <span class="with-ring"><Ring value={f.cs.perMin / 10} size={44} thick={4}><b>{fixed(f.cs.perMin, 1)}</b></Ring><span class="lbl">{t("overlay.csPerMin")}{#if total}<br />{num(f.cs.total)} CS{/if}</span></span>
          {:else}
            <span><b>{fixed(f.cs.perMin, 1)}</b> {t("overlay.csPerMin")}{#if total} <span class="muted">({num(f.cs.total)})</span>{/if}</span>
            {#if w.cs.variant === "bar"}<span class="meter"><i style:width="{Math.min(100, f.cs.perMin * 10)}%"></i></span>{/if}
          {/if}
        {/if}
        <!-- Você agora contra a média de outro elo no mesmo minuto; colorido só o que foge do normal. -->
        {#if s.versus && f.versus}
          <div class="versus {w.cs.versus}">
            <span class="h wide">{t("overlay.versus", { tier: tierName(f.versus.tier) })}</span>
            {#each f.versus.lines as l (l.id)}
              {@const ref = l.id === "cs" ? num(Math.round(l.reference)) : fixed(l.reference, 1)}
              {#if w.cs.versus === "chips"}
                <span class="chip"><span class="muted">{t(STAT[l.id])}</span> <span class={l.verdict}>{num(l.mine)}</span><span class="muted">/{ref}</span></span>
              {:else if w.cs.versus === "bars"}
                {@const top = Math.max(l.mine, l.reference, 0.1)}
                <span class="muted">{t(STAT[l.id])}</span>
                <span class="pair"><i class={l.verdict} style:width="{(l.mine / top) * 100}%"></i><i class="ref" style:width="{(l.reference / top) * 100}%"></i></span>
                <span class="n {l.verdict}">{num(l.mine)}</span>
              {:else}
                <span class="muted">{t(STAT[l.id])}</span>
                <span class="n {l.verdict}">{num(l.mine)}</span>
                <span class="n muted">{ref}</span>
              {/if}
            {/each}
          </div>
        {/if}
        {@render grip("cs")}
      </div>
    {/if}

    {#if s.goals && (f.goal || toast) && w.goal.show}
      {@const g = f.goal}
      <div class="widget goal {w.goal.variant} {skin(w.goal)}" class:movable={movable("goal")} data-ui="o-goal" style="{at('goal')}{vars(w.goal, "goal")}" use:inside={at('goal') + vars(w.goal, "goal")} role="presentation" onpointerdown={(e) => down(e, "goal")} onwheel={(e) => wheel(e, "goal")}>
        {#if g}
          {@const tone = g.state === "ahead" || g.state === "hit" ? "good" : g.state === "early" ? "wait" : "bad"}
          <span class="h">{t("overlay.focus")} · {metricName(g.metric)}</span>
          <span class="gl">
            <b class={g.state === "hit" || g.state === "missed" ? tone : ""}>{g.state === "hit" ? "✓ " : g.state === "missed" ? "✗ " : ""}{stat(g.metric, g.value)}</b><span class="muted">/{stat(g.metric, g.target)}</span>
            {#if g.state === "ahead" || g.state === "behind"}<span class="{tone} pace">{t("overlay.focusPace", { n: stat(g.metric, g.pace) })}</span>{/if}
          </span>
          {#if w.goal.variant === "bar"}
            {@const part = Math.min(1, g.lowerBetter ? g.target / Math.max(g.value, 1e-9) : g.value / Math.max(g.target, 1e-9))}
            <span class="meter {tone}"><i style:width="{part * 100}%"></i></span>
          {/if}
        {/if}
        {#if toast}
          <div class="toast {toast.kind}" class:alone={!g} style:--mc={toast.kind === "rule" ? "var(--hi)" : `var(--rank-${['', 'bronze', 'silver', 'gold'][toast.medal] || 'gold'})`}>
            {#if toast.kind === "achievement"}<Medal medal={toast.medal} size={Math.round(30 * k)} glow />
            {:else if toast.kind === "rule"}<span class="star">◎</span>
            {:else if toast.kind === "gold"}<span class="star coin">●</span>
            {:else}<span class="star">★</span>{/if}
            <span class="tt">
              <span class="h">{t(TOAST_TITLE[toast.kind])}</span>
              {#if toast.kind === "rule"}
                <!-- A regra desta partida (a mesma da seleção), uma vez no começo: texto mais largo, em até 3 linhas. -->
                <span class="rt">{ruleText(toast.id)}</span>
              {:else if toast.kind === "gold"}
                <!-- Só o seu ouro, que o jogo já mostra: parado há um tempo, a sugestão de voltar e gastar. -->
                <b>{num(Math.round(toast.value))}</b>
                <span class="muted">{t("overlay.toastGoldHint")}</span>
              {:else}
                <b>{toast.kind === "achievement" ? achName(toast.id) : metricName(toast.id)}</b>
                <span class="muted">{toast.kind === "achievement" ? achText(toast.id, toast.value) : stat(toast.id, toast.value)}</span>
              {/if}
            </span>
          </div>
        {/if}
        {@render grip("goal")}
      </div>
    {/if}

    <!-- Próximo item do build e, embaixo, o item contra a composição inimiga (quando o ouro dá ou com a tecla do placar). -->
    {#if ((s.nextItem && nextItem) || counters.length) && w.item.show}
      <div class="widget item {w.item.variant} {skin(w.item)}" class:movable={movable("item")} class:only-counter={!(s.nextItem && nextItem)} data-ui="o-item" style="{at('item')}{vars(w.item, "item")}" use:inside={at('item') + vars(w.item, "item")} role="presentation" onpointerdown={(e) => down(e, "item")} onwheel={(e) => wheel(e, "item")}>
        {#if s.nextItem && nextItem}
          {@const it = assets?.items[String(buyNow(nextItem))]}
          {@const goal = nextItem.part ? assets?.items[String(nextItem.id)] : undefined}
          <!-- Com `part`, o componente que o ouro compra e, pequeno no canto, o item do build. -->
          {#if it?.icon && w.item.variant !== "text"}
            <span class="pic" title={goal?.name ?? ""}><img src={icon(it.icon)} alt="" />{#if goal?.icon}<img class="for" src={icon(goal.icon)} alt="" />{/if}</span>
          {/if}
          {#if w.item.variant !== "icon"}
            <span class="txt">
              <span class="label">{t("overlay.buy")}</span>
              <span class="name">{it?.name ?? `#${buyNow(nextItem)}`}</span>
            </span>
          {/if}
          <span class="amount">{num(nextItem.cost)}</span>
        {/if}
        {#each counters as c (c.kind)}
          {@const it = assets?.items[String(c.item)]}
          {@const why = c.kind === "antiheal" ? t(COUNTER.antiheal) : t(COUNTER[c.kind], { pct: pct(Math.round(c.amount * 100)) })}
          <span class="counter" title="{why} · {it?.name ?? ''}">
            {#if it?.icon && w.item.variant !== "text"}<img src={icon(it.icon)} alt="" />{/if}
            {#if w.item.variant !== "icon"}<span class="txt"><span class="label">{why}</span><span class="name">{it?.name ?? `#${c.item}`}</span></span>{/if}
            <span class="amount" class:muted={!c.ready}>{num(c.cost)}</span>
          </span>
        {/each}
        {@render grip("item")}
      </div>
    {/if}

    <!-- Suas estatísticas: KDA, participação em abates e visão por minuto (só os seus números). -->
    {#if s.stats && f.stats && w.stats.show}
      {@const st = f.stats}
      <div class="widget stats {w.stats.variant} {skin(w.stats)}" class:movable={movable("stats")} data-ui="o-stats" style="{at('stats')}{vars(w.stats, "stats")}" use:inside={at('stats') + vars(w.stats, "stats")} role="presentation" onpointerdown={(e) => down(e, "stats")} onwheel={(e) => wheel(e, "stats")}>
        <span><span class="muted">KDA</span> <b>{fixed(st.kda, 1)}</b> <span class="muted">{st.kills}/{st.deaths}/{st.assists}</span></span>
        {#if st.killShare !== null}<span><span class="muted">{t("overlay.kp")}</span> <b>{pct(Math.round(st.killShare * 100))}</b></span>{/if}
        <span><span class="muted">{t("stat.vision")}</span> <b>{fixed(st.visionPerMin, 1)}</b></span>
        {@render grip("stats")}
      </div>
    {/if}

    <!-- Você menos o inimigo da sua posição (o que o placar mostra). -->
    {#if s.opponent && f.opponent && w.opponent.show}
      {@const o = f.opponent}
      {@const src = aliasIcon(o.alias)}
      <div class="widget opponent {w.opponent.variant} {skin(w.opponent)}" class:movable={movable("opponent")} data-ui="o-opponent" style="{at('opponent')}{vars(w.opponent, "opponent")}" use:inside={at('opponent') + vars(w.opponent, "opponent")} role="presentation" onpointerdown={(e) => down(e, "opponent")} onwheel={(e) => wheel(e, "opponent")}>
        <span class="who"><span class="muted">{t("review.vs")}</span>{#if src}<img src={src} alt={o.alias} />{:else}<span>{o.alias}</span>{/if}</span>
        <span><span class="muted">{t("stat.csTotal")}</span> <b class={tone(o.cs)}>{signed(o.cs)}</b></span>
        <span><span class="muted">{t("overlay.level")}</span> <b class={tone(o.level)}>{signed(o.level)}</b></span>
        <span><span class="muted">{t("stat.goldTotal")}</span> <b class={tone(o.gold)}>{signed(o.gold)}</b></span>
        {@render grip("opponent")}
      </div>
    {/if}

    <!-- Volta do dragão e do Barão depois de um abate e nascimento das Vastilarvas e do Arauto (destaque no último
         minuto); a próxima onda com canhão. -->
    {#if objectives.length && w.objectives.show}
      <div class="widget objectives {w.objectives.variant} {skin(w.objectives)}" class:soon={objectives.some((o) => o.soon)} class:movable={movable("objectives")} data-ui="o-objectives" style="{at('objectives')}{vars(w.objectives, "objectives")}" use:inside={at('objectives') + vars(w.objectives, "objectives")} role="presentation" onpointerdown={(e) => down(e, "objectives")} onwheel={(e) => wheel(e, "objectives")}>
        {#each objectives as o (o.kind)}
          <span class="obj" class:soon={o.soon} class:cannon={o.kind === "cannon"}>{t(OBJECTIVE[o.kind])} <b>{mmss(o.seconds)}</b></span>
        {/each}
        {@render grip("objectives")}
      </div>
    {/if}

    <!-- Próxima habilidade pela ordem do build importado, só com ponto sobrando. -->
    {#if s.skillOrder && f.nextSkill && w.skill.show}
      {@const sk = f.nextSkill}
      <div class="widget skill {w.skill.variant} {skin(w.skill)}" class:movable={movable("skill")} data-ui="o-skill" style="{at('skill')}{vars(w.skill, "skill")}" use:inside={at('skill') + vars(w.skill, "skill")} role="presentation" onpointerdown={(e) => down(e, "skill")} onwheel={(e) => wheel(e, "skill")}>
        {#if w.skill.variant === "line"}
          <span><span class="label">{t("overlay.skillUp")}</span> <b>{sk.key}</b> <span class="muted">{sk.order.join(" › ")}</span></span>
        {:else}
          <b class="key">{sk.key}</b>
          <span class="txt"><span class="label">{t("overlay.skillUp")}</span><span class="muted">{sk.order.join(" › ")}</span></span>
        {/if}
        {@render grip("skill")}
      </div>
    {/if}

    <!-- Sem berloque depois do começo da partida. -->
    {#if s.trinket && f.noTrinket && w.trinket.show}
      <div class="widget trinket {w.trinket.variant} {skin(w.trinket)}" class:movable={movable("trinket")} data-ui="o-trinket" style="{at('trinket')}{vars(w.trinket, "trinket")}" use:inside={at('trinket') + vars(w.trinket, "trinket")} role="presentation" onpointerdown={(e) => down(e, "trinket")} onwheel={(e) => wheel(e, "trinket")} title={t("overlay.noTrinket")}>
        <span class="warn">!</span>{#if w.trinket.variant !== "icon"}<span>{t("overlay.noTrinket")}</span>{/if}
        {@render grip("trinket")}
      </div>
    {/if}

    <!-- Janelinhas próprias do tema. -->
    {#each look.custom as c (c.id)}
      {#if customShown(c)}
        <div class="widget custom {skin(c.style)}" class:movable={movable(`custom:${c.id}`)} data-ui="o-custom" data-id={c.id} style="{at(`custom:${c.id}`)}{vars(c.style, `custom:${c.id}`)}" use:inside={at(`custom:${c.id}`) + vars(c.style, `custom:${c.id}`)} role="presentation" onpointerdown={(e) => down(e, `custom:${c.id}`)} onwheel={(e) => wheel(e, `custom:${c.id}`)}>
          <NodeView n={c.node} {data} {numbers} itemIcon={nextItem ? icon(assets?.items[String(buyNow(nextItem))]?.icon) : ""} points={f.graph?.points ?? []} />
          {@render grip(`custom:${c.id}`)}
        </div>
      {/if}
    {/each}

    <!-- Scout dos dois times: no carregamento e com a tecla do placar. -->
    {#if s.scout && f.scout && (f.loading || showTab) && w.scout.show}
      {@const opgg = [...f.scout.enemies, ...f.scout.allies].some((e) => e.season)}
      {@const mode = w.scout.variant as string}
      <div class="widget scout {mode} {skin(w.scout)}" class:movable={movable("scout")} data-ui="o-scout" style="{at('scout')}{vars(w.scout, "scout")}" use:inside={at('scout') + vars(w.scout, "scout")} role="presentation" onpointerdown={(e) => down(e, "scout")} onwheel={(e) => wheel(e, "scout")}>
        {#each [{ ally: false, rows: f.scout.enemies, hidden: f.scout.hiddenEnemies }, { ally: true, rows: f.scout.allies, hidden: f.scout.hiddenAllies }] as side (side.ally)}
          {#if side.rows.length || side.hidden}
            <span class="h team" class:ally={side.ally}>{t(side.ally ? "damageMix.allies" : "damageMix.enemy")}</span>
          {/if}
          {#each side.rows as e, i (e.championId)}
            {#if mode === "cards"}
              <div class="one" class:ally={side.ally}>{@render scoutRow(e, opgg, mode)}</div>
            {:else}
              {#if mode === "table" && !i && !(side.ally && f.scout.enemies.length)}<span class="h"></span><span class="h">{t("scout.solo")}</span><span class="h">{t("scout.flex")}</span><span class="h">{t("scout.champion")}</span><span class="h"></span>{/if}
              {@render scoutRow(e, opgg, mode)}
            {/if}
          {/each}
          {#if side.hidden}<span class="muted foot">{t("scout.hidden", { n: side.hidden })}</span>{/if}
        {/each}
        {#if opgg}<span class="muted foot credit" data-lc-safe>{t("scout.opgg")}</span>{/if}
        {@render grip("scout")}
      </div>
    {/if}

    <!-- Cartas oferecidas agora: a posição entre elas e o motivo, em cima de cada carta. -->
    {#if s.offered && w.offer.show}
      {#each offered as o, i (i)}
        {#if o.place !== null}
          <div class="offer {w.offer.variant} {skin(w.offer)}" class:best={o.place === 1 && !o.avoid && !o.off} class:poor={o.avoid || o.off} data-ui="o-offer" style="left:{o.x * r}px;top:{o.y * r}px;{vars(w.offer)}">
            <b>#{o.place}</b>{#if w.offer.variant !== "badge"} <span><i class={o.tag}>{MARK[o.tag]}</i> {o.avoid ? t("cards.avoid") : o.off ? t("cards.offBuild") : t(TAG[o.tag])}</span>{/if}
          </div>
        {/if}
      {/each}
    {/if}

    <!-- Cartas do ARAM: Desordem: a lista fixa do campeão (sem WR), com a tecla do placar. -->
    {#if showTab && s.cards && f.cards && w.cards.show}
      {@const mode = w.cards.variant as string}
      <div class="widget cards {mode} {skin(w.cards)}" class:movable={movable("cards")} data-ui="o-cards" style="{at('cards')}{vars(w.cards, "cards")}" use:inside={at('cards') + vars(w.cards, "cards")} role="presentation" onpointerdown={(e) => down(e, "cards")} onwheel={(e) => wheel(e, "cards")}>
        {#each rarities(f.cards) as [rarity, list] (rarity)}
          <div class="rar {rarity}">
            <span class="r-name">{t(`cards.${rarity}`)}</span>
            {#each list.slice(0, CARDS) as c (c.name)}
              <span class="c">{#if mode !== "compact"}{#if c.icon}<img src={icon(c.icon)} alt="" title={c.name} onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = "hidden")} />{:else}<span class="noimg"></span>{/if}{/if}{#if mode !== "icons"}<span class="c-name">{c.name}</span>{/if}<i class={c.tag}>{MARK[c.tag]}</i></span>
            {/each}
          </div>
        {/each}
        {#if f.cards.avoid.length}
          <div class="rar avoid"><span class="r-name">{t("cards.avoid")}</span><span class="c-name">{f.cards.avoid.map((c) => c.name).join(", ")}</span></div>
        {/if}
        <span class="src credit" data-lc-safe>{f.cards.style ? `${t("cards.build")} ${t(`cards.style.${f.cards.style}`)} · ` : ""}arammayhem.com</span>
        {@render grip("cards")}
      </div>
    {/if}

    {#if showTab && s.goldDiff && w.lane.show}
      {#each f.lanes as lane, i (i)}
        <div class="lane {w.lane.variant}" class:ally={lane.allyAhead} data-ui="o-lane" style="left:{lane.x * r}px;top:{lane.y * r}px;{vars(w.lane)}">
          {#if w.lane.variant === "bar"}<i class="track"><i style:width="{Math.min(50, lane.gold / 60)}%"></i></i>{/if}
          {#if lane.allyAhead}<span class="arrow">◀</span>{/if}
          <span>{num(lane.gold)}</span>
          {#if !lane.allyAhead}<span class="arrow">▶</span>{/if}
        </div>
      {/each}
    {/if}

    {#if showTab && s.goldGraph && f.graph && w.graph.show}
      {@const g = f.graph}
      {@const gw = g.rect.w * r * (w.graph.scale as number) * size("graph")}
      {@const gh = g.rect.h * r * (w.graph.scale as number) * size("graph")}
      {@const p = graphPaths(g.points, gw, gh)}
      {@const place = pos("graph")}
      <div class="graph {skin(w.graph)}" class:movable={movable("graph")} data-ui="o-graph" style="left:{place ? `${place[0] * 100}%` : `${g.rect.x * r}px`};top:{place ? `${place[1] * 100}%` : `${g.rect.y * r}px`};width:{gw}px;height:{gh}px;{vars(w.graph, "graph")}"
        use:inside={`${place}${gw}`} role="presentation" onpointerdown={(e) => down(e, "graph")} onwheel={(e) => wheel(e, "graph")}>
        <svg width={gw} height={gh} viewBox="0 0 {gw} {gh}" aria-hidden="true">
          <defs>
            <clipPath id="above"><rect x="0" y="0" width={gw} height={p.mid} /></clipPath>
            <clipPath id="below"><rect x="0" y={p.mid} width={gw} height={gh - p.mid} /></clipPath>
          </defs>
          <line x1="0" x2={gw} y1={p.mid} y2={p.mid} class="zero" />
          {#if w.graph.variant === "bars"}
            {#each bars(g.points, gw, gh) as b, i (i)}<rect x={b.x} y={b.y} width={b.w} height={b.h} class="col" class:ally={b.ally} />{/each}
          {:else}
            {#if w.graph.variant === "area"}
              <path d={p.area} class="area ally" clip-path="url(#above)" />
              <path d={p.area} class="area enemy" clip-path="url(#below)" />
            {/if}
            <path d={p.line} class="line" style:stroke-width={w.graph.thickness as number} />
          {/if}
        </svg>
        <span class="g-title">{t("overlay.graph")}</span>
        <span class="g-top">+{num(Math.round(p.top))}</span>
        <span class="g-bottom">−{num(Math.round(p.top))}</span>
        {@render grip("graph")}
      </div>
    {/if}
  </div>
{/if}

<style>
  :global(html.overlay), :global(html.overlay body) { background: transparent !important; overflow: hidden; }
  :global(html.overlay-dev body) { background: #2a2f36 !important; }
  .root { position: fixed; inset: 0; pointer-events: none; font: var(--o-weight) calc(13px * var(--k)) / 1.2 var(--o-font); color: var(--o-text); }
  .guide { position: absolute; border: 1px dashed rgba(200, 170, 110, 0.7); pointer-events: none; }
  .edit-bar {
    position: absolute; top: 12px; left: 50%; transform: translateX(-50%); display: flex; gap: 10px; align-items: center;
    background: rgba(1, 10, 19, 0.92); border: 1px solid #c8aa6e; border-radius: 6px; padding: 6px 10px; color: #f0e6d2;
    font: 13px/1.3 "Segoe UI", system-ui, sans-serif; pointer-events: auto; max-width: 90vw;
  }
  .edit-bar button { pointer-events: auto; background: #0a1428; color: #f0e6d2; border-color: #c8aa6e; }

  /* Caixa comum: `--a` é a opacidade de fábrica de cada janelinha; a do tema multiplica. */
  .widget, .graph, .offer {
    --a: 0.78;
    --fill: color-mix(in srgb, var(--w-bg, var(--o-bg)) min(100%, calc(var(--a) * var(--wo, 1) * var(--o-op) * 100%)), transparent);
    --edge: var(--w-border, var(--o-border));
    --hi: var(--w-accent, var(--o-accent));
    color: var(--w-text, var(--o-text)); font-size: calc(13px * var(--k));
    background: var(--fill); border: calc(var(--o-bw) * 1px) solid var(--edge); border-radius: calc(var(--o-r) * 1px); box-shadow: var(--o-shadow);
  }
  .skin-flat { border-color: transparent; }
  .skin-glass { background: linear-gradient(160deg, rgb(255 255 255 / 0.16), rgb(255 255 255 / 0.03) 60%), color-mix(in srgb, var(--fill) 80%, transparent); border-color: rgb(255 255 255 / 0.16); }
  .skin-outline { background: none; }
  .skin-edge { border-width: 0; border-inline-start: calc(3px * var(--k)) solid var(--hi); }
  .skin-bare { background: none; border-color: transparent; box-shadow: none; text-shadow: 0 0 3px #000, 0 1px 2px #000; }
  .widget {
    position: absolute; display: flex; align-items: center; gap: calc(6px * var(--k)); white-space: nowrap;
    padding: calc(3px * var(--k)) calc(7px * var(--k)); text-shadow: 0 0 2px #000;
  }
  .movable { pointer-events: auto; cursor: grab; outline: 1px dashed #c8aa6e; }
  /* Na partida (tecla do placar segurada), a moldura e a alça só com o mouse em cima. */
  .loose .movable:not(:hover) { outline-color: transparent; }
  .loose .movable:not(:hover) > .grip { opacity: 0; }
  /* Alça de tamanho (só no modo de ajuste): fica dentro da caixa, que o gráfico corta o que passa dela. */
  .grip {
    position: absolute; right: 0; bottom: 0; width: 14px; height: 14px; cursor: nwse-resize; pointer-events: auto; touch-action: none;
    background: linear-gradient(135deg, transparent 50%, #c8aa6e 50%); border-bottom-right-radius: inherit;
  }
  .grip:hover { background: linear-gradient(135deg, transparent 50%, #f0e6d2 50%); }
  .muted { color: var(--o-muted); font-weight: 400; }
  .good { color: var(--o-good); }
  .bad { color: var(--o-bad); }
  /* Créditos (`data-lc-safe`, o que se herda é fixado em `+page.svelte`): cor, fonte e tamanho mínimo
     fixos, sem `var()` do tema; o `--k` (tamanho da janelinha) só aumenta. `span.` vence `.src`/`.foot`. */
  span.credit { font: 400 max(9px, calc(9px * var(--k))) / 1.2 "Segoe UI", system-ui, sans-serif; color: #a09b8c; text-shadow: 0 0 2px #000; pointer-events: none; }
  .scout span.credit { font-size: max(10px, calc(10px * var(--k))); }

  .inhib, .lane, .spell { --fill: color-mix(in srgb, var(--w-bg, #000) min(100%, calc(var(--a) * var(--wo, 1) * 100%)), transparent); background: var(--fill); }
  .inhib {
    --a: 0.75; --hi: currentColor;
    position: absolute; transform: translate(-50%, -50%); padding: 0 calc(3px * var(--k)); border-radius: 3px;
    color: var(--w-text, var(--o-ally)); font-size: calc(12px * var(--k)); text-shadow: 0 0 2px #000;
  }
  .inhib.ally { color: var(--w-text, var(--o-enemy)); }
  .inhib.pill { border-radius: 99px; padding: 0 calc(6px * var(--k)); border: 1px solid currentColor; }
  .inhib.text { background: none; text-shadow: 0 0 3px #000, 0 0 2px #000; }
  .inhib.ring { background: none; padding: 0; font-size: calc(9px * var(--k)); }

  .goal { display: grid; justify-items: start; gap: calc(2px * var(--k)); min-width: calc(130px * var(--k)); }
  .goal .h, .toast .h { color: var(--hi); font-size: calc(9px * var(--k)); text-transform: uppercase; letter-spacing: 0.04em; }
  .goal .gl { display: flex; align-items: baseline; gap: calc(3px * var(--k)); }
  .goal .gl b { font-size: calc(16px * var(--k)); color: var(--w-text, var(--o-text)); }
  .goal .gl b.good { color: var(--o-good); }
  .goal .gl b.bad { color: var(--o-bad); }
  .goal .pace { margin-inline-start: calc(6px * var(--k)); font-size: calc(11px * var(--k)); }
  .goal .meter { --c: var(--o-bad); width: 100%; height: calc(4px * var(--k)); border-radius: 99px; background: rgb(255 255 255 / 0.12); overflow: hidden; }
  .goal .meter.good { --c: var(--o-good); }
  /* Cedo demais para projetar: nem bom nem ruim. */
  .goal .meter.wait { --c: var(--hi); }
  .goal .meter i { display: block; height: 100%; border-radius: 99px; background: linear-gradient(90deg, color-mix(in srgb, var(--c) 55%, transparent), var(--c)); }
  /* O aviso pendura embaixo da meta, alinhado pela direita (a meta fica no canto direito da tela). */
  .toast {
    position: absolute; top: calc(100% + 6px * var(--k)); inset-inline-end: 0; display: flex; align-items: center; gap: calc(8px * var(--k));
    padding: calc(6px * var(--k)) calc(10px * var(--k)); white-space: nowrap; border-radius: calc(var(--o-r) * 1px);
    background: linear-gradient(100deg, color-mix(in srgb, var(--mc) 26%, transparent), transparent 70%), var(--fill);
    border: calc(var(--o-bw) * 1px) solid color-mix(in srgb, var(--mc) 70%, transparent); box-shadow: 0 0 calc(14px * var(--k)) color-mix(in srgb, var(--mc) 35%, transparent), var(--o-shadow);
    animation: toast-in 0.35s cubic-bezier(0.2, 0.9, 0.3, 1.2), toast-out 0.5s ease-in 4s forwards;
  }
  .toast.alone { position: static; }
  .toast .tt { display: grid; line-height: 1.2; }
  .toast b { font-size: calc(14px * var(--k)); color: var(--mc); }
  .toast .muted { font-size: calc(11px * var(--k)); }
  .toast .star { font-size: calc(22px * var(--k)); color: var(--mc); }
  /* A regra da partida: mais larga, o texto quebra (até 3 linhas) e fica o dobro do tempo. */
  .toast.rule { white-space: normal; width: calc(380px * var(--k)); animation: toast-in 0.35s cubic-bezier(0.2, 0.9, 0.3, 1.2), toast-out 0.5s ease-in 9s forwards; }
  .toast.rule .rt { font-size: calc(12px * var(--k)); font-weight: 600; line-height: 1.3; color: var(--w-text, var(--o-text));
    display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; }
  .toast.gold .coin { color: var(--rank-gold); text-shadow: 0 0 calc(6px * var(--k)) color-mix(in srgb, var(--rank-gold) 60%, transparent); }
  .movable .toast { animation: none; }
  @keyframes toast-in { from { opacity: 0; transform: translateY(calc(-6px * var(--k))) scale(0.96); } }
  @keyframes toast-out { to { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .toast { animation: none; } }
  .cs { display: grid; justify-items: start; gap: calc(2px * var(--k)); }
  .cs b { color: var(--hi); font-size: calc(15px * var(--k)); }
  .cs .stack { display: grid; line-height: 1.05; }
  .cs .stack b { font-size: calc(26px * var(--k)); }
  .lbl { color: var(--o-muted); font-size: calc(11px * var(--k)); line-height: 1.2; }
  .with-ring { display: flex; gap: calc(7px * var(--k)); align-items: center; }
  .with-ring b { font-size: calc(14px * var(--k)); }
  .meter { display: block; width: 100%; height: calc(4px * var(--k)); border-radius: 99px; background: rgb(255 255 255 / 0.14); overflow: hidden; }
  .meter i { display: block; height: 100%; background: var(--hi); }
  .versus { display: grid; grid-template-columns: auto auto auto; column-gap: calc(8px * var(--k)); font-size: calc(12px * var(--k)); }
  .versus .wide { grid-column: 1 / -1; }
  .versus .n { text-align: end; font-variant-numeric: tabular-nums; }
  .versus.bars { grid-template-columns: auto calc(64px * var(--k)) auto; align-items: center; }
  .pair { display: grid; gap: 1px; }
  .pair i { height: calc(4px * var(--k)); border-radius: 99px; background: var(--w-text, var(--o-text)); }
  .pair i.good { background: var(--o-good); }
  .pair i.bad { background: var(--o-bad); }
  .pair i.ref { background: var(--o-muted); opacity: 0.6; }
  .versus.chips { display: flex; flex-wrap: wrap; gap: calc(4px * var(--k)); max-width: calc(220px * var(--k)); }
  .versus .chip { padding: 0 calc(6px * var(--k)); border-radius: 99px; background: rgb(255 255 255 / 0.1); }

  .spells { display: grid; grid-template-columns: repeat(4, auto); row-gap: calc(3px * var(--k)); }
  .spells.icons { grid-auto-flow: column; grid-template-columns: none; grid-template-rows: auto auto; justify-items: center; }
  .spells img { width: calc(20px * var(--k)); height: calc(20px * var(--k)); border-radius: 3px; }
  .spells.icons img { width: calc(26px * var(--k)); height: calc(26px * var(--k)); }
  .spells .champ { border-radius: 50%; }
  .spells b { color: var(--o-enemy); text-align: end; }
  .over { position: relative; display: grid; place-items: center; }
  .over img { filter: brightness(0.45); }
  .over b { position: absolute; font-size: calc(11px * var(--k)); }
  .spell {
    --a: 0.82;
    position: absolute; transform: translate(-50%, -50%); padding: 0 calc(2px * var(--k)); border-radius: 3px;
    color: var(--w-text, var(--o-enemy)); font-size: calc(12px * var(--k)); text-shadow: 0 0 2px #000;
  }

  .widget.scout {
    --a: 0.86;
    display: grid; grid-template-columns: auto auto auto auto auto; gap: calc(3px * var(--k)) calc(7px * var(--k)); padding: calc(4px * var(--k)) calc(6px * var(--k));
    font-size: calc(12px * var(--k));
  }
  .widget.scout.compact { grid-template-columns: auto auto auto auto; }
  .widget.scout.cards { grid-template-columns: minmax(0, 1fr); gap: calc(3px * var(--k)); padding: 0; background: none; border: none; box-shadow: none; }
  .one { display: grid; grid-template-columns: calc(26px * var(--k)) auto auto 1fr auto; gap: 0 calc(8px * var(--k)); align-items: center; padding: calc(4px * var(--k)) calc(8px * var(--k)); background: var(--fill); border-radius: calc(var(--o-r) * 1px); border-inline-start: calc(3px * var(--k)) solid var(--o-enemy); }
  .one.ally { border-inline-start-color: var(--o-ally); }
  .scout .one img { width: calc(26px * var(--k)); height: calc(26px * var(--k)); }
  .scout img { width: calc(18px * var(--k)); height: calc(18px * var(--k)); border-radius: 50%; }
  .scout .h, .versus .h { color: var(--hi); font-size: calc(9px * var(--k)); text-transform: uppercase; }
  .scout .team { grid-column: 1 / -1; color: var(--o-enemy); font-weight: 700; line-height: 1.1; }
  .scout .team.ally { color: var(--o-ally); padding-top: calc(2px * var(--k)); border-top: 1px solid color-mix(in srgb, var(--edge) 65%, transparent); }
  .scout .wide { grid-column: 2 / -1; }
  .scout .foot { grid-column: 1 / -1; font-size: calc(10px * var(--k)); }
  .scout small { font-size: calc(10px * var(--k)); }
  .pills { display: flex; gap: calc(3px * var(--k)); }
  .pills i { font-style: normal; font-size: calc(10px * var(--k)); line-height: 1.4; padding: 0 calc(3px * var(--k)); border: 1px solid currentColor; border-radius: 3px; }
  .pills .off { color: var(--build); }
  .pills .main { color: var(--o-gold); }
  .pills .new { color: var(--o-ally); }
  .rank { font-weight: 700; color: var(--rank-iron); }
  .rank.bronze { color: var(--rank-bronze); }
  .rank.silver { color: var(--rank-silver); }
  .rank.gold { color: var(--rank-gold); }
  .rank.platinum { color: var(--rank-platinum); }
  .rank.emerald { color: var(--rank-emerald); }
  .rank.diamond { color: var(--rank-diamond); }
  .rank.master { color: var(--rank-master); }
  .rank.grandmaster { color: var(--rank-grandmaster); }
  .rank.challenger { color: var(--rank-challenger); }

  .stats.stack, .opponent.stack { display: grid; justify-items: start; gap: calc(1px * var(--k)); }
  .stats b, .opponent b, .objectives b { color: var(--w-text, var(--o-text)); }
  .opponent b.good { color: var(--o-good); }
  .opponent b.bad { color: var(--o-bad); }
  .opponent .who { display: flex; align-items: center; gap: calc(4px * var(--k)); }
  .opponent img { width: calc(22px * var(--k)); height: calc(22px * var(--k)); border-radius: 50%; }
  .objectives.list { flex-direction: column; align-items: flex-start; gap: calc(2px * var(--k)); }
  .objectives.soon { --edge: var(--w-border, var(--o-gold)); box-shadow: 0 0 calc(8px * var(--k)) color-mix(in srgb, var(--o-gold) 55%, transparent), var(--o-shadow); }
  .obj.soon, .obj.soon b { color: var(--o-gold); }
  .skill { --edge: var(--w-border, var(--o-ally)); }
  .skill .key {
    display: grid; place-items: center; width: calc(26px * var(--k)); height: calc(26px * var(--k)); border-radius: calc(var(--o-r) * 1px);
    border: 1px solid var(--w-accent, var(--o-ally)); color: var(--w-accent, var(--o-ally)); font-size: calc(16px * var(--k));
  }
  .skill .txt { display: grid; }
  .skill .label { color: var(--w-accent, var(--o-ally)); font-size: calc(10px * var(--k)); text-transform: uppercase; }
  .skill.line b { color: var(--w-accent, var(--o-ally)); }
  .trinket { --edge: var(--w-border, var(--warn)); color: var(--w-text, var(--warn)); }
  .trinket .warn {
    display: grid; place-items: center; width: calc(16px * var(--k)); height: calc(16px * var(--k)); border-radius: 50%;
    background: var(--w-accent, var(--warn)); color: #010a13; font-size: calc(11px * var(--k)); text-shadow: none;
  }

  .item { --edge: var(--w-border, var(--o-good)); }
  .item:not(.skin-flat, .skin-bare, .skin-edge) { box-shadow: 0 0 calc(8px * var(--k)) color-mix(in srgb, var(--edge) 50%, transparent); }
  .item img { width: calc(30px * var(--k)); height: calc(30px * var(--k)); border-radius: 3px; }
  .item .pic { position: relative; display: inline-flex; }
  .item .pic img.for { position: absolute; right: calc(-4px * var(--k)); bottom: calc(-4px * var(--k)); width: 45%; height: 45%; border: 1px solid var(--o-gold); border-radius: 2px; }
  .item.stack { flex-direction: column; text-align: center; padding: calc(8px * var(--k)) calc(10px * var(--k)); }
  .item.stack img, .item.icon img { width: calc(40px * var(--k)); height: calc(40px * var(--k)); }
  .item.icon { flex-direction: column; gap: 0; padding: calc(3px * var(--k)); }
  .item .txt { display: grid; }
  .item .label { color: var(--w-accent, var(--o-good)); font-size: calc(10px * var(--k)); text-transform: uppercase; }
  .item .amount { color: var(--o-gold); }
  /* Item contra a composição: linha própria embaixo do próximo item (ou sozinho). */
  .item .counter { display: flex; align-items: center; gap: calc(6px * var(--k)); }
  /* Em linha, o item contra vai embaixo do próximo item, nas mesmas colunas (ícone, nome, preço): com
     flex-wrap a caixa ficava com a largura das duas linhas lado a lado. */
  .item.row:has(.counter), .item.text:has(.counter) { display: grid; grid-template-columns: repeat(3, auto); justify-content: start; }
  .item.text:has(.counter) { grid-template-columns: repeat(2, auto); }
  .item.row .counter, .item.text .counter { grid-column: 1 / -1; display: grid; grid-template-columns: subgrid; }
  .item:not(.only-counter) .counter { margin-top: calc(2px * var(--k)); padding-top: calc(4px * var(--k)); border-top: 1px solid color-mix(in srgb, var(--o-text) 18%, transparent); }
  .item .counter img { width: calc(24px * var(--k)); height: calc(24px * var(--k)); }
  .item .counter .label { color: var(--w-accent, var(--o-gold)); }
  .item.stack .counter, .item.icon .counter { justify-content: center; }

  .widget.cards:not(.scout) { --a: 0.88; display: grid; gap: calc(6px * var(--k)); width: calc(220px * var(--k)); align-items: start; padding: calc(7px * var(--k)); white-space: normal; }
  .widget.cards.compact { width: calc(170px * var(--k)); }
  .widget.cards.icons { width: auto; }
  .prismatic { --r: var(--prismatic); }
  .rar.gold { --r: var(--card-gold); }
  .silver { --r: var(--card-silver); }
  .avoid { --r: var(--o-bad); }
  .rar { display: grid; gap: calc(2px * var(--k)); border-inline-start: 2px solid var(--r); padding-inline-start: calc(6px * var(--k)); }
  .icons .rar { grid-auto-flow: column; justify-content: start; align-items: center; }
  .icons .rar.avoid { display: none; }
  .r-name { color: var(--r); font-size: calc(10px * var(--k)); text-transform: uppercase; }
  .c { display: grid; grid-template-columns: calc(22px * var(--k)) 1fr auto; gap: calc(5px * var(--k)); align-items: center; }
  .compact .c { grid-template-columns: 1fr auto; }
  .icons .c { grid-template-columns: auto; justify-items: center; gap: 0; }
  .c img, .c .noimg { width: calc(22px * var(--k)); height: calc(22px * var(--k)); }
  .icons .c img, .icons .c .noimg { width: calc(30px * var(--k)); height: calc(30px * var(--k)); }
  .c-name { font-size: calc(12px * var(--k)); line-height: 1.15; }
  .c i { font-style: normal; font-size: calc(11px * var(--k)); }
  i.strong { color: var(--card-gold); }
  i.combo { color: var(--o-good); }
  i.build { color: var(--build); }
  i.class { color: var(--o-ally); }
  .offer {
    --a: 0.92; --edge: var(--w-border, var(--o-muted));
    position: absolute; transform: translate(-50%, calc(-100% - 6px * var(--k))); display: flex; align-items: center; gap: calc(7px * var(--k));
    padding: calc(3px * var(--k)) calc(9px * var(--k)); white-space: nowrap; max-width: calc(340px * var(--k));
  }
  .offer.banner { flex-direction: column; gap: 0; min-width: calc(180px * var(--k)); padding-block: calc(6px * var(--k)); }
  .offer.badge { padding: calc(2px * var(--k)) calc(10px * var(--k)); border-radius: 99px; }
  .offer b { font-size: calc(19px * var(--k)); color: var(--o-muted); }
  .offer.best { --edge: var(--w-border, var(--o-good)); box-shadow: 0 0 calc(10px * var(--k)) color-mix(in srgb, var(--o-good) 55%, transparent); }
  .offer.best b { color: var(--w-accent, var(--o-good)); }
  .offer.poor { --edge: var(--o-bad); color: var(--o-bad); }
  .offer i { font-style: normal; }
  .src { color: var(--o-muted); font-weight: 400; font-size: calc(9px * var(--k)); }

  .lane {
    --a: 0.55;
    position: absolute; transform: translate(-50%, -50%); display: flex; gap: calc(2px * var(--k)); align-items: center;
    color: var(--o-enemy); font-size: calc(14px * var(--k)); text-shadow: 0 0 3px #000, 0 0 2px #000;
    border-radius: 3px; padding: 0 calc(3px * var(--k));
  }
  .lane.ally { color: var(--o-ally); }
  .lane.pill { border-radius: 99px; padding: 0 calc(8px * var(--k)); border: 1px solid currentColor; }
  .lane.text { background: none; }
  .lane.bar { flex-wrap: nowrap; padding-bottom: calc(6px * var(--k)); min-width: calc(60px * var(--k)); justify-content: center; }
  .track { position: absolute; inset-inline: 4px; bottom: calc(2px * var(--k)); height: calc(3px * var(--k)); background: rgb(255 255 255 / 0.15); border-radius: 99px; overflow: hidden; }
  .track i { position: absolute; inset-block: 0; inset-inline-start: 50%; background: currentColor; }
  .ally .track i { inset-inline: auto 50%; }
  .arrow { font-size: calc(11px * var(--k)); }

  .graph { --a: 0.85; position: absolute; box-sizing: content-box; overflow: hidden; border-radius: calc(var(--o-r) * 1.5px); }
  .graph.skin-bare { overflow: visible; }
  .graph svg { display: block; }
  .zero { stroke: color-mix(in srgb, var(--o-muted) 60%, transparent); stroke-dasharray: 4 4; }
  .area.ally { fill: color-mix(in srgb, var(--o-ally) 25%, transparent); }
  .area.enemy { fill: color-mix(in srgb, var(--o-enemy) 25%, transparent); }
  .col { fill: var(--o-enemy); opacity: 0.8; }
  .col.ally { fill: var(--o-ally); }
  .line { fill: none; stroke: var(--hi); stroke-width: 2; }
  .g-title { position: absolute; left: 8px; top: 4px; font-size: calc(11px * var(--k)); color: var(--hi); text-transform: uppercase; }
  .g-top, .g-bottom { position: absolute; right: 6px; font-size: calc(10px * var(--k)); color: var(--o-muted); font-weight: 400; }
  .g-top { top: 4px; }
  .g-bottom { bottom: 4px; }
</style>
