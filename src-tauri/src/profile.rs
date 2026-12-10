//! Tela inicial: o seu elo na solo e na flex ao longo do tempo, o seu histórico e como você se
//! compara com o próximo elo.
//!
//! O cliente só diz o elo de agora e as 20 últimas partidas: a evolução é a que o app vai
//! guardando em `profile.json` (ao lado de `settings.json`), por conta. A chave da conta é um resumo
//! do seu PUUID (o PUUID não é gravado). Só entram dados seus: das outras pessoas da partida fica no
//! máximo o campeão do oponente de rota.

use crate::game::{FLEX_QUEUE, Game, Player, RIFT_MAP, SOLO_QUEUE, is_remake, lane_name, player};
use crate::lola::averages::{Averages, Reference, Stat, next_tier};
use crate::scout::{Rank, int, rank, text};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub const VERSION: u32 = 1;
/// Limites do arquivo (as mais velhas saem).
const MAX_GAMES: usize = 1500;
const MAX_POINTS: usize = 4000;
/// Partidas na tela inicial e nas contas de "como você joga".
const SHOWN: usize = 200;
pub const RECENT: usize = 20;
/// Com menos partidas que isto não há média sua.
const MIN_AVERAGE: usize = 5;

/// Fila ranqueada: "solo" ou "flex".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ladder {
    Solo,
    Flex,
}

impl Ladder {
    pub const ALL: [Self; 2] = [Self::Solo, Self::Flex];
    pub fn of_queue(queue: i64) -> Option<Self> {
        match queue {
            SOLO_QUEUE => Some(Self::Solo),
            FLEX_QUEUE => Some(Self::Flex),
            _ => None,
        }
    }
    pub fn queue_type(self) -> &'static str {
        match self {
            Self::Solo => "RANKED_SOLO_5x5",
            Self::Flex => "RANKED_FLEX_SR",
        }
    }
}

/// Elo como número: 100 por divisão, 400 por elo; do Mestre para cima, só o PDL continua. A
/// divisão V (até 2018, vem do OP.GG) fica 100 abaixo da IV, na altura da I do elo de baixo; no
/// Ferro, que nunca a teve, vale a IV (a escada não tem nada abaixo).
pub fn points(r: &Rank) -> i64 {
    const TIERS: [&str; 8] = [
        "IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER",
    ];
    let tier = TIERS.iter().position(|t| *t == r.tier).unwrap_or(7) as i64;
    let division = if tier < 7 {
        let lowest = if tier == 0 { 4 } else { 5 };
        4 - i64::from(r.division).clamp(1, lowest)
    } else {
        0
    };
    tier * 400 + division * 100 + r.lp
}

/// Um elo lido do cliente.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct RankPoint {
    /// Milissegundos desde 1970.
    pub t: i64,
    pub rank: Rank,
    /// Elo como número (`points`).
    pub points: i64,
}

/// O que a partida valeu (aviso de PDL do cliente no fim dela).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LpChange {
    pub delta: i64,
    pub tier: String,
    pub division: u8,
    pub lp: i64,
}

/// O que só o detalhe e a timeline da partida dão.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Detail {
    /// Participação em abates e parte do dano do time (0 a 1).
    pub kp: f64,
    pub damage_share: f64,
    /// Campeão do oponente de rota (0 = não há).
    pub opponent: i64,
    pub cs10: Option<i64>,
    /// Contra o oponente de rota.
    pub gold_diff15: Option<i64>,
    pub cs_diff10: Option<i64>,
    /// Fatos para o progresso (`progress.rs`); só no Rift com a timeline.
    pub facts: Option<crate::progress::Facts>,
}

/// Uma partida sua.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Line {
    pub id: i64,
    pub created: i64,
    pub queue: i64,
    pub map: i64,
    pub duration: i64,
    pub patch: String,
    pub remake: bool,
    pub win: bool,
    pub champion: i64,
    /// Vazia fora do Summoner's Rift.
    pub lane: String,
    pub pid: i64,
    pub team: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub cs: i64,
    pub gold: i64,
    pub damage: i64,
    pub taken: i64,
    pub vision: i64,
    pub level: i64,
    pub items: Vec<i64>,
    pub spells: Vec<i64>,
    pub keystone: i64,
    pub sub_style: i64,
    pub lp: Option<LpChange>,
    pub detail: Option<Detail>,
    /// A mesma partida no OP.GG (com a opção ligada), para o link da página dela.
    pub opgg: Option<OpGgLink>,
    /// O cliente respondeu 404 ao detalhe ou à timeline dela (`career::fetch`): o `fill` não a lê
    /// de novo. Erro passageiro ou cliente fechado nunca marcam.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
}

/// O que leva à página de uma partida sua no OP.GG: o id dele e o fim da partida (ms), como ele dá.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct OpGgLink {
    pub id: String,
    pub end: i64,
}

/// Diferença máxima entre o fim da partida no cliente (início + duração) e no OP.GG.
const SAME_END: i64 = 15_000;

impl Line {
    fn new(id: i64, p: &Player) -> Self {
        Self {
            id,
            win: p.win,
            champion: p.champion,
            pid: p.pid,
            team: p.team,
            kills: p.kills,
            deaths: p.deaths,
            assists: p.assists,
            cs: p.cs,
            gold: p.gold,
            damage: p.damage,
            taken: p.taken,
            vision: p.vision,
            level: p.level,
            items: p.items.to_vec(),
            spells: p.spells.to_vec(),
            keystone: p.keystone,
            sub_style: p.sub_style,
            lane: lane_name(p.lane).into(),
            ..Default::default()
        }
    }

    /// Do detalhe da partida (com a timeline, se veio).
    pub fn from_game(g: &Game, me: usize) -> Self {
        let p = &g.players[me];
        let team = |f: fn(&Player) -> i64| -> i64 {
            g.players
                .iter()
                .filter(|x| x.team == p.team)
                .map(f)
                .sum::<i64>()
                .max(1)
        };
        let foe = g.opponent(me);
        let at = |minute: i64, f: fn(&crate::game::Spot) -> i64| {
            let spots = &g.frame_at(minute)?.spots;
            Some((f(&spots[me]), foe.map(|i| f(&spots[me]) - f(&spots[i]))))
        };
        let cs10 = at(10, |s| s.cs);
        Self {
            created: g.created,
            queue: g.queue,
            map: g.map,
            duration: g.duration,
            patch: g.patch.clone(),
            remake: g.remake,
            detail: Some(Detail {
                kp: (p.kills + p.assists) as f64 / team(|x| x.kills) as f64,
                damage_share: p.damage as f64 / team(|x| x.damage) as f64,
                opponent: foe.map_or(0, |i| g.players[i].champion),
                cs10: cs10.map(|x| x.0),
                cs_diff10: cs10.and_then(|x| x.1),
                gold_diff15: at(15, |s| s.gold).and_then(|x| x.1),
                facts: crate::progress::facts(g, me),
            }),
            ..Self::new(g.id, p)
        }
    }

    /// Total seu na partida.
    pub fn total(&self, stat: Stat) -> f64 {
        let n = match stat {
            Stat::Cs => self.cs,
            Stat::Gold => self.gold,
            Stat::Damage => self.damage,
            Stat::Takedowns => self.kills + self.assists,
            Stat::Deaths => self.deaths,
            Stat::Vision => self.vision,
        };
        n as f64
    }

    pub fn minutes(&self) -> f64 {
        (self.duration as f64 / 60.0).max(1.0)
    }

    pub fn ladder(&self) -> Option<Ladder> {
        Ladder::of_queue(self.queue)
    }

    pub fn rift(&self) -> bool {
        self.map == RIFT_MAP && !self.lane.is_empty()
    }
}

/// As suas partidas de `/lol-match-history/v1/products/lol/current-summoner/matches` (cada uma traz
/// só você). Treino e outras personalizadas ficam de fora.
pub fn parse_history(v: &Value) -> Vec<Line> {
    let games = &v["games"];
    if int(games, "gameIndexBegin") > 0 {
        return Vec::new();
    }
    games["games"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let [p] = g.get("participants")?.as_array()?.as_slice() else {
                return None;
            };
            let mut me = player(p);
            let (id, map) = (int(g, "gameId"), int(g, "mapId"));
            if id <= 0 || me.champion <= 0 || text(g, "gameType") == "CUSTOM_GAME" {
                return None;
            }
            if map != RIFT_MAP {
                me.lane = None;
            }
            Some(Line {
                created: int(g, "gameCreation"),
                queue: int(g, "queueId"),
                map,
                duration: int(g, "gameDuration"),
                patch: crate::game::patch(text(g, "gameVersion")),
                remake: is_remake(g, &p["stats"]),
                ..Line::new(id, &me)
            })
        })
        .collect()
}

/// Onde uma temporada acabou (as datas que separam a evolução em temporadas).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct SeasonEnd {
    /// Temporada no OP.GG (31 = 2025); 0 = vista só pelo cliente (o número dele é outro).
    pub id: i64,
    /// Milissegundos desde 1970.
    pub end: i64,
}

/// O que o cliente diz da temporada (`current-ranked-stats`): sem PDL nem data nos picos.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ClientSeason {
    /// Número da temporada no cliente e quando ela acaba (0 = não se sabe).
    pub id: i64,
    pub end: i64,
    /// Por fila: o pico desta temporada, e o fim e o pico da passada.
    pub peak: BTreeMap<Ladder, Rank>,
    pub last_end: BTreeMap<Ladder, Rank>,
    pub last_peak: BTreeMap<Ladder, Rank>,
}

/// Junta a temporada lida do cliente: quando o número dela muda, o fim da anterior vira um limite.
fn client_season(a: &mut Account, stats: &Value, t: i64) {
    let season = &stats["seasons"][Ladder::Solo.queue_type()];
    let id = int(season, "currentSeasonId");
    let end = int(season, "currentSeasonEnd");
    if id > 0 {
        if a.season.id > 0 && a.season.id != id && a.season.end > 0 {
            let end = a.season.end.min(t);
            a.import_seasons(&[SeasonEnd { id: 0, end }]);
        }
        a.season.id = id;
        a.season.end = end;
    }
    let read = |q: &Value, tier: &str, division: &str| -> Option<Rank> {
        let tier = text(q, tier);
        let ranked = crate::opgg::known_tier(tier);
        let apex = matches!(tier, "MASTER" | "GRANDMASTER" | "CHALLENGER");
        let division = match text(q, division) {
            _ if apex => 0,
            "I" => 1,
            "II" => 2,
            "III" => 3,
            "IV" => 4,
            _ => return None,
        };
        ranked.then(|| Rank {
            tier: tier.into(),
            division,
            ..Default::default()
        })
    };
    for ladder in Ladder::ALL {
        let q = &stats["queueMap"][ladder.queue_type()];
        let set = |map: &mut BTreeMap<Ladder, Rank>, r: Option<Rank>| match r {
            Some(r) => {
                map.insert(ladder, r);
            }
            None => {
                map.remove(&ladder);
            }
        };
        if q.is_object() {
            set(
                &mut a.season.peak,
                read(q, "highestTier", "highestDivision"),
            );
            let last_end = read(q, "previousSeasonEndTier", "previousSeasonEndDivision");
            set(&mut a.season.last_end, last_end);
            let last_peak = read(
                q,
                "previousSeasonHighestTier",
                "previousSeasonHighestDivision",
            );
            set(&mut a.season.last_peak, last_peak);
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Account {
    pub name: String,
    pub tag: String,
    /// Região do cliente ("BR"): o OP.GG é consultado com ela também com o cliente fechado.
    pub region: String,
    pub icon: i64,
    pub level: i64,
    /// Elo lido por fila, do mais velho para o mais novo (só quando muda).
    pub ranks: BTreeMap<Ladder, Vec<RankPoint>>,
    /// Da mais nova para a mais velha.
    pub games: Vec<Line>,
    /// Fins das temporadas passadas (OP.GG e trocas vistas no cliente), do mais velho ao mais novo.
    pub seasons: Vec<SeasonEnd>,
    /// Temporada atual no OP.GG (0 = não se sabe).
    pub current_season: i64,
    pub season: ClientSeason,
    /// Pilares do foco e desde quando valem (`progress.rs`).
    pub focus: Vec<crate::progress::FocusChoice>,
    /// Quando o foco foi escolhido (ms; 0 = antes deste campo). O `since` de cada pilar não serve:
    /// o que continua na troca guarda o de antes. A cópia do histórico (`absorb`) junta por ele.
    pub focus_at: i64,
}

/// Duas datas de fim tão perto uma da outra são da mesma temporada.
const SAME_SEASON: i64 = 4 * 86_400_000;

impl Account {
    /// Junta fins de temporada. O do OP.GG (com número) fica no lugar de um do cliente perto dele.
    pub fn import_seasons(&mut self, found: &[SeasonEnd]) -> bool {
        let before = self.seasons.clone();
        for f in found {
            let near = |s: &SeasonEnd| (s.end - f.end).abs() < SAME_SEASON;
            if let Some(s) = self
                .seasons
                .iter_mut()
                .find(|s| (f.id > 0 && s.id == f.id) || near(s))
            {
                if f.id > 0 {
                    *s = *f;
                }
            } else {
                self.seasons.push(*f);
            }
        }
        self.seasons.sort_by_key(|s| s.end);
        self.seasons.dedup_by(|b, a| b.id > 0 && a.id == b.id);
        self.seasons != before
    }

    /// Guarda o elo lido agora, se mudou desde o último.
    pub fn record_rank(&mut self, ladder: Ladder, r: &Rank, t: i64) -> bool {
        let list = self.ranks.entry(ladder).or_default();
        if list.last().is_some_and(|p| p.rank == *r) {
            return false;
        }
        list.push(RankPoint {
            t,
            points: points(r),
            rank: r.clone(),
        });
        let extra = list.len().saturating_sub(MAX_POINTS);
        list.drain(..extra);
        true
    }

    /// Junta registros de fora (o `lp_histories` do OP.GG) à evolução guardada: entram os que
    /// não estão lá, na ordem do tempo, e elos iguais seguidos viram um só (fica o que tem vitórias
    /// e derrotas, que é o lido do cliente). O último continua sendo o do cliente, se é o mais novo.
    pub fn import_ranks(&mut self, ladder: Ladder, found: &[(i64, Rank)]) -> bool {
        let list = self.ranks.entry(ladder).or_default();
        let before = list.clone();
        for (t, r) in found {
            if !list.iter().any(|p| p.t == *t) {
                list.push(RankPoint {
                    t: *t,
                    points: points(r),
                    rank: r.clone(),
                });
            }
        }
        list.sort_by_key(|p| p.t);
        let same = |a: &Rank, b: &Rank| (&a.tier, a.division, a.lp) == (&b.tier, b.division, b.lp);
        let known = |r: &Rank| r.wins + r.losses > 0;
        let mut out: Vec<RankPoint> = Vec::with_capacity(list.len());
        for p in list.drain(..) {
            match out.last_mut() {
                Some(last) if same(&last.rank, &p.rank) => {
                    if known(&p.rank) && !known(&last.rank) {
                        last.rank = p.rank;
                    }
                }
                _ => out.push(p),
            }
        }
        let extra = out.len().saturating_sub(MAX_POINTS);
        out.drain(..extra);
        *list = out;
        *list != before
    }

    pub fn rank(&self, ladder: Ladder) -> Option<&Rank> {
        Some(&self.ranks.get(&ladder)?.last()?.rank)
    }

    /// Junta uma partida lida do cliente sem perder o que já se sabia dela. Mudou algo, refaz a
    /// regra ativa de cada partida (`history::settle`): ela depende das mais velhas.
    pub fn merge(&mut self, line: Line) -> bool {
        let changed = self.put(line);
        if changed {
            crate::history::settle(&mut self.games);
        }
        changed
    }

    fn put(&mut self, mut line: Line) -> bool {
        match self.games.iter_mut().find(|g| g.id == line.id) {
            Some(old) => {
                line.lp = line.lp.or_else(|| old.lp.clone());
                line.opgg = line.opgg.or_else(|| old.opgg.clone());
                line.gone |= old.gone;
                // O histórico do cliente não tem o detalhe, e a lane dele é um palpite.
                if line.detail.is_none() && old.detail.is_some() {
                    line.detail.clone_from(&old.detail);
                    line.lane.clone_from(&old.lane);
                }
                // Lida de novo sem a timeline: os fatos de antes continuam valendo.
                if let (Some(new), Some(was)) = (line.detail.as_mut(), old.detail.as_ref())
                    && new.facts.is_none()
                {
                    new.facts.clone_from(&was.facts);
                }
                // A regra do foco que a análise mostrou (`set_game_focus`) vence a dos fatos
                // refeitos, que não têm a referência do elo.
                if let (Some(new), Some(was)) = (
                    line.detail.as_mut().and_then(|d| d.facts.as_mut()),
                    old.detail.as_ref().and_then(|d| d.facts.as_ref()),
                ) {
                    if was.focus.is_some() {
                        new.focus.clone_from(&was.focus);
                    }
                    // A regra ativa vem das outras partidas (`history::settle`), não da releitura.
                    if new.rule.is_none() {
                        new.rule.clone_from(&was.rule);
                        new.rule_kept = was.rule_kept;
                    }
                }
                let changed = *old != line;
                *old = line;
                changed
            }
            None => {
                self.games.push(line);
                self.games.sort_by_key(|g| std::cmp::Reverse(g.created));
                self.games.truncate(MAX_GAMES);
                true
            }
        }
    }

    pub fn line(&self, id: i64) -> Option<&Line> {
        self.games.iter().find(|g| g.id == id)
    }

    /// Junta a mesma conta vinda de outro PC (cópia do histórico, `backup.rs`). As partidas não
    /// mudam depois de terminadas: entram as que faltam e, das duas cópias de uma, fica a mais
    /// completa (com o detalhe, com fatos de versão mais nova), sem perder o PdL e o link do OP.GG
    /// da outra. O elo junta pela data; o foco que vale é o que o jogador escolheu por último.
    pub fn absorb(&mut self, other: Account) -> bool {
        let before = self.clone();
        // O foco que o jogador escolheu vence o que o app sugeriu; entre dois do mesmo tipo, o
        // escolhido por último (`focus_at`).
        let rank = |a: &Account| (a.focus.iter().any(|c| !c.suggested), a.focus_at);
        let take_focus = !other.focus.is_empty() && rank(&other) > rank(self);
        let fill = |mine: &mut String, theirs: String| {
            if mine.is_empty() {
                *mine = theirs;
            }
        };
        fill(&mut self.name, other.name);
        fill(&mut self.tag, other.tag);
        fill(&mut self.region, other.region);
        if self.icon == 0 {
            self.icon = other.icon;
        }
        self.level = self.level.max(other.level);
        for line in other.games {
            match self.games.iter_mut().find(|g| g.id == line.id) {
                Some(mine) if richness(mine) >= richness(&line) => {
                    // A regra do foco que a análise mostrou no outro PC (`set_game_focus`) fica.
                    let their_focus = line
                        .detail
                        .as_ref()
                        .and_then(|d| d.facts.as_ref())
                        .and_then(|f| f.focus.clone());
                    if let Some(f) = mine.detail.as_mut().and_then(|d| d.facts.as_mut())
                        && f.focus.is_none()
                    {
                        f.focus = their_focus;
                    }
                    mine.lp = mine.lp.take().or(line.lp);
                    mine.opgg = mine.opgg.take().or(line.opgg);
                    mine.gone |= line.gone;
                }
                _ => {
                    self.put(line);
                }
            }
        }
        for (ladder, points) in other.ranks {
            let found: Vec<(i64, Rank)> = points.into_iter().map(|p| (p.t, p.rank)).collect();
            self.import_ranks(ladder, &found);
        }
        self.import_seasons(&other.seasons);
        self.current_season = self.current_season.max(other.current_season);
        if other.season.id > self.season.id {
            self.season = other.season;
        }
        if take_focus {
            self.focus = other.focus;
            self.focus_at = other.focus_at;
        }
        let changed = *self != before;
        if changed {
            crate::history::settle(&mut self.games);
        }
        changed
    }

    /// Guarda nos fatos da partida `id` a regra do foco que a análise mostrou
    /// (`Facts::focus`). `false` = nada mudou (sem a partida, sem os fatos ou a mesma regra).
    pub fn set_game_focus(&mut self, id: i64, rule: Option<&str>) -> bool {
        let facts = self
            .games
            .iter_mut()
            .find(|g| g.id == id)
            .and_then(|g| g.detail.as_mut())
            .and_then(|d| d.facts.as_mut());
        match facts {
            Some(f) if f.focus.as_deref() != rule => {
                f.focus = rule.map(str::to_string);
                // O foco desta vira a regra ativa das mais novas.
                crate::history::settle(&mut self.games);
                true
            }
            _ => false,
        }
    }

    /// Marca a partida `id` como perdida no cliente (`Line::gone`). `false` = nada mudou.
    pub fn mark_gone(&mut self, id: i64) -> bool {
        match self.games.iter_mut().find(|g| g.id == id) {
            Some(g) if !g.gone => {
                g.gone = true;
                true
            }
            _ => false,
        }
    }

    /// Põe o aviso de PDL na partida `id` guardada. `false` = ela não está aqui (nada muda).
    pub fn set_lp(&mut self, id: i64, lp: LpChange) -> bool {
        match self.games.iter_mut().find(|g| g.id == id) {
            Some(g) => {
                g.lp = Some(lp);
                true
            }
            None => false,
        }
    }

    /// Liga as suas partidas às do OP.GG pelo fim e pela duração (o id dele não é o do cliente).
    /// Uma partida do OP.GG vai para uma só daqui; as que já têm o link ficam como estão.
    pub fn link_opgg(&mut self, found: &[crate::opgg::OpGgGame]) -> bool {
        let mut changed = false;
        for f in found {
            let taken = self
                .games
                .iter()
                .any(|g| g.opgg.as_ref().is_some_and(|o| o.id == f.id));
            if taken {
                continue;
            }
            let same = |g: &&mut Line| {
                g.opgg.is_none()
                    && (g.created + g.duration * 1000 - f.end).abs() <= SAME_END
                    && (g.duration - f.duration).abs() <= 3
            };
            if let Some(g) = self.games.iter_mut().find(same) {
                g.opgg = Some(OpGgLink {
                    id: f.id.clone(),
                    end: f.end,
                });
                changed = true;
            }
        }
        changed
    }

    /// O link da partida no OP.GG (precisa da região, que vem do cliente uma vez).
    pub fn opgg_url(&self, id: i64) -> Option<String> {
        let link = self.line(id)?.opgg.as_ref()?;
        crate::lineup::opgg_match_url(&self.region, &self.name, &self.tag, &link.id, link.end)
    }

    /// Elo que vale para a partida: o da fila dela; nas outras filas, o da solo e depois o da flex.
    pub fn tier_for(&self, queue: i64) -> &str {
        let order = match Ladder::of_queue(queue) {
            Some(Ladder::Flex) => [Ladder::Flex, Ladder::Solo],
            _ => [Ladder::Solo, Ladder::Flex],
        };
        order
            .into_iter()
            .find_map(|l| self.rank(l))
            .map_or("", |r| r.tier.as_str())
    }

    /// As suas médias nas partidas recentes parecidas com `like` (mesma lane; fora do Rift, mesmo
    /// mapa), sem ela, levadas para a duração dela. `None` = poucas partidas.
    pub fn usual(&self, like: &Line) -> Option<Usual> {
        let list: Vec<&Line> = self
            .games
            .iter()
            .filter(|g| g.id != like.id && !g.remake && g.map == like.map && g.lane == like.lane)
            .take(RECENT)
            .collect();
        (list.len() >= MIN_AVERAGE).then(|| Usual::of(&list, like.minutes()))
    }
}

/// Suas médias: totais numa partida desta duração; participações de 0 a 1.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usual {
    pub games: usize,
    totals: [f64; STATS.len()],
    pub kp: Option<f64>,
    pub damage_share: Option<f64>,
}

const STATS: [Stat; 6] = [
    Stat::Cs,
    Stat::Gold,
    Stat::Damage,
    Stat::Takedowns,
    Stat::Deaths,
    Stat::Vision,
];

impl Usual {
    fn of(list: &[&Line], minutes: f64) -> Self {
        let details: Vec<&Detail> = list.iter().filter_map(|g| g.detail.as_ref()).collect();
        let mean = |f: fn(&Detail) -> f64| {
            (details.len() >= MIN_AVERAGE)
                .then(|| details.iter().map(|d| f(d)).sum::<f64>() / details.len() as f64)
        };
        Self {
            games: list.len(),
            totals: STATS.map(|s| {
                let sum: f64 = list
                    .iter()
                    .map(|g| s.scale(g.total(s), g.minutes(), minutes))
                    .sum();
                sum / list.len() as f64
            }),
            kp: mean(|d| d.kp),
            damage_share: mean(|d| d.damage_share),
        }
    }

    /// Seu total médio, na duração pedida.
    pub fn expected(&self, stat: Stat) -> f64 {
        self.totals[STATS.iter().position(|s| *s == stat).unwrap_or(0)]
    }
}

/// Quanto uma cópia da partida sabe: com o detalhe, e com fatos de versão mais nova.
fn richness(l: &Line) -> (bool, i16) {
    let facts = l.detail.as_ref().and_then(|d| d.facts.as_ref());
    (l.detail.is_some(), facts.map_or(-1, |f| i16::from(f.v)))
}

/// Por que um histórico de fora não entra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Não é um histórico do app.
    Unreadable,
    /// De uma versão mais nova do app: não sobrescreve nada.
    Newer,
}

/// O arquivo.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Store {
    pub version: u32,
    /// Conta da última conexão (a que aparece com o cliente fechado).
    pub last: String,
    pub accounts: BTreeMap<String, Account>,
}

/// Resumo do seu PUUID (FNV-1a de 64 bits): separa as contas sem gravá-lo.
pub fn account_key(puuid: &str) -> String {
    let hash = puuid.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

impl Store {
    /// Lê um histórico (o `profile.json`, um exportado ou o de outro PC) sem mexer em nada.
    pub fn parse(bytes: &[u8]) -> Result<Self, Refused> {
        let v: Value = serde_json::from_slice(bytes).map_err(|_| Refused::Unreadable)?;
        let version = v.get("version").and_then(Value::as_u64).unwrap_or(0);
        if version > u64::from(VERSION) {
            return Err(Refused::Newer);
        }
        if !v.get("accounts").is_some_and(Value::is_object) {
            return Err(Refused::Unreadable);
        }
        let mut s: Self = serde_json::from_value(v).map_err(|_| Refused::Unreadable)?;
        // O número vem do elo: refeito para o que foi guardado com a conta antiga.
        for a in s.accounts.values_mut() {
            for p in a.ranks.values_mut().flatten() {
                p.points = points(&p.rank);
            }
        }
        Ok(s)
    }

    /// Junta as contas de outro histórico (`Account::absorb`). A conta atual não muda.
    pub fn absorb(&mut self, other: Store) -> bool {
        let mut changed = false;
        for (key, account) in other.accounts {
            match self.accounts.get_mut(&key) {
                Some(mine) => changed |= mine.absorb(account),
                None => {
                    self.accounts.insert(key, account);
                    changed = true;
                }
            }
        }
        if self.last.is_empty() && !other.last.is_empty() {
            self.last = other.last;
        }
        changed
    }

    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        match Self::parse(&bytes) {
            Ok(s) => s,
            Err(_) => {
                // Estragado ou de uma versão mais nova do app: a próxima gravação não apaga a
                // evolução guardada, que não dá para buscar de novo.
                let _ = std::fs::copy(path, path.with_extension("json.old"));
                Self::default()
            }
        }
    }

    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        self.version = VERSION;
        crate::assets::write_atomic(path, &serde_json::to_vec(self).unwrap_or_default())
    }

    pub fn current(&self) -> Option<&Account> {
        self.accounts.get(&self.last)
    }

    pub fn current_mut(&mut self) -> Option<&mut Account> {
        self.accounts.get_mut(&self.last)
    }

    /// Conta logada no cliente (`/lol-summoner/v1/current-summoner`): passa a ser a atual.
    pub fn log_in(&mut self, me: &Value) -> Option<&mut Account> {
        let puuid = text(me, "puuid");
        if puuid.is_empty() {
            return None;
        }
        self.last = account_key(puuid);
        let a = self.accounts.entry(self.last.clone()).or_default();
        a.name = text(me, "gameName").into();
        a.tag = text(me, "tagLine").into();
        a.icon = int(me, "profileIconId");
        a.level = int(me, "summonerLevel");
        Some(a)
    }
}

/// Guarda o elo das duas filas e o que o cliente diz da temporada
/// (`/lol-ranked/v1/current-ranked-stats`).
pub fn record_ranks(a: &mut Account, stats: &Value, t: i64) {
    for ladder in Ladder::ALL {
        if let Some(r) = rank(stats, ladder.queue_type()) {
            a.record_rank(ladder, &r, t);
        }
    }
    client_season(a, stats, t);
}

/// Aviso de PDL do fim da partida (`/lol-ranked/v1/current-lp-change-notification`), se é o dela.
pub fn parse_lp(v: &Value, game: i64) -> Option<LpChange> {
    if int(v, "gameId") != game || game <= 0 {
        return None;
    }
    let division = match text(v, "division") {
        "I" => 1,
        "II" => 2,
        "III" => 3,
        "IV" => 4,
        _ => 0,
    };
    Some(LpChange {
        delta: int(v, "leaguePointsDelta"),
        tier: text(v, "tier").into(),
        division,
        lp: int(v, "leaguePoints"),
    })
}

/// O que a tela inicial mostra.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    pub name: String,
    pub tag: String,
    pub icon: i64,
    pub level: i64,
    pub ranks: BTreeMap<Ladder, Vec<RankPoint>>,
    pub games: Vec<Line>,
    pub seasons: Vec<SeasonEnd>,
    pub current_season: i64,
    pub season: ClientSeason,
    /// Partidas guardadas com o aviso de PDL, para a tela do elo (todas, não só as `SHOWN`).
    pub lp_games: Vec<LpGame>,
    /// Pontos da partida que se repetem nas suas últimas partidas do Rift.
    pub recurring: Vec<crate::review::Habit>,
    /// A regra ativa para a próxima partida, na rota mais jogada nas 20 últimas do Rift, e em quantas
    /// das partidas desde que ela é a ativa ela foi cumprida (`history::next_rule`, a mesma conta do
    /// "Seu plano").
    pub rule: Option<crate::history::PlanRule>,
}

/// Uma ranqueada com o aviso de PDL: um ponto da evolução.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LpGame {
    /// Quando acabou (ms).
    pub t: i64,
    pub queue: i64,
    pub champion: i64,
    pub win: bool,
    pub lp: LpChange,
}

impl Home {
    pub fn of(a: &Account) -> Self {
        let lp_games = a
            .games
            .iter()
            .filter(|g| g.ladder().is_some() && !g.remake)
            .filter_map(|g| {
                let lp = g.lp.clone().filter(|lp| !lp.tier.is_empty())?;
                Some(LpGame {
                    t: g.created + g.duration * 1000,
                    queue: g.queue,
                    champion: g.champion,
                    win: g.win,
                    lp,
                })
            })
            .collect();
        Self {
            name: a.name.clone(),
            tag: a.tag.clone(),
            icon: a.icon,
            level: a.level,
            ranks: a.ranks.clone(),
            games: a
                .games
                .iter()
                .take(SHOWN)
                .map(|g| {
                    // As mortes de cada partida são do plano da seleção: a inicial não usa.
                    let mut g = g.clone();
                    if let Some(f) = g.detail.as_mut().and_then(|d| d.facts.as_mut()) {
                        f.deaths_log = None;
                    }
                    g
                })
                .collect(),
            seasons: a.seasons.clone(),
            current_season: a.current_season,
            season: a.season.clone(),
            lp_games,
            recurring: crate::review::recurring(&a.games),
            rule: crate::history::next_rule(&a.games, crate::history::rule_lane(None, &a.games)),
        }
    }
}

/// Uma métrica sua contra o próximo elo, nas partidas recentes.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub id: &'static str,
    /// Suas taxas por minuto e as da referência (mesmos campeões, mesmas partidas).
    pub mine: f64,
    pub reference: f64,
    /// Diferença em fração da referência e o erro padrão dela (pela variação entre as partidas).
    pub diff: f64,
    pub error: f64,
    /// Menos é melhor (mortes).
    pub lower_better: bool,
    /// A diferença passa de 2 erros padrão: dificilmente é só sorte.
    pub sure: bool,
}

/// Você contra o próximo elo numa fila.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Compare {
    /// Elo da referência ("platinum").
    pub tier: String,
    /// Partidas recentes na fila e quantas entraram na conta (as dos campeões com referência).
    pub games: usize,
    pub used: usize,
    pub gaps: Vec<Gap>,
}

/// Métricas comparáveis com o lolalytics.
const METRICS: [(&str, Stat); 5] = [
    ("cs", Stat::Cs),
    ("gold", Stat::Gold),
    ("damage", Stat::Damage),
    ("takedowns", Stat::Takedowns),
    ("deaths", Stat::Deaths),
];

impl Account {
    /// Ranqueadas recentes da fila que valem para a comparação.
    pub fn recent(&self, ladder: Ladder) -> Vec<&Line> {
        self.games
            .iter()
            .filter(|g| g.ladder() == Some(ladder) && !g.remake && g.rift())
            .take(RECENT)
            .collect()
    }

    /// Elo da referência da fila (o próximo).
    pub fn target(&self, ladder: Ladder) -> &'static str {
        next_tier(self.rank(ladder).map_or("", |r| r.tier.as_str()))
    }

    /// `(campeão, lane)` das ranqueadas recentes, dos mais jogados para os menos.
    pub fn combos(&self, ladder: Ladder) -> Vec<(i64, String)> {
        let mut count: BTreeMap<(i64, String), usize> = BTreeMap::new();
        for g in self.recent(ladder) {
            *count.entry((g.champion, g.lane.clone())).or_default() += 1;
        }
        let mut list: Vec<_> = count.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        list.into_iter().map(|(k, _)| k).collect()
    }

    /// Compara as ranqueadas recentes com a referência de cada campeão.
    pub fn compare(&self, ladder: Ladder, refs: &BTreeMap<(i64, String), Reference>) -> Compare {
        let recent = self.recent(ladder);
        let pairs: Vec<(&Line, &Averages)> = recent
            .iter()
            .filter_map(|g| {
                let r = refs.get(&(g.champion, g.lane.clone()))?;
                Some((*g, &r.averages))
            })
            .collect();
        let n = pairs.len() as f64;
        let gaps = if pairs.len() < MIN_AVERAGE {
            Vec::new()
        } else {
            METRICS
                .iter()
                .filter_map(|(id, stat)| {
                    // O que a referência teria feito em cada partida, na duração dela.
                    let expected: Option<Vec<f64>> = pairs
                        .iter()
                        .map(|(g, a)| a.expected(*stat, g.minutes()))
                        .collect();
                    let expected = expected?;
                    let reference: f64 = expected.iter().sum();
                    let mine: f64 = pairs.iter().map(|(g, _)| g.total(*stat)).sum();
                    let minutes: f64 = pairs.iter().map(|(g, _)| g.minutes()).sum();
                    // Razão dos totais, com o erro padrão do estimador de razão.
                    let ratio = mine / reference;
                    let squares: f64 = pairs
                        .iter()
                        .zip(&expected)
                        .map(|((g, _), e)| (g.total(*stat) - ratio * e).powi(2))
                        .sum();
                    let diff = ratio - 1.0;
                    let error = (squares / (n * (n - 1.0))).sqrt() / (reference / n);
                    Some(Gap {
                        id,
                        mine: mine / minutes,
                        reference: reference / minutes,
                        diff,
                        error,
                        lower_better: *stat == Stat::Deaths,
                        sure: diff.abs() > 2.0 * error && diff.abs() >= 0.02,
                    })
                })
                .collect()
        };
        Compare {
            tier: self.target(ladder).into(),
            games: recent.len(),
            used: pairs.len(),
            gaps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::{details, kill, timeline};
    use serde_json::json;

    fn gold(division: u8, lp: i64) -> Rank {
        Rank {
            tier: "GOLD".into(),
            division,
            lp,
            wins: 10,
            losses: 8,
        }
    }

    fn line(id: i64, win: bool) -> Line {
        Line {
            id,
            created: id,
            queue: SOLO_QUEUE,
            map: RIFT_MAP,
            duration: 1800,
            win,
            champion: 91,
            lane: "jungle".into(),
            kills: 6,
            assists: 6,
            deaths: 6,
            cs: 180,
            gold: 12000,
            damage: 20000,
            ..Default::default()
        }
    }

    #[test]
    fn home_has_the_active_rule_of_the_main_lane() {
        // Sem partidas, sem regra (e a chave vai para a janela como `null`).
        let empty = serde_json::to_value(Home::of(&Account::default())).unwrap();
        assert!(empty["rule"].is_null());
        // A partida mais nova saiu com o foco "ganancioso": vira a regra da próxima, na selva.
        let mut g = line(1, false);
        g.detail = Some(Detail {
            facts: Some(crate::progress::Facts {
                focus: Some("greedy".into()),
                ..Default::default()
            }),
            ..Default::default()
        });
        let a = Account {
            games: vec![g, line(2, true)],
            ..Default::default()
        };
        let home = serde_json::to_value(Home::of(&a)).unwrap();
        assert_eq!(home["rule"]["rule"], "greedy");
        assert!(home["rule"]["games"].is_u64() && home["rule"]["kept"].is_u64());
    }

    #[test]
    fn points_are_continuous() {
        assert_eq!(points(&gold(4, 0)), 1200);
        assert_eq!(points(&gold(1, 99)), 1599);
        let of = |tier: &str, division, lp| {
            points(&Rank {
                tier: tier.into(),
                division,
                lp,
                ..Default::default()
            })
        };
        assert_eq!(of("PLATINUM", 4, 0), 1600);
        // A V das temporadas até 2018: 100 abaixo da IV.
        assert_eq!(of("SILVER", 4, 0), 800);
        assert_eq!(of("SILVER", 5, 0), 700);
        assert_eq!(of("SILVER", 5, 40), 740);
        assert_eq!(of("IRON", 5, 0), of("IRON", 4, 0));
        assert_eq!(of("DIAMOND", 1, 100), of("MASTER", 0, 0));
        assert_eq!(of("CHALLENGER", 0, 900), 3700);
    }

    #[test]
    fn records_rank_only_when_it_changes() {
        let mut a = Account::default();
        assert!(a.record_rank(Ladder::Solo, &gold(3, 68), 1));
        assert!(!a.record_rank(Ladder::Solo, &gold(3, 68), 2));
        assert!(a.record_rank(Ladder::Solo, &gold(3, 96), 3));
        assert_eq!(a.ranks[&Ladder::Solo].len(), 2);
        assert_eq!(a.target(Ladder::Solo), "platinum");
        assert_eq!(a.target(Ladder::Flex), "silver");
        assert_eq!(a.tier_for(FLEX_QUEUE), "GOLD", "sem flex vale a solo");
    }

    #[test]
    fn imports_the_older_evolution() {
        let mut a = Account::default();
        a.record_rank(Ladder::Solo, &gold(3, 68), 1000);
        let bare = |division, lp| Rank {
            wins: 0,
            losses: 0,
            ..gold(division, lp)
        };
        // Dois registros mais velhos e um igual ao do cliente, um pouco antes dele.
        let found = [(100, bare(4, 10)), (500, bare(3, 20)), (900, bare(3, 68))];
        assert!(a.import_ranks(Ladder::Solo, &found));
        let list = &a.ranks[&Ladder::Solo];
        assert_eq!(
            list.iter().map(|p| p.t).collect::<Vec<_>>(),
            [100, 500, 900]
        );
        assert_eq!(
            list[2].rank,
            gold(3, 68),
            "o igual fica com as vitórias do cliente"
        );
        assert_eq!(a.rank(Ladder::Solo), Some(&gold(3, 68)));
        assert!(!a.import_ranks(Ladder::Solo, &found), "de novo, nada muda");
        // O cliente lê o mesmo elo depois: não vira outro ponto.
        assert!(!a.record_rank(Ladder::Solo, &gold(3, 68), 2000));
    }

    #[test]
    fn history_keeps_only_you() {
        let entry = |id: i64, kind: &str, duration: i64| {
            json!({
                "gameId": id, "gameCreation": id, "queueId": 420, "mapId": 11, "gameType": kind,
                "gameDuration": duration, "gameVersion": "16.23.1", "endOfGameResult": "GameComplete",
                "participantIdentities": [{"player": {"gameName": "Eu", "puuid": "segredo"}}],
                "participants": [{
                    "participantId": 7, "teamId": 200, "championId": 91, "spell1Id": 4, "spell2Id": 11,
                    "stats": {"win": true, "kills": 5, "totalMinionsKilled": 11, "neutralMinionsKilled": 154,
                              "roleBoundItem": 1209, "item0": 2520}
                }]
            })
        };
        let v = json!({"games": {"gameIndexBegin": 0, "games": [
            entry(3, "MATCHED_GAME", 1090), entry(2, "CUSTOM_GAME", 1800), entry(1, "MATCHED_GAME", 100)
        ]}});
        let h = parse_history(&v);
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].cs, h[0].lane.as_str()), (165, "jungle"));
        assert!(h[1].remake && !h[0].remake);
        assert!(!serde_json::to_string(&h).unwrap().contains("segredo"));
        assert!(parse_history(&json!({"games": {"gameIndexBegin": 20, "games": []}})).is_empty());
    }

    #[test]
    fn links_games_to_opgg_by_end_and_duration() {
        use crate::opgg::OpGgGame;
        let mut a = Account {
            name: "Eu".into(),
            tag: "BR1".into(),
            region: "BR".into(),
            ..Default::default()
        };
        // Fins conferidos em 2026-12-07: o `created_at` do OP.GG é o início + a duração (±1 s).
        let start = 1_796_609_316_686;
        a.merge(Line {
            created: start,
            duration: 2004,
            ..line(1, true)
        });
        a.merge(Line {
            created: start - 4_000_000,
            duration: 71,
            ..line(2, false)
        });
        let opgg = |id: &str, end: i64, duration: i64| OpGgGame {
            id: id.into(),
            end,
            duration,
        };
        let found = [
            opgg("abc=", 1_796_611_320_000, 2004),
            // Mesma hora de fim, outra duração: outra partida.
            opgg("outra", start - 4_000_000 + 71_000, 1500),
        ];
        assert!(a.link_opgg(&found));
        assert_eq!(a.line(1).unwrap().opgg.as_ref().unwrap().id, "abc=");
        assert!(a.line(2).unwrap().opgg.is_none());
        assert!(!a.link_opgg(&found), "nada muda da segunda vez");
        assert_eq!(
            a.opgg_url(1).as_deref(),
            Some("https://op.gg/lol/summoners/br/Eu-BR1/matches/abc=/1796611320000")
        );
        assert_eq!(a.opgg_url(2), None);
        // O histórico do cliente lido de novo não apaga o link.
        a.merge(Line {
            created: start,
            duration: 2004,
            ..line(1, true)
        });
        assert!(a.line(1).unwrap().opgg.is_some());
        // Sem a região (o cliente nunca abriu nesta versão), sem link.
        a.region.clear();
        assert_eq!(a.opgg_url(1), None);
    }

    #[test]
    fn merge_keeps_what_was_known() {
        let mut a = Account::default();
        let g = Game::parse(&details(), Some(&timeline(vec![kill(300_000, 2, 7, &[])]))).unwrap();
        let full = Line::from_game(&g, 1);
        let d = full.detail.clone().unwrap();
        // 10 de 20 abates do time; 60 CS aos 10, igual ao oponente; 300 de ouro a mais aos 15.
        assert_eq!((d.kp, d.damage_share), (0.5, 0.2));
        assert_eq!((d.cs10, d.cs_diff10), (Some(60), Some(0)));
        assert_eq!((d.gold_diff15, d.opponent), (Some(300), 107));
        assert!(a.merge(Line {
            lp: Some(LpChange {
                delta: 20,
                ..Default::default()
            }),
            ..full.clone()
        }));
        // O histórico do cliente chega depois, sem detalhe e com a lane errada.
        let list = Line {
            detail: None,
            lane: "top".into(),
            ..full.clone()
        };
        assert!(!a.merge(list.clone()));
        let kept = a.line(77).unwrap();
        assert_eq!(
            (kept.lane.as_str(), kept.detail.is_some()),
            ("jungle", true)
        );
        assert_eq!(kept.lp.as_ref().unwrap().delta, 20);
        assert!(!a.merge(list));
    }

    #[test]
    fn the_focus_the_review_showed_is_kept() {
        let mut a = Account::default();
        let g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        let full = Line::from_game(&g, 1);
        let plain = full
            .detail
            .as_ref()
            .unwrap()
            .facts
            .as_ref()
            .unwrap()
            .focus
            .clone();
        a.merge(full.clone());
        // A análise mostrou outra regra: grava uma vez só.
        assert!(a.set_game_focus(77, Some("revenge")));
        assert!(!a.set_game_focus(77, Some("revenge")));
        assert!(
            !a.set_game_focus(99, Some("revenge")),
            "partida que não está aqui"
        );
        // Lida de novo (a análise aberta outra vez, o `fill`): a regra mostrada fica, sem mudar nada.
        assert!(!a.merge(full));
        let facts = |a: &Account| a.line(77).unwrap().detail.clone().unwrap().facts.unwrap();
        assert_eq!(facts(&a).focus.as_deref(), Some("revenge"));
        assert_ne!(plain.as_deref(), Some("revenge"));
        // Sem pontos a melhorar na análise: sem regra.
        assert!(a.set_game_focus(77, None));
        assert_eq!(facts(&a).focus, None);
    }

    #[test]
    fn newest_first_and_usual_numbers() {
        let mut a = Account::default();
        for i in 1..=6 {
            a.merge(line(i, i % 2 == 0));
        }
        assert_eq!(a.games[0].id, 6);
        let u = a.usual(&line(6, true)).unwrap();
        assert_eq!(
            (u.games, u.expected(Stat::Cs), u.expected(Stat::Gold)),
            (5, 180.0, 12000.0)
        );
        // Numa partida mais curta, o esperado cai mais que o tempo no dano.
        let short = Line {
            duration: 900,
            ..line(9, true)
        };
        assert!(a.usual(&short).unwrap().expected(Stat::Damage) < 7000.0);
        assert_eq!(u.kp, None, "sem o detalhe não há participação");
        let top = Line {
            lane: "top".into(),
            ..line(9, true)
        };
        assert!(a.usual(&top).is_none());
    }

    fn refs() -> BTreeMap<(i64, String), Reference> {
        let averages = Averages {
            n: 5000,
            minutes: 30.0,
            kills: 6.0,
            deaths: 5.0,
            assists: 6.0,
            gold: 12000.0,
            cs: 200.0,
            damage: 20000.0,
            taken: 30000.0,
        };
        let r = Reference {
            tier: "platinum".into(),
            averages,
            page_url: String::new(),
        };
        [((91, "jungle".to_string()), r)].into()
    }

    #[test]
    fn compares_with_the_next_tier() {
        let mut a = Account::default();
        a.record_rank(Ladder::Solo, &gold(3, 0), 1);
        for i in 1..=8 {
            a.merge(line(i, true));
        }
        a.merge(Line {
            champion: 5,
            ..line(20, true)
        });
        a.merge(Line {
            remake: true,
            ..line(21, true)
        });
        assert_eq!(a.combos(Ladder::Solo)[0], (91, "jungle".to_string()));
        let c = a.compare(Ladder::Solo, &refs());
        assert_eq!((c.tier.as_str(), c.games, c.used), ("platinum", 9, 8));
        let gap = |id: &str| c.gaps.iter().find(|g| g.id == id).unwrap();
        // 180 de CS em 30 min contra 200: -10%, igual em todas as partidas (sem variação, é certo).
        assert!((gap("cs").diff + 0.1).abs() < 1e-9 && gap("cs").sure);
        assert!((gap("deaths").diff - 0.2).abs() < 1e-9 && gap("deaths").lower_better);
        assert!(!gap("gold").sure);
        assert!(a.compare(Ladder::Flex, &refs()).gaps.is_empty());
    }

    #[test]
    fn noisy_gaps_are_not_sure() {
        let mut a = Account::default();
        for i in 1..=8 {
            a.merge(Line {
                cs: if i % 2 == 0 { 120 } else { 270 },
                ..line(i, true)
            });
        }
        let c = a.compare(Ladder::Solo, &refs());
        assert!(!c.gaps.iter().find(|g| g.id == "cs").unwrap().sure);
    }

    #[test]
    fn lp_of_the_right_game() {
        let v = json!({"gameId": 77, "leaguePointsDelta": 28, "tier": "GOLD", "division": "III", "leaguePoints": 96});
        let lp = parse_lp(&v, 77).unwrap();
        assert_eq!((lp.delta, lp.division, lp.lp), (28, 3, 96));
        assert!(parse_lp(&v, 78).is_none());
    }

    #[test]
    fn lp_goes_to_the_stored_game_by_id() {
        let mut a = Account::default();
        a.merge(line(1, true));
        a.merge(line(2, false));
        let lp = parse_lp(
            &json!({"gameId": 2, "leaguePointsDelta": -18, "tier": "GOLD", "division": "II", "leaguePoints": 40}),
            2,
        )
        .unwrap();
        // Id que não está guardado: nada muda.
        let before = a.games.clone();
        assert!(!a.set_lp(3, lp.clone()));
        assert_eq!(a.games, before);
        assert!(a.set_lp(2, lp.clone()));
        assert_eq!(a.line(2).unwrap().lp, Some(lp));
        assert_eq!(a.line(1).unwrap().lp, None);
    }

    #[test]
    fn store_by_account_without_puuid() {
        let mut s = Store::default();
        let me = json!({"puuid": "abc-segredo", "gameName": "Eu", "tagLine": "BR1", "profileIconId": 5, "summonerLevel": 30});
        s.log_in(&me).unwrap().merge(line(1, true));
        assert_eq!(s.current().unwrap().games.len(), 1);
        let dir = std::env::temp_dir().join(format!("lc-profile-{}", std::process::id()));
        let path = dir.join("profile.json");
        s.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("segredo"));
        let back = Store::load(&path);
        assert_eq!(back.current().unwrap().games, s.current().unwrap().games);
        // Outra conta no mesmo PC não mistura.
        let mut s = back;
        s.log_in(&json!({"puuid": "outra"})).unwrap();
        assert!(s.current().unwrap().games.is_empty());
        assert!(s.log_in(&json!({})).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Dois PCs com partidas em comum: juntar não duplica, fica a cópia mais completa de cada uma,
    /// o elo entra pela data e juntar de novo não muda nada.
    #[test]
    fn two_computers_join_without_losing_anything() {
        let lp = LpChange {
            delta: 18,
            tier: "GOLD".into(),
            division: 2,
            lp: 40,
        };
        let mut a = Account {
            name: "Eu".into(),
            ..Default::default()
        };
        a.merge(line(1, true));
        let mut with_detail = line(2, false);
        with_detail.detail = Some(Detail {
            opponent: 64,
            ..Default::default()
        });
        a.merge(with_detail.clone());
        a.record_rank(Ladder::Solo, &gold(3, 10), 100);

        let mut b = Account::default();
        let mut with_lp = line(2, false);
        with_lp.lp = Some(lp.clone());
        b.merge(with_lp);
        b.merge(line(3, true));
        b.record_rank(Ladder::Solo, &gold(2, 5), 300);
        b.record_rank(Ladder::Flex, &gold(4, 0), 200);
        b.focus = vec![crate::progress::FocusChoice {
            pillar: crate::progress::Pillar::Vision,
            since: 50,
            suggested: false,
            lane: None,
        }];
        b.focus_at = 50;

        assert!(a.absorb(b.clone()));
        let ids: Vec<i64> = a.games.iter().map(|g| g.id).collect();
        assert_eq!(
            ids,
            [3, 2, 1],
            "da mais nova para a mais velha, sem repetir"
        );
        let two = a.line(2).unwrap();
        assert_eq!(two.detail.as_ref().unwrap().opponent, 64, "fica o detalhe");
        assert_eq!(two.lp, Some(lp), "e vem o PdL da outra cópia");
        let solo: Vec<i64> = a.ranks[&Ladder::Solo].iter().map(|p| p.t).collect();
        assert_eq!(solo, [100, 300]);
        assert_eq!(a.ranks[&Ladder::Flex].len(), 1);
        assert_eq!(a.name, "Eu");
        assert_eq!(a.focus, b.focus, "o foco escolhido por último");
        assert!(!a.absorb(b), "de novo, nada muda");
    }

    /// Tirar um pilar do foco não volta atrás com a cópia de antes (o pilar que fica guarda o
    /// `since` velho), e o foco que o jogador escolheu vence o que o app sugeriu depois noutro PC.
    #[test]
    fn the_focus_the_player_chose_last_wins() {
        use crate::progress::{FocusChoice, Pillar};
        let pick = |pillar, since, suggested| FocusChoice {
            pillar,
            since,
            suggested,
            lane: None,
        };
        let mut cloud = Account {
            focus: vec![
                pick(Pillar::Vision, 10, false),
                pick(Pillar::Farm, 50, false),
            ],
            focus_at: 50,
            ..Default::default()
        };
        let mut mine = Account {
            focus: vec![pick(Pillar::Vision, 10, false)],
            focus_at: 90,
            ..Default::default()
        };
        assert!(!mine.absorb(cloud.clone()));
        assert_eq!(mine.focus.len(), 1, "o Farm que saiu não volta");
        assert!(cloud.absorb(mine.clone()));
        assert_eq!(cloud.focus, mine.focus);

        let mut fresh = Account {
            focus: vec![pick(Pillar::Map, 200, true)],
            focus_at: 200,
            ..Default::default()
        };
        assert!(fresh.absorb(mine.clone()));
        assert_eq!(fresh.focus, mine.focus, "sugestão não vence escolha");
        // Sem foco do outro lado, nada muda.
        assert!(!mine.absorb(Account::default()));
        assert_eq!(mine.focus.len(), 1);
    }

    #[test]
    fn several_accounts_join_each_with_its_own() {
        let mut a = Store::default();
        a.log_in(&json!({"puuid": "um"}))
            .unwrap()
            .merge(line(1, true));
        let mut b = Store::default();
        b.log_in(&json!({"puuid": "um"}))
            .unwrap()
            .merge(line(2, true));
        b.log_in(&json!({"puuid": "dois"}))
            .unwrap()
            .merge(line(3, true));
        assert!(a.absorb(b));
        assert_eq!(a.last, account_key("um"), "a conta atual não muda");
        assert_eq!(a.accounts[&account_key("um")].games.len(), 2);
        assert_eq!(a.accounts[&account_key("dois")].games.len(), 1);
    }

    #[test]
    fn newer_or_broken_files_are_refused() {
        assert_eq!(
            Store::parse(br#"{"version": 99, "accounts": {}}"#).unwrap_err(),
            Refused::Newer
        );
        assert_eq!(Store::parse(b"nada").unwrap_err(), Refused::Unreadable);
        assert_eq!(
            Store::parse(br#"{"version": 1}"#).unwrap_err(),
            Refused::Unreadable
        );
        let mut s = Store::default();
        s.log_in(&json!({"puuid": "eu"}))
            .unwrap()
            .merge(line(1, true));
        let other = Store::parse(&serde_json::to_vec(&s).unwrap()).unwrap();
        let mut mine = Store::default();
        assert!(mine.absorb(other));
        assert_eq!(mine.last, account_key("eu"));
        assert_eq!(mine.current().unwrap().games.len(), 1);
    }

    #[test]
    fn loading_redoes_the_points() {
        let mut s = Store::default();
        let a = s.log_in(&json!({"puuid": "eu"})).unwrap();
        let rank = Rank {
            tier: "SILVER".into(),
            division: 5,
            ..Default::default()
        };
        a.record_rank(Ladder::Solo, &rank, 1);
        // Gravado antes de a divisão V ter a sua altura.
        a.ranks.get_mut(&Ladder::Solo).unwrap()[0].points = 800;
        let dir = std::env::temp_dir().join(format!("lc-points-{}", std::process::id()));
        let path = dir.join("profile.json");
        s.save(&path).unwrap();
        let back = Store::load(&path);
        assert_eq!(back.current().unwrap().ranks[&Ladder::Solo][0].points, 700);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn season_ends_from_both_sides() {
        const DAY: i64 = 86_400_000;
        let mut a = Account::default();
        // O cliente troca de temporada: o fim da anterior vira um limite (sem número do OP.GG).
        let stats = |id: i64, end: i64| {
            json!({"seasons": {"RANKED_SOLO_5x5": {"currentSeasonId": id, "currentSeasonEnd": end}},
                "queueMap": {"RANKED_SOLO_5x5": {"highestTier": "GOLD", "highestDivision": "II",
                    "previousSeasonEndTier": "SILVER", "previousSeasonEndDivision": "I",
                    "previousSeasonHighestTier": "", "previousSeasonHighestDivision": "NA"}}})
        };
        record_ranks(&mut a, &stats(22, 100 * DAY), 50 * DAY);
        assert!(a.seasons.is_empty());
        record_ranks(&mut a, &stats(23, 400 * DAY), 101 * DAY);
        assert_eq!(
            a.seasons,
            [SeasonEnd {
                id: 0,
                end: 100 * DAY
            }]
        );
        assert_eq!(a.season.peak[&Ladder::Solo].tier, "GOLD");
        assert_eq!(a.season.last_end[&Ladder::Solo].division, 1);
        assert!(a.season.last_peak.is_empty(), "sem elo na passada");
        assert!(!a.season.peak.contains_key(&Ladder::Flex));
        // O do OP.GG perto dele fica no lugar; de novo, nada muda.
        let found = [
            SeasonEnd {
                id: 29,
                end: 40 * DAY,
            },
            SeasonEnd {
                id: 31,
                end: 101 * DAY,
            },
        ];
        assert!(a.import_seasons(&found));
        assert_eq!(a.seasons, found);
        assert!(!a.import_seasons(&found));
        // A data do mesmo número pode mudar (registro mais novo).
        assert!(a.import_seasons(&[SeasonEnd {
            id: 31,
            end: 102 * DAY
        }]));
        assert_eq!(a.seasons.len(), 2);
    }
}
