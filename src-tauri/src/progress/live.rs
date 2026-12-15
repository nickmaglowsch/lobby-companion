//! Na partida: a meta do foco ao vivo e a fila de avisos do overlay (conquista, recorde, meta,
//! regra e ouro no bolso), só em momento calmo.

use super::*;
use crate::achievements::Rule;
use crate::live;
use std::collections::VecDeque;

/// A meta do foco na partida (`Frame.goal`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveGoal {
    pub metric: Metric,
    pub lower_better: bool,
    pub target: f64,
    pub value: f64,
    /// Segundos em que a meta fecha (CS aos 10 = 600); `None` = no fim da partida.
    pub until: Option<f64>,
    /// Projeção no ritmo de agora (o valor final, quando fechou; o valor de agora, sem projeção).
    pub pace: f64,
    /// "ahead" | "behind" | "hit" | "missed" | "early" (cedo demais para projetar).
    pub state: &'static str,
}

/// Um aviso na fila do overlay (`Frame.toast`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveToast {
    /// "achievement" | "record" | "goal" | "rule" (`id` = a regra, `review.rule.<id>`) | "gold"
    /// (`value` = o ouro no bolso).
    pub kind: &'static str,
    pub id: String,
    pub medal: u8,
    pub value: f64,
}

/// O que a partida precisa saber do seu progresso (tirado no começo dela).
#[derive(Debug, Clone, Default)]
pub struct LivePlan {
    pub(super) goals: Vec<(Metric, f64)>,
    /// Rota de cada meta que tem uma (`scout::lane_index`): em outra, ela não aparece nem fecha.
    pub(super) lanes: HashMap<Metric, usize>,
    /// Conquistas que acendem na partida, na ordem do catálogo.
    pub(super) achievements: Vec<LiveAchievement>,
    pub(super) best_cs10: Option<f64>,
    /// A regra ativa para esta partida (`career::live_rule`): vira um aviso no começo dela.
    pub rule: Option<crate::review::RuleId>,
}

/// Uma conquista que acende na partida: o valor de antes dela, a medalha de agora e a regra.
#[derive(Debug, Clone)]
pub(super) struct LiveAchievement {
    pub(super) id: String,
    pub(super) base: f64,
    pub(super) medal: u8,
    pub(super) steps: [f64; 3],
    pub(super) rule: Rule,
}

impl LivePlan {
    pub fn of(p: &Progress, catalog: &Catalog) -> Self {
        Self {
            goals: p.focus.iter().map(|g| (g.metric, g.target)).collect(),
            lanes: p
                .focus
                .iter()
                .filter_map(|g| Some((g.metric, crate::scout::lane_index(g.lane.as_deref()?)?)))
                .collect(),
            achievements: p
                .achievements
                .iter()
                .filter(|a| a.live)
                .filter_map(|a| {
                    let def = catalog.list.iter().find(|d| d.id == a.id)?;
                    Some(LiveAchievement {
                        id: a.id.clone(),
                        base: a.value,
                        medal: a.medal,
                        steps: a.steps,
                        rule: def.rule.clone(),
                    })
                })
                .collect(),
            best_cs10: p
                .records
                .iter()
                .find(|r| r.id == Metric::Cs10)
                .map(|r| r.value),
            rule: None,
        }
    }
}

/// O que o laço do overlay passa a cada segundo (já sem nomes).
pub struct LiveInput<'a> {
    pub time: f64,
    pub me: &'a live::Player,
    /// Seu time (você incluído) e o oponente da sua rota, se a posição veio.
    pub team: Vec<&'a live::Player>,
    pub foe: Option<&'a live::Player>,
    pub health: Option<f64>,
    /// Já houve o primeiro abate da partida (evento `FirstBlood`).
    pub first_blood: bool,
    /// Ouro na sua mochila (`activePlayer.currentGold`, o que você vê na loja).
    pub gold: f64,
}

/// Fica no ar por este tempo; entre dois avisos, no mínimo `GAP_TOAST`.
const SHOW: f64 = 5.0;
const GAP_TOAST: f64 = 150.0;
/// O aviso da regra é texto (uma frase): fica mais tempo.
const SHOW_RULE: f64 = 10.0;
/// A regra entra na fila a partir deste tempo de jogo (você ainda na fonte, comprando)...
const RULE_AT: f64 = 20.0;
/// ... se o app viu a partida antes deste (aberto depois, a partida já andou: nada de regra).
const RULE_LATE: f64 = 90.0;
/// Ouro no bolso: a partir deste ouro na mochila (o mesmo corte da causa de morte `greedy`)...
pub const POCKET_GOLD: f64 = crate::review::GREEDY_GOLD as f64;
/// ... por este tempo seguido (s), com você vivo ...
pub const POCKET_TIME: f64 = 120.0;
/// ... no máximo um aviso a cada este tempo (s) ...
pub const POCKET_GAP: f64 = 240.0;
/// ... e nunca antes deste tempo de jogo (s): o ouro do começo.
pub const POCKET_START: f64 = 180.0;
/// Sem perder vida há este tempo = momento calmo.
const CALM: f64 = 5.0;
/// Abates com até este intervalo contam como abate múltiplo.
const MULTI_GAP: f64 = 10.0;
/// Uma meta que fechou fica na tela por este tempo antes da próxima.
const CLOSED_SHOWN: f64 = 60.0;

#[derive(Debug, Default)]
pub struct Live {
    plan: LivePlan,
    /// Relógio do jogo na primeira volta: o app aberto no meio da partida não fecha metas nem
    /// conta abates de antes.
    start: Option<f64>,
    kills: u32,
    last_kill: Option<f64>,
    burst: u32,
    first_blood: bool,
    cs10: Option<f64>,
    cs_diff10: Option<f64>,
    /// Já passou dos 14 min (a participação só se olha uma vez, com ou sem dado).
    seen14: bool,
    clean15: bool,
    deaths25: Option<u32>,
    /// Os fatos desta partida que já se sabem (o mesmo nome de `Facts`), para as conquistas.
    facts: serde_json::Map<String, serde_json::Value>,
    /// Quando cada meta fechou e como.
    pub(super) closed: HashMap<Metric, (f64, f64, bool)>,
    pub(super) queue: VecDeque<LiveToast>,
    pub(super) shown: Option<(LiveToast, f64)>,
    last_shown: Option<f64>,
    health: Option<f64>,
    hurt: f64,
    /// A regra já entrou na fila (ou não vai entrar).
    rule_done: bool,
    pocket: Pocket,
}

/// Ouro no bolso (função pura, `Live::tick` passa um segundo de cada vez): conta há quanto tempo o
/// ouro da mochila está em `POCKET_GOLD` ou mais com você vivo. Gastar (cair abaixo) ou morrer zera
/// a contagem (morto, você volta na base).
#[derive(Debug, Default)]
pub struct Pocket {
    since: Option<f64>,
    last: Option<f64>,
}

impl Pocket {
    pub fn step(&mut self, t: f64, gold: f64, dead: bool) {
        if dead || gold < POCKET_GOLD {
            self.since = None;
        } else if self.since.is_none() {
            self.since = Some(t);
        }
    }

    /// Ainda com o ouro parado (um aviso na tela some quando você gasta ou morre).
    pub fn holding(&self) -> bool {
        self.since.is_some()
    }

    /// Hora do aviso: `POCKET_TIME` seguidos, depois de `POCKET_START` e `POCKET_GAP` depois do último.
    pub fn ready(&self, t: f64) -> bool {
        t >= POCKET_START
            && self.since.is_some_and(|s| t - s >= POCKET_TIME)
            && self.last.is_none_or(|l| t - l >= POCKET_GAP)
    }

    pub fn shown(&mut self, t: f64) {
        self.last = Some(t);
    }
}

impl Live {
    pub fn new(plan: LivePlan) -> Self {
        Self {
            plan,
            ..Default::default()
        }
    }

    /// Um fato da partida ficou conhecido (ou mudou, como o abate múltiplo): as conquistas ao vivo
    /// que leem ele são refeitas a partir do valor de antes da partida, e avisa a que subiu de
    /// medalha. Refazer do começo deixa o mesmo fato contar uma vez só.
    fn learn(&mut self, fact: &str, value: f64) {
        self.facts.insert(fact.into(), serde_json::json!(value));
        for a in &mut self.plan.achievements {
            if a.rule.fact() != Some(fact) {
                continue;
            }
            let now = a.rule.next(a.base, &self.facts, 0.0);
            let next = medal(&a.steps, now);
            if next > a.medal {
                a.medal = next;
                self.queue.push_back(LiveToast {
                    kind: "achievement",
                    id: a.id.clone(),
                    medal: next,
                    value: now,
                });
            }
        }
    }

    /// A meta vale nesta partida: sem rota, ou a posição bate com ela (sem posição, vale).
    fn applies(&self, metric: Metric, position: &str) -> bool {
        match (
            self.plan.lanes.get(&metric),
            crate::scout::lane_index(position),
        ) {
            (Some(goal), Some(now)) => *goal == now,
            _ => true,
        }
    }

    fn close(&mut self, metric: Metric, time: f64, value: f64, position: &str) {
        if self.closed.contains_key(&metric) || !self.applies(metric, position) {
            return;
        }
        let Some(target) = self.plan.goals.iter().find(|g| g.0 == metric).map(|g| g.1) else {
            return;
        };
        let hit = metric.hit(value, target);
        self.closed.insert(metric, (time, value, hit));
        if hit {
            self.queue.push_back(LiveToast {
                kind: "goal",
                id: metric_id(metric),
                medal: 2,
                value,
            });
        }
    }

    /// Um segundo da partida: a meta para mostrar e o aviso da vez (só em momento calmo).
    pub fn tick(&mut self, i: &LiveInput) -> (Option<LiveGoal>, Option<LiveToast>) {
        let t = i.time;
        let me = i.me;
        if self.start.is_none() {
            self.start = Some(t);
            self.kills = me.kills;
            self.first_blood = i.first_blood;
        }
        let start = self.start.unwrap_or(t);
        // Abates: abate múltiplo e primeiro abate da partida.
        if me.kills > self.kills {
            let new = me.kills - self.kills;
            let chained = self.last_kill.is_some_and(|l| t - l <= MULTI_GAP);
            self.burst = if chained { self.burst + new } else { new };
            self.last_kill = Some(t);
            if i.first_blood && !self.first_blood && self.kills == 0 {
                self.first_blood = true;
                self.learn("firstBlood", 1.0);
            }
            if self.burst >= 2 {
                self.learn("multi", f64::from(self.burst));
            }
        }
        self.first_blood |= i.first_blood;
        self.kills = me.kills;
        // Fechamentos aos 10, 14 e 15 minutos.
        if crossed(600.0, t, start) && self.cs10.is_none() {
            let cs = f64::from(me.cs);
            self.cs10 = Some(cs);
            self.learn("cs10", cs);
            if self.plan.best_cs10.is_some_and(|b| cs > b) {
                self.queue.push_back(LiveToast {
                    kind: "record",
                    id: "cs10".into(),
                    medal: 3,
                    value: cs,
                });
            }
            self.close(Metric::Cs10, t, cs, &me.position);
            if let Some(foe) = i.foe {
                let d = cs - f64::from(foe.cs);
                self.cs_diff10 = Some(d);
                self.close(Metric::CsDiff10, t, d, &me.position);
            }
        }
        // Sem abates do time não há participação (como no pós-jogo, `Facts::kp14`).
        let team_kills: u32 = i.team.iter().map(|p| p.kills).sum();
        let kp = (team_kills > 0).then(|| f64::from(me.kills + me.assists) / f64::from(team_kills));
        if crossed(840.0, t, start) && !self.seen14 {
            self.seen14 = true;
            if let Some(kp) = kp {
                self.close(Metric::Kp14, t, kp, &me.position);
            }
        }
        if crossed(900.0, t, start) && !self.clean15 {
            self.clean15 = true;
            self.learn("deaths15", f64::from(me.deaths));
        }
        if crossed(1500.0, t, start) && self.deaths25.is_none() {
            self.deaths25 = Some(me.deaths);
        }
        // A regra da partida: uma vez, no começo, antes de qualquer outro aviso.
        if !self.rule_done && t >= RULE_AT {
            self.rule_done = true;
            if let Some(rule) = self.plan.rule.filter(|_| start < RULE_LATE) {
                self.queue.push_front(LiveToast {
                    kind: "rule",
                    id: rule.to_string(),
                    medal: 0,
                    value: 0.0,
                });
            }
        }
        self.pocket.step(t, i.gold, me.dead);
        // Momento calmo: morto ou sem perder vida há uns segundos.
        if let Some(h) = i.health {
            if self.health.is_some_and(|old| h < old - 1.0) {
                self.hurt = t;
            }
            self.health = Some(h);
        }
        let calm = me.dead || (i.health.is_some() && t - self.hurt >= CALM);
        // O de ouro sai junto com o ouro (gastou ou morreu).
        let spent = !self.pocket.holding();
        if self.shown.as_ref().is_some_and(|(toast, at)| {
            t - at >= show_time(toast.kind) || (toast.kind == "gold" && spent)
        }) {
            self.shown = None;
        }
        if self.shown.is_none() && calm && self.last_shown.is_none_or(|l| t - l >= GAP_TOAST) {
            // Os acontecimentos primeiro; o ouro no bolso é um estado, visto de novo na hora.
            let next = self.queue.pop_front().or_else(|| {
                self.pocket.ready(t).then(|| {
                    self.pocket.shown(t);
                    LiveToast {
                        kind: "gold",
                        id: "gold".into(),
                        medal: 0,
                        value: i.gold.round(),
                    }
                })
            });
            if let Some(next) = next {
                self.shown = Some((next, t));
                self.last_shown = Some(t);
            }
        }
        (self.goal(i, kp), self.shown.as_ref().map(|s| s.0.clone()))
    }

    /// A meta da vez: a primeira do foco que dá para acompanhar ao vivo e não fechou há mais de
    /// um minuto.
    fn goal(&self, i: &LiveInput, kp: Option<f64>) -> Option<LiveGoal> {
        let t = i.time;
        let minutes = (t / 60.0).max(1.0);
        let me = i.me;
        for &(metric, target) in &self.plan.goals {
            if !self.applies(metric, &me.position) {
                continue;
            }
            let lower_better = metric.lower_better();
            // `pace` = `None`: cedo demais para projetar (nem "à frente" nem "atrás").
            let (value, pace, until) = match metric {
                Metric::Cs10 => {
                    let cs = f64::from(me.cs);
                    (cs, cs10_pace(cs, t, &me.position), Some(600.0))
                }
                Metric::CsDiff10 => {
                    // A diferença entre dois na mesma curva erra para os dois lados (não puxa para
                    // "atrás" como o CS sozinho): a reta desde o zero fica.
                    let Some(foe) = i.foe else { continue };
                    let d = f64::from(me.cs) - f64::from(foe.cs);
                    (d, Some(d * 600.0 / t.max(60.0)), Some(600.0))
                }
                Metric::CsMin => {
                    let v = f64::from(me.cs) / minutes;
                    (v, Some(v), None)
                }
                Metric::VisionMin => {
                    let v = me.ward_score / minutes;
                    (v, Some(v), None)
                }
                Metric::Kp14 => {
                    // Fechada, o valor vem de `closed`; antes disso, sem abates não há o que mostrar.
                    let Some(kp) = kp else { continue };
                    (kp, Some(kp), Some(840.0))
                }
                Metric::DeathsLate => {
                    let Some(at25) = self.deaths25 else { continue };
                    let v = f64::from(me.deaths - at25);
                    (v, Some(v), None)
                }
                _ => continue,
            };
            // Passou do fim sem o app ter visto o momento (aberto depois): não há o que mostrar.
            if until.is_some_and(|u| t >= u) && !self.closed.contains_key(&metric) {
                continue;
            }
            if let Some((closed_at, final_value, hit)) = self.closed.get(&metric).copied() {
                if t - closed_at > CLOSED_SHOWN {
                    continue;
                }
                return Some(LiveGoal {
                    metric,
                    lower_better,
                    target,
                    value: final_value,
                    until,
                    pace: final_value,
                    state: if hit { "hit" } else { "missed" },
                });
            }
            return Some(LiveGoal {
                metric,
                lower_better,
                target,
                value,
                until,
                pace: pace.unwrap_or(value),
                state: match pace {
                    None => "early",
                    Some(p) if metric.hit(p, target) => "ahead",
                    Some(_) => "behind",
                },
            });
        }
        None
    }
}

/// O relógio do jogo passou de `mark` (s) com o app vendo a partida desde antes (`start`).
fn crossed(mark: f64, t: f64, start: f64) -> bool {
    t >= mark && start < mark
}

/// Quanto tempo um aviso fica na tela: o da regra é texto e fica mais.
fn show_time(kind: &str) -> f64 {
    if kind == "rule" { SHOW_RULE } else { SHOW }
}

/// CS aos 10 no ritmo de agora. Ninguém tem CS no primeiro minuto e pouco, e a reta desde o zero
/// dizia "atrás" para quem estava no caminho: a projeção segue a curva medida da rota
/// (`versus::cs_share`). Antes do primeiro ponto medido (`versus::START`) a curva não diz nada e não
/// há projeção (`None`); sem a posição (treino, personalizada), a reta de antes.
fn cs10_pace(cs: f64, t: f64, position: &str) -> Option<f64> {
    let m = t / 60.0;
    let Some(lane) = crate::scout::lane_index(position) else {
        return Some(cs / m.max(1.0) * 10.0);
    };
    if m < crate::versus::START {
        return None;
    }
    Some(cs * crate::versus::cs_share(lane, 10.0) / crate::versus::cs_share(lane, m))
}

/// Nome da medida como na janela ("cs10"): o do serde.
pub fn metric_id(m: Metric) -> String {
    serde_json::to_value(m)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Exemplo para o modo de ajuste do overlay.
pub fn preview() -> (LiveGoal, LiveToast) {
    (
        LiveGoal {
            metric: Metric::Cs10,
            lower_better: false,
            target: 62.0,
            value: 58.0,
            until: Some(600.0),
            pace: 64.0,
            state: "ahead",
        },
        LiveToast {
            kind: "achievement",
            id: "cs10".into(),
            medal: 1,
            value: 66.0,
        },
    )
}
