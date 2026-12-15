// Nome, descrição e formato de cada conquista. O catálogo mora no repositório
// `lobby-companion-achievements`: o Rust baixa, confere e manda (`achievement_catalog`), e avisa quando
// muda (evento `achievements`). Cada janela que mostra conquistas carrega na primeira vez que precisa.
import { api } from "$lib/api";
import type { AchievementInfo } from "$lib/types";

let catalog = $state.raw<Map<string, AchievementInfo>>(new Map());
let started = false;

async function load() {
  try {
    useAchievements(await api.achievementCatalog());
  } catch {
    // Sem o catálogo, as conquistas aparecem pelo id; a próxima mudança tenta de novo.
  }
}

/** Troca o catálogo (a carga e os testes: dado assim, não carrega mais sozinho). */
export function useAchievements(list: AchievementInfo[]) {
  started = true;
  catalog = new Map(list.map((a) => [a.id, a]));
}

/** A conquista no catálogo (carrega na primeira vez; `undefined` até chegar ou se saiu dele). */
export function achievementInfo(id: string): AchievementInfo | undefined {
  if (!started) {
    started = true;
    queueMicrotask(() => {
      void load();
      try {
        api.onAchievements(() => void load()).catch(() => {});
      } catch {
        // Fora do app (testes): sem eventos.
      }
    });
  }
  return catalog.get(id);
}
