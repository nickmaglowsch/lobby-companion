//! Próxima habilidade a subir pela ordem do build importado (sugestão: a escolha é do jogador).

use super::frame::NextSkill;

const SKILLS: [char; 4] = ['Q', 'W', 'E', 'R'];

/// Dá para subir a habilidade `slot` (0..3 = Q/W/E/R) de `rank` para `rank + 1` no nível `level`?
/// Básicas: nível máximo 5, rank N no nível 2N − 1. Ultimate: 6, 11 e 16.
fn can_level(slot: usize, rank: u32, level: u32) -> bool {
    if slot == 3 {
        rank < 3 && level >= 6 + 5 * rank
    } else {
        rank < 5 && level > 2 * rank
    }
}

/// Prioridade de maximizar as básicas: a ordem em que chegam ao nível 5 no build (as que não
/// chegam, pelo número de pontos).
pub fn max_order(order: &str) -> Vec<char> {
    let basics = ['Q', 'W', 'E'];
    let mut count = [0u32; 3];
    let mut out: Vec<char> = Vec::new();
    for c in order.chars() {
        if let Some(i) = basics.iter().position(|x| *x == c) {
            count[i] += 1;
            if count[i] == 5 {
                out.push(c);
            }
        }
    }
    let mut rest: Vec<usize> = (0..3).filter(|i| !out.contains(&basics[*i])).collect();
    rest.sort_by_key(|i| std::cmp::Reverse(count[*i]));
    out.extend(rest.into_iter().map(|i| basics[i]));
    out
}

/// Próxima habilidade pela ordem do build, só quando você tem ponto para gastar. Segue a ordem a
/// partir do que você já subiu; depois do fim dela (ou se nada dela cabe agora), a ultimate e as
/// básicas pela prioridade de maximizar. É uma sugestão: a escolha continua sendo do jogador.
pub fn next_skill(order: &str, ranks: [u32; 4], level: u32) -> Option<NextSkill> {
    let spent: u32 = ranks.iter().sum();
    // Campeões que começam com a ultimate (Jayce, Nidalee, Elise…) gastam mais que o nível: nada.
    if order.is_empty() || spent >= level {
        return None;
    }
    let idx = |c: char| SKILLS.iter().position(|x| *x == c);
    let mut planned = [0u32; 4];
    let mut pick = None;
    for c in order.chars() {
        let Some(i) = idx(c) else { continue };
        planned[i] += 1;
        if planned[i] > ranks[i] && can_level(i, ranks[i], level) {
            pick = Some(i);
            break;
        }
    }
    let prio = max_order(order);
    let pick = pick.or_else(|| {
        std::iter::once('R')
            .chain(prio.iter().copied())
            .filter_map(idx)
            .find(|&i| can_level(i, ranks[i], level))
    })?;
    Some(NextSkill {
        key: SKILLS[pick].to_string(),
        order: prio.iter().map(char::to_string).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_skill_follows_the_build_and_the_rules() {
        let order = "QWEQQRQEQEREEWW";
        assert_eq!(max_order(order), vec!['Q', 'E', 'W']);
        let key = |ranks, level| next_skill(order, ranks, level).map(|s| s.key);
        // Nível 1 sem ponto gasto: Q.
        assert_eq!(key([0, 0, 0, 0], 1).as_deref(), Some("Q"));
        // Sem ponto para gastar: nada.
        assert_eq!(key([1, 0, 0, 0], 1), None);
        // Nível 6 com Q3 W1 E1: R.
        assert_eq!(key([3, 1, 1, 0], 6).as_deref(), Some("R"));
        // Você subiu W no lugar de Q no 4: no 5, segue a ordem (o Q que falta).
        assert_eq!(key([1, 2, 1, 0], 5).as_deref(), Some("Q"));
        // Q no nível 2 não pode (rank 2 só no 3): o próximo da ordem que cabe.
        assert_eq!(key([1, 0, 0, 0], 2).as_deref(), Some("W"));
        // Depois do fim da ordem (17+, um ponto sobrando): ultimate, depois a prioridade.
        assert_eq!(key([5, 4, 5, 2], 17).as_deref(), Some("R"));
        assert_eq!(key([5, 4, 5, 3], 18).as_deref(), Some("W"));
        // Sem ordem do build: nada.
        assert_eq!(next_skill("", [0, 0, 0, 0], 1), None);
        // Ultimate desde o nível 1 (gasta mais que o nível): nada.
        assert_eq!(key([0, 0, 0, 1], 1), None);
        assert!(can_level(0, 2, 5) && !can_level(0, 2, 4) && !can_level(3, 1, 10));
    }
}
