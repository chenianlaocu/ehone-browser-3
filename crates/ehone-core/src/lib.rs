//! ehone-core — pure domain layer for Ehone Browser 3.0 (S0 shell).
//!
//! S0 gate: this crate is an empty placeholder only. No business logic yet.
//! Rules (guide §3.4): no Tauri, no Windows, no unsafe.
#![forbid(unsafe_code)]

/// Crate marker only. S1 fills TabId/TabState/url_input/...
pub const CRATE_STAGE: &str = "S0-shell";
