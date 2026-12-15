//! Relógio e "já está na hora?" das tarefas que se repetem (OP.GG, cópia do histórico).

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Milissegundos desde 1970 (0 se o relógio do PC está antes disso).
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// Passaram `every` ms desde a última vez marcada em `at`? Marca `t` (só uma chamada passa).
pub fn due(at: &AtomicI64, every: i64, t: i64) -> bool {
    mark_if(at, t, |last| t - last >= every)
}

/// Como `due`, mas `at` = 0 conta como nunca (passa sempre).
pub fn due_or_never(at: &AtomicI64, every: i64, t: i64) -> bool {
    mark_if(at, t, |last| last == 0 || t - last >= every)
}

/// Marca `t` em `at` se `ready(última marca)` e ninguém marcou no meio.
fn mark_if(at: &AtomicI64, t: i64, ready: impl FnOnce(i64) -> bool) -> bool {
    let last = at.load(Ordering::SeqCst);
    ready(last)
        && at
            .compare_exchange(last, t, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
}
