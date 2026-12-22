//! ehone-core — pure domain layer for Ehone Browser 3.0.
//!
//! S1 adds the pure, testable input-resolution rules: the 7 search engines and
//! url_input::resolve (address bar input -> URL). No Tauri/Windows/unsafe here.
#![forbid(unsafe_code)]

pub mod autocomplete;

pub mod find;
pub mod shortcuts;
pub mod theme;
mod pinyin_table;
pub mod search;
pub mod settings;
pub mod url_input;

pub const CRATE_STAGE: &str = "S3";

pub type TabId = u64;
