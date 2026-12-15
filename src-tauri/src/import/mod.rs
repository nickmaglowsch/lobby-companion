//! Escritas no cliente. Só estes módulos escrevem, e só nos caminhos de `lcu::WRITE_ALLOW`.
//!
//! Aqui ficam as regras da importação (o que vai, com que nome, para qual modo); quem escreve são
//! os filhos (`runes::apply`, `itemset::apply`, `spells::apply`). Este arquivo só lê (GET).

pub mod ban;
pub mod itemset;
pub mod pick;
pub mod runes;
pub mod spells;

use crate::assets::Assets;
use crate::champselect::{self, Me};
use crate::i18n::Lang;
use crate::lcu::Lcu;
use crate::lola::model::Build;
use crate::metric::Metric;
use crate::mode::{self, Mode};
use crate::own_runes::{self, Chosen, OwnPage};
use crate::settings::Settings;
use serde::Serialize;
use spells::SpellStep;

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub ok: bool,
    pub msg: String,
}

impl Outcome {
    pub(crate) fn ok(msg: impl Into<String>) -> Self {
        Self {
            ok: true,
            msg: msg.into(),
        }
    }
    pub(crate) fn fail(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            msg: msg.into(),
        }
    }
    pub(crate) fn from(r: Result<String, String>) -> Self {
        match r {
            Ok(m) => Self::ok(m),
            Err(e) => Self::fail(e),
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ImportReport {
    pub runes: Option<Outcome>,
    pub items: Option<Outcome>,
    pub spells: Option<Outcome>,
}

impl ImportReport {
    /// Atualiza só o que esta importação tocou (mudar a runa não apaga o aviso dos itens).
    pub(crate) fn merge(&mut self, new: ImportReport) {
        self.runes = new.runes.or(self.runes.take());
        self.items = new.items.or(self.items.take());
        self.spells = new.spells.or(self.spells.take());
    }
}

/// O que uma importação deve escrever no cliente.
#[derive(Debug, Clone, Copy)]
pub struct Scope {
    pub runes: bool,
    pub items: bool,
    pub spells: bool,
}

impl Scope {
    pub const ALL: Self = Self {
        runes: true,
        items: true,
        spells: true,
    };
    pub const RUNES: Self = Self {
        runes: true,
        items: false,
        spells: false,
    };
    pub const ITEMS: Self = Self {
        runes: false,
        items: true,
        spells: false,
    };
}

/// O build em tela e o que vale para ele, lidos juntos por quem importa.
pub struct Job<'a> {
    pub build: &'a Build,
    pub champion_id: i64,
    /// Núcleo escolhido na janela (`None` = o mais jogado).
    pub core_choice: Option<&'a [String]>,
    pub assets: &'a Assets,
    pub settings: &'a Settings,
    /// A página de runas própria escolhida do campeão (vence o lolalytics).
    pub own_page: Option<&'a OwnPage>,
}

/// O que o overlay guarda do build importado (o app aplica depois de importar).
pub struct OverlayPaths {
    /// Alias do campeão no cliente (o mesmo do `rawChampionName` da API da partida).
    pub alias: Option<String>,
    /// Ordem de habilidades (próxima habilidade a subir na partida).
    pub skills: String,
    /// Ordens de compra da build escolhida e da "Outra build" (lembrete do próximo item), quando o
    /// conjunto de itens foi importado.
    pub buy: Option<(Vec<i64>, Vec<i64>)>,
}

/// Uma mudança feita na janela pode ir sozinha para o cliente?
/// Nunca durante a partida; na seleção, só se a janela mostra o campeão do próprio jogador
/// (olhar o build de outro campeão não pode trocar as runas de quem já escolheu).
pub fn may_apply(phase: &str, in_select: bool, me: Option<&Me>, viewed: i64) -> bool {
    if viewed <= 0 || mode::in_game(phase) {
        return false;
    }
    !in_select || me.is_some_and(|m| m.current_champion() == viewed)
}

/// O build pode ir para o cliente com a sala nesse modo? Senão, a chave da mensagem.
pub fn may_import(room: Option<Mode>, aram_build: bool) -> Result<(), &'static str> {
    match room {
        Some(Mode::Other) => Err("import.unsupportedMode"),
        Some(m) if m.is_aram() != aram_build => Err("import.otherMode"),
        _ => Ok(()),
    }
}

/// Nomes que vão para o cliente (página de runas, conjunto de itens) no idioma do app; os prefixos
/// `LC:`/`lc-` não mudam: é por eles que achamos o que é nosso.
struct Labels {
    champion: String,
    /// Título do conjunto: a lane, ou "lane vs Viego" no confronto.
    set: String,
    /// Nome da página, curto (o cliente corta): a lane, ou só "vs Viego" no confronto.
    page: String,
}

impl Labels {
    fn of(job: &Job, lang: Lang) -> Self {
        let (build, assets) = (job.build, job.assets);
        let champion = assets
            .champion(job.champion_id)
            .map(|c| c.name.clone())
            .unwrap_or_default();
        let lane = if build.aram {
            lang.t("mode.aram")
        } else {
            champselect::lane_label(lang, &build.lane)
        };
        // Build de confronto: "vs Viego" no nome da página e no título do conjunto.
        let vs = build
            .vs
            .as_ref()
            .and_then(|v| assets.champion(v.champion_id))
            .map(|c| c.name.clone());
        let (set, page) = match &vs {
            Some(v) => (
                lang.tf("itemset.vs", &[("lane", &lane), ("champion", v)]),
                lang.tf("runes.vs", &[("champion", v)]),
            ),
            None => (lane.clone(), lane),
        };
        Self {
            champion,
            set,
            page,
        }
    }
}

/// Importa o build de `job` no cliente: só o modo da sala; runas, conjunto de itens e feitiços
/// conforme `scope` e as configurações. Erro só quando o build é de outro modo (nada vai);
/// depois disso, cada parte dá o seu resultado no relatório.
pub async fn run(
    lcu: &Lcu,
    job: &Job<'_>,
    scope: Scope,
    lang: Lang,
) -> Result<(ImportReport, OverlayPaths), String> {
    let (build, assets, settings) = (job.build, job.assets, job.settings);
    // Só importa o build do modo da sala: nada em modos sem dados (Arena, Desordem Raiz…), nem
    // build do Rift no ARAM ou o contrário.
    if let Err(key) = may_import(Mode::of_room(lcu).await, build.aram) {
        return Err(lang.t(key));
    }
    let mut overlay = OverlayPaths {
        alias: assets.champion(job.champion_id).map(|c| c.alias.clone()),
        skills: build.skill_order.clone().unwrap_or_default(),
        buy: None,
    };
    let labels = Labels::of(job, lang);
    let min_games = build.min_games(settings.min_games);
    let mut rep = ImportReport::default();

    if scope.runes && settings.import_runes {
        // A página escolhida do campeão vale em qualquer lane e confronto.
        let body = match own_runes::choose(
            own_runes::RuneChoice::of_setting(&settings.rune_choice),
            build.runes_pick.as_ref(),
            build.runes_win.as_ref(),
            job.own_page,
            build.wr,
            min_games,
        ) {
            Chosen::None => Err(lang.t("import.noRunes")),
            Chosen::Lola(set) => runes::page_body(
                &runes::page_name(&labels.champion, &labels.page),
                set,
                assets,
            ),
            // A sua página: o nome dela vai no lugar da lane ("LC: Ahri Full AP").
            Chosen::Own(page) => runes::own_page_body(
                &runes::page_name(&labels.champion, &page.name),
                page,
                assets,
            ),
        };
        rep.runes = Some(match body {
            Err(e) => Outcome::fail(e),
            Ok(body) => {
                Outcome::from(runes::apply(lcu, &body, settings.replace_current_page).await)
            }
        });
    }
    if scope.items && settings.import_items {
        let plan = itemset::Plan::new(build, assets, min_games, job.core_choice);
        let info = itemset::SetInfo {
            champion_id: job.champion_id,
            champion_name: &labels.champion,
            lane_label: &labels.set,
            lang,
            metric: Metric::from_setting(&settings.metric),
        };
        rep.items = Some(Outcome::from(
            itemset::apply(lcu, itemset::item_set(&plan, &info)).await,
        ));
        overlay.buy = Some(plan.paths());
    }
    if scope.spells && settings.import_spells {
        let session = lcu
            .get("/lol-champ-select/v1/session")
            .await
            .ok()
            .as_ref()
            .and_then(champselect::parse);
        let rec = spells::recommended(build);
        let step = spells::choose(&rec, session.as_ref(), job.champion_id, settings.flash_slot);
        rep.spells = match step {
            None => None,
            Some(SpellStep::Missing) => Some(Outcome::fail(lang.t("import.noSpells"))),
            Some(SpellStep::Already) => Some(Outcome::ok(lang.t("import.spellsAlready"))),
            Some(SpellStep::Apply(pair)) => Some(Outcome::from(spells::apply(lcu, pair).await)),
        };
    }
    Ok((rep, overlay))
}
