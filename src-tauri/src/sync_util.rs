//! Trava de `Mutex` para o estado que threads diferentes dividem (overlay, widgets de navegador).

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Trava sem se importar com envenenamento (os dados continuam válidos: só números e textos).
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}
