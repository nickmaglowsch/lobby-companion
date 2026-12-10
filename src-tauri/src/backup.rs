//! Cópia do histórico fora do PC (issue 106; pedido do usuário em 2026-12-10). O `profile.json` não
//! dá para buscar de novo (o cliente só tem as 20 partidas mais novas e nenhum histórico de PdL), então
//! o app guarda uma cópia em três lugares, todos opcionais e juntando por `Account::absorb`:
//!
//! - **Exportar e importar** um arquivo (o mesmo formato do `profile.json`).
//! - **Pasta sincronizada** (OneDrive, Drive…): cada PC grava o próprio arquivo
//!   (`lobby-companion-<PC>.json`) e lê os dos outros, então o serviço nunca cria cópia em conflito.
//! - **Nuvem pela conta Riot**: um segredo aleatório fica nas configurações da sua conta no cliente
//!   (`LCUPreferences/lc-backup`, que a Riot sincroniza entre PCs; conferido em 2026-12-10 fechando o
//!   cliente e apagando o cache local). Dele saem, por HMAC-SHA256, o endereço da cópia, o token de
//!   escrita e a chave AES-256-GCM. O arquivo é cifrado aqui e o nosso servidor (`cloud/worker.js`,
//!   Cloudflare Worker + R2) só guarda bytes que não consegue ler. Ninguém anota código: no PC novo,
//!   basta entrar no LoL. Nada de outros jogadores (o `profile.json` não tem) e nada do PUUID vai.
//!
//! O segredo nunca é impresso, logado nem gravado no PC (`Secret` esconde no `Debug`).

use crate::app::Shared;
use crate::lcu::Lcu;
use crate::profile::{Account, Refused, Store, VERSION};
use aes_gcm::aead::{Aead, AeadCore, OsRng, rand_core::RngCore};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::future::Future;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// A nossa categoria nas configurações da conta (o prefixo `lc-` diz que é nossa).
pub const KEY_PATH: &str = "/lol-settings/v2/account/LCUPreferences/lc-backup";
/// Manda as configurações da conta para o servidor da Riot (sem corpo).
pub const KEY_UPLOAD: &str = "/lol-settings/v2/upload-to-server/LCUPreferences";
/// `true` quando o cliente já tem as configurações da conta vindas do servidor.
const READY: &str = "/lol-settings/v2/ready";
/// O nosso servidor (`cloud/worker.js`).
pub const CLOUD: &str = "https://lc-backup.nickmaglowsch3.workers.dev";
/// Início de todo arquivo cifrado (formato 1).
const MAGIC: &[u8; 4] = b"LCB1";
/// Maior cópia aceita (o servidor recusa acima disso): 1500 partidas comprimidas ficam bem abaixo.
pub const MAX_BLOB: usize = 4 * 1024 * 1024;
/// Arquivos da pasta sincronizada.
const FILE_PREFIX: &str = "lobby-companion-";
/// Maior arquivo lido da pasta ou importado.
const MAX_FILE: u64 = 32 * 1024 * 1024;
/// Intervalo mínimo entre duas rodadas automáticas (conexão, fim de partida, atualizar).
const EVERY: i64 = 5 * 60 * 1000;
/// Tentativas quando outro PC subiu no meio (o servidor responde 412).
const RETRIES: usize = 3;

/// O que deu errado, para a janela (`backup.err.<código>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Problem {
    /// Sem o cliente do LoL (a chave mora na conta).
    NoClient,
    /// Nenhuma conta conectada ainda neste PC.
    NoAccount,
    /// O cliente recusou guardar a chave na conta.
    KeyRefused,
    /// Sem conexão com o nosso servidor.
    Network,
    /// O servidor respondeu um erro.
    Server,
    /// Arquivo que não é um histórico do app (ou cifrado com outra chave).
    Unreadable,
    /// De uma versão mais nova do app: atualize antes (nada é sobrescrito).
    Newer,
    /// Pasta ou arquivo que não deu para ler ou gravar.
    Folder,
    /// Nenhuma chave na conta (a cópia foi apagada noutro PC, ou nunca foi criada): só ligar a opção
    /// ou "Copiar agora" criam uma; a rodada automática nunca cria.
    NoKey,
    /// O servidor pediu para esperar (uma gravação por minuto por cópia).
    TooSoon,
}

impl From<Refused> for Problem {
    fn from(r: Refused) -> Self {
        match r {
            Refused::Newer => Self::Newer,
            Refused::Unreadable => Self::Unreadable,
        }
    }
}

// ---------------------------------------------------------------- segredo e cifra

/// O segredo da cópia na nuvem (32 bytes aleatórios). Nunca impresso.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret([u8; 32]);

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(…)")
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Secret {
    pub fn generate() -> Self {
        let mut b = [0u8; 32];
        OsRng.fill_bytes(&mut b);
        Self(b)
    }

    /// Do texto guardado na conta (base64 sem preenchimento).
    pub fn from_text(s: &str) -> Option<Self> {
        let b = URL_SAFE_NO_PAD.decode(s.trim()).ok()?;
        Some(Self(b.try_into().ok()?))
    }

    fn to_text(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }

    /// Uma chave para cada uso, sem que uma revele a outra.
    fn derive(&self, label: &str) -> [u8; 32] {
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&self.0).expect("HMAC aceita 32 bytes");
        mac.update(label.as_bytes());
        mac.finalize().into_bytes().into()
    }

    /// Endereço da cópia no servidor.
    pub fn id(&self) -> String {
        hex(&self.derive("lc-backup/id/1"))
    }

    /// Token de leitura e escrita (o servidor guarda só o SHA-256 dele).
    pub fn token(&self) -> String {
        hex(&self.derive("lc-backup/token/1"))
    }

    fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new(&self.derive("lc-backup/aes/1").into())
    }
}

/// O que vai cifrado: a conta, de quem ela é (`profile::account_key`) e as versões do formato do
/// `profile.json` e do app que gravou.
#[derive(Serialize, Deserialize)]
struct Envelope {
    format: String,
    version: u32,
    #[serde(default)]
    app: String,
    #[serde(default)]
    owner: String,
    account: Account,
}

const FORMAT: &str = "lobby-companion-backup";
/// Versão deste app (quem tem um app mais velho não sobe por cima do que um mais novo gravou: os
/// campos novos se perderiam).
const APP: &str = env!("CARGO_PKG_VERSION");

/// Uma cópia aberta.
#[derive(Debug)]
pub struct Opened {
    pub account: Account,
    /// Versão do app que gravou.
    pub app: String,
}

/// "0.10.2" > "0.9.9"? Partes que não são número contam como 0.
pub fn newer_app(theirs: &str, ours: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    parts(theirs) > parts(ours)
}

/// Cifra a conta: `LCB1` + nonce (12) + AES-256-GCM(gzip(JSON)).
pub fn seal(secret: &Secret, owner: &str, account: &Account) -> Vec<u8> {
    let plain = serde_json::to_vec(&Envelope {
        format: FORMAT.into(),
        version: VERSION,
        app: APP.into(),
        owner: owner.into(),
        account: account.clone(),
    })
    .unwrap_or_default();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = gz.write_all(&plain);
    let packed = gz.finish().unwrap_or_default();
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let sealed = secret
        .cipher()
        .encrypt(&nonce, packed.as_slice())
        .unwrap_or_default();
    let mut out = Vec::with_capacity(MAGIC.len() + nonce.len() + sealed.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    out
}

/// Decifra uma cópia da conta `owner`. Outra chave, outra conta ou arquivo estragado =
/// `Unreadable`; formato mais novo = `Newer`.
pub fn open(secret: &Secret, owner: &str, blob: &[u8]) -> Result<Opened, Problem> {
    let rest = blob.strip_prefix(MAGIC).ok_or(Problem::Unreadable)?;
    if rest.len() < 12 {
        return Err(Problem::Unreadable);
    }
    let (nonce, sealed) = rest.split_at(12);
    let packed = secret
        .cipher()
        .decrypt(Nonce::from_slice(nonce), sealed)
        .map_err(|_| Problem::Unreadable)?;
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(packed.as_slice())
        .take(MAX_FILE)
        .read_to_end(&mut plain)
        .map_err(|_| Problem::Unreadable)?;
    let v: Value = serde_json::from_slice(&plain).map_err(|_| Problem::Unreadable)?;
    if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(Problem::Unreadable);
    }
    if v.get("version").and_then(Value::as_u64).unwrap_or(0) > u64::from(VERSION) {
        return Err(Problem::Newer);
    }
    let e: Envelope = serde_json::from_value(v).map_err(|_| Problem::Unreadable)?;
    if e.owner != owner {
        return Err(Problem::Unreadable);
    }
    Ok(Opened {
        account: e.account,
        app: e.app,
    })
}

/// Resumo do conteúdo de uma conta (para não subir o que a nuvem já tem).
fn fingerprint(a: &Account) -> [u8; 32] {
    Sha256::digest(serde_json::to_vec(a).unwrap_or_default()).into()
}

// ---------------------------------------------------------------- a chave na conta Riot

/// O corpo da nossa categoria (`None` apaga a chave).
fn key_body(secret: Option<&Secret>) -> Value {
    json!({"data": {"key": secret.map(Secret::to_text), "v": 1}, "schemaVersion": 1})
}

/// A chave guardada na conta, se houver (só GET).
pub async fn read_key(lcu: &Lcu) -> Result<Option<Secret>, Problem> {
    let v = lcu.get(KEY_PATH).await.map_err(|_| Problem::NoClient)?;
    Ok(v.pointer("/data/key")
        .and_then(Value::as_str)
        .and_then(Secret::from_text))
}

/// Grava (ou apaga, com `None`) a chave na conta e manda para o servidor da Riot.
async fn write_key(lcu: &Lcu, secret: Option<&Secret>) -> Result<(), Problem> {
    lcu.patch(KEY_PATH, &key_body(secret))
        .await
        .map_err(|_| Problem::KeyRefused)?;
    lcu.post(KEY_UPLOAD, &Value::Null)
        .await
        .map_err(|_| Problem::KeyRefused)?;
    Ok(())
}

/// A chave da conta. Só com `create` (o jogador ligou a opção ou clicou em "Copiar agora"), e só
/// depois de o cliente carregar as configurações da conta (`/lol-settings/v2/ready`), cria uma
/// quando não há: uma rodada automática que lesse antes da hora trocaria a chave e deixaria a
/// cópia de antes sem dono.
pub async fn key_for(lcu: &Lcu, create: bool) -> Result<Secret, Problem> {
    let ready = lcu.get(READY).await.map_err(|_| Problem::NoClient)?;
    if ready != Value::Bool(true) {
        return Err(Problem::NoClient);
    }
    if let Some(s) = read_key(lcu).await? {
        return Ok(s);
    }
    if !create {
        return Err(Problem::NoKey);
    }
    let s = Secret::generate();
    write_key(lcu, Some(&s)).await?;
    Ok(s)
}

// ---------------------------------------------------------------- o servidor

/// Uma cópia baixada, a versão dela no servidor (para não sobrescrever a de outro PC) e quando foi
/// gravada (ms; o servidor apaga a que fica um ano sem gravação).
pub struct Got {
    pub blob: Vec<u8>,
    pub etag: String,
    pub at: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Put {
    Done,
    /// Outro PC subiu depois do que baixamos: baixar e juntar de novo.
    Conflict,
    /// O servidor pede para esperar (uma escrita por minuto por cópia).
    TooSoon,
}

/// O servidor da nuvem (o de verdade é `Http`; os testes usam um em memória).
pub trait Remote: Sync {
    fn get(
        &self,
        id: &str,
        token: &str,
    ) -> impl Future<Output = Result<Option<Got>, Problem>> + Send;
    fn put(
        &self,
        id: &str,
        token: &str,
        blob: Vec<u8>,
        etag: Option<&str>,
    ) -> impl Future<Output = Result<Put, Problem>> + Send;
    fn delete(&self, id: &str, token: &str) -> impl Future<Output = Result<(), Problem>> + Send;
}

/// O nosso servidor, por HTTPS (certificado conferido).
pub struct Http {
    http: reqwest::Client,
    base: String,
}

impl Http {
    pub fn new(base: &str) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(crate::lola::USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .build()
            .expect("cliente HTTP");
        Self {
            http,
            base: base.trim_end_matches('/').to_string(),
        }
    }

    fn url(&self, id: &str) -> String {
        format!("{}/v1/b/{id}", self.base)
    }
}

impl Remote for Http {
    async fn get(&self, id: &str, token: &str) -> Result<Option<Got>, Problem> {
        let r = self
            .http
            .get(self.url(id))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| Problem::Network)?;
        match r.status().as_u16() {
            404 => Ok(None),
            200 => {
                let header = |name: &str| {
                    r.headers()
                        .get(name)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default()
                        .to_string()
                };
                let etag = header("etag");
                let at = header("x-lc-at").parse().unwrap_or(0);
                let blob = r.bytes().await.map_err(|_| Problem::Network)?;
                if blob.len() > MAX_BLOB {
                    return Err(Problem::Server);
                }
                Ok(Some(Got {
                    blob: blob.to_vec(),
                    etag,
                    at,
                }))
            }
            _ => Err(Problem::Server),
        }
    }

    async fn put(
        &self,
        id: &str,
        token: &str,
        blob: Vec<u8>,
        etag: Option<&str>,
    ) -> Result<Put, Problem> {
        let req = self.http.put(self.url(id)).bearer_auth(token).body(blob);
        let req = match etag {
            Some(e) => req.header("if-match", e),
            None => req.header("if-none-match", "*"),
        };
        let r = req.send().await.map_err(|_| Problem::Network)?;
        match r.status().as_u16() {
            200..=299 => Ok(Put::Done),
            412 => Ok(Put::Conflict),
            429 => Ok(Put::TooSoon),
            _ => Err(Problem::Server),
        }
    }

    async fn delete(&self, id: &str, token: &str) -> Result<(), Problem> {
        let r = self
            .http
            .delete(self.url(id))
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| Problem::Network)?;
        match r.status().as_u16() {
            200..=299 | 404 => Ok(()),
            _ => Err(Problem::Server),
        }
    }
}

/// Cópia sem gravação há tanto tempo é gravada de novo mesmo sem nada novo (o servidor apaga a que
/// fica um ano parada).
const REFRESH: i64 = 180 * 86_400_000;

/// Como foi uma rodada com a nuvem.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Round {
    /// A conta mudou com o que veio.
    pub changed: bool,
    /// O servidor pediu para esperar: o que veio entrou, mas nada subiu.
    pub waiting: bool,
}

/// Uma rodada com a nuvem para a conta `owner`: baixa a cópia, junta e sobe se a nuvem não tem tudo.
/// Cópia ilegível, de outra conta ou de formato mais novo para tudo **sem subir nada**; cópia de um
/// app mais novo só é juntada (ele sobe o que este app não conhece).
pub async fn cloud_round<R: Remote>(
    remote: &R,
    secret: &Secret,
    owner: &str,
    account: &mut Account,
    now: i64,
) -> Result<Round, Problem> {
    let (id, token) = (secret.id(), secret.token());
    let mut changed = false;
    for _ in 0..RETRIES {
        let got = remote.get(&id, &token).await?;
        let mut theirs = None;
        if let Some(g) = &got {
            let other = open(secret, owner, &g.blob)?;
            theirs = Some(fingerprint(&other.account));
            changed |= account.absorb(other.account);
            if newer_app(&other.app, APP) {
                return Ok(Round {
                    changed,
                    waiting: false,
                });
            }
        }
        let fresh = got.as_ref().is_some_and(|g| now - g.at < REFRESH);
        if fresh && theirs == Some(fingerprint(account)) {
            return Ok(Round {
                changed,
                waiting: false,
            });
        }
        let etag = got.as_ref().map(|g| g.etag.as_str());
        match remote
            .put(&id, &token, seal(secret, owner, account), etag)
            .await?
        {
            Put::Done => {
                return Ok(Round {
                    changed,
                    waiting: false,
                });
            }
            Put::TooSoon => {
                return Ok(Round {
                    changed,
                    waiting: true,
                });
            }
            Put::Conflict => {}
        }
    }
    Err(Problem::Server)
}

// ---------------------------------------------------------------- arquivo e pasta

/// Nome deste PC no arquivo da pasta sincronizada (só letras, números, `-` e `_`).
pub fn computer_name() -> String {
    let raw = std::env::var("COMPUTERNAME").unwrap_or_default();
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(40)
        .collect();
    if clean.is_empty() {
        "pc".into()
    } else {
        clean.to_lowercase()
    }
}

/// O arquivo deste PC na pasta.
pub fn own_file(dir: &Path, pc: &str) -> PathBuf {
    dir.join(format!("{FILE_PREFIX}{pc}.json"))
}

/// Lê um histórico de um arquivo (importar ou pasta), com limite de tamanho.
pub fn read_file(path: &Path) -> Result<Store, Problem> {
    let len = std::fs::metadata(path).map_err(|_| Problem::Folder)?.len();
    if len > MAX_FILE {
        return Err(Problem::Unreadable);
    }
    let bytes = std::fs::read(path).map_err(|_| Problem::Folder)?;
    Ok(Store::parse(&bytes)?)
}

/// O histórico como fica no arquivo.
fn to_bytes(store: &Store) -> Vec<u8> {
    let mut s = store.clone();
    s.version = VERSION;
    serde_json::to_vec(&s).unwrap_or_default()
}

/// Grava o histórico inteiro num arquivo (exportar e o arquivo deste PC na pasta).
pub fn write_file(path: &Path, store: &Store) -> Result<(), Problem> {
    crate::assets::write_atomic(path, &to_bytes(store)).map_err(|_| Problem::Folder)
}

/// O que a pasta sincronizada tem.
pub struct Folder {
    /// Os históricos lidos, o deste PC também (depois de formatar, ele traz o de antes).
    pub stores: Vec<Store>,
    /// O arquivo deste PC como está (para não regravar sem mudança).
    pub own: Option<Vec<u8>>,
}

/// Lê a pasta sincronizada. O arquivo de outro PC que não dá para ler fica de fora; o **deste** PC
/// que existe e não dá para ler (o OneDrive sem rede, versão mais nova, estragado) para tudo: ele
/// seria trocado pelo histórico daqui, talvez menor.
pub fn read_folder(dir: &Path, own: &Path) -> Result<Folder, Problem> {
    let entries = std::fs::read_dir(dir).map_err(|_| Problem::Folder)?;
    let mut out = Folder {
        stores: Vec::new(),
        own: None,
    };
    let own_name = own.file_name().map(|n| n.to_string_lossy().to_lowercase());
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        if !name.starts_with(FILE_PREFIX) || !name.ends_with(".json") {
            continue;
        }
        if Some(&name) == own_name.as_ref() {
            out.stores.push(read_file(&e.path())?);
            out.own = Some(std::fs::read(e.path()).map_err(|_| Problem::Folder)?);
        } else if let Ok(s) = read_file(&e.path()) {
            out.stores.push(s);
        }
    }
    Ok(out)
}

/// A pasta sugerida para escolher: a do OneDrive, se houver.
pub fn suggested_folder() -> Option<PathBuf> {
    std::env::var_os("OneDrive")
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

// ---------------------------------------------------------------- o estado e a rodada

/// Como foi a última rodada (a janela mostra nas configurações).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// Fim da última rodada com a nuvem que deu certo (ms; 0 = nunca nesta sessão).
    pub cloud_at: i64,
    pub cloud_error: Option<Problem>,
    pub folder_at: i64,
    pub folder_error: Option<Problem>,
    /// Pasta sugerida para escolher (a do OneDrive), quando nenhuma foi escolhida.
    pub suggested: Option<String>,
}

#[derive(Default)]
pub struct Backup {
    running: AtomicBool,
    /// Início da última rodada automática.
    at: AtomicI64,
    status: std::sync::Mutex<Status>,
}

impl Backup {
    pub fn status(&self) -> Status {
        let mut s = self.status.lock().map(|s| s.clone()).unwrap_or_default();
        s.suggested = suggested_folder().map(|p| p.to_string_lossy().into_owned());
        s
    }

    fn set(&self, f: impl FnOnce(&mut Status)) {
        if let Ok(mut s) = self.status.lock() {
            f(&mut s);
        }
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// A rodada pode passar? A forçada sempre passa; a automática só a cada `EVERY`. As duas marcam a
/// hora.
fn claim(at: &AtomicI64, force: bool, t: i64) -> bool {
    if force {
        at.store(t, Ordering::SeqCst);
        return true;
    }
    due(at, EVERY, t)
}

/// Hora de uma rodada automática? Marca a rodada (só uma passa).
fn due(at: &AtomicI64, every: i64, t: i64) -> bool {
    let last = at.load(Ordering::SeqCst);
    (last == 0 || t - last >= every)
        && at
            .compare_exchange(last, t, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
}

/// Junta a pasta sincronizada e grava o arquivo deste PC. A leitura e a gravação ficam fora da trava
/// do histórico (o OneDrive pode baixar o arquivo na hora).
async fn folder_sync(shared: &Shared, dir: &Path) -> Result<bool, Problem> {
    let path = own_file(dir, &computer_name());
    let found = {
        let (dir, path) = (dir.to_path_buf(), path.clone());
        tauri::async_runtime::spawn_blocking(move || read_folder(&dir, &path))
            .await
            .map_err(|_| Problem::Folder)??
    };
    let (changed, bytes) = {
        let mut store = shared.career.store.lock().await;
        let mut changed = false;
        for s in found.stores {
            changed |= store.absorb(s);
        }
        if changed {
            shared.career.save(&mut store);
        }
        (changed, to_bytes(&store))
    };
    if found.own.as_deref() != Some(bytes.as_slice()) {
        tauri::async_runtime::spawn_blocking(move || {
            crate::assets::write_atomic(&path, &bytes).map_err(|_| Problem::Folder)
        })
        .await
        .map_err(|_| Problem::Folder)??;
    }
    Ok(changed)
}

/// A conta logada no cliente agora é a `key` do histórico? A chave mora na conta do cliente e os
/// dados vêm do `profile.json`: com a conta trocada no meio, um misturaria o outro.
async fn same_account(lcu: &Lcu, key: &str) -> Result<(), Problem> {
    let me = lcu
        .get("/lol-summoner/v1/current-summoner")
        .await
        .map_err(|_| Problem::NoClient)?;
    let puuid = me.get("puuid").and_then(Value::as_str).unwrap_or_default();
    if puuid.is_empty() || crate::profile::account_key(puuid) != key {
        return Err(Problem::NoAccount);
    }
    Ok(())
}

/// Rodada com a nuvem para a conta conectada (precisa do cliente: a chave mora na conta e é lida a
/// cada rodada, nunca guardada). `create`: o jogador pediu (pode criar a chave).
async fn cloud_sync<R: Remote>(
    shared: &Shared,
    remote: &R,
    create: bool,
) -> Result<Round, Problem> {
    let lcu = shared.lcu.read().await.clone().ok_or(Problem::NoClient)?;
    let (key, mut account) = {
        let store = shared.career.store.lock().await;
        let a = store.current().ok_or(Problem::NoAccount)?;
        (store.last.clone(), a.clone())
    };
    same_account(&lcu, &key).await?;
    let secret = key_for(&lcu, create).await?;
    // A rede fica fora da trava; o que veio entra na conta de agora, que pode ter mudado.
    let round = cloud_round(remote, &secret, &key, &mut account, now()).await?;
    if round.changed {
        let mut store = shared.career.store.lock().await;
        if let Some(a) = store.accounts.get_mut(&key)
            && a.absorb(account)
        {
            shared.career.save(&mut store);
        }
    }
    Ok(round)
}

/// Uma rodada de cópia (pasta e nuvem, o que estiver ligado). Automática no máximo a cada 5 min;
/// `force` (o botão "Copiar agora", ligar a opção) passa na hora e pode criar a chave na conta.
pub async fn sync(app: &AppHandle, shared: &Arc<Shared>, force: bool) {
    if round(app, shared, force, force).await {
        tauri::async_runtime::spawn(retry_later(app.clone(), shared.clone()));
    }
}

/// O servidor pediu para esperar (uma gravação por minuto): tenta de novo depois, sem criar chave,
/// no máximo `RETRIES` vezes.
async fn retry_later(app: AppHandle, shared: Arc<Shared>) {
    for _ in 0..RETRIES {
        tokio::time::sleep(RETRY_AFTER).await;
        if !round(&app, &shared, true, false).await {
            break;
        }
    }
}

/// Espera antes de tentar de novo quando o servidor responde 429.
const RETRY_AFTER: Duration = Duration::from_secs(65);

/// Uma rodada; `true` = o servidor pediu para esperar. Toda rodada que passa marca a hora: a
/// automática que viesse logo depois de ligar a opção ou do "Copiar agora" bateria no limite de uma
/// gravação por minuto.
async fn round(app: &AppHandle, shared: &Arc<Shared>, force: bool, create: bool) -> bool {
    let (cloud, dir) = {
        let s = shared.settings.lock().await;
        (s.cloud_backup, s.backup_dir.clone())
    };
    if !cloud && dir.is_empty() {
        return false;
    }
    let b = &shared.backup;
    if !claim(&b.at, force, now()) {
        return false;
    }
    if b.running.swap(true, Ordering::SeqCst) {
        return false;
    }
    let mut waiting = false;
    let mut changed = false;
    if !dir.is_empty() {
        let r = folder_sync(shared, Path::new(&dir)).await;
        changed |= r.as_ref().is_ok_and(|c| *c);
        b.set(|s| match r {
            Ok(_) => (s.folder_at, s.folder_error) = (now(), None),
            Err(e) => s.folder_error = Some(e),
        });
    }
    if cloud {
        let r = cloud_sync(shared, &Http::new(CLOUD), create).await;
        changed |= r.as_ref().is_ok_and(|r| r.changed);
        waiting = r.as_ref().is_ok_and(|r| r.waiting);
        if r.is_err() {
            eprintln!("[cópia] nuvem: {:?}", r.as_ref().err());
        }
        b.set(|s| match r {
            Ok(Round { waiting: true, .. }) => s.cloud_error = Some(Problem::TooSoon),
            Ok(_) => (s.cloud_at, s.cloud_error) = (now(), None),
            Err(e) => s.cloud_error = Some(e),
        });
    }
    b.running.store(false, Ordering::SeqCst);
    if changed {
        let _ = app.emit_to(crate::MAIN, "career", ());
    }
    let _ = app.emit_to(crate::MAIN, "backup", ());
    waiting
}

/// Apaga a cópia da nuvem e a chave da conta (o jogador pediu; precisa do cliente).
pub async fn forget_cloud(shared: &Shared) -> Result<(), Problem> {
    let lcu = shared.lcu.read().await.clone().ok_or(Problem::NoClient)?;
    if let Some(s) = read_key(&lcu).await? {
        Http::new(CLOUD).delete(&s.id(), &s.token()).await?;
        write_key(&lcu, None).await?;
    }
    shared
        .backup
        .set(|s| (s.cloud_at, s.cloud_error) = (0, None));
    Ok(())
}

/// Importa um arquivo: junta ao histórico e grava. Devolve quantas partidas entraram.
pub async fn import(shared: &Shared, path: &Path) -> Result<usize, Problem> {
    let other = read_file(path)?;
    let mut store = shared.career.store.lock().await;
    let count = |s: &Store| s.accounts.values().map(|a| a.games.len()).sum::<usize>();
    let before = count(&store);
    if store.absorb(other) {
        shared.career.save(&mut store);
    }
    Ok(count(&store).saturating_sub(before))
}

/// Exporta o histórico inteiro para um arquivo.
pub async fn export(shared: &Shared, path: &Path) -> Result<(), Problem> {
    let snapshot = shared.career.store.lock().await.clone();
    write_file(path, &snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Line;
    use crate::testing::{FakeLcu, TempDir, block_on};
    use std::collections::HashMap;
    use std::sync::Mutex;

    const OWNER: &str = "0123456789abcdef";
    const DAY: i64 = 86_400_000;

    fn account(ids: &[i64]) -> Account {
        let mut a = Account::default();
        for &id in ids {
            a.merge(Line {
                id,
                created: id,
                ..Default::default()
            });
        }
        a
    }

    fn ids(a: &Account) -> Vec<i64> {
        a.games.iter().map(|g| g.id).collect()
    }

    /// Dono (token), bytes, versão e hora da gravação de cada cópia.
    type Blob = (String, Vec<u8>, u32, i64);

    /// O servidor em memória: as mesmas regras do `cloud/worker.js` (token dono da cópia, versão).
    #[derive(Default)]
    struct Memory {
        blobs: Mutex<HashMap<String, Blob>>,
        puts: Mutex<usize>,
        /// Responde 429 no próximo PUT.
        busy: Mutex<bool>,
    }

    impl Memory {
        fn stored(&self, s: &Secret) -> Account {
            open(s, OWNER, &self.blobs.lock().unwrap()[&s.id()].1)
                .unwrap()
                .account
        }
    }

    impl Remote for Memory {
        async fn get(&self, id: &str, token: &str) -> Result<Option<Got>, Problem> {
            Ok(self
                .blobs
                .lock()
                .unwrap()
                .get(id)
                .filter(|(t, ..)| t == token)
                .map(|(_, b, v, at)| Got {
                    blob: b.clone(),
                    etag: v.to_string(),
                    at: *at,
                }))
        }
        async fn put(
            &self,
            id: &str,
            token: &str,
            blob: Vec<u8>,
            etag: Option<&str>,
        ) -> Result<Put, Problem> {
            if std::mem::take(&mut *self.busy.lock().unwrap()) {
                return Ok(Put::TooSoon);
            }
            let mut blobs = self.blobs.lock().unwrap();
            let current = blobs.get(id).map(|(t, _, v, _)| (t.clone(), v.to_string()));
            if let Some((t, _)) = &current
                && t != token
            {
                return Err(Problem::Server);
            }
            if current.map(|(_, v)| v).as_deref() != etag {
                return Ok(Put::Conflict);
            }
            let v = blobs.get(id).map_or(1, |(_, _, v, _)| v + 1);
            blobs.insert(id.into(), (token.into(), blob, v, now()));
            *self.puts.lock().unwrap() += 1;
            Ok(Put::Done)
        }
        async fn delete(&self, id: &str, _token: &str) -> Result<(), Problem> {
            self.blobs.lock().unwrap().remove(id);
            Ok(())
        }
    }

    fn round(remote: &impl Remote, s: &Secret, a: &mut Account) -> Result<Round, Problem> {
        block_on(cloud_round(remote, s, OWNER, a, now()))
    }

    #[test]
    fn secret_never_shows_and_keys_are_separate() {
        let s = Secret::generate();
        let text = s.to_text();
        assert!(!format!("{s:?}").contains(&text));
        assert!(!format!("{:?}", Some(&s)).contains(&text));
        assert_eq!(Secret::from_text(&text), Some(s.clone()));
        assert_eq!(Secret::from_text("curto"), None);
        assert_eq!(s.id().len(), 64);
        assert_ne!(s.id(), s.token());
        assert_ne!(s.id(), Secret::generate().id());
        // O mesmo segredo dá sempre o mesmo endereço (o PC novo acha a cópia).
        assert_eq!(Secret::from_text(&text).unwrap().id(), s.id());
    }

    #[test]
    fn sealed_copies_open_only_with_the_same_secret_and_account() {
        let s = Secret::generate();
        let a = account(&[1, 2, 3]);
        let blob = seal(&s, OWNER, &a);
        assert!(blob.starts_with(MAGIC));
        let opened = open(&s, OWNER, &blob).unwrap();
        assert_eq!(ids(&opened.account), [3, 2, 1]);
        assert_eq!(opened.app, APP);
        assert_eq!(
            open(&Secret::generate(), OWNER, &blob).unwrap_err(),
            Problem::Unreadable
        );
        assert_eq!(
            open(&s, "outra-conta", &blob).unwrap_err(),
            Problem::Unreadable,
            "cópia de outra conta não entra"
        );
        let mut broken = blob.clone();
        *broken.last_mut().unwrap() ^= 1;
        assert_eq!(open(&s, OWNER, &broken).unwrap_err(), Problem::Unreadable);
        assert_eq!(open(&s, OWNER, b"LCB1").unwrap_err(), Problem::Unreadable);
        // Nada do conteúdo aparece no arquivo.
        let mut named = a.clone();
        named.name = "NomeQueNaoPodeAparecer".into();
        let blob = seal(&s, OWNER, &named);
        assert!(!blob.windows(6).any(|w| w == b"NomeQu"));
    }

    fn sealed_raw(s: &Secret, envelope: &Value) -> Vec<u8> {
        let plain = serde_json::to_vec(envelope).unwrap();
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&plain).unwrap();
        let packed = gz.finish().unwrap();
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let mut blob = MAGIC.to_vec();
        blob.extend_from_slice(&nonce);
        blob.extend_from_slice(&s.cipher().encrypt(&nonce, packed.as_slice()).unwrap());
        blob
    }

    #[test]
    fn newer_copy_is_never_overwritten() {
        let s = Secret::generate();
        let blob = sealed_raw(
            &s,
            &json!({"format": FORMAT, "version": VERSION + 1, "owner": OWNER, "account": {}}),
        );
        assert_eq!(open(&s, OWNER, &blob).unwrap_err(), Problem::Newer);
        let remote = Memory::default();
        remote
            .blobs
            .lock()
            .unwrap()
            .insert(s.id(), (s.token(), blob.clone(), 1, now()));
        let mut mine = account(&[1]);
        assert_eq!(round(&remote, &s, &mut mine).unwrap_err(), Problem::Newer);
        assert_eq!(remote.blobs.lock().unwrap()[&s.id()].1, blob, "intacta");
        assert_eq!(*remote.puts.lock().unwrap(), 0);
    }

    /// Cópia gravada por um app mais novo (o mesmo formato, campos que este não conhece): este junta
    /// o que veio e não sobe por cima, senão os campos novos se perderiam.
    #[test]
    fn a_newer_app_copy_is_only_joined() {
        assert!(newer_app("0.10.0", "0.9.9"));
        assert!(!newer_app("0.9.9", "0.10.0"));
        assert!(!newer_app(APP, APP));
        let s = Secret::generate();
        let theirs = serde_json::to_value(account(&[7])).unwrap();
        let blob = sealed_raw(
            &s,
            &json!({"format": FORMAT, "version": VERSION, "app": "999.0.0", "owner": OWNER, "account": theirs}),
        );
        let remote = Memory::default();
        remote
            .blobs
            .lock()
            .unwrap()
            .insert(s.id(), (s.token(), blob.clone(), 1, now()));
        let mut mine = account(&[1]);
        assert!(round(&remote, &s, &mut mine).unwrap().changed);
        assert_eq!(ids(&mine), [7, 1]);
        assert_eq!(*remote.puts.lock().unwrap(), 0);
    }

    /// Dois PCs da mesma conta: cada um sobe o que tem e baixa o do outro; no fim os dois e a
    /// nuvem têm tudo, e uma rodada sem nada novo não sobe nada.
    #[test]
    fn two_computers_meet_in_the_cloud() {
        let s = Secret::generate();
        let remote = Memory::default();
        let mut pc1 = account(&[1, 2]);
        let mut pc2 = account(&[2, 3]);
        assert!(!round(&remote, &s, &mut pc1).unwrap().changed);
        assert!(round(&remote, &s, &mut pc2).unwrap().changed);
        assert_eq!(ids(&pc2), [3, 2, 1]);
        assert!(round(&remote, &s, &mut pc1).unwrap().changed);
        assert_eq!(ids(&pc1), [3, 2, 1]);
        let puts = *remote.puts.lock().unwrap();
        assert_eq!(puts, 2);
        assert_eq!(round(&remote, &s, &mut pc1).unwrap(), Round::default());
        assert_eq!(*remote.puts.lock().unwrap(), puts, "nada novo, nada sobe");
        assert_eq!(ids(&remote.stored(&s)), [3, 2, 1]);
        // Parada há 180 dias: grava de novo (o servidor apaga o que fica um ano parado).
        remote.blobs.lock().unwrap().get_mut(&s.id()).unwrap().3 = now() - 181 * DAY;
        round(&remote, &s, &mut pc1).unwrap();
        assert_eq!(*remote.puts.lock().unwrap(), puts + 1);
    }

    #[test]
    fn the_server_asking_to_wait_is_not_a_backup() {
        let s = Secret::generate();
        let remote = Memory::default();
        *remote.busy.lock().unwrap() = true;
        let mut mine = account(&[1]);
        assert!(round(&remote, &s, &mut mine).unwrap().waiting);
        assert!(remote.blobs.lock().unwrap().is_empty());
    }

    /// Outro PC subiu entre o nosso GET e o PUT: o servidor recusa (412), e a rodada baixa de novo
    /// em vez de apagar o que ele subiu.
    #[test]
    fn a_copy_from_another_pc_in_between_is_kept() {
        struct Racing {
            inner: Memory,
            other: Mutex<Option<Vec<u8>>>,
        }
        impl Remote for Racing {
            async fn get(&self, id: &str, token: &str) -> Result<Option<Got>, Problem> {
                self.inner.get(id, token).await
            }
            async fn put(
                &self,
                id: &str,
                token: &str,
                blob: Vec<u8>,
                etag: Option<&str>,
            ) -> Result<Put, Problem> {
                let sneaky = self.other.lock().unwrap().take();
                if let Some(b) = sneaky {
                    self.inner.put(id, token, b, etag).await?;
                }
                self.inner.put(id, token, blob, etag).await
            }
            async fn delete(&self, id: &str, token: &str) -> Result<(), Problem> {
                self.inner.delete(id, token).await
            }
        }
        let s = Secret::generate();
        let remote = Racing {
            inner: Memory::default(),
            other: Mutex::new(Some(seal(&s, OWNER, &account(&[9])))),
        };
        let mut mine = account(&[1]);
        assert!(round(&remote, &s, &mut mine).unwrap().changed);
        assert_eq!(ids(&remote.inner.stored(&s)), [9, 1]);
    }

    /// A chave vai só para a nossa categoria da conta, e só a chave; só quando o jogador pede, e só
    /// depois de o cliente carregar as configurações da conta.
    #[test]
    fn the_key_goes_only_to_our_account_category() {
        let fake = FakeLcu::start();
        fake.get(READY, &json!(true))
            .get(KEY_PATH, &json!({"data": null, "schemaVersion": 0}))
            .on("PATCH", KEY_PATH, 204, &Value::Null)
            .on("POST", KEY_UPLOAD, 200, &json!(true));
        let s = block_on(key_for(&fake.lcu, true)).unwrap();
        let w = fake.writes();
        assert_eq!(w.len(), 2);
        assert_eq!(
            (w[0].method.as_str(), w[0].path.as_str()),
            ("PATCH", KEY_PATH)
        );
        assert_eq!(w[0].body, key_body(Some(&s)));
        assert_eq!(w[0].body["data"].as_object().unwrap().len(), 2);
        assert_eq!(
            (w[1].method.as_str(), w[1].path.as_str()),
            ("POST", KEY_UPLOAD)
        );

        // Rodada automática sem chave na conta: não cria nada.
        let fake = FakeLcu::start();
        fake.get(READY, &json!(true))
            .get(KEY_PATH, &json!({"data": null}));
        assert_eq!(
            block_on(key_for(&fake.lcu, false)).unwrap_err(),
            Problem::NoKey
        );
        assert!(fake.writes().is_empty());

        // Configurações da conta ainda não chegaram: nem lê a chave.
        let fake = FakeLcu::start();
        fake.get(READY, &json!(false))
            .get(KEY_PATH, &json!({"data": null}));
        assert_eq!(
            block_on(key_for(&fake.lcu, true)).unwrap_err(),
            Problem::NoClient
        );
        assert!(fake.writes().is_empty());

        // Já existe: só lê.
        let fake = FakeLcu::start();
        fake.get(READY, &json!(true))
            .get(KEY_PATH, &json!({"data": {"key": s.to_text(), "v": 1}}));
        assert_eq!(block_on(key_for(&fake.lcu, true)).unwrap(), s);
        assert!(fake.writes().is_empty());

        // Cliente recusou guardar: nada sobe.
        let fake = FakeLcu::start();
        fake.get(READY, &json!(true))
            .get(KEY_PATH, &json!({"data": null}));
        assert_eq!(
            block_on(key_for(&fake.lcu, true)).unwrap_err(),
            Problem::KeyRefused
        );
    }

    #[test]
    fn another_account_in_the_client_stops_the_round() {
        let fake = FakeLcu::start();
        fake.get(
            "/lol-summoner/v1/current-summoner",
            &json!({"puuid": "outra"}),
        );
        let key = crate::profile::account_key("eu");
        assert_eq!(
            block_on(same_account(&fake.lcu, &key)).unwrap_err(),
            Problem::NoAccount
        );
        fake.get("/lol-summoner/v1/current-summoner", &json!({"puuid": "eu"}));
        block_on(same_account(&fake.lcu, &key)).unwrap();
    }

    fn store(key: &str, ids: &[i64]) -> Store {
        let mut s = Store {
            last: key.into(),
            ..Default::default()
        };
        s.accounts.insert(key.into(), account(ids));
        s
    }

    /// Cada PC grava o seu arquivo e lê o dos outros: os dois ficam com tudo.
    #[test]
    fn synced_folder_joins_every_computer() {
        let dir = TempDir::new("backup-folder");
        let own = own_file(&dir.0, "pc1");
        write_file(&own, &store("eu", &[1, 2])).unwrap();
        write_file(&own_file(&dir.0, "pc2"), &store("eu", &[3])).unwrap();
        std::fs::write(dir.join("lobby-companion-lixo.json"), b"nada").unwrap();
        std::fs::write(dir.join("outro.json"), b"{}").unwrap();
        let found = read_folder(&dir.0, &own).unwrap();
        assert_eq!(
            found.stores.len(),
            2,
            "só os arquivos do app que dá para ler"
        );
        assert_eq!(found.own, Some(std::fs::read(&own).unwrap()));
        let mut mine = Store::default();
        for s in found.stores {
            mine.absorb(s);
        }
        assert_eq!(ids(&mine.accounts["eu"]), [3, 2, 1]);
        assert_eq!(
            read_folder(&dir.join("nao-existe"), &own).err(),
            Some(Problem::Folder)
        );
    }

    /// O arquivo deste PC que existe e não dá para ler (versão mais nova, estragado, o OneDrive sem
    /// rede) nunca é trocado pelo histórico daqui.
    #[test]
    fn own_folder_file_that_cannot_be_read_is_kept() {
        let dir = TempDir::new("backup-own");
        let shared = crate::testing::shared(&dir, |_| {});
        let folder = dir.join("pasta");
        std::fs::create_dir_all(&folder).unwrap();
        let own = own_file(&folder, &computer_name());
        let newer = br#"{"version": 99, "accounts": {}}"#;
        std::fs::write(&own, newer).unwrap();
        assert_eq!(
            block_on(folder_sync(&shared, &folder)).unwrap_err(),
            Problem::Newer
        );
        assert_eq!(std::fs::read(&own).unwrap(), newer);
        std::fs::write(&own, b"estragado").unwrap();
        assert_eq!(
            block_on(folder_sync(&shared, &folder)).unwrap_err(),
            Problem::Unreadable
        );
        assert_eq!(std::fs::read(&own).unwrap(), b"estragado");
        // Sem o arquivo, grava; de novo sem mudança, não regrava.
        std::fs::remove_file(&own).unwrap();
        block_on(folder_sync(&shared, &folder)).unwrap();
        let first = std::fs::metadata(&own).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        block_on(folder_sync(&shared, &folder)).unwrap();
        assert_eq!(std::fs::metadata(&own).unwrap().modified().unwrap(), first);
    }

    #[test]
    fn a_full_history_fits_in_one_copy() {
        let mut a = Account::default();
        for id in 0..1500 {
            let mut l = Line {
                id,
                created: id,
                lane: "jungle".into(),
                ..Default::default()
            };
            l.detail = Some(crate::profile::Detail {
                opponent: 64,
                facts: Some(crate::progress::Facts::default()),
                ..Default::default()
            });
            a.merge(l);
        }
        let blob = seal(&Secret::generate(), OWNER, &a);
        assert!(blob.len() < MAX_BLOB / 4, "{} bytes", blob.len());
    }

    #[test]
    fn computer_name_is_a_safe_file_name() {
        let n = computer_name();
        assert!(!n.is_empty());
        assert!(
            n.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
    }

    /// O servidor de verdade (`cargo test -- --ignored live_server`): sobe, baixa e apaga uma
    /// cópia de um segredo novo, sem nenhum dado de jogador.
    #[test]
    #[ignore = "fala com o servidor de verdade"]
    fn live_server_round_trip() {
        let s = Secret::generate();
        let remote = Http::new(CLOUD);
        let mut a = account(&[1, 2]);
        assert!(!round(&remote, &s, &mut a).unwrap().changed);
        let got = block_on(remote.get(&s.id(), &s.token())).unwrap().unwrap();
        assert!(got.at > 0, "o servidor manda a hora da gravação");
        assert_eq!(ids(&open(&s, OWNER, &got.blob).unwrap().account), [2, 1]);
        assert!(
            block_on(remote.get(&s.id(), &Secret::generate().token()))
                .unwrap()
                .is_none()
        );
        // Versão errada: 412; logo depois da gravação: 429.
        let blob = seal(&s, OWNER, &a);
        assert_eq!(
            block_on(remote.put(&s.id(), &s.token(), blob.clone(), Some("\"x\""))).unwrap(),
            Put::Conflict
        );
        assert_eq!(
            block_on(remote.put(&s.id(), &s.token(), blob, Some(&got.etag))).unwrap(),
            Put::TooSoon
        );
        block_on(remote.delete(&s.id(), &s.token())).unwrap();
        assert!(block_on(remote.get(&s.id(), &s.token())).unwrap().is_none());
    }

    /// Ligar a opção (rodada forçada) marca a hora: a automática do `refresh` logo depois não roda
    /// (bateria no limite de uma gravação por minuto do servidor).
    #[test]
    fn a_forced_round_holds_back_the_automatic_one() {
        let at = AtomicI64::new(0);
        assert!(claim(&at, true, 1_000_000));
        assert!(!claim(&at, false, 1_000_000 + 60_000));
        assert!(
            claim(&at, true, 1_000_000 + 60_000),
            "a forçada sempre passa"
        );
        assert!(claim(&at, false, 1_000_000 + 60_000 + EVERY));
    }

    #[test]
    fn automatic_rounds_wait_five_minutes() {
        let at = AtomicI64::new(0);
        assert!(due(&at, EVERY, 1_000_000));
        assert!(!due(&at, EVERY, 1_000_000 + EVERY - 1));
        assert!(due(&at, EVERY, 1_000_000 + EVERY));
    }
}
