#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Ehone Browser 3.0 — Tauri 2 main shell (S1: 最小可用壳).
//! Main webview = trusted local React chrome only. Web tab content is a direct
//! CoreWebView2Controller owned by ehone-engine (ADR-001 decision B).

mod commands;
mod selftest;
mod selftest_s2;
mod selftest_s3;
mod selftest_review;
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
            commands::internal_snapshot,
            commands::omnibox_query,
            commands::settings_set_patch,
            commands::legacy_import,
            commands::bookmark_add,
            commands::bookmark_delete,
            commands::history_delete,
            commands::history_clear,
            commands::open_internal,
            commands::s2_selftest_ipc_log,
            commands::tabs_set_pinned,
            commands::tabs_toggle_mute,
            commands::tabs_duplicate,
            commands::tabs_reopen_closed,
            commands::tabs_reorder,
            commands::tab_preview,
            commands::zoom_set,
            commands::zoom_step,
            commands::zoom_reset,
            commands::bookmark_bar_items,
            commands::bookmark_toggle_current,
            commands::context_menu_model,
            commands::shortcuts_check,
            commands::shortcuts_effective,
            commands::intro_next,
            commands::intro_complete,
            commands::window_toggle_fullscreen,
            commands::set_content_hidden,
            commands::intro_apply,
            commands::restart_intro,
            commands::search_engines,
            commands::tabs_create_private,
            commands::bookmark_update,
            commands::find_start,
            commands::find_next,
            commands::find_prev,
            commands::find_stop,
            commands::set_findbar_visible,
            commands::clear_browsing_data,
            commands::open_devtools,
            commands::clipboard_write,
            commands::theme_resolved,
            commands::tab_engine_muted,
            commands::focus_shell,
            commands::permission_list,
            commands::permission_set,
            commands::permission_reset,
            commands::ack_crash_recovery,
            commands::suggestion_dismiss,
            commands::bookmark_import_items,
            commands::tabs_close_others,
            commands::download_action,
            commands::tabs_set_group,
            commands::tabs_clear_group,
            commands::bookmark_dedupe,
            commands::bookmark_reorder,
            commands::print_page,
            commands::save_pdf,
            commands::download_retry,
            commands::download_open,
        ])
        .setup(|app| {
            let win = app.get_webview_window("main").expect("main window");
            let hwnd = win.hwnd().expect("main hwnd");
            let scale = win.scale_factor().unwrap_or(1.0);
            let content_top_px = (state::CONTENT_TOP_CSS * scale).round() as i32;
            state::init(app.handle().clone(), hwnd.0 as isize, content_top_px).expect("state init");
            selftest::maybe_start(app.handle().clone());
            selftest_s2::maybe_start(app.handle().clone());
            selftest_s3::maybe_start(app.handle().clone());
            selftest_review::maybe_start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            match event {
                tauri::WindowEvent::Resized(_) => state::resize(window.scale_factor().unwrap_or(1.0)),
                tauri::WindowEvent::CloseRequested { .. } => state::mark_clean_shutdown(),
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Ehone Browser 3.0");
}

