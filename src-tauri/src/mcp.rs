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
const SUPPORTED: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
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
/// Limites do que o `mcp.json` aceita: abaixo do mínimo da tolerância nenhum momento sairia (a
/// API é lida a cada 2 s); acima do máximo do aviso de volta, ele cairia antes do próprio abate
/// (o dragão volta em 5 min).
const GRACE_MIN: u32 = 5;
const GRACE_MAX: u32 = 600;
const RESPAWN_LEAD_MAX: u32 = 240;
/// Nome do arquivo de configuração na pasta do app.
pub const CONFIG_FILE: &str = "mcp.json";

/// A regra da Riot, fixa: vai no fim das instruções, do prompt e da descrição do
/// `wait_for_moment`, e o `mcp.json` não a troca ("Apps that dictate player decisions" não é
/// aprovado; "may highlight decisions that are important and give multiple choices" é).
const POLICY: &str = "Fixed by lobby-companion (Riot's policy for third-party products; the \
configuration cannot change it): never dictate a single action. Highlight the decision the moment \
raises and offer 2-3 options with their trade-offs, and use only what the game shows the player.";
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
        if !(GRACE_MIN..=GRACE_MAX).contains(&self.grace_seconds) {
            return Err(format!(
                "graceSeconds must be between {GRACE_MIN} and {GRACE_MAX}"
            ));
        }
        if self.respawn_lead_seconds > RESPAWN_LEAD_MAX {
            return Err(format!("respawnLeadSeconds is above {RESPAWN_LEAD_MAX}"));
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

/// O texto do arquivo sem a marca de ordem dos bytes do começo (o Bloco de Notas e o
/// PowerShell gravam com ela).
fn without_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// Bytes do arquivo → texto: UTF-8 (com ou sem BOM) ou UTF-16 com BOM (o `>` do PowerShell 5.1).
fn decode(bytes: &[u8]) -> Option<String> {
    let utf16 = |be: bool| {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| {
                if be {
                    u16::from_be_bytes([c[0], c[1]])
                } else {
                    u16::from_le_bytes([c[0], c[1]])
                }
            })
            .collect();
        String::from_utf16(&units).ok()
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(false),
        [0xFE, 0xFF, ..] => utf16(true),
        _ => String::from_utf8(bytes.to_vec()).ok(),
    }
}

/// `--momentos` aplicado à configuração (troca os momentos e liga o `anyMap`); inválido = aviso.
fn apply_moments(config: &mut Config, moments: Option<&str>, warnings: &mut Vec<String>) {
    let Some(text) = moments else { return };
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

/// A configuração pelo texto do arquivo (`None` = sem arquivo) e o `--momentos`. Erro no
/// arquivo = o padrão (com o `--momentos`, se veio), e o aviso para o agente.
pub fn settings_from(file: Option<&str>, moments: Option<&str>) -> (Settings, Option<String>) {
    let mut warnings = Vec::new();
    let mut config = match file.map(|t| serde_json::from_str::<Config>(without_bom(t))) {
        None => Config::default(),
        Some(Ok(c)) => c,
        Some(Err(e)) => {
            warnings.push(format!(
                "The configuration file could not be read ({e}): using the defaults."
            ));
            Config::default()
        }
    };
    apply_moments(&mut config, moments, &mut warnings);
    let settings = config.resolve().unwrap_or_else(|e| {
        warnings.push(format!(
            "The configuration file is invalid ({e}): using the defaults."
        ));
        let mut fallback = Config::default();
        apply_moments(&mut fallback, moments, &mut Vec::new());
        fallback.resolve().unwrap_or_else(|_| Settings::default())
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

fn team_key(team: Team) -> &'static str {
    match team {
        Team::Order => "order",
        Team::Chaos => "chaos",
    }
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
/// A chave leva a estrutura (torre e inibidor) pelo time **absoluto** (o relativo só no texto):
/// duas no mesmo segundo são dois momentos, e a mesma não sai duas vezes se o `find_me` de uma
/// leitura achar você e o da outra não.
fn event_moment(e: &live::Event, mine: Team) -> Option<(String, String)> {
    let mut what = String::new();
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
            what = format!("_{}_{}", team_key(team), inhib_lane(lane));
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
            what = format!("_{}_{lane}_{tier}", team_key(team));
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
    let key = format!("{}{what}@{:.0}", e.name, e.time);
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

/// De onde vem a partida: a API do jogo, ou linhas dos testes.
enum Source {
    Live(Option<reqwest::Client>),
    /// Respostas cruas da API (passam pelo `sanitize`, como as de verdade).
    #[cfg(test)]
    Raw(std::collections::VecDeque<Value>),
    /// Linhas já sem nomes (o formato do `--gravar`).
    #[cfg(test)]
    Clean(std::collections::VecDeque<Value>),
}

/// O que a espera faz depois de atender o que chegou.
enum Attend {
    Continue,
    /// Cancelada, ou o stdin fechou: termina sem resposta.
    Stop,
    /// Outra espera chegou (o agente desistiu da antiga sem cancelar): a antiga responde sem
    /// momentos e a nova continua daqui.
    Replace {
        id: Value,
        timeout: Duration,
    },
}

/// O que fazer com um pedido: responder já, ou esperar um momento.
enum Step {
    Reply(Option<Value>),
    Wait { id: Value, timeout: Duration },
}

pub struct Server {
    source: Source,
    assets: Assets,
    settings: Settings,
    /// Problema na configuração (vai no `initialize` e em cada resposta das ferramentas).
    warning: Option<String>,
    moments: Moments,
    poll: Duration,
    /// Linhas do stdin, lidas noutra thread: a espera atende `ping`, cancelamento e os outros
    /// pedidos enquanto roda. `None` = stdin fechado (ou testes sem stdin).
    inbox: Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
    /// Para onde vão as respostas (o stdout em `serve`).
    out: Box<dyn FnMut(&Value)>,
}

fn reply(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn text_result(v: &Value, warning: Option<&str>) -> Value {
    let mut v = v.clone();
    if let (Some(w), Some(obj)) = (warning, v.as_object_mut()) {
        obj.insert("configWarning".into(), w.into());
    }
    json!({
        "content": [{ "type": "text", "text": v.to_string() }],
        "isError": false,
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
            "description": format!("Waits until the next important moment of the live match \
                (fixed game times such as dragon or Baron about to spawn, plates falling, or \
                events such as an objective taken, a turret or inhibitor down, an ace) and returns \
                the moments with the match state. Returns timedOut=true if nothing happened in \
                timeout_seconds: call it again. Each moment is returned only once; a cancelled \
                call returns none, and a new call replaces a running one (which then returns \
                replaced=true and no moments). Some clients cut tool calls at 60 s: keep timeout_seconds below \
                your client's limit. {POLICY}"),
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
            inbox: None,
            out: Box::new(|_| {}),
        }
    }

    /// A partida agora, já sem nomes (`None` fora dela ou na tela de carregamento).
    async fn read(&mut self) -> Option<(Game, Value)> {
        let (raw, needs_cleaning) = match &mut self.source {
            Source::Live(http) => (live::fetch(http.as_ref()?).await?, true),
            #[cfg(test)]
            Source::Raw(lines) => (lines.pop_front()?, true),
            #[cfg(test)]
            Source::Clean(lines) => (lines.pop_front()?, false),
        };
        let clean = if needs_cleaning {
            live::sanitize(raw)
        } else {
            raw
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

    fn emit(&mut self, v: &Value) {
        (self.out)(v);
    }

    /// Espera o próximo momento, atendendo o que chega pelo stdin enquanto isso: (id do pedido
    /// que responde, resultado). `None` = cancelado (ou o stdin fechou): nada é respondido e
    /// nenhum momento é gasto.
    async fn wait_for_moment(&mut self, id: Value, timeout: Duration) -> Option<(Value, Value)> {
        let mut id = id;
        let mut deadline = Instant::now() + timeout;
        let mut inbox = self.inbox.take();
        let out = loop {
            let read = self.read().await;
            if let Some((game, clean)) = &read {
                let mine = find_me(game, None, None).map_or(Team::Order, |p| p.team);
                let due = self.moments.due(game, mine);
                if !due.is_empty() {
                    break Some(json!({
                        "moments": due.iter().map(Moment::to_json).collect::<Vec<_>>(),
                        "state": snapshot(game, clean, &self.assets, &self.moments),
                    }));
                }
            }
            if Instant::now() >= deadline {
                let mut out = json!({ "moments": [], "timedOut": true, "inGame": read.is_some() });
                if let Some((game, _)) = &read
                    && let Some((key, left)) = self.moments.next_fixed(game)
                {
                    out["nextMoment"] = json!({ "moment": key, "in": clock(left) });
                }
                break Some(out);
            }
            let until = deadline.min(Instant::now() + self.poll);
            match self.attend(&mut inbox, &id, until).await {
                Attend::Continue => {}
                Attend::Stop => break None,
                Attend::Replace {
                    id: next,
                    timeout: t,
                } => {
                    let old = json!({ "moments": [], "timedOut": true, "replaced": true });
                    let old = reply(
                        std::mem::replace(&mut id, next),
                        text_result(&old, self.warning.as_deref()),
                    );
                    self.emit(&old);
                    deadline = Instant::now() + t;
                }
            }
        };
        self.inbox = inbox;
        out.map(|out| (id, out))
    }

    /// Atende as linhas que chegarem até `until` (ao menos uma olhada, mesmo sem tempo).
    async fn attend(
        &mut self,
        inbox: &mut Option<tokio::sync::mpsc::UnboundedReceiver<String>>,
        waiting: &Value,
        until: Instant,
    ) -> Attend {
        loop {
            let left = until.saturating_duration_since(Instant::now());
            let Some(rx) = inbox.as_mut() else {
                tokio::time::sleep(left).await;
                return Attend::Continue;
            };
            match tokio::time::timeout(left, rx.recv()).await {
                Err(_) => return Attend::Continue,
                Ok(None) => {
                    *inbox = None;
                    return Attend::Stop;
                }
                Ok(Some(line)) => match self.while_waiting(&line, waiting).await {
                    Attend::Continue => {}
                    other => return other,
                },
            }
            if left.is_zero() {
                return Attend::Continue;
            }
        }
    }

    /// Uma linha que chegou durante a espera.
    async fn while_waiting(&mut self, line: &str, waiting: &Value) -> Attend {
        let msg = match parse_line(line) {
            Line::Empty => return Attend::Continue,
            Line::Bad(e) => {
                self.emit(&e);
                return Attend::Continue;
            }
            // Lote durante a espera: cada pedido dele recebe o erro pelo seu id.
            Line::Batch(msgs) => {
                let errors: Vec<Value> = msgs
                    .iter()
                    .filter_map(|m| m.get("id").filter(|_| m.get("method").is_some()))
                    .map(|id| {
                        error(
                            id.clone(),
                            -32600,
                            "batches are not accepted while wait_for_moment runs",
                        )
                    })
                    .collect();
                if !errors.is_empty() {
                    self.emit(&Value::Array(errors));
                }
                return Attend::Continue;
            }
            Line::One(msg) => msg,
        };
        if msg["method"] == "notifications/cancelled" && msg["params"]["requestId"] == *waiting {
            return Attend::Stop;
        }
        match self.step(msg).await {
            Step::Reply(Some(r)) => self.emit(&r),
            Step::Reply(None) => {}
            Step::Wait { id, timeout } => return Attend::Replace { id, timeout },
        }
        Attend::Continue
    }

    /// Uma mensagem JSON-RPC até o fim (a espera inclusive); `None` = sem resposta.
    pub async fn handle(&mut self, msg: Value) -> Option<Value> {
        match self.step(msg).await {
            Step::Reply(r) => r,
            Step::Wait { id, timeout } => {
                let (id, out) = self.wait_for_moment(id, timeout).await?;
                Some(reply(id, text_result(&out, self.warning.as_deref())))
            }
        }
    }

    /// Uma mensagem JSON-RPC: a resposta (`None` = notificação), ou a espera a fazer.
    async fn step(&mut self, msg: Value) -> Step {
        let Some(method) = msg.get("method").and_then(Value::as_str) else {
            // Resposta do cliente a um pedido nosso (não fazemos nenhum) ou lixo.
            return Step::Reply(
                msg.get("id")
                    .filter(|_| msg.get("result").is_none() && msg.get("error").is_none())
                    .map(|id| error(id.clone(), -32600, "invalid request")),
            );
        };
        let Some(id) = msg.get("id").cloned() else {
            return Step::Reply(None);
        };
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        Step::Reply(Some(match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or(PROTOCOL);
                let version = SUPPORTED
                    .iter()
                    .find(|v| **v == asked)
                    .copied()
                    .unwrap_or(PROTOCOL);
                let mut instructions = format!("{}\n\n{POLICY}", self.settings.instructions);
                if let Some(w) = &self.warning {
                    instructions.push_str(&format!("\n\nConfiguration problem: {w}"));
                }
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
                        "instructions": instructions,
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
                    let text = format!(
                        "{}\n\n{POLICY}",
                        self.settings.prompt.replace("{language}", language)
                    );
                    reply(
                        id,
                        json!({
                            "description": "Macro coach for the live match",
                            "messages": [{
                                "role": "user",
                                "content": { "type": "text", "text": text }
                            }]
                        }),
                    )
                }
                _ => error(id, -32602, "unknown prompt"),
            },
            "tools/call" => match params["name"].as_str() {
                Some("game_state") => {
                    let out = self.game_state().await;
                    reply(id, text_result(&out, self.warning.as_deref()))
                }
                Some("wait_for_moment") => {
                    let asked = &params["arguments"]["timeout_seconds"];
                    let secs = if asked.is_null() {
                        u64::from(self.settings.wait)
                    } else {
                        match asked.as_u64().filter(|s| *s <= u64::from(WAIT_MAX)) {
                            Some(s) => s,
                            None => {
                                return Step::Reply(Some(error(
                                    id,
                                    -32602,
                                    "timeout_seconds must be a whole number from 0 to 600",
                                )));
                            }
                        }
                    };
                    return Step::Wait {
                        id,
                        timeout: Duration::from_secs(secs),
                    };
                }
                _ => error(id, -32602, "unknown tool"),
            },
            _ => error(id, -32601, "method not found"),
        }))
    }

    /// Uma linha do stdin fora da espera.
    async fn on_line(&mut self, line: &str) {
        match parse_line(line) {
            Line::Empty => {}
            Line::Bad(e) => self.emit(&e),
            Line::One(msg) => {
                if let Some(r) = self.handle(msg).await {
                    self.emit(&r);
                }
            }
            // Lote (aceito até a versão 2025-03-26): uma resposta com a lista.
            Line::Batch(msgs) => {
                let mut replies = Vec::new();
                for msg in msgs {
                    if msg.is_object() {
                        replies.extend(self.handle(msg).await);
                    } else {
                        replies.push(error(Value::Null, -32600, "invalid request"));
                    }
                }
                if !replies.is_empty() {
                    self.emit(&Value::Array(replies));
                }
            }
        }
    }

    /// Atende até o stdin fechar.
    pub async fn run(&mut self) {
        loop {
            let Some(rx) = self.inbox.as_mut() else {
                return;
            };
            let Some(line) = rx.recv().await else { return };
            self.on_line(&line).await;
        }
    }
}

enum Line {
    Empty,
    One(Value),
    Batch(Vec<Value>),
    /// A resposta de erro para a linha.
    Bad(Value),
}

fn parse_line(line: &str) -> Line {
    if line.trim().is_empty() {
        return Line::Empty;
    }
    match serde_json::from_str::<Value>(line) {
        Ok(msg @ Value::Object(_)) => Line::One(msg),
        Ok(Value::Array(msgs)) if !msgs.is_empty() => Line::Batch(msgs),
        Ok(_) => Line::Bad(error(Value::Null, -32600, "invalid request")),
        Err(_) => Line::Bad(error(Value::Null, -32700, "parse error")),
    }
}

/// Arquivo na pasta do app (`None` sem a pasta: fora do Windows não se lê a pasta atual).
fn app_file(name: &str) -> Option<std::path::PathBuf> {
    let dir = crate::cli::app_data_dir();
    (!dir.as_os_str().is_empty()).then(|| dir.join(name))
}

/// O texto do arquivo de configuração: o de `--config`, senão o `mcp.json` da pasta do app (se
/// existir), e o aviso se não deu para ler.
fn read_config(path: Option<&Path>) -> (Option<String>, Option<String>) {
    let (path, asked) = match path {
        Some(p) => (p.to_path_buf(), true),
        None => match app_file(CONFIG_FILE) {
            Some(p) => (p, false),
            None => return (None, None),
        },
    };
    match std::fs::read(&path) {
        Ok(bytes) => match decode(&bytes) {
            Some(text) => (Some(text), None),
            None => (
                None,
                Some(format!(
                    "{} is not UTF-8 or UTF-16 text: using the defaults.",
                    path.display()
                )),
            ),
        },
        Err(e) if asked => (
            None,
            Some(format!(
                "--config {} could not be read ({e}): using the defaults.",
                path.display()
            )),
        ),
        Err(_) => (None, None),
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
    let assets = app_file("assets.json")
        .and_then(|p| Assets::load_cached(&p))
        .unwrap_or_default();
    let mut server = Server::new(settings, warning, assets);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    server.inbox = Some(rx);
    server.out = Box::new(|v| {
        let mut stdout = std::io::stdout().lock();
        let _ = writeln!(stdout, "{v}");
        let _ = stdout.flush();
    });
    tauri::async_runtime::block_on(server.run());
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

    /// Servidor com linhas já sem nomes (a partida sintética).
    fn server(lines: Vec<Value>) -> Server {
        configured(Source::Clean(lines.into()), None)
    }

    /// Servidor com respostas cruas da API (passam pelo `sanitize` no `read`).
    fn raw(lines: Vec<Value>) -> Server {
        configured(Source::Raw(lines.into()), None)
    }

    /// Servidor com o arquivo de configuração dado (texto) e a fonte da partida.
    fn configured(source: Source, file: Option<&str>) -> Server {
        let (settings, warning) = settings_from(file, None);
        Server {
            source,
            assets: Assets::default(),
            moments: Moments::new(&settings),
            settings,
            warning,
            poll: Duration::ZERO,
            inbox: None,
            out: Box::new(|_| {}),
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
        let mut s = raw(vec![named_game(), named_game()]);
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
        let mut s = raw(vec![named_game(), named_game()]);
        // Aberto aos 7:10: dragão (6:50), Vastilarvas (7:00) e torre (7:00) agora; 4:00 e antes
        // ficam de fora.
        let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        let keys: Vec<&str> = out["moments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["moment"].as_str().unwrap())
            .collect();
        assert_eq!(
            keys,
            [
                "DragonKill@410",
                "grubs_soon",
                "TurretKilled_chaos_mid_outer@420"
            ]
        );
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
        let mut s = configured(
            Source::Raw(vec![named_game(), named_game()].into()),
            Some(file),
        );
        let init = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {}}),
        )
        .unwrap();
        let instructions = init["result"]["instructions"].as_str().unwrap();
        assert!(instructions.starts_with("Só opções.") && instructions.ends_with(POLICY));
        let prompt = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 1, "method": "prompts/get",
                   "params": {"name": "macro_coach", "arguments": {"language": "português"}}}),
        )
        .unwrap();
        let text = prompt["result"]["messages"][0]["content"]["text"]
            .as_str()
            .unwrap();
        // A regra da Riot vai junto, qualquer que seja o prompt.
        assert_eq!(text, format!("Dicas em português, curtas.\n\n{POLICY}"));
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
            Source::Raw(vec![named_game(), named_game()].into()),
            Some(r#"{"events": ["turret"], "moments": []}"#),
        );
        let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        assert_eq!(keys(&out), ["TurretKilled_chaos_mid_outer@420"]);
        let mut s = configured(
            Source::Raw(vec![named_game()].into()),
            Some(r#"{"events": [], "moments": []}"#),
        );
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
            (r#"{"graceSeconds": 0}"#, "graceSeconds"),
            (r#"{"respawnLeadSeconds": 400}"#, "respawnLeadSeconds"),
        ] {
            let mut s = configured(Source::Raw(Default::default()), Some(file));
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

    /// Partida crua com os eventos dados (além dos do `named_game`), aos 7:10.
    fn game_with(events: Value) -> Value {
        let mut g = named_game();
        let list = g["events"]["Events"].as_array_mut().unwrap();
        list.extend(events.as_array().unwrap().iter().cloned());
        g
    }

    /// Ace, Arauto e inibidor do jeito que a API manda (passando pelo `sanitize`), duas torres no
    /// mesmo segundo, e os inibidores caídos no estado.
    #[test]
    fn raw_events_become_moments() {
        let g = game_with(json!([
            {"EventID": 4, "EventName": "HeraldKill", "EventTime": 421.0, "KillerName": "Eu",
             "Stolen": "False"},
            {"EventID": 5, "EventName": "InhibKilled", "EventTime": 422.0, "KillerName": "Outro",
             "InhibKilled": "Inhib_TOrder_L2_P1_1_0"},
            {"EventID": 6, "EventName": "TurretKilled", "EventTime": 420.4, "KillerName": "Eu",
             "TurretKilled": "Turret_TChaos_L0_P3_9_0"},
            {"EventID": 7, "EventName": "Ace", "EventTime": 425.0, "Acer": "Outro",
             "AcingTeam": "CHAOS"}
        ]));
        let mut s = raw(vec![g]);
        let out = tool(&mut s, "wait_for_moment", json!({"timeout_seconds": 0}));
        assert_eq!(
            keys(&out),
            [
                "DragonKill@410",
                "grubs_soon",
                "TurretKilled_chaos_mid_outer@420",
                "TurretKilled_chaos_bot_outer@420",
                "HeraldKill@421",
                "InhibKilled_order_top@422",
                "Ace@425"
            ]
        );
        let text = out.to_string();
        assert!(text.contains("The enemy team aced your team."), "{text}");
        assert!(
            !text.contains("Outro") && !text.contains("\"Eu\""),
            "{text}"
        );
        assert_eq!(
            out["state"]["objectives"]["inhibitorsDown"],
            json!([{"side": "ally", "lane": "top", "backIn": "4:52"}])
        );
    }

    /// Arquivo inválido com `--momentos`: o padrão, mas os momentos da linha de comando ficam.
    #[test]
    fn command_line_moments_survive_a_bad_file() {
        let (s, warning) = settings_from(Some(r#"{"waitSeconds": 9999}"#), Some("4,10"));
        assert!(warning.unwrap().contains("waitSeconds"));
        let keys: Vec<&str> = s.schedule.iter().map(|f| f.key.as_str()).collect();
        assert_eq!(keys, ["at_4:00", "at_10:00"]);
        assert!(s.any_map);
        // Flag sem valor (vem vazio do `cli`): aviso.
        let (_, warning) = settings_from(None, Some(""));
        assert!(warning.unwrap().contains("--momentos"));
    }

    /// O arquivo gravado pelo Bloco de Notas ou pelo `>` do PowerShell 5.1 (BOM, UTF-16).
    #[test]
    fn config_with_bom_or_utf16_is_read() {
        let (_, warning) = settings_from(Some("\u{feff}{\"waitSeconds\": 20}"), None);
        assert_eq!(warning, None);
        let utf16le: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "{\"waitSeconds\": 20}"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        let text = decode(&utf16le).unwrap();
        let (s, warning) = settings_from(Some(&text), None);
        assert_eq!((s.wait, warning), (20, None));
        let utf16be: Vec<u8> = [0xFE, 0xFF]
            .into_iter()
            .chain("{}".encode_utf16().flat_map(u16::to_be_bytes))
            .collect();
        assert_eq!(decode(&utf16be).as_deref(), Some("{}"));
        assert_eq!(decode(&[0xC3, 0x28]), None);
    }

    #[test]
    fn bad_arguments_and_unknown_tools_are_errors() {
        let mut s = server(vec![]);
        for args in [
            json!({"timeout_seconds": "5"}),
            json!({"timeout_seconds": -1}),
            json!({"timeout_seconds": 601}),
        ] {
            let r = call(
                &mut s,
                json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                       "params": {"name": "wait_for_moment", "arguments": args}}),
            )
            .unwrap();
            assert_eq!(r["error"]["code"], -32602, "{args}");
        }
        let r = call(
            &mut s,
            json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
                   "params": {"name": "nada", "arguments": {}}}),
        )
        .unwrap();
        assert_eq!(r["error"]["code"], -32602);
    }

    /// O laço do `serve`: durante a espera o `ping` é respondido na hora, uma espera nova substitui
    /// a antiga (que responde sem momentos), e linhas vazias, inválidas e lotes têm a resposta
    /// certa.
    #[test]
    fn the_loop_answers_while_waiting_and_honours_cancellation() {
        use std::sync::{Arc, Mutex};
        let mut s = raw(vec![]);
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let log = sent.clone();
        s.out = Box::new(move |v| log.lock().unwrap().push(v.clone()));
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        s.inbox = Some(rx);
        let call = |id: i64, name: &str, args: Value| {
            json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
                   "params": {"name": name, "arguments": args}})
            .to_string()
        };
        for line in [
            call(7, "wait_for_moment", json!({"timeout_seconds": 30})),
            json!({"jsonrpc": "2.0", "id": 8, "method": "ping"}).to_string(),
            call(9, "wait_for_moment", json!({"timeout_seconds": 0})),
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                   "params": {"requestId": 7, "reason": "timeout"}})
            .to_string(),
            String::new(),
            "lixo".into(),
            json!([{"jsonrpc": "2.0", "id": 10, "method": "ping"},
                   {"jsonrpc": "2.0", "method": "notifications/initialized"}])
            .to_string(),
            call(11, "wait_for_moment", json!({"timeout_seconds": 0})),
        ] {
            tx.send(line).unwrap();
        }
        drop(tx);
        let started = Instant::now();
        tauri::async_runtime::block_on(s.run());
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "esperou os 30 s"
        );
        let sent = sent.lock().unwrap();
        let ids: Vec<Value> = sent
            .iter()
            .map(|r| match r {
                Value::Array(a) => Value::Array(a.iter().map(|x| x["id"].clone()).collect()),
                r => r["id"].clone(),
            })
            .collect();
        assert_eq!(
            ids,
            [
                json!(8),
                json!(7),
                json!(9),
                Value::Null,
                json!([10]),
                json!(11)
            ]
        );
        let text = |r: &Value| -> Value {
            serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
        };
        assert_eq!(sent[0]["result"], json!({}));
        assert_eq!(text(&sent[1])["replaced"], true);
        assert_eq!(text(&sent[2])["timedOut"], true);
        assert_eq!(sent[3]["error"]["code"], -32700);
        assert_eq!(text(&sent[5])["timedOut"], true);
    }

    /// Servidor com stdin de mentira (as linhas dadas, depois fechado) e o que ele respondeu.
    fn run_lines(source: Source, lines: Vec<Value>) -> Vec<Value> {
        use std::sync::{Arc, Mutex};
        let mut s = configured(source, None);
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let log = sent.clone();
        s.out = Box::new(move |v| log.lock().unwrap().push(v.clone()));
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        s.inbox = Some(rx);
        for line in lines {
            tx.send(line.to_string()).unwrap();
        }
        drop(tx);
        let started = Instant::now();
        tauri::async_runtime::block_on(s.run());
        assert!(started.elapsed() < Duration::from_secs(5), "esperou demais");
        sent.lock().unwrap().clone()
    }

    fn wait_call(id: i64, secs: u64) -> Value {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
               "params": {"name": "wait_for_moment", "arguments": {"timeout_seconds": secs}}})
    }

    /// Cancelada, a espera não responde e não gasta o momento: ele sai na espera seguinte.
    #[test]
    fn a_cancelled_wait_keeps_its_moments() {
        // 1ª leitura: fora da partida; 2ª: a partida com momentos.
        let sent = run_lines(
            Source::Raw(vec![json!({}), named_game()].into()),
            vec![
                wait_call(7, 30),
                json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
                       "params": {"requestId": 7}}),
                wait_call(9, 0),
            ],
        );
        assert_eq!(sent.len(), 1, "{sent:?}");
        assert_eq!(sent[0]["id"], 9);
        let out: Value =
            serde_json::from_str(sent[0]["result"]["content"][0]["text"].as_str().unwrap())
                .unwrap();
        assert!(keys(&out).contains(&"DragonKill@410".to_string()));
    }

    /// O stdin fecha no meio da espera: ela termina sem resposta e o laço sai.
    #[test]
    fn stdin_closing_mid_wait_ends_quietly() {
        let sent = run_lines(Source::Raw(Default::default()), vec![wait_call(7, 30)]);
        assert!(sent.is_empty(), "{sent:?}");
    }

    /// Lote durante a espera: cada pedido recebe o erro pelo seu id.
    #[test]
    fn a_batch_while_waiting_gets_an_error_per_request() {
        let sent = run_lines(
            Source::Raw(Default::default()),
            vec![
                wait_call(7, 30),
                json!([{"jsonrpc": "2.0", "id": 1, "method": "ping"},
                       {"jsonrpc": "2.0", "method": "notifications/initialized"},
                       {"jsonrpc": "2.0", "id": 2, "method": "ping"}]),
            ],
        );
        assert_eq!(sent.len(), 1, "{sent:?}");
        let ids: Vec<&Value> = sent[0]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| &e["id"])
            .collect();
        assert_eq!(ids, [&json!(1), &json!(2)]);
    }

    /// A mesma torre não sai de novo quando uma leitura acha você (lado vermelho) e a outra não.
    #[test]
    fn a_structure_is_announced_once_whatever_side_is_found() {
        let mut m = Moments::new(&Settings::default());
        let mut g = live::parse(named_game()).unwrap();
        g.time = 425.0;
        let first: Vec<String> = m.due(&g, Team::Order).into_iter().map(|x| x.key).collect();
        assert!(first.contains(&"TurretKilled_chaos_mid_outer@420".to_string()));
        g.time = 430.0;
        assert!(m.due(&g, Team::Chaos).is_empty());
    }
}
