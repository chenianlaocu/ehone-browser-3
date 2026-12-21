#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Ehone Browser 3.0 — Tauri 2 main shell (S0 skeleton).
// S0 gate: no business logic. The main webview only loads the bundled local React
// app; every web tab will be a separate WebView2 controller owned by ehone-engine
// (ADR-001 decision B). Remote pages never get Tauri IPC (capabilities -> main only).

fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Ehone Browser 3.0 shell");
}
