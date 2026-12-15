//! Métrica das sugestões de ban e pick e dos itens (configuração `metric`).
//! Nos itens (`list_wpa`, usado em `import/itemset.rs` e espelhado em `src/lib/metric.ts`): o item
//! contra o item típico daquela posição da build (ou contra o WR do campeão na primeira volta e
//! nos situacionais).
//!
//! - **`wr`** (a conta original): pontos de win rate acima da média, somados. Ban = `pr × (WR do
//!   seu campeão − WR dele contra o inimigo)`; pick = `(WR − média da lane) + Σ d2`.
//! - **`wpa`** (*win probability added*): quanto a decisão muda a **probabilidade de vitória** do
//!   seu time em relação ao que aconteceria sem ela, no estado atual da seleção:
//!   - as chances viram log-odds (como num modelo de probabilidade de vitória), os efeitos somam
//!     em log-odds e a amostra pequena encolhe o efeito em log-odds;
//!   - a comparação é com o contrafactual: no pick, o campeão típico da lane (média ponderada
//!     pelo pick rate) **no mesmo draft**; no ban, a distribuição de quem o inimigo jogaria nessa
//!     vaga sem o banido (sem quem já está indisponível, renormalizada);
//!   - o confronto com um inimigo visível pesa pela chance de ele estar na lane usada na conta.
//!
//! As duas dão pontos percentuais; o WPA é mais conservador nos extremos e não premia um WR alto
//! que vem de amostra pequena ou de situação que não é a sua.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Metric {
    /// Pontos de win rate (a conta original).
    Wr,
    /// Probabilidade de vitória adicionada.
    #[default]
    Wpa,
}

impl Metric {
    /// `"wr"` ou `"wpa"` (configuração); qualquer outra coisa vira o padrão (WPA).
    pub fn from_setting(s: &str) -> Self {
        match s {
            "wr" => Metric::Wr,
            _ => Metric::Wpa,
        }
    }
}

/// Encolhimento pela amostra, o mesmo em bans, picks e itens (e em `src/lib/metric.ts`).
pub const SHRINK: f64 = 300.0;

/// Encolhimento pela amostra (o mesmo nas duas métricas): `n/(n + 300)`.
pub fn shrink_factor(n: u64) -> f64 {
    n as f64 / (n as f64 + SHRINK)
}

/// Win rate em % → log-odds (limitado a 1–99% para não explodir).
pub fn logit(pct: f64) -> f64 {
    let p = (pct / 100.0).clamp(0.01, 0.99);
    (p / (1.0 - p)).ln()
}

/// Log-odds → probabilidade em %.
pub fn prob(x: f64) -> f64 {
    100.0 / (1.0 + (-x).exp())
}

/// Chance (em %) de `wr` com o efeito em log-odds encolhido pela amostra, a partir de `base`.
pub fn shrunk_prob(base: f64, wr: f64, n: u64) -> f64 {
    let b = logit(base);
    prob(b + (logit(wr) - b) * shrink_factor(n))
}

/// Ganho de banir cada campeão de uma vaga do inimigo, em pontos percentuais da **sua** chance.
/// `rows` = `(id, pr, p)` com `p` = a sua chance (%) se ele estiver na vaga. Sem ele, a vaga
/// fica com os outros na mesma proporção: `ganho = pr·(P − p)/(S − pr)`, com `P = Σ pr·p / Σ pr`
/// (a sua chance hoje) e `S` = o tamanho da vaga: `Σ pr`, ou `slot` se for maior (lista sem
/// todos os campeões: quem falta entra em `P` com a chance `rest`).
pub fn ban_gains(rows: &[(i64, f64, f64)], slot: f64, rest: f64) -> Vec<(i64, f64)> {
    let listed: f64 = rows.iter().map(|r| r.1.max(0.0)).sum();
    if listed <= 0.0 {
        return Vec::new();
    }
    let s = listed.max(slot);
    let now = (rows.iter().map(|r| r.1.max(0.0) * r.2).sum::<f64>() + (s - listed) * rest) / s;
    rows.iter()
        .map(|&(id, pr, p)| {
            let rest = s - pr.max(0.0);
            let gain = if rest > 0.0 {
                pr.max(0.0) * (now - p) / rest
            } else {
                0.0
            };
            (id, gain)
        })
        .collect()
}

/// Uma vaga do inimigo para os bans: de onde vem o WR de cada um e como ele vira ganho.
pub struct Slot {
    /// WR de referência: o do seu campeão (bans pelo time) ou a média da lane (pela tier list).
    pub base: f64,
    /// Tamanho mínimo da vaga em pick rate: 100 (as suas partidas contra uma lane) ou 200 (uma
    /// tier list: dois por lane). Quem falta na lista entra com o `base`.
    pub min_size: f64,
    /// Na conta por WR, o pick rate vira chance dividido por isto; `None` = a soma da lista.
    pub share_of: Option<f64>,
    /// O WR das linhas é o do inimigo (tier list), não o seu: o ganho é o oposto.
    pub theirs: bool,
}

/// Uma linha da vaga: `(id, pr, wr, n)`.
pub type SlotRow = (i64, f64, f64, u64);

/// Ganho de banir cada linha disponível da vaga (as de `unavailable` saem da lista, mas continuam
/// no tamanho da vaga), em pontos de WR na ordem de `rows`.
/// - WR: `pr / share_of × (base − wr) × n/(n + 300)` (com o sinal trocado se `theirs`);
/// - WPA: [`ban_gains`] com a vaga sem os indisponíveis.
pub fn slot_gains<'a, T>(
    rows: &'a [T],
    row: impl Fn(&T) -> SlotRow,
    slot: &Slot,
    unavailable: &[i64],
    metric: Metric,
) -> Vec<(&'a T, f64)> {
    let sign = if slot.theirs { -1.0 } else { 1.0 };
    let open: Vec<&T> = rows
        .iter()
        .filter(|r| !unavailable.contains(&row(r).0))
        .collect();
    let listed = || rows.iter().map(|r| row(r).1).sum::<f64>();
    match metric {
        Metric::Wr => {
            let share_of = slot.share_of.unwrap_or_else(listed);
            open.into_iter()
                .map(|r| {
                    let (_, pr, wr, n) = row(r);
                    let harm = sign * (slot.base - wr) * shrink_factor(n);
                    (r, pr / share_of * harm)
                })
                .collect()
        }
        Metric::Wpa => {
            let gone: f64 = rows
                .iter()
                .map(&row)
                .filter(|r| unavailable.contains(&r.0))
                .map(|r| r.1)
                .sum();
            let chances: Vec<(i64, f64, f64)> = open
                .iter()
                .map(|r| {
                    let (id, pr, wr, n) = row(r);
                    (id, pr, shrunk_prob(slot.base, wr, n))
                })
                .collect();
            let size = listed().max(slot.min_size) - gone;
            open.into_iter()
                .zip(ban_gains(&chances, size, slot.base))
                .map(|(r, (_, g))| (r, sign * g))
                .collect()
        }
    }
}

/// WPA de cada linha `(wr, pr, n)` de uma lista de itens do build, em pontos percentuais: a chance
/// com ela (encolhida em log-odds para o WR do campeão) menos o contrafactual.
/// - `one_per_game` (posição da build, botas, início, núcleo: uma linha por partida): a média da
///   própria lista pelo pick rate, e quem falta para 100% entra com o WR do campeão. Compara com
///   o item típico **daquela posição**, o que tira o viés de tempo (todo 5º item tem WR alto
///   porque a partida durou).
/// - senão (primeira volta, situacionais: vários por partida): o WR do campeão.
///
/// Não tira o viés de "comprou porque estava ganhando": isso exigiria a chance no momento da
/// compra, que o lolalytics não dá.
pub fn list_wpa(rows: &[(f64, f64, u64)], champ_wr: f64, one_per_game: bool) -> Vec<f64> {
    let p: Vec<f64> = rows
        .iter()
        .map(|&(wr, _, n)| shrunk_prob(champ_wr, wr, n))
        .collect();
    let base = if one_per_game {
        let listed: f64 = rows.iter().map(|r| r.1.max(0.0)).sum();
        let s = listed.max(100.0);
        (rows
            .iter()
            .zip(&p)
            .map(|(r, p)| r.1.max(0.0) * p)
            .sum::<f64>()
            + (s - listed) * champ_wr)
            / s
    } else {
        champ_wr
    };
    p.into_iter().map(|x| x - base).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_wpa_compares_with_the_slot() {
        // 5º item: todo mundo ganha mais (partida longa). Lista com 100% das partidas:
        // A 60% (50% das partidas), B 56% (50%); campeão 52%. Amostra enorme.
        let rows = [(60.0, 50.0, 10_000_000), (56.0, 50.0, 10_000_000)];
        let slot = list_wpa(&rows, 52.0, true);
        // contra a posição: ±2 (o típico do 5º item é 58%), não +8/+4 contra o campeão
        assert!((slot[0] - 2.0).abs() < 0.01 && (slot[1] + 2.0).abs() < 0.01);
        let champ = list_wpa(&rows, 52.0, false);
        assert!((champ[0] - 8.0).abs() < 0.01);
        // lista incompleta: o resto da posição entra com o WR do campeão
        let part = list_wpa(&[(60.0, 50.0, 10_000_000)], 52.0, true);
        assert!((part[0] - 4.0).abs() < 0.01);
        // amostra pequena fica perto de zero: 80% em 10 partidas vale ~1 pp, não 28
        assert!(list_wpa(&[(80.0, 1.0, 10)], 52.0, false)[0] < 1.5);
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn logit_and_prob_round_trip() {
        assert!(close(logit(50.0), 0.0));
        assert!(close(prob(logit(53.4)), 53.4));
        // 0% e 100% não explodem
        assert!(logit(0.0).is_finite() && logit(100.0).is_finite());
        assert_eq!(Metric::from_setting("wr"), Metric::Wr);
        assert_eq!(Metric::from_setting("wpa"), Metric::Wpa);
        assert_eq!(Metric::from_setting(""), Metric::Wpa);
    }

    #[test]
    fn shrinks_in_log_odds() {
        // sem amostra fica na base; com muita, perto do WR
        assert!(close(shrunk_prob(52.0, 40.0, 0), 52.0));
        let big = shrunk_prob(52.0, 40.0, 1_000_000);
        assert!((big - 40.0).abs() < 0.01);
    }

    #[test]
    fn ban_gain_renormalizes_the_slot() {
        // vaga: A (50% das partidas, você ganha 40%) e B (50%, você ganha 60%) → hoje 50%.
        // Banir A: a vaga vira só B (60%) → +10. Banir B: só A → −10.
        let g = ban_gains(&[(1, 50.0, 40.0), (2, 50.0, 60.0)], 0.0, 0.0);
        assert!(close(g[0].1, 10.0) && close(g[1].1, -10.0));
        // a conta por WR daria pr × diferença = 0,5 × 10 = 5: o WPA conta a vaga que sobra
        assert!(ban_gains(&[], 100.0, 50.0).is_empty());
        assert!(close(ban_gains(&[(1, 100.0, 40.0)], 0.0, 0.0)[0].1, 0.0));
        // lista incompleta (só 10 de 100): o resto da vaga entra com 50% → hoje 49%;
        // sem ele, a vaga toda fica com 50%: +1
        let g = ban_gains(&[(1, 10.0, 40.0)], 100.0, 50.0);
        assert!(close(g[0].1, 1.0));
    }
}
