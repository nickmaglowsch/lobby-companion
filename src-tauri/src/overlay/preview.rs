//! Quadro de exemplo do modo de ajuste fora da partida (para pôr as janelinhas no lugar).

use super::frame::{
    Cs, Frame, Graph, InhibTimer, LaneDiff, NextSkill, ObjectiveTimer, Opponent, Stats, graph_rect,
};
use super::map::minimap_point;
use crate::enemy_spells;
use crate::fit::Style;
use crate::hud::{self, HudConfig};
use crate::mayhem::Cards;
use crate::scout;
use crate::settings::OverlaySettings;
use crate::shop::NextItem;
use crate::versus;
use std::sync::Arc;

/// Cartas de exemplo do modo de ajuste (sem nomes de cartas de verdade: só para posicionar).
fn preview_cards() -> Arc<Cards> {
    use crate::mayhem::{Card, Rarity, Tag};
    let list = |rarity: Rarity, label: &str| -> Vec<Card> {
        [
            Tag::Strong,
            Tag::Combo,
            Tag::Build,
            Tag::Popular,
            Tag::Popular,
            Tag::Popular,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, tag)| Card {
            name: format!("{label} {}", i + 1),
            icon: String::new(),
            rarity,
            pick_rate: 60.0 - 7.0 * i as f64,
            tag,
            off: false,
        })
        .collect()
    };
    Arc::new(Cards {
        champion_id: 0,
        patch: String::new(),
        date: String::new(),
        prismatic: list(Rarity::Prismatic, "◆"),
        gold: list(Rarity::Gold, "●"),
        silver: list(Rarity::Silver, "○"),
        combos: Vec::new(),
        avoid: Vec::new(),
        by_build: true,
        style: Some(Style::Ap),
        ranked: Vec::new(),
    })
}

/// Quadro de exemplo para o modo de ajuste fora da partida.
pub fn preview_frame(settings: &OverlaySettings, hud_cfg: &HudConfig, w: f64, h: f64) -> Frame {
    let minimap = hud::minimap(w, h, hud_cfg);
    let (ix, iy) = minimap_point(&minimap, (11598.0, 11667.0));
    let points: Vec<(f64, f64)> = (0..=90)
        .map(|i| {
            let t = f64::from(i) * 10.0;
            (t, (t / 60.0).sin() * 900.0 + t * 6.0)
        })
        .collect();
    Frame {
        preview: true,
        edit: true,
        visible: true,
        tab: true,
        width: w,
        height: h,
        scale: hud::ui_scale(w, h),
        game_time: 900.0,
        minimap: Some(minimap),
        scoreboard: Some(hud::scoreboard(w, h)),
        inhibitors: vec![InhibTimer {
            x: ix,
            y: iy,
            seconds: 154.0,
            ally: false,
        }],
        next_item: Some(NextItem {
            id: 3068,
            cost: 2700,
            part: None,
        }),
        next_skill: Some(NextSkill {
            key: "Q".into(),
            order: vec!["Q".into(), "E".into(), "W".into()],
        }),
        objectives: vec![
            ObjectiveTimer {
                kind: "dragon".into(),
                seconds: 48.0,
                soon: true,
            },
            ObjectiveTimer {
                kind: "baron".into(),
                seconds: 215.0,
                soon: false,
            },
            ObjectiveTimer {
                kind: "herald".into(),
                seconds: 95.0,
                soon: false,
            },
            ObjectiveTimer {
                kind: "cannon".into(),
                seconds: 22.0,
                soon: false,
            },
        ],
        counters: vec![crate::counter::Counter {
            kind: "antiheal".into(),
            item: 3123,
            cost: 800,
            ready: true,
            amount: 3.0,
        }],
        cs: Some(Cs {
            total: 112,
            per_min: 7.5,
        }),
        opponent: Some(Opponent {
            alias: "Viego".into(),
            cs: 12,
            level: 1,
            gold: -450,
        }),
        stats: Some(Stats {
            kills: 4,
            deaths: 2,
            assists: 7,
            kda: 5.5,
            kill_share: Some(0.61),
            vision_per_min: 1.1,
        }),
        no_trinket: true,
        versus: Some(versus::preview()),
        lanes: (0..5)
            .map(|row| {
                let (x, y) = hud::scoreboard_row_center(row, w, h);
                LaneDiff {
                    x,
                    y,
                    gold: [200, 1350, 75, 900, 410][row],
                    ally_ahead: row % 2 == 0,
                }
            })
            .collect(),
        graph: Some(Graph {
            rect: graph_rect(w, h),
            points,
        }),
        cards: Some(preview_cards()),
        spells: [(103, 4, 0, 272.0), (31, 14, 2, 95.0)]
            .map(|(champion_id, spell, row, seconds)| {
                let r = hud::scoreboard_enemy_spell(row, 0, w, h);
                enemy_spells::View {
                    champion_id,
                    spell,
                    ready: 900.0 + seconds,
                    seconds,
                    x: r.x + r.w / 2.0,
                    y: r.y + r.h / 2.0,
                }
            })
            .to_vec(),
        scout: Some(scout::preview()),
        loading: false,
        goal: Some(crate::progress::preview().0),
        toast: Some(crate::progress::preview().1),
        settings: settings.clone(),
    }
}
