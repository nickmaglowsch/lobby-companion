// Servidor da cópia do histórico do Lobby Companion (issue 106): um Cloudflare Worker com um
// bucket R2 ligado como `BACKUPS`. Só guarda bytes cifrados no PC do jogador (`backup.rs`): não tem
// chave, não lê nada e não sabe de quem é a cópia.
//
//   GET    /v1/b/<id>   a cópia (404 se não existe ou o token não é o dono), com o etag e a hora
//                       da gravação (x-lc-at, ms)
//   PUT    /v1/b/<id>   grava; If-Match <etag> (a versão baixada) ou If-None-Match * (nova)
//   DELETE /v1/b/<id>   apaga
//
// `id` e o token (Authorization: Bearer) são 64 letras hex que o app deriva do segredo guardado na
// conta Riot do jogador. O primeiro PUT fica dono da cópia: o servidor guarda só o SHA-256 do token.
// Limites: 4 MB por cópia (Content-Length obrigatório), uma gravação por minuto por cópia. A gravação
// por cima é condicional no próprio R2 (onlyIf etag): dois PCs com a mesma versão não passam juntos.
// Cópia sem gravação há 1 ano é apagada pela regra de ciclo de vida do bucket (o app regrava a cada
// 6 meses).

export const MAX_BYTES = 4 * 1024 * 1024;
export const MIN_GAP_MS = 60 * 1000;
const MAGIC = [0x4c, 0x43, 0x42, 0x31]; // "LCB1"
const HEX64 = /^[0-9a-f]{64}$/;

async function sha256(text) {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

const reply = (status, headers = {}) => new Response(null, { status, headers });

export async function handle(request, env, now = Date.now()) {
  const { pathname } = new URL(request.url);
  const m = pathname.match(/^\/v1\/b\/([0-9a-f]{64})$/);
  if (!m) return reply(404);
  const id = m[1];
  const auth = request.headers.get("authorization") ?? "";
  const token = auth.startsWith("Bearer ") ? auth.slice(7) : "";
  if (!HEX64.test(token)) return reply(401);
  const owner = await sha256(token);

  if (request.method === "GET") {
    const obj = await env.BACKUPS.get(id);
    if (!obj || obj.customMetadata?.owner !== owner) return reply(404);
    return new Response(obj.body, {
      headers: {
        etag: obj.httpEtag,
        "x-lc-at": obj.customMetadata?.at ?? "0",
        "content-type": "application/octet-stream",
        "cache-control": "no-store",
      },
    });
  }

  const head = await env.BACKUPS.head(id);
  // Token de outro dono: para quem pergunta, a cópia não existe.
  if (head && head.customMetadata?.owner !== owner) return reply(404);

  if (request.method === "DELETE") {
    if (head) await env.BACKUPS.delete(id);
    return reply(204);
  }

  if (request.method === "PUT") {
    const declared = request.headers.get("content-length");
    if (declared === null) return reply(411);
    if (Number(declared) > MAX_BYTES) return reply(413);
    const ifMatch = request.headers.get("if-match");
    const ifNoneMatch = request.headers.get("if-none-match");
    if (head && ifNoneMatch === "*") return reply(412);
    if (head && ifMatch !== null && ifMatch !== head.httpEtag) return reply(412);
    if (!head && ifMatch !== null) return reply(412);
    if (head && now - Number(head.customMetadata?.at ?? 0) < MIN_GAP_MS) return reply(429);
    const body = new Uint8Array(await request.arrayBuffer());
    if (body.length > MAX_BYTES) return reply(413);
    if (body.length < 32 || MAGIC.some((b, i) => body[i] !== b)) return reply(400);
    const options = { customMetadata: { owner, at: String(now) } };
    // Por cima de uma cópia: só se ela ainda é a que o PC baixou (atômico no R2).
    if (head) options.onlyIf = { etagMatches: head.etag };
    const put = await env.BACKUPS.put(id, body, options);
    if (!put) return reply(412);
    return reply(204, { etag: put.httpEtag });
  }

  return reply(405);
}

export default { fetch: (request, env) => handle(request, env) };
