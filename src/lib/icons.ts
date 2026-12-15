// Ícones e artes servidos pelo backend a partir do cliente; no navegador, do CommunityDragon.
import { devBrowser } from "./env";
import { cdragonUrl } from "./mockIcons";

/** Ícones servidos pelo backend a partir do cliente (protocolo `lcu`). */
export function icon(path: string | undefined | null): string {
  if (!path) return "";
  if (devBrowser) return cdragonUrl(path);
  const windows = navigator.userAgent.includes("Windows");
  return (windows ? "http://lcu.localhost" : "lcu://localhost") + path;
}

export function championIcon(id: number): string {
  return icon(`/lol-game-data/assets/v1/champion-icons/${id}.png`);
}

/** Arte do campeão (o backend acha o arquivo no cliente); no navegador, do CommunityDragon. */
export function championSplash(id: number): string {
  return devBrowser ? `https://cdn.communitydragon.org/latest/champion/${id}/splash-art/centered` : icon(`/splash/${id}`);
}
