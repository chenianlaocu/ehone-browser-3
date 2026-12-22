//! S3 in-page find helpers (pure; the actual WebView2 find is wired in S3 selftest).

pub fn count_matches(text: &str, query: &str, case_sensitive: bool) -> usize {
    if query.is_empty() { return 0; }
    let (t, q) = if case_sensitive { (text.to_string(), query.to_string()) } else { (text.to_lowercase(), query.to_lowercase()) };
    t.match_indices(&q).count()
}

/// next/prev with wrap; current None starts at first (forward) or last (backward).
pub fn step_match(count: usize, current: Option<usize>, forward: bool) -> Option<usize> {
    if count == 0 { return None; }
    Some(match current {
        None => if forward { 0 } else { count - 1 },
        Some(i) => if forward { (i + 1) % count } else { (i + count - 1) % count },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn count_case_toggle() {
        let text = "Hello hello HELLO";
        assert_eq!(count_matches(text, "hello", false), 3);
        assert_eq!(count_matches(text, "hello", true), 1);
        assert_eq!(count_matches(text, "", false), 0);
    }
    #[test] fn step_wraps() {
        assert_eq!(step_match(3, None, true), Some(0));
        assert_eq!(step_match(3, Some(2), true), Some(0));
        assert_eq!(step_match(3, Some(0), false), Some(2));
        assert_eq!(step_match(0, Some(0), true), None);
    }
}