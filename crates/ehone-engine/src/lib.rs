//! ehone-engine — the ONLY unsafe boundary for WebView2 COM.
//!
//! ADR-001 decision B: a Tauri window shell + direct CoreWebView2Controller per
//! web tab in a child-HWND container. Main Tauri webview never touches this crate.
//! Single-thread rule: all calls must come from the Tauri main (UI) thread.
#![deny(unsafe_op_in_unsafe_fn)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, ClearBrowsingDataCompletedHandler, ContextMenuRequestedEventHandler,
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DocumentTitleChangedEventHandler, FindActiveMatchIndexChangedEventHandler, FindMatchCountChangedEventHandler,
    BytesReceivedChangedEventHandler, DownloadStartingEventHandler, FindStartCompletedHandler, PrintToPdfCompletedHandler, GetCookiesCompletedHandler, HistoryChangedEventHandler, NavigationCompletedEventHandler, PermissionRequestedEventHandler, StateChangedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, SourceChangedEventHandler,
};
use windows::core::{BOOL, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_POINTER, HANDLE, HINSTANCE, HWND, RECT};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClientRect, SetWindowPos, ShowWindow, HWND_TOP, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPCHILDREN, WS_VISIBLE,
};

/// WebView2 context-menu target info captured from `ContextMenuRequested`.
#[derive(Debug, Clone, Default)]
pub struct ContextInfo {
    pub kind: String,
    pub link: String,
    pub source: String,
    pub selection: String,
    pub editable: bool,
}

/// Events the engine reports for a tab (all delivered on the UI thread).
#[derive(Debug, Clone)]
pub enum TabEvent {
    TitleChanged(String),
    UrlChanged(String),
    LoadingStarted,
    LoadingCompleted(bool),
    HistoryChanged { can_go_back: bool, can_go_forward: bool },
    NewWindowRequested(String, bool),
    FindResult { active: i32, total: i32 },
    ContextMenu(ContextInfo),
    Accelerator { vk: u32, ctrl: bool, alt: bool, shift: bool },
    PermissionRequested { origin: String, feature: String, decision: String },
    DownloadStarted { id: String, url: String, path: String, state: String, received: i64, total: i64, private_: bool },
    DownloadUpdate { id: String, state: String, received: i64, total: i64, path: String, private_: bool },
}

/// Return true when the event was handled by the shell (used to mark accelerator keys handled).
pub type EventSink = Box<dyn FnMut(u64, TabEvent) -> bool>;

struct TabCtrl {
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    find: Option<ICoreWebView2Find>,
    private_: bool,
}

pub struct Engine {
    main_hwnd: HWND,
    content_hwnd: HWND,
    env: ICoreWebView2Environment,
    private_env: Option<ICoreWebView2Environment>,
    private_dir: Option<PathBuf>,
    tabs: HashMap<u64, TabCtrl>,
    sink: Rc<RefCell<EventSink>>,
    permission_decisions: Rc<RefCell<HashMap<String, String>>>,
    downloads: Rc<RefCell<HashMap<String, ICoreWebView2DownloadOperation>>>,
    download_dir: Rc<RefCell<String>>,
    top: i32,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let mut len = 0usize;
        while *p.0.add(len) != 0 {
            len += 1;
        }
        let out = String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len));
        // WebView2 returns CoTaskMem-allocated PWSTR for every string getter (title/URI/context).
        // Copy first, then release exactly once with the matching allocator.
        CoTaskMemFree(Some(p.0 as *const std::ffi::c_void));
        out
    }
}

fn download_state_name(s: COREWEBVIEW2_DOWNLOAD_STATE) -> &'static str {
    match s.0 { 2 => "completed", 1 => "interrupted", _ => "in_progress" }
}
fn read_download(op: &ICoreWebView2DownloadOperation) -> (String, i64, i64, String, String) {
    let mut st = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
    let _ = unsafe { op.State(&mut st) };
    let mut received = 0i64; let mut total = 0i64;
    let _ = unsafe { op.BytesReceived(&mut received) };
    let _ = unsafe { op.TotalBytesToReceive(&mut total) };
    let mut pu = PWSTR::null(); let _ = unsafe { op.Uri(&mut pu) }; let url = unsafe { pwstr_to_string(pu) };
    let mut pp = PWSTR::null(); let _ = unsafe { op.ResultFilePath(&mut pp) }; let path = unsafe { pwstr_to_string(pp) };
    (download_state_name(st).to_string(), received, total, url, path)
}

fn e2s(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
}

fn permission_kind_name(kind: COREWEBVIEW2_PERMISSION_KIND) -> &'static str {
    match kind.0 {
        1 => "microphone", 2 => "camera", 3 => "geolocation", 4 => "notifications",
        5 => "other_sensors", 6 => "clipboard", 7 => "multiple_downloads", 8 => "file_read_write",
        9 => "autoplay", 10 => "local_fonts", _ => "unknown",
    }
}
fn permission_kind_by_name(name: &str) -> Option<COREWEBVIEW2_PERMISSION_KIND> {
    Some(match name {
        "microphone" => COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
        "camera" => COREWEBVIEW2_PERMISSION_KIND_CAMERA,
        "geolocation" => COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
        "notifications" => COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS,
        "other_sensors" => COREWEBVIEW2_PERMISSION_KIND_OTHER_SENSORS,
        "clipboard" => COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ,
        "autoplay" => COREWEBVIEW2_PERMISSION_KIND_AUTOPLAY,
        "file_read_write" => COREWEBVIEW2_PERMISSION_KIND_FILE_READ_WRITE,
        _ => return None,
    })
}
/// Normalise a request URI to an origin key used by site_permissions: scheme://host[:port] (lowercase).
fn permission_origin(uri: &str) -> String {
    let t = uri.trim();
    let Some(pos) = t.find("://") else { return String::new(); };
    let scheme = t[..pos].to_ascii_lowercase();
    let rest = &t[pos + 3..];
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() { String::new() } else { format!("{}://{}", scheme, host.to_ascii_lowercase()) }
}

fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// WebView2 Runtime version string (GetAvailableCoreWebView2BrowserVersionString).
pub fn runtime_version() -> Option<String> {
    unsafe {
        let mut pv = PWSTR::null();
        match GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut pv) {
            Ok(()) => Some(pwstr_to_string(pv)),
            Err(_) => None,
        }
    }
}

fn default_udf_dir() -> PathBuf {
    if let Ok(p) = std::env::var("EHONE_WEBVIEW2_UDF") {
        return PathBuf::from(p);
    }
    let base = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().to_string());
    PathBuf::from(base).join("EhoneBrowser").join("WebView2").join("Default")
}

fn private_udf_dir() -> PathBuf {
    let default = default_udf_dir();
    let parent = default.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| default.clone());
    parent.join(format!("Private-session-{}-{}", std::process::id(), now_millis()))
}

unsafe fn create_environment(udf: &str) -> Result<ICoreWebView2Environment, String> {
    let udf_w = wide(udf);
    let slot: Rc<RefCell<Option<ICoreWebView2Environment>>> = Rc::new(RefCell::new(None));
    let slot2 = slot.clone();
    let res = CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            let opts = webview2_com::CoreWebView2EnvironmentOptions::default();
            if let Ok(extra) = std::env::var("EHONE_WEBVIEW2_ARGS") {
                if !extra.trim().is_empty() {
                    unsafe { opts.set_additional_browser_arguments(extra.clone()); }
                }
            }
            let opts_iface: ICoreWebView2EnvironmentOptions = opts.into();
            unsafe {
                CreateCoreWebView2EnvironmentWithOptions(
                    PCWSTR::null(),
                    PCWSTR(udf_w.as_ptr()),
                    &opts_iface,
                    &handler,
                )
            }
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, env| {
            hr?;
            *slot2.borrow_mut() = Some(env.ok_or_else(|| windows::core::Error::from(E_POINTER))?);
            Ok(())
        }),
    );
    res.map_err(|e| format!("create_environment: {e:?}"))?;
    let taken = slot.borrow_mut().take();
    taken.ok_or_else(|| "no environment".to_string())
}

unsafe fn create_controller(
    env: &ICoreWebView2Environment,
    hwnd: HWND,
) -> Result<ICoreWebView2Controller, String> {
    let slot: Rc<RefCell<Option<ICoreWebView2Controller>>> = Rc::new(RefCell::new(None));
    let slot2 = slot.clone();
    let env2 = env.clone();
    let res = CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            unsafe { env2.CreateCoreWebView2Controller(hwnd, &handler) }
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, ctrl| {
            hr?;
            *slot2.borrow_mut() = Some(ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER))?);
            Ok(())
        }),
    );
    res.map_err(|e| format!("create_controller: {e:?}"))?;
    let taken = slot.borrow_mut().take();
    taken.ok_or_else(|| "no controller".to_string())
}

fn key_down(vk: i32) -> bool {
    (unsafe { GetKeyState(vk) } as u16 & 0x8000) != 0
}

fn read_context(a: &ICoreWebView2ContextMenuRequestedEventArgs) -> ContextInfo {
    let mut info = ContextInfo::default();
    let Ok(target) = (unsafe { a.ContextMenuTarget() }) else { return info };
    let mut kind = COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_PAGE;
    let _ = unsafe { target.Kind(&mut kind) };
    let mut editable = BOOL(0);
    let _ = unsafe { target.IsEditable(&mut editable) };
    info.editable = editable.as_bool();
    let mut has = BOOL(0);
    let _ = unsafe { target.HasLinkUri(&mut has) };
    if has.as_bool() {
        let mut p = PWSTR::null();
        let _ = unsafe { target.LinkUri(&mut p) };
        info.link = unsafe { pwstr_to_string(p) };
    }
    let mut has_src = BOOL(0);
    let _ = unsafe { target.HasSourceUri(&mut has_src) };
    if has_src.as_bool() {
        let mut p = PWSTR::null();
        let _ = unsafe { target.SourceUri(&mut p) };
        info.source = unsafe { pwstr_to_string(p) };
    }
    let mut p = PWSTR::null();
    let _ = unsafe { target.SelectionText(&mut p) };
    info.selection = unsafe { pwstr_to_string(p) };
    info.kind = if info.editable {
        "edit".to_string()
    } else if !info.link.is_empty() {
        "link".to_string()
    } else if kind == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_IMAGE {
        "image".to_string()
    } else if kind == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_AUDIO {
        "audio".to_string()
    } else if kind == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_VIDEO {
        "video".to_string()
    } else if kind == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_SELECTED_TEXT || !info.selection.is_empty() {
        "selection".to_string()
    } else {
        "page".to_string()
    };
    info
}

fn read_find(f: &ICoreWebView2Find) -> (i32, i32) {
    let mut active = 0i32;
    let mut total = 0i32;
    let _ = unsafe { f.ActiveMatchIndex(&mut active) };
    let _ = unsafe { f.MatchCount(&mut total) };
    (active, total)
}

impl Engine {
    /// Create the engine + its child-HWND content container.
    /// `main_hwnd` is Tauri's main window HWND as isize.
    pub fn new(main_hwnd: isize, content_top: i32, sink: EventSink) -> Result<Engine, String> {
        let main = HWND(main_hwnd as *mut std::ffi::c_void);
        let hinst = unsafe { GetModuleHandleW(None) }.map_err(e2s)?;
        let content_hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("STATIC"),
                windows::core::w!("ehone-content-container"),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
                0,
                content_top,
                100,
                100,
                Some(main),
                None,
                Some(HINSTANCE(hinst.0)),
                None,
            )
        }
        .map_err(e2s)?;

        let udf = default_udf_dir();
        std::fs::create_dir_all(&udf).map_err(e2s)?;
        let env = unsafe { create_environment(&udf.to_string_lossy()) }?;

        let eng = Engine {
            main_hwnd: main,
            content_hwnd,
            env,
            private_env: None,
            private_dir: None,
            tabs: HashMap::new(),
            sink: Rc::new(RefCell::new(sink)),
            permission_decisions: Rc::new(RefCell::new(HashMap::new())),
            downloads: Rc::new(RefCell::new(HashMap::new())),
            download_dir: Rc::new(RefCell::new(String::new())),
            top: content_top,
        };
        eng.apply_layout();
        eng.show_container(false);
        Ok(eng)
    }

    fn ensure_private_env(&mut self) -> Result<ICoreWebView2Environment, String> {
        if let Some(e) = &self.private_env {
            return Ok(e.clone());
        }
        let dir = private_udf_dir();
        std::fs::create_dir_all(&dir).map_err(e2s)?;
        let env = unsafe { create_environment(&dir.to_string_lossy()) }?;
        self.private_env = Some(env.clone());
        self.private_dir = Some(dir);
        Ok(env)
    }

    pub fn private_udf(&self) -> Option<String> {
        self.private_dir.as_ref().map(|p| p.to_string_lossy().to_string())
    }

    pub fn set_download_dir(&self, dir: &str) { *self.download_dir.borrow_mut() = dir.trim().to_string(); }

    pub fn download_action(&self, id: &str, action: &str) -> Result<(), String> {
        let op = self.downloads.borrow().get(id).cloned().ok_or_else(|| format!("download {id} not found"))?;
        match action {
            "pause" => unsafe { op.Pause() }.map_err(e2s),
            "resume" => unsafe { op.Resume() }.map_err(e2s),
            "cancel" => unsafe { op.Cancel() }.map_err(e2s),
            _ => Err(format!("unknown download action {action}")),
        }
    }

    pub fn set_permission_decision(&self, origin: &str, feature: &str, decision: &str) {
        let key = format!("{}|{}", feature, origin.to_ascii_lowercase());
        let mut m = self.permission_decisions.borrow_mut();
        if decision == "allow" || decision == "deny" { m.insert(key, decision.to_string()); } else { m.remove(&key); }
    }

    pub fn default_udf(&self) -> String { default_udf_dir().to_string_lossy().to_string() }

    pub fn find_native_supported(&self) -> bool {
        self.env.cast::<ICoreWebView2Environment15>().is_ok()
    }

    fn show_container(&self, visible: bool) {
        unsafe {
            let _ = ShowWindow(self.content_hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    }

    fn apply_layout(&self) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.main_hwnd, &mut rc);
        }
        let w = (rc.right - rc.left).max(0);
        let h = ((rc.bottom - rc.top) - self.top).max(0);
        unsafe {
            let _ = SetWindowPos(
                self.content_hwnd,
                Some(HWND_TOP),
                0,
                self.top,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        let mut cc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.content_hwnd, &mut cc);
        }
        for t in self.tabs.values() {
            unsafe {
                let _ = t.controller.SetBounds(cc);
            }
        }
    }

    pub fn resize(&mut self) {
        self.apply_layout();
    }

    pub fn set_content_top(&mut self, top: i32) {
        self.top = top;
    }

    pub fn content_hwnd(&self) -> isize {
        self.content_hwnd.0 as isize
    }

    pub fn has_tab(&self, id: u64) -> bool {
        self.tabs.contains_key(&id)
    }

    /// Create a hidden CoreWebView2Controller for a normal web tab.
    pub fn new_tab(&mut self, id: u64) -> Result<(), String> {
        self.new_tab_impl(id, false)
    }

    /// Create a web tab in the app-session private environment (separate UDF).
    pub fn new_private_tab(&mut self, id: u64) -> Result<(), String> {
        self.new_tab_impl(id, true)
    }

    fn new_tab_impl(&mut self, id: u64, private_: bool) -> Result<(), String> {
        if self.tabs.contains_key(&id) {
            return Ok(());
        }
        let env = if private_ { self.ensure_private_env()? } else { self.env.clone() };
        self.create_tab_controller(id, &env, private_)
    }

    fn create_tab_controller(&mut self, id: u64, env: &ICoreWebView2Environment, private_: bool) -> Result<(), String> {
        let controller = unsafe { create_controller(env, self.content_hwnd)? };
        let webview = unsafe { controller.CoreWebView2() }.map_err(e2s)?;

        unsafe {
            if let Ok(s) = webview.Settings() {
                // Default menus stay enabled; ContextMenuRequested records target info and lets
                // WebView2 render its native context-sensitive menu.
                let _ = s.SetAreDefaultContextMenusEnabled(true);
                let _ = s.SetAreDevToolsEnabled(true);
                let _ = s.SetAreHostObjectsAllowed(false);
                let _ = s.SetIsWebMessageEnabled(false);
                let _ = s.SetIsStatusBarEnabled(false);
                let _ = s.SetAreDefaultScriptDialogsEnabled(true);
                let _ = s.SetIsScriptEnabled(true);
                if let Ok(s2) = s.cast::<ICoreWebView2Settings2>() {
                    let ua = wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) EhoneBrowser/3.0");
                    let _ = s2.SetUserAgent(PCWSTR(ua.as_ptr()));
                }
            }
        }

        let mut token = 0i64;
        let sink_title = self.sink.clone();
        unsafe {
            webview
                .add_DocumentTitleChanged(
                    &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _a| {
                        if let Some(s) = sender {
                            let mut p = PWSTR::null();
                            let _ = unsafe { s.DocumentTitle(&mut p) };
                            let t = unsafe { pwstr_to_string(p) };
                            (sink_title.borrow_mut())(id, TabEvent::TitleChanged(t));
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(e2s)?;
        }

        let mut token = 0i64;
        let sink_src = self.sink.clone();
        unsafe {
            webview
                .add_SourceChanged(
                    &SourceChangedEventHandler::create(Box::new(move |sender, _a| {
                        if let Some(s) = sender {
                            let mut p = PWSTR::null();
                            let _ = unsafe { s.Source(&mut p) };
                            let u = unsafe { pwstr_to_string(p) };
                            (sink_src.borrow_mut())(id, TabEvent::UrlChanged(u));
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(e2s)?;
        }

        let mut token = 0i64;
        let sink_hist = self.sink.clone();
        unsafe {
            webview
                .add_HistoryChanged(
                    &HistoryChangedEventHandler::create(Box::new(move |sender, _a| {
                        if let Some(s) = sender {
                            let mut b = BOOL(0);
                            let mut f = BOOL(0);
                            let _ = unsafe { s.CanGoBack(&mut b) };
                            let _ = unsafe { s.CanGoForward(&mut f) };
                            (sink_hist.borrow_mut())(
                                id,
                                TabEvent::HistoryChanged {
                                    can_go_back: b.as_bool(),
                                    can_go_forward: f.as_bool(),
                                },
                            );
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(e2s)?;
        }

        let mut token = 0i64;
        let sink_start = self.sink.clone();
        unsafe {
            webview
                .add_NavigationStarting(
                    &NavigationStartingEventHandler::create(Box::new(move |_s, _a| {
                        (sink_start.borrow_mut())(id, TabEvent::LoadingStarted);
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(e2s)?;
        }

        let mut token = 0i64;
        let sink_done = self.sink.clone();
        unsafe {
            webview
                .add_NavigationCompleted(
                    &NavigationCompletedEventHandler::create(Box::new(move |sender, args| {
                        let mut ok = false;
                        if let Some(a) = args {
                            let mut b = BOOL(0);
                            let _ = unsafe { a.IsSuccess(&mut b) };
                            ok = b.as_bool();
                        }
                        (sink_done.borrow_mut())(id, TabEvent::LoadingCompleted(ok));
                        if let Some(s) = sender {
                            let mut b = BOOL(0);
                            let mut f = BOOL(0);
                            let _ = unsafe { s.CanGoBack(&mut b) };
                            let _ = unsafe { s.CanGoForward(&mut f) };
                            (sink_done.borrow_mut())(
                                id,
                                TabEvent::HistoryChanged {
                                    can_go_back: b.as_bool(),
                                    can_go_forward: f.as_bool(),
                                },
                            );
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(e2s)?;
        }

        let mut token = 0i64;
        let sink_newwin = self.sink.clone();
        unsafe {
            webview
                .add_NewWindowRequested(
                    &NewWindowRequestedEventHandler::create(Box::new(move |_sender, args| {
                        if let Some(a) = args {
                            let mut p = PWSTR::null();
                            let _ = unsafe { a.Uri(&mut p) };
                            let url = unsafe { pwstr_to_string(p) };
                            let _ = unsafe { a.SetHandled(true) };
                            let _unused_new_window = unsafe { a.NewWindow() };
                            (sink_newwin.borrow_mut())(id, TabEvent::NewWindowRequested(url, private_));
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(e2s)?;
        }

        // DownloadStarting: track the CoreWebView2DownloadOperation so pause/resume/cancel and
        // progress state come from the real download instead of a fake UI counter.
        let sink_dl = self.sink.clone();
        let dl_map = self.downloads.clone();
        let dl_dir = self.download_dir.clone();
        if let Ok(w4) = webview.cast::<ICoreWebView2_4>() {
            let mut token = 0i64;
            let _ = unsafe { w4.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(move |_s, args| {
                if let Some(a) = args {
                    if let Ok(op) = unsafe { a.DownloadOperation() } {
                        let did = format!("dl-{}", now_millis());
                        let (mut state, mut received, mut total, url, mut path) = read_download(&op);
                        let dd = dl_dir.borrow().clone();
                        if !dd.is_empty() && std::fs::create_dir_all(&dd).is_ok() {
                            if let Some(fname) = Path::new(&path).file_name() {
                                let dest = Path::new(&dd).join(fname);
                                let w = wide(&dest.to_string_lossy());
                                if unsafe { a.SetResultFilePath(PCWSTR(w.as_ptr())) }.is_ok() {
                                    path = dest.to_string_lossy().to_string();
                                }
                            }
                        }
                        let op_for_br = op.clone(); let sink_br = sink_dl.clone(); let id_br = did.clone();
                        let mut t1 = 0i64;
                        let _ = unsafe { op.add_BytesReceivedChanged(&BytesReceivedChangedEventHandler::create(Box::new(move |_s, _a| {
                            let (state, received, total, _url, path) = read_download(&op_for_br);
                            (sink_br.borrow_mut())(id, TabEvent::DownloadUpdate { id: id_br.clone(), state, received, total, path, private_ });
                            Ok(())
                        })), &mut t1) };
                        let op_for_st = op.clone(); let sink_st = sink_dl.clone(); let id_st = did.clone();
                        let mut t2 = 0i64;
                        let _ = unsafe { op.add_StateChanged(&StateChangedEventHandler::create(Box::new(move |_s, _a| {
                            let (state, received, total, _url, path) = read_download(&op_for_st);
                            (sink_st.borrow_mut())(id, TabEvent::DownloadUpdate { id: id_st.clone(), state, received, total, path, private_ });
                            Ok(())
                        })), &mut t2) };
                        dl_map.borrow_mut().insert(did.clone(), op);
                        (sink_dl.borrow_mut())(id, TabEvent::DownloadStarted { id: did, url, path, state, received, total, private_ });
                    }
                }
                Ok(())
            })), &mut token) };
        }

        // PermissionRequested: allow/deny from the persisted per-site decision. No stored decision = deny.
        let sink_perm = self.sink.clone();
        let pd = self.permission_decisions.clone();
        let mut perm_token = 0i64;
        unsafe {
            webview.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_sender, args| {
                    if let Some(a) = args {
                        let mut kind = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
                        let _ = unsafe { a.PermissionKind(&mut kind) };
                        let mut p = PWSTR::null();
                        let _ = unsafe { a.Uri(&mut p) };
                        let origin = permission_origin(&unsafe { pwstr_to_string(p) });
                        let feature = permission_kind_name(kind).to_string();
                        let key = format!("{}|{}", feature, origin);
                        let decision = pd.borrow().get(&key).cloned().unwrap_or_default();
                        let state = if decision == "allow" { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY };
                        let _ = unsafe { a.SetState(state) };
                        if !origin.is_empty() {
                            let eff = if decision == "allow" { "allow" } else { "deny" };
                            (sink_perm.borrow_mut())(id, TabEvent::PermissionRequested { origin, feature, decision: eff.to_string() });
                        }
                    }
                    Ok(())
                })),
                &mut perm_token,
            ).map_err(e2s)?;
        }

        // ContextMenuRequested: capture target metadata; default WebView2 menu remains available.
        // ICoreWebView2_11 is optional for older Runtime: a miss must not prevent tab creation.
        let sink_ctx = self.sink.clone();
        if let Ok(w11) = webview.cast::<ICoreWebView2_11>() {
            let mut token = 0i64;
            let _ = unsafe {
                w11.add_ContextMenuRequested(
                    &ContextMenuRequestedEventHandler::create(Box::new(move |_sender, args| {
                        if let Some(a) = args {
                            let info = read_context(&a);
                            let handled = (sink_ctx.borrow_mut())(id, TabEvent::ContextMenu(info));
                            if handled {
                                let _ = unsafe { a.SetHandled(true) };
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )
            };
        }

        // AcceleratorKeyPressed: browser shortcuts work while focus is inside a remote page.
        let mut token = 0i64;
        let sink_acc = self.sink.clone();
        unsafe {
            controller
                .add_AcceleratorKeyPressed(
                    &AcceleratorKeyPressedEventHandler::create(Box::new(move |_sender, args| {
                        if let Some(a) = args {
                            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                            let _ = unsafe { a.KeyEventKind(&mut kind) };
                            if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                                let mut vk = 0u32;
                                let _ = unsafe { a.VirtualKey(&mut vk) };
                                let ctrl = key_down(0x11);
                                let alt = key_down(0x12);
                                let shift = key_down(0x10);
                                let win = key_down(0x5B) || key_down(0x5C);
                                // Shortcut grammar rejects Win; don't reinterpret Win+<key> as a plain shortcut.
                                if !win {
                                    let handled = (sink_acc.borrow_mut())(id, TabEvent::Accelerator { vk, ctrl, alt, shift });
                                    if handled { let _ = unsafe { a.SetHandled(true) }; }
                                }
                            }
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(e2s)?;
        }

        // Native Find API (Runtime >= ICoreWebView2_28 / Environment15). QueryInterface, not version guess.
        let find = unsafe { webview.cast::<ICoreWebView2_28>() }
            .ok()
            .and_then(|w28| unsafe { w28.Find() }.ok());
        if let Some(f) = &find {
            let mut token = 0i64;
            let sink_mc = self.sink.clone();
            let _ = unsafe {
                f.add_MatchCountChanged(
                    &FindMatchCountChangedEventHandler::create(Box::new(move |sender, _| {
                        if let Some(f) = sender {
                            let (active, total) = read_find(&f);
                            (sink_mc.borrow_mut())(id, TabEvent::FindResult { active, total });
                        }
                        Ok(())
                    })),
                    &mut token,
                )
            };
            let mut token = 0i64;
            let sink_am = self.sink.clone();
            let _ = unsafe {
                f.add_ActiveMatchIndexChanged(
                    &FindActiveMatchIndexChangedEventHandler::create(Box::new(move |sender, _| {
                        if let Some(f) = sender {
                            let (active, total) = read_find(&f);
                            (sink_am.borrow_mut())(id, TabEvent::FindResult { active, total });
                        }
                        Ok(())
                    })),
                    &mut token,
                )
            };
        }

        let mut cc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.content_hwnd, &mut cc);
            let _ = controller.SetBounds(cc);
            let _ = controller.SetIsVisible(false);
        }
        self.tabs.insert(id, TabCtrl { controller, webview, find, private_ });
        Ok(())
    }

    pub fn navigate(&mut self, id: u64, url: &str) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let w = wide(url);
        unsafe { t.webview.Navigate(PCWSTR(w.as_ptr())) }.map_err(e2s)
    }

    /// None = show no controller (e.g. active tab is a React NewTab page).
    pub fn set_active(&mut self, id: Option<u64>) {
        self.show_container(id.is_some());
        for (tid, t) in self.tabs.iter() {
            let vis = Some(*tid) == id;
            unsafe {
                let _ = t.controller.SetIsVisible(vis);
            }
        }
        if let Some(id) = id {
            if let Some(t) = self.tabs.get(&id) {
                unsafe {
                    let _ = t.controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
        }
    }

    pub fn go_back(&mut self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        unsafe { t.webview.GoBack() }.map_err(e2s)
    }

    pub fn go_forward(&mut self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        unsafe { t.webview.GoForward() }.map_err(e2s)
    }

    pub fn reload(&mut self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        unsafe { t.webview.Reload() }.map_err(e2s)
    }

    pub fn stop(&mut self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        unsafe { t.webview.Stop() }.map_err(e2s)
    }

    pub fn open_devtools(&self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        unsafe { t.webview.OpenDevToolsWindow() }.map_err(e2s)
    }

    pub fn print_page(&self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let w16 = t.webview.cast::<ICoreWebView2_16>().map_err(|_| "当前 WebView2 Runtime 不支持打印 UI".to_string())?;
        unsafe { w16.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER) }.map_err(e2s)
    }

    pub fn print_to_pdf(&self, id: u64, path: &str) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let w7 = t.webview.cast::<ICoreWebView2_7>().map_err(e2s)?;
        let env6 = self.env.cast::<ICoreWebView2Environment6>().map_err(e2s)?;
        let settings = unsafe { env6.CreatePrintSettings() }.map_err(e2s)?;
        let p = wide(path);
        let res = PrintToPdfCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe { w7.PrintToPdf(PCWSTR(p.as_ptr()), &settings, &handler) }.map_err(webview2_com::Error::WindowsError)),
            Box::new(move |hr, ok| { hr?; if !ok { return Err(windows::core::Error::from(E_POINTER)); } Ok(()) }),
        );
        res.map_err(|e| format!("print_to_pdf: {e:?}"))?;
        Ok(())
    }

    pub fn set_zoom(&self, id: u64, zoom: f64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        unsafe { t.controller.SetZoomFactor(zoom) }.map_err(e2s)
    }

    pub fn zoom(&self, id: u64) -> Option<f64> {
        let t = self.tabs.get(&id)?;
        let mut z = 0.0f64;
        unsafe { t.controller.ZoomFactor(&mut z) }.ok()?;
        Some(z)
    }

    pub fn set_muted(&self, id: u64, muted: bool) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let w8 = t.webview.cast::<ICoreWebView2_8>().map_err(e2s)?;
        unsafe { w8.SetIsMuted(muted) }.map_err(e2s)
    }

    /// Read back WebView2's actual IsMuted flag (used by integration/selftest, not UI state).
    pub fn is_muted(&self, id: u64) -> Option<bool> {
        let t = self.tabs.get(&id)?;
        let w8 = t.webview.cast::<ICoreWebView2_8>().ok()?;
        let mut b = BOOL(0);
        unsafe { w8.IsMuted(&mut b) }.ok()?;
        Some(b.as_bool())
    }

    pub fn find_start(&self, id: u64, query: &str, case_sensitive: bool) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let find = t.find.as_ref().ok_or_else(|| "当前 WebView2 Runtime 不支持原生 Find API".to_string())?;
        if query.is_empty() {
            unsafe { find.Stop() }.map_err(e2s)?;
            return Ok(());
        }
        let env15 = self.env.cast::<ICoreWebView2Environment15>().map_err(|_| "当前 WebView2 Runtime 不支持原生 Find API".to_string())?;
        let options = unsafe { env15.CreateFindOptions() }.map_err(e2s)?;
        let q = wide(query);
        unsafe {
            options.SetFindTerm(PCWSTR(q.as_ptr())).map_err(e2s)?;
            options.SetIsCaseSensitive(case_sensitive).map_err(e2s)?;
            options.SetShouldHighlightAllMatches(true).map_err(e2s)?;
            options.SetShouldMatchWord(false).map_err(e2s)?;
            options.SetSuppressDefaultFindDialog(true).map_err(e2s)?;
        }
        let handler = FindStartCompletedHandler::create(Box::new(move |res| {
            if let Err(e) = res { eprintln!("find_start callback: {e:?}"); }
            Ok(())
        }));
        unsafe { find.Start(&options, &handler) }.map_err(e2s)
    }

    pub fn find_next(&self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let find = t.find.as_ref().ok_or_else(|| "当前 WebView2 Runtime 不支持原生 Find API".to_string())?;
        unsafe { find.FindNext() }.map_err(e2s)
    }

    pub fn find_previous(&self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let find = t.find.as_ref().ok_or_else(|| "当前 WebView2 Runtime 不支持原生 Find API".to_string())?;
        unsafe { find.FindPrevious() }.map_err(e2s)
    }

    pub fn find_stop(&self, id: u64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let find = t.find.as_ref().ok_or_else(|| "当前 WebView2 Runtime 不支持原生 Find API".to_string())?;
        unsafe { find.Stop() }.map_err(e2s)
    }

    /// Return the exact CoreWebView2 browsing-data bitmask for the user's selection.
    /// cache -> Cache Storage + disk cache only; cookies -> cookies only. Never ALL_PROFILE.
    pub fn browsing_data_kinds(cache: bool, cookies: bool) -> COREWEBVIEW2_BROWSING_DATA_KINDS {
        let mut kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(0);
        if cache { kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE; kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE; }
        if cookies { kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES; }
        kinds
    }

    /// Clear only the selected categories of the default profile via Profile2.ClearBrowsingData(kinds).
    pub fn clear_browsing_data(&self, cache: bool, cookies: bool) -> Result<bool, String> {
        let kinds = Self::browsing_data_kinds(cache, cookies);
        if kinds.0 == 0 { return Ok(false); }
        let Some(t) = self.tabs.values().find(|t| !t.private_) else { return Ok(false); };
        let w13 = t.webview.cast::<ICoreWebView2_13>().map_err(e2s)?;
        let profile = unsafe { w13.Profile() }.map_err(e2s)?;
        let p2 = profile.cast::<ICoreWebView2Profile2>().map_err(e2s)?;
        let res = ClearBrowsingDataCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| {
                unsafe { p2.ClearBrowsingData(kinds, &handler) }.map_err(webview2_com::Error::WindowsError)
            }),
            Box::new(move |hr| {
                hr?;
                Ok(())
            }),
        );
        res.map_err(|e| format!("clear_browsing_data: {e:?}"))?;
        Ok(true)
    }

    /// Test/verification probe: add a cookie to the default profile via CoreWebView2CookieManager.
    pub fn add_probe_cookie(&self, id: u64, name: &str, value: &str, domain: &str, path: &str) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let cm = unsafe { t.webview.cast::<ICoreWebView2_2>().map_err(e2s)?.CookieManager().map_err(e2s)? };
        let (n, v, d, pth) = (wide(name), wide(value), wide(domain), wide(path));
        let cookie = unsafe { cm.CreateCookie(PCWSTR(n.as_ptr()), PCWSTR(v.as_ptr()), PCWSTR(d.as_ptr()), PCWSTR(pth.as_ptr())) }.map_err(e2s)?;
        unsafe { cm.AddOrUpdateCookie(&cookie) }.map_err(e2s)
    }

    /// Test/verification probe: total cookies visible to the default profile for a URI.
    pub fn probe_cookie_count(&self, id: u64, uri: &str) -> Result<usize, String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        let cm = unsafe { t.webview.cast::<ICoreWebView2_2>().map_err(e2s)?.CookieManager().map_err(e2s)? };
        let u = wide(uri);
        let (tx, rx) = std::sync::mpsc::channel::<usize>();
        let res = GetCookiesCompletedHandler::wait_for_async_operation(
            Box::new(move |handler| unsafe { cm.GetCookies(PCWSTR(u.as_ptr()), &handler) }.map_err(webview2_com::Error::WindowsError)),
            Box::new(move |hr, list| {
                hr?;
                let list = list.ok_or_else(|| windows::core::Error::from(E_POINTER))?;
                let mut n = 0u32;
                unsafe { list.Count(&mut n) }?;
                let _ = tx.send(n as usize);
                Ok(())
            }),
        );
        res.map_err(|e| format!("probe_cookie_count: {e:?}"))?;
        rx.recv().map_err(e2s)
    }

    /// Copy Unicode text to the Windows clipboard (called on UI thread).
    pub fn clipboard_copy(&self, text: &str) -> Result<(), String> {
        let data: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = data.len() * std::mem::size_of::<u16>();
        let mut opened = false;
        for _ in 0..5 {
            if unsafe { OpenClipboard(None) }.is_ok() { opened = true; break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if !opened { return Err("无法打开剪贴板".to_string()); }
        let res = (|| -> Result<(), String> {
            unsafe { EmptyClipboard() }.map_err(e2s)?;
            let h = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes) }.map_err(e2s)?;
            let p = unsafe { GlobalLock(h) };
            if p.is_null() { return Err("GlobalLock failed".to_string()); }
            unsafe { std::ptr::copy_nonoverlapping(data.as_ptr() as *const u8, p as *mut u8, bytes) };
            let _ = unsafe { GlobalUnlock(h) };
            unsafe { SetClipboardData(13, Some(HANDLE(h.0))) }.map_err(e2s)?;
            Ok(())
        })();
        let _ = unsafe { CloseClipboard() };
        res
    }

    pub fn history_state(&self, id: u64) -> (bool, bool) {
        if let Some(t) = self.tabs.get(&id) {
            let mut b = BOOL(0);
            let mut f = BOOL(0);
            unsafe {
                let _ = t.webview.CanGoBack(&mut b);
                let _ = t.webview.CanGoForward(&mut f);
            }
            (b.as_bool(), f.as_bool())
        } else {
            (false, false)
        }
    }

    pub fn close_tab(&mut self, id: u64) {
        if let Some(t) = self.tabs.remove(&id) {
            unsafe {
                let _ = t.controller.Close();
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let tabs = std::mem::take(&mut self.tabs);
        for (_, t) in tabs {
            unsafe { let _ = t.controller.Close(); }
        }
        self.private_env.take();
        if let Some(dir) = self.private_dir.take() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

pub fn set_dpi_awareness() {
    // Tauri sets per-monitor DPI awareness for its own window; child HWND inherits.
}

#[allow(dead_code)]
fn _keep_imports_used(_: RECT) {}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsing_data_kinds_are_selected_not_all_profile() {
        let c = Engine::browsing_data_kinds(true, false);
        assert_eq!(c.0, COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0);
        assert_ne!(c.0 & COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0, COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0);
        let k = Engine::browsing_data_kinds(false, true);
        assert_eq!(k.0, COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0);
        assert_ne!(k.0, COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_PROFILE.0);
        let both = Engine::browsing_data_kinds(true, true);
        assert_eq!(both.0, COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0);
        assert_eq!(Engine::browsing_data_kinds(false, false).0, 0);
    }

    #[test]
    fn permission_origin_and_kind_names_are_stable() {
        assert_eq!(permission_origin("https://Example.com:8443/a?b#c"), "https://example.com:8443");
        assert_eq!(permission_origin("file:///C:/x"), "");
        assert_eq!(permission_kind_name(COREWEBVIEW2_PERMISSION_KIND_CAMERA), "camera");
        assert_eq!(permission_kind_by_name("camera"), Some(COREWEBVIEW2_PERMISSION_KIND_CAMERA));
        assert_eq!(permission_kind_name(COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION), "geolocation");
    }
}
