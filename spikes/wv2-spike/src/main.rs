#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Ehone Browser 3.0 — S0 WebView2 capability spike (runnable evidence, NOT product code).
//!
//! Proves the ADR-001 **B** route on the target machine:
//!   * a Tauri 2 main window (wry-managed WebView2 = trusted chrome context)
//!   * 1 direct CoreWebView2Controller in a child-HWND container (content)
//!   * 1 borderless WS_POPUP window with its own CoreWebView2Controller (overlay)
//!   * a private CoreWebView2Environment with its own User Data Folder (private UDF)
//!   * DownloadStarting -> SetResultFilePath / SetHandled / state events
//!   * PermissionRequested -> GetDeferral -> (main thread) SetState(ALLOW) -> Complete
//!
//! S0 only. Contains no browser business logic.

use std::cell::RefCell;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use tauri::Manager;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    BytesReceivedChangedEventHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DocumentTitleChangedEventHandler,
    DownloadStartingEventHandler, GetCookiesCompletedHandler, NavigationCompletedEventHandler,
    PermissionRequestedEventHandler, StateChangedEventHandler,
};
use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::{E_POINTER, HINSTANCE, HWND, LRESULT, LPARAM, RECT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

static START: OnceLock<Instant> = OnceLock::new();
static LOG_PATH: OnceLock<PathBuf> = OnceLock::new();
static OUT_ROOT: OnceLock<PathBuf> = OnceLock::new();

macro_rules! slog {
    ($($arg:tt)*) => {{
        log_line(&format!($($arg)*));
    }};
}

fn log_line(msg: &str) {
    let t = START.get().map(|s| s.elapsed().as_millis()).unwrap_or(0);
    let line = format!("[+{:>6}ms] {}\n", t, msg);
    if let Some(p) = LOG_PATH.get() {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(p) {
            let _ = f.write_all(line.as_bytes());
        }
    }
    let _ = std::io::stdout().write_all(line.as_bytes());
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn pwstr_to_string(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *p.0.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p.0, len))
}

fn file_url(p: &Path) -> String {
    format!("file:///{}", p.to_string_lossy().replace('\\', "/"))
}

fn count_tree(p: &Path) -> (usize, u64) {
    let mut n = 0usize;
    let mut bytes = 0u64;
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten() {
            let meta = e.metadata();
            if let Ok(m) = meta {
                if m.is_dir() {
                    let (a, b) = count_tree(&e.path());
                    n += a;
                    bytes += b;
                } else {
                    n += 1;
                    bytes += m.len();
                }
            }
        }
    }
    (n, bytes)
}

struct PendingPermission {
    args: ICoreWebView2PermissionRequestedEventArgs,
    args2: ICoreWebView2PermissionRequestedEventArgs2,
    deferral: ICoreWebView2Deferral,
}

thread_local! {
    static PENDING_PERMISSION: RefCell<Option<PendingPermission>> = RefCell::new(None);
    static KEEP: RefCell<Option<SpikeKeep>> = RefCell::new(None);
}

struct SpikeKeep {
    _env_default: ICoreWebView2Environment,
    _content_ctrl: ICoreWebView2Controller,
    _content_wv: ICoreWebView2,
    _overlay_ctrl: ICoreWebView2Controller,
    _overlay_wv: ICoreWebView2,
    _overlay_hwnd: HWND,
    _container: HWND,
}

unsafe fn create_environment(udf: &str) -> Result<ICoreWebView2Environment, String> {
    let udf_w = wide(udf);
    let slot: Rc<RefCell<Option<ICoreWebView2Environment>>> = Rc::new(RefCell::new(None));
    let slot2 = slot.clone();
    let res = CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            let opts = webview2_com::CoreWebView2EnvironmentOptions::default();
            let opts_iface: ICoreWebView2EnvironmentOptions = opts.into();
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                PCWSTR(udf_w.as_ptr()),
                &opts_iface,
                &handler,
            )
            .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, env| {
            hr?;
            *slot2.borrow_mut() = Some(env.ok_or_else(|| windows::core::Error::from(E_POINTER))?);
            Ok(())
        }),
    );
    res.map_err(|e| format!("create_environment wait: {e:?}"))?;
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
            env2.CreateCoreWebView2Controller(hwnd, &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, ctrl| {
            hr?;
            *slot2.borrow_mut() = Some(ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER))?);
            Ok(())
        }),
    );
    res.map_err(|e| format!("create_controller wait: {e:?}"))?;
    let taken = slot.borrow_mut().take();
    taken.ok_or_else(|| "no controller".to_string())
}

unsafe fn set_bounds_from_client(ctrl: &ICoreWebView2Controller, hwnd: HWND) {
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let _ = ctrl.SetBounds(rc);
}

unsafe fn cookie_set(cm: &ICoreWebView2CookieManager, name: &str, value: &str) {
    let n = wide(name);
    let v = wide(value);
    let d = wide("spike.ehone.test");
    let p = wide("/");
    match cm.CreateCookie(
        PCWSTR(n.as_ptr()),
        PCWSTR(v.as_ptr()),
        PCWSTR(d.as_ptr()),
        PCWSTR(p.as_ptr()),
    ) {
        Ok(c) => {
            let r = cm.AddOrUpdateCookie(&c);
            slog!("COOKIE_SET name={} ok={}", name, r.is_ok());
        }
        Err(e) => slog!("COOKIE_SET name={} create_err={:?}", name, e),
    }
}

unsafe fn cookie_count(cm: &ICoreWebView2CookieManager, uri: &str) -> Option<u32> {
    let uri_w = wide(uri);
    let cm2 = cm.clone();
    let slot: Rc<RefCell<Option<u32>>> = Rc::new(RefCell::new(None));
    let slot2 = slot.clone();
    let res = GetCookiesCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            cm2.GetCookies(PCWSTR(uri_w.as_ptr()), &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, list| {
            hr?;
            if let Some(l) = list {
                let mut n = 0u32;
                let _ = l.Count(&mut n);
                *slot2.borrow_mut() = Some(n);
            }
            Ok(())
        }),
    );
    res.ok()?;
    let taken = slot.borrow_mut().take();
    taken
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn cookie_names(cm: &ICoreWebView2CookieManager, uri: &str) -> Vec<String> {
    let uri_w = wide(uri);
    let cm2 = cm.clone();
    let slot: Rc<RefCell<Option<Vec<String>>>> = Rc::new(RefCell::new(None));
    let slot2 = slot.clone();
    let res = GetCookiesCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| {
            cm2.GetCookies(PCWSTR(uri_w.as_ptr()), &handler)
                .map_err(webview2_com::Error::WindowsError)
        }),
        Box::new(move |hr, list| {
            hr?;
            let mut names: Vec<String> = Vec::new();
            if let Some(l) = list {
                let mut n = 0u32;
                let _ = l.Count(&mut n);
                for i in 0..n {
                    if let Ok(c) = l.GetValueAtIndex(i) {
                        let mut nm = PWSTR::null();
                        let _ = c.Name(&mut nm);
                        names.push(pwstr_to_string(nm));
                    }
                }
            }
            *slot2.borrow_mut() = Some(names);
            Ok(())
        }),
    );
    if res.is_err() {
        return Vec::new();
    }
    let v = slot.borrow_mut().take();
    v.unwrap_or_default()
}

fn class_name_of(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    if n <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..n as usize])
}

fn run_spike(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let out = OUT_ROOT.get().unwrap().clone();
    let main_window = app.get_webview_window("main").ok_or("main window missing")?;
    let _ = main_window.show();
    let _ = main_window.set_focus();

    // ---- Runtime version (GetAvailableCoreWebView2BrowserVersionString) ----
    unsafe {
        let mut pv = PWSTR::null();
        match GetAvailableCoreWebView2BrowserVersionString(PCWSTR::null(), &mut pv) {
            Ok(()) => slog!("RUNTIME_VERSION {}", pwstr_to_string(pv)),
            Err(e) => slog!("RUNTIME_VERSION_ERR {:?}", e),
        }
    }

    let main_hwnd = main_window.hwnd()?;
    slog!("MAIN_HWND 0x{:X}", main_hwnd.0 as usize);
    slog!("MAIN_WEBVIEW_MANAGED_BY wry (tauri main window)");

    let mut rc = RECT::default();
    unsafe { let _ = GetClientRect(main_hwnd, &mut rc); }
    let cw = rc.right - rc.left;
    let ch = rc.bottom - rc.top;
    slog!("MAIN_CLIENT {}x{}", cw, ch);

    let content_top = 128i32;
    let content_h = (ch - content_top).max(100);

    // ---- content container: plain Win32 child HWND (STATIC) ----
    let hinst = unsafe { GetModuleHandleW(None)? };
    let container = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            windows::core::w!("STATIC"),
            windows::core::w!("ehone-content-container"),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN,
            0,
            content_top,
            cw,
            content_h,
            Some(main_hwnd),
            None,
            Some(HINSTANCE(hinst.0)),
            None,
        )?
    };
    unsafe {
        let _ = SetWindowPos(
            container,
            Some(HWND_TOP),
            0,
            content_top,
            cw,
            content_h,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
    }
    slog!("CONTENT_CONTAINER_HWND 0x{:X} class={}", container.0 as usize, class_name_of(container));

    // ---- default environment + content controller ----
    let default_udf = out.join("default-udf");
    fs::create_dir_all(&default_udf)?;
    let env_default = unsafe { create_environment(&default_udf.to_string_lossy()) }?;
    slog!("ENV_DEFAULT_READY udf={}", default_udf.display());

    let content_ctrl = unsafe { create_controller(&env_default, container) }?;
    let content_wv = unsafe { content_ctrl.CoreWebView2()? };
    slog!("CONTENT_CONTROLLER_READY");

    unsafe {
        if let Ok(s) = content_wv.Settings() {
            let _ = s.SetAreDefaultContextMenusEnabled(false);
            let _ = s.SetAreDevToolsEnabled(true);
            let _ = s.SetAreHostObjectsAllowed(false);
            let _ = s.SetIsWebMessageEnabled(false);
            let _ = s.SetIsStatusBarEnabled(false);
            let _ = s.SetAreDefaultScriptDialogsEnabled(true);
            let _ = s.SetIsScriptEnabled(true);
            if let Ok(s2) = s.cast::<ICoreWebView2Settings2>() {
                let ua = wide("Mozilla/5.0 (Windows NT 10.0; Win64; x64) EhoneBrowser/3.0 S0Spike");
                let _ = s2.SetUserAgent(PCWSTR(ua.as_ptr()));
            }
        }
        set_bounds_from_client(&content_ctrl, container);
        let _ = content_ctrl.SetIsVisible(true);
    }
    slog!("CONTENT_CONTROLLER_VISIBLE bounds=client({}x{})", cw, content_h);

    // ---- events on content webview ----
    unsafe {
        let mut token = 0i64;
        let r = content_wv.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |sender, _args| {
                if let Some(s) = sender {
                    let mut t = PWSTR::null();
                    let _ = s.DocumentTitle(&mut t);
                    slog!("EVENT DocumentTitleChanged: {:?}", pwstr_to_string(t));
                }
                Ok(())
            })),
            &mut token,
        );
        slog!("SUBSCRIBE DocumentTitleChanged ok={}", r.is_ok());

        let mut token = 0i64;
        let r = content_wv.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_sender, args| {
                if let Some(a) = args {
                    let mut ok = windows::core::BOOL(0);
                    let _ = a.IsSuccess(&mut ok);
                    let mut st = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    let _ = a.WebErrorStatus(&mut st);
                    slog!("EVENT NavigationCompleted: isSuccess={} webErrorStatus={}", ok.as_bool(), st.0);
                }
                Ok(())
            })),
            &mut token,
        );
        slog!("SUBSCRIBE NavigationCompleted ok={}", r.is_ok());

        // DownloadStarting lives on ICoreWebView2_4 (QueryInterface cast).
        match content_wv.cast::<ICoreWebView2_4>() {
            Ok(wv4) => {
                let dl_target = out.join("downloads").join("ehone-s0-spike-download.txt");
                let dl_target_str = dl_target.to_string_lossy().to_string();
                let mut token = 0i64;
                let r = wv4.add_DownloadStarting(
                    &DownloadStartingEventHandler::create(Box::new(move |_sender, args| {
                        let Some(args) = args else { return Ok(()) };
                        let mut rp = PWSTR::null();
                        let _ = args.ResultFilePath(&mut rp);
                        slog!("EVENT DownloadStarting: default_result_file_path={:?}", pwstr_to_string(rp));
                        let w = wide(&dl_target_str);
                        let a1 = args.SetResultFilePath(PCWSTR(w.as_ptr()));
                        let a2 = args.SetHandled(true);
                        let a3 = args.SetCancel(false);
                        slog!("EVENT DownloadStarting: SetResultFilePath ok={} SetHandled(true) ok={} SetCancel(false) ok={}",
                              a1.is_ok(), a2.is_ok(), a3.is_ok());
                        match args.DownloadOperation() {
                            Ok(op) => {
                                let mut t2 = 0i64;
                                let dlts_sc = dl_target_str.clone();
                                let rr = op.add_StateChanged(
                                    &StateChangedEventHandler::create(Box::new(move |sender, _a| {
                                        if let Some(s) = sender {
                                            let mut st = COREWEBVIEW2_DOWNLOAD_STATE::default();
                                            let _ = s.State(&mut st);
                                            let mut b = 0i64;
                                            let _ = s.BytesReceived(&mut b);
                                            let mut tt = 0i64;
                                            let _ = s.TotalBytesToReceive(&mut tt);
                                            let stn = match st.0 { 0 => "IN_PROGRESS", 1 => "INTERRUPTED", 2 => "COMPLETED", _ => "OTHER" };
                                            slog!("EVENT DownloadOperation.StateChanged: state={} ({}) bytes={} total={}", st.0, stn, b, tt);
                                            if st.0 == 2 {
                                                let exists = std::path::Path::new(&dlts_sc).exists();
                                                let bytes = std::fs::metadata(&dlts_sc).map(|m| m.len()).unwrap_or(0);
                                                slog!("DOWNLOAD_COMPLETED_FILE_EXISTS={} path={:?} bytes={}", exists, dlts_sc, bytes);
                                            }
                                        }
                                        Ok(())
                                    })),
                                    &mut t2,
                                );
                                slog!("SUBSCRIBE DownloadOperation.StateChanged ok={}", rr.is_ok());
                                let mut t3 = 0i64;
                                let rr3 = op.add_BytesReceivedChanged(
                                    &BytesReceivedChangedEventHandler::create(Box::new(move |sender, _a| {
                                        if let Some(s) = sender {
                                            let mut b = 0i64;
                                            let _ = s.BytesReceived(&mut b);
                                            slog!("EVENT DownloadOperation.BytesReceivedChanged: bytes={}", b);
                                        }
                                        Ok(())
                                    })),
                                    &mut t3,
                                );
                                slog!("SUBSCRIBE DownloadOperation.BytesReceivedChanged ok={}", rr3.is_ok());
                            }
                            Err(e) => slog!("DownloadOperation() err={:?}", e),
                        }
                        Ok(())
                    })),
                    &mut token,
                );
                slog!("SUBSCRIBE DownloadStarting (ICoreWebView2_4) ok={}", r.is_ok());
            }
            Err(e) => slog!("CAST ICoreWebView2_4 FAILED {:?}", e),
        }

        // PermissionRequested (base ICoreWebView2) -> deferral.
        let app_handle_perm = app.handle().clone();
        let mut token = 0i64;
        let r = content_wv.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                let _ = args.Uri(&mut uri);
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                let _ = args.PermissionKind(&mut kind);
                slog!("EVENT PermissionRequested: kind={} uri={:?}", kind.0, pwstr_to_string(uri));
                let args2 = match args.cast::<ICoreWebView2PermissionRequestedEventArgs2>() {
                    Ok(a) => a,
                    Err(e) => { slog!("EVENT PermissionRequested: args2 cast FAILED {:?}", e); return Ok(()); }
                };
                if let Ok(args3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                    let _ = args3.SetSavesInProfile(false);
                }
                match args.GetDeferral() {
                    Ok(deferral) => {
                        PENDING_PERMISSION.with(|p| {
                            *p.borrow_mut() = Some(PendingPermission { args: args.clone(), args2: args2.clone(), deferral });
                        });
                        slog!("EVENT PermissionRequested: GetDeferral OK -> handler returns WITHOUT answering (deferred)");
                        let ah = app_handle_perm.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(1500));
                            let _ = ah.run_on_main_thread(move || {
                                PENDING_PERMISSION.with(|p| {
                                    if let Some(pend) = p.borrow_mut().take() {
                                        let r1 = pend.args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                                        let r2 = pend.args2.SetHandled(true);
                                        let r3 = pend.deferral.Complete();
                                        slog!("EVENT PermissionRequested: deferred answer after 1500ms -> SetState(ALLOW) ok={} SetHandled(true) ok={} Deferral.Complete() ok={}",
                                              r1.is_ok(), r2.is_ok(), r3.is_ok());
                                    }
                                });
                            });
                        });
                    }
                    Err(e) => slog!("EVENT PermissionRequested: GetDeferral FAILED {:?}", e),
                }
                Ok(())
            })),
            &mut token,
        );
        slog!("SUBSCRIBE PermissionRequested ok={}", r.is_ok());
    }

    // ---- navigate content ----
    let page = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join("spike-page.html");
    let page_url = file_url(&page);
    {
        let w = wide(&page_url);
        let r = unsafe { content_wv.Navigate(PCWSTR(w.as_ptr())) };
        slog!("CONTENT_NAVIGATE {} ok={}", page_url, r.is_ok());
    }

    // ---- private UDF environment: separate CoreWebView2Environment + UDF ----
    let private_udf = out.join(format!("private-udf-{}", std::process::id()));
    fs::create_dir_all(&private_udf)?;
    let env_private = unsafe { create_environment(&private_udf.to_string_lossy()) }?;
    slog!("ENV_PRIVATE_READY udf={}", private_udf.display());

    let priv_container = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            windows::core::w!("STATIC"),
            windows::core::w!("ehone-private-container"),
            WS_CHILD,
            0,
            0,
            1,
            1,
            Some(main_hwnd),
            None,
            Some(HINSTANCE(hinst.0)),
            None,
        )?
    };
    let private_ctrl = unsafe { create_controller(&env_private, priv_container) }?;
    let private_wv = unsafe { private_ctrl.CoreWebView2()? };
    unsafe { let _ = private_ctrl.SetIsVisible(false); }
    slog!("PRIVATE_CONTROLLER_READY (hidden, separate environment)");

    // UDF evidence: both UDF directories were created by WebView2 and are distinct.
    let (dn, db) = count_tree(&default_udf);
    let (pn, pb) = count_tree(&private_udf);
    slog!("UDF_STATS default_files={} default_bytes={} private_files={} private_bytes={}", dn, db, pn, pb);
    slog!("UDF_PATHS default={} private={}", default_udf.display(), private_udf.display());

    // Cookie isolation: cookie managers are per-environment.
    unsafe {
        match (content_wv.cast::<ICoreWebView2_2>(), private_wv.cast::<ICoreWebView2_2>()) {
            (Ok(w2), Ok(p2)) => match (w2.CookieManager(), p2.CookieManager()) {
                (Ok(cm_def), Ok(cm_priv)) => {
                    slog!("COOKIE_COUNTS initial: default={:?} private={:?}",
                        cookie_count(&cm_def, "https://spike.ehone.test/"),
                        cookie_count(&cm_priv, "https://spike.ehone.test/"));
                    cookie_set(&cm_def, "ehone_public", "1");
                    slog!("COOKIE_AFTER_DEFAULT_SET counts default={:?} private={:?} default_names={:?} private_names={:?}",
                        cookie_count(&cm_def, "https://spike.ehone.test/"),
                        cookie_count(&cm_priv, "https://spike.ehone.test/"),
                        cookie_names(&cm_def, "https://spike.ehone.test/"),
                        cookie_names(&cm_priv, "https://spike.ehone.test/"));
                    cookie_set(&cm_priv, "ehone_private", "1");
                    let dn2 = cookie_names(&cm_def, "https://spike.ehone.test/");
                    let pn2 = cookie_names(&cm_priv, "https://spike.ehone.test/");
                    slog!("COOKIE_NAMES_FINAL default={:?} private={:?}", dn2, pn2);
                    slog!("COOKIE_ISOLATION_VERDICT default_has_private_cookie={} private_has_public_cookie={}",
                        dn2.iter().any(|x| x == "ehone_private"), pn2.iter().any(|x| x == "ehone_public"));
                }
                _ => slog!("COOKIE_MANAGER_FAILED"),
            },
            _ => slog!("COOKIE_CAST_FAILED"),
        }
    }

    // ---- private UDF cleanup (exit-time removal proof) ----
    unsafe {
        let _ = private_ctrl.Close();
    }
    drop(private_wv);
    drop(private_ctrl);
    drop(env_private);
    std::thread::sleep(Duration::from_millis(300));
    let mut removed = false;
    for _ in 0..10 {
        match fs::remove_dir_all(&private_udf) {
            Ok(()) => { removed = true; break; }
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    }
    slog!("PRIVATE_UDF_DELETE_ATTEMPT ok={} exists_after={}", removed, private_udf.exists());

    // ---- overlay popup: own WS_POPUP window + own CoreWebView2Controller ----
    let hinst2 = unsafe { GetModuleHandleW(None)? };
    let cls = windows::core::w!("EhoneSpikeOverlayWindow");
    unsafe {
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: HINSTANCE(hinst2.0),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);
    }
    let mut wr = RECT::default();
    unsafe { let _ = GetWindowRect(main_hwnd, &mut wr); }
    let ov_x = wr.left + 300;
    let ov_y = wr.top + 230;
    let ov_w = 640i32;
    let ov_h = 240i32;
    let overlay_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            cls,
            windows::core::w!("Ehone S0 overlay popup"),
            WS_POPUP | WS_VISIBLE,
            ov_x,
            ov_y,
            ov_w,
            ov_h,
            Some(main_hwnd),
            None,
            Some(HINSTANCE(hinst2.0)),
            None,
        )?
    };
    unsafe {
        let _ = SetWindowPos(overlay_hwnd, Some(HWND_TOPMOST), ov_x, ov_y, ov_w, ov_h, SWP_SHOWWINDOW | SWP_NOACTIVATE);
    }
    let overlay_ctrl = unsafe { create_controller(&env_default, overlay_hwnd) }?;
    let overlay_wv = unsafe { overlay_ctrl.CoreWebView2()? };
    unsafe {
        set_bounds_from_client(&overlay_ctrl, overlay_hwnd);
        let _ = overlay_ctrl.SetIsVisible(true);
    }
    let over_page = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets").join("overlay.html");
    let over_url = file_url(&over_page);
    {
        let w = wide(&over_url);
        let r = unsafe { overlay_wv.Navigate(PCWSTR(w.as_ptr())) };
        slog!("OVERLAY_NAVIGATE {} ok={}", over_url, r.is_ok());
    }
    slog!("OVERLAY_CREATED hwnd=0x{:X} pos=({}, {}) size={}x{}", overlay_hwnd.0 as usize, ov_x, ov_y, ov_w, ov_h);
    slog!("OVERLAY_IS_TOPMOST_WINDOW yes (WS_EX_TOPMOST + HWND_TOPMOST)");

    // ---- focus proof (foundation for B coexistence) ----
    unsafe {
        slog!("FOCUS_BEFORE_CONTENT_MOVEFOCUS main_is_focused={:?}", main_window.is_focused());
        let _ = content_ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        let fg = GetForegroundWindow();
        slog!("FOCUS_AFTER_CONTENT_MOVEFOCUS main_is_focused={:?} foreground_hwnd=0x{:X} foreground_is_main={} class={:?}",
            main_window.is_focused(), fg.0 as usize, fg == main_hwnd, class_name_of(fg));
    }

    // ---- z-order: enumerate child windows of main (top-of-z first) ----
    unsafe {
        let mut child = GetWindow(main_hwnd, GW_CHILD).unwrap_or_default();
        let mut i = 0;
        while child.0 != std::ptr::null_mut() && i < 30 {
            let mut rr = RECT::default();
            let _ = GetWindowRect(child, &mut rr);
            slog!("CHILD[{}] hwnd=0x{:X} class={:?} rect=({},{},{},{})",
                i, child.0 as usize, class_name_of(child), rr.left, rr.top, rr.right, rr.bottom);
            let n = GetWindow(child, GW_HWNDNEXT).unwrap_or_default();
            if n.0 == child.0 { break; }
            child = n;
            i += 1;
        }
    }

    // keep controllers alive for the whole app lifetime
    KEEP.with(|k| {
        *k.borrow_mut() = Some(SpikeKeep {
            _env_default: env_default.clone(),
            _content_ctrl: content_ctrl.clone(),
            _content_wv: content_wv.clone(),
            _overlay_ctrl: overlay_ctrl.clone(),
            _overlay_wv: overlay_wv.clone(),
            _overlay_hwnd: overlay_hwnd,
            _container: container,
        });
    });

    fs::write(out.join("ready.flag"), b"1")?;
    slog!("READY_FLAG_WRITTEN");

    // auto exit (driver measures wall time; keeps run unattended)
    let ah = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        slog!("AUTO_EXIT after 20s");
        ah.exit(0);
    });

    Ok(())
}

fn main() {
    let out = std::env::var("EHONE_SPIKE_OUT").unwrap_or_else(|_| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("run").to_string_lossy().to_string()
    });
    let root = PathBuf::from(out);
    let _ = fs::create_dir_all(root.join("logs"));
    let _ = fs::create_dir_all(root.join("downloads"));
    let _ = fs::create_dir_all(root.join("screenshots"));
    let _ = OUT_ROOT.set(root.clone());
    let _ = LOG_PATH.set(root.join("logs").join("spike.log"));
    let _ = START.set(Instant::now());

    tauri::Builder::default()
        .setup(|app| {
            match run_spike(app) {
                Ok(()) => slog!("SETUP_OK"),
                Err(e) => {
                    slog!("SETUP_FAILED {:?}", e);
                    return Err(e);
                }
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running wv2-spike");
}
