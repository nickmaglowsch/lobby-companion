import { describe, expect, it } from "vitest";
// O Worker é JavaScript puro (colado no painel da Cloudflare).
import { handle, MAX_BYTES, MIN_GAP_MS } from "./worker.js";

/** Bucket R2 em memória, com o que o Worker usa. */
function bucket() {
  const items = new Map<string, { body: Uint8Array; customMetadata: Record<string, string>; httpEtag: string; etag: string }>();
  let n = 0;
  return {
    items,
    async get(id: string) {
      const o = items.get(id);
      return o ? { ...o, body: o.body } : null;
    },
    async head(id: string) {
      return items.get(id) ?? null;
    },
    async put(id: string, body: Uint8Array, opts: { customMetadata: Record<string, string>; onlyIf?: { etagMatches: string } }) {
      if (opts.onlyIf && items.get(id)?.etag !== opts.onlyIf.etagMatches) return null;
      const etag = String(++n);
      const o = { body, customMetadata: opts.customMetadata, httpEtag: `"${etag}"`, etag };
      items.set(id, o);
      return o;
    },
    async delete(id: string) {
      items.delete(id);
    },
  };
}

const ID = "a".repeat(64);
const TOKEN = "b".repeat(64);
const OTHER = "c".repeat(64);
const blob = (size = 64) => {
  const b = new Uint8Array(size);
  b.set([0x4c, 0x43, 0x42, 0x31]);
  return b;
};
const req = (method: string, opts: { token?: string; body?: Uint8Array; headers?: Record<string, string>; path?: string } = {}) =>
  new Request(`https://x.workers.dev${opts.path ?? `/v1/b/${ID}`}`, {
    method,
    body: opts.body,
    // O app (reqwest) sempre manda o tamanho; o Request do Node não põe sozinho.
    headers: {
      authorization: `Bearer ${opts.token ?? TOKEN}`,
      ...(opts.body ? { "content-length": String(opts.body.length) } : {}),
      ...(opts.headers ?? {}),
    },
  });

describe("worker da cópia do histórico", () => {
  it("guarda, devolve e apaga só para o dono", async () => {
    const env = { BACKUPS: bucket() };
    expect((await handle(req("GET"), env)).status).toBe(404);
    const put = await handle(req("PUT", { body: blob(), headers: { "if-none-match": "*" } }), env, 0);
    expect(put.status).toBe(204);
    // O servidor não guarda o token, só o hash dele.
    expect(JSON.stringify([...env.BACKUPS.items.values()][0].customMetadata)).not.toContain(TOKEN);
    const got = await handle(req("GET"), env);
    expect(got.status).toBe(200);
    expect(got.headers.get("etag")).toBe('"1"');
    expect(got.headers.get("x-lc-at")).toBe("0");
    expect(new Uint8Array(await got.arrayBuffer())).toEqual(blob());
    // Outro token: a cópia "não existe", nem para gravar por cima ou apagar.
    expect((await handle(req("GET", { token: OTHER }), env)).status).toBe(404);
    expect((await handle(req("PUT", { token: OTHER, body: blob(), headers: { "if-match": '"1"' } }), env, MIN_GAP_MS)).status).toBe(404);
    expect((await handle(req("DELETE", { token: OTHER }), env)).status).toBe(404);
    expect(env.BACKUPS.items.size).toBe(1);
    expect((await handle(req("DELETE"), env)).status).toBe(204);
    expect(env.BACKUPS.items.size).toBe(0);
  });

  it("não sobrescreve a versão de outro PC e espera um minuto entre gravações", async () => {
    const env = { BACKUPS: bucket() };
    await handle(req("PUT", { body: blob(), headers: { "if-none-match": "*" } }), env, 0);
    expect((await handle(req("PUT", { body: blob(), headers: { "if-none-match": "*" } }), env, MIN_GAP_MS)).status).toBe(412);
    expect((await handle(req("PUT", { body: blob(), headers: { "if-match": '"9"' } }), env, MIN_GAP_MS)).status).toBe(412);
    expect((await handle(req("PUT", { body: blob(), headers: { "if-match": '"1"' } }), env, MIN_GAP_MS - 1)).status).toBe(429);
    expect((await handle(req("PUT", { body: blob(), headers: { "if-match": '"1"' } }), env, MIN_GAP_MS)).status).toBe(204);
  });

  it("dois PCs com a mesma versão: só um grava", async () => {
    const env = { BACKUPS: bucket() };
    await handle(req("PUT", { body: blob(), headers: { "if-none-match": "*" } }), env, 0);
    // Os dois leram a versão 1; o R2 recusa o segundo (onlyIf), mesmo que ele tenha passado do head.
    const head = env.BACKUPS.head.bind(env.BACKUPS);
    let paused: () => void = () => {};
    const gate = new Promise<void>((r) => (paused = r));
    let first = true;
    env.BACKUPS.head = async (id: string) => {
      const h = await head(id);
      if (first) {
        first = false;
        await gate;
      }
      return h;
    };
    const slow = handle(req("PUT", { body: blob(40), headers: { "if-match": '"1"' } }), env, MIN_GAP_MS);
    const fast = await handle(req("PUT", { body: blob(48), headers: { "if-match": '"1"' } }), env, MIN_GAP_MS);
    paused();
    expect(fast.status).toBe(204);
    expect((await slow).status).toBe(412);
    expect([...env.BACKUPS.items.values()][0].body.length).toBe(48);
  });

  it("recusa o que não é uma cópia do app", async () => {
    const env = { BACKUPS: bucket() };
    expect((await handle(req("PUT", { body: new Uint8Array(64) }), env)).status).toBe(400);
    expect((await handle(req("PUT", { body: blob(MAX_BYTES + 1) }), env)).status).toBe(413);
    expect((await handle(req("GET", { token: "curto" }), env)).status).toBe(401);
    expect((await handle(req("GET", { path: "/v1/b/../x" }), env)).status).toBe(404);
    expect((await handle(req("POST", { body: blob() }), env)).status).toBe(405);
    const chunked = new Request(`https://x.workers.dev/v1/b/${ID}`, {
      method: "PUT",
      headers: { authorization: `Bearer ${TOKEN}` },
      body: new ReadableStream({ start: (c) => (c.enqueue(blob()), c.close()) }),
      duplex: "half",
    } as RequestInit);
    expect((await handle(chunked, env)).status).toBe(411);
    expect(env.BACKUPS.items.size).toBe(0);
  });
});
