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
//! Prompt, instruções, momentos fixos e acontecimentos que chamam o agente são configuráveis
//! (pedido do usuário em 2026-12-16): `mcp.json` na pasta do app ou `--config <arquivo>`
//! (`Config`; `--mcp-config` imprime o padrão). Arquivo inválido = o padrão, com o aviso no
//! `initialize` e em cada resposta das ferramentas (o servidor não tem onde mais avisar).
//!
//! O servidor não manda nada sozinho (o MCP só responde). Para chamar o agente nos momentos
//! importantes, a ferramenta `wait_for_moment` segura a resposta até o próximo momento (fixo,
//! pelo relógio do jogo, ou um acontecimento como dragão, Barão, torre e inibidor) ou até o tempo
//! pedido acabar; o prompt `macro_coach` diz ao agente para chamá-la em laço.

use crate::assets::Assets;
use crate::live::{self, Game, Player, Team};
use crate::overlay::{BARON_RESPAWN, DRAGON_RESPAWN, ELDER_RESPAWN, find_me, parse_barracks};
use crate::{shop, waves};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::{BufRead, Write};
use std::path::Path;
use std::time::{Duration, Instant};

/// Versão do protocolo quando o cliente pede uma que não conhecemos.
const PROTOCOL: &str = "2025-06-18";
const SUPPORTED: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
/// Um momento que já passou há mais que isso não é avisado (app aberto no meio da partida).
const GRACE: u32 = 45;
/// Entre uma leitura da API e outra, esperando um momento.
const POLL: Duration = Duration::from_secs(2);
/// Espera padrão e máxima do `wait_for_moment` (clientes cortam chamadas longas).
const WAIT_DEFAULT: u32 = 50;
const WAIT_MAX: u32 = 600;
/// Inibidor volta em 5 min (o mesmo do overlay).
const INHIB_RESPAWN: f64 = 300.0;
/// Avisa a volta do dragão e do Barão neste tanto antes.
const RESPAWN_LEAD: u32 = 60;
/// Nome do arquivo de configuração na pasta do app.
pub const CONFIG_FILE: &str = "mcp.json";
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

/// Acontecimento da partida que pode chamar o agente (`events` do `mcp.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    /// Dragão abatido (`DragonKill`).
    Dragon,
    /// Barão abatido (`BaronKill`).
    Baron,
    /// Arauto abatido (`HeraldKill`).
    Herald,
    /// Inibidor caído (`InhibKilled`).
    Inhibitor,
    /// Torre caída, fora as do nexo (`TurretKilled`).
    Turret,
    /// Um time inteiro morto (`Ace`).
    Ace,
    /// `respawnLeadSeconds` antes da volta do dragão e do Barão.
    Respawn,
}

impl Trigger {
    pub const ALL: [Trigger; 7] = [
        Trigger::Dragon,
        Trigger::Baron,
        Trigger::Herald,
        Trigger::Inhibitor,
        Trigger::Turret,
        Trigger::Ace,
        Trigger::Respawn,
    ];

    fn of_event(name: &str) -> Option<Self> {
        Some(match name {
            "DragonKill" => Trigger::Dragon,
            "BaronKill" => Trigger::Baron,
            "HeraldKill" => Trigger::Herald,
            "InhibKilled" => Trigger::Inhibitor,
            "TurretKilled" => Trigger::Turret,
            "Ace" => Trigger::Ace,
            _ => return None,
        })
    }
}

/// Momento fixo no `mcp.json`: quando ("m:ss" ou minutos) e o que dizer ao agente.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MomentConfig {
    /// Nome do momento para o agente (sem ele, "at_<m:ss>").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub at: String,
    pub about: String,
}

/// O `mcp.json`. Campo ausente = o padrão; campo desconhecido = erro (para o erro de digitação
/// não passar calado).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, deny_unknown_fields)]
pub struct Config {
    /// Texto do prompt `macro_coach`; `{language}` vira o idioma pedido.
    pub prompt: String,
    /// Instruções ao agente, mandadas no `initialize`.
    pub instructions: String,
    /// Momentos fixos pelo relógio do jogo (vazio = nenhum).
    pub moments: Vec<MomentConfig>,
    /// Momentos fixos em qualquer mapa (padrão: só no Summoner's Rift, para onde foram feitos).
    pub any_map: bool,
    /// Acontecimentos que chamam o agente (vazio = nenhum).
    pub events: Vec<Trigger>,
    /// Quanto antes da volta do dragão e do Barão avisar (`respawn`).
    pub respawn_lead_seconds: u32,
    /// Momento que passou há mais que isso não é avisado.
    pub grace_seconds: u32,
    /// Espera do `wait_for_moment` quando o agente não diz (máximo 600).
    pub wait_seconds: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            prompt: COACH_PROMPT.into(),
            instructions: INSTRUCTIONS.into(),
            moments: default_moments(),
            any_map: false,
            events: Trigger::ALL.to_vec(),
            respawn_lead_seconds: RESPAWN_LEAD,
            grace_seconds: GRACE,
            wait_seconds: WAIT_DEFAULT,
        }
    }
}

/// Momentos fixos do Summoner's Rift (regras do patch 26.1, as mesmas de `waves.rs`).
fn default_moments() -> Vec<MomentConfig> {
    [
        (
            90.0,
            "first_cannon_wave",
            "The first cannon wave spawns: lane priority, level 2-3 trades and the first back."
                .to_string(),
        ),
        (
            195.0,
            "first_clear",
            "Junglers are finishing their first clear: scuttle, first gank or invade; laners \
             watch for the enemy jungler."
                .to_string(),
        ),
        (
            FIRST_DRAGON - 60.0,
            "dragon_soon",
            format!(
                "The first dragon spawns at {}: mid and bot priority, vision near the pit, back \
                 timings.",
                clock(FIRST_DRAGON)
            ),
        ),
        (
            waves::GRUBS_SPAWN - 60.0,
            "grubs_soon",
            format!(
                "Void Grubs spawn at {}: top-side priority against dragon or a lane.",
                clock(waves::GRUBS_SPAWN)
            ),
        ),
        (
            PLATES_FALL - 60.0,
            "plates_end_soon",
            format!(
                "Turret plating falls at {}: last chance for plate gold.",
                clock(PLATES_FALL)
            ),
        ),
        (
            PLATES_FALL,
            "mid_game",
            format!(
                "Plating is gone and waves come faster; the Rift Herald spawns at {}: rotations \
                 and objective trades.",
                clock(waves::HERALD_SPAWN)
            ),
        ),
        (
            FIRST_BARON - 60.0,
            "baron_soon",
            format!(
                "Baron Nashor spawns at {}: vision, side waves and grouping.",
                clock(FIRST_BARON)
            ),
        ),
        (
            1500.0,
            "late_game",
            "Every wave now has a cannon and death timers are long: side lanes, picks and \
             objective setups."
                .to_string(),
        ),
        (
            1800.0,
            "very_late",
            "Very long death timers: one fight can decide Elder, Baron or the game.".to_string(),
        ),
    ]
    .into_iter()
    .map(|(at, id, about): (f64, &str, String)| MomentConfig {
        id: Some(id.into()),
        at: clock(at),
        about,
    })
    .collect()
}

/// Momento fixo já lido.
#[derive(Debug, Clone, PartialEq)]
pub struct Fixed {
    pub at: f64,
    pub key: String,
    pub about: String,
}

/// A configuração conferida, como o servidor usa.
#[derive(Debug, Clone)]
pub struct Settings {
    prompt: String,
    instructions: String,
    schedule: Vec<Fixed>,
    any_map: bool,
    triggers: HashSet<Trigger>,
    respawn_lead: f64,
    grace: f64,
    wait: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Config::default().resolve().expect("o padrão é válido")
    }
}

impl Config {
    /// Confere e converte; o erro diz o campo, em inglês (vai para o agente).
    pub fn resolve(&self) -> Result<Settings, String> {
        if self.prompt.trim().is_empty() {
            return Err("prompt is empty".into());
        }
        if self.instructions.trim().is_empty() {
            return Err("instructions is empty".into());
        }
        if self.wait_seconds > WAIT_MAX {
            return Err(format!("waitSeconds is above {WAIT_MAX}"));
        }
        let mut schedule: Vec<Fixed> = Vec::new();
        for m in &self.moments {
            let at = parse_at(&m.at)
                .ok_or_else(|| format!("moment at \"{}\": use m:ss or whole minutes", m.at))?;
            let key =
                m.id.clone()
                    .filter(|id| !id.trim().is_empty())
                    .unwrap_or_else(|| format!("at_{}", clock(at)));
            if schedule.iter().any(|f| f.key == key) {
                return Err(format!("moment \"{key}\" is repeated"));
            }
            schedule.push(Fixed {
                at,
                key,
                about: m.about.clone(),
            });
        }
        schedule.sort_by(|a, b| a.at.total_cmp(&b.at));
        Ok(Settings {
            prompt: self.prompt.clone(),
            instructions: self.instructions.clone(),
            schedule,
            any_map: self.any_map,
            triggers: self.events.iter().copied().collect(),
            respawn_lead: f64::from(self.respawn_lead_seconds),
            grace: f64::from(self.grace_seconds),
            wait: self.wait_seconds,
        })
    }
}

/// "m:ss" ou minutos inteiros → segundos.
fn parse_at(s: &str) -> Option<f64> {
    let s = s.trim();
    let at = match s.split_once(':') {
        Some((m, sec)) => {
            let sec: u32 = sec.parse().ok().filter(|x| *x < 60)?;
            m.parse::<u32>().ok()?.checked_mul(60)? + sec
        }
        None => s.parse::<u32>().ok()?.checked_mul(60)?,
    };
    Some(f64::from(at))
}

/// `--momentos 1:30,4:00,20`: troca os momentos fixos (e vale em qualquer mapa). Valor inválido
/// = `None`.
pub fn parse_schedule(text: &str) -> Option<Vec<MomentConfig>> {
    let mut at: Vec<f64> = text
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_at)
        .collect::<Option<_>>()?;
    if at.is_empty() {
        return None;
    }
    at.sort_by(f64::total_cmp);
    at.dedup();
    Some(
        at.into_iter()
            .map(|at| MomentConfig {
                id: None,
                at: clock(at),
                about: "A moment the player chose: look at the whole map and the next objective."
                    .into(),
            })
            .collect(),
    )
}

/// A configuração pelo texto do `mcp.json` (`None` = sem arquivo) e o `--momentos`. Erro = o
/// padrão no que falhou, e o aviso para o agente.
pub fn settings_from(file: Option<&str>, moments: Option<&str>) -> (Settings, Option<String>) {
    let mut warnings = Vec::new();
    let mut config = match file.map(serde_json::from_str::<Config>) {
        None => Config::default(),
        Some(Ok(c)) => c,
        Some(Err(e)) => {
            warnings.push(format!(
                "{CONFIG_FILE} could not be read ({e}): using the defaults."
            ));
            Config::default()
        }
    };
    if let Some(text) = moments {
        match parse_schedule(text) {
            Some(list) => {
                config.moments = list;
                config.any_map = true;
            }
            None => warnings.push(format!(
                "--momentos \"{text}\" ignored: use m:ss or whole minutes, separated by commas."
            )),
        }
    }
    let settings = config.resolve().unwrap_or_else(|e| {
        warnings.push(format!("{CONFIG_FILE}: {e}: using the defaults."));
        Settings::default()
    });
    (settings, (!warnings.is_empty()).then(|| warnings.join(" ")))
}

/// O `mcp.json` padrão, para o jogador copiar e mudar (`--mcp-config`).
pub fn default_config_json() -> String {
    serde_json::to_string_pretty(&Config::default()).expect("serializável")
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
    any_map: bool,
    triggers: HashSet<Trigger>,
    respawn_lead: f64,
    grace: f64,
    seen: HashSet<String>,
    last_time: Option<f64>,
}

impl Moments {
    pub fn new(settings: &Settings) -> Self {
        Self {
            schedule: settings.schedule.clone(),
            any_map: settings.any_map,
            triggers: settings.triggers.clone(),
            respawn_lead: settings.respawn_lead,
            grace: settings.grace,
            ..Self::default()
        }
    }

    fn fixed(&self, game: &Game) -> &[Fixed] {
        if self.any_map || game.is_rift() {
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
            if !Trigger::of_event(&e.name).is_some_and(|t| self.triggers.contains(&t)) {
                continue;
            }
            if let Some((key, about)) = event_moment(e, mine) {
                out.push(Moment {
                    key,
                    at: e.time,
                    about,
                });
            }
        }
        if self.triggers.contains(&Trigger::Respawn) {
            for (kind, label, back) in respawns(game) {
                out.push(Moment {
                    key: format!("respawn_{kind}@{back:.0}"),
                    at: back - self.respawn_lead,
                    about: format!("{} comes back at {}.", capitalize(label), clock(back)),
                });
            }
        }
        out.sort_by(|a, b| a.at.total_cmp(&b.at));
        out
    }

    /// Momentos que chegaram desde a última vez. Os que passaram há mais de `grace` são marcados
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
            if game.time - m.at <= self.grace {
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
    settings: Settings,
    /// Problema na configuração (vai no `initialize` e em cada resposta das ferramentas).
    warning: Option<String>,
    moments: Moments,
    poll: Duration,
}

fn reply(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn text_result(v: &Value, is_error: bool, warning: Option<&str>) -> Value {
    let mut v = v.clone();
    if let (Some(w), Some(obj)) = (warning, v.as_object_mut()) {
        obj.insert("configWarning".into(), w.into());
    }
    json!({
        "content": [{ "type": "text", "text": v.to_string() }],
        "isError": is_error,
    })
}

fn tools(wait: u32) -> Value {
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
                        "default": wait,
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
    pub fn new(settings: Settings, warning: Option<String>, assets: Assets) -> Self {
        Self {
            source: Source::Live(live::client()),
            assets,
            moments: Moments::new(&settings),
            settings,
            warning,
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
                        "instructions": match &self.warning {
                            Some(w) => format!("{}\n\nConfiguration problem: {w}", self.settings.instructions),
                            None => self.settings.instructions.clone(),
                        },
                    }),
                )
            }
            "ping" => reply(id, json!({})),
            "tools/list" => reply(id, json!({ "tools": tools(self.settings.wait) })),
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
                                    "text": self.settings.prompt.replace("{language}", language),
                                }
                            }]
                        }),
                    )
                }
                _ => error(id, -32602, "unknown prompt"),
            },
            "tools/call" => {
                let out = match params["name"].as_str() {
                    Some("game_state") => Some(self.game_state().await),
                    Some("wait_for_moment") => {
                        let secs = params["arguments"]["timeout_seconds"]
                            .as_u64()
                            .unwrap_or(u64::from(self.settings.wait))
                            .min(u64::from(WAIT_MAX));
                        Some(self.wait_for_moment(Duration::from_secs(secs)).await)
                    }
                    _ => None,
                };
                let warning = self.warning.as_deref();
                match out {
                    Some(out) => reply(id, text_result(&out, false, warning)),
                    None => reply(
                        id,
                        text_result(&json!({ "error": "unknown tool" }), true, warning),
                    ),
                }
            }
            _ => error(id, -32601, "method not found"),
        })
    }
}

/// O texto do `mcp.json`: o de `--config`, senão o da pasta do app (se existir). Erro de leitura
/// do arquivo pedido = aviso.
fn read_config(path: Option<&Path>) -> (Option<String>, Option<String>) {
    match path {
        Some(p) => match std::fs::read_to_string(p) {
            Ok(text) => (Some(text), None),
            Err(e) => (
                None,
                Some(format!(
                    "--config file could not be read ({e}): using the defaults."
                )),
            ),
        },
        None => (
            std::fs::read_to_string(crate::cli::app_data_dir().join(CONFIG_FILE)).ok(),
            None,
        ),
    }
}

/// `--mcp [--config arquivo] [--momentos …]`: atende o agente pelo stdin/stdout até o stdin
/// fechar.
pub fn serve(config: Option<&Path>, moments: Option<&str>) {
    let (text, read_warning) = read_config(config);
    let (settings, warning) = settings_from(text.as_deref(), moments);
    let warning = match (read_warning, warning) {
        (Some(a), Some(b)) => Some(format!("{a} {b}")),
        (a, b) => a.or(b),
    };
    let assets =
        Assets::load_cached(&crate::cli::app_data_dir().join("assets.json")).unwrap_or_default();
    let mut server = Server::new(settings, warning, assets);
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
        configured(lines, None)
    }

    /// Servidor com o `mcp.json` dado (texto) e as linhas da partida.
    fn configured(lines: Vec<Value>, file: Option<&str>) -> Server {
        let (settings, warning) = settings_from(file, None);
        Server {
            source: Source::Lines(lines.into()),
            assets: Assets::default(),
            moments: Moments::new(&settings),
            settings,
            warning,
            poll: Duration::ZERO,
        }
    }

    fn keys(out: &Value) -> Vec<String> {
        out["moments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["moment"].as_str().unwrap().to_string())
            .collect()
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
        let mut m = Moments::new(&Settings::default());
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
        assert!(
            Moments::new(&Settings::default())
                .due(&g, Team::Order)
                .is_empty()
        );
        let (chosen, warning) = settings_from(None, Some("4"));
        assert_eq!(warning, None);
        let mut custom = Moments::new(&chosen);
        assert_eq!(custom.due(&g, Team::Order)[0].key, "at_4:00");
    }

    #[test]
    fn schedule_from_the_command_line() {
        let s = parse_schedule("20, 1:30,4:00,1:30").unwrap();
        let at: Vec<&str> = s.iter().map(|f| f.at.as_str()).collect();
        assert_eq!(at, ["1:30", "4:00", "20:00"]);
        assert_eq!(parse_schedule("1:75"), None);
        assert_eq!(parse_schedule("x"), None);
        assert_eq!(parse_schedule(""), None);
        // Valor inválido: os momentos padrão e o aviso.
        let (settings, warning) = settings_from(None, Some("x"));
        assert!(warning.unwrap().contains("--momentos"));
        assert_eq!(settings.schedule, Settings::default().schedule);
        // O padrão em ordem e sem chaves repetidas.
        let d = Settings::default().schedule;
        assert!(d.windows(2).all(|w| w[0].at < w[1].at));
        assert_eq!(d[0].key, "first_cannon_wave");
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

    /// O `mcp.json` padrão lido de volta dá a mesma configuração (o `--mcp-config` serve de base).
    #[test]
    fn default_config_round_trips() {
        let text = default_config_json();
        let back: Config = serde_json::from_str(&text).unwrap();
        assert_eq!(back, Config::default());
        let (_, warning) = settings_from(Some(&text), None);
        assert_eq!(warning, None);
        // Campo ausente = o padrão.
        let (s, warning) = settings_from(Some("{}"), None);
        assert_eq!(warning, None);
        assert_eq!(s.prompt, COACH_PROMPT);
    }

    /// Prompt, instruções, espera e momentos vêm do arquivo.
    #[test]
    fn prompt_and_moments_come_from_the_file() {
        let file = r#"{
            "prompt": "Dicas em {language}, curtas.",
            "instructions": "Só opções.",
            "moments": [{"id": "dragao", "at": "4:30", "about": "Dragão já já."}],
            "events": ["dragon"],
            "waitSeconds": 30
        }"#;
        let mut s = configured(vec![named(), named()], Some(file));
        let init = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {}}),
        )
        .unwrap();
        assert_eq!(init["result"]["instructions"], "Só opções.");
        let prompt = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 1, "method": "prompts/get",
                   "params": {"name": "macro_coach", "arguments": {"language": "português"}}}),
        )
        .unwrap();
        assert_eq!(
            prompt["result"]["messages"][0]["content"]["text"],
            "Dicas em português, curtas."
        );
        let tools = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        )
        .unwrap();
        assert_eq!(
            tools["result"]["tools"][1]["inputSchema"]["properties"]["timeout_seconds"]["default"],
            30
        );
        // Aos 7:10: o dragão (evento ligado); a torre e o momento das 4:30 (passou há mais de
        // 45 s) ficam de fora, e os momentos padrão saíram.
        let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        assert_eq!(keys(&out), ["DragonKill@410"]);
        assert!(out.get("configWarning").is_none());
    }

    /// Só os acontecimentos escolhidos chamam o agente; lista vazia = nenhum.
    #[test]
    fn events_can_be_turned_off() {
        let mut s = configured(
            vec![named(), named()],
            Some(r#"{"events": ["turret"], "moments": []}"#),
        );
        let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        assert_eq!(keys(&out), ["TurretKilled@420"]);
        let mut s = configured(vec![named()], Some(r#"{"events": [], "moments": []}"#));
        let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        assert_eq!(out["timedOut"], true);
        // A volta do dragão só com o `respawn`.
        let mut g = live::parse(named_game()).unwrap();
        g.time = 410.0 + DRAGON_RESPAWN - 30.0;
        let (on, _) = settings_from(Some(r#"{"events": ["respawn"], "moments": []}"#), None);
        let (off, _) = settings_from(Some(r#"{"events": ["dragon"], "moments": []}"#), None);
        let respawn = |m: &mut Moments| {
            m.due(&g, Team::Order)
                .iter()
                .any(|x| x.key.starts_with("respawn_dragon@"))
        };
        assert!(respawn(&mut Moments::new(&on)));
        assert!(!respawn(&mut Moments::new(&off)));
    }

    /// Arquivo com erro: o padrão, e o aviso no `initialize` e em cada resposta das ferramentas.
    #[test]
    fn a_bad_file_falls_back_with_a_warning() {
        for (file, needle) in [
            (r#"{"promt": "x"}"#, "promt"),
            (r#"{"prompt": " "}"#, "prompt is empty"),
            (r#"{"moments": [{"at": "4:99", "about": "x"}]}"#, "4:99"),
            (
                r#"{"moments": [{"at": "4", "about": "a"}, {"at": "4:00", "about": "b"}]}"#,
                "repeated",
            ),
            (r#"{"waitSeconds": 9999}"#, "waitSeconds"),
            (r#"{"events": ["dragao"]}"#, "dragao"),
            ("não é json", "could not be read"),
        ] {
            let mut s = configured(vec![], Some(file));
            let w = s.warning.clone().unwrap_or_default();
            assert!(w.contains(needle), "{file}: {w}");
            assert_eq!(s.settings.prompt, COACH_PROMPT, "{file}");
            let init = call(
                &mut s,
                json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {}}),
            )
            .unwrap();
            assert!(
                init["result"]["instructions"]
                    .as_str()
                    .unwrap()
                    .contains(needle)
            );
            let out = tool(&mut s, "game_state", json!({}));
            assert!(out["configWarning"].as_str().unwrap().contains(needle));
        }
    }
}
