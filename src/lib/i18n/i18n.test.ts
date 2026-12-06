// Idioma da janela (`index.svelte.ts`): arquivo de cada locale, interpolação, plural, inglês de reserva
// e os formatos de número.
import { afterEach, describe, expect, it } from "vitest";
import { signed } from "$lib/views/parts/fmt";
import { compare, fileFor, fixed, i18n, laneName, LOCALES, lower, num, pct, phaseName, pts, setLocale, t } from "./index.svelte";

/** Arquivos de tradução da janela (sem o `.json`). */
const FILES = Object.keys(import.meta.glob("./locales/*.json")).map((f) => f.slice("./locales/".length, -".json".length));

afterEach(async () => {
  await setLocale("en_US");
});

describe("fileFor", () => {
  it("variantes dividem o arquivo", () => {
    expect(fileFor("en_US")).toBe("en");
    expect(fileFor("en_GB")).toBe("en");
    expect(fileFor("en_SG")).toBe("en");
    expect(fileFor("es_MX")).toBe("es_MX");
    expect(fileFor("es_AR")).toBe("es_MX");
    expect(fileFor("es_ES")).toBe("es_ES");
    expect(fileFor("zh_MY")).toBe("zh_CN");
    expect(fileFor("zh_CN")).toBe("zh_CN");
    expect(fileFor("zh_TW")).toBe("zh_TW");
    expect(fileFor("pt_BR")).toBe("pt_BR");
  });
  it("o resto usa o idioma", () => {
    expect(fileFor("fr_FR")).toBe("fr");
    expect(fileFor("ja_JP")).toBe("ja");
    expect(fileFor("ar_AE")).toBe("ar");
  });
  it("locale fora da lista do cliente cai no inglês", () => {
    expect(fileFor("xx_YY")).toBe("en");
    expect(fileFor("de_AT")).toBe("en");
    expect(fileFor("")).toBe("en");
  });
  it("todo locale do cliente tem arquivo, e todo arquivo é usado (22)", () => {
    expect(LOCALES).toHaveLength(28);
    const used = new Set(LOCALES.map(([l]) => fileFor(l)));
    for (const f of used) expect(FILES).toContain(f);
    expect([...used].sort()).toEqual([...FILES].sort());
    expect(FILES).toHaveLength(22);
  });
});

describe("t", () => {
  it("traduz e, sem a chave, devolve a própria chave", () => {
    expect(t("nav.home")).toBe("Home");
    expect(t("nao.existe")).toBe("nao.existe");
  });
  it("troca {nome} pelos parâmetros, formatando números no idioma", () => {
    expect(t("review.compare", { stat: "CS/min", value: "6.2", target: "7.2", against: "x" })).toBe("CS/min: 6.2 vs 7.2 (x)");
    expect(t("lib.points", { value: 1234 })).toBe("1,234 pts");
  });
  it("deixa como está o {nome} sem parâmetro", () => {
    expect(t("review.compare", { stat: "A" })).toBe("A: {value} vs {target} ({against})");
  });
  it("não interpreta $ do texto do parâmetro", () => {
    expect(t("lib.points", { value: "$& $1" })).toBe("$& $1 pts");
  });
  it("usa a forma de plural do idioma com `count` numérico", () => {
    expect(t("patch.days", { count: 1 })).toBe("Last 1 day");
    expect(t("patch.days", { count: 7 })).toBe("Last 7 days");
    expect(t("patch.days", { count: 0 })).toBe("Last 0 days");
  });
  it("usa as formas do russo (few, many) e cai em other quando falta", async () => {
    await setLocale("ru_RU");
    expect(t("patch.days", { count: 1 })).toBe("Последний 1 день");
    expect(t("patch.days", { count: 3 })).toBe("Последние 3 дня");
    expect(t("patch.days", { count: 5 })).toBe("Последние 5 дней");
  });
});

describe("setLocale", () => {
  it("carrega o idioma e o formato dos números", async () => {
    await setLocale("pt_BR");
    expect(i18n.locale).toBe("pt_BR");
    expect(i18n.tag).toBe("pt-BR");
    expect(i18n.rtl).toBe(false);
    expect(t("nav.home")).toBe("Início");
    expect(num(1234.5)).toBe("1.234,5");
    expect(t("lib.points", { value: 1234 })).toBe("1.234 pts");
  });
  it("texto igual ao inglês (buraco no arquivo compacto) cai no inglês", async () => {
    await setLocale("pt_BR");
    expect(t("mode.aram")).toBe("ARAM");
  });
  it("variante usa o arquivo dela, mas o formato do próprio locale", async () => {
    await setLocale("es_AR");
    expect(i18n.locale).toBe("es_AR");
    expect(i18n.tag).toBe("es-AR");
    await setLocale("es_MX");
    const mx = t("nav.home");
    await setLocale("es_AR");
    expect(t("nav.home")).toBe(mx);
  });
  it("locale desconhecido volta ao inglês", async () => {
    await setLocale("pt_BR");
    await setLocale("xx_YY");
    expect(i18n.locale).toBe("en_US");
    expect(t("nav.home")).toBe("Home");
  });
  it("vale o último pedido, mesmo com trocas rápidas", async () => {
    const a = setLocale("pt_BR");
    const b = setLocale("fr_FR");
    await Promise.all([a, b]);
    expect(i18n.locale).toBe("fr_FR");
    expect(t("nav.home")).not.toBe("Início");
  });
  it("árabe é da direita para a esquerda", async () => {
    await setLocale("ar_AE");
    expect(i18n.rtl).toBe(true);
    expect(i18n.tag).toBe("ar-AE");
  });
});

describe("números", () => {
  it("pct recebe de 0 a 100 e mostra uma casa", () => {
    expect(pct(51.8)).toBe("51.8%");
    expect(pct(0)).toBe("0.0%");
    expect(pct(100)).toBe("100.0%");
  });
  it("pts põe o sinal (menos tipográfico) e as casas pedidas", () => {
    expect(pts(1.2)).toBe("+1.20");
    expect(pts(-0.35)).toBe("−0.35");
    expect(pts(0)).toBe("+0.00");
    expect(pts(1520, 0)).toBe("+1,520");
    expect(pts(-11.1, 1)).toBe("−11.1");
  });
  it("pts não mostra \"−0\" quando o arredondado é zero", () => {
    expect(pts(-0.001)).toBe("+0.00");
    expect(pts(-0.4, 0)).toBe("+0");
    expect(pts(-0.006)).toBe("−0.01");
  });
  it("pts isola o número como LTR em árabe (senão o sinal vai para o fim)", async () => {
    await setLocale("ar_AE");
    const s = pts(1.2);
    expect(s.startsWith("⁦")).toBe(true);
    expect(s.endsWith("⁩")).toBe(true);
    expect(s).toContain("+");
  });
  it("num e fixed usam o separador do idioma", async () => {
    expect(num(1234567)).toBe("1,234,567");
    expect(fixed(1.25, 1)).toBe("1.3");
    expect(fixed(2)).toBe("2.0");
    expect(fixed(0.5, 0)).toBe("1");
    await setLocale("de_DE");
    expect(num(1234567)).toBe("1.234.567");
    expect(fixed(1.5, 2)).toBe("1,50");
  });
  it("signed (layouts compactos) tem duas casas e sinal", () => {
    expect(signed(0.35)).toBe("+0.35");
    expect(signed(-1.2)).toBe("−1.20");
  });
});

describe("nomes", () => {
  it("laneName traduz, devolve a desconhecida e é vazia sem lane", () => {
    expect(laneName("jungle")).toBe("Jungle");
    expect(laneName("middle")).toBe("Mid");
    expect(laneName("arena")).toBe("arena");
    expect(laneName(null)).toBe("");
    expect(laneName(undefined)).toBe("");
    expect(laneName("")).toBe("");
  });
  it("phaseName traduz a fase do cliente e devolve a desconhecida", () => {
    expect(phaseName("InProgress")).toBe("In game");
    expect(phaseName("ChampSelect")).toBe("Champion select");
    expect(phaseName("Nova")).toBe("Nova");
  });
  it("compare e lower seguem o idioma", async () => {
    expect(["Zed", "Ahri", "Évelynn"].sort(compare)).toEqual(["Ahri", "Évelynn", "Zed"]);
    expect(lower("KAI'SA")).toBe("kai'sa");
    await setLocale("tr_TR");
    expect(lower("I")).toBe("ı");
  });
});
