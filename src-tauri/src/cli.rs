//! Comandos de diagnóstico da linha de comando (`cargo run -- --x …`, lista no CLAUDE.md). Só leitura:
//! GET no cliente, nos sites com o cache de sempre e nos arquivos do jogo.

use crate::settings::Settings;
use crate::{
    assets, bans, career, champselect, fit, game_settings, hud, i18n, lcu, live, lola, mayhem,
    metric, mode, opgg, picks, replay, scout, tiers, versus,
};
#[cfg(windows)]
use crate::{offer, overlay};
use std::path::PathBuf;

/// O `identifier` do `tauri.conf.json`: nome da pasta do app em `%LOCALAPPDATA%`.
pub const APP_ID: &str = "dev.nickmaglowsch.lobbycompanion";

/// Pasta do app em `%LOCALAPPDATA%` (sem a variável, o caminho vazio: a pasta atual).
pub fn app_data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join(APP_ID))
        .unwrap_or_default()
}

/// Cache dos sites para os comandos de terminal (`%TEMP%\lobby-companion-cli`).
pub fn cache_dir() -> PathBuf {
    std::env::temp_dir().join("lobby-companion-cli")
}

/// Idioma dos textos dos comandos de terminal.
fn cli_lang() -> i18n::Lang {
    i18n::Lang { locale: "pt_BR" }
}

/// As credenciais do cliente aberto; fechado, avisa.
fn creds() -> Option<lcu::Credentials> {
    let creds = lcu::discover();
    if creds.is_none() {
        println!("cliente: fechado (lockfile não encontrado)");
    }
    creds
}

/// O cliente aberto (só GET nos diagnósticos); fechado, avisa.
fn client() -> Option<lcu::Lcu> {
    lcu::Lcu::new(&creds()?).ok()
}

/// Um comando de diagnóstico da linha de comando (`cargo run -- --x …`, lista no CLAUDE.md).
#[derive(Debug, PartialEq)]
enum Cli {
    Diag,
    Lola {
        slug: String,
        lane: Option<String>,
        vs: Option<String>,
    },
    Api(Vec<String>),
    ReadScreen {
        alias: String,
        file: Option<String>,
    },
    Cards {
        alias: String,
        items: Vec<i64>,
    },
    /// `--picks jungle [inimigo,…] [aliado:lane,…]`
    Picks {
        lane: String,
        enemies: Vec<String>,
        allies: Vec<String>,
    },
    Mastery,
    Profile,
    Match(Option<i64>),
    Progress,
    /// `--plano [rota] [campeão]`: rota em `LANES` (outra coisa = a mais jogada), campeão pelo id.
    Plan {
        lane: Option<String>,
        champion: i64,
    },
    Scout {
        opgg: bool,
    },
    /// Campeão do OP.GG; -1 = o elo.
    Opgg(i64),
    Tiers {
        lane: String,
        tier: String,
    },
    Versus {
        slug: String,
        lane: String,
        tier: String,
    },
    Hud,
    /// `--mcp [--config arquivo] [--momentos 1:30,4:00,…]`: servidor MCP da partida ao vivo
    /// (stdio).
    Mcp {
        config: Option<PathBuf>,
        moments: Option<String>,
    },
    /// `--mcp-config`: o `mcp.json` padrão, para copiar e mudar.
    McpConfig,
    Live,
    Record(Option<PathBuf>),
    /// `file` vazio: mostra o uso.
    Replay {
        file: Option<String>,
        alias: Option<String>,
        path: Vec<i64>,
    },
}

/// Ids separados por vírgula ("3068,3075"); o que não for número fica de fora.
fn id_list(s: Option<&String>) -> Vec<i64> {
    s.map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .unwrap_or_default()
}

/// Lê os argumentos. `None` = não é comando de diagnóstico (abre o app).
fn parse_cli(args: &[String]) -> Option<Cli> {
    let arg = |i: usize, default: &str| args.get(i).cloned().unwrap_or_else(|| default.into());
    let list = |i: usize| -> Vec<String> {
        args.get(i)
            .map(|s| {
                s.split(',')
                    .filter(|x| !x.is_empty())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(match args.first().map(String::as_str)? {
        "--diag" => Cli::Diag,
        "--lola" => Cli::Lola {
            slug: arg(1, "chogath"),
            lane: args.get(2).cloned(),
            vs: args.get(3).cloned(),
        },
        "--api" => Cli::Api(args.iter().skip(1).map(|s| s.to_lowercase()).collect()),
        "--ler-tela" => Cli::ReadScreen {
            alias: arg(1, "Ashe"),
            file: args.get(2).cloned(),
        },
        "--cartas" => Cli::Cards {
            alias: arg(1, "Ashe"),
            items: id_list(args.get(2)),
        },
        "--picks" => Cli::Picks {
            lane: arg(1, "jungle"),
            enemies: list(2),
            allies: list(3),
        },
        "--maestria" => Cli::Mastery,
        "--perfil" => Cli::Profile,
        "--partida" => Cli::Match(args.get(1).and_then(|s| s.parse().ok())),
        "--progresso" => Cli::Progress,
        "--plano" => Cli::Plan {
            lane: args
                .get(1)
                .filter(|l| scout::LANES.contains(&l.as_str()))
                .cloned(),
            champion: args.get(2).and_then(|c| c.parse().ok()).unwrap_or(0),
        },
        "--scout" => Cli::Scout {
            opgg: args.get(1).is_some_and(|a| a == "opgg"),
        },
        "--opgg" => Cli::Opgg(match args.get(1).map(String::as_str) {
            Some("elo") => -1,
            a => a.and_then(|a| a.parse().ok()).unwrap_or(0),
        }),
        "--tiers" => Cli::Tiers {
            lane: arg(1, "jungle"),
            tier: args
                .get(2)
                .cloned()
                .unwrap_or_else(|| Settings::default().tier),
        },
        "--versus" => Cli::Versus {
            slug: arg(1, "chogath"),
            lane: arg(2, "jungle"),
            tier: arg(3, "platinum"),
        },
        "--hud" => Cli::Hud,
        "--mcp" => {
            // Flag sem valor = valor vazio: o servidor avisa o agente em vez de ignorar calado.
            let value = |flag: &str| {
                let i = args.iter().position(|a| a == flag)?;
                // Outra flag no lugar do valor também conta como vazio.
                Some(
                    args.get(i + 1)
                        .filter(|v| !v.starts_with("--"))
                        .cloned()
                        .unwrap_or_default(),
                )
            };
            Cli::Mcp {
                config: value("--config").map(PathBuf::from),
                moments: value("--momentos"),
            }
        }
        "--mcp-config" => Cli::McpConfig,
        "--live" => Cli::Live,
        "--gravar" => Cli::Record(args.get(1).map(PathBuf::from)),
        "--replay" => Cli::Replay {
            file: args.get(1).cloned(),
            alias: args.get(2).cloned().filter(|a| !a.is_empty()),
            path: id_list(args.get(3)),
        },
        _ => return None,
    })
}

/// Comandos de diagnóstico (`cargo run -- --diag` etc.). `false` = não era um: abre o app.
pub fn cli(args: &[String]) -> bool {
    let Some(cmd) = parse_cli(args) else {
        return false;
    };
    use tauri::async_runtime::block_on;
    match cmd {
        Cli::Diag => block_on(diag()),
        Cli::Lola { slug, lane, vs } => block_on(lola_cli(slug, lane, vs)),
        Cli::Api(filters) => block_on(api_cli(&filters)),
        Cli::ReadScreen { alias, file } => block_on(offer_cli(alias, file)),
        Cli::Cards { alias, items } => block_on(cards_cli(alias, items)),
        Cli::Picks {
            lane,
            enemies,
            allies,
        } => block_on(picks_cli(lane, enemies, allies)),
        Cli::Mastery => block_on(mastery_cli()),
        Cli::Profile => block_on(career::cli(None, true)),
        Cli::Match(id) => block_on(career::cli(id, false)),
        Cli::Progress => block_on(career::progress_cli()),
        Cli::Plan { lane, champion } => career::plan_cli(lane, champion),
        Cli::Scout { opgg } => block_on(scout::diag(opgg)),
        Cli::Opgg(champion) => block_on(opgg::diag(champion)),
        Cli::Tiers { lane, tier } => block_on(tiers::cli(lane, tier)),
        Cli::Versus { slug, lane, tier } => block_on(versus::cli(slug, lane, tier)),
        Cli::Hud => hud_cli(),
        Cli::Mcp { config, moments } => crate::mcp::serve(config.as_deref(), moments.as_deref()),
        Cli::McpConfig => println!("{}", crate::mcp::default_config_json()),
        Cli::Live => block_on(live::diag()),
        Cli::Record(out) => block_on(replay::record(out)),
        Cli::Replay { file: None, .. } => {
            println!("uso: --replay <partida.jsonl> [campeão] [item,item,…]");
        }
        Cli::Replay {
            file: Some(file),
            alias,
            path,
        } => replay::replay(std::path::Path::new(&file), alias.as_deref(), &path),
    }
    true
}

/// Configuração do HUD do jogo e onde o overlay desenharia (só leitura de arquivo).
fn hud_cli() {
    let Some(path) = lcu::game_cfg_path() else {
        println!("game.cfg: não encontrado (instalação do League não achada)");
        return;
    };
    println!("game.cfg: {}", path.display());
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!("game.cfg: não deu para ler");
        return;
    };
    // Só as seções que importam para o overlay (o arquivo não tem nada de outros jogadores).
    let mut section = String::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(s) = l.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
            section = s.to_ascii_lowercase();
        }
        if section == "hud" || section == "general" {
            println!("  {l}");
        }
    }
    let cfg = hud::parse_game_cfg(&text);
    println!("lido: {cfg:?}");
    let (w, h) = (
        f64::from(cfg.width.unwrap_or(1920)),
        f64::from(cfg.height.unwrap_or(1080)),
    );
    println!("escala ({w}×{h}): {:.4}", hud::ui_scale(w, h));
    println!("minimapa: {:?}", hud::minimap(w, h, &cfg.hud));
    println!("placar: {:?}", hud::scoreboard(w, h));
    for row in 0..5 {
        println!("linha {row}: {:?}", hud::scoreboard_row_center(row, w, h));
    }
}

async fn diag() {
    let Some(creds) = creds() else {
        return;
    };
    println!("cliente: porta {}", creds.port);
    let Ok(client) = lcu::Lcu::new(&creds) else {
        return;
    };
    // Arte do campeão no topo do fim de partida (Cho'Gath).
    if let Ok(c) = client
        .get("/lol-game-data/assets/v1/champions/31.json")
        .await
    {
        match assets::splash_path(&c) {
            Some(p) => match client.get_bytes(p).await {
                Ok((b, kind)) => println!("arte: {} bytes ({kind})", b.len()),
                Err(e) => println!("arte: erro {e}"),
            },
            None => println!("arte: sem caminho"),
        }
    }
    match client.get("/lol-gameflow/v1/gameflow-phase").await {
        Ok(p) => println!("fase: {p}"),
        Err(e) => println!("fase: erro {e}"),
    }
    // Idioma do cliente (o app usa `locale`; os outros campos só para conferir o formato).
    match client.get("/riotclient/region-locale").await {
        Ok(v) => println!(
            "idioma: {v} → {}",
            v.get("locale")
                .and_then(|l| l.as_str())
                .and_then(i18n::from_tag)
                .unwrap_or("(não reconhecido)")
        ),
        Err(e) => println!("idioma: erro {e}"),
    }
    // Opção "mostrar todos os timers no minimapa" do jogo (`game_settings.rs`): só esta chave.
    match client.get(game_settings::PATH).await {
        Ok(v) => println!(
            "timers no minimapa: {:?} → {:?}",
            v.pointer("/HUD/MinimapEnableAllTimers"),
            game_settings::parse(&v)
        ),
        Err(e) => println!("timers no minimapa: erro {e}"),
    }
    match client.get("/lol-perks/v1/inventory").await {
        Ok(v) => println!("runas: {v}"),
        Err(e) => println!("runas: erro {e}"),
    }
    // Modo da sala: só os campos que o app usa (a sessão traz os jogadores).
    match client.get("/lol-gameflow/v1/session").await {
        Ok(gs) => println!(
            "modo: {:?} (fila {:?}, gameMode {:?}, mapa {:?})",
            mode::Mode::from_session(&gs),
            gs.pointer("/gameData/queue/id"),
            gs.pointer("/gameData/queue/gameMode"),
            gs.pointer("/map/id")
        ),
        Err(_) => println!("modo: sem sala aberta"),
    }
    match client.get("/lol-champ-select/v1/session").await {
        Ok(s) => println!(
            "seleção: {:?}; banco: {:?}",
            champselect::parse(&s),
            champselect::parse_draft(&s).map(|d| d.bench)
        ),
        Err(_) => println!("seleção: fora da seleção de campeões"),
    }
    // ARAM: campeões oferecidos antes de você escolher (só ids).
    if let Ok(v) = client
        .get("/lol-lobby-team-builder/champ-select/v1/subset-champion-list")
        .await
    {
        println!("oferecidos: {:?}", champselect::champion_ids(&v));
    }
    match assets::Assets::load(&client).await {
        Ok(a) => println!(
            "assets: {} campeões, {} itens, {} runas, {} árvores, {} feitiços, {} cartas do Desordem",
            a.champions.len(),
            a.items.len(),
            a.perks.len(),
            a.styles.len(),
            a.spells.len(),
            a.augments.len()
        ),
        Err(e) => println!("assets: erro {e}"),
    }
}

async fn lola_cli(slug: String, lane: Option<String>, vs: Option<String>) {
    let s = Settings::default();
    let aram = lane.as_deref() == Some("aram");
    let mut q = lola::Query {
        slug,
        vs_lane: vs.as_ref().and(lane.clone()),
        lane,
        tier: s.tier,
        region: s.region,
        vs,
        ..Default::default()
    };
    if aram {
        q = q.into_aram();
    }
    let client = lola::Lolalytics::cli();
    match client
        .get(&q)
        .await
        .and_then(|f| lola::model::parse_build_full(&f.data))
    {
        Err(e) => println!("erro: {e}"),
        Ok(mut b) => {
            let assets = cli_assets().await;
            b.fit_cores(&assets);
            println!(
                "{} {} patch {}: WR {:.2}% PR {:.2}% ({} partidas)",
                q.slug, b.lane, b.patch, b.wr, b.pr, b.n
            );
            if let Some(r) = &b.runes_pick {
                println!(
                    "runas (mais jogada): {:?} WR {:.2}%",
                    r.selected_perk_ids(),
                    r.wr
                );
            }
            println!("feitiços: {:?}", b.spells.first().map(|c| &c.ids));
            println!("skills: {:?}", b.skill_order);
            for (i, slot) in b.slots.iter().enumerate() {
                let top: Vec<String> = slot
                    .iter()
                    .take(3)
                    .map(|x| format!("{} {:.1}% ({})", x.id, x.wr, x.n))
                    .collect();
                println!("{}º item: {}", i + 1, top.join(" | "));
            }
            // Núcleos como builds (a escolha da janela): estilo, o que combina e o que sai.
            for (c, f) in b.core.iter().zip(&b.core_fit).take(5) {
                println!(
                    "núcleo {} ({:?}) WR {:.1}% ({}): combina {:?}, de outra build {:?}",
                    c.ids.join(" › "),
                    f.style,
                    c.wr,
                    c.n,
                    f.fit,
                    f.off
                );
            }
            if let Some(v) = &b.vs {
                println!(
                    "confronto: contra o campeão {} ({}), WR geral {:.2}%; corte de itens {}",
                    v.champion_id,
                    v.lane,
                    v.usual_wr,
                    b.min_games(s.min_games)
                );
            } else {
                let me = champselect::Ally {
                    champion_id: 0,
                    lane: Some(b.lane.clone()),
                    me: true,
                };
                let metric = metric::Metric::from_setting(&s.metric);
                let team = bans::suggest(&[(me.clone(), &b)], &[], 5, metric);
                let in_team: Vec<i64> = team.iter().map(|p| p.champion_id).collect();
                let lane = bans::lane_suggest(&me, &b, &[], &in_team, 5, metric);
                for (kind, list) in [("ban (time)", team), ("ban (lane)", lane)] {
                    for p in list {
                        let r = p.reasons.first();
                        println!(
                            "{kind} ({metric:?}): campeão {} +{:.2} pts ({})",
                            p.champion_id,
                            p.gain,
                            r.map(|r| format!("{:.1}% em {} partidas, {}", r.wr, r.n, r.lane))
                                .unwrap_or_default()
                        );
                    }
                }
            }
            println!("página: {}", q.page_url());
        }
    }
}

/// `--api augment kiwi …`: funções e eventos do cliente (`GET /help`) com algum desses trechos no
/// nome ou na descrição. Só a lista do que existe; nada é chamado.
async fn api_cli(filters: &[String]) {
    let Some(client) = client() else {
        return;
    };
    let help = match client.get("/help?format=Full").await {
        Ok(v) => v,
        Err(e) => {
            println!("erro: {e}");
            return;
        }
    };
    for kind in ["functions", "events", "types"] {
        let list = help.get(kind).and_then(|v| v.as_array());
        let list = list.map_or(&[][..], Vec::as_slice);
        println!("{kind}: {} no total", list.len());
        for item in list {
            let text = item.to_string().to_lowercase();
            if filters.iter().any(|f| text.contains(f.as_str())) {
                let name = item.get("name").and_then(|n| n.as_str()).unwrap_or("?");
                let about = item.get("description").and_then(|n| n.as_str());
                println!("  {name}: {}", about.unwrap_or(""));
            }
        }
    }
}

/// `--cartas Ashe [item,item,…]`: cartas do ARAM: Desordem para o campeão (alias do cliente), pela
/// build se vierem itens. Nomes e ícones da
/// cópia dos dados do cliente; sem ela, os da base e sem a afinidade de classe.
async fn cards_cli(alias: String, items: Vec<i64>) {
    let (champ, assets) = cli_champion(alias).await;
    println!(
        "{} {:?}; {} cartas no cliente",
        champ.name,
        champ.roles,
        assets.augments.len()
    );
    let client = mayhem::Mayhem::new(cache_dir());
    match client.get().await {
        Err(e) => println!("erro: {e}"),
        Ok(data) => {
            let build = fit::Profile::of_path(&items, &assets);
            let lang = cli_lang();
            let c = data.rank(&champ, &assets, lang, build.as_ref());
            println!("patch {} ({}), build {:?}", c.patch, c.date, c.style);
            for (label, list) in [
                ("prismática", &c.prismatic),
                ("ouro", &c.gold),
                ("prata", &c.silver),
                ("evite", &c.avoid),
            ] {
                for x in list {
                    let off = if x.off { ", fora da build" } else { "" };
                    println!(
                        "{label}: {} ({:.1}%, {:?}{off})",
                        x.name, x.pick_rate, x.tag
                    );
                }
            }
            for l in &c.combos {
                let names: Vec<&str> = l.cards.iter().map(|x| x.name.as_str()).collect();
                println!(
                    "combo{}: {}",
                    if l.strong { " forte" } else { "" },
                    names.join(" + ")
                );
            }
        }
    }
}

/// `--ler-tela Lillia [print.png]`: lê os nomes das cartas oferecidas (do jogo aberto, ou de um
/// print da tela inteira) e mostra o que reconheceu. Nada é gravado.
#[cfg(windows)]
async fn offer_cli(alias: String, file: Option<String>) {
    let (champ, assets) = cli_champion(alias).await;
    let client = mayhem::Mayhem::new(cache_dir());
    let data = match client.get().await {
        Ok(d) => d,
        Err(e) => return println!("erro: {e}"),
    };
    let lang = cli_lang();
    let cards = data.rank(&champ, &assets, lang, None);
    let Some(engine) = offer::win::engine(lang.locale) else {
        return println!("sem leitor de texto no Windows");
    };
    let start = std::time::Instant::now();
    let (w, h, words) = match file {
        Some(path) => match offer::win::read_file(&engine, &path) {
            Ok(r) => r,
            Err(e) => return println!("print: {e}"),
        },
        None => match overlay::read_game_band(&engine) {
            Some(r) => r,
            None => return println!("jogo não achado (ou a tela não pôde ser copiada)"),
        },
    };
    println!(
        "{w}x{h}, faixa {:?}, {:?}",
        offer::band(w, h),
        start.elapsed()
    );
    for x in &words {
        println!("  lido: {:?} em x {:.0}", x.text, x.x);
    }
    for o in offer::offered(words, &cards.ranked, w, h) {
        println!("{:?}º {} ({:?}) em x {:.0}", o.place, o.name, o.tag, o.x);
    }
}

#[cfg(not(windows))]
async fn offer_cli(_alias: String, _file: Option<String>) {
    println!("só no Windows");
}

/// Dados do cliente (aberto, ou a cópia da última conexão) para os comandos de terminal.
async fn cli_assets() -> assets::Assets {
    let path = app_data_dir().join("assets.json");
    let mut assets = assets::Assets::load_cached(&path).unwrap_or_default();
    if let Some(creds) = lcu::discover()
        && let Ok(client) = lcu::Lcu::new(&creds)
        && let Ok(a) = assets::Assets::load(&client).await
    {
        assets = a;
    }
    assets
}

/// Campeão pelo alias e os dados do cliente (aberto, ou a cópia da última conexão).
async fn cli_champion(alias: String) -> (assets::Champion, assets::Assets) {
    let assets = cli_assets().await;
    let champ = assets
        .champions
        .values()
        .find(|c| c.alias.eq_ignore_ascii_case(&alias))
        .cloned()
        .unwrap_or_else(|| assets::Champion {
            id: 0,
            name: alias.clone(),
            alias,
            roles: Vec::new(),
        });
    (champ, assets)
}

/// Formato da maestria no cliente (só GET): quantos campeões, os campos e os 5 com mais pontos.
/// Não imprime o `puuid` (é o seu, mas não precisa aparecer).
async fn mastery_cli() {
    let Some(client) = client() else {
        return;
    };
    match client
        .get("/lol-champion-mastery/v1/local-player/champion-mastery")
        .await
    {
        Err(e) => println!("maestria: erro {e}"),
        Ok(v) => {
            let kind = if v.is_array() { "lista" } else { "objeto" };
            let first = v
                .as_array()
                .and_then(|a| a.first())
                .or_else(|| v.pointer("/masteries/0"));
            let mut keys: Vec<&String> = first
                .and_then(|f| f.as_object())
                .map(|o| o.keys().collect())
                .unwrap_or_default();
            keys.sort();
            let m = lola::extra::parse_mastery(&v);
            println!(
                "maestria: {kind} com {} campeões; campos: {keys:?}",
                m.len()
            );
            println!("5 com mais pontos (id, pontos): {:?}", &m[..m.len().min(5)]);
        }
    }
}

/// Sugestão de pick com dados reais, sem o cliente: candidatos da tier list, inimigos e aliados
/// por slug (`aliado:lane`). Cada inimigo/aliado custa uma requisição (cache em
/// `%TEMP%\lobby-companion-cli`). Sem `lane`, o lolalytics usa a lane mais jogada do inimigo.
async fn picks_cli(lane: String, enemies: Vec<String>, allies: Vec<String>) {
    use lola::extra;
    use lola::{Ep, Query};
    let s = Settings::default();
    let q = |ep: Ep, slug: &str, lane: Option<String>, vs_lane: Option<String>| Query {
        ep,
        slug: slug.to_string(),
        lane,
        vs_lane,
        tier: s.tier.clone(),
        region: s.region.clone(),
        ..Default::default()
    };
    let client = lola::Lolalytics::cli();
    let list = match client
        .get(&q(Ep::List, "", Some(lane.clone()), None))
        .await
        .and_then(|f| extra::parse_list(&f.data))
    {
        Ok(l) => l,
        Err(e) => return println!("tier list: erro {e}"),
    };
    println!(
        "tier list {}: {} campeões, média {:.2}%",
        list.lane,
        list.entries.len(),
        list.avg_wr
    );
    let mut counters = Vec::new();
    for e in &enemies {
        let r = client
            .get(&q(Ep::Counter, e, None, Some(lane.clone())))
            .await
            .and_then(|f| extra::parse_counter(&f.data));
        match r {
            Ok(c) => {
                println!(
                    "inimigo {e} (#{}) {}: WR {:.2}%, {} oponentes na lane {}",
                    c.champion_id,
                    c.lane,
                    c.wr,
                    c.rows.len(),
                    c.vs_lane
                );
                counters.push(c);
            }
            Err(err) => println!("inimigo {e}: erro {err}"),
        }
    }
    let mut teams = Vec::new();
    for a in &allies {
        let (slug, a_lane) = a.split_once(':').unwrap_or((a.as_str(), "middle"));
        let r = client
            .get(&q(Ep::BuildTeam, slug, Some(a_lane.to_string()), None))
            .await
            .and_then(|f| extra::parse_build_team(&f.data));
        match r {
            Ok(t) => {
                println!("aliado {slug} ({a_lane}): {} lanes", t.lanes.len());
                teams.push((a_lane.to_string(), t));
            }
            Err(err) => println!("aliado {slug}: erro {err}"),
        }
    }
    let enemy_inputs: Vec<picks::Enemy> = counters
        .iter()
        .map(|c| picks::Enemy {
            champion_id: c.champion_id,
            lane: c.lane.clone(),
            counters: c,
        })
        .collect();
    let mate_inputs: Vec<picks::Mate> = teams
        .iter()
        .enumerate()
        .map(|(i, (l, t))| picks::Mate {
            champion_id: -(i as i64) - 1,
            lane: l.clone(),
            team: t,
        })
        .collect();
    let candidates = picks::pool_from_tier(&list, &[], picks::POOL_SIZE);
    for metric in [metric::Metric::Wr, metric::Metric::Wpa] {
        for p in picks::suggest(
            &lane,
            &list,
            &candidates,
            &enemy_inputs,
            &mate_inputs,
            &[],
            5,
            metric,
        ) {
            let parts: Vec<String> = p
                .parts
                .iter()
                .map(|x| {
                    format!(
                        "{:+.2} {:?} #{} ({}, WR {:.1}%, {} partidas)",
                        x.delta, x.kind, x.champion_id, x.lane, x.wr, x.n
                    )
                })
                .collect();
            println!(
                "pick ({metric:?}) #{}: {:+.2} (base {:+.2}, WR {:.2}% em {}) {}",
                p.champion_id,
                p.total,
                p.base,
                p.wr,
                p.games,
                parts.join(" | ")
            );
        }
        for b in crate::bans::by_tier(&list, &[], 5, metric) {
            let t = b.tier.as_ref();
            println!(
                "ban pela tier list ({metric:?}): #{} +{:.3} (WR {:.2}%, PR {:.2}%, BR {:.2}%)",
                b.champion_id,
                b.gain,
                t.map(|t| t.wr).unwrap_or(0.0),
                t.map(|t| t.pr).unwrap_or(0.0),
                t.map(|t| t.br).unwrap_or(0.0)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_read_their_arguments() {
        let p = |a: &[&str]| parse_cli(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(p(&[]), None);
        assert_eq!(p(&["--qualquer"]), None, "abre o app");
        assert_eq!(p(&["--diag"]), Some(Cli::Diag));
        assert_eq!(
            p(&["--lola"]),
            Some(Cli::Lola {
                slug: "chogath".into(),
                lane: None,
                vs: None
            })
        );
        assert_eq!(
            p(&["--lola", "lux", "middle", "viego"]),
            Some(Cli::Lola {
                slug: "lux".into(),
                lane: Some("middle".into()),
                vs: Some("viego".into())
            })
        );
        assert_eq!(
            p(&["--api", "Augment", "KIWI"]),
            Some(Cli::Api(vec!["augment".into(), "kiwi".into()]))
        );
        assert_eq!(
            p(&["--cartas", "Jinx", "3031, x,3006"]),
            Some(Cli::Cards {
                alias: "Jinx".into(),
                items: vec![3031, 3006]
            })
        );
        assert_eq!(
            p(&["--picks", "jungle", "viego,,lux", "ahri:middle"]),
            Some(Cli::Picks {
                lane: "jungle".into(),
                enemies: vec!["viego".into(), "lux".into()],
                allies: vec!["ahri:middle".into()]
            })
        );
        assert_eq!(p(&["--partida", "123"]), Some(Cli::Match(Some(123))));
        assert_eq!(p(&["--partida", "x"]), Some(Cli::Match(None)));
        assert_eq!(p(&["--scout", "opgg"]), Some(Cli::Scout { opgg: true }));
        assert_eq!(p(&["--scout"]), Some(Cli::Scout { opgg: false }));
        assert_eq!(p(&["--opgg", "elo"]), Some(Cli::Opgg(-1)));
        assert_eq!(p(&["--opgg", "31"]), Some(Cli::Opgg(31)));
        assert_eq!(p(&["--opgg"]), Some(Cli::Opgg(0)));
        assert_eq!(
            p(&["--tiers", "aram"]),
            Some(Cli::Tiers {
                lane: "aram".into(),
                tier: Settings::default().tier
            })
        );
        assert_eq!(
            p(&["--versus"]),
            Some(Cli::Versus {
                slug: "chogath".into(),
                lane: "jungle".into(),
                tier: "platinum".into()
            })
        );
        assert_eq!(p(&["--gravar"]), Some(Cli::Record(None)));
        assert_eq!(
            p(&["--mcp"]),
            Some(Cli::Mcp {
                config: None,
                moments: None
            })
        );
        assert_eq!(
            p(&["--mcp", "--momentos", "1:30,20", "--config", "c.json"]),
            Some(Cli::Mcp {
                config: Some("c.json".into()),
                moments: Some("1:30,20".into())
            })
        );
        assert_eq!(
            p(&["--mcp", "--momentos"]),
            Some(Cli::Mcp {
                config: None,
                moments: Some(String::new())
            })
        );
        assert_eq!(
            p(&["--mcp", "--config", "--momentos", "4"]),
            Some(Cli::Mcp {
                config: Some(PathBuf::new()),
                moments: Some("4".into())
            })
        );
        assert_eq!(p(&["--mcp-config"]), Some(Cli::McpConfig));
        assert_eq!(
            p(&["--plano", "jungle", "64"]),
            Some(Cli::Plan {
                lane: Some("jungle".into()),
                champion: 64
            })
        );
        assert_eq!(
            p(&["--plano", "selva"]),
            Some(Cli::Plan {
                lane: None,
                champion: 0
            })
        );
        assert_eq!(
            p(&["--replay"]),
            Some(Cli::Replay {
                file: None,
                alias: None,
                path: vec![]
            })
        );
        assert_eq!(
            p(&["--replay", "a.jsonl", "", "3068,3075"]),
            Some(Cli::Replay {
                file: Some("a.jsonl".into()),
                alias: None,
                path: vec![3068, 3075]
            })
        );
        for flag in [
            "--maestria",
            "--perfil",
            "--progresso",
            "--hud",
            "--live",
            "--ler-tela",
        ] {
            assert!(p(&[flag]).is_some(), "{flag}");
        }
    }
}
