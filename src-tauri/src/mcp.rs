//! Servidor MCP (Model Context Protocol) da partida ao vivo: `lobby-companion --mcp`, por stdio,
//! para o agente de IA do próprio jogador (Claude Desktop, Claude Code…) dar dicas de macro
//! durante a partida. Pedido do usuário em 2026-12-16.
//!
//! - Só a API da partida (`live::fetch`, só GET em `127.0.0.1:2999`), sempre passada pelo
//!   `live::sanitize`: nenhum nome, Riot ID ou PUUID sai daqui. Nada do cliente (LCU), nada
//!   escrito em lugar nenhum; o único arquivo lido é a cópia dos dados do cliente (`assets.json`,
//!   nomes e preços de itens e campeões).
//! - Só o que o jogador já vê na tela ou no placar, como o overlay: nada de recarga de feitiço ou
//!   ultimate inimigo, nada de nota, elo estimado ou MMR.
//! - Riot: "Products should not remove game decisions, but may highlight decisions that are
//!   important and give multiple choices" e "Apps that dictate player decisions" (não aprovado).
//!   Por isso o prompt e as instruções pedem ao agente que destaque a decisão e dê 2 ou 3 opções,
//!   nunca uma ordem.
//! - O stdout é o canal do protocolo (JSON-RPC 2.0, uma mensagem por linha): nada de `println!`.
//!
//! O servidor não manda nada sozinho (o MCP só responde). Para chamar o agente nos momentos
//! importantes, a ferramenta `wait_for_moment` segura a resposta até o próximo momento (fixo,
//! pelo relógio do jogo, ou um acontecimento como dragão, Barão, torre e inibidor) ou até o tempo
//! pedido acabar; o prompt `macro_coach` diz ao agente para chamá-la em laço.

use crate::assets::Assets;
use crate::live::{self, Game, Player, Team};
use crate::overlay::{BARON_RESPAWN, DRAGON_RESPAWN, ELDER_RESPAWN, find_me, parse_barracks};
use crate::{shop, waves};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

/// Versão do protocolo quando o cliente pede uma que não conhecemos.
const PROTOCOL: &str = "2025-06-18";
const SUPPORTED: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
/// Um momento que já passou há mais que isso não é avisado (app aberto no meio da partida).
const GRACE: f64 = 45.0;
/// Entre uma leitura da API e outra, esperando um momento.
const POLL: Duration = Duration::from_secs(2);
/// Espera padrão e máxima do `wait_for_moment` (clientes cortam chamadas longas).
const WAIT_DEFAULT: u64 = 50;
const WAIT_MAX: u64 = 600;
/// Inibidor volta em 5 min (o mesmo do overlay).
const INHIB_RESPAWN: f64 = 300.0;
/// Avisa a volta do dragão e do Barão neste tanto antes.
const RESPAWN_LEAD: f64 = 60.0;
/// Primeiro dragão (o jogo mostra) e primeiro Barão (patch 26.1, sem o Atakhan; **não conferido
/// numa partida**).
const FIRST_DRAGON: f64 = 300.0;
const FIRST_BARON: f64 = 1200.0;
/// As placas das torres caem aos 14:00.
const PLATES_FALL: f64 = 840.0;

const INSTRUCTIONS: &str = "Live data from the player's own League of Legends match (only what the \
player can already see in game; no player names). Use it to help the player with macro decisions. \
Riot's policy: products must not dictate or remove game decisions, but may highlight important \
decisions and offer multiple choices. So never give a single order: name the decision this moment \
raises and give 2-3 options with their trade-offs, in at most 3 short lines. The prompt \
`macro_coach` runs the whole loop with `wait_for_moment`.";

const COACH_PROMPT: &str = "Coach me on macro during my live League of Legends match, using the \
lobby-companion tools. Repeat until the match ends: call `wait_for_moment`. When it returns \
moments, reply in {language} in at most 3 short lines: the decision this moment puts in front of \
me and 2-3 options with their trade-offs, based only on the `state` it returned (gold, items, \
levels, objectives, structures). Never a single order, never information the game does not show \
me. If it times out, call it again without writing anything. If `inGame` is false for 5 calls in \
a row, stop and tell me.";

/// Momento fixo pelo relógio do jogo.
#[derive(Debug, Clone, PartialEq)]
pub struct Fixed {
    pub at: f64,
    pub key: String,
    pub about: String,
}

/// Momentos fixos do Summoner's Rift (regras do patch 26.1, as mesmas de `waves.rs`).
pub fn default_schedule() -> Vec<Fixed> {
    let f = |at: f64, key: &str, about: String| Fixed {
        at,
        key: key.into(),
        about,
    };
    vec![
        f(
            90.0,
            "first_cannon_wave",
            "The first cannon wave spawns: lane priority, level 2-3 trades and the first back."
                .into(),
        ),
        f(
            195.0,
            "first_clear",
            "Junglers are finishing their first clear: scuttle, first gank or invade; laners \
             watch for the enemy jungler."
                .into(),
        ),
        f(
            FIRST_DRAGON - 60.0,
            "dragon_soon",
            format!(
                "The first dragon spawns at {}: mid and bot priority, vision near the pit, back \
                 timings.",
                clock(FIRST_DRAGON)
            ),
        ),
        f(
            waves::GRUBS_SPAWN - 60.0,
            "grubs_soon",
            format!(
                "Void Grubs spawn at {}: top-side priority against dragon or a lane.",
                clock(waves::GRUBS_SPAWN)
            ),
        ),
        f(
            PLATES_FALL - 60.0,
            "plates_end_soon",
            format!(
                "Turret plating falls at {}: last chance for plate gold.",
                clock(PLATES_FALL)
            ),
        ),
        f(
            PLATES_FALL,
            "mid_game",
            format!(
                "Plating is gone and waves come faster; the Rift Herald spawns at {}: rotations \
                 and objective trades.",
                clock(waves::HERALD_SPAWN)
            ),
        ),
        f(
            FIRST_BARON - 60.0,
            "baron_soon",
            format!(
                "Baron Nashor spawns at {}: vision, side waves and grouping.",
                clock(FIRST_BARON)
            ),
        ),
        f(
            1500.0,
            "late_game",
            "Every wave now has a cannon and death timers are long: side lanes, picks and \
             objective setups."
                .into(),
        ),
        f(
            1800.0,
            "very_late",
            "Very long death timers: one fight can decide Elder, Baron or the game.".into(),
        ),
    ]
}

/// `--momentos 1:30,4:00,20`: "m:ss" ou minutos inteiros. Valor inválido = `None` (fica o padrão).
pub fn parse_schedule(text: &str) -> Option<Vec<Fixed>> {
    let mut out: Vec<Fixed> = text
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let at = match s.split_once(':') {
                Some((m, sec)) => {
                    let sec: u32 = sec.parse().ok().filter(|x| *x < 60)?;
                    m.parse::<u32>().ok()? * 60 + sec
                }
                None => s.parse::<u32>().ok()? * 60,
            };
            Some(Fixed {
                at: f64::from(at),
                key: format!("custom_{at}"),
                about: "A moment the player chose: look at the whole map and the next objective."
                    .into(),
            })
        })
        .collect::<Option<_>>()?;
    if out.is_empty() {
        return None;
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    out.dedup_by(|a, b| a.key == b.key);
    Some(out)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// "m:ss".
fn clock(sec: f64) -> String {
    let s = sec.max(0.0).round() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Moment {
    pub key: String,
    pub at: f64,
    pub about: String,
}

impl Moment {
    fn to_json(&self) -> Value {
        json!({ "at": clock(self.at), "moment": self.key, "about": self.about })
    }
}

fn side(team: Team, mine: Team) -> &'static str {
    if team == mine { "ally" } else { "enemy" }
}

fn lane_of(code: &str) -> Option<&'static str> {
    Some(match code {
        "L0" => "bot",
        "L1" => "mid",
        "L2" => "top",
        _ => return None,
    })
}

/// Torre do evento `TurretKilled` ("Turret_TChaos_L1_P3_<id>_0") → (time dono, rota, nível).
fn parse_turret(s: &str) -> Option<(Team, &'static str, &'static str)> {
    let mut parts = s.strip_prefix("Turret_T")?.split('_');
    let team = match parts.next()? {
        "Order" => Team::Order,
        "Chaos" => Team::Chaos,
        _ => return None,
    };
    let lane = parts.next()?;
    let tier = match parts.next()? {
        "P3" => "outer",
        "P2" => "inner",
        "P1" => "inhibitor",
        "P4" | "P5" => return Some((team, "base", "nexus")),
        _ => return None,
    };
    Some((team, lane_of(lane)?, tier))
}

fn inhib_lane(lane: char) -> &'static str {
    match lane {
        'L' => "top",
        'C' => "mid",
        _ => "bot",
    }
}

/// Acontecimento da partida que vale um momento (o jogo anuncia todos para os dois times).
fn event_moment(e: &live::Event, mine: Team) -> Option<(String, String)> {
    let about = match e.name.as_str() {
        "DragonKill" => {
            let kind = e.dragon.as_deref().unwrap_or("?");
            if kind == "Elder" {
                format!(
                    "Elder Dragon taken; the next one in {}.",
                    clock(ELDER_RESPAWN)
                )
            } else {
                format!(
                    "{kind} dragon taken; the next dragon in {}.",
                    clock(DRAGON_RESPAWN)
                )
            }
        }
        "BaronKill" => format!(
            "Baron Nashor taken; it comes back in {}.",
            clock(BARON_RESPAWN)
        ),
        "HeraldKill" => "Rift Herald taken.".into(),
        "InhibKilled" => {
            let (team, lane) = parse_barracks(e.target.as_deref()?)?;
            format!(
                "The {} {} inhibitor fell (back in {}).",
                side(team, mine),
                inhib_lane(lane),
                clock(INHIB_RESPAWN)
            )
        }
        "TurretKilled" => {
            let (team, lane, tier) = parse_turret(e.target.as_deref()?)?;
            if tier == "nexus" {
                return None;
            }
            format!("The {} {lane} {tier} turret fell.", side(team, mine))
        }
        "Ace" => {
            let acing = match e.target.as_deref() {
                Some("ORDER") => Team::Order,
                Some("CHAOS") => Team::Chaos,
                _ => return None,
            };
            if acing == mine {
                "Your team aced the enemy team.".into()
            } else {
                "The enemy team aced your team.".into()
            }
        }
        _ => return None,
    };
    let key = format!("{}@{:.0}", e.name, e.time);
    Some((key, about))
}

/// Momentos já avisados e o relógio da última leitura (relógio que volta = partida nova).
#[derive(Debug, Default)]
pub struct Moments {
    schedule: Vec<Fixed>,
    /// `true` = a lista é do jogador: vale em qualquer mapa.
    custom: bool,
    seen: HashSet<String>,
    last_time: Option<f64>,
}

impl Moments {
    pub fn new(schedule: Option<Vec<Fixed>>) -> Self {
        Self {
            custom: schedule.is_some(),
            schedule: schedule.unwrap_or_else(default_schedule),
            ..Self::default()
        }
    }

    fn fixed(&self, game: &Game) -> &[Fixed] {
        if self.custom || game.is_rift() {
            &self.schedule
        } else {
            &[]
        }
    }

    /// Todos os momentos da partida até agora: (chave, quando, o quê).
    fn candidates(&self, game: &Game, mine: Team) -> Vec<Moment> {
        let mut out: Vec<Moment> = self
            .fixed(game)
            .iter()
            .map(|f| Moment {
                key: f.key.clone(),
                at: f.at,
                about: f.about.clone(),
            })
            .collect();
        for e in &game.events {
            if let Some((key, about)) = event_moment(e, mine) {
                out.push(Moment {
                    key,
                    at: e.time,
                    about,
                });
            }
        }
        for (kind, label, back) in respawns(game) {
            out.push(Moment {
                key: format!("respawn_{kind}@{back:.0}"),
                at: back - RESPAWN_LEAD,
                about: format!("{} comes back at {}.", capitalize(label), clock(back)),
            });
        }
        out.sort_by(|a, b| a.at.total_cmp(&b.at));
        out
    }

    /// Momentos que chegaram desde a última vez. Os que passaram há mais de `GRACE` são marcados
    /// como vistos sem aviso.
    pub fn due(&mut self, game: &Game, mine: Team) -> Vec<Moment> {
        if self.last_time.is_some_and(|t| game.time + 5.0 < t) {
            self.seen.clear();
        }
        self.last_time = Some(game.time);
        let mut out = Vec::new();
        for m in self.candidates(game, mine) {
            if m.at > game.time || !self.seen.insert(m.key.clone()) {
                continue;
            }
            if game.time - m.at <= GRACE {
                out.push(m);
            }
        }
        out
    }

    /// Próximo momento fixo: (chave, segundos até ele).
    fn next_fixed(&self, game: &Game) -> Option<(&str, f64)> {
        self.fixed(game)
            .iter()
            .find(|f| f.at > game.time)
            .map(|f| (f.key.as_str(), f.at - game.time))
    }
}

/// Volta do dragão e do Barão depois do último abate de cada: (o quê, quando volta). Como o
/// overlay: sem saber quem matou, com 4 a 6 dragões no total pode ser dragão ou Ancião.
fn respawns(game: &Game) -> Vec<(&'static str, &'static str, f64)> {
    let mut out = Vec::new();
    let dragons: Vec<&live::Event> = game
        .events
        .iter()
        .filter(|e| e.name == "DragonKill")
        .collect();
    if let Some(last) = dragons.last() {
        let elder = |e: &live::Event| e.dragon.as_deref() == Some("Elder");
        let elemental = dragons.iter().filter(|e| !elder(e)).count();
        let (kind, label, respawn) = if elder(last) || elemental >= 7 {
            ("elder", "the Elder Dragon", ELDER_RESPAWN)
        } else if elemental >= 4 {
            (
                "dragon_or_elder",
                "the dragon (or the Elder, if a team has the soul)",
                DRAGON_RESPAWN,
            )
        } else {
            ("dragon", "the dragon", DRAGON_RESPAWN)
        };
        out.push((kind, label, last.time + respawn));
    }
    if let Some(last) = game.events.iter().rev().find(|e| e.name == "BaronKill") {
        out.push(("baron", "Baron Nashor", last.time + BARON_RESPAWN));
    }
    out
}

/// Tempo de volta de cada jogador, na ordem de `game.players` (`parse_clean` pula quem não tem
/// time ORDER/CHAOS: aqui também).
fn respawn_timers(clean: &Value) -> Vec<f64> {
    clean["allPlayers"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .filter(|p| matches!(p["team"].as_str(), Some("ORDER" | "CHAOS")))
        .map(|p| p["respawnTimer"].as_f64().unwrap_or(0.0))
        .collect()
}

fn position(p: &Player) -> Value {
    match p.position.as_str() {
        "TOP" => "top",
        "JUNGLE" => "jungle",
        "MIDDLE" => "mid",
        "BOTTOM" => "bot",
        "UTILITY" => "support",
        _ => return Value::Null,
    }
    .into()
}

fn champion_name(p: &Player, assets: &Assets) -> String {
    assets
        .champions
        .values()
        .find(|c| c.alias.eq_ignore_ascii_case(&p.alias))
        .map_or_else(|| p.alias.clone(), |c| c.name.clone())
}

fn player_json(p: &Player, respawn: f64, assets: &Assets) -> Value {
    let mut v = json!({
        "champion": champion_name(p, assets),
        "position": position(p),
        "level": p.level,
        "kda": format!("{}/{}/{}", p.kills, p.deaths, p.assists),
        "cs": p.cs,
        "items": p.items.iter().map(|(id, _)| assets.item_name(*id)).collect::<Vec<_>>(),
        "dead": p.dead,
    });
    if !assets.items.is_empty() {
        v["itemGold"] = shop::items_value(&p.items, assets).into();
    }
    if p.dead && respawn > 0.0 {
        v["respawnIn"] = clock(respawn).into();
    }
    v
}

/// Tudo que o agente recebe da partida (sem nomes; só o que o jogo mostra ao jogador).
pub fn snapshot(game: &Game, clean: &Value, assets: &Assets, moments: &Moments) -> Value {
    let me = find_me(game, None, None);
    let mine = me.map_or(Team::Order, |p| p.team);
    let respawn = respawn_timers(clean);
    let respawn_of = |i: usize| respawn.get(i).copied().unwrap_or(0.0);
    let is_me = |p: &Player| me.is_some_and(|m| std::ptr::eq(m, p));
    let team_json = |ally: bool| -> Vec<Value> {
        game.players
            .iter()
            .enumerate()
            .filter(|(_, p)| (p.team == mine) == ally && !is_me(p))
            .map(|(i, p)| player_json(p, respawn_of(i), assets))
            .collect()
    };
    let total = |ally: bool| {
        let ps = game.players.iter().filter(|p| (p.team == mine) == ally);
        let mut t = json!({
            "kills": ps.clone().map(|p| p.kills).sum::<u32>(),
            "dead": ps.clone().filter(|p| p.dead).count(),
        });
        if !assets.items.is_empty() {
            t["itemGold"] = ps
                .map(|p| shop::items_value(&p.items, assets))
                .sum::<u32>()
                .into();
        }
        t
    };
    let you = me.map(|p| {
        let i = game
            .players
            .iter()
            .position(|q| std::ptr::eq(q, p))
            .unwrap_or(0);
        let mut v = player_json(p, respawn_of(i), assets);
        v["gold"] = (game.gold.floor() as i64).into();
        if game.time >= 60.0 {
            v["csPerMin"] = ((f64::from(p.cs) / (game.time / 60.0) * 10.0).round() / 10.0).into();
        }
        v
    });
    let mut state = json!({
        "inGame": true,
        "clock": clock(game.time),
        "map": match game.map {
            crate::game::RIFT_MAP => "Summoner's Rift".to_string(),
            crate::game::ARAM_MAP => "Howling Abyss".to_string(),
            m => format!("map {m}"),
        },
        "mode": game.mode,
        "you": you,
        "allies": team_json(true),
        "enemies": team_json(false),
        "teams": { "allies": total(true), "enemies": total(false) },
        "objectives": objectives(game, mine),
    });
    if me.is_none() {
        state["note"] = "Your champion was not found in the match; allies = blue side.".into();
    }
    if let Some((key, left)) = moments.next_fixed(game) {
        state["nextMoment"] = json!({ "moment": key, "in": clock(left) });
    }
    state
}

/// Objetivos e estruturas (tudo anunciado pelo jogo aos dois times).
fn objectives(game: &Game, mine: Team) -> Value {
    let count = |name: &str| game.events.iter().filter(|e| e.name == name).count();
    let mut timers = Vec::new();
    if game.is_rift() {
        let mut first = |name: &str, event: &str, at: f64| {
            if game.time < at && count(event) == 0 {
                timers.push(json!({ "what": name, "spawnsIn": clock(at - game.time) }));
            }
        };
        first("dragon", "DragonKill", FIRST_DRAGON);
        first("Void Grubs", "HordeKill", waves::GRUBS_SPAWN);
        first("Rift Herald", "HeraldKill", waves::HERALD_SPAWN);
        first("Baron Nashor", "BaronKill", FIRST_BARON);
        for (_, label, back) in respawns(game) {
            if back > game.time {
                timers.push(json!({ "what": label, "spawnsIn": clock(back - game.time) }));
            }
        }
        if game.is_rift_classic()
            && let Some((secs, _)) = waves::next_cannon(game.time, waves::first_wave(game))
        {
            timers.push(json!({ "what": "cannon wave", "spawnsIn": clock(secs) }));
        }
    }
    let mut towers_lost = (Vec::new(), Vec::new());
    let mut inhibs: Vec<((Team, char), f64)> = Vec::new();
    for e in &game.events {
        match e.name.as_str() {
            "TurretKilled" => {
                if let Some((team, lane, tier)) = e.target.as_deref().and_then(parse_turret) {
                    let list = if team == mine {
                        &mut towers_lost.0
                    } else {
                        &mut towers_lost.1
                    };
                    list.push(format!("{lane} {tier}"));
                }
            }
            "InhibKilled" => {
                if let Some(key) = e.target.as_deref().and_then(parse_barracks) {
                    inhibs.retain(|(k, _)| *k != key);
                    inhibs.push((key, e.time));
                }
            }
            "InhibRespawned" => {
                if let Some(key) = e.target.as_deref().and_then(parse_barracks) {
                    inhibs.retain(|(k, t)| *k != key || *t > e.time);
                }
            }
            _ => {}
        }
    }
    let inhibitors_down: Vec<Value> = inhibs
        .into_iter()
        .filter_map(|((team, lane), killed)| {
            let left = killed + INHIB_RESPAWN - game.time;
            (left > 0.0).then(|| {
                json!({
                    "side": side(team, mine),
                    "lane": inhib_lane(lane),
                    "backIn": clock(left),
                })
            })
        })
        .collect();
    json!({
        "dragonsTaken": count("DragonKill"),
        "baronsTaken": count("BaronKill"),
        "timers": timers,
        "allyTowersLost": towers_lost.0,
        "enemyTowersLost": towers_lost.1,
        "inhibitorsDown": inhibitors_down,
    })
}

/// De onde vem a partida: a API do jogo, ou linhas gravadas nos testes.
enum Source {
    Live(Option<reqwest::Client>),
    /// Linhas já sem nomes (o formato do `--gravar`).
    #[cfg(test)]
    Lines(std::collections::VecDeque<Value>),
}

pub struct Server {
    source: Source,
    assets: Assets,
    moments: Moments,
    poll: Duration,
}

fn reply(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn text_result(v: &Value, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": v.to_string() }],
        "isError": is_error,
    })
}

fn tools() -> Value {
    json!([
        {
            "name": "game_state",
            "title": "Live match state",
            "description": "The player's live League of Legends match right now, without player \
                names: clock, your champion, gold, items, KDA and CS, allies and enemies (champion, \
                level, items, item gold, dead or alive), objectives and timers, structures lost. \
                inGame=false outside a match.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        },
        {
            "name": "wait_for_moment",
            "title": "Wait for the next important moment",
            "description": "Waits until the next important moment of the live match (fixed game \
                times such as dragon or Baron about to spawn, plates falling, or events such as \
                an objective taken, a turret or inhibitor down, an ace) and returns the moments \
                with the match state. Returns timedOut=true if nothing happened in \
                timeout_seconds: call it again. Each moment is returned only once.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "timeout_seconds": {
                        "type": "integer",
                        "minimum": 0,
                        "maximum": WAIT_MAX,
                        "default": WAIT_DEFAULT,
                        "description": "How long to wait at most."
                    }
                },
                "additionalProperties": false
            },
            "annotations": { "readOnlyHint": true, "openWorldHint": false },
        }
    ])
}

fn prompts() -> Value {
    json!([{
        "name": "macro_coach",
        "title": "Macro coach for the live match",
        "description": "Loops on wait_for_moment and, at each important moment, highlights the \
            decision and gives 2-3 options.",
        "arguments": [{
            "name": "language",
            "description": "Language of the tips (default: the language of the conversation).",
            "required": false
        }]
    }])
}

impl Server {
    pub fn new(schedule: Option<Vec<Fixed>>, assets: Assets) -> Self {
        Self {
            source: Source::Live(live::client()),
            assets,
            moments: Moments::new(schedule),
            poll: POLL,
        }
    }

    /// A partida agora, já sem nomes (`None` fora dela ou na tela de carregamento).
    async fn read(&mut self) -> Option<(Game, Value)> {
        let clean = match &mut self.source {
            Source::Live(http) => {
                let raw = live::fetch(http.as_ref()?).await?;
                live::sanitize(raw)
            }
            #[cfg(test)]
            Source::Lines(lines) => lines.pop_front()?,
        };
        let game = live::parse_clean(&clean)?;
        Some((game, clean))
    }

    async fn game_state(&mut self) -> Value {
        match self.read().await {
            Some((game, clean)) => snapshot(&game, &clean, &self.assets, &self.moments),
            None => json!({ "inGame": false }),
        }
    }

    async fn wait_for_moment(&mut self, timeout: Duration) -> Value {
        let deadline = Instant::now() + timeout;
        loop {
            let read = self.read().await;
            if let Some((game, clean)) = &read {
                let mine = find_me(game, None, None).map_or(Team::Order, |p| p.team);
                let due = self.moments.due(game, mine);
                if !due.is_empty() {
                    return json!({
                        "moments": due.iter().map(Moment::to_json).collect::<Vec<_>>(),
                        "state": snapshot(game, clean, &self.assets, &self.moments),
                    });
                }
            }
            if Instant::now() >= deadline {
                let mut out = json!({ "moments": [], "timedOut": true, "inGame": read.is_some() });
                if let Some((game, _)) = &read
                    && let Some((key, left)) = self.moments.next_fixed(game)
                {
                    out["nextMoment"] = json!({ "moment": key, "in": clock(left) });
                }
                return out;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            tokio::time::sleep(self.poll.min(left)).await;
        }
    }

    /// Uma mensagem JSON-RPC; `None` = notificação (sem resposta).
    pub async fn handle(&mut self, msg: Value) -> Option<Value> {
        let Some(method) = msg.get("method").and_then(Value::as_str) else {
            // Resposta do cliente a um pedido nosso (não fazemos nenhum) ou lixo.
            return msg
                .get("id")
                .filter(|_| msg.get("result").is_none() && msg.get("error").is_none())
                .map(|id| error(id.clone(), -32600, "invalid request"));
        };
        let id = msg.get("id").cloned()?;
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        Some(match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or(PROTOCOL);
                let version = SUPPORTED
                    .iter()
                    .find(|v| **v == asked)
                    .copied()
                    .unwrap_or(PROTOCOL);
                reply(
                    id,
                    json!({
                        "protocolVersion": version,
                        "capabilities": { "tools": {}, "prompts": {} },
                        "serverInfo": {
                            "name": "lobby-companion",
                            "title": "Lobby Companion (live match)",
                            "version": env!("CARGO_PKG_VERSION"),
                        },
                        "instructions": INSTRUCTIONS,
                    }),
                )
            }
            "ping" => reply(id, json!({})),
            "tools/list" => reply(id, json!({ "tools": tools() })),
            "prompts/list" => reply(id, json!({ "prompts": prompts() })),
            "prompts/get" => match params["name"].as_str() {
                Some("macro_coach") => {
                    let language = params["arguments"]["language"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("the language of this conversation");
                    reply(
                        id,
                        json!({
                            "description": "Macro coach for the live match",
                            "messages": [{
                                "role": "user",
                                "content": {
                                    "type": "text",
                                    "text": COACH_PROMPT.replace("{language}", language),
                                }
                            }]
                        }),
                    )
                }
                _ => error(id, -32602, "unknown prompt"),
            },
            "tools/call" => match params["name"].as_str() {
                Some("game_state") => reply(id, text_result(&self.game_state().await, false)),
                Some("wait_for_moment") => {
                    let secs = params["arguments"]["timeout_seconds"]
                        .as_u64()
                        .unwrap_or(WAIT_DEFAULT)
                        .min(WAIT_MAX);
                    let out = self.wait_for_moment(Duration::from_secs(secs)).await;
                    reply(id, text_result(&out, false))
                }
                _ => reply(id, text_result(&json!({ "error": "unknown tool" }), true)),
            },
            _ => error(id, -32601, "method not found"),
        })
    }
}

/// `--mcp [momentos]`: atende o agente pelo stdin/stdout até o stdin fechar.
pub fn serve(schedule: Option<Vec<Fixed>>) {
    let assets =
        Assets::load_cached(&crate::cli::app_data_dir().join("assets.json")).unwrap_or_default();
    let mut server = Server::new(schedule, assets);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let out = match serde_json::from_str::<Value>(&line) {
            Ok(msg @ Value::Object(_)) => tauri::async_runtime::block_on(server.handle(msg)),
            Ok(_) => Some(error(Value::Null, -32600, "invalid request")),
            Err(_) => Some(error(Value::Null, -32700, "parse error")),
        };
        if let Some(out) = out
            && (writeln!(stdout, "{out}").is_err() || stdout.flush().is_err())
        {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../fixtures/partida-sintetica.jsonl");

    fn lines() -> Vec<Value> {
        FIXTURE
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn server(lines: Vec<Value>) -> Server {
        Server {
            source: Source::Lines(lines.into()),
            assets: Assets::default(),
            moments: Moments::new(None),
            poll: Duration::ZERO,
        }
    }

    fn call(s: &mut Server, msg: Value) -> Option<Value> {
        tauri::async_runtime::block_on(s.handle(msg))
    }

    fn tool(s: &mut Server, name: &str, args: Value) -> Value {
        let r = call(
            s,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                   "params": {"name": name, "arguments": args}}),
        )
        .unwrap();
        serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    /// Uma partida com nomes em todo lugar que a API põe: nenhum chega ao agente.
    fn named_game() -> Value {
        json!({
            "activePlayer": {"currentGold": 1234.5, "level": 9, "riotId": "Eu#BR1",
                "summonerName": "Eu", "abilities": {"Q": {"id": "AhriQ", "abilityLevel": 3}}},
            "allPlayers": [
                {"championName": "Ahri", "rawChampionName": "game_character_displayname_Ahri",
                 "team": "ORDER", "position": "MIDDLE", "level": 9, "isDead": false,
                 "riotId": "Eu#BR1", "riotIdGameName": "Eu", "summonerName": "Eu",
                 "items": [{"itemID": 3020, "count": 1, "displayName": "x"}],
                 "scores": {"creepScore": 90, "kills": 2, "deaths": 1, "assists": 3}},
                {"championName": "Zed", "rawChampionName": "game_character_displayname_Zed",
                 "team": "CHAOS", "position": "MIDDLE", "level": 8, "isDead": true,
                 "respawnTimer": 12.4, "riotId": "Outro#BR1", "riotIdGameName": "Outro",
                 "summonerName": "Outro",
                 "items": [], "scores": {"creepScore": 70, "kills": 1, "deaths": 2, "assists": 0}}
            ],
            "events": {"Events": [
                {"EventID": 0, "EventName": "GameStart", "EventTime": 0.0},
                {"EventID": 1, "EventName": "ChampionKill", "EventTime": 400.0,
                 "KillerName": "Eu", "VictimName": "Outro", "Assisters": ["Outro"]},
                {"EventID": 2, "EventName": "DragonKill", "EventTime": 410.0,
                 "DragonType": "Fire", "KillerName": "Eu", "Stolen": "False"},
                {"EventID": 3, "EventName": "TurretKilled", "EventTime": 420.0,
                 "TurretKilled": "Turret_TChaos_L1_P3_123_0", "KillerName": "Eu"}
            ]},
            "gameData": {"gameMode": "CLASSIC", "gameTime": 430.0, "mapNumber": 11}
        })
    }

    /// A partida com nomes, como o `read` a entrega (passada pelo `sanitize`).
    fn named() -> Value {
        live::sanitize(named_game())
    }

    #[test]
    fn handshake_and_lists() {
        let mut s = server(vec![]);
        let init = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 0, "method": "initialize",
                   "params": {"protocolVersion": "2025-03-26", "capabilities": {},
                              "clientInfo": {"name": "t", "version": "1"}}}),
        )
        .unwrap();
        assert_eq!(init["id"], 0);
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert!(init["result"]["capabilities"]["tools"].is_object());
        // Versão desconhecida: a nossa.
        let init = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize",
                   "params": {"protocolVersion": "1999-01-01"}}),
        )
        .unwrap();
        assert_eq!(init["result"]["protocolVersion"], PROTOCOL);
        // Notificação: sem resposta.
        assert_eq!(
            call(
                &mut s,
                json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
            ),
            None
        );
        let tools = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        )
        .unwrap();
        let names: Vec<&str> = tools["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["game_state", "wait_for_moment"]);
        let prompt = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 3, "method": "prompts/get",
                   "params": {"name": "macro_coach", "arguments": {"language": "português"}}}),
        )
        .unwrap();
        let text = prompt["result"]["messages"][0]["content"]["text"]
            .as_str()
            .unwrap();
        assert!(text.contains("in português") && text.contains("2-3 options"));
        let unknown = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 4, "method": "resources/list"}),
        )
        .unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
    }

    #[test]
    fn outside_a_match() {
        let mut s = server(vec![]);
        assert_eq!(
            tool(&mut s, "game_state", json!({})),
            json!({"inGame": false})
        );
        let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        assert_eq!(out["timedOut"], true);
        assert_eq!(out["inGame"], false);
    }

    /// Nenhum nome, Riot ID ou PUUID chega ao agente, nem os de quem matou nos eventos.
    #[test]
    fn names_never_reach_the_agent() {
        let mut s = server(vec![named(), named()]);
        let state = tool(&mut s, "game_state", json!({})).to_string();
        let moment = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0})).to_string();
        for text in [&state, &moment] {
            for name in ["\"Eu\"", "Eu#", "Outro", "riotId", "summonerName", "Killer"] {
                assert!(!text.contains(name), "{name} em {text}");
            }
        }
        assert!(state.contains("\"champion\":\"Ahri\""));
        assert!(state.contains("\"respawnIn\":\"0:12\""), "{state}");
        assert!(
            state.contains("\"enemyTowersLost\":[\"mid outer\"]"),
            "{state}"
        );
    }

    #[test]
    fn moments_are_announced_once_and_old_ones_skipped() {
        let mut s = server(vec![named(), named()]);
        // Aberto aos 7:10: dragão (6:50), Vastilarvas (7:00) e torre (7:00) agora; 4:00 e antes
        // ficam de fora.
        let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        let keys: Vec<&str> = out["moments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["moment"].as_str().unwrap())
            .collect();
        assert_eq!(keys, ["DragonKill@410", "grubs_soon", "TurretKilled@420"]);
        assert_eq!(out["state"]["you"]["champion"], "Ahri");
        assert_eq!(out["state"]["you"]["gold"], 1234);
        assert_eq!(out["state"]["nextMoment"]["moment"], "plates_end_soon");
        // A mesma leitura de novo: nada novo.
        let again = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        assert_eq!(again["timedOut"], true);
        assert_eq!(again["inGame"], true);
    }

    /// A partida sintética inteira, lida a cada linha: cada momento sai uma vez só, na ordem, e os
    /// momentos fixos do Rift aparecem.
    #[test]
    fn synthetic_game_moments() {
        let all = lines();
        let mut s = server(all.clone());
        let mut keys: Vec<String> = Vec::new();
        for _ in 0..all.len() {
            let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
            for m in out["moments"].as_array().unwrap() {
                keys.push(m["moment"].as_str().unwrap().to_string());
            }
        }
        let unique: HashSet<&String> = keys.iter().collect();
        assert_eq!(unique.len(), keys.len(), "repetido: {keys:?}");
        for fixed in ["dragon_soon", "grubs_soon", "mid_game", "baron_soon"] {
            assert!(keys.iter().any(|k| k == fixed), "{fixed} em {keys:?}");
        }
        assert!(keys.iter().any(|k| k.starts_with("DragonKill@")));
        assert!(keys.iter().any(|k| k.starts_with("respawn_")));
    }

    #[test]
    fn new_game_starts_over() {
        let mut m = Moments::new(None);
        let mut g = live::parse(named_game()).unwrap();
        assert!(!m.due(&g, Team::Order).is_empty());
        assert!(m.due(&g, Team::Order).is_empty());
        g.time = 95.0;
        g.events.clear();
        let keys: Vec<String> = m.due(&g, Team::Order).into_iter().map(|x| x.key).collect();
        assert_eq!(keys, ["first_cannon_wave"]);
    }

    #[test]
    fn fixed_moments_only_on_the_rift_unless_chosen() {
        let mut g = live::parse(named_game()).unwrap();
        g.map = crate::game::ARAM_MAP;
        g.events.clear();
        g.time = 250.0;
        assert!(Moments::new(None).due(&g, Team::Order).is_empty());
        let mut custom = Moments::new(parse_schedule("4"));
        assert_eq!(custom.due(&g, Team::Order)[0].key, "custom_240");
    }

    #[test]
    fn schedule_from_the_command_line() {
        let s = parse_schedule("20, 1:30,4:00,1:30").unwrap();
        let at: Vec<f64> = s.iter().map(|f| f.at).collect();
        assert_eq!(at, [90.0, 240.0, 1200.0]);
        assert_eq!(parse_schedule("1:75"), None);
        assert_eq!(parse_schedule("x"), None);
        assert_eq!(parse_schedule(""), None);
        // O padrão em ordem e sem chaves repetidas.
        let d = default_schedule();
        assert!(d.windows(2).all(|w| w[0].at < w[1].at));
    }

    #[test]
    fn turrets_and_aces() {
        assert_eq!(
            parse_turret("Turret_TOrder_L2_P2_99_0"),
            Some((Team::Order, "top", "inner"))
        );
        assert_eq!(
            parse_turret("Turret_TChaos_L1_P4_1_0"),
            Some((Team::Chaos, "base", "nexus"))
        );
        assert_eq!(parse_turret("Turret_TChaos_L9_P3_1_0"), None);
        let ace = live::Event {
            name: "Ace".into(),
            time: 600.0,
            target: Some("CHAOS".into()),
            dragon: None,
        };
        let (_, about) = event_moment(&ace, Team::Order).unwrap();
        assert!(about.contains("enemy team aced"));
    }
}
