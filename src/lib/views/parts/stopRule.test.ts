// Regra de parada da sessão (`stopRule.ts`), com os textos reais do `en.json`.
import { describe, expect, it } from "vitest";
import type { MatchLine } from "$lib/types";
import { mockHome } from "$lib/mockProfile";
import { session, type Session } from "./profile";
import { DAY_START, clockName, lastPlayed, stopHit, stopLosses, stopMinutes, stopText, type StopRule } from "./stopRule";

const rule = (o: Partial<StopRule> = {}): StopRule => ({ enabled: true, losses: 3, until: null, ...o });
/** Sessão com `losses` derrotas (sem refeitas) e `wins` vitórias. */
const sess = (losses: number, wins = 0): Session => ({ games: [], wins, losses, lp: null, streak: 0 });
const at = (h: number, m = 0) => new Date(2026, 11, 10, h, m);

describe("validação", () => {
  it("derrotas: inteiro de 1 a 10", () => {
    expect([1, 3, 10].map(stopLosses)).toEqual([1, 3, 10]);
    expect([0, 11, 2.5, -1, NaN, null, undefined].map(stopLosses)).toEqual([null, null, null, null, null, null, null]);
  });
  it("horário: HH:MM de 00:00 a 23:59", () => {
    expect(stopMinutes("00:00")).toBe(0);
    expect(stopMinutes("23:59")).toBe(23 * 60 + 59);
    expect(stopMinutes("07:30")).toBe(450);
    for (const x of ["24:00", "7:30", "12:60", "", "12:00:00", null, undefined]) expect(stopMinutes(x), String(x)).toBeNull();
  });
});

describe("regra de parada", () => {
  it("desligada, sem regra ou sem sessão: nada", () => {
    expect(stopHit(rule({ enabled: false }), sess(5), at(23))).toBeNull();
    expect(stopHit(null, sess(5), at(23))).toBeNull();
    expect(stopHit(undefined, sess(5), at(23))).toBeNull();
    expect(stopHit(rule(), null, at(23))).toBeNull();
  });
  it("derrotas da sessão chegando ao número", () => {
    expect(stopHit(rule(), sess(2, 4), at(20))).toBeNull();
    expect(stopHit(rule(), sess(3, 4), at(20))).toEqual({ kind: "losses", n: 3 });
    expect(stopHit(rule(), sess(4), at(20))).toEqual({ kind: "losses", n: 4 });
    expect(stopHit(rule({ losses: 1 }), sess(1), at(20))).toEqual({ kind: "losses", n: 1 });
  });
  it("sem número (ou inválido), as derrotas não contam", () => {
    expect(stopHit(rule({ losses: null }), sess(9), at(20))).toBeNull();
    expect(stopHit(rule({ losses: 0 }), sess(9), at(20))).toBeNull();
    expect(stopHit(rule({ losses: 12 }), sess(12), at(20))).toBeNull();
  });
  it("horário: passou, no mesmo dia de jogo (atravessa a meia-noite)", () => {
    const r = rule({ losses: null, until: "23:00" });
    expect(stopHit(r, sess(0, 2), at(22, 59))).toBeNull();
    expect(stopHit(r, sess(0, 2), at(23))).toEqual({ kind: "until", at: "23:00" });
    expect(stopHit(r, sess(0, 2), at(1, 30))).toEqual({ kind: "until", at: "23:00" });
    // O dia de jogo vira às 6:00: de manhã ainda não é "depois das 23:00".
    expect(stopHit(r, sess(0, 2), at(DAY_START))).toBeNull();
    expect(stopHit(r, sess(0, 2), at(10))).toBeNull();
  });
  it("horário depois da meia-noite", () => {
    const r = rule({ losses: null, until: "01:00" });
    expect(stopHit(r, sess(0), at(23, 30))).toBeNull();
    expect(stopHit(r, sess(0), at(0, 59))).toBeNull();
    expect(stopHit(r, sess(0), at(1))).toEqual({ kind: "until", at: "01:00" });
    expect(stopHit(r, sess(0), at(5, 59))).not.toBeNull();
  });
  it("horário inválido não conta; as derrotas vêm primeiro", () => {
    expect(stopHit(rule({ losses: null, until: "25:00" }), sess(0), at(23))).toBeNull();
    expect(stopHit(rule({ losses: 2, until: "20:00" }), sess(2), at(23))).toEqual({ kind: "losses", n: 2 });
    expect(stopHit(rule({ losses: 5, until: "20:00" }), sess(2), at(23))).toEqual({ kind: "until", at: "20:00" });
  });
  it("o perfil de exemplo: a sessão tem 3 derrotas (`?tela=inicio&parada=1`)", () => {
    expect(stopHit(rule(), session(mockHome.games, Date.now()), new Date())).toEqual({ kind: "losses", n: 3 });
  });
});

describe("textos", () => {
  it("derrotas com plural e horário no formato do idioma", () => {
    expect(stopText({ kind: "losses", n: 1 })).toBe("Your stop rule: 1 loss in this session");
    expect(stopText({ kind: "losses", n: 3 })).toBe("Your stop rule: 3 losses in this session");
    // O ICU pode pôr um espaço estreito antes do PM.
    const plain = (x: string) => x.replace(/\s/g, " ");
    expect(plain(clockName("23:00"))).toBe("11:00 PM");
    expect(plain(stopText({ kind: "until", at: "23:00" }))).toBe("Your stop rule: it's past 11:00 PM");
  });
});

describe("última partida", () => {
  const g = (id: number, remake = false) => ({ id, remake }) as MatchLine;
  it("a mais nova jogada da sessão, sem refeita", () => {
    expect(lastPlayed({ ...sess(1), games: [g(3, true), g(2), g(1)] })?.id).toBe(2);
    expect(lastPlayed({ ...sess(0), games: [g(3, true)] })).toBeNull();
  });
});
