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
pub fn tabs_create_private(background: Option<bool>) -> Result<u64, String> {
    state::with_state(|s| s.create_private_tab(background.unwrap_or(false))).unwrap_or_else(|| Err("state not initialised".into()))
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
    let r = state::with_state(|s| { let r = s.store.bookmark_add(&title, &url, folder.as_deref().unwrap_or(""), 0).map_err(|e| e.to_string()); if r.is_ok() { s.refresh_autocomplete(); } r }).unwrap_or_else(|| Err("state not initialised".into()));
    if r.is_ok() { state::emit_bookmarks_changed(); }
    r
}

#[tauri::command]
pub fn bookmark_delete(id: i64) -> Result<usize, String> {
    let r = state::with_state(|s| { let r = s.store.bookmark_delete(id).map_err(|e| e.to_string()); if r.is_ok() { s.refresh_autocomplete(); } r }).unwrap_or_else(|| Err("state not initialised".into()));
    if r.is_ok() { state::emit_bookmarks_changed(); }
    r
}

#[tauri::command]
pub fn bookmark_update(id: i64, title: String, url: String, folder: Option<String>) -> Result<usize, String> {
    let r = state::with_state(|s| {
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let r = s.store.bookmark_update(id, &title, &url, folder.as_deref().unwrap_or(""), ts).map_err(|e| e.to_string());
        if r.is_ok() { s.refresh_autocomplete(); }
        r
    }).unwrap_or_else(|| Err("state not initialised".into()));
    if r.is_ok() { state::emit_bookmarks_changed(); }
    r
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

// ---------------- S3 Chrome completeness commands ----------------
#[tauri::command]
pub fn tabs_set_pinned(id: u64, pinned: bool) -> Result<(), String> {
    state::with_state(|s| s.set_pinned(id, pinned)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn tabs_toggle_mute(id: u64) -> Result<bool, String> {
    state::with_state(|s| s.toggle_mute(id)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn tabs_duplicate(id: u64) -> Result<u64, String> {
    state::with_state(|s| s.duplicate_tab(id)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn tabs_reopen_closed() -> Option<u64> {
    state::with_state(|s| s.reopen_closed_tab()).flatten()
}
#[tauri::command]
pub fn tabs_reorder(id: u64, to_index: u32) -> Result<(), String> {
    state::with_state(|s| s.reorder_tab(id, to_index as usize)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn tab_preview(id: u64) -> serde_json::Value {
    state::with_state(|s| s.tab_preview(id)).unwrap_or(serde_json::Value::Null)
}
#[tauri::command]
pub fn zoom_set(id: u64, factor: f64) -> Result<f64, String> {
    state::with_state(|s| s.set_zoom(id, factor)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn zoom_step(id: u64, dir: i32) -> Result<f64, String> {
    state::with_state(|s| s.zoom_step(id, dir)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn zoom_reset(id: u64) -> Result<f64, String> {
    state::with_state(|s| s.set_zoom(id, 1.0)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn bookmark_bar_items(limit: Option<u32>) -> Vec<serde_json::Value> {
    state::with_state(|s| s.bookmark_bar_items(limit.unwrap_or(60) as usize)).unwrap_or_default()
}
#[tauri::command]
pub fn bookmark_toggle_current() -> Result<bool, String> {
    let r = state::with_state(|s| s.toggle_bookmark_current()).unwrap_or_else(|| Err("state not initialised".into()));
    if r.is_ok() { state::emit_bookmarks_changed(); }
    r
}
#[tauri::command]
pub fn context_menu_model(kind: String) -> serde_json::Value {
    state::with_state(|s| s.context_menu_model(&kind)).unwrap_or(serde_json::Value::Null)
}
#[tauri::command]
pub fn shortcuts_check(shortcuts: serde_json::Value) -> serde_json::Value {
    let (valid, messages) = ehone_core::shortcuts::check_shortcuts(&shortcuts);
    serde_json::json!({"valid": valid, "messages": messages})
}
#[tauri::command]
pub fn shortcuts_effective() -> serde_json::Value {
    state::with_state(|s| ehone_core::shortcuts::effective_shortcuts(&s.settings)).unwrap_or(serde_json::Value::Null)
}
#[tauri::command]
pub fn intro_next() -> u32 {
    state::with_state(|s| s.intro_next()).unwrap_or(0)
}
#[tauri::command]
pub fn intro_complete() -> Result<(), String> {
    state::with_state(|s| s.intro_complete()).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn window_toggle_fullscreen(app: tauri::AppHandle) -> Result<bool, String> {
    use tauri::Manager;
    let w = app.get_webview_window("main").ok_or_else(|| "no main window".to_string())?;
    let cur = w.is_fullscreen().unwrap_or(false);
    let next = !cur;
    w.set_fullscreen(next).map_err(|e| e.to_string())?;
    let _ = state::with_state(|s| s.set_fullscreen(next));
    Ok(next)
}
#[tauri::command]
pub fn set_content_hidden(hidden: bool) -> bool {
    state::with_state(|s| s.set_content_hidden(hidden)).unwrap_or(false)
}
#[tauri::command]
pub fn intro_apply(payload: serde_json::Value) -> Result<serde_json::Value, String> {
    state::with_state(|s| s.intro_apply(payload)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn restart_intro() -> Result<serde_json::Value, String> {
    state::with_state(|s| s.restart_intro()).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn search_engines() -> serde_json::Value {
    serde_json::json!(ehone_core::search::SEARCH_ENGINES.iter().map(|e| serde_json::json!({"key": e.key, "name": e.name})).collect::<Vec<_>>())
}
// ---------------- S3 review fixes: real WebView2 bridge commands ----------------
#[tauri::command]
pub fn find_start(query: String, case_sensitive: Option<bool>) -> Result<bool, String> {
    state::with_state(|s| s.find_start(&query, case_sensitive.unwrap_or(false))).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn find_next() -> Result<(), String> {
    state::with_state(|s| s.find_next()).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn find_prev() -> Result<(), String> {
    state::with_state(|s| s.find_prev()).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn find_stop() -> Result<(), String> {
    state::with_state(|s| s.find_stop()).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn set_findbar_visible(visible: bool) -> bool {
    state::with_state(|s| s.set_findbar_visible(visible)).unwrap_or(false)
}
#[tauri::command]
pub fn clear_browsing_data(history: Option<bool>, downloads: Option<bool>, cache: Option<bool>, cookies: Option<bool>) -> Result<serde_json::Value, String> {
    state::with_state_extracted(|s| s.clear_browsing_data(history.unwrap_or(false), downloads.unwrap_or(false), cache.unwrap_or(false), cookies.unwrap_or(false))).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn open_devtools() -> Result<(), String> {
    state::with_state(|s| s.open_devtools()).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn clipboard_write(text: String) -> Result<(), String> {
    state::with_state(|s| s.clipboard_write(&text)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn theme_resolved() -> String {
    state::with_state(|s| state::theme_from_settings(&s.settings)).unwrap_or_else(|| "light".to_string())
}
#[tauri::command]
pub fn tab_engine_muted(id: u64) -> Option<bool> {
    state::with_state(|s| s.engine_muted(id)).flatten()
}


#[tauri::command]
pub fn focus_shell(app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Manager;
    let w = app.get_webview_window("main").ok_or_else(|| "no main window".to_string())?;
    // Window::set_focus() leaves input in the remote content controller. MoveFocus on the
    // Tauri main webview's own CoreWebView2Controller actually returns keyboard focus to the shell.
    w.with_webview(|pw| {
        let c = pw.controller();
        let _ = unsafe {
            c.MoveFocus(webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC)
        };
    }).map_err(|e| e.to_string())
}


#[tauri::command]
pub fn ack_crash_recovery() -> bool {
    state::with_state(|s| s.ack_crash_recovery()).unwrap_or(false)
}
#[tauri::command]
pub fn permission_list(origin: Option<String>) -> Vec<serde_json::Value> {
    state::with_state(|s| s.list_site_permissions(origin.as_deref())).unwrap_or_default()
}
#[tauri::command]
pub fn permission_set(origin: String, feature: String, decision: String) -> Result<serde_json::Value, String> {
    state::with_state(|s| s.set_site_permission(&origin, &feature, &decision)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn permission_reset(origin: String, feature: String) -> Result<usize, String> {
    state::with_state(|s| s.reset_site_permission(&origin, &feature)).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn suggestion_dismiss(url: String) -> Result<usize, String> {
    state::with_state(|s| s.dismiss_suggestion(&url)).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn bookmark_import_items(items: Vec<serde_json::Value>) -> Result<serde_json::Value, String> {
    state::with_state(|s| s.import_bookmarks(&items)).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn tabs_close_others(id: u64) -> Result<usize, String> {
    state::with_state(|s| s.close_other_tabs(id)).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn download_action(id: String, action: String) -> Result<serde_json::Value, String> {
    state::with_state(|s| s.download_action(&id, &action)).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn tabs_set_group(id: u64, name: String, color: String) -> Result<serde_json::Value, String> {
    state::with_state(|s| s.set_tab_group(id, &name, &color)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn tabs_clear_group(id: u64) -> Result<(), String> {
    state::with_state(|s| s.clear_tab_group(id)).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn print_page() -> Result<(), String> {
    state::with_state(|s| s.print_page()).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn download_retry(id: String) -> Result<(), String> {
    state::with_state(|s| s.download_retry(&id)).unwrap_or_else(|| Err("state not initialised".into()))
}
#[tauri::command]
pub fn download_open(id: String, reveal: bool) -> Result<(), String> {
    state::with_state(|s| s.download_open(&id, reveal)).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn save_pdf(path: Option<String>) -> Result<String, String> {
    state::with_state(|s| s.save_pdf(path.as_deref())).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn bookmark_dedupe() -> Result<usize, String> {
    state::with_state(|s| s.dedupe_bookmarks()).unwrap_or_else(|| Err("state not initialised".into()))
}


#[tauri::command]
pub fn bookmark_reorder(ids: Vec<i64>) -> Result<(), String> {
    state::with_state(|s| s.reorder_bookmarks(&ids)).unwrap_or_else(|| Err("state not initialised".into()))
}
