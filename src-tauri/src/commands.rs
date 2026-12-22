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

// ---------------- S2 data-layer commands ----------------
#[tauri::command]
pub fn internal_snapshot(page: String) -> serde_json::Value {
    let v = state::with_state(|s| s.internal_snapshot(&page)).unwrap_or(serde_json::Value::Null);
    // Remaining-fixes #3 fault injection (selftest only): EHONE_S2_IPC_FAULT=<page> makes that
    // IPC route return a null payload so the S2 IPC assertion must fail.
    if std::env::var("EHONE_S2_IPC_FAULT").ok().as_deref() == Some(page.as_str()) {
        return serde_json::Value::Null;
    }
    v
}

#[tauri::command]
pub fn omnibox_query(text: String, rid: i64) -> serde_json::Value {
    let items = state::with_state(|s| s.omnibox_query(&text)).unwrap_or_default();
    serde_json::json!({"rid": rid, "items": items})
}

#[tauri::command]
pub fn settings_set_patch(patch: serde_json::Value) -> Result<serde_json::Value, String> {
    state::with_state(|s| s.settings_set_patch(patch)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn legacy_import(dir: String) -> Result<serde_json::Value, String> {
    state::with_state(|s| s.legacy_import(&dir)).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn bookmark_add(title: String, url: String, folder: Option<String>) -> Result<i64, String> {
    state::with_state(|s| { let r = s.store.bookmark_add(&title, &url, folder.as_deref().unwrap_or(""), 0).map_err(|e| e.to_string()); if r.is_ok() { s.refresh_autocomplete(); } r }).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn bookmark_delete(id: i64) -> Result<usize, String> {
    state::with_state(|s| { let r = s.store.bookmark_delete(id).map_err(|e| e.to_string()); if r.is_ok() { s.refresh_autocomplete(); } r }).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn history_delete(id: i64) -> Result<usize, String> {
    state::with_state(|s| { let r = s.store.history_delete(id).map_err(|e| e.to_string()); if r.is_ok() { s.refresh_autocomplete(); } r }).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn history_clear() -> Result<usize, String> {
    state::with_state(|s| { let r = s.store.history_clear().map_err(|e| e.to_string()); if r.is_ok() { s.refresh_autocomplete(); } r }).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn open_internal(page: String, background: Option<bool>) -> Result<u64, String> {
    state::with_state(|s| s.open_internal(&page, background.unwrap_or(false))).unwrap_or_else(|| Err("state not initialised".into()))
}

#[tauri::command]
pub fn s2_selftest_ipc_log(value: String) { crate::selftest_s2::ipc_log(&value); }
