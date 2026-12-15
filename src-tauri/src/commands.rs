//! Comandos da janela (`#[tauri::command]`) separados por área. Os que ainda estão no `lib.rs` vêm
//! para cá aos poucos (`install_update` fica lá: `guards::updates_install_only_on_click`).

pub mod backup;
