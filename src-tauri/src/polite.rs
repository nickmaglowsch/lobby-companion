//! Boa vizinhança com os sites de terceiros (lolalytics, arammayhem.com, OP.GG): User-Agent nosso,
//! intervalo mínimo entre as requisições e cache em disco (com a cópia vencida quando o site falha).
//! O TTL e o intervalo de cada site ficam no módulo dele, junto do teste que os confere.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::{Mutex, MutexGuard};

pub const USER_AGENT: &str = concat!(
    "lobby-companion/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/nickmaglowsch/lobby-companion)"
);

/// Cliente HTTP com o nosso User-Agent. Sem `follow_redirects`, um redirecionamento volta como
/// resposta (não é seguido).
pub fn client(timeout: Duration, follow_redirects: bool) -> reqwest::Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(timeout);
    if !follow_redirects {
        builder = builder.redirect(reqwest::redirect::Policy::none());
    }
    builder.build()
}

/// Intervalo mínimo entre as requisições a um site. A marca é o início da requisição
/// ([`Turn::wait`]); quem quiser contar do fim chama [`Turn::mark_done`] quando a resposta chega.
pub struct Gate {
    gap: Duration,
    last: Mutex<Option<Instant>>,
}

/// A vez de um site: enquanto existir, ninguém mais começa uma requisição a ele.
pub struct Turn<'a> {
    gap: Duration,
    last: MutexGuard<'a, Option<Instant>>,
}

impl Gate {
    pub fn new(gap: Duration) -> Self {
        Self {
            gap,
            last: Mutex::new(None),
        }
    }

    /// Espera a vez (sem esperar o intervalo ainda).
    pub async fn lock(&self) -> Turn<'_> {
        Turn {
            gap: self.gap,
            last: self.last.lock().await,
        }
    }

    /// Espera a vez e o intervalo, e marca o início desta requisição.
    pub async fn turn(&self) -> Turn<'_> {
        let mut turn = self.lock().await;
        turn.wait().await;
        turn
    }
}

impl Turn<'_> {
    /// Espera o que falta do intervalo desde a última marca e marca agora.
    pub async fn wait(&mut self) {
        if let Some(wait) = self.last.and_then(|t| self.gap.checked_sub(t.elapsed())) {
            tokio::time::sleep(wait).await;
        }
        *self.last = Some(Instant::now());
    }

    /// A resposta chegou: o intervalo da próxima conta daqui (fim → início).
    pub fn mark_done(&mut self) {
        *self.last = Some(Instant::now());
    }
}

/// Respostas guardadas em disco, um arquivo por consulta, gravadas como vieram do site.
pub struct DiskCache {
    dir: PathBuf,
    ttl: Duration,
}

impl DiskCache {
    pub fn new(dir: PathBuf, ttl: Duration) -> Self {
        Self { dir, ttl }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Idade do arquivo (sem ler o conteúdo).
    pub fn age(&self, name: &str) -> Option<Duration> {
        age(&self.path(name))
    }

    /// O arquivo, de qualquer idade, se dá para ler.
    pub fn read(&self, name: &str) -> Option<Value> {
        serde_json::from_slice(&std::fs::read(self.path(name)).ok()?).ok()
    }

    /// O arquivo, se é mais novo que o TTL e dá para ler.
    pub fn fresh(&self, name: &str) -> Option<Value> {
        if self.age(name)? >= self.ttl {
            return None;
        }
        self.read(name)
    }

    /// Grava a resposta como veio (sem serializar de novo), sem nunca deixar arquivo pela metade.
    pub fn put(&self, name: &str, body: &[u8]) {
        let _ = crate::fsx::write_atomic(&self.path(name), body);
    }
}

fn age(path: &Path) -> Option<Duration> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(
        SystemTime::now()
            .duration_since(modified)
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_stale_and_put() {
        let dir = std::env::temp_dir().join(format!("lc-polite-{}", std::process::id()));
        let cache = DiskCache::new(dir.clone(), Duration::from_secs(3600));
        assert!(cache.fresh("a.json").is_none() && cache.age("a.json").is_none());
        cache.put("a.json", br#"{"x": 1}"#);
        assert_eq!(cache.fresh("a.json"), Some(serde_json::json!({"x": 1})));
        let old = DiskCache::new(dir.clone(), Duration::ZERO);
        assert!(old.fresh("a.json").is_none());
        assert!(old.read("a.json").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn gate_spaces_the_requests() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            let gate = Gate::new(Duration::from_millis(50));
            let start = Instant::now();
            drop(gate.turn().await);
            assert!(
                start.elapsed() < Duration::from_millis(50),
                "a primeira não espera"
            );
            drop(gate.turn().await);
            assert!(start.elapsed() >= Duration::from_millis(50));
        });
    }
}
