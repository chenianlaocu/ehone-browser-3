//! S3 automated acceptance driver (opt-in via EHONE_S3_AUTOTEST=1 only).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use crate::state;

fn log_path() -> PathBuf {
    std::env::var("EHONE_S3_AUTOTEST_LOG").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("s3-autotest.log"))
}
fn log_line(msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path()) { let _ = writeln!(f, "{}", msg); }
    println!("{}", msg);
}
fn b(v: bool) -> &'static str { if v { "true" } else { "false" } }

pub fn maybe_start(app: AppHandle) {
    if let Ok(theme) = std::env::var("EHONE_S3_THEME") {
        if theme == "dark" || theme == "light" {
            let _ = fs::write(log_path(), "");
            log_line(&format!("S3_THEME_START {theme}"));
            let th = theme.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(2000));
                let a = app.clone();
                let wapp = app.clone();
                let _ = a.run_on_main_thread(move || {
                    let _ = state::with_state(|s| s.settings_set_patch(json!({"theme_mode": th, "intro_completed": true})));
                    if let Some(w) = wapp.get_webview_window("main") {
                        let _ = w.eval("setTimeout(()=>{try{window.__TAURI_INTERNALS__.invoke('s2_selftest_ipc_log',{value: JSON.stringify({kind:'theme',theme: document.documentElement.getAttribute('data-theme'),bg: getComputedStyle(document.body).backgroundColor})})}catch(e){}},300)".to_string());
                    }
                    log_line(&format!("S3_THEME_READY {th}"));
                });
            });
            return;
        }
    }
    if std::env::var("EHONE_S3_AUTOTEST").ok().as_deref() != Some("1") { return; }
    let _ = fs::write(log_path(), "");
    log_line("S3_AUTOTEST_START");
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(3000));
        let a = app.clone();
        let _ = a.run_on_main_thread(move || {
            let s0 = state::snapshot();
            let id0 = s0.active.unwrap_or(0);
            log_line(&format!("S3_INITIAL tabs={} active={:?} show_bookmark_bar={} top_css={}", s0.tabs.len(), s0.active, s0.settings.get("show_bookmark_bar").and_then(|v| v.as_bool()).unwrap_or(false), state::chrome_top_css(&s0.settings)));

            // ---------- AC-13 tab full ----------
            let pr = state::with_state(|s| s.set_pinned(id0, true)).unwrap_or(Err("no".into()));
            let pinned = state::snapshot().tabs.iter().find(|t| t.id == id0).map(|t| t.pinned).unwrap_or(false);
            let blocked = state::with_state(|s| s.close_tab(id0)).map(|r| r.is_err()).unwrap_or(false);
            let still = state::snapshot().tabs.iter().any(|t| t.id == id0);
            let _ = state::with_state(|s| s.set_pinned(id0, false));
            log_line(&format!("S3_AC13_PIN={}", b(pr.is_ok() && pinned && blocked && still)));

            let m1 = state::with_state(|s| s.toggle_mute(id0)).unwrap_or(Ok(false)).unwrap_or(false);
            let muted = state::snapshot().tabs.iter().find(|t| t.id == id0).map(|t| t.muted).unwrap_or(false);
            let _ = state::with_state(|s| s.toggle_mute(id0));
            log_line(&format!("S3_AC13_MUTE={}", b(m1 && muted)));

            let before = state::snapshot().tabs.len();
            let did = state::with_state(|s| s.duplicate_tab(id0)).unwrap_or(Err("no".into())).unwrap_or(0);
            let sn = state::snapshot();
            let dup_ok = did != 0 && sn.tabs.len() == before + 1 && sn.tabs.iter().find(|t| t.id == did).map(|t| t.kind == "newtab").unwrap_or(false);
            log_line(&format!("S3_AC13_DUPLICATE={}", b(dup_ok)));

            let closed = state::with_state(|s| s.close_tab(did)).map(|r| r.is_ok()).unwrap_or(false);
            let rid = state::with_state(|s| s.reopen_closed_tab()).flatten().unwrap_or(0);
            log_line(&format!("S3_AC13_REOPEN={}", b(closed && rid != 0 && state::snapshot().tabs.iter().any(|t| t.id == rid))));

            let ids0: Vec<u64> = state::snapshot().tabs.iter().map(|t| t.id).collect();
            let last = *ids0.last().unwrap_or(&0);
            let rr = state::with_state(|s| s.reorder_tab(last, 0)).is_some();
            let ids1: Vec<u64> = state::snapshot().tabs.iter().map(|t| t.id).collect();
            log_line(&format!("S3_AC13_REORDER={}", b(rr && ids1.first() == Some(&last))));

            let pv = state::with_state(|s| s.tab_preview(id0)).unwrap_or(Value::Null);
            log_line(&format!("S3_AC13_PREVIEW={}", b(pv.get("title").is_some() && pv.get("url").is_some() && pv.get("zoom").is_some())));

            let _ = state::with_state(|s| s.settings_set_patch(json!({"vertical_tabs": true})));
            let vt = state::snapshot().settings.get("vertical_tabs").and_then(|v| v.as_bool()).unwrap_or(false);
            let _ = state::with_state(|s| s.settings_set_patch(json!({"vertical_tabs": false})));
            log_line(&format!("S3_AC13_VERTICAL={}", b(vt)));

            let ac13 = pr.is_ok() && pinned && blocked && still && m1 && muted && dup_ok && closed && rid != 0 && rr && pv.get("title").is_some() && vt;
            log_line(&format!("S3_AC13_AC={}", b(ac13)));

            // ---------- AC-14 bookmark bar ----------
            let show_default = state::snapshot().settings.get("show_bookmark_bar").and_then(|v| v.as_bool()).unwrap_or(false);
            let top_before = state::chrome_top_css(&state::snapshot().settings);
            let _ = state::with_state(|s| s.settings_set_patch(json!({"show_bookmark_bar": false})));
            let top_hidden = state::chrome_top_css(&state::snapshot().settings);
            let _ = state::with_state(|s| s.settings_set_patch(json!({"show_bookmark_bar": true})));
            let top_shown = state::chrome_top_css(&state::snapshot().settings);
            log_line(&format!("S3_AC14_BAR_SETTING={}", b(show_default && top_before == top_shown && top_hidden == 88.0 && top_shown == 118.0)));

            for i in 0..65 { let _ = state::with_state(|s| s.store.bookmark_add(&format!("S3Book{i}"), &format!("https://s3b{i}.test"), "", i as i64)); }
            let items = state::with_state(|s| s.bookmark_bar_items(100)).unwrap_or_default();
            log_line(&format!("S3_AC14_ITEMS={} count={}", b(items.len() == 60), items.len()));

            let wid = state::with_state(|s| s.create_tab(Some("https://s3bookmark.test/page".to_string()), false)).unwrap_or(Err("no".into())).unwrap_or(0);
            let t_on = state::with_state(|s| s.toggle_bookmark_current()).unwrap_or(Err("no".into())).unwrap_or(false);
            let has_after = state::with_state(|s| s.store.bookmarks_list().unwrap_or_default().iter().any(|x| x.url == "https://s3bookmark.test/page")).unwrap_or(false);
            let t_off = state::with_state(|s| s.toggle_bookmark_current()).unwrap_or(Err("no".into())).unwrap_or(false);
            log_line(&format!("S3_AC14_TOGGLE={}", b(wid != 0 && t_on && has_after && !t_off)));
            let ac14 = show_default && top_hidden == 88.0 && top_shown == 118.0 && items.len() == 60 && t_on && has_after && !t_off;
            log_line(&format!("S3_AC14_AC={}", b(ac14)));

            // ---------- AC-15 context menu ----------
            let mut cm_ok = true;
            for k in ["link", "image", "edit", "page", "tab"] {
                let m = state::with_state(|s| s.context_menu_model(k)).unwrap_or(Value::Null);
                let n = m.get("items").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
                if n < 3 { cm_ok = false; }
            }
            log_line(&format!("S3_AC15_MODELS={}", b(cm_ok)));
            log_line(&format!("S3_AC15_AC={}", b(cm_ok)));

            // ---------- AC-16 shortcuts ----------
            let eff0 = ehone_core::shortcuts::effective_shortcuts(&state::snapshot().settings);
            let (ok0, _) = ehone_core::shortcuts::check_shortcuts(&eff0);
            let mut bad = ehone_core::shortcuts::default_shortcuts();
            bad["new_tab"] = json!("Ctrl+W");
            let (okb, msgs) = ehone_core::shortcuts::check_shortcuts(&bad);
            let conflict = !okb && msgs.iter().any(|m| m.contains("重复冲突"));
            let _ = state::with_state(|s| s.settings_set_patch(json!({"shortcuts": {"new_tab": "Alt+N"}})));
            let eff1 = ehone_core::shortcuts::effective_shortcuts(&state::snapshot().settings);
            let custom = eff1.get("new_tab").and_then(|v| v.as_str()) == Some("Alt+N");
            log_line(&format!("S3_AC16_DEFAULTS={}", b(ok0 && eff0.as_object().map(|o| o.len()).unwrap_or(0) == 11)));
            log_line(&format!("S3_AC16_CONFLICT={}", b(conflict)));
            log_line(&format!("S3_AC16_CUSTOM={}", b(custom)));
            log_line(&format!("S3_AC16_AC={}", b(ok0 && conflict && custom)));

            // ---------- AC-17 find / zoom / fullscreen ----------
            let fc = ehone_core::find::count_matches("Hello hello HELLO", "hello", false);
            let fcs = ehone_core::find::count_matches("Hello hello HELLO", "hello", true);
            let fw = ehone_core::find::step_match(3, Some(2), true) == Some(0) && ehone_core::find::step_match(3, Some(0), false) == Some(2);
            log_line(&format!("S3_AC17_FIND={}", b(fc == 3 && fcs == 1 && fw)));
            let zid = state::snapshot().active.unwrap_or(id0);
            let z0 = state::snapshot().tabs.iter().find(|t| t.id == zid).map(|t| t.zoom).unwrap_or(0.0);
            let z1 = state::with_state(|s| s.zoom_step(zid, 1)).and_then(|r| r.ok()).unwrap_or(0.0);
            let zmax = state::with_state(|s| s.set_zoom(zid, 99.0)).and_then(|r| r.ok()).unwrap_or(0.0);
            let zr = state::with_state(|s| s.set_zoom(zid, 1.0)).and_then(|r| r.ok()).unwrap_or(0.0);
            log_line(&format!("S3_AC17_ZOOM={} z0={} z1={} zmax={} zr={}", b(z1 > z0 && zmax == 2.5 && zr == 1.0), z0, z1, zmax, zr));
            let _ = state::with_state(|s| s.set_fullscreen(true));
            let fs1 = state::snapshot().fullscreen;
            let _ = state::with_state(|s| s.set_fullscreen(false));
            let fs2 = state::snapshot().fullscreen;
            log_line(&format!("S3_AC17_FULLSCREEN={}", b(fs1 && !fs2)));
            log_line(&format!("S3_AC17_AC={}", b(fc == 3 && fcs == 1 && fw && z1 > z0 && zmax == 2.5 && zr == 1.0 && fs1 && !fs2)));

            // ---------- AC-18 theme 4 modes + schedule ----------
            let t_light = ehone_core::theme::resolve_theme("light", true, 0, "20:00", "07:00") == "light";
            let t_dark = ehone_core::theme::resolve_theme("dark", false, 0, "20:00", "07:00") == "dark";
            let t_sys = ehone_core::theme::resolve_theme("system", true, 0, "20:00", "07:00") == "dark"
                && ehone_core::theme::resolve_theme("system", false, 0, "20:00", "07:00") == "light";
            let t_sched = ehone_core::theme::in_schedule(20 * 60, "20:00", "07:00") && !ehone_core::theme::in_schedule(7 * 60, "20:00", "07:00")
                && ehone_core::theme::in_schedule(23 * 60 + 59, "20:00", "07:00") && ehone_core::theme::in_schedule(0, "20:00", "07:00")
                && ehone_core::theme::in_schedule(6 * 60 + 59, "20:00", "07:00");
            let _ = state::with_state(|s| s.settings_set_patch(json!({"theme_mode": "dark"})));
            let dark_snap = state::snapshot().theme == "dark";
            let _ = state::with_state(|s| s.settings_set_patch(json!({"theme_mode": "system"})));
            log_line(&format!("S3_AC18_MODES={}", b(t_light && t_dark && t_sys)));
            log_line(&format!("S3_AC18_SCHEDULE={}", b(t_sched)));
            log_line(&format!("S3_AC18_SNAPSHOT_THEME_DARK={}", b(dark_snap)));
            log_line(&format!("S3_AC18_AC={}", b(t_light && t_dark && t_sys && t_sched && dark_snap)));

            // ---------- AC-19 intro 4 steps ----------
            let i1 = state::with_state(|s| s.intro_next()).unwrap_or(0);
            let i2 = state::with_state(|s| s.intro_next()).unwrap_or(0);
            let i3 = state::with_state(|s| s.intro_next()).unwrap_or(0);
            let i4 = state::with_state(|s| s.intro_next()).unwrap_or(0);
            let steps = i1 == 1 && i2 == 2 && i3 == 3 && i4 == 3;
            let _ = state::with_state(|s| s.intro_complete());
            let ic = state::snapshot().settings.get("intro_completed").and_then(|v| v.as_bool()).unwrap_or(false);
            let applied = state::with_state(|s| s.intro_apply(json!({"theme_mode":"dark","search_engine":"baidu","restore_last_session":false,"save_cookies":false}))).and_then(|r| r.ok()).unwrap_or(Value::Null);
            let apply_ok = applied.get("theme_mode").and_then(|v| v.as_str()) == Some("dark")
                && applied.get("search_engine").and_then(|v| v.as_str()) == Some("baidu")
                && applied.get("restore_last_session").and_then(|v| v.as_bool()) == Some(false)
                && applied.get("save_cookies").and_then(|v| v.as_bool()) == Some(false)
                && applied.get("intro_completed").and_then(|v| v.as_bool()) == Some(true);
            let restarted = state::with_state(|s| s.restart_intro()).and_then(|r| r.ok()).is_some()
                && state::snapshot().settings.get("intro_completed").and_then(|v| v.as_bool()) == Some(false);
            log_line(&format!("S3_AC19_STEP={}", b(steps)));
            log_line(&format!("S3_AC19_COMPLETE={}", b(ic)));
            log_line(&format!("S3_AC19_APPLY={}", b(apply_ok)));
            log_line(&format!("S3_AC19_RESTART={}", b(restarted)));
            log_line(&format!("S3_AC19_AC={}", b(steps && ic && apply_ok && restarted)));

            // ---------- AC-20 font size / custom font ----------
            let _ = state::with_state(|s| s.settings_set_patch(json!({"font_size": 18, "custom_font_family": "Microsoft YaHei"})));
            let sn20 = state::snapshot().settings;
            let fsz = sn20.get("font_size").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let ffam = sn20.get("custom_font_family").and_then(|v| v.as_str()).unwrap_or("");
            log_line(&format!("S3_AC20_FONT={}", b(fsz == 18.0 && ffam == "Microsoft YaHei")));
            log_line(&format!("S3_AC20_AC={}", b(fsz == 18.0 && ffam == "Microsoft YaHei")));

            log_line("S3_AUTOTEST_DONE");
        });
    });
}