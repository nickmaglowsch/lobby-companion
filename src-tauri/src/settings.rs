//! Configurações do usuário (JSON na pasta de configuração do app).

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Filtro de elo do lolalytics: emerald_plus, diamond_plus, master_plus, all…
    pub tier: String,
    /// all, br, euw, kr, na…
    pub region: String,
    /// "" = patch atual; "7"/"30" = últimos dias; "16.23" = patch fixo.
    pub patch: String,
    /// Importa sozinho quando você trava o campeão.
    pub auto_import: bool,
    pub import_runes: bool,
    pub import_items: bool,
    pub import_spells: bool,
    /// "pick" = página mais jogada; "win" = maior win rate.
    pub rune_choice: String,
    /// Amostra mínima para um item entrar no conjunto.
    pub min_games: u64,
    /// Sem espaço para página nova: substituir a página atual (apaga uma página sua).
    pub replace_current_page: bool,
    /// Tecla do Flash quando não dá para deduzir: 1 = D, 2 = F.
    pub flash_slot: u8,
    /// Abre a janela na análise quando a partida termina (`review.rs`).
    pub post_game: bool,
    /// Sugere bans pelos campeões do seu time (um build geral por campeão do time).
    pub suggest_bans: bool,
    /// Sugere pick para a sua posição (counter + sinergia + força na lane).
    pub suggest_picks: bool,
    /// Na seleção, o seu histórico contra cada inimigo como oponente de rota (`matchups.rs`; só as
    /// suas partidas guardadas no `profile.json`).
    pub matchup_history: bool,
    /// Na seleção, em que fase da partida cada time é mais forte (`plan.rs`; WR por duração do
    /// lolalytics, um build geral por campeão travado, com o cache de sempre).
    pub game_plan: bool,
    /// Na seleção, "Seu plano": o que as suas partidas guardadas dizem dos seus erros que se repetem
    /// (`history.rs`; só o `profile.json`).
    pub own_plan: bool,
    /// Regra de parada da sessão (pedido do usuário em 2026-12-10, fase 4 do plano de análises): a
    /// janela conta a sessão e só avisa; nunca impede de jogar. Desligada por padrão.
    pub stop_rule: StopRule,
    /// Candidatos da sugestão de pick: "mastery" = seu pool (maestria); "tier" = tier list da lane.
    pub pick_pool: String,
    /// Métrica das sugestões de ban e pick: "wpa" (probabilidade de vitória adicionada) ou
    /// "wr" (pontos de win rate, a conta original). Ver `metric.rs`.
    pub metric: String,
    /// Procura versão nova no GitHub Releases ao abrir e a cada 6 h (só avisa; instalar é no clique).
    pub check_updates: bool,
    /// Layout da janela: "phase" (por fase), "grid" (grade), "tabs" (abas) ou "classic" (lista com rolagem).
    pub layout: String,
    /// Idioma: "" = automático (do cliente do League); senão um locale do cliente ("pt_BR").
    pub language: String,
    /// Último locale lido do cliente (`GET /riotclient/region-locale`): o app abre sem o cliente
    /// e precisa lembrar o idioma.
    pub client_locale: String,
    /// Tema (`themes.rs`): o id de um que vem com o app ou de um arquivo do usuário.
    pub theme: String,
    /// Tamanho da janela que o tema pede (fora do layout clássico).
    pub theme_size: Option<(f64, f64)>,
    /// Overlay na partida (`overlay.rs`).
    pub overlay: OverlaySettings,
    /// Cópia do histórico na nuvem (`backup.rs`, issue 106): a chave fica nas configurações da sua
    /// conta Riot, e só o arquivo cifrado vai para o nosso servidor. Desligada por padrão.
    pub cloud_backup: bool,
    /// Pasta sincronizada (OneDrive, Drive…) onde cada PC grava a cópia dele (`backup.rs`).
    /// Vazia = desligada. Só o backend muda (o jogador escolhe a pasta no diálogo do Windows).
    pub backup_dir: String,
}

/// Regra de parada (`Settings::stop_rule`): parar depois de `losses` derrotas na sessão (sem
/// refeitas) ou depois das `until` ("HH:MM", hora local). A conta é na janela (`session` de
/// `profile.ts`); aqui só a opção, validada ao ler (do arquivo ou da janela): fora de 1–10 ou fora de
/// "HH:MM" vira `None` (o critério não vale), sem perder o resto das configurações.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct StopRule {
    pub enabled: bool,
    #[serde(deserialize_with = "stop_losses")]
    pub losses: Option<u8>,
    #[serde(deserialize_with = "stop_until")]
    pub until: Option<String>,
}

/// Derrotas da regra de parada: de 1 a 10.
pub const STOP_LOSSES: std::ops::RangeInclusive<u8> = 1..=10;

impl Default for StopRule {
    fn default() -> Self {
        Self {
            enabled: false,
            losses: Some(3),
            until: None,
        }
    }
}

fn stop_losses<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u8>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .filter(|n| STOP_LOSSES.contains(n)))
}

fn stop_until<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(v.as_str().and_then(clock))
}

/// "HH:MM" (ou "H:MM") de 00:00 a 23:59, devolvido com os dois dígitos; o resto, `None`.
pub fn clock(text: &str) -> Option<String> {
    let (h, m) = text.trim().split_once(':')?;
    let digits = |s: &str, len: std::ops::RangeInclusive<usize>| {
        len.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
    };
    if !digits(h, 1..=2) || !digits(m, 2..=2) {
        return None;
    }
    let (h, m): (u8, u8) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

/// Overlay na partida: liga e desliga cada recurso, tecla do placar e posição das janelinhas.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct OverlaySettings {
    pub enabled: bool,
    /// Timer de volta dos inibidores no minimapa.
    pub inhibitors: bool,
    /// Próximo item do build importado quando o ouro dá.
    pub next_item: bool,
    /// Diferença de ouro em itens por rota (com a tecla do placar).
    pub gold_diff: bool,
    pub cs_per_min: bool,
    /// Você contra a média de outro elo no mesmo minuto (`versus.rs`).
    pub versus: bool,
    /// Elo da comparação: "" = o próximo do seu; "same" = o seu; senão um de `versus::TIERS`.
    pub versus_tier: String,
    /// Gráfico do ouro em itens dos times (com a tecla do placar).
    pub gold_graph: bool,
    /// Próxima habilidade a subir pela ordem do build importado, quando você tem ponto.
    pub skill_order: bool,
    /// Volta do dragão e do Barão depois de abatidos (o jogo anuncia o abate para todos).
    pub objectives: bool,
    /// Contagem até a próxima onda com tropa de cerco (canhão), pelo relógio do jogo (`waves.rs`).
    pub waves: bool,
    /// Contagem até o nascimento das Vastilarvas e do Arauto (horários fixos do mapa).
    pub spawns: bool,
    /// Item contra a composição inimiga: corte de cura, armadura ou resistência mágica pelos itens
    /// que o placar mostra (`counter.rs`).
    pub counter_items: bool,
    /// Você contra o inimigo da sua posição: CS, nível e ouro em itens (o que o placar mostra).
    pub opponent: bool,
    /// Suas estatísticas: KDA, participação em abates e placar de visão por minuto.
    pub stats: bool,
    /// Aviso quando você está sem berloque.
    pub trinket: bool,
    /// Cartas do ARAM: Desordem (com a tecla do placar).
    pub cards: bool,
    /// Marca as cartas oferecidas no ARAM: Desordem lendo a tela (`offer.rs`). Desligado por padrão.
    pub offered: bool,
    /// Scout dos dois times, no carregamento e com a tecla do placar (`scout.rs`).
    pub scout: bool,
    /// WR da temporada no OP.GG para o scout: manda o Riot ID de quem o jogo mostra (`opgg.rs`).
    /// Desligado por padrão.
    pub opgg: bool,
    /// Timer dos feitiços inimigos, marcado com Alt+clique no placar (`enemy_spells.rs`). Desligado
    /// por padrão.
    pub spells: bool,
    /// Com o timer ligado, o clique copia o texto para você colar no chat.
    pub spells_copy: bool,
    /// Tecla do placar (código virtual do Windows; 9 = Tab).
    pub scoreboard_key: u32,
    /// Posição de cada janelinha (no JSON, `csPos`, `itemPos`… direto no bloco do overlay).
    #[serde(flatten)]
    pub pos: WidgetPositions,
    /// Meta do foco e aviso de conquista na partida (`progress.rs`).
    pub goals: bool,
    /// Som do aviso (ligado baixo por padrão, pedido do usuário) e o volume, de 0 a 100.
    pub sound: bool,
    pub volume: u8,
    /// Tamanho que o jogador deu a cada janelinha (`OVERLAY_WIDGETS`) no modo de ajuste: multiplica
    /// o do tema. Sem a chave = 1.
    pub sizes: BTreeMap<String, f64>,
    /// Widgets de navegador (`web.rs`): uma página fixa cada, quantos o jogador quiser.
    pub webs: Vec<WebWidget>,
}

/// Posição das janelinhas do overlay que se arrastam (`OVERLAY_WIDGETS`), em fração da tela do jogo
/// (canto superior esquerdo). `None` = a do tema.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct WidgetPositions {
    /// CS/min.
    pub cs_pos: Option<(f64, f64)>,
    /// Próximo item.
    pub item_pos: Option<(f64, f64)>,
    /// Cartas do ARAM: Desordem.
    pub cards_pos: Option<(f64, f64)>,
    /// Feitiços inimigos.
    pub spells_pos: Option<(f64, f64)>,
    pub scout_pos: Option<(f64, f64)>,
    /// Meta do foco.
    pub goal_pos: Option<(f64, f64)>,
    /// Próxima habilidade.
    pub skill_pos: Option<(f64, f64)>,
    pub objectives_pos: Option<(f64, f64)>,
    /// Adversário da rota.
    pub opponent_pos: Option<(f64, f64)>,
    /// Suas estatísticas.
    pub stats_pos: Option<(f64, f64)>,
    /// Aviso do berloque.
    pub trinket_pos: Option<(f64, f64)>,
}

impl WidgetPositions {
    /// A posição de uma janelinha pelo nome (`OVERLAY_WIDGETS`); `None` = não existe.
    pub fn slot_mut(&mut self, widget: &str) -> Option<&mut Option<(f64, f64)>> {
        Some(match widget {
            "cs" => &mut self.cs_pos,
            "item" => &mut self.item_pos,
            "cards" => &mut self.cards_pos,
            "spells" => &mut self.spells_pos,
            "scout" => &mut self.scout_pos,
            "goal" => &mut self.goal_pos,
            "skill" => &mut self.skill_pos,
            "objectives" => &mut self.objectives_pos,
            "opponent" => &mut self.opponent_pos,
            "stats" => &mut self.stats_pos,
            "trinket" => &mut self.trinket_pos,
            _ => return None,
        })
    }
}

/// Widget de navegador no overlay (`web.rs`, pedido do usuário em 2026-12-05): uma página fixa numa
/// janelinha própria, por cima do jogo, que só aceita o mouse com ele em cima.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct WebWidget {
    /// Fixo enquanto o widget existe (a janela é `web-<id>`).
    pub id: u32,
    pub name: String,
    pub url: String,
    /// Tecla que mostra e esconde (código virtual do Windows; 0 = nenhuma).
    pub hotkey: u32,
    /// Modificadores da tecla, todos exigidos e só eles: 1 = Ctrl, 2 = Shift, 4 = Alt.
    pub hotkey_mods: u8,
    /// `true` = fica aberto; `false` = só com a tecla do placar segurada (ou aberto pela tecla dele).
    pub pinned: bool,
    /// Volume da página, de 0 a 100.
    pub volume: u8,
    /// Canto superior esquerdo em fração da tela do jogo. `None` = padrão.
    pub pos: Option<(f64, f64)>,
    /// Tamanho da página em pixels da tela (CSS), sem a barra.
    pub width: u32,
    pub height: u32,
}

/// Janelinhas do overlay que se arrastam e mudam de tamanho no modo de ajuste.
pub const OVERLAY_WIDGETS: [&str; 11] = [
    "cs",
    "item",
    "cards",
    "spells",
    "scout",
    "goal",
    "skill",
    "objectives",
    "opponent",
    "stats",
    "trinket",
];

/// Limites do tamanho de um widget de navegador (largura, altura).
pub const WEB_MIN: (u32, u32) = (200, 120);
pub const WEB_MAX: (u32, u32) = (1920, 1440);
/// Quantos widgets de navegador no máximo (cada um é um navegador inteiro na memória).
pub const WEB_LIMIT: usize = 8;

impl Default for WebWidget {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            url: String::new(),
            hotkey: 0,
            hotkey_mods: 0,
            pinned: true,
            volume: 50,
            pos: None,
            width: 400,
            height: 260,
        }
    }
}

impl WebWidget {
    /// Valores dentro dos limites (o arquivo e a janela podem mandar qualquer coisa).
    pub fn clean(&mut self) {
        self.name = self.name.trim().chars().take(24).collect();
        self.url = self.url.trim().chars().take(2048).collect();
        self.hotkey = if self.hotkey < 256 { self.hotkey } else { 0 };
        self.hotkey_mods &= 7;
        self.volume = self.volume.min(100);
        self.width = self.width.clamp(WEB_MIN.0, WEB_MAX.0);
        self.height = self.height.clamp(WEB_MIN.1, WEB_MAX.1);
        self.pos = self
            .pos
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .map(|(x, y)| (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
    }
}

/// Lista de widgets de navegador limpa: no máximo `WEB_LIMIT`, cada um com um id próprio e diferente
/// de zero (um widget novo da janela chega com 0).
pub fn clean_webs(list: &mut Vec<WebWidget>) {
    list.truncate(WEB_LIMIT);
    let mut seen = std::collections::BTreeSet::new();
    let mut next = list.iter().map(|w| w.id).max().unwrap_or(0);
    for w in list.iter_mut() {
        w.clean();
        if w.id == 0 || !seen.insert(w.id) {
            next += 1;
            w.id = next;
            seen.insert(next);
        }
    }
}

impl Default for OverlaySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            inhibitors: true,
            next_item: true,
            gold_diff: true,
            cs_per_min: true,
            versus: true,
            versus_tier: String::new(),
            gold_graph: true,
            skill_order: true,
            objectives: true,
            waves: true,
            spawns: true,
            counter_items: true,
            opponent: true,
            stats: true,
            trinket: true,
            cards: true,
            offered: false,
            scout: true,
            opgg: false,
            spells: false,
            spells_copy: true,
            scoreboard_key: 9,
            pos: WidgetPositions::default(),
            goals: true,
            sound: true,
            volume: 30,
            sizes: BTreeMap::new(),
            webs: Vec::new(),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tier: "emerald_plus".into(),
            region: "all".into(),
            patch: String::new(),
            auto_import: true,
            import_runes: true,
            import_items: true,
            import_spells: true,
            rune_choice: "pick".into(),
            min_games: 200,
            replace_current_page: false,
            flash_slot: 1,
            post_game: true,
            suggest_bans: true,
            suggest_picks: true,
            matchup_history: true,
            game_plan: true,
            own_plan: true,
            stop_rule: StopRule::default(),
            pick_pool: "mastery".into(),
            metric: "wpa".into(),
            check_updates: true,
            layout: "phase".into(),
            language: String::new(),
            client_locale: String::new(),
            theme: crate::themes::DEFAULT.into(),
            theme_size: None,
            overlay: OverlaySettings::default(),
            cloud_backup: false,
            backup_dir: String::new(),
        }
    }
}

/// Tamanho que o jogador pode dar a uma janelinha do overlay (o mesmo intervalo do `scale` do tema).
pub fn widget_scale(v: f64) -> f64 {
    (v.clamp(0.5, 2.5) * 100.0).round() / 100.0
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::assets::write_atomic(path, &serde_json::to_vec_pretty(self).unwrap_or_default())
    }

    /// Tamanho da janela para o layout: (largura, altura, largura mínima, altura mínima).
    /// Os layouts novos cabem numa tela só; o clássico é uma coluna com rolagem.
    pub fn window_size(&self) -> (f64, f64, f64, f64) {
        Self::window_size_for(self.is_classic(), self.theme_size)
    }

    /// Layout "classic" (coluna com rolagem): o único com outro tamanho de janela.
    pub fn is_classic(&self) -> bool {
        self.layout == "classic"
    }

    pub fn window_size_for(classic: bool, theme: Option<(f64, f64)>) -> (f64, f64, f64, f64) {
        if classic {
            return (480.0, 780.0, 380.0, 480.0);
        }
        let (w, h) = theme.map_or((720.0, 636.0), Self::clamp_size);
        (w, h, 700.0, 616.0)
    }

    /// Limites do tamanho pedido por um tema (os mesmos da janela, `SPEC.app.window`).
    pub fn clamp_size((w, h): (f64, f64)) -> (f64, f64) {
        let fit = |v: f64, min: f64, max: f64| {
            if v.is_finite() {
                v.clamp(min, max)
            } else {
                min
            }
        };
        (fit(w, 720.0, 1600.0), fit(h, 636.0, 1000.0))
    }

    /// Idioma em uso: a configuração, senão o do cliente, senão o do sistema, senão inglês.
    pub fn locale(&self, system: Option<&str>) -> &'static str {
        crate::i18n::resolve(&self.language, &self.client_locale, system)
    }

    pub fn patch_opt(&self) -> Option<String> {
        let p = self.patch.trim();
        (!p.is_empty()).then(|| p.to_string())
    }
}

/// Mudar as configurações em memória e gravar o arquivo, com a trava delas o tempo todo.
impl crate::app::Shared {
    /// Muda e grava; devolve o que `f` devolver.
    pub async fn edit_settings<R>(&self, f: impl FnOnce(&mut Settings) -> R) -> Result<R, String> {
        self.try_edit_settings(|s| Ok(f(s))).await
    }

    /// Como `edit_settings`, mas `f` pode recusar: no erro, nada é gravado.
    pub async fn try_edit_settings<R>(
        &self,
        f: impl FnOnce(&mut Settings) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut s = self.settings.lock().await;
        let out = f(&mut s)?;
        s.save(&self.settings_path).map_err(|e| e.to_string())?;
        Ok(out)
    }
}

/// O que mudou nas configurações salvas pela janela (o que precisa ser refeito).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SettingsChange {
    /// Elo, região ou patch do lolalytics: o build em tela, os bans e os picks.
    pub filters: bool,
    pub runes: bool,
    pub items: bool,
    pub bans: bool,
    pub picks: bool,
}

/// O que refazer depois de salvar as configurações (`SettingsChange::redo`).
#[derive(Debug)]
pub struct Redo {
    /// Sugestão de pick.
    pub picks: bool,
    /// Sugestão de bans.
    pub bans: bool,
    /// Recarrega o build em tela, que já vai para o cliente.
    pub lookup: bool,
    /// Sem recarregar: importa de novo só essa parte do build em tela.
    pub apply: Option<crate::app::Scope>,
}

impl SettingsChange {
    /// `champion_id`: o campeão em tela (0 = nenhum); `in_select`: na seleção de campeões.
    pub fn redo(&self, champion_id: i64, in_select: bool) -> Redo {
        // Filtro mudou: recarrega o build em tela.
        let lookup = self.filters && champion_id > 0;
        // Os bans dependem do filtro. Fora da seleção, com campeão em tela, o lookup já recalcula.
        let lookup_redoes_bans = lookup && !in_select;
        let apply = !lookup && (self.runes || self.items);
        Redo {
            picks: self.picks || self.filters,
            bans: self.bans || (self.filters && !lookup_redoes_bans),
            lookup,
            apply: apply.then_some(crate::app::Scope {
                runes: self.runes,
                items: self.items,
                spells: false,
            }),
        }
    }
}

/// A janela manda as configurações inteiras, mas alguns campos são do backend: o idioma do cliente
/// (`detect_locale`), o tema (estúdio, `choose_theme`) e as posições e tamanhos do overlay (a janela
/// do overlay, `save_overlay_pos`/`_size`). Esses ficam como estão em `cur`; o volume vai até 100.
/// Devolve o que mudou.
pub fn keep_backend_fields(cur: &Settings, settings: &mut Settings) -> SettingsChange {
    settings.client_locale.clone_from(&cur.client_locale);
    settings.theme.clone_from(&cur.theme);
    settings.theme_size = cur.theme_size;
    settings.backup_dir.clone_from(&cur.backup_dir);
    let (o, c) = (&mut settings.overlay, &cur.overlay);
    o.pos.clone_from(&c.pos);
    o.volume = o.volume.min(100);
    o.sizes.clone_from(&c.sizes);
    crate::web::merge(&mut o.webs, &c.webs);
    let metric = cur.metric != settings.metric;
    SettingsChange {
        filters: cur.tier != settings.tier
            || cur.region != settings.region
            || cur.patch != settings.patch,
        runes: cur.rune_choice != settings.rune_choice,
        items: cur.min_games != settings.min_games || metric,
        bans: cur.suggest_bans != settings.suggest_bans || metric,
        picks: cur.suggest_picks != settings.suggest_picks
            || cur.pick_pool != settings.pick_pool
            || metric,
    }
}

/// Posição de uma janelinha do overlay, em fração da tela do jogo (0 a 1).
pub fn set_overlay_pos(s: &mut Settings, widget: &str, x: f64, y: f64) -> Result<(), String> {
    // NaN passaria pelo `clamp` e viraria `null` no JSON: o arquivo inteiro deixaria de abrir.
    if !x.is_finite() || !y.is_finite() {
        return Err("posição inválida".into());
    }
    let slot = s
        .overlay
        .pos
        .slot_mut(widget)
        .ok_or_else(|| format!("janelinha desconhecida: {widget}"))?;
    *slot = Some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
    Ok(())
}

/// Tamanho de uma janelinha (multiplica o do tema); 1 = o padrão, que não fica guardado.
pub fn set_overlay_size(s: &mut Settings, widget: &str, scale: f64) -> Result<(), String> {
    if !OVERLAY_WIDGETS.contains(&widget) {
        return Err(format!("janelinha desconhecida: {widget}"));
    }
    if !scale.is_finite() {
        return Err("tamanho inválido".into());
    }
    let scale = widget_scale(scale);
    if (scale - 1.0).abs() < 1e-3 {
        s.overlay.sizes.remove(widget);
    } else {
        s.overlay.sizes.insert(widget.to_string(), scale);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings;

    #[test]
    fn partial_json_uses_defaults() {
        let s: Settings = serde_json::from_str(r#"{"tier": "diamond_plus"}"#).unwrap();
        assert_eq!(s.tier, "diamond_plus");
        assert_eq!(s.min_games, 200);
        assert!(s.auto_import);
        assert_eq!(s.patch_opt(), None);
        assert!(s.suggest_picks && s.matchup_history && s.game_plan && s.own_plan);
        assert!(s.overlay.waves && s.overlay.spawns && s.overlay.counter_items);
        assert_eq!(s.pick_pool, "mastery");
        assert!(s.check_updates && s.post_game);
        assert_eq!(s.layout, "phase");
        assert_eq!((s.theme.as_str(), s.theme_size), ("hextec", None));
        assert_eq!(s.metric, "wpa");
        assert_eq!(s.language, "");
        assert_eq!(s.client_locale, "");
        assert_eq!(s.overlay, OverlaySettings::default());
        assert!(s.overlay.enabled && s.overlay.gold_graph);
        assert!(s.overlay.versus && s.overlay.versus_tier.is_empty());
        assert_eq!(s.overlay.scoreboard_key, 9);
        // Zona cinza da política da Riot: só liga quem marcar a caixa.
        assert!(!s.overlay.spells && s.overlay.spells_copy && s.overlay.scout);
        // Manda dado para fora do PC: só liga quem marcar a caixa.
        assert!(!s.overlay.opgg);
        // Bloco do overlay incompleto: o resto no padrão.
        let s: Settings =
            serde_json::from_str(r#"{"overlay": {"goldDiff": false, "csPos": [0.5, 0.25]}}"#)
                .unwrap();
        assert!(!s.overlay.gold_diff && s.overlay.next_item);
        assert_eq!(s.overlay.pos.cs_pos, Some((0.5, 0.25)));
        assert!(s.overlay.sizes.is_empty() && s.overlay.webs.is_empty());
        let s: Settings =
            serde_json::from_str(r#"{"overlay": {"sizes": {"cs": 1.4, "scout": 0.8}}}"#).unwrap();
        assert_eq!(s.overlay.sizes.get("cs"), Some(&1.4));
        assert_eq!(s.overlay.sizes.len(), 2);
        assert_eq!(widget_scale(9.0), 2.5);
        assert_eq!(widget_scale(0.1), 0.5);
        assert_eq!(widget_scale(1.234), 1.23);
    }

    #[test]
    fn stop_rule_is_off_by_default_and_validated_when_read() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.stop_rule, StopRule::default());
        assert!(!s.stop_rule.enabled);
        assert_eq!((s.stop_rule.losses, s.stop_rule.until), (Some(3), None));
        let read = |json: &str| serde_json::from_str::<Settings>(json).unwrap().stop_rule;
        let r = read(r#"{"stopRule": {"enabled": true, "losses": 5, "until": "23:30"}}"#);
        assert!(r.enabled);
        assert_eq!((r.losses, r.until.as_deref()), (Some(5), Some("23:30")));
        // Só um dos critérios: o outro `null`. Faltando a chave, o padrão.
        let r = read(r#"{"stopRule": {"enabled": true, "losses": null, "until": "1:05"}}"#);
        assert_eq!((r.losses, r.until.as_deref()), (None, Some("01:05")));
        let r = read(r#"{"stopRule": {"enabled": true}}"#);
        assert_eq!((r.losses, r.until), (Some(3), None));
        // Fora dos limites ou no formato errado: o critério não vale, o resto fica.
        for bad in [
            r#"{"tier": "all", "stopRule": {"enabled": true, "losses": 0, "until": "24:00"}}"#,
            r#"{"tier": "all", "stopRule": {"enabled": true, "losses": 11, "until": "7:5"}}"#,
            r#"{"tier": "all", "stopRule": {"enabled": true, "losses": 300, "until": "ab:cd"}}"#,
            r#"{"tier": "all", "stopRule": {"enabled": true, "losses": "3", "until": 2330}}"#,
            r#"{"tier": "all", "stopRule": {"enabled": true, "losses": -2, "until": "12:60"}}"#,
            r#"{"tier": "all", "stopRule": {"enabled": true, "losses": 2.5, "until": "12:30:00"}}"#,
        ] {
            let s: Settings = serde_json::from_str(bad).unwrap();
            assert_eq!(s.tier, "all");
            assert!(s.stop_rule.enabled);
            assert_eq!(
                (s.stop_rule.losses, s.stop_rule.until),
                (None, None),
                "{bad}"
            );
        }
        assert_eq!(read(r#"{"stopRule": {"losses": 10}}"#).losses, Some(10));
        assert_eq!(read(r#"{"stopRule": {"losses": 1}}"#).losses, Some(1));
        assert_eq!(clock(" 00:00 ").as_deref(), Some("00:00"));
        assert_eq!(clock("23:59").as_deref(), Some("23:59"));
        assert_eq!(clock("123:00"), None);
        // Gravado e lido de novo, igual.
        let r = StopRule {
            enabled: true,
            losses: Some(4),
            until: Some("22:15".into()),
        };
        let back: StopRule = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
    }

    #[test]
    fn web_widgets_get_ids_and_limits() {
        let s: Settings = serde_json::from_str(
            r#"{"overlay": {"webs": [{"url": " https://a.com ", "width": 5, "volume": 150},
                {"id": 3, "url": "b", "hotkey": 999, "hotkeyMods": 255, "pos": [2, -1]},
                {"id": 3, "url": "c"}]}}"#,
        )
        .unwrap();
        let mut webs = s.overlay.webs;
        assert!(webs[0].pinned && webs[0].height == 260);
        clean_webs(&mut webs);
        let ids: Vec<u32> = webs.iter().map(|w| w.id).collect();
        assert_eq!(ids, [4, 3, 5]);
        assert_eq!(webs[0].url, "https://a.com");
        assert_eq!((webs[0].width, webs[0].volume), (WEB_MIN.0, 100));
        assert_eq!((webs[1].hotkey, webs[1].hotkey_mods), (0, 7));
        assert_eq!(webs[1].pos, Some((1.0, 0.0)));
        let mut many = vec![WebWidget::default(); 20];
        clean_webs(&mut many);
        assert_eq!(many.len(), WEB_LIMIT);
        assert_eq!(
            many.iter()
                .map(|w| w.id)
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            WEB_LIMIT
        );
    }

    #[test]
    fn theme_size_is_limited_and_never_changes_the_classic_layout() {
        let mut s = Settings {
            theme_size: Some((960.0, 9000.0)),
            ..Default::default()
        };
        assert_eq!(s.window_size(), (960.0, 1000.0, 700.0, 616.0));
        s.theme_size = Some((1.0, f64::NAN));
        assert_eq!(s.window_size(), (720.0, 636.0, 700.0, 616.0));
        s.layout = "classic".into();
        assert_eq!(s.window_size(), (480.0, 780.0, 380.0, 480.0));
    }

    #[test]
    fn locale_comes_from_setting_then_client() {
        let mut s = Settings {
            client_locale: "ko_KR".into(),
            ..Default::default()
        };
        assert_eq!(s.locale(Some("pt-BR")), "ko_KR");
        s.language = "ar_AE".into();
        assert_eq!(s.locale(Some("pt-BR")), "ar_AE");
        s.language.clear();
        s.client_locale.clear();
        assert_eq!(s.locale(Some("pt-BR")), "pt_BR");
        assert_eq!(s.locale(None), "en_US");
    }

    #[test]
    fn settings_from_the_window_keep_what_the_backend_owns() {
        let mut cur = Settings {
            client_locale: "pt_BR".into(),
            theme: "neon".into(),
            theme_size: Some((800.0, 700.0)),
            ..Settings::default()
        };
        cur.overlay.pos.cs_pos = Some((0.1, 0.2));
        cur.overlay.pos.trinket_pos = Some((0.3, 0.4));
        cur.overlay.sizes.insert("cs".into(), 1.5);
        // A cópia da janela é velha nesses campos (outra janela mudou depois).
        let mut new = Settings {
            client_locale: "en_US".into(),
            theme: String::new(),
            ..cur.clone()
        };
        new.overlay.pos.cs_pos = None;
        new.overlay.pos.trinket_pos = None;
        new.overlay.sizes.clear();
        new.overlay.volume = 250;
        let changed = keep_backend_fields(&cur, &mut new);
        assert_eq!(changed, SettingsChange::default(), "nada que refazer");
        assert_eq!(new.client_locale, "pt_BR");
        assert_eq!(new.theme, "neon");
        assert_eq!(new.theme_size, Some((800.0, 700.0)));
        assert_eq!(new.overlay.pos.cs_pos, Some((0.1, 0.2)));
        assert_eq!(new.overlay.pos.trinket_pos, Some((0.3, 0.4)));
        assert_eq!(new.overlay.sizes.get("cs"), Some(&1.5));
        assert_eq!(new.overlay.volume, 100);
    }

    #[test]
    fn settings_changes_say_what_to_redo() {
        let cur = Settings::default();
        let change = |f: fn(&mut Settings)| {
            let mut new = cur.clone();
            f(&mut new);
            keep_backend_fields(&cur, &mut new)
        };
        assert_eq!(
            change(|s| s.tier = "diamond".into()),
            SettingsChange {
                filters: true,
                ..Default::default()
            }
        );
        assert!(change(|s| s.patch = "16.1".into()).filters);
        assert!(change(|s| s.region = "br".into()).filters);
        assert_eq!(
            change(|s| s.rune_choice = "win".into()),
            SettingsChange {
                runes: true,
                ..Default::default()
            }
        );
        assert_eq!(
            change(|s| s.min_games += 1),
            SettingsChange {
                items: true,
                ..Default::default()
            }
        );
        // A métrica muda os ganhos de itens, bans e picks.
        let metric = if cur.metric == "wpa" { "wr" } else { "wpa" };
        let mut new = cur.clone();
        new.metric = metric.into();
        assert_eq!(
            keep_backend_fields(&cur, &mut new),
            SettingsChange {
                items: true,
                bans: true,
                picks: true,
                ..Default::default()
            }
        );
        assert!(change(|s| s.suggest_bans = !s.suggest_bans).bans);
        assert!(change(|s| s.suggest_picks = !s.suggest_picks).picks);
        assert!(change(|s| s.pick_pool = "outro".into()).picks);
    }

    #[test]
    fn every_overlay_widget_has_a_position_and_a_size() {
        let mut s = Settings::default();
        for w in settings::OVERLAY_WIDGETS {
            set_overlay_pos(&mut s, w, 0.5, 0.5).unwrap_or_else(|e| panic!("{w}: {e}"));
            set_overlay_size(&mut s, w, 1.2).unwrap_or_else(|e| panic!("{w}: {e}"));
        }
        assert_eq!(s.overlay.sizes.len(), settings::OVERLAY_WIDGETS.len());
        // A posição fica dentro da tela do jogo.
        set_overlay_pos(&mut s, "cs", -3.0, 9.0).unwrap();
        assert_eq!(s.overlay.pos.cs_pos, Some((0.0, 1.0)));
        assert!(set_overlay_pos(&mut s, "cs", f64::NAN, 0.5).is_err());
        assert!(set_overlay_pos(&mut s, "cs", 0.5, f64::INFINITY).is_err());
        assert_eq!(s.overlay.pos.cs_pos, Some((0.0, 1.0)), "nada muda no erro");
        assert!(set_overlay_pos(&mut s, "chat", 0.5, 0.5).is_err());
        // Tamanho: limitado; 1 volta ao padrão e sai do arquivo.
        set_overlay_size(&mut s, "item", 9.0).unwrap();
        assert_eq!(s.overlay.sizes.get("item"), Some(&2.5));
        set_overlay_size(&mut s, "item", 1.0).unwrap();
        assert!(!s.overlay.sizes.contains_key("item"));
        assert!(set_overlay_size(&mut s, "item", f64::NAN).is_err());
        assert!(set_overlay_size(&mut s, "chat", 1.2).is_err());
        // O arquivo continua abrindo depois de tudo isso.
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.overlay.pos.cs_pos, s.overlay.pos.cs_pos);
    }

    #[test]
    fn settings_changes_say_what_to_redo_after_saving() {
        let redo = |c: SettingsChange, champion_id: i64, in_select: bool| {
            let r = c.redo(champion_id, in_select);
            let apply = r.apply.map(|s| (s.runes, s.items, s.spells));
            (r.picks, r.bans, r.lookup, apply)
        };
        let filters = || SettingsChange {
            filters: true,
            ..Default::default()
        };
        assert_eq!(
            redo(SettingsChange::default(), 31, true),
            (false, false, false, None)
        );
        // Filtro sem campeão em tela: picks e bans; nada a recarregar.
        assert_eq!(redo(filters(), 0, false), (true, true, false, None));
        // Fora da seleção, o build recarregado já refaz os bans.
        assert_eq!(redo(filters(), 31, false), (true, false, true, None));
        assert_eq!(redo(filters(), 31, true), (true, true, true, None));
        // Runas ou itens: só importa de novo essa parte, a não ser que o build recarregue.
        let runes = SettingsChange {
            runes: true,
            ..Default::default()
        };
        assert_eq!(
            redo(runes, 31, true),
            (false, false, false, Some((true, false, false)))
        );
        let both = SettingsChange {
            filters: true,
            items: true,
            ..Default::default()
        };
        assert_eq!(redo(both, 31, true), (true, true, true, None));
        let both = SettingsChange {
            filters: true,
            items: true,
            ..Default::default()
        };
        assert_eq!(
            redo(both, 0, true),
            (true, true, false, Some((false, true, false)))
        );
        let bans = SettingsChange {
            bans: true,
            ..Default::default()
        };
        assert_eq!(redo(bans, 31, false), (false, true, false, None));
    }

    #[test]
    fn widget_positions_stay_flat_in_the_overlay_json() {
        let mut s = Settings::default();
        for (i, w) in OVERLAY_WIDGETS.iter().enumerate() {
            let at = i as f64 / 20.0;
            set_overlay_pos(&mut s, w, at, at).unwrap();
        }
        let json = serde_json::to_value(&s.overlay).unwrap();
        for key in [
            "csPos",
            "itemPos",
            "cardsPos",
            "spellsPos",
            "scoutPos",
            "goalPos",
            "skillPos",
            "objectivesPos",
            "opponentPos",
            "statsPos",
            "trinketPos",
        ] {
            assert!(json[key].is_array(), "{key}");
        }
        assert!(json.get("pos").is_none());
        let back: OverlaySettings = serde_json::from_value(json).unwrap();
        assert_eq!(back, s.overlay);
        // Arquivo de antes: posições com inteiros e `null` no meio do bloco.
        let old: OverlaySettings = serde_json::from_str(
            r#"{"enabled": false, "csPos": [0, 1], "itemPos": null, "volume": 40, "trinketPos": [0.5, 0.5]}"#,
        )
        .unwrap();
        assert!(!old.enabled && old.volume == 40);
        assert_eq!(old.pos.cs_pos, Some((0.0, 1.0)));
        assert_eq!(old.pos.item_pos, None);
        assert_eq!(old.pos.trinket_pos, Some((0.5, 0.5)));
    }
}
