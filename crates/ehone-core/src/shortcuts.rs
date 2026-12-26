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
    let mut ctrl = false; let mut alt = false; let mut shift = false;
    for m in &parts[..parts.len() - 1] {
        match m.to_lowercase().as_str() {
            "ctrl" | "control" | "ctl" => { if ctrl { return None; } ctrl = true; }
            "alt" => { if alt { return None; } alt = true; }
            "shift" => { if shift { return None; } shift = true; }
            // React keydown and WebView2 AcceleratorKeyPressed only expose Ctrl/Alt/Shift.
            // Win/Super/Meta is rejected so a saved shortcut can never be a silent no-op.
            "win" | "super" | "meta" => return None,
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
    out.push(key);
    Some(out.join("+"))
}

/// Fixed browser chords (F11/F12/Alt+Home/Ctrl+1..9/Ctrl+plus/minus/0) that custom shortcuts may not shadow.
pub fn is_reserved_chord(canon: &str) -> bool {
    if matches!(canon, "F11" | "F12" | "Alt+Home" | "Ctrl+0" | "Ctrl+=" | "Ctrl++" | "Ctrl+-") { return true; }
    matches!(canon, "Ctrl+1"|"Ctrl+2"|"Ctrl+3"|"Ctrl+4"|"Ctrl+5"|"Ctrl+6"|"Ctrl+7"|"Ctrl+8"|"Ctrl+9")
}

/// Canonical chord string from a Windows virtual-key + modifiers (UI thread accelerator event).
pub fn chord_from_vk(vk: u32, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    let key = match vk {
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x24 => "Home".to_string(), 0x23 => "End".to_string(), 0x21 => "PageUp".to_string(), 0x22 => "PageDown".to_string(),
        0x25 => "ArrowLeft".to_string(), 0x26 => "ArrowUp".to_string(), 0x27 => "ArrowRight".to_string(), 0x28 => "ArrowDown".to_string(),
        0x2E => "Delete".to_string(), 0x09 => "Tab".to_string(), 0x20 => "Space".to_string(), 0x1B => "Esc".to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0xBB => "=".to_string(), 0xBD => "-".to_string(),
        _ => return None,
    };
    let mut out = Vec::new();
    if ctrl { out.push("Ctrl".to_string()); }
    if alt { out.push("Alt".to_string()); }
    if shift { out.push("Shift".to_string()); }
    out.push(key);
    Some(out.join("+"))
}

/// Fixed reserved browser actions; these never depend on user shortcut config.
pub fn reserved_action_for_vk(vk: u32, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    if vk == 0x7A && !ctrl && !alt && !shift { return Some("fullscreen".to_string()); }
    if vk == 0x7B && !ctrl && !alt && !shift { return Some("devtools".to_string()); }
    if vk == 0x24 && alt && !ctrl && !shift { return Some("home".to_string()); }
    if ctrl && !alt {
        if (0x31..=0x39).contains(&vk) { return Some(format!("tab_{}", vk - 0x30)); }
        if vk == 0xBB || vk == 0x6B { return Some("zoom_in".to_string()); }
        if vk == 0xBD || vk == 0x6D { return Some("zoom_out".to_string()); }
        if vk == 0x30 || vk == 0x60 { return Some("zoom_reset".to_string()); }
    }
    None
}

/// Resolve a browser-level action for a WebView2 AcceleratorKeyPressed event, or None to let the page keep it.
pub fn action_for_vk(settings: &Value, vk: u32, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    if let Some(a) = reserved_action_for_vk(vk, ctrl, alt, shift) { return Some(a); }
    let chord = chord_from_vk(vk, ctrl, alt, shift)?;
    if let Some(o) = effective_shortcuts(settings).as_object() {
        for (action, v) in o {
            if v.as_str().and_then(canonical_shortcut).as_deref() == Some(chord.as_str()) {
                return Some(action.clone());
            }
        }
    }
    None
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
        if is_reserved_chord(&canon) { invalid.push(label); continue; }
        if let Some(prev) = seen.get(&canon) { dups.push(format!("{label} 与 {prev}")); } else { seen.insert(canon, label); }
    }
    let mut messages = Vec::new();
    if !empty.is_empty() { messages.push(format!("以下快捷键为空：{}", empty.join("、"))); }
    if !invalid.is_empty() { messages.push(format!("以下快捷键格式无效或与保留快捷键冲突：{}", invalid.join("、"))); }
    if !dups.is_empty() { messages.push(format!("发现重复冲突：{}", dups.join("；"))); }
    (messages.is_empty(), messages)
}

/// defaults merged with user overrides (non-empty only).
pub fn effective_shortcuts(settings: &Value) -> Value {
    let mut m = default_shortcuts().as_object().cloned().unwrap_or_default();
    if let Some(o) = settings.get("shortcuts").and_then(|v| v.as_object()) {
        for (k, v) in o {
            if let Some(s) = v.as_str() {
                if let Some(canon) = canonical_shortcut(s) {
                    if !is_reserved_chord(&canon) { m.insert(k.clone(), json!(canon)); }
                }
            }
        }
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
    #[test] fn effective_canonicalizes_user_order_and_case() { let s = json!({"shortcuts": {"reopen_closed": " shift + ctrl + t "}}); let e = effective_shortcuts(&s); assert_eq!(e["reopen_closed"], "Ctrl+Shift+T"); }
    #[test] fn reserved_chords_rejected() { let mut v = default_shortcuts(); v["find"] = json!("F11"); let (ok, msgs) = check_shortcuts(&v); assert!(!ok); assert!(msgs.iter().any(|m| m.contains("保留快捷键"))); }
    #[test] fn virtual_key_resolution_custom_and_reserved() {
        let s = json!({"shortcuts": {"reopen_closed": "shift+ctrl+t", "find": "Alt+F"}});
        assert_eq!(action_for_vk(&s, 0x54, true, false, true).as_deref(), Some("reopen_closed"));
        assert_eq!(action_for_vk(&s, 0x46, false, true, false).as_deref(), Some("find"));
        assert_eq!(action_for_vk(&s, 0x7A, false, false, false).as_deref(), Some("fullscreen"));
        assert_eq!(action_for_vk(&s, 0x57, true, false, false).as_deref(), Some("close_tab"));
        assert_eq!(action_for_vk(&s, 0x31, true, false, false).as_deref(), Some("tab_1"));
        assert_eq!(action_for_vk(&s, 0xBB, true, false, false).as_deref(), Some("zoom_in"));
        assert_eq!(action_for_vk(&s, 0x43, true, false, false), None);
    }

    #[test] fn win_modifier_is_rejected_not_saved_as_noop() {
        assert_eq!(canonical_shortcut("Win+T"), None);
        assert_eq!(canonical_shortcut("Meta+T"), None);
        let mut v = default_shortcuts(); v["find"] = json!("Win+F");
        let (ok, msgs) = check_shortcuts(&v);
        assert!(!ok); assert!(msgs.iter().any(|m| m.contains("格式无效")));
    }
}