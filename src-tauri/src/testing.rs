//! Só nos testes: um LCU falso (HTTP em 127.0.0.1, sem TLS) que responde o que o teste combinou e
//! anota tudo o que recebeu, pastas temporárias e um `Shared` pronto para as funções do app.
//!
//! Tudo fica dentro de `#[cfg(test)]`: os testes de `guards.rs` olham só o código de produção.

#[cfg(test)]
pub use imp::*;

#[cfg(test)]
mod imp {
    use crate::app::Shared;
    use crate::lcu::Lcu;
    use crate::settings::Settings;
    use serde_json::Value;
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    /// Pedido que chegou ao LCU falso.
    #[derive(Debug, Clone)]
    pub struct Request {
        pub method: String,
        pub path: String,
        pub body: Value,
    }

    type Routes = Arc<Mutex<HashMap<(String, String), (u16, String)>>>;

    /// LCU falso: cada `(método, caminho)` responde o que foi combinado com [`FakeLcu::on`];
    /// o resto, 404. Os pedidos ficam em ordem em [`FakeLcu::requests`].
    pub struct FakeLcu {
        pub lcu: Lcu,
        routes: Routes,
        log: Arc<Mutex<Vec<Request>>>,
    }

    impl FakeLcu {
        pub fn start() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("porta livre");
            let port = listener.local_addr().expect("endereço").port();
            let routes: Routes = Arc::default();
            let log: Arc<Mutex<Vec<Request>>> = Arc::default();
            let (r, l) = (routes.clone(), log.clone());
            std::thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let (r, l) = (r.clone(), l.clone());
                    std::thread::spawn(move || serve(stream, &r, &l));
                }
            });
            Self {
                lcu: Lcu::at_port(port),
                routes,
                log,
            }
        }

        /// Combina a resposta de um pedido (o caminho inclui a query, se houver).
        pub fn on(&self, method: &str, path: &str, status: u16, body: &Value) -> &Self {
            self.routes.lock().unwrap().insert(
                (method.to_string(), path.to_string()),
                (status, body.to_string()),
            );
            self
        }

        /// GET que responde 200 com `body`.
        pub fn get(&self, path: &str, body: &Value) -> &Self {
            self.on("GET", path, 200, body)
        }

        pub fn requests(&self) -> Vec<Request> {
            self.log.lock().unwrap().clone()
        }

        /// Só as escritas (tudo que não é GET).
        pub fn writes(&self) -> Vec<Request> {
            self.requests()
                .into_iter()
                .filter(|r| r.method != "GET")
                .collect()
        }
    }

    fn serve(stream: TcpStream, routes: &Routes, log: &Mutex<Vec<Request>>) {
        let mut reader = BufReader::new(stream.try_clone().expect("clone do socket"));
        let mut first = String::new();
        if reader.read_line(&mut first).is_err() {
            return;
        }
        let mut parts = first.split_whitespace();
        let method = parts.next().unwrap_or_default().to_string();
        let path = parts.next().unwrap_or_default().to_string();
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = line.split_once(':')
                && k.eq_ignore_ascii_case("content-length")
            {
                length = v.trim().parse().unwrap_or(0);
            }
        }
        let mut body = vec![0u8; length];
        let _ = reader.read_exact(&mut body);
        log.lock().unwrap().push(Request {
            method: method.clone(),
            path: path.clone(),
            body: serde_json::from_slice(&body).unwrap_or(Value::Null),
        });
        let (status, text) = routes
            .lock()
            .unwrap()
            .get(&(method, path))
            .cloned()
            .unwrap_or((404, r#"{"message":"não combinado no teste"}"#.into()));
        let mut stream = stream;
        let _ = write!(
            stream,
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
            text.len()
        );
        let _ = stream.flush();
    }

    /// Pasta temporária nova (apagada no fim do teste).
    pub struct TempDir(pub PathBuf);

    impl TempDir {
        pub fn new(name: &str) -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let dir = std::env::temp_dir().join(format!(
                "lc-test-{name}-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("pasta temporária");
            Self(dir)
        }

        pub fn join(&self, p: &str) -> PathBuf {
            self.0.join(p)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// `Shared` com as configurações dadas (em inglês, o idioma padrão dos testes), numa pasta
    /// temporária. Sem cliente e sem assets: o teste põe o que precisar.
    pub fn shared(dir: &TempDir, settings: impl FnOnce(&mut Settings)) -> Arc<Shared> {
        let mut s = Settings {
            language: "en_US".into(),
            ..Settings::default()
        };
        settings(&mut s);
        let path = dir.join("settings.json");
        s.save(&path).expect("settings.json");
        Arc::new(Shared::new(path, dir.join("cache").join("lola")))
    }

    /// Roda uma função assíncrona num runtime próprio do teste.
    pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(f)
    }
}
