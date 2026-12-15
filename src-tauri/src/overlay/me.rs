//! Você na partida: o campeão travado na seleção, o build importado e como achar você na lista de
//! jogadores da API da partida (o app não lê nomes).

use crate::assets::Assets;
use crate::fit::{Profile, Style};
use crate::live::{Game, Player, Team};
use crate::mayhem::Cards;
use std::sync::Arc;

#[derive(Debug, Default, Clone)]
pub struct Me {
    pub alias: Option<String>,
    pub path: Vec<i64>,
    /// Ordem de compra da "Outra build" do conjunto de itens (vazia = só a `path`): o lembrete
    /// passa para ela quando você compra mais itens dela que da escolhida (`active_path`).
    pub alt_path: Vec<i64>,
    /// Ordem de habilidades do build importado ("QWEQQRQEQEREEWW"; a 1ª letra é o nível 1).
    pub skills: String,
    /// Cartas do ARAM: Desordem e o campeão (alias) delas.
    pub cards: Option<(String, Arc<Cards>)>,
    /// Perfil da build (arredondado) com que as cartas foram ordenadas.
    pub cards_build: Option<[u8; 7]>,
    /// Estilo de build escolhido na janela (no lugar da build importada).
    pub style: Option<Style>,
    /// Ordem de compra do build em tela, para as cartas quando ele não foi importado.
    pub shown_path: Vec<i64>,
    /// Seu lado na partida (do `lineup.rs`, pelo seu PUUID na sessão do gameflow): desempata
    /// quando os dois times têm o seu campeão.
    pub side: Option<Team>,
}

impl Me {
    /// Outro campeão (`alias`): o build, as cartas e o estilo guardados eram do anterior (de outra
    /// partida ou de uma troca) e deixam de valer. O mesmo campeão mantém tudo.
    pub(super) fn switch_to(&mut self, alias: String) {
        if self.alias.as_deref() != Some(alias.as_str()) {
            self.alias = Some(alias);
            self.forget_build();
        }
    }
    /// Esquece o build, as cartas e o estilo (campeão ou seleção nova).
    pub(super) fn forget_build(&mut self) {
        self.path.clear();
        self.alt_path.clear();
        self.skills.clear();
        self.shown_path.clear();
        self.cards = None;
        self.cards_build = None;
        self.style = None;
    }
    /// A ordem que o lembrete segue: a da build escolhida, ou a da outra build do conjunto de
    /// itens se na mochila há mais itens só dela que só da escolhida (empate fica na escolhida).
    /// O jogo não diz qual conjunto está aberto na loja: o que você comprou é o que diz.
    pub fn active_path(&self, me: &Player, assets: &Assets) -> &[i64] {
        if self.alt_path.is_empty() {
            return &self.path;
        }
        let roots: Vec<i64> = me
            .items
            .iter()
            .map(|(id, _)| assets.item_root(*id))
            .collect();
        let only = |a: &[i64], b: &[i64]| {
            a.iter()
                .map(|id| assets.item_root(*id))
                .filter(|r| roots.contains(r) && !b.iter().any(|x| assets.item_root(*x) == *r))
                .count()
        };
        if only(&self.alt_path, &self.path) > only(&self.path, &self.alt_path) {
            &self.alt_path
        } else {
            &self.path
        }
    }

    /// Você na partida (`find_me`).
    pub(crate) fn find<'a>(&self, game: &'a Game) -> Option<&'a Player> {
        find_me(game, self.alias.as_deref(), self.side)
    }

    /// A build planejada: o estilo escolhido na janela, senão a importada.
    pub(crate) fn plan(&self, assets: &Assets) -> Option<Profile> {
        match self.style {
            Some(s) => Some(Profile::of_style(s)),
            None => Profile::of_path(&self.path, assets)
                .or_else(|| Profile::of_path(&self.shown_path, assets)),
        }
    }

    /// As cartas do campeão `alias`, se são as dele.
    pub(crate) fn cards_of(&self, alias: &str) -> Option<&Arc<Cards>> {
        self.cards
            .as_ref()
            .filter(|(a, _)| a.eq_ignore_ascii_case(alias))
            .map(|(_, c)| c)
    }
}

/// Você na lista de jogadores: pelo campeão travado na seleção (o app não lê nomes). Sem ele (app
/// aberto no meio da partida), pelos ids das suas habilidades: "ChogathQ" começa com o alias do
/// campeão. Vale o alias mais comprido ("ViegoQ" também começa com "Vi"). Às cegas os dois times
/// podem ter o mesmo campeão: aí desempata pelo seu lado (`side`) e pelo seu nível (`untie`).
pub(crate) fn find_me<'a>(
    game: &'a Game,
    alias: Option<&str>,
    side: Option<Team>,
) -> Option<&'a Player> {
    if let Some(alias) = alias {
        let locked: Vec<&Player> = game
            .players
            .iter()
            .filter(|p| p.alias.eq_ignore_ascii_case(alias))
            .collect();
        if !locked.is_empty() {
            return untie(game, locked, side);
        }
    }
    // "chogathq" começa com "Chogath", sem diferença de maiúsculas (e sem alocar).
    let starts = |id: &str, alias: &str| {
        id.as_bytes()
            .get(..alias.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(alias.as_bytes()))
    };
    let matches =
        |p: &&Player| !p.alias.is_empty() && game.ability_ids.iter().any(|i| starts(i, &p.alias));
    let longest = game
        .players
        .iter()
        .filter(matches)
        .map(|p| p.alias.len())
        .max()?;
    // Dois aliases do mesmo tamanho que começam o mesmo id são o mesmo campeão.
    let found = game
        .players
        .iter()
        .filter(matches)
        .filter(|p| p.alias.len() == longest)
        .collect();
    untie(game, found, side)
}

/// Um só candidato: é você. Mais de um (o mesmo campeão nos dois times): fica o do seu lado, depois
/// o do seu nível; o desempate que tiraria todos é ignorado. Continuando empatado, ninguém.
fn untie<'a>(game: &Game, mut found: Vec<&'a Player>, side: Option<Team>) -> Option<&'a Player> {
    if found.len() > 1
        && let Some(side) = side
        && found.iter().any(|p| p.team == side)
    {
        found.retain(|p| p.team == side);
    }
    if found.len() > 1
        && let Some(level) = game.level
        && found.iter().any(|p| p.level == level)
    {
        found.retain(|p| p.level == level);
    }
    match found.as_slice() {
        [p] => Some(p),
        _ => None,
    }
}
