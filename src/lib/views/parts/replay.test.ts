// Momentos para rever no replay, o que foi sem você e as marcas do gráfico (`replay.ts`), com os textos do `en.json`.
import { describe, expect, it } from "vitest";
import type { Review, ReviewMoment } from "$lib/types";
import { mockReview } from "$lib/mockProfile";
import { missedView, replayView, swingAt, timelineMarks } from "./replay";

const review = (o: Partial<Review> = {}): Review => ({ ...mockReview(1), ...o });

describe("para rever no replay", () => {
  it("em ordem de tempo, com o objetivo e a chance da luta", () => {
    expect(replayView(review())).toEqual([
      { t: 342000, kind: "firstDeath", text: "Your first death", detail: "" },
      { t: 1200000, kind: "costliestFight", text: "The fight that cost your team the most", detail: "58.0% → 35.0%" },
      { t: 1262000, kind: "firstObjectiveLost", text: "First epic objective the enemy took", detail: "Dragon" },
    ]);
  });
  it("tipo desconhecido e tempo repetido saem", () => {
    const replay = [{ t: 342000, kind: "firstDeath" }, { t: 342000, kind: "costliestFight" }, { t: 9000, kind: "algoNovo" as ReviewMoment["kind"] }] as ReviewMoment[];
    expect(replayView(review({ replay })).map((m) => m.kind)).toEqual(["firstDeath"]);
  });
  it("sem a marca do objetivo ou a virada da luta, sem detalhe", () => {
    const r = review({ marks: [], swings: [] });
    expect(replayView(r).map((m) => m.detail)).toEqual(["", "", ""]);
  });
  it("fora do Rift ou resposta antiga sem o campo: nada", () => {
    expect(replayView(review({ rift: false }))).toEqual([]);
    expect(replayView({ ...review(), replay: undefined } as unknown as Review)).toEqual([]);
  });
  it("a virada de um momento, com folga de 5 s nas pontas", () => {
    const { swings } = review();
    expect(swingAt(swings, 1200000)).toBe(swings[1]);
    expect(swingAt(swings, 1186000)).toBe(swings[1]);
    expect(swingAt(swings, 1000000)).toBeNull();
  });
});

describe("sem você", () => {
  it("objetivo com você morto e luta longe, distância arredondada", () => {
    expect(missedView(review())).toEqual([
      { t: 1105000, kind: "fight", text: "Fight without you", where: "you were 6,200 units away" },
      { t: 1262000, kind: "objective", text: "Dragon", where: "you were dead" },
      { t: 1452000, kind: "objective", text: "Baron", where: "you were dead" },
    ]);
  });
  it("objetivo sem nome sai; fora do Rift, nada", () => {
    expect(missedView(review({ missed: [{ t: 1, kind: "objective", objective: null, dead: true, distance: 0 }] }))).toEqual([]);
    expect(missedView(review({ rift: false }))).toEqual([]);
  });
});

describe("marcas do gráfico", () => {
  it("o objetivo sem você diz onde você estava na própria marca; a luta ganha uma marca neutra", () => {
    const marks = timelineMarks(review());
    expect(marks).toHaveLength(review().marks.length + 1);
    expect(marks.find((m) => m.x === 1262000)).toEqual({ x: 1262000, good: false, label: "21:02 Dragon · Enemy team · you were dead" });
    expect(marks.find((m) => m.x === 520000)).toEqual({ x: 520000, good: true, label: "8:40 Dragon · Your team" });
    expect(marks.at(-1)).toEqual({ x: 1105000, good: null, label: "18:25 Fight without you · you were 6,200 units away" });
  });
  it("objetivo sem você sem a marca do inimigo ganha uma", () => {
    const marks = timelineMarks(review({ marks: [] }));
    expect(marks.map((m) => [m.x, m.good])).toEqual([[1105000, null], [1262000, false], [1452000, false]]);
  });
});
