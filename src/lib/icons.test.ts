// Endereços dos ícones e artes (`icons.ts`).
import { afterEach, describe, expect, it, vi } from "vitest";
import { championIcon, championSplash, icon } from "./icons";

describe("ícones", () => {
  afterEach(() => void vi.unstubAllGlobals());
  it("sem caminho, nada", () => {
    expect(icon("")).toBe("");
    expect(icon(null)).toBe("");
    expect(icon(undefined)).toBe("");
  });
  it("no Windows o protocolo vira http://lcu.localhost; fora dele, lcu://", () => {
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)" });
    expect(icon("/a.png")).toBe("http://lcu.localhost/a.png");
    expect(championIcon(31)).toBe("http://lcu.localhost/lol-game-data/assets/v1/champion-icons/31.png");
    expect(championSplash(31)).toBe("http://lcu.localhost/splash/31");
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (X11; Linux x86_64)" });
    expect(icon("/a.png")).toBe("lcu://localhost/a.png");
  });
});
