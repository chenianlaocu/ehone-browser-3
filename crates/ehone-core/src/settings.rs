//! Settings defaults + normalize contract (guide §5.3 / ProjectBrim normalize_settings L784-L859).

use serde_json::{json, Map, Value};

pub fn default_settings() -> Value {
    json!({
        "follow_system_theme": true,
        "theme_mode": "system",
        "theme_schedule_enabled": false,
        "theme_schedule_start": "20:00",
        "theme_schedule_end": "07:00",
        "homepage": "https://www.bing.com",
        "search_engine": "bing",
        "restore_last_session": true,
        "default_zoom": 1.05,
        "font_size": 14,
        "show_bookmark_bar": true,
        "vertical_tabs": false,
        "vertical_tabs_collapsed": false,
        "show_download_popup": true,
        "custom_font_path": "",
        "custom_font_family": "",
        "tab_close_double_click": true,
        "tab_close_middle_click": true,
        "tab_hover_preview": true,
        "devtools_mode": "builtin",
        "dns_mode": "system",
        "dns_server": "",
        "doh_server": "",
        "intro_completed": false,
        "save_cookies": true,
        "shortcuts": {},
        "encrypt_user_data": false,
        "tab_sleep_enabled": true,
        "tab_sleep_after": 300,
        "external_schemes": [],
        "site_permissions": {}
    })
}

const BOOL_KEYS: [&str; 14] = [
    "follow_system_theme","theme_schedule_enabled","restore_last_session","show_bookmark_bar","show_download_popup",
    "tab_close_double_click","tab_close_middle_click","tab_hover_preview","intro_completed","save_cookies",
    "encrypt_user_data","tab_sleep_enabled","vertical_tabs","vertical_tabs_collapsed",
];

fn as_bool_loose(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::String(s) => matches!(s.trim().to_lowercase().as_str(), "1" | "true" | "yes" | "on"),
        Value::Number(n) => n.as_i64().unwrap_or(0) != 0,
        _ => false,
    }
}

/// Merge over defaults (keeps unknown keys), coerce booleans/numbers, migrate legacy theme flags.
pub fn normalize(data: &Value) -> Value {
    let mut out: Map<String, Value> = default_settings().as_object().unwrap().clone();
    if let Some(obj) = data.as_object() {
        for (k, v) in obj { out.insert(k.clone(), v.clone()); }
    }
    for k in BOOL_KEYS {
        let cur = out.get(k).cloned().unwrap_or(Value::Bool(false));
        out.insert(k.to_string(), Value::Bool(as_bool_loose(&cur)));
    }
    let z = out.get("default_zoom").and_then(|v| v.as_f64()).unwrap_or(1.05);
    out.insert("default_zoom".into(), json!(z.clamp(0.5, 2.5)));
    let fs = out.get("font_size").and_then(|v| v.as_f64()).unwrap_or(14.0);
    out.insert("font_size".into(), json!(fs.clamp(10.0, 24.0)));
    // legacy follow_system_theme -> theme_mode
    if !data.as_object().map(|o| o.contains_key("theme_mode")).unwrap_or(false) {
        let follow = out.get("follow_system_theme").and_then(|v| v.as_bool()).unwrap_or(true);
        out.insert("theme_mode".into(), Value::String(if follow { "system".into() } else { "light".into() }));
    }
    let tm = out.get("theme_mode").and_then(|v| v.as_str()).unwrap_or("system").to_string();
    let tm = match tm.as_str() { "system"|"light"|"dark"|"schedule" => tm, _ => "system".into() };
    out.insert("theme_mode".into(), Value::String(tm.clone()));
    if tm != "schedule" && out.get("theme_schedule_enabled").and_then(|v| v.as_bool()).unwrap_or(false) {
        out.insert("theme_mode".into(), Value::String("schedule".into()));
    }
    for k in ["dns_mode", "devtools_mode"] {
        let s = out.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
        out.insert(k.into(), Value::String(s));
    }
    for k in ["custom_font_path", "custom_font_family", "dns_server", "doh_server", "homepage", "search_engine", "theme_schedule_start", "theme_schedule_end"] {
        let s = match out.get(k) { Some(Value::String(x)) => x.clone(), Some(v) => v.to_string(), None => String::new() };
        out.insert(k.into(), Value::String(s));
    }
    if !out.get("shortcuts").map(|v| v.is_object()).unwrap_or(false) { out.insert("shortcuts".into(), json!({})); }
    if !out.get("site_permissions").map(|v| v.is_object()).unwrap_or(false) { out.insert("site_permissions".into(), json!({})); }
    let tsa = out.get("tab_sleep_after").and_then(|v| v.as_i64()).unwrap_or(300).max(30);
    out.insert("tab_sleep_after".into(), json!(tsa));
    let mut ex: Vec<Value> = match out.get("external_schemes").and_then(|v| v.as_array()) { Some(a)=>a.clone(), None=>vec![] };
    ex.retain(|v| !v.as_str().unwrap_or("").trim().is_empty()); ex.truncate(50);
    out.insert("external_schemes".into(), Value::Array(ex));
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn defaults_ok() { let v = default_settings(); assert_eq!(v["search_engine"], "bing"); assert_eq!(v["default_zoom"], 1.05); assert_eq!(v["theme_mode"], "system"); }
    #[test] fn clamp_and_bool() { let v=normalize(&json!({"default_zoom":9,"save_cookies":"no","tab_sleep_after":1})); assert_eq!(v["default_zoom"],2.5); assert_eq!(v["save_cookies"],false); assert_eq!(v["tab_sleep_after"],30); }
    #[test] fn legacy_theme() { let v=normalize(&json!({"follow_system_theme":false})); assert_eq!(v["theme_mode"],"light"); let w=normalize(&json!({"theme_schedule_enabled":true})); assert_eq!(w["theme_mode"],"schedule"); }
    #[test] fn unknown_preserved() { let v=normalize(&json!({"foo_bar":123})); assert_eq!(v["foo_bar"],123); }
}
