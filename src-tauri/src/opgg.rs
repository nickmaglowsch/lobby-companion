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
//! - Na tela inicial, também a evolução do **seu** elo na solo (`lp_histories`), com o **seu**
//!   Riot ID: o cliente não guarda histórico de PDL.

use crate::lola::USER_AGENT;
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
const LP_FIELDS: [&str; 2] = [
    "data.summoner.lp_histories[].tier_info.{tier,division,lp}",
    "data.summoner.lp_histories[].created_at",
];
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

    /// A evolução do **seu** elo na solo que o OP.GG guardou (`lp_histories`: um registro a cada
    /// poucos dias, do mais novo para o mais velho), para a tela inicial. Só com a opção ligada.
    pub async fn lp_history(&self, me: RiotId) -> Option<Vec<(i64, Rank)>> {
        lp_history(&self.call(me, &LP_FIELDS, || true).await?)
    }

    /// Uma consulta ao `lol_get_summoner_profile`, com 1 s entre elas. O corpo da resposta, se veio.
    async fn call(
        &self,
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
        let body = json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "lol_get_summoner_profile", "arguments": {
                "game_name": id.name, "tag_line": id.tag, "region": self.region,
                "desired_output_fields": fields,
                "client_app": USER_AGENT,
            }}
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

/// Os registros de elo (`lp_histories`), do mais velho para o mais novo. Registro sem data ou sem
/// elo conhecido fica de fora.
fn lp_history(body: &str) -> Option<Vec<(i64, Rank)>> {
    let data = data(body)?;
    let list = data["summoner"]["lp_histories"].as_array()?;
    let mut out: Vec<(i64, Rank)> = list
        .iter()
        .filter_map(|h| {
            let t = epoch_ms(h["created_at"].as_str()?)?;
            let tier = h["tier_info"]["tier"].as_str()?.to_ascii_uppercase();
            if !TIERS.contains(&tier.as_str()) {
                return None;
            }
            let lp = h["tier_info"]["lp"].as_i64()?.clamp(0, 10_000);
            // Do Mestre para cima o OP.GG manda divisão 1; o cliente, nenhuma.
            let division = match tier.as_str() {
                "MASTER" | "GRANDMASTER" | "CHALLENGER" => 0,
                _ => u8::try_from(h["tier_info"]["division"].as_i64()?)
                    .ok()
                    .filter(|d| (1..=4).contains(d))?,
            };
            let rank = Rank {
                tier,
                division,
                lp,
                ..Default::default()
            };
            Some((t, rank))
        })
        .collect();
    out.sort_by_key(|(t, _)| *t);
    Some(out)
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
        let text = "class LolGetSummonerProfile: data\nclass Data: summoner\nclass Summoner: lp_histories\nclass LpHistorie: created_at,tier_info\nclass TierInfo: tier,division,lp\n\nLolGetSummonerProfile(Data(Summoner([LpHistorie(\"2026-11-28T01:43:46+09:00\",TierInfo(\"MASTER\",1,81)),LpHistorie(\"2026-11-24T20:35:40+09:00\",TierInfo(\"EMERALD\",2,40)),LpHistorie(\"2026-11-20T10:00:00Z\",TierInfo(\"UNKNOWN\",1,0)),LpHistorie(null,TierInfo(\"GOLD\",1,0))])))";
        let h = lp_history(&body(text)).unwrap();
        assert_eq!(h.len(), 2, "sem data ou com elo desconhecido fica de fora");
        assert!(h[0].0 < h[1].0, "do mais velho para o mais novo");
        assert_eq!(
            (h[0].1.tier.as_str(), h[0].1.division, h[0].1.lp),
            ("EMERALD", 2, 40)
        );
        assert_eq!((h[1].1.tier.as_str(), h[1].1.division), ("MASTER", 0));
        assert_eq!(lp_history("{}"), None);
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
