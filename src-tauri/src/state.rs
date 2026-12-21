//! S1 AppState: the single source of truth for tabs (Rust side).
//! All mutating commands run on the Tauri main thread (sync #[tauri::command]).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use ehone_engine::{Engine, TabEvent};

/// Chrome (tab strip 40 + toolbar 48) consumes the top 88 px of the window.
pub const CONTENT_TOP_CSS: f64 = 88.0;

static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TabKind {
    NewTab,
    Web,
}

#[derive(Clone)]
pub struct TabRec {
    pub id: u64,
    pub kind: TabKind,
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
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = RefCell::new(None);
    static EVENTS: RefCell<VecDeque<(u64, TabEvent)>> = RefCell::new(VecDeque::new());
    static DEFERRED: RefCell<VecDeque<DeferredOp>> = RefCell::new(VecDeque::new());
}

enum DeferredOp {
    CreateEngineTab { id: u64, url: String },
}

/// Schedule a WebView2 controller creation OUTSIDE the Tauri IPC callback stack.
/// Calling wait_for_async_operation (CreateCoreWebView2Controller) re-entrantly from
/// a WebMessageReceived handler deadlocks; a follow-up event-loop turn is the
/// context our S1 selftest already proved.
fn schedule_create_engine_tab(id: u64, url: &str) {
    DEFERRED.with(|q| q.borrow_mut().push_back(DeferredOp::CreateEngineTab { id, url: url.to_string() }));
    if let Some(a) = APP.get() {
        let a = a.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            let _ = a.run_on_main_thread(drain_deferred);
        });
    }
}

pub fn drain_deferred() {
    loop {
        let op = DEFERRED.with(|q| q.borrow_mut().pop_front());
        let Some(op) = op else { break };
        match op {
            DeferredOp::CreateEngineTab { id, url } => {
                let _ = STATE.with(|c| {
                    if let Ok(mut g) = c.try_borrow_mut() {
                        if let Some(st) = g.as_mut() {
                            if st.index_of(id).is_some() && !st.engine.has_tab(id) {
                                if let Err(e) = st.engine.new_tab(id) { eprintln!("deferred new_tab: {e}"); }
                                if st.active == Some(id) { st.engine.set_active(Some(id)); }
                                let _ = st.engine.navigate(id, &url);
                                if let Some(i) = st.index_of(id) { st.tabs[i].loading = true; }
                            }
                        }
                    }
                });
            }
        }
    }
    pump_and_emit();
}

fn on_engine_event(id: u64, ev: TabEvent) {
    EVENTS.with(|q| q.borrow_mut().push_back((id, ev)));
    pump_events();
    emit_snapshot();
}

fn pump_events() {
    loop {
        let item = EVENTS.with(|q| q.borrow_mut().pop_front());
        let Some((id, ev)) = item else { break };
        let applied = STATE.with(|c| match c.try_borrow_mut() {
            Ok(mut guard) => {
                if let Some(st) = guard.as_mut() {
                    st.apply_event(id, ev.clone());
                    true
                } else {
                    false
                }
            }
            Err(_) => false,
        });
        if !applied {
            EVENTS.with(|q| q.borrow_mut().push_front((id, ev)));
            break;
        }
    }
}

pub fn snapshot() -> BrowserSnapshot {
    STATE.with(|c| match c.borrow().as_ref() {
        Some(st) => st.snapshot(),
        None => BrowserSnapshot { tabs: vec![], active: None, window_id: 1, runtime_version: String::new() },
    })
}

pub fn emit_snapshot() {
    if let Some(app) = APP.get() {
        let snap = snapshot();
        let _ = app.emit("tabs://snapshot", &snap);
    }
}

pub fn pump_and_emit() {
    pump_events();
    emit_snapshot();
}

/// Called once from Tauri .setup() on the UI thread.
pub fn init(app: AppHandle, main_hwnd: isize, content_top_px: i32) -> Result<(), String> {
    let rt = ehone_engine::runtime_version().unwrap_or_default();
    let engine = Engine::new(main_hwnd, content_top_px, Box::new(on_engine_event))?;
    let st = AppState {
        tabs: vec![TabRec {
            id: 1,
            kind: TabKind::NewTab,
            url: String::new(),
            title: "新标签页".to_string(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        }],
        active: Some(1),
        next_id: 2,
        engine,
        runtime_version: rt,
    };
    let _ = APP.set(app);
    STATE.with(|c| *c.borrow_mut() = Some(st));
    emit_snapshot();
    Ok(())
}

pub fn resize(scale: f64) {
    STATE.with(|c| {
        if let Ok(mut g) = c.try_borrow_mut() {
            if let Some(st) = g.as_mut() {
                st.engine.set_content_top((CONTENT_TOP_CSS * scale).round() as i32);
                st.engine.resize();
            }
        }
    });
}

impl AppState {
    fn snapshot(&self) -> BrowserSnapshot {
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, t)| TabSnapshot {
                id: t.id,
                index: i as u32,
                kind: if t.kind == TabKind::Web { "web" } else { "newtab" },
                url: t.url.clone(),
                title: t.title.clone(),
                loading: t.loading,
                can_go_back: t.can_go_back,
                can_go_forward: t.can_go_forward,
                private_: false,
                favicon: None,
                pinned: false,
                muted: false,
            })
            .collect();
        BrowserSnapshot {
            tabs,
            active: self.active,
            window_id: 1,
            runtime_version: self.runtime_version.clone(),
        }
    }

    fn index_of(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    fn apply_event(&mut self, id: u64, ev: TabEvent) {
        if let TabEvent::NewWindowRequested(url) = ev {
            let _ = self.create_tab(Some(url), false);
            return;
        }
        let Some(i) = self.index_of(id) else { return };
        let t = &mut self.tabs[i];
        match ev {
            TabEvent::TitleChanged(s) => {
                if !s.is_empty() {
                    t.title = s;
                }
            }
            TabEvent::UrlChanged(s) => t.url = s,
            TabEvent::LoadingStarted => t.loading = true,
            TabEvent::LoadingCompleted(_ok) => t.loading = false,
            TabEvent::NewWindowRequested(_) => {}
            TabEvent::HistoryChanged { can_go_back, can_go_forward } => {
                t.can_go_back = can_go_back;
                t.can_go_forward = can_go_forward;
            }
        }
    }

    fn make_newtab(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.tabs.push(TabRec {
            id,
            kind: TabKind::NewTab,
            url: String::new(),
            title: "新标签页".to_string(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
        });
        id
    }

    fn activate(&mut self, id: u64) -> Result<(), String> {
        let i = self.index_of(id).ok_or_else(|| format!("tab {id} not found"))?;
        self.active = Some(id);
        if self.tabs[i].kind == TabKind::Web {
            self.engine.set_active(Some(id));
        } else {
            self.engine.set_active(None);
        }
        Ok(())
    }

    pub fn create_tab(&mut self, url: Option<String>, background: bool) -> Result<u64, String> {
        if let Some(u) = url {
            let id = self.next_id;
            self.next_id += 1;
            self.tabs.push(TabRec {
                id,
                kind: TabKind::Web,
                url: u.clone(),
                title: String::new(),
                loading: true,
                can_go_back: false,
                can_go_forward: false,
            });
            if !background {
                self.active = Some(id);
            }
            schedule_create_engine_tab(id, &u);
            Ok(id)
        } else {
            let id = self.make_newtab();
            if !background {
                self.activate(id)?;
            }
            Ok(id)
        }
    }

    pub fn activate_tab(&mut self, id: u64) -> Result<(), String> {
        self.activate(id)
    }

    pub fn close_tab(&mut self, id: u64) -> Result<(), String> {
        let i = self.index_of(id).ok_or_else(|| format!("tab {id} not found"))?;
        let was_active = self.active == Some(id);
        self.tabs.remove(i);
        if self.engine.has_tab(id) {
            self.engine.close_tab(id);
        }
        if self.tabs.is_empty() {
            let nid = self.make_newtab();
            self.active = Some(nid);
            self.engine.set_active(None);
            return Ok(());
        }
        if was_active {
            let ni = i.min(self.tabs.len() - 1);
            let nid = self.tabs[ni].id;
            self.activate(nid)?;
        }
        Ok(())
    }

    pub fn omnibox_commit(&mut self, text: &str) -> Result<(), String> {
        let url = ehone_core::url_input::resolve(text, "bing");
        if url.is_empty() {
            return Ok(());
        }
        let id = self.active.ok_or_else(|| "no active tab".to_string())?;
        let i = self.index_of(id).ok_or_else(|| format!("tab {id} not found"))?;
        if self.tabs[i].kind == TabKind::NewTab {
            self.tabs[i].kind = TabKind::Web;
            self.tabs[i].url = url.clone();
            self.tabs[i].title = String::new();
            self.tabs[i].loading = true;
            schedule_create_engine_tab(id, &url);
            return Ok(());
        }
        self.engine.navigate(id, &url)?;
        self.tabs[i].loading = true;
        Ok(())
    }

    pub fn nav_back(&mut self, id: u64) -> Result<(), String> {
        if let Some(i) = self.index_of(id) {
            if self.tabs[i].kind == TabKind::Web {
                return self.engine.go_back(id);
            }
        }
        Ok(())
    }

    pub fn nav_forward(&mut self, id: u64) -> Result<(), String> {
        if let Some(i) = self.index_of(id) {
            if self.tabs[i].kind == TabKind::Web {
                return self.engine.go_forward(id);
            }
        }
        Ok(())
    }

    pub fn nav_reload(&mut self, id: u64) -> Result<(), String> {
        if let Some(i) = self.index_of(id) {
            if self.tabs[i].kind == TabKind::Web {
                self.tabs[i].loading = true;
                return self.engine.reload(id);
            }
        }
        Ok(())
    }

    pub fn nav_stop(&mut self, id: u64) -> Result<(), String> {
        if let Some(i) = self.index_of(id) {
            if self.tabs[i].kind == TabKind::Web {
                return self.engine.stop(id);
            }
        }
        Ok(())
    }

    pub fn nav_home(&mut self) -> Result<(), String> {
        self.omnibox_commit("https://www.bing.com")
    }
}

/// Helper used by commands: run closure with state, then pump/emit.
pub fn with_state<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    let out = STATE.with(|c| {
        let mut guard = c.borrow_mut();
        guard.as_mut().map(f)
    });
    pump_and_emit();
    out
}
