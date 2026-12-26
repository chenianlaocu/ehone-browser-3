//! ehone-store — SQLite data layer for Ehone Browser 3.0 (S2).
//! Schema follows TAURI2_WEBVIEW2_REWRITE_GUIDE.md §5.2 (baseline, PRAGMA user_version).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub const SCHEMA_VERSION: i64 = 3;
pub const HISTORY_CAP: i64 = 1000;
pub const DOWNLOADS_CAP: i64 = 500;

const SCHEMA_V1: &str = r#"
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS bookmarks(
  id INTEGER PRIMARY KEY, title TEXT NOT NULL, url TEXT NOT NULL UNIQUE,
  folder TEXT NOT NULL DEFAULT '', sort_order INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS bookmarks_folder_idx ON bookmarks(folder, sort_order);
CREATE TABLE IF NOT EXISTS history(
  id INTEGER PRIMARY KEY, url TEXT NOT NULL UNIQUE,
  title TEXT NOT NULL, visit_count INTEGER NOT NULL DEFAULT 1,
  last_visit_at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS history_last_visit_idx ON history(last_visit_at DESC);
CREATE TABLE IF NOT EXISTS history_visits(
  id INTEGER PRIMARY KEY, history_id INTEGER NOT NULL REFERENCES history(id) ON DELETE CASCADE,
  visited_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS downloads(
  id TEXT PRIMARY KEY, title TEXT NOT NULL, url TEXT NOT NULL, path TEXT NOT NULL,
  managed_root TEXT NOT NULL DEFAULT '', timestamp INTEGER NOT NULL,
  received INTEGER NOT NULL DEFAULT 0, total INTEGER NOT NULL DEFAULT 0,
  state TEXT NOT NULL, completed_at INTEGER, error TEXT);
CREATE INDEX IF NOT EXISTS downloads_ts_idx ON downloads(timestamp DESC);
CREATE TABLE IF NOT EXISTS site_permissions(
  origin TEXT NOT NULL, feature TEXT NOT NULL, decision TEXT NOT NULL CHECK(decision IN ('allow','deny')),
  updated_at INTEGER NOT NULL, PRIMARY KEY(origin, feature));
CREATE TABLE IF NOT EXISTS sessions(
  window_id INTEGER NOT NULL, tab_index INTEGER NOT NULL, url TEXT NOT NULL DEFAULT '',
  virtual_url TEXT NOT NULL DEFAULT '', active INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(window_id, tab_index));
"#;

/// v2: session tabs persist pinned / muted / zoom (legacy rows get safe defaults).
const MIGRATION_V2: &str = r#"
ALTER TABLE sessions ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN muted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN zoom REAL NOT NULL DEFAULT 1.05;
"#;

const MIGRATION_V3: &str = r#"
CREATE TABLE IF NOT EXISTS tab_groups(tab_index INTEGER PRIMARY KEY, name TEXT NOT NULL, color TEXT NOT NULL DEFAULT '#1565c0');
"#;

pub struct Store {
    pub conn: Connection,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub folder: String,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub visit_count: i64,
    pub last_visit_at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DownloadRow {
    pub id: String,
    pub title: String,
    pub url: String,
    pub path: String,
    pub managed_root: String,
    pub timestamp: i64,
    pub received: i64,
    pub total: i64,
    pub state: String,
    pub completed_at: Option<i64>,
    pub error: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SitePermissionRow {
    pub origin: String,
    pub feature: String,
    pub decision: String,
    pub updated_at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionTab {
    pub url: String,
    pub virtual_url: String,
    pub active: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
}
fn default_zoom() -> f64 { 1.05 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionRow {
    pub tab_index: i64,
    pub url: String,
    pub virtual_url: String,
    pub active: bool,
    pub pinned: bool,
    pub muted: bool,
    pub zoom: f64,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(p) = path.parent() { std::fs::create_dir_all(p)?; }
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut s = Store { conn };
        s.migrate()?;
        Ok(s)
    }

    pub fn open_in_memory() -> Result<Store> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let mut s = Store { conn };
        s.migrate()?;
        Ok(s)
    }

    fn migrate(&mut self) -> Result<()> {
        let mut v: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if v > SCHEMA_VERSION {
            return Err(format!("db schema {v} newer than supported {SCHEMA_VERSION}").into());
        }
        if v == 0 {
            let tx = self.conn.transaction()?;
            tx.execute_batch(SCHEMA_V1)?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
            v = 1;
        }
        if v == 1 {
            // Transactional, idempotent v1→v2: a crash after some ALTERs leaves user_version=1 and
            // the next open adds only columns that are still missing (no duplicate-column retry).
            let tx = self.conn.transaction()?;
            for (col, ddl) in [
                ("pinned", "ALTER TABLE sessions ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0"),
                ("muted", "ALTER TABLE sessions ADD COLUMN muted INTEGER NOT NULL DEFAULT 0"),
                ("zoom", "ALTER TABLE sessions ADD COLUMN zoom REAL NOT NULL DEFAULT 1.05"),
            ] {
                let has: i64 = tx.query_row(
                    &format!("SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='{col}'"),
                    [], |r| r.get(0),
                )?;
                if has == 0 { tx.execute_batch(ddl)?; }
            }
            tx.pragma_update(None, "user_version", 2)?;
            tx.commit()?;
            v = 2;
        }
        if v == 2 {
            let tx = self.conn.transaction()?;
            tx.execute_batch(MIGRATION_V3)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            tx.commit()?;
            v = SCHEMA_VERSION;
        }
        if v != SCHEMA_VERSION {
            return Err(format!("db schema {v} migration incomplete (expected {SCHEMA_VERSION})").into());
        }
        self.meta_set("schema_version", &SCHEMA_VERSION.to_string())?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    pub fn meta_get(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0)).optional()?)
    }
    pub fn meta_set(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute("INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])?;
        Ok(())
    }

    // ---------- settings key/value ----------
    pub fn settings_all(&self) -> Result<Vec<(String, String)>> {
        let mut st = self.conn.prepare("SELECT key,value FROM settings ORDER BY key")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub fn settings_get_json_value(&self, key: &str) -> Result<Option<serde_json::Value>> {
        let v: Option<String> = self.conn.query_row("SELECT value FROM settings WHERE key=?1", params![key], |r| r.get(0)).optional()?;
        Ok(v.map(|s| serde_json::from_str(&s).unwrap_or(serde_json::Value::String(s))))
    }
    pub fn settings_put_json(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        self.conn.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value.to_string()])?;
        Ok(())
    }

    pub fn settings_replace_all(&self, obj: &serde_json::Map<String, serde_json::Value>) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM settings", [])?;
        for (k, v) in obj {
            tx.execute("INSERT INTO settings(key,value) VALUES(?1,?2)", params![k, v.to_string()])?;
        }
        tx.commit()?;
        Ok(())
    }

    // ---------- bookmarks ----------
    pub fn bookmarks_list(&self) -> Result<Vec<Bookmark>> {
        let mut st = self.conn.prepare("SELECT id,title,url,folder,sort_order,created_at,updated_at FROM bookmarks ORDER BY folder, sort_order, id")?;
        let rows = st.query_map([], |r| Ok(Bookmark { id:r.get(0)?, title:r.get(1)?, url:r.get(2)?, folder:r.get(3)?, sort_order:r.get(4)?, created_at:r.get(5)?, updated_at:r.get(6)? }))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub fn bookmark_add(&self, title: &str, url: &str, folder: &str, ts: i64) -> Result<i64> {
        let t = if title.trim().is_empty() { url } else { title.trim() };
        self.conn.execute(
            "INSERT INTO bookmarks(title,url,folder,sort_order,created_at,updated_at) VALUES(?1,?2,?3,0,?4,?4)
             ON CONFLICT(url) DO UPDATE SET title=excluded.title, folder=excluded.folder, updated_at=excluded.updated_at",
            params![t, url, folder, ts],
        )?;
        let id: i64 = self.conn.query_row("SELECT id FROM bookmarks WHERE url=?1", params![url], |r| r.get(0))?;
        Ok(id)
    }
    pub fn bookmark_delete(&self, id: i64) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM bookmarks WHERE id=?1", params![id])?)
    }
    pub fn bookmark_set_sort_order(&self, ids: &[i64]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for (i, id) in ids.iter().enumerate() { tx.execute("UPDATE bookmarks SET sort_order=?1 WHERE id=?2", params![i as i64, id])?; }
        tx.commit()?; Ok(())
    }
    pub fn bookmark_update(&self, id: i64, title: &str, url: &str, folder: &str, ts: i64) -> Result<usize> {
        let url = url.trim();
        if url.is_empty() { return Err("bookmark url is empty".into()); }
        let t = if title.trim().is_empty() { url } else { title.trim() };
        Ok(self.conn.execute("UPDATE bookmarks SET title=?1, url=?2, folder=?3, updated_at=?4 WHERE id=?5", params![t, url, folder.trim(), ts, id])?)
    }
    pub fn bookmark_count(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COUNT(*) FROM bookmarks", [], |r| r.get(0))?)
    }

    // ---------- history ----------
    pub fn history_record(&self, title: &str, url: &str, ts: i64) -> Result<i64> {
        if url.trim().is_empty() { return Ok(0); }
        let t = if title.trim().is_empty() { url } else { title.trim() };
        self.conn.execute(
            "INSERT INTO history(url,title,visit_count,last_visit_at) VALUES(?1,?2,1,?3)
             ON CONFLICT(url) DO UPDATE SET title=excluded.title, visit_count=visit_count+1, last_visit_at=excluded.last_visit_at",
            params![url, t, ts],
        )?;
        let id: i64 = self.conn.query_row("SELECT id FROM history WHERE url=?1", params![url], |r| r.get(0))?;
        self.conn.execute("INSERT INTO history_visits(history_id,visited_at) VALUES(?1,?2)", params![id, ts])?;
        self.conn.execute("DELETE FROM history WHERE id NOT IN (SELECT id FROM history ORDER BY last_visit_at DESC, id DESC LIMIT ?1)", params![HISTORY_CAP])?;
        Ok(id)
    }
    pub fn history_list(&self, limit: i64) -> Result<Vec<HistoryEntry>> {
        let mut st = self.conn.prepare("SELECT id,url,title,visit_count,last_visit_at FROM history ORDER BY last_visit_at DESC, id DESC LIMIT ?1")?;
        let rows = st.query_map(params![limit], |r| Ok(HistoryEntry { id:r.get(0)?, url:r.get(1)?, title:r.get(2)?, visit_count:r.get(3)?, last_visit_at:r.get(4)? }))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub fn history_delete(&self, id: i64) -> Result<usize> { Ok(self.conn.execute("DELETE FROM history WHERE id=?1", params![id])?) }
    pub fn history_delete_url(&self, url: &str) -> Result<usize> { Ok(self.conn.execute("DELETE FROM history WHERE url=?1", params![url])?) }
    pub fn history_clear(&self) -> Result<usize> { Ok(self.conn.execute("DELETE FROM history", [])?) }

    // ---------- tab groups (v3) ----------
    pub fn tab_groups_list(&self) -> Result<Vec<(i64, String, String)>> {
        let mut st = self.conn.prepare("SELECT tab_index,name,color FROM tab_groups ORDER BY tab_index")?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub fn tab_groups_replace(&self, groups: &[(i64, String, String)]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM tab_groups", [])?;
        for (i, name, color) in groups {
            tx.execute("INSERT INTO tab_groups(tab_index,name,color) VALUES(?1,?2,?3)", params![i, name, color])?;
        }
        tx.commit()?;
        Ok(())
    }

    // ---------- site permissions ----------
    pub fn site_permissions_list(&self) -> Result<Vec<SitePermissionRow>> {
        let mut st = self.conn.prepare("SELECT origin,feature,decision,updated_at FROM site_permissions ORDER BY updated_at DESC, origin, feature")?;
        let rows = st.query_map([], |r| Ok(SitePermissionRow { origin:r.get(0)?, feature:r.get(1)?, decision:r.get(2)?, updated_at:r.get(3)? }))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
    pub fn site_permission_set(&self, origin: &str, feature: &str, decision: &str, ts: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO site_permissions(origin,feature,decision,updated_at) VALUES(?1,?2,?3,?4) ON CONFLICT(origin,feature) DO UPDATE SET decision=excluded.decision, updated_at=excluded.updated_at",
            params![origin, feature, decision, ts],
        )?;
        Ok(())
    }
    pub fn site_permission_delete(&self, origin: &str, feature: &str) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM site_permissions WHERE origin=?1 AND feature=?2", params![origin, feature])?)
    }
    pub fn site_permissions_clear_origin(&self, origin: &str) -> Result<usize> {
        Ok(self.conn.execute("DELETE FROM site_permissions WHERE origin=?1", params![origin])?)
    }

    // ---------- downloads ----------
    pub fn downloads_clear(&self) -> Result<usize> { Ok(self.conn.execute("DELETE FROM downloads", [])?) }
    pub fn downloads_list(&self) -> Result<Vec<DownloadRow>> {
        let mut st = self.conn.prepare("SELECT id,title,url,path,managed_root,timestamp,received,total,state,completed_at,error FROM downloads ORDER BY timestamp DESC")?;
        let rows = st.query_map([], |r| Ok(DownloadRow { id:r.get(0)?, title:r.get(1)?, url:r.get(2)?, path:r.get(3)?, managed_root:r.get(4)?, timestamp:r.get(5)?, received:r.get(6)?, total:r.get(7)?, state:r.get(8)?, completed_at:r.get(9)?, error:r.get(10)? }))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub fn download_add(&self, d: &DownloadRow) -> Result<()> {
        self.conn.execute("INSERT INTO downloads(id,title,url,path,managed_root,timestamp,received,total,state,completed_at,error) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11) ON CONFLICT(id) DO UPDATE SET state=excluded.state, received=excluded.received, total=excluded.total, completed_at=excluded.completed_at, error=excluded.error",
            params![d.id,d.title,d.url,d.path,d.managed_root,d.timestamp,d.received,d.total,d.state,d.completed_at,d.error])?;
        Ok(())
    }

    // ---------- sessions ----------
    pub fn session_save(&self, window_id: i64, tabs: &[SessionTab]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM sessions WHERE window_id=?1", params![window_id])?;
        for (i, t) in tabs.iter().enumerate() {
            tx.execute("INSERT INTO sessions(window_id,tab_index,url,virtual_url,active,pinned,muted,zoom) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                params![window_id, i as i64, t.url, t.virtual_url, if t.active {1} else {0}, if t.pinned {1} else {0}, if t.muted {1} else {0}, t.zoom])?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn session_load(&self, window_id: i64) -> Result<Vec<SessionRow>> {
        let mut st = self.conn.prepare("SELECT tab_index,url,virtual_url,active,pinned,muted,zoom FROM sessions WHERE window_id=?1 ORDER BY tab_index")?;
        let rows = st.query_map(params![window_id], |r| Ok(SessionRow { tab_index:r.get(0)?, url:r.get(1)?, virtual_url:r.get(2)?, active:r.get(3)?, pinned:r.get::<_, i64>(4)? != 0, muted:r.get::<_, i64>(5)? != 0, zoom:r.get(6)? }))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    pub fn session_clear(&self, window_id: i64) -> Result<()> { self.conn.execute("DELETE FROM sessions WHERE window_id=?1", params![window_id])?; Ok(()) }
}


/// Legacy v2 JSON import (read-only; one transaction; report). Guide §5.6.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LegacyReport {
    pub bookmarks: usize,
    pub history: usize,
    pub downloads: usize,
    pub settings: usize,
    pub session_tabs: usize,
    pub session_imported: bool,
    pub skipped: Vec<String>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

fn map_legacy_state(s: &str) -> &'static str {
    match s.trim() {
        "完成" => "completed",
        "已取消" => "cancelled",
        "已暂停" => "paused",
        "中断" => "interrupted",
        _ => "interrupted",
    }
}

fn read_legacy_json(rep: &mut LegacyReport, dir: &Path, name: &str) -> Option<serde_json::Value> {
    match std::fs::read_to_string(dir.join(name)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => { rep.errors.push(format!("{name}: read error: {e}")); None }
        Ok(s) => match serde_json::from_str(&s) {
            Err(e) => { rep.errors.push(format!("{name}: json error: {e}")); None }
            Ok(v) => Some(v),
        },
    }
}
impl Store {
    pub fn import_legacy_dir(&self, dir: &Path) -> Result<LegacyReport> {
        let mut rep = LegacyReport::default();
        let tx = self.conn.unchecked_transaction()?;
        let bm = read_legacy_json(&mut rep, dir, "bookmarks.json");
        if let Some(v) = bm {
            let arr = if let Some(a) = v.as_array() { a.clone() } else { vec![v] };
            for (i, it) in arr.iter().enumerate() {
                let url = it.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                if url.is_empty() { rep.skipped.push("bookmark:missing_url".into()); continue; }
                let title = it.get("title").and_then(|x| x.as_str()).unwrap_or(&url);
                let folder = it.get("folder").and_then(|x| x.as_str()).unwrap_or("");
                let ts = it.get("created_at").and_then(|x| x.as_i64()).unwrap_or(0);
                match tx.execute("INSERT INTO bookmarks(title,url,folder,sort_order,created_at,updated_at) VALUES(?1,?2,?3,0,?4,?4) ON CONFLICT(url) DO UPDATE SET title=excluded.title, folder=excluded.folder, updated_at=excluded.updated_at", params![title,url,folder,ts]) {
                    Ok(_) => rep.bookmarks += 1,
                    Err(e) => rep.errors.push(format!("bookmarks[{i}] {url}: {e}")),
                }
            }
        }
        let hs = read_legacy_json(&mut rep, dir, "history.json"); if let Some(v) = hs { let arr = if let Some(a)=v.as_array(){a.clone()}else{vec![v]}; for it in arr { let url=it.get("url").and_then(|x|x.as_str()).unwrap_or("").trim().to_string(); if url.is_empty(){rep.skipped.push("history:missing_url".into());continue;} let title=it.get("title").and_then(|x|x.as_str()).unwrap_or(&url); let ts=it.get("timestamp").and_then(|x|x.as_i64()).unwrap_or(0); let vc=it.get("visit_count").and_then(|x|x.as_i64()).unwrap_or(1).max(1); tx.execute("INSERT INTO history(url,title,visit_count,last_visit_at) VALUES(?1,?2,?3,?4) ON CONFLICT(url) DO UPDATE SET title=excluded.title, visit_count=excluded.visit_count, last_visit_at=excluded.last_visit_at", params![url,title,vc,ts])?; let id:i64=tx.query_row("SELECT id FROM history WHERE url=?1", params![url], |r|r.get(0))?; tx.execute("INSERT INTO history_visits(history_id,visited_at) VALUES(?1,?2)", params![id,ts])?; rep.history+=1; } }
        let dl = read_legacy_json(&mut rep, dir, "downloads_history.json"); if let Some(v) = dl { let arr = if let Some(a)=v.as_array(){a.clone()}else{vec![v]}; for it in arr { let url=it.get("url").and_then(|x|x.as_str()).unwrap_or("").to_string(); let path=it.get("path").and_then(|x|x.as_str()).unwrap_or("").to_string(); if url.is_empty() && path.is_empty(){rep.skipped.push("download:empty".into());continue;} let id=it.get("id").and_then(|x|x.as_str()).map(|s|s.to_string()).unwrap_or_else(||format!("legacy-{}",rep.downloads)); let title=it.get("title").and_then(|x|x.as_str()).unwrap_or(&path).to_string(); let state=map_legacy_state(it.get("state").and_then(|x|x.as_str()).unwrap_or("")).to_string(); let d=DownloadRow{id,title,url,path,managed_root:it.get("managed_root").and_then(|x|x.as_str()).unwrap_or("").to_string(),timestamp:it.get("timestamp").and_then(|x|x.as_i64()).unwrap_or(0),received:it.get("received").and_then(|x|x.as_i64()).unwrap_or(0),total:it.get("total").and_then(|x|x.as_i64()).unwrap_or(0),state,completed_at:None,error:None}; tx.execute("INSERT INTO downloads(id,title,url,path,managed_root,timestamp,received,total,state,completed_at,error) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11) ON CONFLICT(id) DO UPDATE SET state=excluded.state", params![d.id,d.title,d.url,d.path,d.managed_root,d.timestamp,d.received,d.total,d.state,d.completed_at,d.error])?; rep.downloads+=1; } }
        let stv = read_legacy_json(&mut rep, dir, "settings.json"); if let Some(v)=stv { if let Some(obj)=v.as_object() { for (k,val) in obj { tx.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![k,val.to_string()])?; rep.settings+=1; } } }
        let sev = read_legacy_json(&mut rep, dir, "session.json");
        if let Some(v) = sev {
            let tabs = v.get("tabs").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let active_orig = v.get("active").and_then(|x| x.as_i64());
            let mut sts: Vec<SessionTab> = Vec::new();
            let mut active_new: Option<usize> = None;
            for (orig, t) in tabs.iter().enumerate() {
                if t.get("private").and_then(|x| x.as_bool()).unwrap_or(false) { rep.skipped.push("session:private".into()); continue; }
                if active_orig == Some(orig as i64) { active_new = Some(sts.len()); }
                sts.push(SessionTab { url: t.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string(), virtual_url: t.get("virtual_url").and_then(|x| x.as_str()).unwrap_or("").to_string(), active: false, pinned: t.get("pinned").and_then(|x| x.as_bool()).unwrap_or(false), muted: t.get("muted").and_then(|x| x.as_bool()).unwrap_or(false), zoom: t.get("zoom").and_then(|x| x.as_f64()).unwrap_or(1.05) });
            }
            if active_new.is_none() && !sts.is_empty() { active_new = Some(0); }
            if let Some(i) = active_new { sts[i].active = true; }
            tx.execute("DELETE FROM sessions WHERE window_id=1", []).ok();
            for (i, t) in sts.iter().enumerate() {
                tx.execute("INSERT INTO sessions(window_id,tab_index,url,virtual_url,active,pinned,muted,zoom) VALUES(1,?1,?2,?3,?4,?5,?6,?7)", params![i as i64, t.url, t.virtual_url, if t.active { 1 } else { 0 }, if t.pinned { 1 } else { 0 }, if t.muted { 1 } else { 0 }, t.zoom])?;
            }
            rep.session_tabs = sts.len();
            rep.session_imported = true;
        }
        let status = if rep.errors.is_empty() { "1" } else { "partial" };
        tx.execute("INSERT INTO meta(key,value) VALUES('import_v2',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![status])?;
        tx.execute("INSERT INTO meta(key,value) VALUES('import_v2_report',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![serde_json::to_string(&rep)?])?;
        tx.commit()?;
        Ok(rep)
    }

}

pub fn default_history_cap() -> i64 { HISTORY_CAP }
pub fn now_unix() -> i64 { now() }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_v2_creates_all_tables() {
        let s = Store::open_in_memory().unwrap();
        assert_eq!(s.schema_version().unwrap(), 3);
        let mut st = s.conn.prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name").unwrap();
        let names: Vec<String> = st.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        for t in ["meta","settings","bookmarks","history","history_visits","downloads","site_permissions","sessions","tab_groups"] {
            assert!(names.iter().any(|n| n == t), "missing {t}");
        }
    }

    #[test]
    fn bookmark_add_upsert_and_delete() {
        let s = Store::open_in_memory().unwrap();
        let id = s.bookmark_add("Example", "https://example.com", "inbox", 100).unwrap();
        assert_eq!(s.bookmark_count().unwrap(), 1);
        s.bookmark_add("Example 2", "https://example.com", "work", 200).unwrap();
        let b = s.bookmarks_list().unwrap();
        assert_eq!(b.len(), 1); assert_eq!(b[0].title, "Example 2"); assert_eq!(b[0].folder, "work");
        assert_eq!(s.bookmark_update(id, "Changed", "https://example.com/new", "archive", 300).unwrap(), 1);
        let b = s.bookmarks_list().unwrap();
        assert_eq!(b[0].title, "Changed"); assert_eq!(b[0].folder, "archive"); assert_eq!(b[0].updated_at, 300);
        assert_eq!(s.bookmark_delete(id).unwrap(), 1);
        assert_eq!(s.bookmark_count().unwrap(), 0);
    }

    #[test]
    fn site_permissions_roundtrip_and_reset() {
        let s = Store::open_in_memory().unwrap();
        s.site_permission_set("https://a.test", "camera", "allow", 10).unwrap();
        s.site_permission_set("https://a.test", "camera", "deny", 20).unwrap();
        s.site_permission_set("https://b.test", "notifications", "allow", 30).unwrap();
        let rows = s.site_permissions_list().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows.iter().find(|r| r.origin=="https://a.test").unwrap().decision, "deny");
        assert_eq!(s.site_permission_delete("https://a.test", "camera").unwrap(), 1);
        assert_eq!(s.site_permissions_list().unwrap().len(), 1);
    }

    #[test]
    fn history_merge_and_cap() {
        let s = Store::open_in_memory().unwrap();
        s.history_record("A", "https://a.test", 10).unwrap();
        s.history_record("A2", "https://a.test", 20).unwrap();
        let h = s.history_list(10).unwrap();
        assert_eq!(h.len(), 1); assert_eq!(h[0].visit_count, 2); assert_eq!(h[0].last_visit_at, 20); assert_eq!(h[0].title, "A2");
        for i in 0..1002 { s.history_record("x", &format!("https://x.test/{i}"), i as i64).unwrap(); }
        assert!(s.history_list(2000).unwrap().len() <= HISTORY_CAP as usize);
    }

    #[test]
    fn session_roundtrip() {
        let s = Store::open_in_memory().unwrap();
        let tabs = vec![
            SessionTab{url:"https://a.test".into(), virtual_url:"".into(), active:true, pinned:true, muted:true, zoom:1.25},
            SessionTab{url:"".into(), virtual_url:"newtab".into(), active:false, pinned:false, muted:false, zoom:1.05},
        ];
        s.session_save(1, &tabs).unwrap();
        let r = s.session_load(1).unwrap();
        assert_eq!(r.len(), 2); assert_eq!(r[0].url, "https://a.test"); assert!(r[0].active);
        assert!(r[0].pinned); assert!(r[0].muted); assert_eq!(r[0].zoom, 1.25);
        assert_eq!(r[1].virtual_url, "newtab");
    }

    #[test]
    fn v1_database_migrates_and_keeps_session() {
        let dir = std::env::temp_dir().join(format!("ehone-store-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("ehone.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
            conn.execute("INSERT INTO sessions(window_id,tab_index,url,virtual_url,active) VALUES(1,0,'https://old.test','',1)", []).unwrap();
        }
        let s = Store::open(&path).unwrap();
        assert_eq!(s.schema_version().unwrap(), 3);
        let r = s.session_load(1).unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].url, "https://old.test");
        assert_eq!(r[0].zoom, 1.05);
        assert!(!r[0].pinned);
        drop(s);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
