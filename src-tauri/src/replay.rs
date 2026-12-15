//! Partida gravada, para conferir o overlay sem jogar de novo.
//!
//! - `--gravar [arquivo]`: durante uma partida, guarda a resposta de `allgamedata` (só GET) já
//!   passada por `live::sanitize`, então **sem nomes nem Riot IDs**: uma linha JSON a cada 5 s de
//!   jogo e outra sempre que chega um evento novo (a queda de um inibidor fica no segundo certo).
//!   Para sozinho quando a API some (fim da partida).
//! - `--replay <arquivo> [campeão] [item,item,…]`: passa cada linha pelo mesmo `build_frame` do
//!   laço da partida (HUD padrão em 1920×1080, configurações padrão e os itens do `assets.json`) e
//!   mostra, linha a linha, os eventos e o que mudou no quadro: inibidores, próximo item (ou o
//!   componente), habilidade, objetivos, canhão, nascimentos, item contra o time, CS, oponente,
//!   estatísticas, berloque e gráfico.

use crate::assets::Assets;
use crate::hud::{self, HudConfig};
use crate::live::{self, Game, Team};
use crate::overlay::{self, Frame, GoldHistory, InhibTimer, Inputs, Me, ObjectiveTimer};
use crate::settings::OverlaySettings;
use crate::shop::NextItem;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Segundos de jogo entre duas linhas sem evento novo.
const STEP: f64 = 5.0;
/// Segundos sem resposta da API, depois de começar, para dar a partida por encerrada.
const END_AFTER: u32 = 30;

/// Pasta de dados do app (a mesma do `assets.json`: `%LOCALAPPDATA%\<identifier>`).
pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("dev.nickmaglowsch.lobbycompanion")
}

fn mmss(sec: f64) -> String {
    let s = sec.max(0.0).round() as u64;
    format!("{:02}:{:02}", s / 60, s % 60)
}

fn events_of(v: &Value) -> &[Value] {
    v["events"].as_array().map_or(&[], Vec::as_slice)
}

/// `--gravar`: grava a partida em andamento (ou a próxima) até ela acabar.
pub async fn record(out: Option<PathBuf>) {
    let Some(http) = live::client() else {
        println!("erro ao criar o cliente HTTP");
        return;
    };
    let path = out.unwrap_or_else(|| {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        data_dir()
            .join("partidas")
            .join(format!("partida-{secs}.jsonl"))
    });
    println!("esperando a partida (a API só responde com o jogo aberto)…");
    let mut file: Option<std::io::BufWriter<std::fs::File>> = None;
    let (mut last_time, mut last_events, mut misses) = (f64::NEG_INFINITY, 0usize, 0u32);
    loop {
        match live::fetch(&http).await {
            Some(all) => {
                misses = 0;
                let mut s = live::sanitize(all);
                // Atributos do campeão: o overlay não usa e são metade da linha.
                if let Some(a) = s.get_mut("activePlayer").and_then(Value::as_object_mut) {
                    a.remove("championStats");
                }
                let time = s
                    .pointer("/gameData/gameTime")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.0);
                // O tempo voltou: outra partida começou sem a API sumir (uma gravação por partida).
                if time + 1.0 < last_time {
                    println!("partida nova: gravação encerrada em {}", path.display());
                    return;
                }
                let events = events_of(&s);
                if time - last_time < STEP && events.len() == last_events {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    continue;
                }
                for e in events.iter().skip(last_events) {
                    let name = e["EventName"].as_str().unwrap_or("?");
                    let target = e.get(name).and_then(Value::as_str).unwrap_or("");
                    println!(
                        "[{}] {name} {target}",
                        mmss(e["EventTime"].as_f64().unwrap_or(0.0))
                    );
                }
                last_events = events.len();
                last_time = time;
                if file.is_none() {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    match std::fs::File::create(&path) {
                        Ok(f) => {
                            println!("gravando em {}", path.display());
                            file = Some(std::io::BufWriter::new(f));
                        }
                        Err(e) => {
                            println!("não deu para criar {}: {e}", path.display());
                            return;
                        }
                    }
                }
                if let Some(f) = &mut file {
                    // Linha a linha e já no disco: fechar o terminal no meio não perde o que veio.
                    let ok = serde_json::to_writer(&mut *f, &s).is_ok()
                        && f.write_all(b"\n").is_ok()
                        && f.flush().is_ok();
                    if !ok {
                        println!("erro ao gravar {}", path.display());
                        return;
                    }
                }
            }
            None if file.is_some() => {
                misses += 1;
                if misses >= END_AFTER {
                    println!("partida encerrada: {}", path.display());
                    return;
                }
            }
            None => {}
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Lado e rota do inibidor por extenso (ou o aviso de formato desconhecido).
fn describe_barracks(s: &str) -> String {
    match overlay::parse_barracks(s) {
        Some((team, lane)) => {
            let team = if team == Team::Order {
                "azul"
            } else {
                "vermelho"
            };
            let lane = match lane {
                'L' => "topo",
                'C' => "meio",
                _ => "robô",
            };
            format!("inibidor {team} do {lane}")
        }
        None => "formato desconhecido: o overlay ignora".into(),
    }
}

fn describe_timers(t: &[InhibTimer]) -> String {
    if t.is_empty() {
        return "nenhum".into();
    }
    t.iter()
        .map(|t| {
            let side = if t.ally { "aliado" } else { "inimigo" };
            format!("{side} {} em ({:.0}, {:.0})", mmss(t.seconds), t.x, t.y)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn item_name(id: i64, assets: Option<&Assets>) -> String {
    assets.map_or_else(|| format!("#{id}"), |a| a.item_name(id))
}

fn describe_next(n: Option<&NextItem>, assets: Option<&Assets>) -> String {
    match n {
        Some(NextItem {
            id,
            cost,
            part: Some(part),
        }) => format!(
            "{} para {} (faltam {cost})",
            item_name(*part, assets),
            item_name(*id, assets)
        ),
        Some(n) => format!("{} (faltam {})", item_name(n.id, assets), n.cost),
        None => "nenhum".into(),
    }
}

fn describe_objectives(o: &[ObjectiveTimer]) -> String {
    if o.is_empty() {
        return "nenhum".into();
    }
    o.iter()
        .map(|o| {
            let kind = match o.kind.as_str() {
                "dragon" => "dragão",
                "elder" => "Ancião",
                "dragonOrElder" => "dragão ou Ancião",
                "baron" => "Barão",
                "grubs" => "Vastilarvas",
                "herald" => "Arauto",
                "cannon" => "canhão",
                other => other,
            };
            let soon = if o.soon { " (último minuto)" } else { "" };
            format!("{kind} {}{soon}", mmss(o.seconds))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Uma parte do quadro: nome, o que conta como mudança (sem as contagens) e o texto.
struct Part {
    name: &'static str,
    state: String,
    text: String,
}

/// O quadro em partes, para mostrar só o que mudou de uma linha para outra.
fn parts(f: &Frame, me: Option<&live::Player>, assets: Option<&Assets>) -> Vec<Part> {
    let part = |name, state: String, text: String| Part { name, state, text };
    let me_text = me.map_or("não achado".to_string(), |p| {
        format!("{} ({:?})", p.alias, p.team)
    });
    let none = || "nenhum".to_string();
    vec![
        part("você", me_text.clone(), me_text),
        part(
            "inibidores",
            f.inhibitors
                .iter()
                .map(|t| format!("{}{:.0}{:.0}", t.ally, t.x, t.y))
                .collect(),
            describe_timers(&f.inhibitors),
        ),
        part(
            "próximo item",
            format!("{:?}", f.next_item.as_ref().map(|n| (n.id, n.part, n.cost))),
            describe_next(f.next_item.as_ref(), assets),
        ),
        part(
            "habilidade",
            format!("{:?}", f.next_skill.as_ref().map(|s| &s.key)),
            f.next_skill.as_ref().map_or_else(none, |s| {
                format!("{} (maximizar {})", s.key, s.order.join(" › "))
            }),
        ),
        part(
            "objetivos",
            f.objectives
                .iter()
                .map(|o| format!("{}{} ", o.kind, o.soon))
                .collect(),
            describe_objectives(&f.objectives),
        ),
        part(
            "contra",
            format!(
                "{:?}",
                f.counters
                    .iter()
                    .map(|c| (&c.kind, c.item, c.ready))
                    .collect::<Vec<_>>()
            ),
            if f.counters.is_empty() {
                none()
            } else {
                f.counters
                    .iter()
                    .map(|c| {
                        let name = item_name(c.item, assets);
                        format!("{} {name} (faltam {})", c.kind, c.cost)
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            },
        ),
        part(
            "CS",
            f.cs.is_some().to_string(),
            f.cs.as_ref()
                .map_or_else(none, |c| format!("{} ({:.1}/min)", c.total, c.per_min)),
        ),
        part(
            "oponente",
            format!("{:?}", f.opponent.as_ref().map(|o| &o.alias)),
            f.opponent.as_ref().map_or_else(none, |o| {
                format!(
                    "{}: CS {:+}, nível {:+}, ouro em itens {:+}",
                    o.alias, o.cs, o.level, o.gold
                )
            }),
        ),
        part(
            "estatísticas",
            f.stats.is_some().to_string(),
            f.stats.as_ref().map_or_else(none, |s| {
                format!(
                    "{}/{}/{} (KDA {:.1}), visão {:.1}/min",
                    s.kills, s.deaths, s.assists, s.kda, s.vision_per_min
                )
            }),
        ),
        part(
            "berloque",
            f.no_trinket.to_string(),
            if f.no_trinket { "falta" } else { "ok" }.into(),
        ),
        part(
            "gráfico",
            f.graph.is_some().to_string(),
            f.graph
                .as_ref()
                .map_or_else(none, |g| format!("{} pontos", g.points.len())),
        ),
    ]
}

/// `--replay`: o que o overlay faria em cada momento da partida gravada.
pub fn replay(file: &Path, alias: Option<&str>, path: &[i64]) {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            println!("não deu para ler {}: {e}", file.display());
            return;
        }
    };
    let assets = Assets::load_cached(&data_dir().join("assets.json"));
    if assets.is_none() {
        println!("sem assets.json (abra o app com o cliente uma vez): sem nomes de itens");
    }
    if path.is_empty() {
        println!("sem itens do build (3º argumento): o próximo item fica desligado");
    }
    let me = Me {
        alias: alias.map(String::from),
        path: path.to_vec(),
        ..Default::default()
    };
    for line in replay_lines(&text, &me, assets.as_ref()) {
        println!("{line}");
    }
}

/// Cada linha da gravação passada pelo mesmo `build_frame` do laço da partida (HUD padrão em
/// 1920×1080, configurações padrão, o gráfico guardado entre as linhas). Linhas que não são JSON
/// ficam de fora. O scout, a comparação ao vivo, os feitiços marcados e o foco dependem do cliente,
/// do lolalytics ou do mouse e não entram.
fn replay_frames(text: &str, me: &Me, assets: Option<&Assets>) -> Vec<(Game, Frame)> {
    let settings = OverlaySettings::default();
    let mut history = GoldHistory::default();
    text.lines()
        .filter_map(|line| live::parse_clean(&serde_json::from_str::<Value>(line).ok()?))
        .map(|game| {
            let frame = overlay::build_frame(
                &Inputs {
                    game: &game,
                    me,
                    assets,
                    hud: HudConfig::default(),
                    settings: &settings,
                    w: 1920.0,
                    h: 1080.0,
                },
                &mut history,
            );
            (game, frame)
        })
        .collect()
}

/// O que o `--replay` mostra, linha a linha: os eventos (estruturas, dragões, Barão, tropas) e o
/// que mudou no quadro do overlay (HUD padrão em 1920×1080). Contagens andando não contam como
/// mudança. Sem `assets`, o que depende dos itens fica desligado.
fn replay_lines(text: &str, me: &Me, assets: Option<&Assets>) -> Vec<String> {
    let mut out = Vec::new();
    let (w, h) = (1920.0, 1080.0);
    let minimap = hud::minimap(w, h, &HudConfig::default());
    out.push(format!(
        "minimapa em {w}×{h}: x {:.0}, y {:.0}, {:.0}×{:.0}",
        minimap.x, minimap.y, minimap.w, minimap.h
    ));
    let (mut seen, mut map) = (0usize, None);
    let mut last: Vec<String> = Vec::new();
    for (game, frame) in replay_frames(text, me, assets) {
        if map != Some(game.map) {
            map = Some(game.map);
            let note = if game.is_rift() {
                ""
            } else {
                " (inibidores só no mapa 11)"
            };
            out.push(format!("mapa {}{note}", game.map));
        }
        for e in game.events.iter().skip(seen) {
            let what = match (&e.target, &e.dragon) {
                (Some(target), _) if e.name.starts_with("Inhib") => {
                    format!(" {target} {}", describe_barracks(target))
                }
                (Some(target), _) => format!(" {target}"),
                (None, Some(dragon)) => format!(" {dragon}"),
                (None, None) if matches!(e.name.as_str(), "BaronKill" | "MinionsSpawning") => {
                    String::new()
                }
                // Abates, início: nada que o overlay use.
                _ => continue,
            };
            out.push(format!("[{}] {}{what}", mmss(e.time), e.name));
        }
        seen = game.events.len();
        // Uma linha quando muda o que aparece, só com o que mudou (a contagem dos timers e os
        // números andando não contam como mudança).
        let you = overlay::find_me(&game, me.alias.as_deref(), me.side);
        let parts = parts(&frame, you, assets);
        let changed: Vec<String> = parts
            .iter()
            .enumerate()
            .filter(|(i, p)| last.get(*i) != Some(&p.state))
            .map(|(_, p)| format!("{}: {}", p.name, p.text))
            .collect();
        if !changed.is_empty() {
            out.push(format!(
                "[{}] {}; ouro {:.0}",
                mmss(game.time),
                changed.join("; "),
                game.gold
            ));
            last = parts.into_iter().map(|p| p.state).collect();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Partida gravada inventada (formato de `--gravar`, sem nomes): Lulu azul, Jinx vermelha; o
    /// inibidor vermelho do meio cai aos 21:40 e volta 5 min depois; uma linha cortada no meio.
    const RECORDED: &str = include_str!("../fixtures/partida-inventada.jsonl");

    #[test]
    fn recorded_game_replays_what_the_overlay_would_draw() {
        assert!(!RECORDED.contains("riotId") && !RECORDED.contains("summonerName"));
        let lines = |alias: Option<&str>, text: &str| {
            let me = Me {
                alias: alias.map(String::from),
                ..Default::default()
            };
            replay_lines(text, &me, None)
        };
        let out = lines(Some("Lulu"), RECORDED);
        println!("{}", out.join("\n"));
        assert!(out[0].starts_with("minimapa em 1920×1080"));
        assert_eq!(out[1], "mapa 11");
        // A primeira linha traz o quadro todo; as outras, só o que mudou.
        assert!(
            out[2].starts_with("[00:05] você: Lulu (Order); inibidores: nenhum;"),
            "{}",
            out[2]
        );
        assert!(out[2].contains("objetivos: canhão 01:25"), "{}", out[2]);
        // Eventos sem alvo (abate, início) não viram linha; o inibidor vira, no segundo certo.
        assert!(
            !out.iter()
                .any(|l| l.contains("ChampionKill") || l.contains("GameStart"))
        );
        let inhib = out
            .iter()
            .position(|l| l.starts_with("[21:40] InhibKilled Barracks_T2_C1"))
            .expect("queda do inibidor");
        assert!(out[inhib].ends_with("inibidor vermelho do meio"));
        // O timer aparece (inimigo, do lado vermelho) e some quando o inibidor volta.
        assert!(
            out[inhib + 1].starts_with("[21:40] inibidores: inimigo 05:00"),
            "{}",
            out[inhib + 1]
        );
        let back = out
            .iter()
            .position(|l| l.starts_with("[26:41] inibidores: nenhum"))
            .expect("inibidor de volta");
        // Sem mudança no que aparece (contagem do timer, ouro): o timer não vira linha nova.
        assert!(
            !out[inhib + 2..back]
                .iter()
                .any(|l| l.contains("inibidores")),
            "{out:?}"
        );
        // Sem o campeão (ou com outro): o overlay acha você pelas habilidades da API da partida.
        for alias in [None, Some("Ahri")] {
            assert_eq!(lines(alias, RECORDED), out, "{alias:?}");
        }
        // Linha cortada e texto que não é JSON ficam de fora, sem parar o replay.
        let only_junk = lines(None, "lixo\n{\n");
        assert_eq!(only_junk.len(), 1, "só o minimapa: {only_junk:?}");
    }

    /// Partida sintética de ~35 min (formato de `--gravar`, números inventados, sem nomes): Ahri no
    /// meio (azul) com a Lulu, contra Zed e Jinx; linhas a cada 30 s e em cada evento; tropas às
    /// 0:30, dragões (o 4º elemental e o Ancião), Barão, torre, inibidor caindo e voltando, níveis
    /// com ponto sobrando e compras ao longo do build (inclusive por componentes).
    const SYNTHETIC: &str = include_str!("../fixtures/partida-sintetica.jsonl");
    /// Ordem de habilidades da gravação sintética.
    const SKILLS: &str = "QWEQQRQEQEREEWWWRW";

    /// Os itens da gravação sintética, com a estrutura do `items.json` (preços inventados).
    fn synthetic_assets() -> Assets {
        use crate::assets::Named;
        let item = |name: &str, price, from: &[i64], cats: &[&str]| Named {
            name: name.into(),
            icon: String::new(),
            categories: cats.iter().map(|c| c.to_string()).collect(),
            price,
            from: from.to_vec(),
            special: 0,
            cooldown: 0,
        };
        let items = [
            (1056, item("Anel", 400, &[], &["SpellDamage"])),
            (2003, item("Poção", 50, &[], &["Consumable"])),
            (3340, item("Sentinela", 0, &[], &["Trinket"])),
            (1052, item("Tomo", 400, &[], &["SpellDamage"])),
            (1027, item("Safira", 300, &[], &["Mana"])),
            (1026, item("Varinha", 850, &[], &["SpellDamage"])),
            (1058, item("Bastão", 1250, &[], &["SpellDamage"])),
            (
                3802,
                item("Capítulo", 1200, &[1052, 1027], &["SpellDamage"]),
            ),
            (6655, item("Final", 3000, &[3802, 1026], &["SpellDamage"])),
            (
                3089,
                item("Chapéu", 3500, &[1026, 1058, 1026], &["SpellDamage"]),
            ),
            (1001, item("Botas", 300, &[], &["Boots"])),
            (3020, item("Sapatos", 1100, &[1001], &["Boots"])),
            (1029, item("Armadura de Pano", 300, &[], &["Armor"])),
            (1031, item("Cota", 800, &[1029], &["Armor"])),
            (
                3047,
                item("Botas de Aço", 1200, &[1001, 1029], &["Boots", "Armor"]),
            ),
            (1036, item("Espada", 350, &[], &["Damage"])),
            (3071, item("Cutelo", 3000, &[1036], &["Damage"])),
            (3031, item("Gume", 3400, &[], &["Damage", "CriticalStrike"])),
        ];
        Assets {
            items: items.into_iter().collect(),
            ..Default::default()
        }
    }

    /// Quantas vezes `part` aparece na receita de `id` (inteira, com as partes das partes).
    fn in_recipe(id: i64, part: i64, assets: &Assets) -> usize {
        assets.items.get(&id).map_or(0, |i| {
            i.from
                .iter()
                .map(|&c| usize::from(c == part) + in_recipe(c, part, assets))
                .sum()
        })
    }

    #[test]
    fn synthetic_game_keeps_the_frame_invariants() {
        assert!(!SYNTHETIC.contains("riotId") && !SYNTHETIC.contains("summonerName"));
        let assets = synthetic_assets();
        let me = Me {
            alias: Some("Ahri".into()),
            path: vec![6655, 3020, 3089],
            skills: SKILLS.into(),
            ..Default::default()
        };
        let frames = replay_frames(SYNTHETIC, &me, Some(&assets));
        assert!(frames.len() > 70, "{}", frames.len());
        // A maior espera entre ondas com canhão pelas regras do `waves.rs`: a cada 3 ondas de 30 s
        // (antes dos 14:00; depois o intervalo e o número de ondas só diminuem).
        const LONGEST_CANNON_GAP: f64 = 3.0 * 30.0;
        let mut seen: Vec<String> = Vec::new();
        let mut points = 0usize;
        let mut parts = 0usize;
        for (game, f) in &frames {
            let at = mmss(game.time);
            let you = overlay::find_me(game, Some("Ahri"), None).expect("você");
            // Nenhum timer negativo (nem zerado: o que já voltou sai da tela).
            assert!(f.inhibitors.iter().all(|t| t.seconds > 0.0), "{at}");
            assert!(f.objectives.iter().all(|o| o.seconds > 0.0), "{at}");
            for o in &f.objectives {
                seen.push(o.kind.clone());
            }
            if let Some(c) = f.objectives.iter().find(|o| o.kind == "cannon") {
                assert!(
                    c.seconds <= LONGEST_CANNON_GAP,
                    "{at}: canhão {}",
                    c.seconds
                );
            }
            // Próxima habilidade só com ponto sobrando.
            let ranks = game.abilities.expect("níveis das habilidades");
            let level = game.level.expect("nível");
            if ranks.iter().sum::<u32>() >= level {
                assert!(f.next_skill.is_none(), "{at}: {:?}", f.next_skill);
            } else {
                assert!(f.next_skill.is_some(), "{at}: ponto sobrando sem sugestão");
                seen.push("skill".into());
            }
            // O próximo item (ou a parte dele) nunca é algo que você já tem (uma parte repetida na
            // receita pode faltar mesmo com uma igual na mochila).
            let owned: Vec<i64> = you.items.iter().map(|(id, _)| *id).collect();
            if let Some(n) = &f.next_item {
                assert!(!owned.contains(&n.id), "{at}: {n:?}");
                if let Some(part) = n.part {
                    parts += 1;
                    let have = owned.iter().filter(|x| **x == part).count();
                    assert!(have < in_recipe(n.id, part, &assets), "{at}: {n:?}");
                    assert!(f64::from(n.cost) <= game.gold, "{at}: {n:?}");
                }
            }
            // Dragão e Barão: só depois de um abate e até a volta.
            let last = |name: &str| game.events.iter().rev().find(|e| e.name == name);
            let dragon = last("DragonKill").is_some_and(|d| {
                let elder = d.dragon.as_deref() == Some("Elder");
                let respawn = if elder {
                    overlay::ELDER_RESPAWN
                } else {
                    overlay::DRAGON_RESPAWN
                };
                d.time <= game.time && game.time < d.time + respawn
            });
            let shown = |kinds: &[&str]| {
                f.objectives
                    .iter()
                    .any(|o| kinds.contains(&o.kind.as_str()))
            };
            assert_eq!(shown(&["dragon", "dragonOrElder", "elder"]), dragon, "{at}");
            let baron =
                last("BaronKill").is_some_and(|b| game.time < b.time + overlay::BARON_RESPAWN);
            assert_eq!(shown(&["baron"]), baron, "{at}");
            // O gráfico ganha no máximo um ponto por linha, e os guardados ficam a 10 s ou mais.
            let g = f.graph.as_ref().expect("gráfico");
            assert!(g.points.len() <= points + 1, "{at}");
            points = g.points.len();
            let kept = &g.points[..g.points.len() - 1];
            assert!(kept.windows(2).all(|w| w[1].0 - w[0].0 >= 10.0), "{at}");
        }
        // A gravação passa por tudo o que as contas cobrem.
        for kind in [
            "dragon",
            "dragonOrElder",
            "elder",
            "baron",
            "grubs",
            "herald",
            "cannon",
            "skill",
        ] {
            assert!(seen.iter().any(|k| k == kind), "{kind} nunca apareceu");
        }
        assert!(parts > 0, "nenhuma parte sugerida");
        assert!(frames.iter().any(|(_, f)| !f.inhibitors.is_empty()));
        assert!(frames.iter().any(|(_, f)| !f.counters.is_empty()));
        // O `--replay` mostra o mesmo quadro, só com o que mudou.
        let out = replay_lines(SYNTHETIC, &me, Some(&assets));
        println!("{}", out.join("\n"));
        assert!(out.iter().any(|l| l.contains("DragonKill Elder")));
        assert!(
            out.iter()
                .any(|l| l.contains("próximo item: Capítulo para Final"))
        );
    }

    #[test]
    fn recorded_lines_replay_without_names() {
        // Linha no formato gravado (já limpa): eventos como lista, sem `Events`.
        let raw = json!({
            "gameData": {"gameTime": 1400.0, "mapNumber": 11},
            "activePlayer": {"currentGold": 500.0, "riotId": "Fulano#BR1"},
            "allPlayers": [{"rawChampionName": "game_character_displayname_Lulu",
                            "team": "ORDER", "riotId": "Fulano#BR1", "items": []}],
            "events": {"Events": [{"EventID": 1, "EventName": "InhibKilled", "EventTime": 1300.0,
                                   "InhibKilled": "Barracks_T2_C1", "KillerName": "Fulano"}]}
        });
        let line = live::sanitize(raw);
        let text = line.to_string();
        assert!(!text.contains("Fulano"));
        let g = live::parse_clean(&line).unwrap();
        assert_eq!(g.events[0].target.as_deref(), Some("Barracks_T2_C1"));
        assert_eq!(g.players[0].alias, "Lulu");
        assert_eq!(
            describe_barracks("Barracks_T2_C1"),
            "inibidor vermelho do meio"
        );
        assert!(describe_barracks("Barracks_T200_C1").starts_with("formato desconhecido"));
        assert_eq!(
            describe_barracks("Inhib_TChaos_L1_P1_1931666598_0"),
            "inibidor vermelho do meio"
        );
        let mm = hud::minimap(1920.0, 1080.0, &HudConfig::default());
        assert_eq!(overlay::inhib_timers(&g, Team::Order, &mm).len(), 1);
    }
}
