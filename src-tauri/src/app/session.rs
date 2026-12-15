//! A sessão da seleção de campeões: o que mudou desde a última ([`Selection::observe`]) e o que
//! vai para a janela.

use super::Shared;
use super::ban_advice::refresh_bans;
use super::build::load_build;
use super::pick_advice::refresh_picks;
use super::snapshot::{Snapshot, advance, left_session, update};
use crate::champselect::{self, Draft, Me};
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use tauri::AppHandle;

/// O que o laço do WebSocket leu da seleção atual. Uma trava só: quem lê vê tudo da mesma sessão.
#[derive(Default)]
pub(super) struct Selection {
    pub(super) me: Option<Me>,
    pub(super) draft: Option<Draft>,
    /// Sua lane do lolalytics (posição atribuída), atualizada antes de recalcular bans e picks.
    pub(super) my_lane: Option<String>,
    /// "campeão:lane" já importado nesta seleção (importa de novo só se trocar).
    pub(super) auto_key: Option<String>,
    /// Maestria do jogador local `[(campeão, pontos)]`, lida uma vez por seleção (GET).
    pub(super) mastery: Option<Vec<(i64, u64)>>,
}

/// O que mudou numa sessão da seleção, comparada com a anterior ([`Selection::observe`]).
#[derive(Debug, Default, PartialEq)]
pub(super) struct Seen {
    /// Time visível ou sua lane mudou: `(aliados, inimigos, banindo)` para a janela.
    pub(super) draft_view: Option<(Vec<i64>, Vec<i64>, bool)>,
    /// Você mudou (campeão, hover, trava, feitiços, posição).
    pub(super) me_changed: bool,
    /// Geração da busca do build a começar (travou, ou trocou de campeão/lane depois de travar).
    pub(super) start: Option<u64>,
}

impl Selection {
    /// Guarda a sessão nova e diz o que mudou. A sessão chega a cada segundo (timer): sem mudança
    /// no que importa, nada a fazer. Busca e importa **uma vez** por "campeão:lane" travado.
    pub(super) fn observe(
        &mut self,
        me: &Me,
        draft: Option<Draft>,
        lane: Option<&str>,
        build_gen: &AtomicU64,
    ) -> Seen {
        let draft_view = if self.draft != draft || self.my_lane.as_deref() != lane {
            let view = draft.as_ref().map(|d| {
                (
                    d.allies.iter().map(|a| a.champion_id).collect::<Vec<_>>(),
                    d.enemies.clone(),
                    d.banning,
                )
            });
            self.draft = draft;
            self.my_lane = lane.map(String::from);
            Some(view.unwrap_or_default())
        } else {
            None
        };
        let me_changed = self.me.as_ref() != Some(me);
        let mut start = None;
        if me_changed {
            if me.locked && me.champion_id > 0 {
                let key = format!("{}:{}", me.champion_id, lane.unwrap_or("default"));
                if self.auto_key.as_deref() != Some(key.as_str()) {
                    self.auto_key = Some(key);
                    start = Some(advance(build_gen));
                }
            }
            self.me = Some(me.clone());
        }
        Seen {
            draft_view,
            me_changed,
            start,
        }
    }

    /// A sessão acabou: a próxima seleção começa do zero (e importa de novo).
    pub(super) fn forget_session(&mut self) {
        self.me = None;
        self.auto_key = None;
        self.draft = None;
    }
}

/// A sessão vista em [`Selection::observe`], na janela.
pub(super) fn show_session(
    s: &mut Snapshot,
    me: &Me,
    seen: Seen,
    (can_ban, can_pick): (bool, bool),
) {
    let shown = me.current_champion();
    s.can_ban = can_ban;
    s.can_pick = can_pick;
    s.my_champion = shown;
    if let Some((allies, enemies, banning)) = seen.draft_view {
        s.in_champ_select = true;
        s.banning = banning;
        s.enemy_picks = enemies;
        s.ally_picks = allies;
    }
    if seen.me_changed {
        s.in_champ_select = true;
        s.locked = me.locked;
        // Antes de travar, a janela mostra o campeão em destaque (sem build carregado).
        if seen.start.is_none() && s.build.is_none() && shown > 0 {
            s.champion_id = shown;
        }
    }
}

pub(super) async fn handle_session(app: &AppHandle, shared: &Arc<Shared>, session: Option<Value>) {
    let Some((session, me)) = session
        .as_ref()
        .and_then(|s| Some((s, champselect::parse(s)?)))
    else {
        shared.select.lock().await.forget_session();
        update(app, shared, left_session).await;
        return;
    };
    let draft = champselect::parse_draft(session);
    // Vez de banir: só avisa a janela quando muda (a sessão chega a cada segundo).
    let can_ban = champselect::my_ban_action(session).is_some();
    let can_pick = champselect::my_pick_action(session).is_some();
    // Overlay: você na partida é achado pelo campeão (o app não lê nomes).
    if me.current_champion() > 0 {
        let alias = shared
            .champion(me.current_champion())
            .await
            .map(|c| c.alias);
        shared.overlay.set_champion(alias);
    }
    let lane = me
        .position
        .as_deref()
        .and_then(champselect::lolalytics_lane);
    // Tudo numa trava: a sessão muda a cada segundo (timer) e só reagimos quando o que importa
    // muda (o time visível, a sua posição, o seu campeão).
    let seen = shared
        .select
        .lock()
        .await
        .observe(&me, draft, lane, &shared.build_gen);
    let turn_changed = {
        let s = shared.snapshot.lock().await;
        (s.can_ban, s.can_pick) != (can_ban, can_pick)
    };
    if seen.draft_view.is_none() && !seen.me_changed && !turn_changed {
        return;
    }
    let refresh = seen.draft_view.is_some();
    let start = seen.start;
    update(app, shared, |s| {
        show_session(s, &me, seen, (can_ban, can_pick));
    })
    .await;
    if refresh {
        spawn_refresh_advice(app, shared);
    }
    if let Some(generation) = start {
        let auto = shared.settings.lock().await.auto_import;
        let (app, shared) = (app.clone(), shared.clone());
        let lane = lane.map(String::from);
        tauri::async_runtime::spawn(async move {
            load_build(&app, &shared, me.champion_id, lane, auto, generation).await;
        });
    }
}

/// Refaz a sugestão de bans e depois a de picks (uma de cada vez: o lolalytics recebe 1 pedido por
/// segundo).
pub(super) async fn refresh_advice(app: &AppHandle, shared: &Arc<Shared>) {
    refresh_bans(app, shared).await;
    refresh_picks(app, shared).await;
}

/// [`refresh_advice`] em segundo plano.
pub(super) fn spawn_refresh_advice(app: &AppHandle, shared: &Arc<Shared>) {
    let (app, shared) = (app.clone(), shared.clone());
    tauri::async_runtime::spawn(async move { refresh_advice(&app, &shared).await });
}
