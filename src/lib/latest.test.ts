import { describe, expect, it } from "vitest";
import { latest } from "./latest";

describe("latest", () => {
  it("só o pedido mais novo continua valendo", () => {
    const begin = latest();
    const a = begin();
    expect(a()).toBe(true);
    const b = begin();
    expect(a()).toBe(false);
    expect(b()).toBe(true);
  });
  it("cada contador é independente", () => {
    const x = latest();
    const y = latest();
    const a = x();
    y();
    expect(a()).toBe(true);
  });
});
