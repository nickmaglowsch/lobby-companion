// Temas que vêm com o app: o padrão e os de `themes/` (na raiz do repositório).
import { DEFAULT, normalize, type Theme } from "./schema";

const files = import.meta.glob<unknown>("../../../themes/*.json", { import: "default", eager: true });

export const BUILTIN: Theme[] = [DEFAULT, ...Object.values(files).map((t) => normalize(t).theme).filter((t): t is Theme => !!t)];
export const builtin = (id: string) => BUILTIN.find((t) => t.id === id);
