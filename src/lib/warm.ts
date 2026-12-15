// Ícones na memória da janela antes de aparecerem: depois dos dados do cliente, aos poucos e só com
// a janela ociosa, os ícones de campeões, feitiços, runas e itens compráveis são decodificados. Assim a
// tier list, a busca, os bans e o build aparecem já com as imagens (o backend serve do disco).
import { championIcon, icon } from "./icons";
import type { Assets } from "./types";

const kept: HTMLImageElement[] = [];
let done = false;

const idle = (f: () => void) =>
  "requestIdleCallback" in window ? requestIdleCallback(f, { timeout: 2000 }) : setTimeout(f, 50);

export function warmIcons(a: Assets) {
  if (done) return;
  done = true;
  const urls = new Set<string>();
  for (const c of Object.values(a.champions)) urls.add(championIcon(c.id));
  for (const s of Object.values(a.spells)) urls.add(icon(s.icon));
  for (const p of Object.values(a.perks)) urls.add(icon(p.icon));
  for (const s of a.styles) urls.add(icon(s.icon));
  // Variantes de Arena/ARAM repetem o ícone; sem preço são as que não se compram.
  for (const i of Object.values(a.items)) if ((i as { price?: number }).price) urls.add(icon(i.icon));
  urls.delete("");
  const queue = [...urls];
  const step = () => {
    // Poucos por vez: o backend lê do disco (ou do cliente, na primeira vez) um de cada vez.
    for (const url of queue.splice(0, 12)) {
      const img = new Image();
      img.decoding = "async";
      img.src = url;
      img.decode().catch(() => {});
      kept.push(img);
    }
    if (queue.length) idle(step);
  };
  idle(step);
}
