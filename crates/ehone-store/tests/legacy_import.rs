use ehone_store::Store;
use std::path::PathBuf;

fn fixture_dir() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/legacy") }

#[test]
fn legacy_import_counts_and_readonly() {
    let dir = fixture_dir();
    let before: Vec<(String, u64)> = ["bookmarks.json","history.json","downloads_history.json","settings.json","session.json"].iter().map(|n| (n.to_string(), std::fs::metadata(dir.join(n)).unwrap().len())).collect();
    let s = Store::open_in_memory().unwrap();
    let r = s.import_legacy_dir(&dir).unwrap();
    assert_eq!(r.bookmarks, 2);
    assert_eq!(r.history, 2);
    assert_eq!(r.downloads, 1);
    assert_eq!(r.settings, 3);
    assert_eq!(r.session_tabs, 2);
    assert!(r.skipped.iter().any(|x| x.contains("private")));
    assert_eq!(s.bookmark_count().unwrap(), 2);
    assert_eq!(s.history_list(10).unwrap().len(), 2);
    assert_eq!(s.downloads_list().unwrap()[0].state, "completed");
    assert_eq!(s.meta_get("import_v2").unwrap().as_deref(), Some("1"));
    let after: Vec<(String, u64)> = ["bookmarks.json","history.json","downloads_history.json","settings.json","session.json"].iter().map(|n| (n.to_string(), std::fs::metadata(dir.join(n)).unwrap().len())).collect();
    assert_eq!(before, after);
    let st = s.session_load(1).unwrap();
    assert_eq!(st.len(), 2);
}


fn tmp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("ehone-store-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d
}

#[test]
fn legacy_import_corrupt_file_is_reported() {
    let d = tmp_dir("corrupt");
    std::fs::write(d.join("bookmarks.json"), "[{\"title\":\"A\",\"url\":\"https://a.test\"}]").unwrap();
    std::fs::write(d.join("history.json"), "{ not json !!!").unwrap();
    let s = Store::open_in_memory().unwrap();
    let r = s.import_legacy_dir(&d).unwrap();
    assert!(r.errors.iter().any(|e| e.contains("history.json")));
    assert_eq!(r.bookmarks, 1);
    assert_eq!(s.meta_get("import_v2").unwrap().as_deref(), Some("partial"));
}

#[test]
fn legacy_import_write_error_rolls_back_and_retry_ok() {
    let d = tmp_dir("rollback");
    std::fs::write(d.join("bookmarks.json"), "[{\"title\":\"A\",\"url\":\"https://a.test\"},{\"title\":\"B\",\"url\":\"https://b.test\"}]").unwrap();
    let s = Store::open_in_memory().unwrap();
    s.conn.execute_batch("PRAGMA query_only=ON").unwrap();
    assert!(s.import_legacy_dir(&d).is_err());
    assert_eq!(s.bookmark_count().unwrap(), 0);
    assert!(s.meta_get("import_v2").unwrap().is_none());
    s.conn.execute_batch("PRAGMA query_only=OFF").unwrap();
    let r = s.import_legacy_dir(&d).unwrap();
    assert_eq!(r.bookmarks, 2);
    let r2 = s.import_legacy_dir(&d).unwrap();
    assert_eq!(r2.bookmarks, 2);
    assert_eq!(s.bookmark_count().unwrap(), 2);
}

#[test]
fn legacy_session_active_after_private_filter() {
    let cases = [
        (r#"{"tabs":[{"url":"https://priv.test","private":true},{"url":"https://a.test"}],"active":1}"#, Some(0)),
        (r#"{"tabs":[{"url":"https://priv.test","private":true},{"url":"https://a.test"}],"active":0}"#, Some(0)),
        (r#"{"tabs":[{"url":"https://a.test"},{"url":"https://b.test"}]}"#, Some(0)),
        (r#"{"tabs":[{"url":"https://priv.test","private":true}],"active":0}"#, None),
    ];
    for (i, (json, exp)) in cases.iter().enumerate() {
        let d = tmp_dir(&format!("active{i}"));
        std::fs::write(d.join("session.json"), json).unwrap();
        let s = Store::open_in_memory().unwrap();
        s.import_legacy_dir(&d).unwrap();
        let rows = s.session_load(1).unwrap();
        let act: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.active).map(|(j, _)| j).collect();
        match exp { Some(e) => assert_eq!(act, vec![*e]), None => assert!(act.is_empty()) }
    }
}

#[test]
fn legacy_partial_import_keeps_session_and_reports_error() {
    let d = tmp_dir("partial_session");
    std::fs::write(d.join("session.json"), r#"{"tabs":[{"url":"https://legacy-a.test"},{"url":"https://legacy-b.test"}],"active":1}"#).unwrap();
    std::fs::write(d.join("history.json"), "{ not json !!!").unwrap();
    let s = Store::open_in_memory().unwrap();
    let r = s.import_legacy_dir(&d).unwrap();
    assert!(r.errors.iter().any(|e| e.contains("history.json")));
    assert!(r.session_imported, "session.json parsed+written must be reported even when another file is corrupt");
    assert_eq!(r.session_tabs, 2);
    let rows = s.session_load(1).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows[1].active);
    assert_eq!(s.meta_get("import_v2").unwrap().as_deref(), Some("partial"));
}

#[test]
fn legacy_bookmark_row_failure_is_reported_partial() {
    let d = tmp_dir("bmfail");
    std::fs::write(d.join("bookmarks.json"), r#"[{"title":"Good","url":"https://good.test"},{"title":"Bad","url":"https://bad.test"}]"#).unwrap();
    let s = Store::open_in_memory().unwrap();
    s.conn.execute_batch("CREATE TRIGGER fail_bad BEFORE INSERT ON bookmarks WHEN NEW.url='https://bad.test' BEGIN SELECT RAISE(ABORT,'injected bookmark write failure'); END;").unwrap();
    let r = s.import_legacy_dir(&d).unwrap();
    assert_eq!(r.bookmarks, 1);
    assert!(r.errors.iter().any(|e| e.contains("bookmarks[1]") && e.contains("bad.test")), "errors={:?}", r.errors);
    assert_eq!(s.meta_get("import_v2").unwrap().as_deref(), Some("partial"));
    assert_eq!(s.bookmark_count().unwrap(), 1);
    s.conn.execute_batch("DROP TRIGGER fail_bad;").unwrap();
    let r2 = s.import_legacy_dir(&d).unwrap();
    assert_eq!(r2.bookmarks, 2);
    assert_eq!(s.bookmark_count().unwrap(), 2);
}