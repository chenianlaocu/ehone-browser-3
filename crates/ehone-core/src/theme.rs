//! S3 theme mode resolution (guide §2.2 F37 / `theme_mode` + `theme_schedule_*`).

/// Parse "HH:MM" to minutes since midnight.
pub fn parse_hhmm(s: &str) -> Option<u32> {
    let mut it = s.trim().split(':');
    let h: u32 = it.next()?.trim().parse().ok()?;
    let m: u32 = it.next()?.trim().parse().ok()?;
    if it.next().is_some() || h >= 24 || m >= 60 { return None; }
    Some(h * 60 + m)
}

/// Whether now (minutes since midnight) is inside [start, end); supports crossing midnight.
pub fn in_schedule(now_min: u32, start: &str, end: &str) -> bool {
    let (Some(s), Some(e)) = (parse_hhmm(start), parse_hhmm(end)) else { return false };
    if s == e { return true; }
    if s < e { now_min >= s && now_min < e } else { now_min >= s || now_min < e }
}

/// Resolve effective theme for the four settings modes: system | light | dark | schedule.
pub fn resolve_theme(mode: &str, system_dark: bool, now_min: u32, start: &str, end: &str) -> &'static str {
    match mode {
        "light" => "light",
        "dark" => "dark",
        "schedule" => if in_schedule(now_min, start, end) { "dark" } else { "light" },
        _ => if system_dark { "dark" } else { "light" },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parse_hhmm_ok() { assert_eq!(parse_hhmm("20:00"), Some(1200)); assert_eq!(parse_hhmm("07:00"), Some(420)); assert_eq!(parse_hhmm("24:00"), None); assert_eq!(parse_hhmm("x"), None); }
    #[test] fn schedule_cross_midnight_boundaries() {
        assert!(in_schedule(20 * 60, "20:00", "07:00"));
        assert!(!in_schedule(19 * 60 + 59, "20:00", "07:00"));
        assert!(in_schedule(23 * 60 + 59, "20:00", "07:00"));
        assert!(in_schedule(0, "20:00", "07:00"));
        assert!(in_schedule(6 * 60 + 59, "20:00", "07:00"));
        assert!(!in_schedule(7 * 60, "20:00", "07:00"));
        assert!(!in_schedule(12 * 60, "20:00", "07:00"));
    }
    #[test] fn schedule_normal_range() { assert!(in_schedule(9 * 60, "09:00", "17:00")); assert!(in_schedule(16 * 60 + 59, "09:00", "17:00")); assert!(!in_schedule(17 * 60, "09:00", "17:00")); }
    #[test] fn four_modes_and_system() {
        assert_eq!(resolve_theme("light", true, 0, "20:00", "07:00"), "light");
        assert_eq!(resolve_theme("dark", false, 0, "20:00", "07:00"), "dark");
        assert_eq!(resolve_theme("system", true, 0, "20:00", "07:00"), "dark");
        assert_eq!(resolve_theme("system", false, 0, "20:00", "07:00"), "light");
        assert_eq!(resolve_theme("schedule", false, 21 * 60, "20:00", "07:00"), "dark");
        assert_eq!(resolve_theme("schedule", true, 12 * 60, "20:00", "07:00"), "light");
    }
}