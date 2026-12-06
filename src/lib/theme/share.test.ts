// Compartilhar um tema (`share.ts`): código `LCT1.`, leitura de JSON solto ou no meio de uma resposta, e o zip.
import { describe, expect, it } from "vitest";
import { compact, DEFAULT, FORMAT, MAX_BYTES, normalize } from "./schema";
import { fromText, toBase64, toCode, zip } from "./share";

const theme = normalize({
  format: FORMAT, id: "teste", name: "Teste ★ ção", description: "Números e nomes inventados",
  colors: { bg: "#000000", accent: "#ff00aa" }, shape: { radius: 12 }, css: ".a { color: red }",
}).theme!;

describe("toBase64", () => {
  it("é o base64 padrão, também para arquivos maiores que um bloco (32 KB)", () => {
    const bytes = Uint8Array.from({ length: 100_000 }, (_, i) => (i * 31 + 7) & 255);
    expect(toBase64(bytes)).toBe(btoa(Array.from(bytes, (c) => String.fromCharCode(c)).join("")));
    expect(toBase64(new Uint8Array())).toBe("");
  });
});

describe("toCode e fromText", () => {
  it("ida e volta pelo código", async () => {
    const code = await toCode(theme);
    expect(code.startsWith("LCT1.")).toBe(true);
    // base64url sem "=": cabe numa linha de chat sem escapes.
    expect(code.slice(5)).toMatch(/^[A-Za-z0-9_-]+$/);
    const r = await fromText(code);
    expect(r.errors).toEqual([]);
    expect(r.theme).toEqual(theme);
  });
  it("o mesmo tema dá o mesmo código, e o padrão cabe em poucos caracteres", async () => {
    expect(await toCode(theme)).toBe(await toCode(theme));
    expect((await toCode(DEFAULT)).length).toBeLessThan(200);
  });
  it("aceita o código quebrado em linhas, com espaços e BOM", async () => {
    const code = await toCode(theme);
    const broken = `﻿  ${code.slice(0, 20)}\n${code.slice(20, 40)} \r\n${code.slice(40)}  `;
    expect((await fromText(broken)).theme).toEqual(theme);
  });
  it("aceita o JSON puro, num bloco de código ou no meio de um texto", async () => {
    const json = JSON.stringify(compact(theme), null, 2);
    expect((await fromText(json)).theme).toEqual(theme);
    expect((await fromText(`Aqui está o tema:\n\n\`\`\`json\n${json}\n\`\`\`\n\nBom jogo!`)).theme).toEqual(theme);
    expect((await fromText(`Pronto! ${json} Qualquer coisa, peça.`)).theme).toEqual(theme);
  });
  it("com vários blocos, vale o último que é JSON", async () => {
    const old = JSON.stringify({ ...compact(theme), name: "Antigo" });
    const fresh = JSON.stringify({ ...compact(theme), name: "Novo" });
    const text = `Primeiro:\n\`\`\`json\n${old}\n\`\`\`\nCorrigido:\n\`\`\`\n${fresh}\n\`\`\`\n`;
    expect((await fromText(text)).theme?.name).toBe("Novo");
  });
  it("passa pelo validador: tema inválido volta com o erro", async () => {
    const r = await fromText(JSON.stringify({ ...compact(theme), css: "body { background: url(https://x.example/a.png) }" }));
    expect(r.theme).toBeNull();
    expect(r.errors[0]).toMatch(/url\(\) is not allowed/);
  });
  it("texto sem tema, código quebrado ou vazio dão erro, sem lançar exceção", async () => {
    for (const text of ["", "oi", "{ não é json }", "LCT1.!!!", "LCT1.AAAA"]) {
      const r = await fromText(text);
      expect(r.theme).toBeNull();
      expect(r.errors).toHaveLength(1);
    }
  });
  it("recusa texto grande demais antes de ler", async () => {
    const r = await fromText(`{"name": "${"x".repeat(MAX_BYTES * 1.1 + 10)}"}`);
    expect(r.errors).toEqual(["larger than 3 MB"]);
  });
  it("para de descomprimir um código que \"explode\" (mais de 3 MB)", async () => {
    // 4 MB de espaços viram poucos KB comprimidos.
    const big = new Blob([new Uint8Array(4_000_000).fill(32)]).stream().pipeThrough(new CompressionStream("deflate-raw"));
    const bytes = new Uint8Array(await new Response(big).arrayBuffer());
    expect(bytes.length).toBeLessThan(50_000);
    const code = "LCT1." + toBase64(bytes).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    const r = await fromText(code);
    expect(r.theme).toBeNull();
    expect(r.errors).toEqual(["larger than 3 MB"]);
  });
});

describe("zip", () => {
  const u16 = (b: Uint8Array, at: number) => b[at] | (b[at + 1] << 8);
  const u32 = (b: Uint8Array, at: number) => (b[at] | (b[at + 1] << 8) | (b[at + 2] << 16) | (b[at + 3] << 24)) >>> 0;
  const text = (b: Uint8Array, at: number, n: number) => new TextDecoder().decode(b.subarray(at, at + n));

  /** Lê o zip pelo diretório central, como um descompactador faria. */
  function unzip(b: Uint8Array): Record<string, string> {
    const end = b.length - 22;
    expect(u32(b, end)).toBe(0x06054b50);
    const count = u16(b, end + 10);
    let at = u32(b, end + 16);
    const out: Record<string, string> = {};
    for (let i = 0; i < count; i++) {
      expect(u32(b, at)).toBe(0x02014b50);
      expect(u16(b, at + 10)).toBe(0); // sem compressão
      const size = u32(b, at + 20);
      const nameLen = u16(b, at + 28);
      const local = u32(b, at + 42);
      const name = text(b, at + 46, nameLen);
      expect(u32(b, local)).toBe(0x04034b50);
      expect(text(b, local + 30, u16(b, local + 26))).toBe(name);
      out[name] = text(b, local + 30 + nameLen, size);
      at += 46 + nameLen;
    }
    return out;
  }

  it("guarda os arquivos sem compressão, com nomes e conteúdo em UTF-8", () => {
    const files = { "SKILL.md": "# Tema\nOlá ★", "pasta/reference.md": "x".repeat(1000), "vazio.txt": "" };
    const b = zip(files);
    expect(unzip(b)).toEqual(files);
    // Bit 11: nomes em UTF-8.
    expect(u16(b, 6) & 0x800).toBe(0x800);
  });
  it("põe o CRC-32 certo", () => {
    const b = zip({ "a.txt": "hello" });
    expect(u32(b, 14)).toBe(0x3610a686);
    expect(u32(zip({ "a.txt": "" }), 14)).toBe(0);
  });
  it("o mesmo conteúdo dá o mesmo arquivo (data fixa)", () => {
    expect(zip({ a: "1", b: "2" })).toEqual(zip({ a: "1", b: "2" }));
  });
  it("zip vazio é só o fim do diretório", () => {
    const b = zip({});
    expect(b.length).toBe(22);
    expect(unzip(b)).toEqual({});
  });
});
