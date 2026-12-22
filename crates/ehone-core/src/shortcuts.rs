//! S3 configurable shortcuts (11 defaults from ProjectBrim EHONE_SHORTCUT_LABELS/L1750) + conflict check.

use serde_json::{json, Map, Value};

pub const SHORTCUT_LABELS: [(&str, &str); 11] = [
    ("新标签页", "new_tab"), ("关闭标签页", "close_tab"), ("恢复关闭标签页", "reopen_closed"),
    ("页内查找", "find"), ("下载小窗", "downloads_popup"), ("历史小窗", "history_popup"),
    ("私密标签页", "private_tab"), ("聚焦地址栏", "address_focus"), ("标签页搜索", "tab_search"),
    ("收藏栏显隐", "toggle_bookmark_bar"), ("清除浏览数据", "clear_data"),
];

pub const SHORTCUT_DEFAULTS: [(&str, &str); 11] = [
    ("new_tab", "Ctrl+T"), ("close_tab", "Ctrl+W"), ("reopen_closed", "Ctrl+Shift+T"),
    ("find", "Ctrl+F"), ("downloads_popup", "Ctrl+J"), ("history_popup", "Ctrl+H"),
    ("private_tab", "Ctrl+Shift+N"), ("address_focus", "Ctrl+L"), ("tab_search", "Ctrl+Shift+A"),
    ("toggle_bookmark_bar", "Ctrl+Shift+B"), ("clear_data", "Ctrl+Shift+Delete"),
];

pub fn default_shortcuts() -> Value {
    let mut m = Map::new();
    for (k, v) in SHORTCUT_DEFAULTS { m.insert(k.to_string(), json!(v)); }
    Value::Object(m)
}

/// Canonical "Ctrl+Shift+T" form (modifier order Ctrl, Alt, Shift, Win), or None if malformed.
pub fn canonical_shortcut(s: &str) -> Option<String> {
    let parts: Vec<&str> = s.split('+').map(|x| x.trim()).collect();
    if parts.is_empty() || parts.iter().any(|x| x.is_empty()) { return None; }
    let key_raw = parts[parts.len() - 1];
    if key_raw.is_empty() { return None; }
    let mut ctrl = false; let mut alt = false; let mut shift = false; let mut win = false;
    for m in &parts[..parts.len() - 1] {
        match m.to_lowercase().as_str() {
            "ctrl" | "control" | "ctl" => { if ctrl { return None; } ctrl = true; }
            "alt" => { if alt { return None; } alt = true; }
            "shift" => { if shift { return None; } shift = true; }
            "win" | "super" | "meta" => { if win { return None; } win = true; }
            _ => return None,
        }
    }
    let key = if key_raw.chars().count() == 1 { key_raw.to_uppercase() } else {
        match key_raw.to_lowercase().as_str() {
            "delete" => "Delete".to_string(), "home" => "Home".to_string(), "end" => "End".to_string(),
            "pageup" => "PageUp".to_string(), "pagedown" => "PageDown".to_string(),
            "arrowup" => "ArrowUp".to_string(), "arrowdown" => "ArrowDown".to_string(),
            "arrowleft" => "ArrowLeft".to_string(), "arrowright" => "ArrowRight".to_string(),
            "space" => "Space".to_string(), "tab" => "Tab".to_string(), "escape" | "esc" => "Esc".to_string(),
            _ if key_raw.to_lowercase().starts_with('f') && key_raw[1..].parse::<u8>().is_ok() => key_raw.to_uppercase(),
            _ => key_raw.to_string(),
        }
    };
    let mut out = Vec::new();
    if ctrl { out.push("Ctrl".to_string()); }
    if alt { out.push("Alt".to_string()); }
    if shift { out.push("Shift".to_string()); }
    if win { out.push("Win".to_string()); }
    out.push(key);
    Some(out.join("+"))
}

/// Mirrors ProjectBrim check_shortcuts (L6235): empty/invalid/duplicate -> messages; valid iff none.
pub fn check_shortcuts(shortcuts: &Value) -> (bool, Vec<String>) {
    let Some(obj) = shortcuts.as_object() else { return (false, vec!["快捷键数据无效".to_string()]) };
    let (mut empty, mut invalid, mut dups) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen: std::collections::HashMap<String, &str> = std::collections::HashMap::new();
    for (label, key) in SHORTCUT_LABELS {
        let txt = obj.get(key).and_then(|v| v.as_str()).unwrap_or("").trim();
        if txt.is_empty() { empty.push(label); continue; }
        let Some(canon) = canonical_shortcut(txt) else { invalid.push(label); continue; };
        if let Some(prev) = seen.get(&canon) { dups.push(format!("{label} 与 {prev}")); } else { seen.insert(canon, label); }
    }
    let mut messages = Vec::new();
    if !empty.is_empty() { messages.push(format!("以下快捷键为空：{}", empty.join("、"))); }
    if !invalid.is_empty() { messages.push(format!("以下快捷键格式无效：{}", invalid.join("、"))); }
    if !dups.is_empty() { messages.push(format!("发现重复冲突：{}", dups.join("；"))); }
    (messages.is_empty(), messages)
}

/// defaults merged with user overrides (non-empty only).
pub fn effective_shortcuts(settings: &Value) -> Value {
    let mut m = default_shortcuts().as_object().cloned().unwrap_or_default();
    if let Some(o) = settings.get("shortcuts").and_then(|v| v.as_object()) {
        for (k, v) in o { if let Some(s) = v.as_str() { if !s.trim().is_empty() { m.insert(k.clone(), json!(s.trim())); } } }
    }
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn defaults_are_11_and_valid() { let v = default_shortcuts(); assert_eq!(v.as_object().unwrap().len(), 11); assert_eq!(check_shortcuts(&v).0, true); }
    #[test] fn conflict_detected() { let mut v = default_shortcuts(); v["new_tab"] = json!("Ctrl+W"); let (ok, msgs) = check_shortcuts(&v); assert!(!ok); assert!(msgs.iter().any(|m| m.contains("重复冲突"))); }
    #[test] fn empty_and_invalid_reported() { let mut v = default_shortcuts(); v["new_tab"] = json!(""); v["find"] = json!("Hyper+X"); let (ok, msgs) = check_shortcuts(&v); assert!(!ok); assert!(msgs.iter().any(|m| m.contains("为空"))); assert!(msgs.iter().any(|m| m.contains("格式无效"))); }
    #[test] fn canonical_order() { assert_eq!(canonical_shortcut("shift+ctrl+t").as_deref(), Some("Ctrl+Shift+T")); assert_eq!(canonical_shortcut("Ctrl+Shift+Delete").as_deref(), Some("Ctrl+Shift+Delete")); assert_eq!(canonical_shortcut("Ctrl+").is_none(), true); }
    #[test] fn effective_merges() { let s = json!({"shortcuts": {"new_tab": "Alt+N"}}); let e = effective_shortcuts(&s); assert_eq!(e["new_tab"], "Alt+N"); assert_eq!(e["close_tab"], "Ctrl+W"); }
}