// No navegador e nas prévias (mock), os eventos do backend vêm de `mockEmit`. Fica fora do `mockCall.ts`
// (carregado só no primeiro comando) para o `on()` registrar na hora.
const mockListeners = new Map<string, Set<(payload: unknown) => void>>();

export function mockEmit(event: string, payload: unknown) {
  for (const cb of mockListeners.get(event) ?? []) cb(JSON.parse(JSON.stringify(payload)));
}

/** Registra `cb` para o evento; devolve a função que tira o registro. */
export function mockListen(event: string, cb: (payload: unknown) => void): () => void {
  const set = mockListeners.get(event) ?? new Set();
  mockListeners.set(event, set);
  set.add(cb);
  return () => void set.delete(cb);
}
