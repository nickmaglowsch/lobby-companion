// Ponte entre o estúdio e as prévias (`previewBridge.ts`): o limite do tamanho e o filtro das mensagens.
import { afterEach, describe, expect, it, vi } from "vitest";
import { CUSTOM_LOOK } from "./theme/schema";
import { clampScale, onPreviewMessage } from "./previewBridge";

describe("clampScale", () => {
  it("o intervalo do `scale` do tema", () => {
    const f = CUSTOM_LOOK.scale as { min: number; max: number };
    expect([clampScale(0.1), clampScale(1.3), clampScale(9)]).toEqual([f.min, 1.3, f.max]);
    expect([f.min, f.max]).toEqual([0.5, 2.5]);
  });
});

describe("onPreviewMessage", () => {
  afterEach(() => void vi.unstubAllGlobals());
  const setup = () => {
    let listener: ((e: unknown) => void) | null = null;
    const parent = {};
    vi.stubGlobal("location", { origin: "http://app" });
    vi.stubGlobal("window", { parent, addEventListener: (_: string, f: (e: unknown) => void) => (listener = f), removeEventListener: () => (listener = null) });
    return { parent, send: (e: object) => listener?.(e), live: () => !!listener };
  };
  it("só desta origem e dos tipos pedidos", () => {
    const { send } = setup();
    const got: unknown[] = [];
    onPreviewMessage(["lc-pos", "lc-scale"], (m) => got.push(m));
    send({ origin: "http://app", data: { kind: "lc-pos", place: "cs", pos: [0.1, 0.2] } });
    send({ origin: "http://outro", data: { kind: "lc-pos", place: "cs", pos: [0, 0] } });
    send({ origin: "http://app", data: { kind: "lc-theme", theme: {} } });
    send({ origin: "http://app", data: "texto" });
    expect(got).toEqual([{ kind: "lc-pos", place: "cs", pos: [0.1, 0.2] }]);
  });
  it("`fromParent`: só da janela de cima; parar tira o ouvinte", () => {
    const { parent, send, live } = setup();
    const got: unknown[] = [];
    const stop = onPreviewMessage(["lc-theme"], (m) => got.push(m.theme), true);
    send({ origin: "http://app", source: {}, data: { kind: "lc-theme", theme: 1 } });
    send({ origin: "http://app", source: parent, data: { kind: "lc-theme", theme: 2 } });
    expect(got).toEqual([2]);
    stop();
    expect(live()).toBe(false);
  });
});
