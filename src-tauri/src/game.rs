//! Partida terminada, lida do cliente (só GET): `/lol-match-history/v1/games/{id}` e
//! `/lol-match-history/v1/game-timelines/{id}`.
//!
//! A resposta traz nomes e PUUIDs dos dez em `participantIdentities`: **nunca lidos**. Só os campos
//! abaixo saem daqui, e cada jogador é só o campeão dele. Você é achado pelo `participantId` do seu
//! próprio histórico (que traz só você) ou pelo campeão no seu time.
//!
//! Formato conferido em 2026-12-01 (16.23): os participantes vêm na ordem topo, selva, meio,
//! atirador, suporte de cada time; a timeline tem um quadro por minuto e só abates, objetivos e
//! construções (sem sentinelas, compras nem placas). Em `ELITE_MONSTER_KILL` o `teamId` vem 0: o time
//! é o de quem matou. Em `BUILDING_KILL` o `teamId` é o dono da construção.

use crate::scout::{LANES, int, past_lane, text};
use serde_json::Value;

pub const RIFT_MAP: i64 = 11;
/// Mapa do ARAM (`mapNumber` na API da partida, `map.id` na sessão do cliente).
pub const ARAM_MAP: i64 = 12;
/// `gameMode` das partidas normais e ranqueadas do Rift.
pub const RIFT_GAME_MODE: &str = "CLASSIC";
pub const SOLO_QUEUE: i64 = 420;
pub const FLEX_QUEUE: i64 = 440;
/// Partida mais curta que isto (segundos) foi refeita.
const REMAKE: i64 = 300;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Player {
    pub pid: i64,
    /// 100 (azul) ou 200 (vermelho).
    pub team: i64,
    pub champion: i64,
    /// Índice em `LANES`; `None` fora do Summoner's Rift.
    pub lane: Option<usize>,
    pub win: bool,
    pub spells: [i64; 2],
    pub items: [i64; 7],
    pub keystone: i64,
    pub sub_style: i64,
    pub level: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub cs: i64,
    pub gold: i64,
    pub damage: i64,
    pub taken: i64,
    pub vision: i64,
    pub wards: i64,
    pub wards_killed: i64,
    pub control_wards: i64,
    pub objective_damage: i64,
    pub turret_damage: i64,
    /// Maior sequência de abates e maior abate múltiplo.
    pub spree: i64,
    pub multi: i64,
    /// Segundos de controle de grupo em campeões.
    pub cc: i64,
    pub physical: i64,
    pub magic: i64,
    pub true_damage: i64,
    pub mitigated: i64,
    pub heal: i64,
    pub gold_spent: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spot {
    /// Ouro total ganho até aqui (`totalGold`).
    pub gold: i64,
    /// Ouro no bolso, sem gastar (`currentGold`; conferido em 2026-12-10 no cliente: vem em todo
    /// quadro). `None` = a timeline não trouxe.
    pub current_gold: Option<i64>,
    pub xp: i64,
    pub cs: i64,
    pub level: i64,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub t: i64,
    /// Na ordem de `Game::players`.
    pub spots: Vec<Spot>,
}

/// Jogadores pelo índice em `Game::players`.
#[derive(Debug, Clone, PartialEq)]
pub struct Kill {
    pub t: i64,
    /// `None` = torre, tropa ou monstro.
    pub killer: Option<usize>,
    pub victim: usize,
    pub assists: Vec<usize>,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Objective {
    Dragon,
    Elder,
    Baron,
    Herald,
    Grubs,
    Atakhan,
    Tower,
    Inhibitor,
}

impl Objective {
    /// Monstro épico: o que a sua morte pode ter entregado.
    pub fn epic(self) -> bool {
        !matches!(self, Self::Tower | Self::Inhibitor)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    pub t: i64,
    pub kind: Objective,
    /// Time que pegou.
    pub team: i64,
    /// Onde (unidades do mapa; 0 quando o evento não traz).
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Game {
    pub id: i64,
    pub queue: i64,
    pub map: i64,
    pub created: i64,
    /// Segundos.
    pub duration: i64,
    /// "16.23".
    pub patch: String,
    pub remake: bool,
    pub players: Vec<Player>,
    pub frames: Vec<Frame>,
    pub kills: Vec<Kill>,
    pub objectives: Vec<Taken>,
    /// Campeões banidos pelo time azul e pelo vermelho.
    pub bans: [Vec<i64>; 2],
}

/// Bans de um time (`teams[].bans`); quem não baniu vem como -1 (ou 0).
fn bans(details: &Value, team: i64) -> Vec<i64> {
    details["teams"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|t| int(t, "teamId") == team)
        .flat_map(|t| t["bans"].as_array().into_iter().flatten())
        .map(|b| int(b, "championId"))
        .filter(|c| *c > 0)
        .collect()
}

/// "16.23.123.456" → "16.23".
pub fn patch(version: &str) -> String {
    version.split('.').take(2).collect::<Vec<_>>().join(".")
}

/// Refeita ou abortada (`g` = partida; `stats` = de um participante)?
pub fn is_remake(g: &Value, stats: &Value) -> bool {
    int(g, "gameDuration") < REMAKE
        || stats
            .get("gameEndedInEarlySurrender")
            .and_then(Value::as_bool)
            == Some(true)
        || text(g, "endOfGameResult").starts_with("Abort")
}

/// Um participante (do detalhe da partida ou do seu histórico, que traz só você).
pub fn player(p: &Value) -> Player {
    let s = &p["stats"];
    let n = |k: &str| int(s, k);
    Player {
        pid: int(p, "participantId"),
        team: int(p, "teamId"),
        champion: int(p, "championId"),
        lane: past_lane(p),
        win: s.get("win").and_then(Value::as_bool) == Some(true),
        spells: [int(p, "spell1Id"), int(p, "spell2Id")],
        items: std::array::from_fn(|i| n(&format!("item{i}"))),
        keystone: n("perk0"),
        sub_style: n("perkSubStyle"),
        level: n("champLevel"),
        kills: n("kills"),
        deaths: n("deaths"),
        assists: n("assists"),
        cs: n("totalMinionsKilled") + n("neutralMinionsKilled"),
        gold: n("goldEarned"),
        damage: n("totalDamageDealtToChampions"),
        taken: n("totalDamageTaken"),
        vision: n("visionScore"),
        wards: n("wardsPlaced"),
        wards_killed: n("wardsKilled"),
        control_wards: n("visionWardsBoughtInGame"),
        objective_damage: n("damageDealtToObjectives"),
        turret_damage: n("damageDealtToTurrets"),
        spree: n("largestKillingSpree"),
        multi: n("largestMultiKill"),
        cc: n("timeCCingOthers"),
        physical: n("physicalDamageDealtToChampions"),
        magic: n("magicDamageDealtToChampions"),
        true_damage: n("trueDamageDealtToChampions"),
        mitigated: n("damageSelfMitigated"),
        heal: n("totalHeal"),
        gold_spent: n("goldSpent"),
    }
}

impl Game {
    /// `None` = a resposta não é de uma partida (ou ainda não chegou inteira).
    pub fn parse(details: &Value, timeline: Option<&Value>) -> Option<Self> {
        let list = details.get("participants")?.as_array()?;
        let mut players: Vec<Player> = list.iter().map(player).collect();
        if players.is_empty() || players.iter().any(|p| p.champion <= 0) {
            return None;
        }
        let map = int(details, "mapId");
        // No Rift a ordem dos participantes é a das rotas (o `timeline.lane` do cliente erra).
        let lanes = map == RIFT_MAP
            && players.len() == 10
            && players
                .iter()
                .enumerate()
                .all(|(i, p)| p.team == if i < 5 { 100 } else { 200 });
        for (i, p) in players.iter_mut().enumerate() {
            p.lane = lanes.then_some(i % 5);
        }
        let mut g = Self {
            id: int(details, "gameId"),
            queue: int(details, "queueId"),
            map,
            created: int(details, "gameCreation"),
            duration: int(details, "gameDuration"),
            patch: patch(text(details, "gameVersion")),
            remake: is_remake(details, &list[0]["stats"]),
            players,
            bans: [bans(details, 100), bans(details, 200)],
            ..Default::default()
        };
        if let Some(t) = timeline {
            g.read_timeline(t);
        }
        Some(g)
    }

    fn index(&self, pid: i64) -> Option<usize> {
        self.players.iter().position(|p| p.pid == pid)
    }

    fn read_timeline(&mut self, t: &Value) {
        for f in t["frames"].as_array().into_iter().flatten() {
            let parts = &f["participantFrames"];
            let spots: Vec<Spot> = self
                .players
                .iter()
                .map(|p| {
                    let v = &parts[p.pid.to_string()];
                    let at = |k: &str| v["position"][k].as_f64().unwrap_or(0.0);
                    Spot {
                        gold: int(v, "totalGold"),
                        current_gold: v.get("currentGold").and_then(Value::as_i64),
                        xp: int(v, "xp"),
                        cs: int(v, "minionsKilled") + int(v, "jungleMinionsKilled"),
                        level: int(v, "level"),
                        x: at("x"),
                        y: at("y"),
                    }
                })
                .collect();
            self.frames.push(Frame {
                t: int(f, "timestamp"),
                spots,
            });
            for e in f["events"].as_array().into_iter().flatten() {
                self.read_event(e);
            }
        }
        self.frames.sort_by_key(|f| f.t);
        self.kills.sort_by_key(|k| k.t);
        self.objectives.sort_by_key(|o| o.t);
    }

    fn read_event(&mut self, e: &Value) {
        let t = int(e, "timestamp");
        let killer = self.index(int(e, "killerId"));
        let (x, y) = (
            e["position"]["x"].as_f64().unwrap_or(0.0),
            e["position"]["y"].as_f64().unwrap_or(0.0),
        );
        match text(e, "type") {
            "CHAMPION_KILL" => {
                let Some(victim) = self.index(int(e, "victimId")) else {
                    return;
                };
                let assists = e["assistingParticipantIds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| self.index(v.as_i64()?))
                    .collect();
                self.kills.push(Kill {
                    t,
                    killer,
                    victim,
                    assists,
                    x,
                    y,
                });
            }
            "ELITE_MONSTER_KILL" => {
                let Some(team) = killer.map(|k| self.players[k].team) else {
                    return;
                };
                let kind = match (text(e, "monsterType"), text(e, "monsterSubType")) {
                    ("DRAGON", "ELDER_DRAGON") => Objective::Elder,
                    ("DRAGON", _) => Objective::Dragon,
                    ("BARON_NASHOR", _) => Objective::Baron,
                    ("RIFTHERALD", _) => Objective::Herald,
                    ("HORDE", _) => Objective::Grubs,
                    ("ATAKHAN", _) => Objective::Atakhan,
                    _ => return,
                };
                self.objectives.push(Taken {
                    t,
                    kind,
                    team,
                    x,
                    y,
                });
            }
            "BUILDING_KILL" => {
                let owner = int(e, "teamId");
                if !matches!(owner, 100 | 200) {
                    return;
                }
                let kind = if text(e, "buildingType") == "INHIBITOR_BUILDING" {
                    Objective::Inhibitor
                } else {
                    Objective::Tower
                };
                self.objectives.push(Taken {
                    t,
                    kind,
                    team: 300 - owner,
                    x,
                    y,
                });
            }
            _ => {}
        }
    }

    /// Você: o `participantId` do seu histórico, se o campeão bate; senão o campeão no seu time.
    pub fn find(&self, pid: i64, team: i64, champion: i64) -> Option<usize> {
        self.index(pid)
            .filter(|i| self.players[*i].champion == champion)
            .or_else(|| {
                self.players
                    .iter()
                    .position(|p| p.team == team && p.champion == champion)
            })
    }

    /// Oponente direto (a mesma lane do outro lado).
    pub fn opponent(&self, me: usize) -> Option<usize> {
        let lane = self.players[me].lane?;
        self.players
            .iter()
            .position(|p| p.team != self.players[me].team && p.lane == Some(lane))
    }

    pub fn minutes(&self) -> f64 {
        (self.duration as f64 / 60.0).max(1.0)
    }

    /// Fim da timeline (ms): o último quadro (0 sem a timeline).
    pub fn end_ms(&self) -> i64 {
        self.frames.last().map_or(0, |f| f.t)
    }

    /// Soma do time `team` (no mínimo 1, para dividir).
    pub fn team_total(&self, team: i64, f: impl Fn(&Player) -> i64) -> f64 {
        self.players
            .iter()
            .filter(|x| x.team == team)
            .map(f)
            .sum::<i64>()
            .max(1) as f64
    }

    /// Participação nos abates do time, 0–1.
    pub fn kill_share(&self, p: &Player) -> f64 {
        (p.kills + p.assists) as f64 / self.team_total(p.team, |x| x.kills)
    }

    /// Parte do dano do time, 0–1.
    pub fn damage_share(&self, p: &Player) -> f64 {
        p.damage as f64 / self.team_total(p.team, |x| x.damage)
    }

    /// `f` do jogador `me` no quadro de `minute` minutos e a diferença dele com o oponente de rota
    /// (`None` sem oponente). `None` = a partida não chegou lá.
    pub fn vs_opponent_at(
        &self,
        me: usize,
        minute: i64,
        f: fn(&Spot) -> i64,
    ) -> Option<(i64, Option<i64>)> {
        let spots = &self.frame_at(minute)?.spots;
        let mine = f(&spots[me]);
        Some((mine, self.opponent(me).map(|i| mine - f(&spots[i]))))
    }

    /// Nível do jogador `i` no último quadro até `t` (ms), no mínimo 1.
    pub fn level_before(&self, i: usize, t: i64) -> i64 {
        self.spot_before(i, t).map_or(1, |s| s.level.max(1))
    }

    /// O jogador no último quadro até `t` (ms).
    pub fn spot_before(&self, i: usize, t: i64) -> Option<Spot> {
        let n = self.frames.partition_point(|f| f.t <= t);
        Some(self.frames.get(n.checked_sub(1)?)?.spots[i])
    }

    /// Quadro de `minute` minutos, se a partida chegou lá.
    pub fn frame_at(&self, minute: i64) -> Option<&Frame> {
        self.frames
            .iter()
            .find(|f| (f.t - minute * 60_000).abs() < 15_000)
    }

    /// Valor de `f` em `t`, interpolado entre os quadros de antes e depois.
    fn blend(&self, t: i64, f: impl Fn(&Frame) -> f64) -> f64 {
        let next = self.frames.partition_point(|x| x.t <= t);
        let Some(b) = self.frames.get(next) else {
            return self.frames.last().map_or(0.0, f);
        };
        let Some(a) = next.checked_sub(1).map(|i| &self.frames[i]) else {
            return f(b);
        };
        let w = (t - a.t) as f64 / (b.t - a.t).max(1) as f64;
        f(a) + w * (f(b) - f(a))
    }

    /// (ouro, XP, CS) do time azul menos os do vermelho.
    pub fn team_diff(&self, t: i64) -> (f64, f64, f64) {
        let diff = |get: fn(&Spot) -> i64| {
            self.blend(t, |f| {
                f.spots
                    .iter()
                    .zip(&self.players)
                    .map(|(s, p)| get(s) as f64 * if p.team == 100 { 1.0 } else { -1.0 })
                    .sum()
            })
        };
        (diff(|s| s.gold), diff(|s| s.xp), diff(|s| s.cs))
    }

    /// Onde o jogador estava (estimado): entre os quadros de cada minuto, com as mortes e abates dele
    /// como pontos certos. `None` = morto (até o quadro seguinte) ou sem dados.
    pub fn position(&self, i: usize, t: i64) -> Option<(f64, f64)> {
        // (instante, x, y, morreu)
        let mut before: Option<(i64, f64, f64, bool)> = None;
        let mut after: Option<(i64, f64, f64)> = None;
        let mut put = |at: i64, x: f64, y: f64, dead: bool| {
            if at <= t {
                if before.is_none_or(|b| b.0 <= at) {
                    before = Some((at, x, y, dead));
                }
            } else if after.is_none_or(|a| a.0 > at) {
                after = Some((at, x, y));
            }
        };
        for f in &self.frames {
            let s = f.spots[i];
            put(f.t, s.x, s.y, false);
        }
        for k in &self.kills {
            if k.killer == Some(i) {
                put(k.t, k.x, k.y, false);
            }
            if k.victim == i {
                put(k.t, k.x, k.y, true);
            }
        }
        let (t0, x0, y0, dead) = before?;
        if dead {
            return None;
        }
        let Some((t1, x1, y1)) = after else {
            return Some((x0, y0));
        };
        let w = (t - t0) as f64 / (t1 - t0).max(1) as f64;
        Some((x0 + w * (x1 - x0), y0 + w * (y1 - y0)))
    }
}

/// Id da lane ("jungle"); vazio fora do Summoner's Rift.
pub fn lane_name(lane: Option<usize>) -> &'static str {
    lane.and_then(|l| LANES.get(l)).copied().unwrap_or("")
}

/// Lugar do mapa, do ponto de vista de um time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Zone {
    Top,
    Middle,
    Bottom,
    River,
    AllyJungle,
    EnemyJungle,
    AllyBase,
    EnemyBase,
}

/// Centro de simetria do Summoner's Rift ×2: `(MIRROR.0 - x, MIRROR.1 - y)` é o ponto do outro lado.
pub const MIRROR: (f64, f64) = (14800.0, 14900.0);

/// O ponto `(x, y)` do ponto de vista do time `team`: espelhado no vermelho (a sua base sempre
/// embaixo à esquerda).
pub fn own_side(team: i64, x: f64, y: f64) -> (f64, f64) {
    if team == 100 {
        (x, y)
    } else {
        (MIRROR.0 - x, MIRROR.1 - y)
    }
}

/// Zona do Summoner's Rift (mesmas contas de `zones.py` do lol-review, validadas com as torres e a
/// posição dos caçadores). Ordem: base, rotas, rio, selva.
pub fn zone(x: f64, y: f64, team: i64) -> Zone {
    const TOP: [(f64, f64); 3] = [(1200.0, 4600.0), (1350.0, 13450.0), (10200.0, 13700.0)];
    const MID: [(f64, f64); 2] = [(3900.0, 3900.0), (10900.0, 11000.0)];
    /// Covis do barão e do dragão.
    const PITS: [(f64, f64); 2] = [(5007.0, 10471.0), (9866.0, 4414.0)];
    const DIAGONAL: f64 = 14850.0;
    let segment = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let w = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (x - (a.0 + w * dx)).hypot(y - (a.1 + w * dy))
    };
    let line = |p: &[(f64, f64)]| {
        p.windows(2)
            .map(|w| segment(w[0], w[1]))
            .fold(f64::MAX, f64::min)
    };
    let blue = team == 100;
    let blue_base = |x: f64, y: f64| x + y < 7400.0 && x.max(y) < 4600.0;
    if blue_base(x, y) {
        return if blue {
            Zone::AllyBase
        } else {
            Zone::EnemyBase
        };
    }
    if blue_base(MIRROR.0 - x, MIRROR.1 - y) {
        return if blue {
            Zone::EnemyBase
        } else {
            Zone::AllyBase
        };
    }
    let bottom = TOP.map(|(px, py)| (MIRROR.0 - px, MIRROR.1 - py));
    let lane = [
        (line(&TOP), 1000.0, Zone::Top),
        (line(&MID), 850.0, Zone::Middle),
        (line(&bottom), 1000.0, Zone::Bottom),
    ]
    .into_iter()
    .filter(|(d, width, _)| d <= width)
    .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, _, zone)) = lane {
        return zone;
    }
    let in_pit = PITS.iter().any(|p| (x - p.0).hypot(y - p.1) <= 1000.0);
    if in_pit || (x + y - DIAGONAL).abs() <= 1300.0 {
        return Zone::River;
    }
    if (x + y < DIAGONAL) == blue {
        Zone::AllyJungle
    } else {
        Zone::EnemyJungle
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    /// Partida inventada: 30 min, cada azul ganha 20 de ouro por minuto a mais. Você é o caçador azul
    /// (participante 2, campeão 102).
    pub(crate) fn details() -> Value {
        let players: Vec<Value> = (1..=10)
            .map(|pid| {
                json!({
                    "participantId": pid, "teamId": if pid <= 5 { 100 } else { 200 },
                    "championId": 100 + pid, "spell1Id": 4, "spell2Id": if pid % 5 == 2 { 11 } else { 14 },
                    "stats": {
                        "win": pid <= 5, "kills": 4, "deaths": 3, "assists": 6, "champLevel": 15,
                        "totalMinionsKilled": 30, "neutralMinionsKilled": 150, "goldEarned": 12000,
                        "totalDamageDealtToChampions": 18000, "totalDamageTaken": 25000, "visionScore": 24,
                        "wardsPlaced": 8, "wardsKilled": 2, "visionWardsBoughtInGame": 1,
                        "item0": 3153, "perk0": 8021, "perkSubStyle": 8300, "gameEndedInEarlySurrender": false
                    },
                    "timeline": {"lane": "NONE", "role": "SUPPORT"}
                })
            })
            .collect();
        json!({
            "gameId": 77, "queueId": 420, "mapId": 11, "gameCreation": 1_790_000_000_000_i64,
            "gameDuration": 1800, "gameVersion": "16.23.1.2", "endOfGameResult": "GameComplete",
            "teams": [
                {"teamId": 100, "bans": [{"championId": 238, "pickTurn": 1}, {"championId": -1, "pickTurn": 2}]},
                {"teamId": 200, "bans": [{"championId": 157, "pickTurn": 6}]}
            ],
            "participants": players,
            "participantIdentities": [{"player": {"gameName": "Fulano", "puuid": "segredo"}}]
        })
    }

    pub(crate) fn timeline(events: Vec<Value>) -> Value {
        let frames: Vec<Value> = (0..=30)
            .map(|m: i64| {
                let parts: serde_json::Map<String, Value> = (1..=10)
                    .map(|pid: i64| {
                        let bonus = if pid <= 5 { 20 } else { 0 };
                        (
                            pid.to_string(),
                            json!({
                                "totalGold": 500 + m * (400 + bonus), "xp": m * 500, "minionsKilled": m * 2,
                                "jungleMinionsKilled": m * 4, "level": 1 + m / 2, "position": {"x": 1000 * pid, "y": 7000}
                            }),
                        )
                    })
                    .collect();
                let now: Vec<&Value> = events
                    .iter()
                    .filter(|e| (int(e, "timestamp") + 59_999) / 60_000 == m)
                    .collect();
                json!({"timestamp": m * 60_000, "participantFrames": parts, "events": now})
            })
            .collect();
        json!({"frames": frames})
    }

    pub(crate) fn kill(t: i64, killer: i64, victim: i64, assists: &[i64]) -> Value {
        json!({"type": "CHAMPION_KILL", "timestamp": t, "killerId": killer, "victimId": victim,
               "assistingParticipantIds": assists, "position": {"x": 3800, "y": 8000}})
    }

    pub(crate) fn monster(t: i64, killer: i64, kind: &str) -> Value {
        json!({"type": "ELITE_MONSTER_KILL", "timestamp": t, "killerId": killer, "monsterType": kind,
               "monsterSubType": "", "teamId": 0})
    }

    #[test]
    fn parses_game_without_names() {
        let tl = timeline(vec![
            kill(300_000, 7, 2, &[8]),
            monster(340_000, 7, "DRAGON"),
            json!({"type": "BUILDING_KILL", "timestamp": 900_000, "killerId": 1, "teamId": 200,
                   "buildingType": "TOWER_BUILDING"}),
        ]);
        let g = Game::parse(&details(), Some(&tl)).unwrap();
        let dump = format!("{g:?}");
        assert!(!dump.contains("Fulano") && !dump.contains("segredo"));
        assert_eq!(
            (g.patch.as_str(), g.remake, g.minutes()),
            ("16.23", false, 30.0)
        );
        let me = g.find(2, 100, 102).unwrap();
        assert_eq!(lane_name(g.players[me].lane), "jungle");
        // Participante errado: vale o campeão no seu time.
        assert_eq!(g.find(9, 100, 102), Some(me));
        assert_eq!(g.players[g.opponent(me).unwrap()].champion, 107);
        assert_eq!(g.players[me].cs, 180);
        assert_eq!(g.bans, [vec![238], vec![157]]);
        assert_eq!(g.kills[0].victim, me);
        assert_eq!(g.objectives[0].team, 200);
        assert_eq!(
            (g.objectives[1].kind, g.objectives[1].team),
            (Objective::Tower, 100)
        );
        // 20 de ouro a mais por minuto por jogador: 10 min = 1000 no time; no meio do minuto, meio caminho.
        assert_eq!(g.team_diff(600_000).0, 1000.0);
        assert_eq!(g.team_diff(630_000).0, 1050.0);
        assert_eq!(g.frame_at(15).unwrap().t, 900_000);
        assert!(g.frame_at(31).is_none());
    }

    #[test]
    fn gold_in_the_pocket_when_the_timeline_has_it() {
        // Formato antigo (sem `currentGold`): nada.
        let g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        assert!(g.frames.iter().all(|f| f.spots[1].current_gold.is_none()));
        // Com o campo (números inventados).
        let mut tl = timeline(Vec::new());
        tl["frames"][3]["participantFrames"]["2"]["currentGold"] = json!(733);
        let g = Game::parse(&details(), Some(&tl)).unwrap();
        assert_eq!(g.frames[3].spots[1].current_gold, Some(733));
        assert_eq!(g.frames[3].spots[0].current_gold, None);
        assert_eq!(g.frames[3].spots[1].gold, 500 + 3 * 420);
    }

    #[test]
    fn position_between_frames_and_dead() {
        let g = Game::parse(&details(), Some(&timeline(vec![kill(330_000, 7, 2, &[])]))).unwrap();
        let (_, y) = g.position(1, 310_000).unwrap();
        assert!((y - (7000.0 + 1000.0 / 3.0)).abs() < 1.0);
        assert_eq!(g.position(1, 340_000), None, "morto até o quadro seguinte");
        assert!(g.position(1, 360_000).is_some());
    }

    #[test]
    fn win_chance_follows_the_lead() {
        let g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        let p = crate::winprob::at(&g, 100, 900_000);
        assert!(p > 0.55 && p < 0.8, "{p}");
        assert!((p + crate::winprob::at(&g, 200, 900_000) - 1.0).abs() < 1e-9);
        assert!((crate::winprob::at(&g, 100, 0) - 0.5).abs() < 0.02);
        let soul = (0..4).map(|i| monster(400_000 + i, 7, "DRAGON")).collect();
        let g2 = Game::parse(&details(), Some(&timeline(soul))).unwrap();
        assert!(crate::winprob::at(&g2, 100, 900_000) < p - 0.2);
    }

    #[test]
    fn zones() {
        assert_eq!(zone(500.0, 500.0, 100), Zone::AllyBase);
        assert_eq!(zone(500.0, 500.0, 200), Zone::EnemyBase);
        assert_eq!(zone(1300.0, 9000.0, 100), Zone::Top);
        assert_eq!(zone(7400.0, 7400.0, 200), Zone::Middle);
        assert_eq!(zone(13500.0, 5000.0, 100), Zone::Bottom);
        // Acampamento do azul no lado azul.
        assert_eq!(zone(3821.0, 8101.0, 100), Zone::AllyJungle);
        assert_eq!(zone(3821.0, 8101.0, 200), Zone::EnemyJungle);
        assert_eq!(zone(9866.0, 4414.0, 100), Zone::River);
    }

    #[test]
    fn rejects_incomplete() {
        assert!(Game::parse(&json!({}), None).is_none());
        assert!(Game::parse(&json!({"participants": []}), None).is_none());
    }
}
