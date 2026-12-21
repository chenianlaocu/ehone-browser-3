#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Ehone Browser 3.0 — Tauri 2 main shell (S1: 最小可用壳).
//! Main webview = trusted local React chrome only. Web tab content is a direct
//! CoreWebView2Controller owned by ehone-engine (ADR-001 decision B).

mod commands;
mod selftest;
mod state;

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::browser_snapshot,
            commands::tabs_create,
            commands::tabs_activate,
            commands::tabs_close,
            commands::omnibox_commit,
            commands::nav_back,
            commands::nav_forward,
            commands::nav_reload,
            commands::nav_stop,
            commands::nav_home,
        ])
        .setup(|app| {
            let win = app.get_webview_window("main").expect("main window");
            let hwnd = win.hwnd().expect("main hwnd");
            state::init(app.handle().clone(), hwnd.0 as isize).expect("state init");
            selftest::maybe_start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|_window, event| {
            if let tauri::WindowEvent::Resized(_) = event {
                state::resize();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Ehone Browser 3.0");
}

