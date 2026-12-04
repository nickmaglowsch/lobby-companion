// Temas da loja no site (seção #loja): o visitante escolhe um tema e o site inteiro muda, como o app.
// O tema passa pelo mesmo validador do app (normalize, de src/lib/theme/schema.ts) e vira as mesmas
// variáveis CSS (cssFor, de apply.ts), que o assets/lc.css usa. O CSS livre do tema nunca entra aqui:
// ele foi feito para a janela do app, e um tema é de outra pessoa (no site, ele poderia esconder ou
// disfarçar o botão de download). Nomes e descrições vêm de outras pessoas: só como texto.
// O tema escolhido fica no localStorage (id, hash e o CSS já gerado), e o <script> do <head> de cada
// página o aplica antes de desenhar.
import { cssFor } from "./theme/apply.js";
import { isColor, normalize } from "./theme/schema.js";

const KEY = "lc-site-theme";
const MAIN = "hextec";
/** A loja mora no mesmo domínio (GitHub Pages do mesmo dono); no seu PC, na mesma origem. */
const STORE = `${/(^|\.)github\.io$|^(localhost|127\.0\.0\.1)$/.test(location.hostname) ? location.origin : "https://nickmaglowsch.github.io"}/lobby-companion-themes/`;
const SHOTS = [["home", "Tela inicial"], ["tiers", "Tier list"], ["match", "Fim de partida"]];

const $ = (id) => document.getElementById(id);
const list = $("loja-lista");
const name = $("loja-nome");
const about = $("loja-sobre");
const shots = $("loja-prints");
const defaults = { name: name.textContent, about: about.textContent, shots: shots.innerHTML };

async function get(path) {
  const r = await fetch(new URL(path, STORE), { redirect: "error" });
  if (!r.ok) throw new Error(`${path}: ${r.status}`);
  return r.json();
}

function saved() {
  try {
    return JSON.parse(localStorage.getItem(KEY)) ?? null;
  } catch {
    return null;
  }
}

/** Põe (ou tira, com null) o tema na página: a mesma folha que o <head> cria. */
function apply(entry) {
  let el = $("lc-theme");
  if (!entry) {
    el?.remove();
    delete document.documentElement.dataset.theme;
    localStorage.removeItem(KEY);
    return;
  }
  if (!el) {
    el = document.createElement("style");
    el.id = "lc-theme";
  }
  document.head.append(el);
  el.textContent = entry.css;
  document.documentElement.dataset.theme = entry.id;
  localStorage.setItem(KEY, JSON.stringify(entry));
}

/** O tema do catálogo → CSS do site (só as variáveis, como o app as gera). */
async function load(item) {
  const raw = await get(item.file);
  const { theme } = normalize(raw);
  if (!theme || theme.id !== item.id) throw new Error("tema inválido");
  return { id: item.id, hash: item.hash, css: cssFor({ ...theme, css: "", overlayCss: "" }, false) };
}

function show(item) {
  name.textContent = item ? item.name : defaults.name;
  about.textContent = item ? [item.author && `por ${item.author}`, item.description].filter(Boolean).join(" · ") : defaults.about;
  if (!item?.image) {
    shots.innerHTML = defaults.shots;
    return;
  }
  shots.replaceChildren(...SHOTS.map(([k, label]) => {
    const img = Object.assign(document.createElement("img"), { src: new URL(item.image.replace(/home\.webp$/, `${k}.webp`), STORE).href, alt: `${item.name}: ${label}`, width: 640, height: 565, loading: "lazy" });
    const box = Object.assign(document.createElement("div"), { className: "shot" });
    box.append(img);
    return box;
  }));
}

function mark(id) {
  for (const b of list.querySelectorAll("button")) b.setAttribute("aria-pressed", String(b.dataset.id === id));
}

async function choose(item, button) {
  mark(item.id);
  show(item);
  if (item.id === MAIN) return apply(null);
  button?.setAttribute("aria-busy", "true");
  try {
    apply(await load(item));
  } catch {
    mark(saved()?.id ?? MAIN);
    about.textContent = "Não deu para carregar este tema. Tente outro.";
  } finally {
    button?.removeAttribute("aria-busy");
  }
}

function swatch(item) {
  const b = Object.assign(document.createElement("button"), { type: "button", className: "swatch", title: item.description ?? "" });
  b.dataset.id = item.id;
  const bar = document.createElement("i");
  for (const c of item.colors) {
    const dot = document.createElement("b");
    dot.style.background = c;
    bar.append(dot);
  }
  b.append(bar, Object.assign(document.createElement("span"), { textContent: item.id === MAIN ? `${item.name} · padrão` : item.name }));
  b.onclick = () => choose(item, b);
  return b;
}

try {
  const { themes } = await get("index.json");
  // Só o que tem a forma que a loja publica: endereços montados de id + hash, nada vindo de fora.
  const items = (Array.isArray(themes) ? themes : [])
    .filter((t) => typeof t?.id === "string" && /^[a-z0-9][a-z0-9-]{0,39}$/.test(t.id) && /^[0-9a-f]{16}$/.test(t.hash) && t.file === `themes/${t.id}.${t.hash}.json`)
    .map((t) => ({
      id: t.id, hash: t.hash, file: t.file, name: String(t.name ?? t.id), author: String(t.author ?? ""), description: String(t.description ?? ""),
      colors: (Array.isArray(t.colors) ? t.colors : []).filter((c) => typeof c === "string" && isColor(c)),
      image: t.image === `shots/${t.id}.${t.hash}.home.webp` ? t.image : "",
    }))
    .sort((a, b) => (b.id === MAIN) - (a.id === MAIN) || (b.id === "voltagem") - (a.id === "voltagem") || a.name.localeCompare(b.name, "pt-BR"));
  if (!items.length) throw new Error("loja vazia");
  list.replaceChildren(...items.map(swatch));
  const now = saved();
  const current = items.find((t) => t.id === now?.id) ?? items.find((t) => t.id === MAIN);
  mark(current?.id ?? MAIN);
  if (current) show(current);
  // O tema escolhido mudou na loja (ou saiu dela): o novo, ou o padrão.
  if (now && !items.some((t) => t.id === now.id)) apply(null);
  else if (now && current && current.hash !== now.hash) apply(await load(current).catch(() => null));
} catch {
  list.replaceChildren(Object.assign(document.createElement("p"), { className: "store__note", textContent: "Não deu para carregar a loja de temas agora." }));
}
