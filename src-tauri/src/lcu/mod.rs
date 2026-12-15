//! Cliente da API local do League Client (LCU).
//!
//! Regras de segurança (ver CLAUDE.md):
//! - o token nunca é impresso, logado nem gravado (`Credentials` não implementa Debug com o token);
//! - TLS sem verificação só para `127.0.0.1` (o certificado do cliente é autoassinado);
//! - escrita (POST/PUT/PATCH/DELETE) só nos caminhos de [`WRITE_ALLOW`]: runas, conjuntos de itens,
//!   feitiços, o ban no clique (`import::ban`, que só manda ação de ban na sua vez), a pré-seleção no
//!   clique (`import::pick`, que marca o campeão e nunca trava) e a opção dos
//!   timers da selva do jogo (`game_settings`, que só manda essa chave).

pub mod ws;

use base64::Engine;
use reqwest::Method;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug)]
pub enum LcuError {
    Forbidden {
        method: String,
        path: String,
    },
    Http {
        status: u16,
        method: String,
        path: String,
        message: String,
    },
    Net(reqwest::Error),
}

/// Mensagem no idioma do app (vai para a janela).
impl std::fmt::Display for LcuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let msg = match self {
            Self::Forbidden { method, path } => {
                crate::t!("lcu.forbidden", method = method, path = path)
            }
            Self::Http {
                status,
                method,
                path,
                message,
            } => crate::t!(
                "lcu.http",
                status = status,
                method = method,
                path = path,
                message = message
            ),
            Self::Net(e) => crate::t!("lcu.network", error = e),
        };
        f.write_str(&msg)
    }
}

impl std::error::Error for LcuError {}

/// `?` nas funções que devolvem o erro em texto para a janela: a mesma mensagem do `Display`.
impl From<LcuError> for String {
    fn from(e: LcuError) -> Self {
        e.to_string()
    }
}

impl From<reqwest::Error> for LcuError {
    fn from(e: reqwest::Error) -> Self {
        Self::Net(e)
    }
}

/// Porta e senha da API local. A senha só sai daqui dentro do header Authorization (e não é
/// copiada: nem `Clone` tem).
pub struct Credentials {
    pub port: u16,
    token: String,
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Credentials {{ port: {}, token: <oculto> }}", self.port)
    }
}

impl Credentials {
    /// Lockfile: `nome:pid:porta:senha:protocolo`.
    pub fn parse_lockfile(text: &str) -> Option<Self> {
        let parts: Vec<&str> = text.trim().split(':').collect();
        if parts.len() < 5 {
            return None;
        }
        let port = parts[2].parse().ok()?;
        let token = parts[3].to_string();
        if token.is_empty() {
            return None;
        }
        Some(Self { port, token })
    }

    pub fn basic_auth(&self) -> String {
        let raw = format!("riot:{}", self.token);
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(raw)
        )
    }
}

/// Pastas onde o League costuma estar instalado, da mais confiável ao chute.
fn install_dir_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    // O Riot Client grava o caminho da instalação aqui.
    let settings = PathBuf::from(
        r"C:\ProgramData\Riot Games\Metadata\league_of_legends.live\league_of_legends.live.product_settings.yaml",
    );
    if let Ok(text) = std::fs::read_to_string(&settings)
        && let Some(dir) = install_path_from_product_settings(&text)
    {
        out.push(PathBuf::from(dir));
    }
    for drive in ['C', 'D', 'E', 'F', 'G', 'H'] {
        for sub in [
            r"Riot Games\League of Legends",
            r"Games\Riot Games\League of Legends",
            r"Jogos\Riot Games\League of Legends",
            r"Program Files\Riot Games\League of Legends",
        ] {
            out.push(PathBuf::from(format!(r"{drive}:\{sub}")));
        }
    }
    out
}

/// Lugares onde o lockfile costuma estar, do mais confiável ao chute.
fn lockfile_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(p) = std::env::var("LCU_LOCKFILE") {
        out.push(PathBuf::from(p));
    }
    out.extend(
        install_dir_candidates()
            .into_iter()
            .map(|d| d.join("lockfile")),
    );
    out
}

/// `Config/game.cfg` da instalação (configurações do jogo, inclusive o HUD). Só leitura.
pub fn game_cfg_path() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("LOL_GAME_CFG") {
        return Some(PathBuf::from(p));
    }
    install_dir_candidates()
        .into_iter()
        .map(|d| d.join("Config").join("game.cfg"))
        .find(|p| p.is_file())
}

fn install_path_from_product_settings(text: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let line = line.trim();
        let rest = line.strip_prefix("product_install_full_path:")?;
        let v = rest.trim().trim_matches('"').trim_matches('\'');
        (!v.is_empty()).then(|| v.replace('/', "\\"))
    })
}

/// Procura o cliente aberto. `None` = cliente fechado.
pub fn discover() -> Option<Credentials> {
    lockfile_candidates()
        .into_iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .find_map(|t| Credentials::parse_lockfile(&t))
}

/// Escritas permitidas: (método, prefixo do caminho, caminho exato?).
const WRITE_ALLOW: &[(&str, &str, bool)] = &[
    ("POST", "/lol-perks/v1/pages", true),
    ("DELETE", "/lol-perks/v1/pages/", false),
    ("PUT", "/lol-perks/v1/currentpage", true),
    ("PUT", "/lol-item-sets/v1/item-sets/", false),
    ("PATCH", "/lol-champ-select/v1/session/my-selection", true),
    // Ban no clique e pré-seleção no clique (pedidos explícitos do usuário). `import::ban` só usa com
    // a SUA ação de ban em andamento; `import::pick`, com a SUA escolha aberta, e nunca trava.
    ("PATCH", "/lol-champ-select/v1/session/actions/", false),
    // Timers da selva no minimapa (pedido explícito do usuário em 2026-11-30). `game_settings::set`
    // só manda essa chave; as outras configurações do jogo continuam fora.
    ("PATCH", crate::game_settings::PATH, true),
    ("POST", crate::game_settings::SAVE_PATH, true),
    // Cópia do histórico fora do PC (issue 106; pedido explícito do usuário em 2026-12-10): só a
    // nossa categoria nas configurações da conta, que a Riot sincroniza entre PCs. `backup.rs` só
    // manda a chave dele (`{"key", "v"}`).
    ("PATCH", crate::backup::KEY_PATH, true),
    ("POST", crate::backup::KEY_UPLOAD, true),
];

pub fn write_allowed(method: &str, path: &str) -> bool {
    WRITE_ALLOW.iter().any(|(m, p, exact)| {
        *m == method
            && if *exact {
                path == *p
            } else {
                path.starts_with(p) && path.len() > p.len()
            }
    })
}

/// Barato de clonar: o `reqwest::Client` já é um `Arc`, e o resto é contado por referência.
#[derive(Clone)]
pub struct Lcu {
    http: reqwest::Client,
    base: Arc<str>,
    /// `Basic …` pronto, marcado como sensível (não aparece em `Debug`).
    auth: HeaderValue,
}

impl Lcu {
    pub fn new(creds: &Credentials) -> Result<Self, LcuError> {
        let http = reqwest::Client::builder()
            // Só 127.0.0.1: o certificado do cliente é autoassinado.
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(10))
            .build()?;
        // Base64 e o prefixo são sempre ASCII visível: o header é válido.
        let mut auth = HeaderValue::from_str(&creds.basic_auth())
            .unwrap_or_else(|_| HeaderValue::from_static(""));
        auth.set_sensitive(true);
        Ok(Self {
            http,
            base: format!("https://127.0.0.1:{}", creds.port).into(),
            auth,
        })
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<reqwest::Response, LcuError> {
        if method != Method::GET && !write_allowed(method.as_str(), path) {
            return Err(LcuError::Forbidden {
                method: method.to_string(),
                path: path.to_string(),
            });
        }
        let mut req = self
            .http
            .request(method.clone(), format!("{}{path}", self.base))
            .header(AUTHORIZATION, self.auth.clone())
            .header(ACCEPT, "application/json");
        if let Some(b) = body {
            req = req.json(b);
        }
        let resp = req.send().await?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            let message = serde_json::from_str::<Value>(&text)
                .ok()
                .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(String::from))
                .unwrap_or_else(|| text.chars().take(200).collect());
            return Err(LcuError::Http {
                status: status.as_u16(),
                method: method.to_string(),
                path: path.to_string(),
                message,
            });
        }
        Ok(resp)
    }

    async fn json(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, LcuError> {
        let resp = self.send(method, path, body).await?;
        let bytes = resp.bytes().await?;
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }

    pub async fn get(&self, path: &str) -> Result<Value, LcuError> {
        self.json(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: &Value) -> Result<Value, LcuError> {
        self.json(Method::POST, path, Some(body)).await
    }

    pub async fn put(&self, path: &str, body: &Value) -> Result<Value, LcuError> {
        self.json(Method::PUT, path, Some(body)).await
    }

    pub async fn patch(&self, path: &str, body: &Value) -> Result<Value, LcuError> {
        self.json(Method::PATCH, path, Some(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value, LcuError> {
        self.json(Method::DELETE, path, None).await
    }

    /// Arquivo binário (ícones). Devolve bytes e content-type.
    pub async fn get_bytes(&self, path: &str) -> Result<(Vec<u8>, String), LcuError> {
        let resp = self.send(Method::GET, path, None).await?;
        let ct = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_string();
        Ok((resp.bytes().await?.to_vec(), ct))
    }
}

/// Só nos testes: cliente apontando para o LCU falso de `testing.rs` (HTTP local, sem TLS).
#[cfg(test)]
impl Lcu {
    pub(crate) fn at_port(port: u16) -> Self {
        let mut auth = HeaderValue::from_static("Basic dGVzdGU6dGVzdGU=");
        auth.set_sensitive(true);
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .expect("cliente de teste"),
            base: format!("http://127.0.0.1:{port}").into(),
            auth,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{FakeLcu, block_on};
    use serde_json::json;

    /// Escrita fora da lista nem sai do app: o cliente não recebe nada.
    #[test]
    fn forbidden_write_never_reaches_the_client() {
        let fake = FakeLcu::start();
        let err = block_on(
            fake.lcu
                .post("/lol-matchmaking/v1/ready-check/accept", &json!({})),
        )
        .unwrap_err();
        assert!(matches!(err, LcuError::Forbidden { .. }), "{err:?}");
        let err = block_on(fake.lcu.delete("/lol-perks/v1/pages/")).unwrap_err();
        assert!(matches!(err, LcuError::Forbidden { .. }));
        assert!(fake.requests().is_empty(), "{:?}", fake.requests());
    }

    #[test]
    fn errors_carry_the_client_message_and_empty_bodies_are_null() {
        let fake = FakeLcu::start();
        fake.on(
            "GET",
            "/lol-x/v1/erro",
            500,
            &json!({"message": "deu ruim"}),
        )
        .on("GET", "/lol-x/v1/ok", 200, &json!({"a": 1}));
        match block_on(fake.lcu.get("/lol-x/v1/erro")).unwrap_err() {
            LcuError::Http {
                status, message, ..
            } => {
                assert_eq!(status, 500);
                assert_eq!(message, "deu ruim");
            }
            e => panic!("{e:?}"),
        }
        assert_eq!(
            block_on(fake.lcu.get("/lol-x/v1/ok")).unwrap(),
            json!({"a": 1})
        );
        // Escrita permitida sai com o corpo em JSON.
        fake.on("PUT", "/lol-perks/v1/currentpage", 200, &Value::Null);
        block_on(fake.lcu.put("/lol-perks/v1/currentpage", &json!(7))).unwrap();
        let w = fake.writes();
        assert_eq!(w.len(), 1);
        assert_eq!((w[0].method.as_str(), &w[0].body), ("PUT", &json!(7)));
    }

    #[test]
    fn lockfile_parse_and_debug_hides_token() {
        let c = Credentials::parse_lockfile("LeagueClient:1234:54321:s3cr3t:https\n").unwrap();
        assert_eq!(c.port, 54321);
        assert!(!format!("{c:?}").contains("s3cr3t"));
        assert!(c.basic_auth().starts_with("Basic "));
        assert!(Credentials::parse_lockfile("lixo").is_none());
    }

    #[test]
    fn product_settings_path() {
        let y = "product_install_full_path: \"C:/Riot Games/League of Legends\"\nproduct_install_root: \"C:/\"";
        assert_eq!(
            install_path_from_product_settings(y).as_deref(),
            Some(r"C:\Riot Games\League of Legends")
        );
    }

    /// Ampliar a lista exige motivo explícito do usuário: mude este teste junto, de propósito.
    #[test]
    fn write_allow_is_exactly_the_agreed_list() {
        let list: Vec<String> = WRITE_ALLOW
            .iter()
            .map(|(m, p, exact)| format!("{m} {p}{}", if *exact { "" } else { "*" }))
            .collect();
        assert_eq!(
            list,
            [
                "POST /lol-perks/v1/pages",
                "DELETE /lol-perks/v1/pages/*",
                "PUT /lol-perks/v1/currentpage",
                "PUT /lol-item-sets/v1/item-sets/*",
                "PATCH /lol-champ-select/v1/session/my-selection",
                "PATCH /lol-champ-select/v1/session/actions/*",
                "PATCH /lol-game-settings/v1/game-settings",
                "POST /lol-game-settings/v1/save",
                "PATCH /lol-settings/v2/account/LCUPreferences/lc-backup",
                "POST /lol-settings/v2/upload-to-server/LCUPreferences",
            ]
        );
    }

    #[test]
    fn write_allow_list() {
        assert!(write_allowed("POST", "/lol-perks/v1/pages"));
        assert!(write_allowed("DELETE", "/lol-perks/v1/pages/123"));
        assert!(!write_allowed("DELETE", "/lol-perks/v1/pages/"));
        assert!(write_allowed("PUT", "/lol-item-sets/v1/item-sets/42/sets"));
        assert!(write_allowed(
            "PATCH",
            "/lol-champ-select/v1/session/my-selection"
        ));
        // ban no clique (o tipo da ação é conferido em `import::ban`)
        assert!(write_allowed(
            "PATCH",
            "/lol-champ-select/v1/session/actions/1"
        ));
        assert!(!write_allowed(
            "PATCH",
            "/lol-champ-select/v1/session/actions/"
        ));
        assert!(!write_allowed(
            "POST",
            "/lol-champ-select/v1/session/actions/1/complete"
        ));
        // nada de aceitar fila, trocar posição etc.
        assert!(!write_allowed(
            "POST",
            "/lol-matchmaking/v1/ready-check/accept"
        ));
        assert!(!write_allowed(
            "POST",
            "/lol-champ-select/v1/session/my-selection"
        ));
    }
}
