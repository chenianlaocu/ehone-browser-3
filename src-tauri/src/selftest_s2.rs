use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;
use tauri::{AppHandle, Manager};

use crate::state;

fn log_path() -> PathBuf {
    std::env::var("EHONE_S2_AUTOTEST_LOG").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("s2-autotest.log"))
}
fn log_line(msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path()) { let _ = writeln!(f, "{}", msg); }
    println!("{}", msg);
}
pub fn ipc_log(value: &str) { log_line(&format!("IPC_LOG {}", value)); }
fn summary(tag: &str, s: &state::BrowserSnapshot) -> String {
    let parts: Vec<String> = s.tabs.iter().map(|t| format!("[id={} kind={} page={:?} url={:?} title={:?}]", t.id, t.kind, t.page, t.url, t.title)).collect();
    format!("{} tabs={} active={:?} {}", tag, s.tabs.len(), s.active, parts.join(" "))
}
fn page_fixture() -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("tests").join("s1").join("p1.html");
    format!("file:///{}", p.to_string_lossy().replace('\\', "/"))
}
fn counts(s: &state::BrowserSnapshot) -> (usize, usize, usize) {
    (s.tabs.iter().filter(|t| t.kind == "newtab").count(),
     s.tabs.iter().filter(|t| t.kind == "internal").count(),
     s.tabs.iter().filter(|t| t.kind == "web").count())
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
            let aw = app.clone();
            let _ = a.run_on_main_thread(move || {
                let s0 = state::snapshot();
                log_line(&summary("S2P1_INITIAL", &s0));

                let r = state::with_state(|s| s.settings_set_patch(json!({"search_engine":"ddg"})));
                let ok = r.as_ref().and_then(|x| x.as_ref().ok()).and_then(|v| v.get("search_engine")).and_then(|x| x.as_str()) == Some("ddg");
                log_line(&format!("S2_SETTINGS_SET={}", ok));

                // P2-8: settings.search_engine must actually be used by omnibox_commit
                let tid = state::with_state(|s| s.create_tab(None, false)).and_then(|r| r.ok()).unwrap_or(0);
                let _ = state::with_state(|s| s.omnibox_commit("rust language"));
                let snap_after_search = state::snapshot();
                let used = snap_after_search.tabs.iter().any(|t| t.url == "https://duckduckgo.com/?q=rust+language");
                log_line(&format!("S2_SEARCH_ENGINE_USED={}", used));
                if tid != 0 { let _ = state::with_state(|s| s.close_tab(tid)); }

                let id = state::with_state(|s| s.open_internal("settings", false));
                let ok = matches!(id, Some(Ok(_))) && state::snapshot().tabs.iter().any(|t| t.kind == "internal" && t.page.as_deref() == Some("settings"));
                log_line(&format!("S2_OPEN_INTERNAL_SETTINGS={}", ok));
                for p in ["history","bookmarks","downloads","version","pages"] { let _ = state::with_state(|s| s.open_internal(p, true)); }
                let s = state::snapshot();
                log_line(&summary("S2P1_AFTER_INTERNAL", &s));
                log_line(&format!("S2_INTERNAL_PAGES_COUNT={}", s.tabs.iter().filter(|t| t.kind == "internal").count()));

                // P2-10: use the public command (not state.store + manual refresh)
                let bm = crate::commands::bookmark_add("S2 Bookmark".to_string(), "https://s2.example".to_string(), Some("inbox".to_string()));
                log_line(&format!("S2_BOOKMARK_ADD_COMMAND={}", bm.is_ok()));
                let q = state::with_state(|s| s.omnibox_query("S2 Book")).unwrap_or_default();
                log_line(&format!("S2_AUTOCOMPLETE_AFTER_BOOKMARK={}", q.iter().any(|e| e.url == "https://s2.example")));

                let url = page_fixture();
                let _ = state::with_state(|s| s.create_tab(Some(url.clone()), false));
                log_line(&format!("S2P1_CREATE_WEB {}", url));
                let s2 = state::snapshot();
                log_line(&summary("S2P1_AFTER_WEB", &s2));

                // P2-12: real Tauri IPC: call internal_snapshot for six pages from the main webview JS
                if let Some(w) = aw.get_webview_window("main") {
                    let js = r#"(async () => {
                      const pages = ['settings','history','bookmarks','downloads','version','pages']; let res = {};
                      for (const p of pages) { try { const x = await window.__TAURI_INTERNALS__.invoke('internal_snapshot', {page: p}); res[p] = !!(x && x.page === p); } catch(e) { res[p] = false; } }
                      await window.__TAURI_INTERNALS__.invoke('s2_selftest_ipc_log', {value: JSON.stringify({kind:'ipc6', res})});
                    })()"#;
                    let _ = w.eval(js);
                }
            });

            std::thread::sleep(Duration::from_millis(1200));
            let raw = fs::read_to_string(log_path()).unwrap_or_default();
            let ipc_ok = raw.contains("\"kind\":\"ipc6\"") && !raw.contains("\"res\":{\"settings\":false");
            log_line(&format!("AC11_INTERNAL_PAGES_IPC={}", ipc_ok));

            let a2 = app.clone();
            let _ = a2.run_on_main_thread(move || {
                let s = state::snapshot();
                let (n, i, w) = counts(&s);
                let active_web = s.active.and_then(|id| s.tabs.iter().find(|t| t.id == id)).map(|t| t.kind == "web" && t.url.ends_with("/tests/s1/p1.html")).unwrap_or(false);
                let prep = s.tabs.len() == 8 && n == 1 && i == 6 && w == 1 && active_web;
                log_line(&summary("S2P1_FINAL", &s));
                log_line(&format!("AC10_SESSION_RESTORE_PREP={} n={} internal={} web={} active_web={}", prep, n, i, w, active_web));
                let snap = state::with_state(|s| s.internal_snapshot("history")).unwrap_or(serde_json::Value::Null);
                log_line(&format!("S2_HISTORY_SNAPSHOT_ITEMS={}", snap.get("items").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0)));
                log_line("S2_AUTOTEST_DONE_1");
            });
        } else {
            let a = app.clone();
            let _ = a.run_on_main_thread(move || {
                let s = state::snapshot();
                log_line(&summary("S2P2_RESTORED", &s));
                let (n, i, w) = counts(&s);
                let active_web = s.active.and_then(|id| s.tabs.iter().find(|t| t.id == id)).map(|t| t.kind == "web" && t.url.ends_with("/tests/s1/p1.html")).unwrap_or(false);
                let url_ok = s.tabs.iter().any(|t| t.url.ends_with("/tests/s1/p1.html"));
                let ok = s.tabs.len() == 8 && n == 1 && i == 6 && w == 1 && active_web && url_ok;
                log_line(&format!("AC10_SESSION_RESTORE={} tabs={} n={} internal={} web={} active_web={}", ok, s.tabs.len(), n, i, w, active_web));
                let se: Option<String> = state::with_state(|s| s.settings.get("search_engine").and_then(|v| v.as_str()).map(|x| x.to_string())).flatten();
                log_line(&format!("AC10_SETTINGS_PERSISTED={}", se.as_deref() == Some("ddg")));
                log_line(&format!("AC12_AC_MATCH={}", ok && se.as_deref() == Some("ddg")));
                log_line("S2_AUTOTEST_DONE_2");
            });
        }
    });
}
