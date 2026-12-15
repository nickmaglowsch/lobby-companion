//! O que a janela mostra ([`Snapshot`]) e como ele muda: com a trava segura ([`update`]) e só pela
//! geração atual de cada conta ([`update_if`]).

use super::Shared;
use super::import::ImportReport;
use crate::bans::BanPick;
use crate::champselect::Ally;
use crate::fit::Style;
use crate::lola::model::Build;
use crate::mayhem::Cards;
use crate::metric::Metric;
use crate::mode::Mode;
use crate::picks::{PickSuggestion, SynergyLine};
use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{AppHandle, Emitter};

/// Tudo o que a janela mostra. Vai inteiro no evento "snapshot".
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub connected: bool,
    pub phase: String,
    pub in_champ_select: bool,
    /// Na seleção, ainda há ban por fazer (layout "Por fase": mostra os bans).
    pub banning: bool,
    pub locked: bool,
    /// É a sua vez de banir: clicar numa sugestão de ban bane no cliente.
    pub can_ban: bool,
    /// Você ainda não travou: clicar numa sugestão de pick marca o campeão no cliente, sem travar.
    pub can_pick: bool,
    /// O seu campeão na seleção (travado, marcado ou declarado); 0 = nenhum.
    pub my_champion: i64,
    pub champion_id: i64,
    /// Lane do lolalytics (`None` = a mais jogada do campeão).
    pub lane: Option<String>,
    pub loading: bool,
    /// `Arc`: importar e a composição leem o build sem copiar.
    pub build: Option<Arc<Build>>,
    /// Núcleo (`build.core[].ids`) escolhido na janela; `None` = o mais jogado. Vale para o
    /// campeão em tela e some quando ele muda.
    pub core_choice: Option<Vec<String>>,
    pub page_url: Option<String>,
    pub warning: Option<String>,
    pub error: Option<String>,
    pub import: Option<ImportReport>,
    /// Campeão do outro lado escolhido na janela (0 = build geral).
    pub vs_champion_id: i64,
    pub vs_lane: Option<String>,
    /// Campeões já visíveis do outro time (atalhos para escolher o confronto).
    pub enemy_picks: Vec<i64>,
    /// Campeões escolhidos ou declarados do seu time (você incluso), para a composição.
    pub ally_picks: Vec<i64>,
    pub bans: Option<BanAdvice>,
    /// Sugestão de pick para a sua posição (só na seleção).
    pub picks: Option<PickAdvice>,
    /// Sinergia do seu campeão (escolhido ou declarado) com os aliados declarados.
    pub synergy: Option<SynergyAdvice>,
    /// Modo da sala (ou o escolhido na janela): de onde vem o build e o que a janela mostra.
    pub mode: Mode,
    /// ARAM: Desordem: cartas do campeão em tela.
    pub cards: Option<CardAdvice>,
    /// ARAM: o seu campeão e os que estão no banco.
    pub bench: Option<BenchAdvice>,
    /// Idioma da janela (locale do cliente, ex. "pt_BR"): configuração → cliente → sistema → inglês.
    pub locale: String,
    /// Nesta seleção o app trocou a tela cheia do jogo por "Sem bordas" (overlay ligado).
    pub borderless_switched: bool,
    /// Opção "mostrar todos os timers no minimapa" do jogo, como está em uso (`game_settings`).
    /// `None` = não deu para ler.
    pub jungle_timers: Option<bool>,
    /// Partida que acabou de terminar (a janela abre na análise dela). 0 = nenhuma.
    pub post_game: i64,
    /// Os dois times da partida em andamento, com o nome de quem o jogo mostra (`lineup.rs`). Só na
    /// partida: na seleção a janela usa `ally_picks`/`enemy_picks`, sem nomes.
    pub lineup: Option<crate::lineup::Lineup>,
    /// A regra ativa (`career::live_rule`, `review.rule.<id>`) durante `GameStart`/`InProgress`/
    /// `Reconnect` no Rift: a janela mostra na tela de carregamento. `None` fora da partida.
    pub live_rule: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BanAdvice {
    pub loading: bool,
    /// Campeões do seu time usados na conta.
    pub based_on: Vec<Ally>,
    pub picks: Vec<BanPick>,
    pub note: Option<String>,
    /// Ninguém do time declarou: bans pela força geral na sua lane (tier list).
    pub by_tier: bool,
    pub lane: Option<String>,
    pub page_url: Option<String>,
    /// Métrica dos ganhos (`gain`): pontos de WR ou probabilidade de vitória adicionada.
    pub metric: Metric,
    /// Contra o seu pick: oponentes da sua lane com confronto ruim e pick provável
    /// (sem repetir os de `picks`).
    pub lane_picks: Vec<BanPick>,
    /// Seu campeão e lane usados na lista individual.
    pub lane_for: Option<Ally>,
    pub lane_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PickAdvice {
    pub loading: bool,
    /// Sua lane (lolalytics).
    pub lane: Option<String>,
    /// De onde vieram os candidatos: "mastery" (seu pool) ou "tier" (tier list da lane).
    pub pool: String,
    pub suggestions: Vec<PickSuggestion>,
    /// Métrica dos pontos (`total`, `base`, `delta`).
    pub metric: Metric,
    /// Inimigos e aliados usados na conta.
    pub enemies: Vec<i64>,
    pub allies: Vec<Ally>,
    /// Nenhum inimigo visível na sua lane (`picks::blind`): as sugestões não contam o confronto.
    pub blind: bool,
    pub note: Option<String>,
    /// Tier list da lane no lolalytics (atribuição).
    pub page_url: Option<String>,
}

/// Cartas do ARAM: Desordem para o campeão em tela.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CardAdvice {
    pub champion_id: i64,
    pub loading: bool,
    pub cards: Option<Arc<Cards>>,
    pub note: Option<String>,
    /// Estilo de build escolhido na janela (`None` = o da build em tela).
    pub choice: Option<Style>,
}

/// Um campeão que você pode jogar no ARAM (o seu ou um do banco). Só mostra: a troca é no cliente.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BenchOption {
    pub champion_id: i64,
    pub mine: bool,
    /// WR no ARAM (no Desordem não há WR de campeão na base: `None`).
    pub wr: Option<f64>,
    pub games: u64,
    /// Desordem: combos de cartas conhecidos do campeão, e se algum é forte.
    pub combos: usize,
    pub strong: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct BenchAdvice {
    pub loading: bool,
    pub options: Vec<BenchOption>,
    pub note: Option<String>,
    /// Tier list do ARAM no lolalytics (atribuição).
    pub page_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SynergyAdvice {
    pub champion_id: i64,
    pub lane: String,
    /// WR geral do seu campeão na lane (tier list).
    pub base_wr: Option<f64>,
    pub lines: Vec<SynergyLine>,
    pub page_url: Option<String>,
}

/// Muda o snapshot e manda para a janela **com a trava segura**: os eventos chegam na ordem em
/// que o estado mudou (soltar antes de mandar deixava um snapshot velho chegar por último) e
/// vão por referência, sem copiar o snapshot.
pub(crate) async fn update<R>(
    app: &AppHandle,
    shared: &Shared,
    f: impl FnOnce(&mut Snapshot) -> R,
) -> R {
    let mut s = shared.snapshot.lock().await;
    let r = f(&mut s);
    let _ = app.emit_to(crate::MAIN, "snapshot", &*s);
    r
}

/// Como [`update`], mas só se `mine` ainda é a geração atual de `generation`. A conferência é
/// feita com o snapshot travado: uma conta nova sobe o contador antes de escrever, então escreve
/// depois desta; e uma conta velha nunca escreve por cima da nova.
pub(super) async fn update_if<R>(
    app: &AppHandle,
    shared: &Shared,
    generation: &AtomicU64,
    mine: u64,
    f: impl FnOnce(&mut Snapshot) -> R,
) -> Option<R> {
    let mut s = shared.snapshot.lock().await;
    if generation.load(Ordering::SeqCst) != mine {
        return None;
    }
    let r = f(&mut s);
    let _ = app.emit_to(crate::MAIN, "snapshot", &*s);
    Some(r)
}

/// Começa uma geração nova (as contas em andamento da anterior deixam de escrever).
pub(super) fn next_gen(generation: &AtomicU64) -> u64 {
    generation.fetch_add(1, Ordering::SeqCst) + 1
}

/// Saiu da seleção (sessão encerrada): nada de vez de banir, escolher nem do time de antes.
pub(super) fn left_session(s: &mut Snapshot) {
    s.in_champ_select = false;
    s.banning = false;
    s.can_ban = false;
    s.can_pick = false;
    s.my_champion = 0;
    s.locked = false;
    s.enemy_picks.clear();
    s.ally_picks.clear();
}

/// Seleção nova: o confronto, os bans e as buscas em andamento (do lobby ou da seleção anterior)
/// não valem mais; nada delas escreve nem importa daqui em diante.
pub(super) fn enter_champ_select(s: &mut Snapshot, shared: &Shared, phase: &str, switched: bool) {
    for g in [
        &shared.build_gen,
        &shared.bans_gen,
        &shared.picks_gen,
        &shared.cards_gen,
    ] {
        next_gen(g);
    }
    s.phase = phase.into();
    s.in_champ_select = true;
    s.live_rule = None;
    s.borderless_switched = switched;
    s.post_game = 0;
    s.loading = false;
    s.locked = false;
    s.import = None;
    s.error = None;
    s.warning = None;
    s.vs_champion_id = 0;
    s.vs_lane = None;
    s.enemy_picks.clear();
    s.ally_picks.clear();
    s.bans = None;
    s.picks = None;
    s.synergy = None;
    s.cards = None;
    s.bench = None;
}

/// Partida começou: a seleção acabou (nada de ban ou pré-seleção pela janela).
/// Partida começando (ou reaberta): sai da seleção e põe a regra ativa `rule`, só no Rift (a regra é
/// das suas partidas do Rift).
pub(super) fn enter_game(s: &mut Snapshot, phase: &str, rule: Option<&'static str>) {
    s.phase = phase.into();
    s.live_rule = rule.filter(|_| s.mode == Mode::Rift);
    s.in_champ_select = false;
    s.banning = false;
    s.can_ban = false;
    s.can_pick = false;
}
