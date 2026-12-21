//! ehone-engine — the ONLY unsafe boundary for WebView2 COM (S0 shell).
//!
//! S0 gate: placeholder only. The real TabEngine adapter lands only after
//! ADR-001 is accepted and the S0 gate passes (see docs/ADR-001-tab-engine.md).
#![deny(unsafe_op_in_unsafe_fn)]

/// Crate marker only. S1+ implements TabEngine here.
pub const CRATE_STAGE: &str = "S0-shell";
