//! Regras do projeto conferidas no código-fonte, para não dependerem de alguém lembrar delas.
//!
//! Cada teste lê os `.rs` de `src/` e olha só o código de produção: o trecho antes do primeiro
//! `#[cfg(test)]`, sem as linhas de comentário. Os testes de cada módulo podem citar o que é
//! proibido (são as fixtures que provam que ele fica de fora).
//!
//! Teste quebrou? Ou o código mudou de lugar (atualize a lista do teste), ou a mudança vai contra
//! uma regra da Riot ou do usuário: nesse caso, só com o pedido explícito dele.

use std::path::{Path, PathBuf};

/// `(caminho relativo a src/ com "/", código de produção sem comentários)`.
fn sources() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("src/ legível") {
            let path = entry.expect("entrada legível").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    let me = Path::new(file!()).file_name().unwrap().to_owned();
    files
        .into_iter()
        .filter(|p| p.file_name() != Some(me.as_os_str()))
        .map(|p| {
            let rel = p
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&p).expect("arquivo legível");
            (rel, production(&text))
        })
        .collect()
}

/// O código sem comentários de linha e sem os itens marcados com `#[cfg(test)]` (o módulo de
/// testes até a chave que o fecha, ou um `mod x;` até o `;`). O que vem depois volta a contar.
fn production(text: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    let mut depth = 0i32;
    let mut opened = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") {
            continue;
        }
        if !skipping && trimmed.trim_end() == "#[cfg(test)]" {
            (skipping, depth, opened) = (true, 0, false);
            continue;
        }
        if skipping {
            for c in line.chars() {
                match c {
                    '{' => (depth, opened) = (depth + 1, true),
                    '}' => depth -= 1,
                    _ => {}
                }
            }
            if (opened && depth <= 0) || (!opened && line.trim_end().ends_with(';')) {
                skipping = false;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[test]
fn test_items_are_skipped_and_what_follows_counts() {
    let text = "a\n#[cfg(test)]\nmod x;\nb\n#[cfg(test)]\nmod t {\n    fn f() { c }\n}\nd\n// e\n";
    assert_eq!(production(text), "a\nb\nd\n");
}

/// Arquivos cujo código de produção contém algum dos trechos.
fn files_with(needles: &[&str]) -> Vec<String> {
    sources()
        .into_iter()
        .filter(|(_, code)| needles.iter().any(|n| code.contains(n)))
        .map(|(rel, _)| rel)
        .collect()
}

#[test]
fn sources_are_found() {
    let all = sources();
    assert!(all.iter().any(|(r, _)| r == "lcu/mod.rs"));
    assert!(all.iter().any(|(r, _)| r == "import/pick.rs"));
    assert!(all.len() > 40, "{} arquivos", all.len());
}

/// Escrita no cliente só nos módulos de importação, nos timers da selva e na chave da cópia do
/// histórico (`backup.rs`, issue 106; fora deles, só GET).
/// `lcu::WRITE_ALLOW` barra o caminho na hora; aqui se barra o módulo novo que tentasse escrever.
#[test]
fn only_the_import_modules_write_to_the_client() {
    let writers = files_with(&[
        "lcu.put(",
        "lcu.post(",
        "lcu.patch(",
        "lcu.delete(",
        ".put(\"/lol",
        ".post(\"/lol",
        ".patch(\"/lol",
        ".delete(\"/lol",
        "Method::PUT",
        "Method::POST",
        "Method::PATCH",
        "Method::DELETE",
    ]);
    assert_eq!(
        writers,
        [
            "backup.rs",
            "game_settings.rs",
            "import/ban.rs",
            "import/itemset.rs",
            "import/pick.rs",
            "import/runes.rs",
            "import/spells.rs",
            "lcu/mod.rs",
        ]
    );
}

/// `playerChampionSelections` traz com o PUUID quem o jogo esconde (modo streamer): nunca é lido.
#[test]
fn hidden_players_list_is_never_read() {
    assert_eq!(
        files_with(&["playerChampionSelections"]),
        Vec::<String>::new()
    );
}

/// Nomes e PUUIDs dos dez de uma partida terminada: só o placar com os jogadores lê
/// (`postgame.rs`); a análise acha você pelo `participantId` ou pelo campeão.
#[test]
fn match_identities_are_read_only_by_the_scoreboard() {
    assert_eq!(files_with(&["participantIdentities"]), ["postgame.rs"]);
}

/// O `eog-stats-block` traz o token do chat pós-jogo; o chat nunca é lido.
#[test]
fn chat_is_never_touched() {
    assert_eq!(
        files_with(&["mucJwtDto", "/lol-chat", "lol-chat/"]),
        Vec::<String>::new()
    );
}

/// TLS sem verificação só com o cliente e a API da partida (127.0.0.1, certificado autoassinado).
#[test]
fn invalid_certificates_only_on_localhost_clients() {
    assert_eq!(
        files_with(&["danger_accept_invalid_certs"]),
        ["lcu/mod.rs", "lcu/ws.rs", "live.rs"]
    );
    for (rel, code) in sources() {
        if ["lcu/mod.rs", "lcu/ws.rs", "live.rs"].contains(&rel.as_str()) {
            assert!(code.contains("127.0.0.1"), "{rel} sem 127.0.0.1");
        }
    }
}

/// Nada de mexer no processo do jogo nem mandar tecla ou clique (regra da Riot para o overlay).
/// Ler o estado de uma tecla (`GetAsyncKeyState`) e trocar a janela ativa (`SetForegroundWindow`,
/// nos widgets) são permitidos.
#[test]
fn never_injects_reads_memory_or_sends_input() {
    let forbidden = [
        "SendInput",
        "keybd_event",
        "mouse_event",
        "PostMessageW",
        "SendMessageW",
        "OpenProcess",
        "ReadProcessMemory",
        "WriteProcessMemory",
        "VirtualAllocEx",
        "CreateRemoteThread",
        "SetWindowsHookEx",
        "LoadLibrary",
    ];
    for (rel, code) in sources() {
        for f in forbidden {
            assert!(!code.contains(f), "{rel} usa {f}");
        }
    }
}

/// O `game.cfg` só é escrito por `overlay::ensure_borderless`, com o texto de
/// `hud::set_borderless` (`WindowMode=0` → `2`, o resto intacto: `hud::tests`).
#[test]
fn game_cfg_is_written_only_for_borderless() {
    let writers: Vec<(String, String)> = sources()
        .into_iter()
        .filter(|(_, code)| {
            code.contains("game_cfg")
                && (code.contains("fs::write") || code.contains("File::create"))
        })
        .collect();
    let names: Vec<&str> = writers.iter().map(|(r, _)| r.as_str()).collect();
    assert_eq!(names, ["overlay.rs"]);
    let code = &writers[0].1;
    let start = code
        .find("fn ensure_borderless")
        .expect("ensure_borderless");
    let body = &code[start..];
    let body = &body[..body.find("\n}\n").expect("fim da função")];
    assert!(body.contains("hud::set_borderless("));
    assert!(body.contains("fs::write"));
}

/// Tira o conteúdo das strings: o que sobra são os identificadores que a linha usa.
fn without_strings(line: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    let mut escaped = false;
    for c in line.chars() {
        match (inside, escaped, c) {
            (true, false, '\\') => escaped = true,
            (true, true, _) => escaped = false,
            (_, _, '"') => {
                inside = !inside;
                out.push('"');
            }
            (false, _, c) => out.push(c),
            _ => {}
        }
    }
    out
}

/// O token do LCU nunca é impresso: nenhuma impressão usa o token, o cabeçalho de auth ou o
/// texto do lockfile. `Credentials` inteiro pode (o `Debug` esconde o token: `lcu::tests`).
#[test]
fn credentials_are_never_printed() {
    assert_eq!(
        without_strings(r#"println!("token {x}", creds.port)"#),
        r#"println!("", creds.port)"#
    );
    for (rel, code) in sources() {
        for line in code.lines() {
            let line = without_strings(line);
            let prints = ["println!", "eprintln!", "print!", "log::", "dbg!"]
                .iter()
                .any(|m| line.contains(m));
            let secret = ["token", "basic_auth", "auth", "AUTHORIZATION", "lockfile"]
                .iter()
                .any(|s| line.contains(s));
            assert!(!(prints && secret), "{rel}: {}", line.trim());
        }
    }
}

/// O segredo da cópia na nuvem (`backup::Secret`) não sai do `backup.rs`: nenhum outro módulo o
/// lê, guarda ou manda para a janela (lá ele só vai para a conta no cliente e vira chaves derivadas).
#[test]
fn backup_secret_stays_in_its_module() {
    assert_eq!(
        files_with(&["Secret::", "Secret>", ": Secret", "Secret)", "to_text()"]),
        ["backup.rs"]
    );
    assert_eq!(files_with(&["workers.dev"]), ["backup.rs"]);
}

/// O atualizador só instala no clique: `update::install` é chamado só pelo comando
/// `install_update` (botão da janela ou da bandeja), e o download e a instalação ficam só dentro
/// dele. A consulta de 6 em 6 h (`watcher`) só avisa.
#[test]
fn updates_install_only_on_click() {
    let callers: Vec<String> = sources()
        .into_iter()
        .filter(|(rel, code)| rel != "update.rs" && code.contains("update::install("))
        .map(|(rel, _)| rel)
        .collect();
    assert_eq!(callers, ["lib.rs"]);
    let all = sources();
    let lib = &all.iter().find(|(r, _)| r == "lib.rs").unwrap().1;
    let at = lib.find("update::install(").unwrap();
    let before = &lib[..at];
    let command = &before[before.rfind("fn ").unwrap()..];
    assert!(command.starts_with("fn install_update("), "{command}");
    assert!(before[..before.rfind("fn ").unwrap()].trim_end().ends_with(
        "#[tauri::command]
async"
    ));
    let update = &all.iter().find(|(r, _)| r == "update.rs").unwrap().1;
    assert_eq!(
        files_with(&["download_and_install", ".install("]),
        ["update.rs"]
    );
    let watcher = &update[update.find("pub async fn watcher").unwrap()..];
    let watcher = &watcher[..watcher
        .find(
            "
}
",
        )
        .unwrap()];
    assert!(!watcher.contains("install"), "{watcher}");
    let install = &update[update.find("pub async fn install").unwrap()..];
    assert!(install.contains("download_and_install"));
    assert_eq!(update.matches("download_and_install").count(), 1);
}

/// O servidor MCP da partida (`mcp.rs`, para o agente de IA do jogador) só lê a API da partida e
/// sempre pelo `live::sanitize` (nenhum nome sai do PC por ele): nada do cliente, nada de rede
/// própria, nada escrito. O stdout é o canal do protocolo: nada de `print!`.
#[test]
fn mcp_server_reads_only_the_sanitized_game_api() {
    let (_, code) = sources()
        .into_iter()
        .find(|(rel, _)| rel == "mcp.rs")
        .expect("mcp.rs");
    assert!(code.contains("live::sanitize(raw)"));
    assert!(code.contains("live::fetch("));
    // A única leitura da partida é o `live::fetch`, e o que vem dele passa pelo `sanitize`.
    assert_eq!(code.matches("live::fetch(").count(), 1);
    for forbidden in [
        // cliente do League
        "lcu",
        "Lcu",
        // rede própria
        "reqwest::Client::",
        "http://",
        "https://",
        "http.get(",
        "http.request(",
        "client.get(",
        ".post(",
        ".put(",
        "TcpStream",
        "UdpSocket",
        // escrita em disco ou outro processo
        "fs::write",
        "write_atomic",
        "File::create",
        "OpenOptions",
        "create_dir",
        "remove_file",
        "fs::rename",
        "fs::copy",
        "Command::new",
        // o stdout é o canal do protocolo
        "println!",
        "print!",
        "dbg!",
        // nomes e identificadores
        "riotId",
        "summonerName",
        "puuid",
        "KillerName",
        "VictimName",
        "Assisters",
        "Acer",
    ] {
        assert!(!code.contains(forbidden), "mcp.rs: {forbidden}");
    }
}
