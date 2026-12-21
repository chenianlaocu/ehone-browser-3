//! Tauri command surface for S1 (strongly typed; no generic dispatch JSON).

use crate::state;

#[tauri::command]
pub fn browser_snapshot() -> state::BrowserSnapshot {
    state::snapshot()
}

#[tauri::command]
pub fn tabs_create(url: Option<String>, background: Option<bool>) -> Result<u64, String> {
    let bg = background.unwrap_or(false);
    state::with_state(|s| s.create_tab(url, bg)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn tabs_activate(id: u64) -> Result<(), String> {
    state::with_state(|s| s.activate_tab(id)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn tabs_close(id: u64) -> Result<(), String> {
    state::with_state(|s| s.close_tab(id)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn omnibox_commit(text: String) -> Result<(), String> {
    state::with_state(|s| s.omnibox_commit(&text)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn nav_back(id: u64) -> Result<(), String> {
    state::with_state(|s| s.nav_back(id)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn nav_forward(id: u64) -> Result<(), String> {
    state::with_state(|s| s.nav_forward(id)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn nav_reload(id: u64) -> Result<(), String> {
    state::with_state(|s| s.nav_reload(id)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn nav_stop(id: u64) -> Result<(), String> {
    state::with_state(|s| s.nav_stop(id)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn nav_home() -> Result<(), String> {
    state::with_state(|s| s.nav_home()).unwrap_or_else(|| Err("state not initialised".into()))
}
