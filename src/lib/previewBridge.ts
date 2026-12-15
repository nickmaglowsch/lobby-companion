// Ponte entre o estúdio de temas e as prévias dele (iframes desta mesma origem, `?previa=1`): o que o
// estúdio deixa na própria janela para elas e as mensagens que vão e voltam.
import { CUSTOM_LOOK, type Field } from "./theme/schema";
import type { Assets } from "./types";

/** O que o estúdio de temas deixa para as prévias (mesma origem). */
export interface PreviewHost { __lcTheme?: unknown; __lcAssets?: Promise<Assets | null>; __lcLocale?: string }
/** O estúdio, visto de dentro de uma prévia. */
export const parentHost = () => window.parent as unknown as PreviewHost;
/** A janela do próprio estúdio (onde ele deixa o que as prévias leem). */
export const ownHost = () => window as unknown as PreviewHost;

/** Mensagens da ponte: o tema do estúdio para as prévias; da prévia do overlay para o estúdio, a posição
 *  arrastada (`place` = janelinha, "custom:<id>" nas próprias do tema) e o tamanho da alça do canto. */
export type PreviewMessage =
  | { kind: "lc-theme"; theme: unknown }
  | { kind: "lc-pos"; place: string; pos: number[] }
  | { kind: "lc-scale"; place: string; scale: number };
type Kind = PreviewMessage["kind"];

/** Da prévia para o estúdio. */
export function postToStudio(message: Extract<PreviewMessage, { kind: "lc-pos" | "lc-scale" }>) {
  window.parent.postMessage(message, location.origin);
}

/** Do estúdio para todas as prévias abertas. */
export function postToPreviews(message: Extract<PreviewMessage, { kind: "lc-theme" }>) {
  for (const f of document.querySelectorAll("iframe")) f.contentWindow?.postMessage(message, location.origin);
}

/** Ouve as mensagens desses tipos, só desta origem (`fromParent`: só as da janela de cima). Devolve a função
 *  que para de ouvir. */
export function onPreviewMessage<K extends Kind>(kinds: K[], cb: (message: Extract<PreviewMessage, { kind: K }>) => void, fromParent = false): () => void {
  const listener = (e: MessageEvent) => {
    if (e.origin !== location.origin || (fromParent && e.source !== window.parent) || !kinds.includes(e.data?.kind)) return;
    cb(e.data);
  };
  window.addEventListener("message", listener);
  return () => window.removeEventListener("message", listener);
}

const SCALE = CUSTOM_LOOK.scale as Extract<Field, { kind: "number" }>;
/** Tamanho de uma janelinha do overlay no intervalo do `scale` do tema (o mesmo do `settings::widget_scale`). */
export const clampScale = (v: number) => Math.min(SCALE.max, Math.max(SCALE.min, v));
