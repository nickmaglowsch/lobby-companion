//! Estatísticas da temporada no OP.GG para o scout (pedido explícito do usuário em 2026-12-01, que
//! abriu a exceção dos Riot IDs): WR da ranqueada solo e WR com o campeão da partida, que o cliente
//! não dá para os outros jogadores. **Desligado por padrão** (`Settings.overlay.opgg`).
//!
//! - Só o servidor MCP oficial (`https://mcp-api.op.gg/mcp`, sem chave); nunca as páginas do site,
//!   que os termos deles proíbem raspar.
//! - O Riot ID de quem o jogo mostra (as travas do `scout.rs`) sai do PC só aqui, só para o OP.GG.
//!   Fica em memória durante a consulta: nada de `Debug`, log, arquivo ou janela. Os erros são
//!   descartados.
//! - No máximo uma consulta por jogador por partida, com 1 s entre elas. Sem redirecionamento.
//! - A resposta é dado: só os números pedidos são lidos.
//! - Na tela inicial e na do elo, também a evolução do **seu** elo (`lp_histories`, só da solo), o
//!   pico da temporada e o elo final e o pico das temporadas passadas, com o **seu** Riot ID: o
//!   cliente não guarda histórico de PDL. Conferido em 2026-12-01 com o perfil do usuário: o
//!   `lp_histories` só tem os registros de quando alguém atualizou o perfil no site (2 em 7 dias), e
//!   nenhuma ferramenta do servidor dá a curva da temporada (`lol_list_summoner_matches` vai até 20
//!   partidas, sem PDL). As datas das temporadas são as do registro de fim (`rank_info.created_at`).
//!   Junto vem o elo de agora (`league_stats`, na data em que o OP.GG o atualizou): assim a evolução
//!   anda mesmo com o cliente fechado.
//! - O id do OP.GG das **suas** partidas (`lol_list_summoner_matches`, só id, fim e duração): vira o
//!   link da partida no site (`lineup::opgg_match_url`), onde aparecem os dez jogadores. Nada dos
//!   outros passa pelo app.

use crate::lola::USER_AGENT;
use crate::profile::Ladder;
use crate::scout::Rank;
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::time::{Duration, Instant};

const URL: &str = "https://mcp-api.op.gg/mcp";
const DELAY: Duration = Duration::from_secs(1);
/// Resposta maior que isto não é a que pedimos.
const MAX_BODY: usize = 256 * 1024;
/// Regiões que o servidor aceita (lista da própria mensagem de erro, 2026-12-01).
const REGIONS: [&str; 34] = [
    "KR", "BR", "EUNE", "EUW", "LAN", "LAS", "NA", "OCE", "RU", "TR", "JP", "PH", "SG", "TH", "TW",
    "VN", "ME", "SEA", "KR1", "JP1", "NA1", "EUW1", "EUN1", "OC1", "BR1", "LA2", "LA1", "TR1",
    "PH2", "SG2", "TH2", "TW2", "VN2", "ME1",
];
const LP_FIELDS: [&str; 11] = [
    "data.summoner.lp_histories[].tier_info.{tier,division,lp}",
    "data.summoner.lp_histories[].created_at",
    "data.summoner.previous_season_tiers[].season_id",
    "data.summoner.previous_season_tiers[].rank_entries[].game_type",
    "data.summoner.previous_season_tiers[].rank_entries[].rank_info.{created_at,division,lp,tier}",
    "data.summoner.previous_season_tiers[].rank_entries[].high_rank_info.{created_at,division,lp,tier}",
    "data.summoner.current_season_high_tiers.season_id",
    "data.summoner.current_season_high_tiers.rank_entries[].game_type",
    "data.summoner.current_season_high_tiers.rank_entries[].high_rank_info.{created_at,division,lp,tier}",
    "data.summoner.league_stats[].{game_type,win,lose,updated_at}",
    "data.summoner.league_stats[].tier_info.{tier,division,lp}",
];
/// Das suas partidas, só o que liga cada uma à do cliente.
const MATCH_FIELDS: [&str; 1] = ["data.game_history[].{created_at,game_length_second,id}"];
/// Partidas pedidas (o máximo do servidor).
const MATCH_LIMIT: u32 = 20;
/// Elos que o app conhece (os outros nomes ficam de fora).
const TIERS: [&str; 10] = [
    "IRON",
    "BRONZE",
    "SILVER",
    "GOLD",
    "PLATINUM",
    "EMERALD",
    "DIAMOND",
    "MASTER",
    "GRANDMASTER",
    "CHALLENGER",
];
const FIELDS: [&str; 2] = [
    "data.summoner.league_stats[].{game_type,win,lose}",
    "data.summoner.ranked_most_champions.my_champion_stats[].{id,play,win}",
];

/// Sem `Debug` de propósito.
#[derive(Clone)]
pub struct RiotId {
    pub name: String,
    pub tag: String,
}

/// A temporada ranqueada de um jogador. Nada aqui o identifica.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    /// Vitórias e derrotas na solo.
    pub solo: Option<(u32, u32)>,
    /// Partidas e vitórias com o campeão (solo e flex).
    pub champion: Option<(u32, u32)>,
}

pub struct OpGg {
    http: reqwest::Client,
    region: String,
    last: tokio::sync::Mutex<Option<Instant>>,
}

impl OpGg {
    /// `region` = a do cliente (`/riotclient/region-locale`). `None` = região sem OP.GG.
    pub fn new(region: &str) -> Option<Self> {
        let region = region.to_ascii_uppercase();
        if !REGIONS.contains(&region.as_str()) {
            return None;
        }
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(10))
            .build()
            .ok()?;
        Some(Self {
            http,
            region,
            last: tokio::sync::Mutex::new(None),
        })
    }

    /// A temporada do jogador. `allowed` é perguntado na hora de mandar: a espera da fila pode ser
    /// longa, e o jogo pode ter dito nesse meio tempo que o jogador é escondido.
    pub async fn season(
        &self,
        id: RiotId,
        champion_id: i64,
        allowed: impl Fn() -> bool,
    ) -> Option<Season> {
        season(&self.call(id, &FIELDS, allowed).await?, champion_id)
    }

    /// O **seu** elo que o OP.GG guardou (registros, pico da temporada, fim e pico das passadas, o
    /// de agora), para as telas inicial e do elo. Só com a opção ligada.
    pub async fn evolution(&self, me: RiotId) -> Option<Evolution> {
        evolution(&self.call(me, &LP_FIELDS, || true).await?)
    }

    /// As **suas** partidas recentes no OP.GG (id, fim e duração), para o link de cada uma.
    pub async fn matches(&self, me: RiotId) -> Option<Vec<OpGgGame>> {
        let tool = ("lol_list_summoner_matches", Some(MATCH_LIMIT));
        games(&self.request(tool, me, &MATCH_FIELDS, || true).await?)
    }

    /// Uma consulta ao `lol_get_summoner_profile`, com 1 s entre elas. O corpo da resposta, se veio.
    async fn call(
        &self,
        id: RiotId,
        fields: &[&str],
        allowed: impl Fn() -> bool,
    ) -> Option<String> {
        let tool = ("lol_get_summoner_profile", None);
        self.request(tool, id, fields, allowed).await
    }

    /// Uma consulta a uma ferramenta do servidor (`(nome, limite)`), com 1 s entre elas.
    async fn request(
        &self,
        (tool, limit): (&str, Option<u32>),
        id: RiotId,
        fields: &[&str],
        allowed: impl Fn() -> bool,
    ) -> Option<String> {
        if id.name.is_empty() || id.tag.is_empty() {
            return None;
        }
        {
            let mut last = self.last.lock().await;
            if let Some(wait) = last.and_then(|t| DELAY.checked_sub(t.elapsed())) {
                tokio::time::sleep(wait).await;
            }
            *last = Some(Instant::now());
        }
        if !allowed() {
            return None;
        }
        let mut args = json!({
            "game_name": id.name, "tag_line": id.tag, "region": self.region,
            "desired_output_fields": fields,
            "client_app": USER_AGENT,
        });
        if let Some(n) = limit {
            args["limit"] = n.into();
        }
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": tool, "arguments": args}
        });
        let resp = self
            .http
            .post(URL)
            .header("Accept", "application/json, text/event-stream")
            .json(&body)
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() || resp.content_length().is_some_and(|n| n > MAX_BODY as u64)
        {
            return None;
        }
        resp.text().await.ok()
    }
}

/// O `data` da resposta JSON-RPC (pura ou como evento SSE), já no formato compacto lido.
fn data(body: &str) -> Option<Value> {
    if body.len() > MAX_BODY {
        return None;
    }
    let json = body
        .lines()
        .find_map(|l| l.strip_prefix("data:"))
        .unwrap_or(body);
    let v: Value = serde_json::from_str(json.trim()).ok()?;
    let data = parse(v["result"]["content"][0]["text"].as_str()?)?;
    Some(data["data"].clone())
}

/// O que o OP.GG tem do seu elo: pontos datados por fila e onde cada temporada acabou.
#[derive(Debug, Default, PartialEq)]
pub struct Evolution {
    /// Por fila, do mais velho para o mais novo: os registros (`lp_histories`, só da solo), o pico
    /// da temporada atual e o fim e o pico das passadas, cada um na data em que o OP.GG o viu.
    pub ranks: Vec<(Ladder, Vec<(i64, Rank)>)>,
    /// `(temporada do OP.GG, data do registro de fim)` das passadas, da mais velha para a mais nova.
    pub ends: Vec<(i64, i64)>,
    /// A temporada atual no OP.GG (0 = não veio).
    pub current: i64,
}

/// Um dos elos que o app conhece ("GOLD"…).
pub(crate) fn known_tier(tier: &str) -> bool {
    TIERS.contains(&tier)
}

/// Elo de um `tier_info`/`rank_info`. Elo desconhecido fica de fora.
fn rank_of(info: &Value) -> Option<Rank> {
    let tier = info["tier"].as_str()?.to_ascii_uppercase();
    if !TIERS.contains(&tier.as_str()) {
        return None;
    }
    let lp = info["lp"].as_i64().unwrap_or(0).clamp(0, 10_000);
    // Do Mestre para cima o OP.GG manda divisão 1; o cliente, nenhuma. Até 2018 havia a V.
    let division = match tier.as_str() {
        "MASTER" | "GRANDMASTER" | "CHALLENGER" => 0,
        _ => u8::try_from(info["division"].as_i64()?)
            .ok()
            .filter(|d| (1..=5).contains(d))?,
    };
    Some(Rank {
        tier,
        division,
        lp,
        ..Default::default()
    })
}

/// Um elo com a data (`created_at`) do mesmo objeto.
fn dated(info: &Value) -> Option<(i64, Rank)> {
    Some((epoch_ms(info["created_at"].as_str()?)?, rank_of(info)?))
}

fn ladder_of(game_type: &Value) -> Option<Ladder> {
    match game_type.as_str()? {
        "SOLORANKED" => Some(Ladder::Solo),
        "FLEXRANKED" => Some(Ladder::Flex),
        _ => None,
    }
}

fn evolution(body: &str) -> Option<Evolution> {
    let data = data(body)?;
    let summoner = &data["summoner"];
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut solo: Vec<(i64, Rank)> = Vec::new();
    let mut flex: Vec<(i64, Rank)> = Vec::new();
    let mut push = |ladder: Ladder, p: Option<(i64, Rank)>| {
        if let Some(p) = p {
            match ladder {
                Ladder::Solo => solo.push(p),
                Ladder::Flex => flex.push(p),
            }
        }
    };
    for h in list(&summoner["lp_histories"]) {
        let t = h["created_at"].as_str().and_then(epoch_ms);
        push(Ladder::Solo, t.zip(rank_of(&h["tier_info"])));
    }
    // O elo de agora, na data em que o OP.GG o atualizou (com vitórias e derrotas).
    for q in list(&summoner["league_stats"]) {
        let (Some(l), Some(t)) = (
            ladder_of(&q["game_type"]),
            q["updated_at"].as_str().and_then(epoch_ms),
        ) else {
            continue;
        };
        let count = |k: &str| q[k].as_u64().and_then(|n| u32::try_from(n).ok());
        push(
            l,
            rank_of(&q["tier_info"]).map(|r| {
                let rank = Rank {
                    wins: count("win").unwrap_or(0),
                    losses: count("lose").unwrap_or(0),
                    ..r
                };
                (t, rank)
            }),
        );
    }
    let current = &summoner["current_season_high_tiers"];
    for e in list(&current["rank_entries"]) {
        if let Some(l) = ladder_of(&e["game_type"]) {
            push(l, dated(&e["high_rank_info"]));
        }
    }
    let mut ends = Vec::new();
    for s in list(&summoner["previous_season_tiers"]) {
        let Some(id) = s["season_id"].as_i64() else {
            continue;
        };
        let mut end = None;
        for e in list(&s["rank_entries"]) {
            let Some(l) = ladder_of(&e["game_type"]) else {
                continue;
            };
            let last = dated(&e["rank_info"]);
            end = end.max(last.as_ref().map(|(t, _)| *t));
            push(l, last);
            push(l, dated(&e["high_rank_info"]));
        }
        if let Some(end) = end {
            ends.push((id, end));
        }
    }
    ends.sort_by_key(|(_, t)| *t);
    let mut ranks = Vec::new();
    for (ladder, mut v) in [(Ladder::Solo, solo), (Ladder::Flex, flex)] {
        v.sort_by_key(|(t, _)| *t);
        ranks.push((ladder, v));
    }
    Some(Evolution {
        ranks,
        ends,
        current: current["season_id"].as_i64().unwrap_or(0),
    })
}

/// Uma partida sua no OP.GG. Nada aqui identifica outro jogador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpGgGame {
    /// O id do OP.GG (não é o `gameId` do cliente).
    pub id: String,
    /// Fim da partida (ms), o `created_at` do OP.GG; vai no link.
    pub end: i64,
    /// Segundos.
    pub duration: i64,
}

/// Id que pode ir num link: o formato que o próprio servidor aceita (`^[A-Za-z0-9_=%-]+$`).
pub(crate) fn link_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_=%-".contains(c))
}

/// As partidas da resposta do `lol_list_summoner_matches`.
fn games(body: &str) -> Option<Vec<OpGgGame>> {
    let data = data(body)?;
    let list = data["game_history"].as_array()?;
    Some(
        list.iter()
            .filter_map(|g| {
                let id = g["id"].as_str().filter(|id| link_id(id))?;
                Some(OpGgGame {
                    id: id.to_string(),
                    end: epoch_ms(g["created_at"].as_str()?)?,
                    duration: g["game_length_second"].as_i64().filter(|d| *d > 0)?,
                })
            })
            .collect(),
    )
}

/// `2026-11-28T01:43:46+09:00` (ou com `Z` e fração de segundo) → milissegundos desde 1970.
fn epoch_ms(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    if s.as_bytes().get(4) != Some(&b'-') || s.as_bytes().get(10) != Some(&b'T') {
        return None;
    }
    let (y, mo, d, h, mi, sec) = (
        n(0, 4)?,
        n(5, 7)?,
        n(8, 10)?,
        n(11, 13)?,
        n(14, 16)?,
        n(17, 19)?,
    );
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    let rest = s.get(19..)?;
    let zone = rest.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let offset = match zone {
        "Z" | "" => 0,
        z if z.len() == 6 && (z.starts_with('+') || z.starts_with('-')) => {
            let m = z.get(1..3)?.parse::<i64>().ok()? * 60 + z.get(4..6)?.parse::<i64>().ok()?;
            if z.starts_with('-') { -m } else { m }
        }
        _ => return None,
    };
    // Dias desde 1970 (algoritmo "days from civil", de Howard Hinnant).
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (mo + if mo > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + mi - offset) * 60_000 + sec * 1000)
}

/// Os números da temporada na resposta.
fn season(body: &str, champion_id: i64) -> Option<Season> {
    let data = data(body)?;
    let summoner = &data["summoner"];
    let num = |v: &Value, k: &str| v[k].as_u64().and_then(|n| u32::try_from(n).ok());
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let solo = list(&summoner["league_stats"])
        .iter()
        .find(|q| q["game_type"] == "SOLORANKED")
        .and_then(|q| Some((num(q, "win")?, num(q, "lose")?)))
        .filter(|(w, l)| w.saturating_add(*l) > 0);
    let champion = list(&summoner["ranked_most_champions"]["my_champion_stats"])
        .iter()
        .find(|c| c["id"].as_i64() == Some(champion_id))
        .and_then(|c| Some((num(c, "play")?, num(c, "win")?)))
        .filter(|(n, w)| *n > 0 && w <= n);
    Some(Season { solo, champion })
}

/// O formato compacto do OP.GG: linhas `class Nome: campo,campo` e depois a expressão
/// `Nome(valor,[Nome(…)],"texto",1,null)`, com os valores na ordem dos campos.
fn parse(text: &str) -> Option<Value> {
    let mut classes = std::collections::HashMap::new();
    let mut expr = "";
    let mut rest = text;
    while !rest.is_empty() {
        let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
        if let Some((name, fields)) = line
            .trim()
            .strip_prefix("class ")
            .and_then(|l| l.split_once(':'))
        {
            let fields: Vec<&str> = fields.split(',').map(str::trim).collect();
            classes.insert(name.trim(), fields);
        } else if !line.trim().is_empty() {
            expr = rest;
            break;
        }
        rest = after;
    }
    let mut p = Parser {
        classes,
        text: expr,
        depth: 0,
    };
    let v = p.value()?;
    p.text.trim().is_empty().then_some(v)
}

struct Parser<'a> {
    classes: std::collections::HashMap<&'a str, Vec<&'a str>>,
    text: &'a str,
    depth: u32,
}

impl<'a> Parser<'a> {
    fn eat(&mut self, c: char) -> bool {
        self.text = self.text.trim_start();
        match self.text.strip_prefix(c) {
            Some(rest) => {
                self.text = rest;
                true
            }
            None => false,
        }
    }
    /// Valores separados por vírgula até `end`.
    fn list(&mut self, end: char) -> Option<Vec<Value>> {
        let mut out = Vec::new();
        if self.eat(end) {
            return Some(out);
        }
        loop {
            out.push(self.value()?);
            if self.eat(end) {
                return Some(out);
            }
            if !self.eat(',') {
                return None;
            }
        }
    }
    fn word(&mut self) -> &'a str {
        let end = self
            .text
            .find(|c: char| !(c.is_ascii_alphanumeric() || "_.+-".contains(c)))
            .unwrap_or(self.text.len());
        let (w, rest) = self.text.split_at(end);
        self.text = rest;
        w
    }
    fn value(&mut self) -> Option<Value> {
        self.depth += 1;
        if self.depth > 32 {
            return None;
        }
        let v = self.inner();
        self.depth -= 1;
        v
    }
    fn inner(&mut self) -> Option<Value> {
        if self.eat('[') {
            return Some(Value::Array(self.list(']')?));
        }
        if self.text.starts_with('"') {
            let mut escaped = false;
            let end = self.text.char_indices().skip(1).find_map(|(i, c)| {
                let closes = c == '"' && !escaped;
                escaped = c == '\\' && !escaped;
                closes.then_some(i + 1)
            })?;
            let (s, rest) = self.text.split_at(end);
            self.text = rest;
            return serde_json::from_str(s).ok();
        }
        let word = self.word();
        if word.is_empty() {
            return None;
        }
        if self.eat('(') {
            let fields = self.classes.get(word)?.clone();
            let values = self.list(')')?;
            if values.len() != fields.len() {
                return None;
            }
            let map: Map<String, Value> =
                fields.into_iter().map(str::to_string).zip(values).collect();
            return Some(Value::Object(map));
        }
        // Número, true, false ou null.
        serde_json::from_str(word).ok()
    }
}

/// `cargo run -- --opgg`: a sua temporada (o dono do cliente aberto), para conferir a consulta.
pub async fn diag(champion_id: i64) {
    let lcu = crate::lcu::discover().and_then(|c| crate::lcu::Lcu::new(&c).ok());
    let Some(lcu) = lcu else {
        println!("cliente: fechado (lockfile não encontrado)");
        return;
    };
    let region = lcu.get("/riotclient/region-locale").await.ok();
    let region = region.as_ref().and_then(|r| r["region"].as_str());
    let me = lcu.get("/lol-summoner/v1/current-summoner").await.ok();
    let text = |k: &str| {
        let v = me.as_ref().and_then(|m| m[k].as_str());
        v.unwrap_or("").to_string()
    };
    let id = RiotId {
        name: text("gameName"),
        tag: text("tagLine"),
    };
    let Some(api) = region.and_then(OpGg::new) else {
        println!("região {region:?}: sem OP.GG");
        return;
    };
    if champion_id < 0 {
        // O que o cliente diz das temporadas (só os campos de temporada; tudo seu).
        let stats = lcu
            .get("/lol-ranked/v1/current-ranked-stats")
            .await
            .unwrap_or_default();
        println!("cliente, temporadas: {}", stats["seasons"]);
        for q in ["RANKED_SOLO_5x5", "RANKED_FLEX_SR"] {
            let v = &stats["queueMap"][q];
            let keys = [
                "highestTier",
                "highestDivision",
                "previousSeasonEndTier",
                "previousSeasonEndDivision",
                "previousSeasonHighestTier",
                "previousSeasonHighestDivision",
            ];
            let picked: Vec<String> = keys.iter().map(|k| format!("{k}={}", v[k])).collect();
            println!("cliente, {q}: {}", picked.join(" "));
        }
        // `--opgg elo`: o que o OP.GG tem do seu elo (registros e temporadas), sem nomes.
        match api.evolution(id.clone()).await {
            Some(e) => {
                println!("temporada atual no OP.GG: {}", e.current);
                for (id, end) in &e.ends {
                    println!("temporada {id}: fim em {end}");
                }
                for (ladder, list) in &e.ranks {
                    println!("{ladder:?}: {} pontos", list.len());
                    for (t, r) in list {
                        println!("  {t} {} {} {}", r.tier, r.division, r.lp);
                    }
                }
            }
            None => println!("sem resposta"),
        }
        // E as suas partidas, com o que liga cada uma à do cliente.
        match api.matches(id).await {
            Some(list) => {
                println!("partidas no OP.GG: {}", list.len());
                for g in &list {
                    println!("  fim {} duração {} s", g.end, g.duration);
                }
            }
            None => println!("partidas: sem resposta"),
        }
        return;
    }
    println!("{:?}", api.season(id, champion_id, || true).await);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Números inventados, no formato do servidor (conferido em 2026-12-01).
    const TEXT: &str = "class LolGetSummonerProfile: data\nclass Data: summoner\nclass Summoner: league_stats,ranked_most_champions\nclass LeagueStat: game_type,win,lose\nclass RankedMostChampions: my_champion_stats\nclass ChampionStat: id,play,win\n\nLolGetSummonerProfile(Data(Summoner([LeagueStat(\"SOLORANKED\",12,8),LeagueStat(\"FLEXRANKED\",3,4),LeagueStat(\"ARENA\",null,null)],RankedMostChampions([ChampionStat(64,15,9),ChampionStat(31,2,0)]))))";

    fn body(text: &str) -> String {
        json!({"jsonrpc": "2.0", "id": 1, "result": {"content": [{"type": "text", "text": text}]}})
            .to_string()
    }

    #[test]
    fn reads_the_season() {
        let s = season(&body(TEXT), 64).unwrap();
        assert_eq!((s.solo, s.champion), (Some((12, 8)), Some((15, 9))));
        // Campeão fora da lista: sem dado (a lista pode ser cortada), nunca zero partidas.
        assert_eq!(season(&body(TEXT), 1).unwrap().champion, None);
        assert_eq!(season(&body(TEXT), 31).unwrap().champion, Some((2, 0)));
        // Como evento SSE.
        let sse = format!("event: message\ndata: {}\n\n", body(TEXT));
        assert_eq!(season(&sse, 64), season(&body(TEXT), 64));
    }

    #[test]
    fn reads_the_lp_history() {
        // Formato do servidor (conferido em 2026-12-01), números inventados, do mais novo ao mais velho.
        let text = "class LolGetSummonerProfile: data
class Data: summoner
class Summoner: lp_histories
class LpHistorie: created_at,tier_info
class TierInfo: tier,division,lp

LolGetSummonerProfile(Data(Summoner([LpHistorie(\"2026-11-28T01:43:46+09:00\",TierInfo(\"MASTER\",1,81)),LpHistorie(\"2026-11-24T20:35:40+09:00\",TierInfo(\"EMERALD\",2,40)),LpHistorie(\"2026-11-20T10:00:00Z\",TierInfo(\"UNKNOWN\",1,0)),LpHistorie(null,TierInfo(\"GOLD\",1,0))])))";
        let e = evolution(&body(text)).unwrap();
        let h = &e.ranks[0].1;
        assert_eq!(e.ranks[0].0, Ladder::Solo);
        assert_eq!(h.len(), 2, "sem data ou com elo desconhecido fica de fora");
        assert!(h[0].0 < h[1].0, "do mais velho para o mais novo");
        assert_eq!(
            (h[0].1.tier.as_str(), h[0].1.division, h[0].1.lp),
            ("EMERALD", 2, 40)
        );
        assert_eq!((h[1].1.tier.as_str(), h[1].1.division), ("MASTER", 0));
        assert!(e.ends.is_empty() && e.ranks[1].1.is_empty());
        assert_eq!(evolution("{}"), None);
    }

    #[test]
    fn reads_the_seasons() {
        // Formato do servidor (conferido em 2026-12-01 com o perfil do usuário), números inventados.
        let text = "class LolGetSummonerProfile: data
class Data: summoner
class Summoner: current_season_high_tiers,previous_season_tiers
class CurrentSeasonHighTiers: rank_entries,season_id
class RankEntrie: game_type,high_rank_info
class HighRankInfo: created_at,division,lp,tier
class PreviousSeasonTier: rank_entries,season_id
class RankEntrie2: game_type,high_rank_info,rank_info
class RankInfo: created_at,division,lp,tier

LolGetSummonerProfile(Data(Summoner(CurrentSeasonHighTiers([RankEntrie(\"SOLORANKED\",HighRankInfo(\"2026-02-04T07:48:49+09:00\",2,38,\"GOLD\")),RankEntrie(\"FLEXRANKED\",HighRankInfo(\"2026-10-18T18:45:23+09:00\",4,92,\"EMERALD\"))],33),[PreviousSeasonTier([RankEntrie2(\"SOLORANKED\",HighRankInfo(\"2025-02-20T11:36:23+09:00\",1,57,\"GOLD\"),RankInfo(\"2026-01-08T13:40:15+09:00\",2,73,\"GOLD\")),RankEntrie2(\"FLEXRANKED\",null,RankInfo(\"2026-01-08T13:32:45+09:00\",2,38,\"EMERALD\"))],31),PreviousSeasonTier([RankEntrie2(\"SOLORANKED\",null,RankInfo(\"2018-11-13T13:10:41+09:00\",5,13,\"GOLD\")),RankEntrie2(\"FLEXRANKED\",null,null)],11)])))";
        let e = evolution(&body(text)).unwrap();
        assert_eq!(e.current, 33);
        assert_eq!(
            e.ends.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            [11, 31],
            "da mais velha para a mais nova"
        );
        assert_eq!(
            e.ends[1].1,
            epoch_ms("2026-01-08T13:40:15+09:00").unwrap(),
            "o fim é o registro mais novo"
        );
        let solo = &e.ranks[0].1;
        let names: Vec<_> = solo
            .iter()
            .map(|(_, r)| (r.tier.as_str(), r.division, r.lp))
            .collect();
        assert_eq!(
            names,
            [
                ("GOLD", 5, 13),
                ("GOLD", 1, 57),
                ("GOLD", 2, 73),
                ("GOLD", 2, 38)
            ],
            "fim e pico das passadas e o pico da atual, na ordem do tempo (a divisão V de 2018 fica)"
        );
        assert_eq!(e.ranks[1].1.len(), 2);
    }

    #[test]
    fn reads_the_current_rank() {
        // Formato do servidor (conferido em 2026-12-07), números inventados.
        let text = "class LolGetSummonerProfile: data
class Data: summoner
class Summoner: league_stats
class LeagueStat: game_type,win,lose,updated_at,tier_info
class TierInfo: tier,division,lp

LolGetSummonerProfile(Data(Summoner([LeagueStat(\"SOLORANKED\",30,25,\"2026-12-07T11:50:00+09:00\",TierInfo(\"GOLD\",2,84)),LeagueStat(\"FLEXRANKED\",3,4,null,TierInfo(\"SILVER\",1,10)),LeagueStat(\"ARENA\",1,1,\"2026-12-07T11:50:00+09:00\",null)])))";
        let e = evolution(&body(text)).unwrap();
        let solo = &e.ranks[0].1;
        assert_eq!(solo.len(), 1);
        assert_eq!(solo[0].0, epoch_ms("2026-12-07T11:50:00+09:00").unwrap());
        let r = &solo[0].1;
        assert_eq!(
            (r.tier.as_str(), r.division, r.lp, r.wins, r.losses),
            ("GOLD", 2, 84, 30, 25)
        );
        assert!(
            e.ranks[1].1.is_empty(),
            "sem a data da atualização fica de fora"
        );
    }

    #[test]
    fn reads_my_matches() {
        // Formato do servidor (conferido em 2026-12-07), ids inventados.
        let text = "class LolListSummonerMatches: data
class Data: game_history
class GameHistory: id,created_at,game_length_second

LolListSummonerMatches(Data([GameHistory(\"abcDEF012_-xyz=\",\"2026-12-07T11:42:00+09:00\",2004),GameHistory(\"<script>\",\"2026-12-03T10:50:24+09:00\",1789),GameHistory(\"ok\",null,10),GameHistory(\"zero\",\"2026-12-03T10:50:24+09:00\",0)]))";
        let list = games(&body(text)).unwrap();
        assert_eq!(
            list,
            [OpGgGame {
                id: "abcDEF012_-xyz=".into(),
                end: epoch_ms("2026-12-07T11:42:00+09:00").unwrap(),
                duration: 2004,
            }],
            "id fora do formato, sem data ou sem duração fica de fora"
        );
        assert_eq!(games("{}"), None);
        assert!(!link_id("") && !link_id("a/b") && !link_id(&"a".repeat(129)));
    }

    #[test]
    fn reads_dates_with_zones() {
        assert_eq!(epoch_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            epoch_ms("2026-11-28T01:43:46+09:00"),
            Some(1_795_797_826_000)
        );
        assert_eq!(
            epoch_ms("2026-11-27T16:43:46.123Z"),
            Some(1_795_797_826_000)
        );
        assert_eq!(
            epoch_ms("2024-02-29T12:00:00-03:00"),
            Some(1_709_218_800_000)
        );
        for bad in [
            "",
            "2026-11-28",
            "2026-13-01T00:00:00Z",
            "2026-11-28T01:43:46+9",
            "abc",
        ] {
            assert_eq!(epoch_ms(bad), None, "{bad}");
        }
    }

    #[test]
    fn unranked_and_errors_have_no_numbers() {
        let none = TEXT.replace("\"SOLORANKED\",12,8", "\"SOLORANKED\",null,null");
        assert_eq!(season(&body(&none), 64).unwrap().solo, None);
        let zero = TEXT.replace("\"SOLORANKED\",12,8", "\"SOLORANKED\",0,0");
        assert_eq!(season(&body(&zero), 64).unwrap().solo, None);
        let error =
            r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32600,"message":"Summoner not found"}}"#;
        for bad in ["", "{}", "<html>", error] {
            assert_eq!(season(bad, 64), None, "{bad}");
        }
        assert_eq!(season(&" ".repeat(MAX_BODY + 1), 64), None);
    }

    #[test]
    fn parses_the_compact_format() {
        let v =
            parse("class A: x,y,z\nclass B: n\n\nA([B(-1.5),B(null)],\"a, \\\"b\\\") é\",true)");
        assert_eq!(
            v,
            Some(json!({"x": [{"n": -1.5}, {"n": null}], "y": "a, \"b\") é", "z": true}))
        );
        for bad in [
            "",
            "A(1)",
            "class A: x\n\nA(1,2)",
            "class A: x\n\nA(1",
            "class A: x\n\nA(1)A",
            "\"a",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        assert_eq!(
            parse(&format!("{}1{}", "[".repeat(5000), "]".repeat(5000))),
            None
        );
    }

    #[test]
    fn only_known_regions() {
        for r in ["BR", "br", "LA1", "EUW", "OC1", "ME1"] {
            assert!(OpGg::new(r).is_some(), "{r}");
        }
        for r in ["", "PBE", "TENCENT"] {
            assert!(OpGg::new(r).is_none(), "{r}");
        }
    }

    #[test]
    fn nothing_is_sent_for_a_hidden_player() {
        let api = OpGg::new("BR").unwrap();
        let id = |name: &str| RiotId {
            name: name.into(),
            tag: "X".into(),
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        // Sem E/S ligada no runtime, uma requisição daria pânico.
        rt.block_on(async {
            assert_eq!(api.season(id("inventado"), 64, || false).await, None);
            assert_eq!(api.season(id(""), 64, || true).await, None);
        });
    }
}
