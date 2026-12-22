//! S2 automated acceptance driver: env EHONE_S2_AUTOTEST=1 (phase 1) / 2 (phase 2, same EHONE_DATA_DIR).
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use tauri::AppHandle;

use crate::state;

fn log_path() -> PathBuf {
    std::env::var("EHONE_S2_AUTOTEST_LOG").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("s2-autotest.log"))
}
fn log_line(msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path()) { let _ = writeln!(f, "{}", msg); }
    println!("{}", msg);
}
fn summary(tag: &str, s: &state::BrowserSnapshot) -> String {
    let parts: Vec<String> = s.tabs.iter().map(|t| format!("[id={} kind={} page={:?} url={:?} title={:?}]", t.id, t.kind, t.page, t.url, t.title)).collect();
    format!("{} tabs={} active={:?} {}", tag, s.tabs.len(), s.active, parts.join(" "))
}
fn page_fixture() -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("tests").join("s1").join("p1.html");
    format!("file:///{}", p.to_string_lossy().replace('\\', "/"))
}

pub fn maybe_start(app: AppHandle) {
    let mode = std::env::var("EHONE_S2_AUTOTEST").unwrap_or_default();
    if mode != "1" && mode != "2" { return; }
    if mode == "1" { let _ = fs::write(log_path(), ""); }
    log_line(&format!("S2_AUTOTEST_START mode={mode} datadir={:?}", std::env::var("EHONE_DATA_DIR").ok()));

    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2500));
        if mode == "1" {
            let a = app.clone();
            let _ = a.run_on_main_thread(move || {
                let s0 = state::snapshot();
                log_line(&summary("S2P1_INITIAL", &s0));
                let r = state::with_state(|s| s.settings_set_patch(json!({"search_engine":"ddg"})));
                let ok = r.as_ref().and_then(|x| x.as_ref().ok()).and_then(|v| v.get("search_engine")).and_then(|x| x.as_str()) == Some("ddg");
                log_line(&format!("S2_SETTINGS_SET={}", ok));
                let id = state::with_state(|s| s.open_internal("settings", false));
                let ok = matches!(id, Some(Ok(_))) && state::snapshot().tabs.iter().any(|t| t.kind == "internal" && t.page.as_deref() == Some("settings"));
                log_line(&format!("S2_OPEN_INTERNAL_SETTINGS={}", ok));
                for p in ["history","bookmarks","downloads","version","pages"] { let _ = state::with_state(|s| s.open_internal(p, true)); }
                let s = state::snapshot();
                log_line(&summary("S2P1_AFTER_INTERNAL", &s));
                let n_internal = s.tabs.iter().filter(|t| t.kind == "internal").count();
                log_line(&format!("S2_INTERNAL_PAGES_COUNT={}", n_internal));
                let _ = state::with_state(|s| s.store.bookmark_add("S2 Bookmark", "https://s2.example", "inbox", 1700000000).map(|_| 0i64));
                let _ = state::with_state(|s| s.store.history_record("S2 History", "https://s2.example/hist", 1700000000));
                let _ = state::with_state(|s| s.refresh_autocomplete());
                let snap = state::with_state(|s| s.internal_snapshot("history")).unwrap_or(serde_json::Value::Null);
                log_line(&format!("S2_HISTORY_SNAPSHOT_ITEMS={}", snap.get("items").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0)));
                let url = page_fixture();
                let _ = state::with_state(|s| s.create_tab(Some(url.clone()), false));
                log_line(&format!("S2P1_CREATE_WEB {}", url));
                let s2 = state::snapshot();
                log_line(&summary("S2P1_AFTER_WEB", &s2));
                log_line("S2_AUTOTEST_DONE_1");
            });
        } else {
            let a = app.clone();
            let _ = a.run_on_main_thread(move || {
                let s = state::snapshot();
                log_line(&summary("S2P2_RESTORED", &s));
                let has_settings = s.tabs.iter().any(|t| t.kind == "internal" && t.page.as_deref() == Some("settings"));
                let has_web = s.tabs.iter().any(|t| t.kind == "web" && t.url.ends_with("/tests/s1/p1.html"));
                let ok = has_settings && has_web;
                log_line(&format!("AC10_SESSION_RESTORE={} has_settings={} has_web={}", ok, has_settings, has_web));
                log_line("S2_AUTOTEST_DONE_2");
            });
        }
    });
}
