//! Loja de temas: o catálogo publicado pelo repositório `lobby-companion-themes` no GitHub Pages
//! (`index.json`, um JSON e uma foto por tema). Só leitura, e nada do jogador vai junto. Os temas são de
//! outras pessoas: aqui só entram endereços do próprio catálogo, com limite de tamanho, e quem confere o
//! tema é a janela (`src/lib/theme/schema.ts`), como em qualquer outro.
//!
//! Quando: com a loja aberta ou ao publicar e, para os **temas oficiais** (`OFFICIAL`: o principal e o
//! Voltagem, que moram lá e só os code owners mudam), ao abrir o app e a cada 6 h (`watch_official`):
//! assim mudar um deles lá muda o app sem versão nova. A cópia fica em `official/` e vence a embutida no
//! build (`scripts/official-themes.mjs`).

use crate::app::Shared;
use crate::lola::USER_AGENT;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::State;
use tokio::sync::Mutex;

const BASE: &str = "https://nickmaglowsch.github.io/lobby-companion-themes";
const FORMAT: &str = "lobby-companion-store/1";
const TTL: Duration = Duration::from_secs(3600);
/// "Atualizar" repetido não vira uma requisição por clique.
const MIN_GAP: Duration = Duration::from_secs(10);
const MAX_INDEX: usize = 4_000_000;
const MAX_THEME: usize = 3_000_000;
const MAX_IMAGE: usize = 400_000;
const MAX_ITEMS: usize = 2000;
/** Temas do próprio app, na loja. Mesma lista de `src/lib/theme/official.svelte.ts`. */
pub const OFFICIAL: [&str; 2] = ["hextec", "voltagem"];
const OFFICIAL_DIR: &str = "official";
const OFFICIAL_FIRST: Duration = Duration::from_secs(5);
const OFFICIAL_EVERY: Duration = Duration::from_secs(6 * 3600);

/// Um tema do catálogo, só com o que a janela mostra.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub author: String,
    pub description: String,
    /// Fundo, painel, destaque, positivo e negativo.
    pub colors: Vec<String>,
    /// Traz CSS próprio.
    pub css: bool,
    /// `themes/<id>.<hash>.json`.
    pub file: String,
    /// 16 primeiros dígitos do SHA-256 do tema (a janela compara com o que você tem).
    pub hash: String,
    /// `shots/<id>.<hash>.home.webp`, ou vazio.
    pub image: String,
    /// AAAA-MM-DD.
    pub added: String,
    pub updated: String,
}

fn is_hash(s: &str) -> bool {
    s.len() == 16
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn clip(s: &str, max: usize) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

impl Item {
    /// Item como a janela pode usar, ou `None`. Os endereços são montados daqui: o que o catálogo diz
    /// só vale se for igual.
    fn checked(self) -> Option<Self> {
        let file = format!("themes/{}.{}.json", self.id, self.hash);
        let image = format!("shots/{}.{}.home.webp", self.id, self.hash);
        if !crate::themes::valid_id(&self.id) || !is_hash(&self.hash) || self.file != file {
            return None;
        }
        let name = clip(&self.name, 40);
        Some(Self {
            author: clip(&self.author, 40),
            description: clip(&self.description, 200),
            colors: self
                .colors
                .into_iter()
                .filter(|c| {
                    c.len() <= 64
                        && c.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"#(),.%/ -".contains(&b))
                })
                .take(5)
                .collect(),
            image: if self.image == image {
                image
            } else {
                String::new()
            },
            added: clip(&self.added, 10),
            updated: clip(&self.updated, 10),
            name: (!name.is_empty()).then_some(name)?,
            ..self
        })
    }
}

/// Itens válidos do catálogo (os outros são ignorados; repetido, vale o primeiro).
fn parse(index: &Value) -> Option<Vec<Item>> {
    if index.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return None;
    }
    let mut seen = HashSet::new();
    Some(
        index
            .get("themes")?
            .as_array()?
            .iter()
            .filter_map(|v| serde_json::from_value::<Item>(v.clone()).ok()?.checked())
            .filter(|i| seen.insert(i.id.clone()))
            .take(MAX_ITEMS)
            .collect(),
    )
}

fn is_webp(b: &[u8]) -> bool {
    b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP"
}

/// A cópia de um tema oficial no disco (`official/<id>.json`). O tema fica como veio (quem confere é a
/// janela); o `hash` é o do catálogo, para saber se mudou.
#[derive(Serialize, Deserialize)]
struct OfficialCopy {
    /// Sem ele (arquivo de outro jeito), vazio: nunca igual ao do catálogo, então baixa de novo.
    #[serde(default)]
    hash: String,
    theme: Value,
}

pub struct Store {
    http: reqwest::Client,
    base: String,
    /// Fotos já baixadas (o nome traz o conteúdo: nunca mudam).
    dir: PathBuf,
    index: Mutex<Option<(Instant, Vec<Item>)>>,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(20))
            .build()
            .expect("cliente HTTP");
        Self {
            http,
            base: BASE.into(),
            dir,
            index: Mutex::default(),
        }
    }

    /// Baixa um arquivo da loja, parando no limite (o tamanho anunciado não é confiável).
    async fn get(&self, path: &str, max: usize) -> Result<Vec<u8>, String> {
        self.get_url(&format!("{}/{path}", self.base), max).await
    }

    /// Baixa um endereço fixo do app (o mesmo cliente: sem redirecionamento, com limite de tamanho).
    /// Só endereços escritos no código, nunca um que veio de uma resposta.
    pub(crate) async fn get_url(&self, url: &str, max: usize) -> Result<Vec<u8>, String> {
        let offline = |e: String| crate::t!("store.offline", error = e);
        let mut res = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| offline(e.without_url().to_string()))?;
        if res.status() != reqwest::StatusCode::OK {
            return Err(offline(res.status().as_u16().to_string()));
        }
        let mut out = Vec::new();
        while let Some(part) = res
            .chunk()
            .await
            .map_err(|e| offline(e.without_url().to_string()))?
        {
            if out.len() + part.len() > max {
                return Err(crate::t!("store.bad"));
            }
            out.extend_from_slice(&part);
        }
        Ok(out)
    }

    /// O catálogo, da memória por 1 h. A trava fica até a resposta: dois pedidos viram um.
    pub async fn items(&self, force: bool) -> Result<Vec<Item>, String> {
        let mut index = self.index.lock().await;
        let keep = if force { MIN_GAP } else { TTL };
        if let Some((at, items)) = index.as_ref()
            && at.elapsed() < keep
        {
            return Ok(items.clone());
        }
        let bytes = self.get("index.json", MAX_INDEX).await?;
        let items = serde_json::from_slice(&bytes)
            .ok()
            .and_then(|v| parse(&v))
            .ok_or_else(|| crate::t!("store.bad"))?;
        prune(&self.dir, &items);
        *index = Some((Instant::now(), items.clone()));
        Ok(items)
    }

    async fn item(&self, id: &str) -> Result<Item, String> {
        self.items(false)
            .await?
            .into_iter()
            .find(|i| i.id == id)
            .ok_or_else(|| crate::t!("store.bad"))
    }

    pub async fn theme(&self, id: &str) -> Result<Value, String> {
        let item = self.item(id).await?;
        let bytes = self.get(&item.file, MAX_THEME).await?;
        serde_json::from_slice(&bytes).map_err(|_| crate::t!("store.bad"))
    }

    /// Pasta das cópias da loja (`official/` guarda o que o app usa sozinho).
    pub(crate) fn official_dir(&self) -> PathBuf {
        self.dir.join(OFFICIAL_DIR)
    }

    fn official_path(&self, id: &str) -> PathBuf {
        self.official_dir().join(format!("{id}.json"))
    }

    /// A cópia guardada de um tema oficial (`None` = não há, ou ilegível).
    fn official_copy(&self, id: &str) -> Option<OfficialCopy> {
        let bytes = std::fs::read(self.official_path(id)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    /// A última cópia baixada de cada tema oficial (sem conferir: a janela confere).
    pub fn official(&self) -> Vec<Value> {
        OFFICIAL
            .iter()
            .filter_map(|id| Some(self.official_copy(id)?.theme))
            .filter(Value::is_object)
            .collect()
    }

    /// Baixa os temas oficiais que mudaram na loja. `true` = algum mudou.
    pub async fn sync_official(&self) -> Result<bool, String> {
        let items = self.items(false).await?;
        let mut changed = false;
        for id in OFFICIAL {
            let Some(item) = items.iter().find(|i| i.id == id) else {
                continue;
            };
            let had = self.official_copy(id);
            if had.is_some_and(|c| c.hash == item.hash && c.theme.is_object()) {
                continue;
            }
            let bytes = self.get(&item.file, MAX_THEME).await?;
            let theme: Value =
                serde_json::from_slice(&bytes).map_err(|_| crate::t!("store.bad"))?;
            if !theme.is_object() {
                return Err(crate::t!("store.bad"));
            }
            let out = OfficialCopy {
                hash: item.hash.clone(),
                theme,
            };
            let bytes = serde_json::to_vec(&out).map_err(|e| e.to_string())?;
            let _ = std::fs::create_dir_all(self.official_dir());
            crate::assets::write_atomic(&self.official_path(id), &bytes)
                .map_err(|e| e.to_string())?;
            changed = true;
        }
        Ok(changed)
    }

    /// A foto do tema, como `data:`. Vazio = o tema não tem foto.
    pub async fn image(&self, id: &str) -> Result<String, String> {
        use base64::Engine;
        let item = self.item(id).await?;
        let Some(name) = item.image.strip_prefix("shots/") else {
            return Ok(String::new());
        };
        let path = self.dir.join(name);
        let bytes = match std::fs::read(&path) {
            Ok(b) if is_webp(&b) => b,
            _ => {
                let b = self.get(&item.image, MAX_IMAGE).await?;
                if !is_webp(&b) {
                    return Err(crate::t!("store.bad"));
                }
                let _ = crate::assets::write_atomic(&path, &b);
                b
            }
        };
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        Ok(format!("data:image/webp;base64,{b64}"))
    }
}

/// Apaga do disco as fotos que saíram do catálogo. Só arquivos com o nome que nós gravamos.
fn prune(dir: &Path, items: &[Item]) {
    let keep: HashSet<&str> = items
        .iter()
        .filter_map(|i| i.image.strip_prefix("shots/"))
        .collect();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name();
        let Some(name) = name.to_str() else { continue };
        let ours = name
            .strip_suffix(".home.webp")
            .and_then(|s| s.split_once('.'))
            .is_some_and(|(id, hash)| crate::themes::valid_id(id) && is_hash(hash));
        if ours && !keep.contains(name) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Acompanha os temas oficiais na loja: ao abrir e a cada 6 h. Mudou, as janelas recarregam o tema.
pub async fn watch_official(app: tauri::AppHandle) {
    use tauri::Manager;
    tokio::time::sleep(OFFICIAL_FIRST).await;
    loop {
        let shared = app.state::<Arc<Shared>>().inner().clone();
        match shared.store.sync_official().await {
            Ok(true) => crate::themes::notify(&app),
            Ok(false) => {}
            Err(e) => eprintln!("[temas] loja: {e}"),
        }
        tokio::time::sleep(OFFICIAL_EVERY).await;
    }
}

#[tauri::command]
pub async fn official_themes(shared: State<'_, Arc<Shared>>) -> Result<Vec<Value>, String> {
    Ok(shared.store.official())
}

#[tauri::command]
pub async fn store_items(shared: State<'_, Arc<Shared>>, force: bool) -> Result<Vec<Item>, String> {
    shared.store.items(force).await
}

#[tauri::command]
pub async fn store_theme(shared: State<'_, Arc<Shared>>, id: String) -> Result<Value, String> {
    shared.store.theme(&id).await
}

#[tauri::command]
pub async fn store_image(shared: State<'_, Arc<Shared>>, id: String) -> Result<String, String> {
    shared.store.image(&id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const H: &str = "0123456789abcdef";

    fn item(id: &str) -> Value {
        json!({"id": id, "name": "Tema", "author": "A", "description": "d", "scheme": "dark",
            "colors": ["#010203", "rgb(1 2 3 / 0.5)"], "css": false, "bytes": 10,
            "file": format!("themes/{id}.{H}.json"), "hash": H,
            "image": format!("shots/{id}.{H}.home.webp"), "added": "2026-12-01", "updated": "2026-12-01"})
    }

    fn with(id: &str, key: &str, v: Value) -> Value {
        let mut i = item(id);
        i[key] = v;
        i
    }

    fn index(themes: Vec<Value>) -> Value {
        json!({"format": FORMAT, "themes": themes})
    }

    #[test]
    fn catalog_only_points_to_itself() {
        let bad = [
            with("a", "file", json!("https://evil.example/x.json")),
            with("a", "file", json!("themes/../../x.json")),
            with("a", "file", json!(format!("themes/b.{H}.json"))),
            with("a", "hash", json!("ABCDEF0123456789")),
            with("a", "hash", json!("x")),
            with("a", "name", json!(" \u{7} ")),
            with("a", "id", json!("../a")),
            with("a", "name", json!(1)),
            item("con"),
            json!(null),
            json!({}),
        ];
        for b in bad {
            assert_eq!(parse(&index(vec![b.clone()])).unwrap(), [], "{b}");
        }
        assert!(parse(&json!({"format": "outro/1", "themes": []})).is_none());
        assert!(parse(&json!({"format": FORMAT})).is_none());
        let got = parse(&index(vec![item("a"), item("b"), item("a")])).unwrap();
        let ids: Vec<_> = got.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn texts_colors_and_images_are_cleaned() {
        let long = with("a", "description", json!("x".repeat(900)));
        assert_eq!(parse(&index(vec![long])).unwrap()[0].description.len(), 200);
        let colors = with(
            "a",
            "colors",
            json!(["#fff", "url(x:y)", "red;}", "a", "b", "c", "d", "e"]),
        );
        assert_eq!(
            parse(&index(vec![colors])).unwrap()[0].colors,
            ["#fff", "a", "b", "c", "d"]
        );
        let image = with("a", "image", json!("https://evil.example/x.webp"));
        assert_eq!(parse(&index(vec![image])).unwrap()[0].image, "");
    }

    /// Servidor local: responde o que o teste mandar e anota os pedidos.
    fn serve(
        answers: Vec<(&'static str, u16, Vec<u8>)>,
    ) -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let log = Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen = log.clone();
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut buf = vec![0; 4096];
                let n = s.read(&mut buf).unwrap_or(0);
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                let path = text.split(' ').nth(1).unwrap_or("").to_string();
                seen.lock().unwrap().push(path.clone());
                let (status, body) = answers
                    .iter()
                    .find(|(p, _, _)| *p == path)
                    .map_or((404, Vec::new()), |(_, s, b)| (*s, b.clone()));
                let head = format!(
                    "HTTP/1.1 {status} X
location: /outro
content-length: {}
connection: close

",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes());
                let _ = s.write_all(&body);
            }
        });
        (base, log)
    }

    fn store(base: String, name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("lc-store-{name}-{}", std::process::id()));
        Store {
            base,
            ..Store::new(dir)
        }
    }

    #[test]
    fn downloads_once_and_only_what_the_catalog_lists() {
        let webp = b"RIFF\0\0\0\0WEBPVP8 ".to_vec();
        let cat = index(vec![item("a"), item("b"), with("c", "image", json!(""))]);
        let (base, log) = serve(vec![
            ("/index.json", 200, cat.to_string().into_bytes()),
            (
                "/themes/a.0123456789abcdef.json",
                200,
                b"{\"id\":\"a\"}".to_vec(),
            ),
            ("/shots/a.0123456789abcdef.home.webp", 200, webp),
            (
                "/shots/b.0123456789abcdef.home.webp",
                200,
                b"<svg onload=x>".to_vec(),
            ),
        ]);
        let s = store(base, "ok");
        tauri::async_runtime::block_on(async {
            assert_eq!(s.theme("a").await.unwrap()["id"], "a");
            assert!(s.theme("z").await.is_err());
            assert!(s.theme("b").await.is_err());
            assert!(
                s.image("a")
                    .await
                    .unwrap()
                    .starts_with("data:image/webp;base64,")
            );
            assert!(s.image("a").await.is_ok());
            // Não é WebP; sem foto.
            assert!(s.image("b").await.is_err());
            assert_eq!(s.image("c").await.unwrap(), "");
            // Atualizar duas vezes seguidas não pede de novo.
            s.items(true).await.unwrap();
        });
        let log = log.lock().unwrap();
        let count = |p: &str| log.iter().filter(|x| x.contains(p)).count();
        assert_eq!(count("index.json"), 1);
        assert_eq!(count("shots/a."), 1);
        // A foto que saiu do catálogo some do disco; o resto da pasta fica.
        std::fs::write(s.dir.join("nota.txt"), b"x").unwrap();
        prune(&s.dir, &[]);
        let left: Vec<_> = std::fs::read_dir(&s.dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left, ["nota.txt"]);
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn official_themes_follow_the_store() {
        let cat = |hash: &str| {
            let mut i = item("hextec");
            i["hash"] = json!(hash);
            i["file"] = json!(format!("themes/hextec.{hash}.json"));
            index(vec![i, item("outro")])
        };
        let theme = b"{\"id\":\"hextec\",\"name\":\"Hextec\"}".to_vec();
        let (base, log) = serve(vec![
            ("/index.json", 200, cat(H).to_string().into_bytes()),
            ("/themes/hextec.0123456789abcdef.json", 200, theme),
        ]);
        let s = store(base, "oficial");
        let _ = std::fs::remove_dir_all(&s.dir);
        assert!(s.official().is_empty());
        tauri::async_runtime::block_on(async {
            assert!(s.sync_official().await.unwrap());
            // Mesmo hash: nada a baixar.
            assert!(!s.sync_official().await.unwrap());
        });
        assert_eq!(s.official(), [json!({"id": "hextec", "name": "Hextec"})]);
        let log = log.lock().unwrap();
        assert_eq!(log.iter().filter(|p| p.contains("themes/")).count(), 1);
        // Só os oficiais: o tema "outro" do catálogo não é baixado.
        assert!(!log.iter().any(|p| p.contains("outro")));
        std::fs::remove_dir_all(&s.dir).unwrap();
    }

    #[test]
    fn redirects_errors_and_big_answers_are_refused() {
        for (status, body) in [
            (302, b"{}".to_vec()),
            (500, b"{}".to_vec()),
            (200, b"nada".to_vec()),
            (200, vec![b' '; MAX_INDEX + 1]),
        ] {
            let (base, log) = serve(vec![("/index.json", status, body)]);
            let s = store(base, "ruim");
            let got = tauri::async_runtime::block_on(s.items(false));
            assert!(got.is_err(), "{status}");
            assert!(!log.lock().unwrap().iter().any(|p| p.contains("outro")));
        }
    }
}
