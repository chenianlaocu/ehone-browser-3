//! S3 review-driven real WebView2 bridge autotest (opt-in via EHONE_REVIEW_AUTOTEST=1).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tauri::AppHandle;

use crate::state;

fn log_path() -> PathBuf {
    std::env::var("EHONE_REVIEW_AUTOTEST_LOG").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("s3-review-autotest.log"))
}
fn log_line(msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path()) { let _ = writeln!(f, "{}", msg); }
    println!("{}", msg);
}
fn b(v: bool) -> &'static str { if v { "true" } else { "false" } }
fn on_main<F: FnOnce() + Send + 'static>(app: &AppHandle, f: F) {
    let _ = app.run_on_main_thread(f);
}

fn wait_tab_loaded(app: &AppHandle, id: u64) -> bool {
    for _ in 0..30 {
        std::thread::sleep(Duration::from_millis(500));
        let (tx, rx) = std::sync::mpsc::channel();
        app.run_on_main_thread(move || {
            let sn = state::snapshot();
            let ok = sn.tabs.iter().find(|t| t.id == id).map(|t| !t.loading && !t.title.is_empty() && t.url.starts_with("file://")).unwrap_or(false);
            let _ = tx.send(ok);
        }).ok();
        if let Ok(true) = rx.recv_timeout(Duration::from_secs(3)) { return true; }
    }
    false
}

pub fn maybe_start(app: AppHandle) {
    if std::env::var("EHONE_REVIEW_AUTOTEST").ok().as_deref() != Some("1") { return; }
    let _ = fs::write(log_path(), "");
    log_line("REVIEW_AUTOTEST_START");
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(3200));
        let data_dir = state::v3_dir();
        let _ = fs::create_dir_all(&data_dir);
        let file = data_dir.join("review-target.html");
        let html = r#"<!doctype html><html><head><meta charset="utf-8"><title>Review Target Page</title></head>
<body><h1>Needle needle NEEDLE</h1><p>alpha needle beta</p><p>needle</p>
<a id="lnk" href="https://example.com/link">Example link target</a>
<img id="pic" alt="probe" width="120" height="80" src="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='120' height='80'%3E%3Crect width='120' height='80' fill='%2342a5f5'/%3E%3C/svg%3E">
<input id="edit" value="editable text"></body></html>"#;
        let _ = fs::write(&file, html);
        let file_url = format!("file:///{}", file.to_string_lossy().replace('\\', "/"));
        let priv_file = data_dir.join("private-review-target.html");
        let _ = fs::write(&priv_file, "<!doctype html><meta charset=utf-8><title>Private Review Target</title><h1>Private only</h1>");
        let private_url = format!("file:///{}", priv_file.to_string_lossy().replace('\\', "/"));

        let a = app.clone(); let url = file_url.clone();
        let id_slot = Arc::new(AtomicU64::new(0)); let slot2 = id_slot.clone();
        on_main(&app, move || {
            let _ = state::with_state(|s| s.settings_set_patch(json!({"intro_completed": true, "show_bookmark_bar": true})));
            let created = state::with_state(|s| s.create_tab(Some(url), false)).unwrap_or_else(|| Err("no state".into())).ok();
            if let Some(i) = created { slot2.store(i, Ordering::Relaxed); }
            log_line(&format!("REVIEW_CREATE_TAB id={}", created.unwrap_or(0)));
        });

        let _loaded = wait_tab_loaded(&app, id_slot.load(Ordering::Relaxed));
        let a2 = a.clone();
        on_main(&app, move || {
            let _ = &a2;
            let sn = state::snapshot();
            let id = sn.active.unwrap_or(0);
            let t = sn.tabs.iter().find(|t| t.id == id);
            let loaded = t.map(|t| t.kind == "web" && t.url.starts_with("file://") && !t.loading && t.title.contains("Review Target")).unwrap_or(false);
            log_line(&format!("REVIEW_PAGE_LOADED={} id={} title={:?} url={:?}", b(loaded), id, t.map(|t| t.title.clone()).unwrap_or_default(), t.map(|t| t.url.clone()).unwrap_or_default()));
            log_line(&format!("REVIEW_NATIVE_FIND={}", b(sn.find_native)));

            let zset = state::with_state(|s| s.set_zoom(id, 1.5)).unwrap_or_else(|| Err("no state".into())).unwrap_or(0.0);
            let zeng = state::with_state(|s| s.engine_zoom(id)).flatten().unwrap_or(0.0);
            log_line(&format!("REVIEW_ZOOM_APPLY={} state={} engine={:.3}", b((zset - 1.5).abs() < 0.01 && (zeng - 1.5).abs() < 0.01), zset, zeng));

            let m1 = state::with_state(|s| s.toggle_mute(id)).unwrap_or_else(|| Err("no state".into())).unwrap_or(false);
            let e1 = state::with_state(|s| s.engine_muted(id)).flatten();
            let sm1 = state::snapshot().tabs.iter().find(|t| t.id == id).map(|t| t.muted).unwrap_or(false);
            let m2 = state::with_state(|s| s.toggle_mute(id)).unwrap_or_else(|| Err("no state".into())).unwrap_or(true);
            let e2 = state::with_state(|s| s.engine_muted(id)).flatten();
            let m3 = state::with_state(|s| s.toggle_mute(id)).unwrap_or_else(|| Err("no state".into())).unwrap_or(false);
            let e3 = state::with_state(|s| s.engine_muted(id)).flatten();
            log_line(&format!("REVIEW_MUTE={} on_state={} on_engine={:?} on_ui={} off_state={} off_engine={:?} re_on_engine={:?}", b(m1 && e1 == Some(true) && sm1 && !m2 && e2 == Some(false) && m3 && e3 == Some(true)), m1, e1, sm1, m2, e2, e3));

            let _ = state::with_state(|s| s.activate_tab(id));
            let r = state::with_state(|s| s.find_start("needle", false)).unwrap_or_else(|| Err("no state".into()));
            log_line(&format!("REVIEW_FIND_INSENSITIVE_CMD={:?}", r));
        });

        std::thread::sleep(Duration::from_millis(900));
        let a3 = a.clone();
        on_main(&app, move || {
            let _ = &a3;
            let lf = state::with_state(|s| s.last_find()).flatten();
            let ok = matches!(lf, Some((_, _, total)) if total == 5);
            log_line(&format!("REVIEW_FIND_INSENSITIVE={} last={:?}", b(ok), lf));
            let r = state::with_state(|s| s.find_next()).unwrap_or_else(|| Err("no state".into()));
            log_line(&format!("REVIEW_FIND_NEXT_CMD={:?}", r));
        });

        std::thread::sleep(Duration::from_millis(650));
        on_main(&app, move || {
            let lf = state::with_state(|s| s.last_find()).flatten();
            log_line(&format!("REVIEW_FIND_NEXT_RESULT last={:?}", lf));
            let r = state::with_state(|s| s.find_prev()).unwrap_or_else(|| Err("no state".into()));
            log_line(&format!("REVIEW_FIND_PREV_CMD={:?}", r));
        });

        std::thread::sleep(Duration::from_millis(650));
        on_main(&app, move || {
            let lf = state::with_state(|s| s.last_find()).flatten();
            log_line(&format!("REVIEW_FIND_PREV_RESULT last={:?}", lf));
        });

        // Probe wrap-around behavior of WebView2's native FindNext at the last match.
        for i in 0..5 {
            on_main(&app, move || {
                let r = state::with_state(|s| s.find_next()).unwrap_or_else(|| Err("no state".into()));
                log_line(&format!("REVIEW_FIND_WRAP_CMD idx={} result={:?}", i, r));
            });
            std::thread::sleep(Duration::from_millis(700));
            on_main(&app, move || {
                let lf = state::with_state(|s| s.last_find()).flatten();
                log_line(&format!("REVIEW_FIND_WRAP_RESULT idx={} last={:?}", i, lf));
            });
            std::thread::sleep(Duration::from_millis(320));
        }

        on_main(&app, move || {
            let r = state::with_state(|s| s.find_start("needle", true)).unwrap_or_else(|| Err("no state".into()));
            log_line(&format!("REVIEW_FIND_CASE_CMD={:?}", r));
        });

        std::thread::sleep(Duration::from_millis(900));
        on_main(&app, move || {
            let lf = state::with_state(|s| s.last_find()).flatten();
            let ok = matches!(lf, Some((_, _, total)) if total == 3);
            log_line(&format!("REVIEW_FIND_CASE={} last={:?}", b(ok), lf));
            let r = state::with_state(|s| s.find_stop()).unwrap_or_else(|| Err("no state".into()));
            log_line(&format!("REVIEW_FIND_STOP_CMD={:?}", r));
        });

        std::thread::sleep(Duration::from_millis(550));
        let priv_url = private_url.clone();
        on_main(&app, move || {
            let lf = state::with_state(|s| s.last_find()).flatten();
            let ok = matches!(lf, Some((_, a, total)) if a == -1 && total == 0);
            log_line(&format!("REVIEW_FIND_STOP={} last={:?}", b(ok), lf));
            let idp = state::with_state(|s| s.create_private_tab(false)).unwrap_or_else(|| Err("no state".into())).unwrap_or(0);
            let oc = state::with_state(|s| s.omnibox_commit(&priv_url)).unwrap_or_else(|| Err("no state".into()));
            log_line(&format!("REVIEW_PRIVATE_CREATE id={} commit_ok={}", idp, oc.is_ok()));
        });

        std::thread::sleep(Duration::from_millis(5200));
        on_main(&app, move || {
            let sn = state::snapshot();
            let pt = sn.tabs.iter().find(|t| t.private_).cloned();
            let p_ok = pt.as_ref().map(|t| t.kind == "web" && t.private_ && t.url.starts_with("file://") && !t.loading).unwrap_or(false);
            let priv_dir = state::with_state(|s| s.private_udf()).flatten();
            let def_dir = state::with_state(|s| s.default_udf()).unwrap_or_default();
            let dir_ok = priv_dir.as_ref().map(|p| {
                let pb = PathBuf::from(p);
                pb.exists() && p.contains("Private-session") && *p != def_dir && !def_dir.is_empty()
            }).unwrap_or(false);
            let rows = state::with_state(|s| s.store.session_load(1).unwrap_or_default()).unwrap_or_default();
            let nonprivate = sn.tabs.iter().filter(|t| !t.private_).count();
            let session_ok = rows.len() == nonprivate;
            let tabdesc = pt.as_ref().map(|t| format!("kind={} private={} url={} loading={}", t.kind, t.private_, t.url, t.loading)).unwrap_or_default();
            log_line(&format!("REVIEW_PRIVATE_UDF={} tab_ok={} dir_ok={} tab={} private={:?} default={:?} rows={} nonprivate={}", b(p_ok && dir_ok && session_ok), p_ok, dir_ok, tabdesc, priv_dir, def_dir, rows.len(), nonprivate));
            let hist = state::with_state(|s| s.store.history_list(1000).unwrap_or_default()).unwrap_or_default();
            let hist_leak = hist.iter().any(|h| h.url.contains("private-review-target"));
            let ac = state::with_state(|s| serde_json::to_string(&s.omnibox_query("private-review-target")).unwrap_or_default()).unwrap_or_default();
            let ac_leak = ac.contains("private-review-target");
            log_line(&format!("REVIEW_PRIVATE_HISTORY={} hist_leak={} ac_leak={}", b(!hist_leak && !ac_leak), hist_leak, ac_leak));
        });

        // Now visit the same URL in a normal tab: only that visit may enter normal history.
        let normal_slot = Arc::new(AtomicU64::new(0)); let ns2 = normal_slot.clone(); let purl = private_url.clone();
        on_main(&app, move || {
            let nid = state::with_state(|s| s.create_tab(Some(purl), false)).unwrap_or_else(|| Err("no state".into())).unwrap_or(0);
            ns2.store(nid, Ordering::Relaxed);
            log_line(&format!("REVIEW_PRIVATE_NORMAL_CREATE id={}", nid));
        });
        let _ = wait_tab_loaded(&app, normal_slot.load(Ordering::Relaxed));
        let nid_val = normal_slot.load(Ordering::Relaxed);
        on_main(&app, move || {
            let hist = state::with_state(|s| s.store.history_list(1000).unwrap_or_default()).unwrap_or_default();
            let has = hist.iter().any(|h| h.url.contains("private-review-target"));
            let ac = state::with_state(|s| serde_json::to_string(&s.omnibox_query("private-review-target")).unwrap_or_default()).unwrap_or_default();
            log_line(&format!("REVIEW_PRIVATE_HISTORY_AFTER_NORMAL={} has={} ac={}", b(has && ac.contains("private-review-target")), has, ac.contains("private-review-target")));
            let closed = state::with_state(|s| s.close_tab(nid_val)).unwrap_or_else(|| Err("no state".into()));
            log_line(&format!("REVIEW_PRIVATE_NORMAL_CLOSE ok={}", closed.is_ok()));
        });

        std::thread::sleep(Duration::from_millis(450));
        on_main(&app, move || {
            let reg = state::snapshot().tabs.iter().find(|t| !t.private_ && t.kind == "web" && t.url.starts_with("file://")).map(|t| t.id).unwrap_or(0);
            let did = state::with_state(|s| s.duplicate_tab(reg)).unwrap_or_else(|| Err("no state".into())).unwrap_or(0);
            log_line(&format!("REVIEW_DUP_CREATE reg={} dup={}", reg, did));
        });

        std::thread::sleep(Duration::from_millis(1900));
        on_main(&app, move || {
            let sn = state::snapshot();
            let dup = sn.tabs.iter().find(|t| t.id == sn.active.unwrap_or(0)).cloned();
            let did = sn.active.unwrap_or(0);
            let em = state::with_state(|s| s.engine_muted(did)).flatten();
            let ez = state::with_state(|s| s.engine_zoom(did)).flatten().unwrap_or(0.0);
            let ok = dup.as_ref().map(|t| t.muted && (t.zoom - 1.5).abs() < 0.01 && !t.pinned).unwrap_or(false) && em == Some(true) && (ez - 1.5).abs() < 0.01;
            log_line(&format!("REVIEW_DUP_INHERIT={} state_muted={:?} state_zoom={:?} engine_muted={:?} engine_zoom={:.3}", b(ok), dup.as_ref().map(|t| t.muted), dup.as_ref().map(|t| t.zoom), em, ez));
            let closed = state::with_state(|s| s.close_tab(did)).unwrap_or_else(|| Err("no state".into()));
            let rid = state::with_state(|s| s.reopen_closed_tab()).flatten().unwrap_or(0);
            log_line(&format!("REVIEW_REOPEN_CREATE closed={} reopen={}", closed.is_ok(), rid));
        });

        std::thread::sleep(Duration::from_millis(1900));
        on_main(&app, move || {
            let sn = state::snapshot();
            let rid = sn.active.unwrap_or(0);
            let rt = sn.tabs.iter().find(|t| t.id == rid).cloned();
            let em = state::with_state(|s| s.engine_muted(rid)).flatten();
            let ez = state::with_state(|s| s.engine_zoom(rid)).flatten().unwrap_or(0.0);
            let ok = rt.as_ref().map(|t| t.muted && (t.zoom - 1.5).abs() < 0.01 && !t.pinned && t.kind == "web").unwrap_or(false) && em == Some(true) && (ez - 1.5).abs() < 0.01;
            log_line(&format!("REVIEW_REOPEN_INHERIT={} state_muted={:?} state_zoom={:?} engine_muted={:?} engine_zoom={:.3}", b(ok), rt.as_ref().map(|t| t.muted), rt.as_ref().map(|t| t.zoom), em, ez));

            let reg = sn.tabs.iter().find(|t| !t.private_ && t.kind == "web" && t.url.starts_with("file://")).map(|t| t.id).unwrap_or(0);
            let z = state::with_state(|s| s.set_zoom(reg, 1.35)).unwrap_or_else(|| Err("no state".into())).unwrap_or(0.0);
            let pin = state::with_state(|s| s.set_pinned(reg, true)).unwrap_or_else(|| Err("no state".into()));
            let sn2 = state::snapshot();
            let rows = state::with_state(|s| s.store.session_load(1).unwrap_or_default()).unwrap_or_default();
            let nonprivate = sn2.tabs.iter().filter(|t| !t.private_).count();
            let row_ok = rows.iter().any(|r| r.url.starts_with("file://") && r.pinned && r.muted && (r.zoom - 1.35).abs() < 0.01);
            let sv = state::with_state(|s| s.store.schema_version().unwrap_or(0)).unwrap_or(0);
            log_line(&format!("REVIEW_SESSION={} zoom={} pin_ok={} row_ok={} rows={} nonprivate={} schema={}", b(row_ok && rows.len() == nonprivate && sv == 2), z, pin.is_ok(), row_ok, rows.len(), nonprivate, sv));

            // Category-granular clear probes (same default profile):
            // cache-only must keep cookies; cookies-only must remove them; both must be != ALL_PROFILE.
            let cid = sn.active.unwrap_or(0);
            let add1 = state::with_state_extracted(|s| s.add_probe_cookie(cid, "ehone_probe", "1", "example.com", "/")).map(|r| r.is_ok()).unwrap_or(false);
            let c1 = state::with_state_extracted(|s| s.probe_cookie_count(cid, "https://example.com/")).unwrap_or_else(|| Err("no state".into())).unwrap_or(0);
            let cache_ok = state::with_state_extracted(|s| s.clear_browsing_data(false, false, true, false)).map(|r| r.is_ok()).unwrap_or(false);
            let c2 = state::with_state_extracted(|s| s.probe_cookie_count(cid, "https://example.com/")).unwrap_or_else(|| Err("no state".into())).unwrap_or(0);
            log_line(&format!("REVIEW_CLEAR_CACHE_ONLY={} add={} before={} after={}", b(add1 && c1 >= 1 && cache_ok && c2 == c1), add1, c1, c2));
            let cookie_ok = state::with_state_extracted(|s| s.clear_browsing_data(false, false, false, true)).map(|r| r.is_ok()).unwrap_or(false);
            let c3 = state::with_state_extracted(|s| s.probe_cookie_count(cid, "https://example.com/")).unwrap_or_else(|| Err("no state".into())).unwrap_or(1);
            log_line(&format!("REVIEW_CLEAR_COOKIES_ONLY={} cmd={} after={}", b(cookie_ok && c3 == 0), cookie_ok, c3));
            let add2 = state::with_state_extracted(|s| s.add_probe_cookie(cid, "ehone_probe", "2", "example.com", "/")).map(|r| r.is_ok()).unwrap_or(false);
            let both_ok = state::with_state_extracted(|s| s.clear_browsing_data(false, false, true, true)).map(|r| r.is_ok()).unwrap_or(false);
            let c4 = state::with_state_extracted(|s| s.probe_cookie_count(cid, "https://example.com/")).unwrap_or_else(|| Err("no state".into())).unwrap_or(1);
            log_line(&format!("REVIEW_CLEAR_BOTH={} add={} cmd={} after={}", b(add2 && both_ok && c4 == 0), add2, both_ok, c4));
            let add3 = state::with_state_extracted(|s| s.add_probe_cookie(cid, "ehone_probe", "3", "example.com", "/")).map(|r| r.is_ok()).unwrap_or(false);
            let hist_only = state::with_state_extracted(|s| s.clear_browsing_data(true, true, false, false)).map(|r| r.is_ok()).unwrap_or(false);
            let c5 = state::with_state_extracted(|s| s.probe_cookie_count(cid, "https://example.com/")).unwrap_or_else(|| Err("no state".into())).unwrap_or(0);
            log_line(&format!("REVIEW_CLEAR_HISTORY_DOWNLOADS_ONLY={} add={} cmd={} cookie_after={}", b(add3 && hist_only && c5 >= 1), add3, hist_only, c5));
            log_line("REVIEW_AUTOTEST_DONE");
        });
    });
}
