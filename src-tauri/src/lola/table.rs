//! Leitura das tabelas das respostas: listas de linhas (`[[id, wr, pr, n], …]`), por lane
//! (`{lane: [[…]]}`), e os números e textos soltos. Campo que falta ou vem com outro tipo vira o
//! vazio do tipo (0, "", lista vazia), nunca erro.

use serde_json::Value;

/// As linhas de uma lista de listas (linha que não é lista fica de fora).
pub fn rows(v: Option<&Value>) -> impl Iterator<Item = &[Value]> {
    v.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| row.as_array().map(Vec::as_slice))
}

/// `{lane: [[…], …]}` → as linhas de cada lane lidas por `row`, na ordem do objeto.
pub fn by_lane<T>(v: Option<&Value>, row: impl Fn(&[Value]) -> Option<T>) -> Vec<(String, Vec<T>)> {
    let Some(m) = v.and_then(Value::as_object) else {
        return Vec::new();
    };
    m.iter()
        .map(|(lane, list)| (lane.clone(), rows(Some(list)).filter_map(&row).collect()))
        .collect()
}

/// `{lane: %}` → da lane mais jogada para a menos.
pub fn lane_shares(v: Option<&Value>) -> Vec<(String, f64)> {
    let mut l: Vec<(String, f64)> = v
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, x)| (k.clone(), x.as_f64().unwrap_or(0.0)))
                .collect()
        })
        .unwrap_or_default();
    l.sort_by(|a, b| b.1.total_cmp(&a.1));
    l
}

/// Número (só número: texto vira 0).
pub fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}

/// Número que às vezes vem como texto (`"54.53"`).
pub fn num_or_text(v: Option<&Value>) -> f64 {
    v.and_then(|x| {
        x.as_f64()
            .or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))
    })
    .unwrap_or(0.0)
}

/// Contagem (às vezes vem como número com casas).
pub fn count(v: Option<&Value>) -> u64 {
    v.and_then(|x| x.as_u64().or_else(|| x.as_f64().map(|f| f.max(0.0) as u64)))
        .unwrap_or(0)
}

/// Texto (outro tipo vira "").
pub fn text(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or("").to_string()
}
