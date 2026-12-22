//! ehone-engine — the ONLY unsafe boundary for WebView2 COM.
//!
//! S1: minimal TabEngine adapter for the "最小可用壳" gate.
//! ADR-001 decision B: a Tauri window shell + direct CoreWebView2Controller per
//! web tab in a child-HWND container. Main Tauri webview never touches this crate.
//! Single-thread rule: all calls must come from the Tauri main (UI) thread.
#![deny(unsafe_op_in_unsafe_fn)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    DocumentTitleChangedEventHandler, HistoryChangedEventHandler, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, SourceChangedEventHandler,
};
use windows::core::{BOOL, Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_POINTER, HINSTANCE, HWND, RECT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClientRect, SetWindowPos, ShowWindow, HWND_TOP, SWP_NOACTIVATE, SWP_SHOWWINDOW,
    SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPCHILDREN, WS_VISIBLE,
};

/// Events the engine reports for a tab (all delivered on the UI thread).
#[derive(Debug, Clone)]
pub enum TabEvent {
    TitleChanged(String),
    UrlChanged(String),
    LoadingStarted,
    LoadingCompleted(bool),
    HistoryChanged { can_go_back: bool, can_go_forward: bool },
    NewWindowRequested(String),
}

pub type EventSink = Box<dyn FnMut(u64, TabEvent)>;

struct TabCtrl {
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
}

pub struct Engine {
    main_hwnd: HWND,
    content_hwnd: HWND,
    env: ICoreWebView2Environment,
    tabs: HashMap<u64, TabCtrl>,
    sink: Rc<RefCell<EventSink>>,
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
        String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len))
    }
}

fn e2s(e: impl std::fmt::Debug) -> String {
    format!("{e:?}")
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

unsafe fn create_environment(udf: &str) -> Result<ICoreWebView2Environment, String> {
    let udf_w = wide(udf);
    let slot: Rc<RefCell<Option<ICoreWebView2Environment>>> = Rc::new(RefCell::new(None));
    let slot2 = slot.clone();
    let res = CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            let opts = webview2_com::CoreWebView2EnvironmentOptions::default();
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
            tabs: HashMap::new(),
            sink: Rc::new(RefCell::new(sink)),
            top: content_top,
        };
        eng.apply_layout();
        eng.show_container(false);
        Ok(eng)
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

    /// Create a hidden CoreWebView2Controller for a web tab.
    pub fn new_tab(&mut self, id: u64) -> Result<(), String> {
        if self.tabs.contains_key(&id) {
            return Ok(());
        }
        let controller = unsafe { create_controller(&self.env, self.content_hwnd)? };
        let webview = unsafe { controller.CoreWebView2() }.map_err(e2s)?;

        unsafe {
            if let Ok(s) = webview.Settings() {
                let _ = s.SetAreDefaultContextMenusEnabled(false);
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
                            let _ = s.DocumentTitle(&mut p);
                            let t = pwstr_to_string(p);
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
                            let _ = s.Source(&mut p);
                            let u = pwstr_to_string(p);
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
                            let _ = s.CanGoBack(&mut b);
                            let _ = s.CanGoForward(&mut f);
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
                            let _ = a.IsSuccess(&mut b);
                            ok = b.as_bool();
                        }
                        (sink_done.borrow_mut())(id, TabEvent::LoadingCompleted(ok));
                        if let Some(s) = sender {
                            let mut b = BOOL(0);
                            let mut f = BOOL(0);
                            let _ = s.CanGoBack(&mut b);
                            let _ = s.CanGoForward(&mut f);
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
                            let _ = a.Uri(&mut p);
                            let url = pwstr_to_string(p);
                            let _ = a.SetHandled(true);
                            // If a CoreWebView2 (NewWindow) is provided we simply drop it: we open the URI as a tab.
                            let _unused_new_window = a.NewWindow();
                            (sink_newwin.borrow_mut())(id, TabEvent::NewWindowRequested(url));
                        }
                        Ok(())
                    })),
                    &mut token,
                )
                .map_err(e2s)?;
        }

        let mut cc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.content_hwnd, &mut cc);
            let _ = controller.SetBounds(cc);
            let _ = controller.SetIsVisible(false);
        }
        self.tabs.insert(id, TabCtrl { controller, webview });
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

    pub fn set_zoom(&self, id: u64, zoom: f64) -> Result<(), String> {
        let t = self.tabs.get(&id).ok_or_else(|| format!("no tab {id}"))?;
        unsafe { t.controller.SetZoomFactor(zoom) }.map_err(e2s)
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

pub fn set_dpi_awareness() {
    // Tauri sets per-monitor DPI awareness for its own window; child HWND inherits.
    // This hook is intentionally a no-op for S1; kept so src-tauri doesn't reach
    // into windows APIs directly.
}

#[allow(dead_code)]
fn _keep_imports_used(_: RECT) {}
