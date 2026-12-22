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
