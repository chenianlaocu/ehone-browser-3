//! S2 AppState: single source of truth for tabs + data layer glue (Rust side).
//! Sync Tauri commands run on the main thread; all COM stays in ehone-engine.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{json, Map, Value};
use tauri::{AppHandle, Emitter};

use ehone_core::autocomplete::{self, AcEntry, AutocompleteIndex, BookmarkLike, HistoryLike};
use ehone_engine::{Engine, TabEvent};
use ehone_store::{SessionTab, Store};

/// Chrome (tab strip 40 + toolbar 48) consumes the top 88 CSS px of the window.
pub const CONTENT_TOP_CSS: f64 = 88.0;

static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabKind { NewTab, Web, Internal }

#[derive(Clone)]
pub struct TabRec {
    pub id: u64,
    pub kind: TabKind,
    pub page: Option<String>, // for TabKind::Internal
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TabSnapshot {
    pub id: u64,
    pub index: u32,
    pub kind: &'static str,
    pub page: Option<String>,
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub private_: bool,
    pub favicon: Option<String>,
    pub pinned: bool,
    pub muted: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BrowserSnapshot {
    pub tabs: Vec<TabSnapshot>,
    pub active: Option<u64>,
    pub window_id: u64,
    pub runtime_version: String,
}

pub struct AppState {
    pub tabs: Vec<TabRec>,
    pub active: Option<u64>,
    next_id: u64,
    engine: Engine,
    runtime_version: String,
    pub store: Store,
    pub settings: Value,
    pub autocomplete: AutocompleteIndex,
    suppress_persist: bool,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = RefCell::new(None);
    static EVENTS: RefCell<VecDeque<(u64, TabEvent)>> = RefCell::new(VecDeque::new());
    static DEFERRED: RefCell<VecDeque<DeferredOp>> = RefCell::new(VecDeque::new());
}

enum DeferredOp { CreateEngineTab { id: u64, url: String } }

fn schedule_create_engine_tab(id: u64, url: &str) {
    DEFERRED.with(|q| q.borrow_mut().push_back(DeferredOp::CreateEngineTab { id, url: url.to_string() }));
    if let Some(a) = APP.get() {
        let a = a.clone();
        std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(20)); let _ = a.run_on_main_thread(drain_deferred); });
    }
}

pub fn drain_deferred() {
    loop {
        let op = DEFERRED.with(|q| q.borrow_mut().pop_front());
        let Some(op) = op else { break };
        match op { DeferredOp::CreateEngineTab { id, url } => {
            // Do NOT hold the STATE RefCell borrow while Engine::new_tab runs: WebView2
            // controller creation pumps the message loop, so a re-entrant Tauri command
            // (e.g. internal_snapshot from the selftest JS loop) hits `RefCell already borrowed`.
            // Take the state out for this section; re-entrant with_state() then returns None.
            let st = STATE.with(|c| c.borrow_mut().take());
            if let Some(mut st) = st {
                if st.index_of(id).is_some() && !st.engine.has_tab(id) {
                    if let Err(e) = st.engine.new_tab(id) { eprintln!("deferred new_tab: {e}"); }
                    if st.active == Some(id) { st.engine.set_active(Some(id)); }
                    let _ = st.engine.navigate(id, &url);
                    if let Some(i) = st.index_of(id) { st.tabs[i].loading = true; }
                }
                STATE.with(|c| *c.borrow_mut() = Some(st));
            }
        }}
    }
    pump_and_emit();
}

fn on_engine_event(id: u64, ev: TabEvent) {
    let should_persist = matches!(ev, TabEvent::UrlChanged(_) | TabEvent::LoadingCompleted(_));
    EVENTS.with(|q| q.borrow_mut().push_back((id, ev)));
    pump_events();
    if should_persist { STATE.with(|c| { if let Ok(g) = c.try_borrow() { if let Some(st) = g.as_ref() { st.persist_session(); } } }); }
    emit_snapshot();
}

fn pump_events() {
    loop {
        let item = EVENTS.with(|q| q.borrow_mut().pop_front());
        let Some((id, ev)) = item else { break };
        let applied = STATE.with(|c| match c.try_borrow_mut() {
            Ok(mut guard) => { if let Some(st) = guard.as_mut() { st.apply_event(id, ev.clone()); true } else { false } }
            Err(_) => false,
        });
        if !applied { EVENTS.with(|q| q.borrow_mut().push_front((id, ev))); break; }
    }
}

pub fn snapshot() -> BrowserSnapshot {
    STATE.with(|c| match c.borrow().as_ref() {
        Some(st) => st.snapshot(),
        None => BrowserSnapshot { tabs: vec![], active: None, window_id: 1, runtime_version: String::new() },
    })
}

pub fn emit_snapshot() {
    if let Some(app) = APP.get() { let snap = snapshot(); let _ = app.emit("tabs://snapshot", &snap); }
}

pub fn pump_and_emit() {
    pump_events();
    STATE.with(|c| { if let Ok(mut g) = c.try_borrow_mut() { if let Some(st) = g.as_mut() { if st.suppress_persist { st.suppress_persist = false; } else { st.persist_session(); } } } });
    emit_snapshot();
}

pub fn v3_dir() -> PathBuf {
    if let Ok(p) = std::env::var("EHONE_DATA_DIR") { return PathBuf::from(p); }
    let up = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(up).join(".EhoneBrowser").join("v3")
}

fn now_unix() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }

fn load_settings(store: &Store) -> Value {
    let mut m = Map::new();
    for (k, v) in store.settings_all().unwrap_or_default() {
        let val = serde_json::from_str::<Value>(&v).unwrap_or(Value::String(v));
        m.insert(k, val);
    }
    ehone_core::settings::normalize(&Value::Object(m))
}

pub fn internal_title(page: &str) -> &'static str {
    match page { "settings" => "设置", "history" => "历史记录", "bookmarks" => "收藏", "downloads" => "下载",
        "version" => "版本信息", "pages" => "内部页面列表", _ => "内部页面" }
}

fn allowed_internal(page: &str) -> bool { matches!(page, "settings"|"history"|"bookmarks"|"downloads"|"version"|"pages") }

/// ehone://settings / brim://history -> internal page name (S2 route v1 subset).
pub fn parse_internal_input(text: &str) -> Option<String> {
    let raw = text.trim();
    let rest = raw.strip_prefix("ehone://").or_else(|| raw.strip_prefix("brim://"))?;
    let name = rest.split(['/', '?']).next().unwrap_or("").to_lowercase();
    let page = match name.as_str() {
        "settings" | "setting" => "settings",
        "history" => "history",
        "bookmarks" | "bookmark" => "bookmarks",
        "downloads" | "download" => "downloads",
        "version" | "about" => "version",
        "pages" | "chrome-urls" | "urls" => "pages",
        "new" | "newtab" => "newtab",
        _ => return None,
    };
    Some(page.to_string())
}

pub fn init(app: AppHandle, main_hwnd: isize, content_top_px: i32) -> Result<(), String> {
    let rt = ehone_engine::runtime_version().unwrap_or_default();
    let dir = v3_dir();
    let store = Store::open(&dir.join("ehone.db")).map_err(|e| e.to_string())?;
    let settings = load_settings(&store);
    let mut engine = Engine::new(main_hwnd, content_top_px, Box::new(on_engine_event))?;

    let restore = settings.get("restore_last_session").and_then(|v| v.as_bool()).unwrap_or(true);
    let rows = if restore { store.session_load(1).unwrap_or_default() } else { Vec::new() };
    let mut tabs: Vec<TabRec> = Vec::new();
    let mut active_id: Option<u64> = None;
    if !rows.is_empty() {
        let mut id = 1u64;
        for r in rows {
            let (kind, page, url, title) = if !r.virtual_url.is_empty() {
                if r.virtual_url == "newtab" { (TabKind::NewTab, None, String::new(), "新标签页".to_string()) }
                else if let Some(pg) = parse_internal_input(&r.virtual_url) {
                    if pg == "newtab" { (TabKind::NewTab, None, String::new(), "新标签页".to_string()) }
                    else { (TabKind::Internal, Some(pg.clone()), r.virtual_url.clone(), internal_title(&pg).to_string()) }
                } else { (TabKind::NewTab, None, String::new(), "新标签页".to_string()) }
            } else if r.url.starts_with("http://") || r.url.starts_with("https://") || r.url.starts_with("file://") {
                (TabKind::Web, None, r.url.clone(), String::new())
            } else { (TabKind::NewTab, None, String::new(), "新标签页".to_string()) };
            tabs.push(TabRec { id, kind, page, url, title, loading: false, can_go_back: false, can_go_forward: false });
            if r.active && active_id.is_none() { active_id = Some(id); }
            id += 1;
        }
        for t in tabs.iter_mut() { if t.kind == TabKind::Web {
            let _ = engine.new_tab(t.id);
            let _ = engine.navigate(t.id, &t.url);
            t.loading = true;
        }}
    }
    if tabs.is_empty() {
        tabs.push(TabRec { id: 1, kind: TabKind::NewTab, page: None, url: String::new(), title: "新标签页".to_string(), loading: false, can_go_back: false, can_go_forward: false });
        active_id = Some(1);
    }
    let next_id = tabs.iter().map(|t| t.id).max().unwrap_or(0) + 1;
    let active = active_id.or(Some(tabs[0].id));
    if let Some(a) = active { if let Some(i) = tabs.iter().position(|t| t.id == a) { if tabs[i].kind == TabKind::Web { engine.set_active(Some(a)); } else { engine.set_active(None); } } }

    let mut st = AppState { tabs, active, next_id, engine, runtime_version: rt, store, settings, autocomplete: AutocompleteIndex::new(12), suppress_persist: false };
    st.refresh_autocomplete();
    let _ = APP.set(app);
    STATE.with(|c| *c.borrow_mut() = Some(st));
    emit_snapshot();
    Ok(())
}

pub fn resize(scale: f64) {
    STATE.with(|c| { if let Ok(mut g) = c.try_borrow_mut() { if let Some(st) = g.as_mut() {
        st.engine.set_content_top((CONTENT_TOP_CSS * scale).round() as i32); st.engine.resize();
    }}});
}

impl AppState {
    fn snapshot(&self) -> BrowserSnapshot {
        let tabs = self.tabs.iter().enumerate().map(|(i, t)| TabSnapshot {
            id: t.id, index: i as u32,
            kind: match t.kind { TabKind::Web => "web", TabKind::NewTab => "newtab", TabKind::Internal => "internal" },
            page: t.page.clone(), url: t.url.clone(), title: t.title.clone(), loading: t.loading,
            can_go_back: t.can_go_back, can_go_forward: t.can_go_forward,
            private_: false, favicon: None, pinned: false, muted: false,
        }).collect();
        BrowserSnapshot { tabs, active: self.active, window_id: 1, runtime_version: self.runtime_version.clone() }
    }

    fn index_of(&self, id: u64) -> Option<usize> { self.tabs.iter().position(|t| t.id == id) }

    pub fn refresh_autocomplete(&mut self) {
        let hist = self.store.history_list(1000).unwrap_or_default();
        let h: Vec<HistoryLike> = hist.iter().map(|e| HistoryLike { title: e.title.clone(), url: e.url.clone(), visit_count: e.visit_count, timestamp: e.last_visit_at }).collect();
        let bks = self.store.bookmarks_list().unwrap_or_default();
        let b: Vec<BookmarkLike> = bks.iter().map(|e| BookmarkLike { title: e.title.clone(), url: e.url.clone(), visit_count: 1, timestamp: e.updated_at }).collect();
        let mut idx = AutocompleteIndex::new(12);
        idx.rebuild(autocomplete::build_entries(now_unix(), &h, &b));
        self.autocomplete = idx;
    }

    fn persist_session(&self) {
        let mut sts = Vec::new();
        for t in &self.tabs {
            let (url, vu) = match t.kind {
                TabKind::Web => (t.url.clone(), String::new()),
                TabKind::NewTab => (String::new(), "newtab".to_string()),
                TabKind::Internal => (String::new(), format!("ehone://{}", t.page.clone().unwrap_or_default())),
            };
            sts.push(SessionTab { url, virtual_url: vu, active: self.active == Some(t.id) });
        }
        let _ = self.store.session_save(1, &sts);
    }

    fn apply_event(&mut self, id: u64, ev: TabEvent) {
        if let TabEvent::NewWindowRequested(url) = ev { let _ = self.create_tab(Some(url), false); return; }
        let Some(i) = self.index_of(id) else { return };
        match ev {
            TabEvent::TitleChanged(s) => { if !s.is_empty() { self.tabs[i].title = s; } }
            TabEvent::UrlChanged(s) => self.tabs[i].url = s,
            TabEvent::LoadingStarted => self.tabs[i].loading = true,
            TabEvent::LoadingCompleted(ok) => {
                self.tabs[i].loading = false;
                if ok && self.tabs[i].kind == TabKind::Web {
                    let url = self.tabs[i].url.clone();
                    let title = self.tabs[i].title.clone();
                    if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file://") {
                        let _ = self.store.history_record(&title, &url, now_unix());
                        self.refresh_autocomplete();
                    }
                }
            }
            TabEvent::HistoryChanged { can_go_back, can_go_forward } => { self.tabs[i].can_go_back = can_go_back; self.tabs[i].can_go_forward = can_go_forward; }
            TabEvent::NewWindowRequested(_) => {}
        }
    }

    fn make_newtab(&mut self) -> u64 {
        let id = self.next_id; self.next_id += 1;
        self.tabs.push(TabRec { id, kind: TabKind::NewTab, page: None, url: String::new(), title: "新标签页".to_string(), loading: false, can_go_back: false, can_go_forward: false });
        id
    }

    fn activate(&mut self, id: u64) -> Result<(), String> {
        let i = self.index_of(id).ok_or_else(|| format!("tab {id} not found"))?;
        self.active = Some(id);
        if self.tabs[i].kind == TabKind::Web { self.engine.set_active(Some(id)); } else { self.engine.set_active(None); }
        Ok(())
    }

    pub fn create_tab(&mut self, url: Option<String>, background: bool) -> Result<u64, String> {
        if let Some(u) = url {
            let id = self.next_id; self.next_id += 1;
            self.tabs.push(TabRec { id, kind: TabKind::Web, page: None, url: u.clone(), title: String::new(), loading: true, can_go_back: false, can_go_forward: false });
            if !background { self.active = Some(id); }
            schedule_create_engine_tab(id, &u);
            Ok(id)
        } else { let id = self.make_newtab(); if !background { self.activate(id)?; } Ok(id) }
    }

    pub fn activate_tab(&mut self, id: u64) -> Result<(), String> { self.activate(id) }

    pub fn close_tab(&mut self, id: u64) -> Result<(), String> {
        let i = self.index_of(id).ok_or_else(|| format!("tab {id} not found"))?;
        let was_active = self.active == Some(id);
        self.tabs.remove(i);
        if self.engine.has_tab(id) { self.engine.close_tab(id); }
        if self.tabs.is_empty() { let nid = self.make_newtab(); self.active = Some(nid); self.engine.set_active(None); return Ok(()); }
        if was_active { let ni = i.min(self.tabs.len() - 1); let nid = self.tabs[ni].id; self.activate(nid)?; }
        Ok(())
    }

    pub fn open_internal(&mut self, page: &str, background: bool) -> Result<u64, String> {
        if page == "newtab" { return self.create_tab(None, background); }
        if !allowed_internal(page) { return Err(format!("unknown internal page {page}")); }
        if let Some(i) = self.tabs.iter().position(|t| t.kind == TabKind::Internal && t.page.as_deref() == Some(page)) {
            let id = self.tabs[i].id; if !background { self.activate(id)?; } return Ok(id);
        }
        let id = self.next_id; self.next_id += 1;
        self.tabs.push(TabRec { id, kind: TabKind::Internal, page: Some(page.to_string()), url: format!("ehone://{page}"), title: internal_title(page).to_string(), loading: false, can_go_back: false, can_go_forward: false });
        if !background { self.activate(id)?; }
        Ok(id)
    }

    pub fn omnibox_commit(&mut self, text: &str) -> Result<(), String> {
        if let Some(page) = parse_internal_input(text) { self.open_internal(&page, false)?; return Ok(()); }
        let engine_key = self.settings.get("search_engine").and_then(|v| v.as_str()).unwrap_or("bing");
        let url = ehone_core::url_input::resolve(text, engine_key);
        if url.is_empty() { return Ok(()); }
        let id = self.active.ok_or_else(|| "no active tab".to_string())?;
        let i = self.index_of(id).ok_or_else(|| format!("tab {id} not found"))?;
        if self.tabs[i].kind != TabKind::Web {
            self.tabs[i].kind = TabKind::Web; self.tabs[i].page = None; self.tabs[i].url = url.clone(); self.tabs[i].title = String::new(); self.tabs[i].loading = true;
            schedule_create_engine_tab(id, &url); return Ok(());
        }
        self.engine.navigate(id, &url)?; self.tabs[i].loading = true; Ok(())
    }

    pub fn nav_back(&mut self, id: u64) -> Result<(), String> { if let Some(i)=self.index_of(id) { if self.tabs[i].kind==TabKind::Web { return self.engine.go_back(id); } } Ok(()) }
    pub fn nav_forward(&mut self, id: u64) -> Result<(), String> { if let Some(i)=self.index_of(id) { if self.tabs[i].kind==TabKind::Web { return self.engine.go_forward(id); } } Ok(()) }
    pub fn nav_reload(&mut self, id: u64) -> Result<(), String> { if let Some(i)=self.index_of(id) { if self.tabs[i].kind==TabKind::Web { self.tabs[i].loading=true; return self.engine.reload(id); } } Ok(()) }
    pub fn nav_stop(&mut self, id: u64) -> Result<(), String> { if let Some(i)=self.index_of(id) { if self.tabs[i].kind==TabKind::Web { return self.engine.stop(id); } } Ok(()) }
    pub fn nav_home(&mut self) -> Result<(), String> { self.omnibox_commit("https://www.bing.com") }

    pub fn omnibox_query(&self, text: &str) -> Vec<AcEntry> { self.autocomplete.search(text) }

    pub fn internal_snapshot(&self, page: &str) -> Value {
        match page {
            "settings" => json!({"page":"settings","settings": self.settings, "runtimeVersion": self.runtime_version}),
            "history" => json!({"page":"history","items": self.store.history_list(500).unwrap_or_default()}),
            "bookmarks" => json!({"page":"bookmarks","items": self.store.bookmarks_list().unwrap_or_default()}),
            "downloads" => json!({"page":"downloads","items": self.store.downloads_list().unwrap_or_default()}),
            "version" => json!({"page":"version","appName":"Ehone Browser 3.0","appVersion":"0.1.0","runtimeVersion": self.runtime_version, "schemaVersion": self.store.schema_version().unwrap_or(0)}),
            "pages" => json!({"page":"pages","items":["newtab","settings","history","bookmarks","downloads","version","pages"]}),
            _ => json!({"page": page}),
        }
    }

    pub fn settings_set_patch(&mut self, patch: Value) -> Result<Value, String> {
        let mut obj = self.settings.as_object().cloned().unwrap_or_default();
        if let Some(p) = patch.as_object() { for (k, v) in p { obj.insert(k.clone(), v.clone()); } }
        let newv = ehone_core::settings::normalize(&Value::Object(obj));
        if let Some(o) = newv.as_object() {
            if let Err(e) = self.store.settings_replace_all(o) { return Err(format!("settings write failed: {e}")); }
        }
        self.settings = newv.clone();
        Ok(newv)
    }

    pub fn legacy_import(&mut self, dir: &str) -> Result<Value, String> {
        let rep = self.store.import_legacy_dir(Path::new(dir)).map_err(|e| e.to_string())?;
        let v = serde_json::to_value(rep).unwrap_or(Value::Null);
        // Remaining-fixes #4: suppress old-session persistence based on whether session.json was
        // parsed and written, not on whether any other legacy file reported an error.
        if v.get("session_imported").and_then(|x| x.as_bool()).unwrap_or(false) {
            self.suppress_persist = true; // do not overwrite imported session with old in-memory tabs
        }
        self.refresh_autocomplete();
        Ok(v)
    }
}

pub fn with_state<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    let out = STATE.with(|c| match c.try_borrow_mut() {
        Ok(mut guard) => guard.as_mut().map(f),
        Err(_) => None,
    });
    pump_and_emit();
    out
}
