//! S1 automated acceptance driver (opt-in via EHONE_S1_AUTOTEST=1 only).
//! It drives the same AppState methods that the Tauri commands call, on the UI thread.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use tauri::AppHandle;

use crate::state;

fn log_path() -> PathBuf {
    std::env::var("EHONE_S1_AUTOTEST_LOG")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("s1-autotest.log"))
}

fn log_line(msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path()) {
        let _ = writeln!(f, "{}", msg);
    }
    println!("{}", msg);
}

fn summary(tag: &str, s: &state::BrowserSnapshot) -> String {
    let mut parts = vec![format!("{} tabs={} active={:?}", tag, s.tabs.len(), s.active)];
    for t in &s.tabs {
        parts.push(format!("[id={} kind={} loading={} back={} fwd={} url={:?} title={:?}]", t.id, t.kind, t.loading, t.can_go_back, t.can_go_forward, t.url, t.title));
    }
    parts.join(" ")
}

fn file_url(name: &str) -> String {
    let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("tests").join("s1").join(name);
    format!("file:///{}", p.to_string_lossy().replace('\\', "/"))
}

pub fn maybe_start(app: AppHandle) {
    if std::env::var("EHONE_S1_AUTOTEST").ok().as_deref() != Some("1") {
        return;
    }
    let _ = fs::write(log_path(), "");
    log_line("S1_AUTOTEST_START");

    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(4000));

        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let s = state::snapshot();
            log_line(&summary("STEP0_INITIAL", &s));
            let added = state::with_state(|st| {
                let mut ids = Vec::new();
                for _ in 0..4 {
                    match st.create_tab(None, true) {
                        Ok(id) => ids.push(id),
                        Err(e) => log_line(&format!("STEP1 create_tab error: {e}")),
                    }
                }
                ids
            });
            let s = state::snapshot();
            log_line(&format!("STEP1_CREATE4_RESULT ids={:?}", added));
            log_line(&summary("STEP1_AFTER_5TABS", &s));
            log_line(&format!("AC01_FIVE_TABS={} ", s.tabs.len() == 5));
        });

        std::thread::sleep(Duration::from_millis(800));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let r = state::with_state(|st| st.omnibox_commit("hello world"));
            let s = state::snapshot();
            log_line(&format!("STEP2_OMNIBOX_SEARCH result={:?}", r));
            log_line(&summary("STEP2_AFTER_SEARCH", &s));
            let ok = s.tabs.iter().any(|t| t.url == "https://www.bing.com/search?q=hello+world");
            log_line(&format!("AC03_ADDRESS_SEARCH={}", ok));
        });

        std::thread::sleep(Duration::from_millis(1200));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let u = file_url("p1.html");
            let _ = state::with_state(|st| st.omnibox_commit(&u));
            log_line(&format!("STEP3_GOTO_P1 {}", u));
        });

        std::thread::sleep(Duration::from_millis(1200));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let s = state::snapshot();
            log_line(&summary("STEP3_AFTER_P1", &s));
            let u = file_url("p2.html");
            let _ = state::with_state(|st| st.omnibox_commit(&u));
            log_line(&format!("STEP4_GOTO_P2 {}", u));
        });

        std::thread::sleep(Duration::from_millis(1200));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let s = state::snapshot();
            log_line(&summary("STEP4_AFTER_P2", &s));
            let id = s.active.unwrap_or(0);
            let _ = state::with_state(|st| st.nav_back(id));
            log_line(&format!("STEP5_NAV_BACK id={id}"));
        });

        std::thread::sleep(Duration::from_millis(800));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let s = state::snapshot();
            log_line(&summary("STEP5_AFTER_BACK", &s));
            let ok = s.tabs.iter().any(|t| t.url.ends_with("/tests/s1/p1.html"));
            log_line(&format!("AC04_BACK_TO_P1={}", ok));
            let id = s.active.unwrap_or(0);
            let _ = state::with_state(|st| st.nav_forward(id));
            log_line(&format!("STEP6_NAV_FORWARD id={id}"));
        });

        std::thread::sleep(Duration::from_millis(800));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let s = state::snapshot();
            log_line(&summary("STEP6_AFTER_FORWARD", &s));
            let ok = s.tabs.iter().any(|t| t.url.ends_with("/tests/s1/p2.html"));
            log_line(&format!("AC04_FORWARD_TO_P2={}", ok));
            let id = s.active.unwrap_or(0);
            let _ = state::with_state(|st| st.nav_reload(id));
            log_line(&format!("STEP7_NAV_RELOAD id={id}"));
        });

        std::thread::sleep(Duration::from_millis(1200));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let s = state::snapshot();
            log_line(&summary("STEP7_AFTER_RELOAD", &s));
            let ok = s.tabs.iter().any(|t| t.url.ends_with("/tests/s1/p2.html") && !t.loading);
            log_line(&format!("AC04_RELOAD_OK={}", ok));
            // switch to tab 2 (the original newtab) then back
            let _ = state::with_state(|st| st.activate_tab(2));
            let s2 = state::snapshot();
            log_line(&summary("STEP8_AFTER_ACTIVATE_2", &s2));
            log_line(&format!("STEP8_ACTIVE_IS_2={}", s2.active == Some(2))); log_line(&format!("AC02_TAB_SWITCH={}", s2.active == Some(2)));
            let _ = state::with_state(|st| st.activate_tab(1));
            let _ = state::with_state(|st| st.close_tab(2));
            let s3 = state::snapshot();
            log_line(&summary("STEP9_AFTER_CLOSE_2", &s3));
            log_line(&format!("AC01_AFTER_CLOSE_COUNT={}", s3.tabs.len())); log_line(&format!("AC01_CLOSE_COUNT_OK={}", s3.tabs.len() == 4));
        });

        std::thread::sleep(Duration::from_millis(500));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let u = file_url("new-window.html");
            let _ = state::with_state(|st| st.omnibox_commit(&u));
            log_line(&format!("STEP10_NEWWINDOW_PAGE {}", u));
        });

        std::thread::sleep(Duration::from_millis(2000));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let s = state::snapshot();
            log_line(&summary("STEP11_AFTER_NEWWINDOW", &s));
            let ok = s.tabs.len() == 5 && s.tabs.iter().any(|t| t.url.ends_with("/tests/s1/p1.html"));
            log_line(&format!("AC05_NEWWINDOW_AS_TAB={}", ok));
            log_line("S1_AUTOTEST_DONE");
        });
    });
}
