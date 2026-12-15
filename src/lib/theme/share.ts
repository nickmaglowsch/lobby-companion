// Compartilhar um tema: um texto só ("LCT1." + JSON comprimido em base64url) ou o arquivo
// `.lctheme.json`. Ler aceita o código, o JSON puro ou a resposta de uma IA com o JSON no meio.
import { compact, MAX_BYTES, normalize, type Result, type Theme } from "./schema";

const PREFIX = "LCT1.";

/** Os 16 primeiros dígitos (hex) do SHA-256 do texto. */
export async function hashText(text: string): Promise<string> {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(d)].slice(0, 8).map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** Igual ao `hashOf` do repositório de temas: os 16 primeiros dígitos do SHA-256 do JSON compacto. */
export const hashOf = (th: Theme): Promise<string> => hashText(JSON.stringify(compact(th)));

export function toBase64(bytes: Uint8Array): string {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

async function drain(stream: ReadableStream<Uint8Array>, max: number): Promise<Uint8Array> {
  const reader = stream.getReader();
  const parts: Uint8Array[] = [];
  let n = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    n += value.length;
    // Código que "explode" ao descomprimir para aqui.
    if (n > max) {
      await reader.cancel().catch(() => {});
      throw new Error(`larger than ${max / 1e6} MB`);
    }
    parts.push(value);
  }
  const out = new Uint8Array(n);
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

const pipe = (bytes: Uint8Array, through: CompressionStream | DecompressionStream, max: number) =>
  drain(new Blob([bytes as BlobPart]).stream().pipeThrough(through) as ReadableStream<Uint8Array>, max);

export async function toCode(t: Theme): Promise<string> {
  const bytes = await pipe(new TextEncoder().encode(JSON.stringify(compact(t))), new CompressionStream("deflate-raw"), MAX_BYTES * 2);
  return PREFIX + toBase64(bytes).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

const fail = (msg: string): Result => ({ theme: null, errors: [msg], warnings: [] });

/** JSON no texto: o texto inteiro, um bloco de código ou do primeiro "{" ao último "}". */
function findJson(text: string): unknown {
  const blocks = [...text.matchAll(/```(?:json)?\s*\n([\s\S]*?)```/g)].map((m) => m[1]).reverse();
  let error: unknown;
  for (const x of [text, ...blocks, text.slice(text.indexOf("{"), text.lastIndexOf("}") + 1)]) {
    try {
      return JSON.parse(x);
    } catch (e) {
      error = e;
    }
  }
  throw error;
}

export async function fromText(raw: string): Promise<Result> {
  const text = raw.replace(/^﻿/, "").trim();
  try {
    if (text.startsWith(PREFIX)) {
      const b64 = text.slice(PREFIX.length).replace(/\s+/g, "").replace(/-/g, "+").replace(/_/g, "/");
      const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
      const json = await pipe(bytes, new DecompressionStream("deflate-raw"), MAX_BYTES);
      return normalize(JSON.parse(new TextDecoder().decode(json)));
    }
    if (text.length > MAX_BYTES * 1.1) return fail(`larger than ${MAX_BYTES / 1e6} MB`);
    return normalize(findJson(text));
  } catch (e) {
    return fail(e instanceof Error ? e.message : String(e));
  }
}

// ----- zip sem compressão (a skill em um arquivo só) -----

const TABLE = Uint32Array.from({ length: 256 }, (_, n) => {
  for (let k = 0; k < 8; k++) n = n & 1 ? 0xedb88320 ^ (n >>> 1) : n >>> 1;
  return n >>> 0;
});
function crc(b: Uint8Array): number {
  let c = 0xffffffff;
  for (const x of b) c = TABLE[(c ^ x) & 255] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

export function zip(files: Record<string, string>): Uint8Array {
  const enc = new TextEncoder();
  /** Números little-endian: [valor, bytes]. */
  const le = (...pairs: [number, number][]) => pairs.flatMap(([v, n]) => Array.from({ length: n }, (_, i) => (v >>> (8 * i)) & 255));
  const body: number[][] = [];
  const dir: number[][] = [];
  let at = 0;
  for (const [name, text] of Object.entries(files)) {
    const n = enc.encode(name);
    const d = enc.encode(text);
    // Data fixa (1980-01-01): o mesmo conteúdo dá o mesmo arquivo. 0x800: nomes em UTF-8.
    const common = le([20, 2], [0x800, 2], [0, 2], [0, 2], [0x21, 2], [crc(d), 4], [d.length, 4], [d.length, 4], [n.length, 2], [0, 2]);
    const head = [...le([0x04034b50, 4]), ...common, ...n];
    body.push(head, Array.from(d));
    dir.push([...le([0x02014b50, 4], [20, 2]), ...common, ...le([0, 2], [0, 2], [0, 2], [0, 4], [at, 4]), ...n]);
    at += head.length + d.length;
  }
  const size = dir.reduce((a, d) => a + d.length, 0);
  const end = le([0x06054b50, 4], [0, 2], [0, 2], [dir.length, 2], [dir.length, 2], [size, 4], [at, 4], [0, 2]);
  return Uint8Array.from([...body, ...dir, end].flat());
}
