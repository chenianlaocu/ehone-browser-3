//! Address-bar input resolution.
//!
//! Ported from ProjectBrim.py ensure_url (L929-L940), get_search_engine / build_search_url
//! and _parse_engine_override / _resolve_input_to_url (L8255-L8273).
//!
//! Known source quirk: Python urlparse('localhost:8000') yields scheme='localhost',
//! so the legacy ensure_url returns the text unchanged. Guide §10.1 requires
//! `url_input::resolve("localhost:8000") -> http://localhost:8000`, so `resolve`
//! applies an explicit localhost/127.* correction. `ensure_url` keeps the exact
//! legacy behaviour (covered by a test that documents the quirk).

use crate::search;

/// Python urllib.parse.quote_plus(s, safe='') equivalent for a UTF-8 string.
pub fn quote_plus(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' => out.push(*b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Python urlparse(...).scheme truthiness: [A-Za-z][A-Za-z0-9+.-]* followed by ':'.
fn has_scheme(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return false;
    }
    for (i, b) in bytes.iter().enumerate().skip(1) {
        if *b == b':' {
            return true;
        }
        if !(b.is_ascii_alphanumeric() || *b == b'+' || *b == b'.' || *b == b'-') {
            return false;
        }
        if i > 64 {
            break;
        }
    }
    false
}

/// Heuristic URL-vs-search rule (report P2-5): don't treat *any* dotted phrase as a URL.
/// Known TLD domain / www. / localhost / 127.* (handled in resolve) / dotted path-like only.
pub fn looks_like_url(text: &str) -> bool {
    let hostport = text.split('/').next().unwrap_or("");
    let host = hostport.split(':').next().unwrap_or("").to_ascii_lowercase();
    if host.starts_with("www.") { return true; }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() < 2 { return false; }
    if parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) { return false; }
    let tld = *parts.last().unwrap();
    matches!(tld, "com"|"cn"|"net"|"org"|"edu"|"gov"|"io"|"dev"|"app"|"info"|"biz"|"me"|"co"|"tv"|"top"|"xyz"|"site"|"online"|"tech"|"ai")
}

/// Faithful port of ProjectBrim.py ensure_url(text, default_search) with the P2-5 URL
/// heuristic (dotted junk text becomes a search instead of https://junk).
pub fn ensure_url(text: &str, default_search: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    if has_scheme(text) {
        return text.to_string();
    }
    if text.contains('.') && !text.contains(' ') && (text.starts_with("localhost") || text.starts_with("127.") || looks_like_url(text)) {
        if text.starts_with("localhost") || text.starts_with("127.") {
            return format!("http://{}", text);
        }
        return format!("https://{}", text);
    }
    let q = quote_plus(text);
    if default_search.contains("{}") {
        default_search.replacen("{}", &q, 1)
    } else {
        format!("{}{}", default_search, q)
    }
}

/// Mirrors ModernBrowser._parse_engine_override: "@alias query" -> Some((engine_key, query)).
/// Unknown alias -> None (the raw text is then handled by the normal URL rules).
pub fn parse_engine_override(text: &str) -> Option<(String, String)> {
    let raw = text.trim();
    if !raw.starts_with('@') {
        return None;
    }
    let rest = &raw[1..];
    let mut cut = 0usize;
    for (i, ch) in rest.char_indices() {
        if ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == '.' {
            cut = i + ch.len_utf8();
        } else {
            break;
        }
    }
    if cut == 0 {
        return None;
    }
    let alias = &rest[..cut];
    let key = search::resolve_engine_alias(alias)?;
    let query = rest[cut..].trim().to_string();
    Some((key.to_string(), query))
}

/// The S1 address-bar entry point: @alias override, then URL-ish, else search.
/// This is a slight correction over the legacy ensure_url for localhost:port
/// (see module docs); the guide §10.1 acceptance cases are asserted in tests.
pub fn resolve(text: &str, default_engine_key: &str) -> String {
    resolve_with_template(text, default_engine_key, None)
}

/// Same as resolve(), but `custom_template` (settings `search_template_custom`) overrides the
/// default engine's template when non-empty. `{}` marks the quoted query placeholder.
pub fn resolve_with_template(text: &str, default_engine_key: &str, custom_template: Option<&str>) -> String {
    let raw = text.trim();
    if raw.is_empty() {
        return String::new();
    }
    if let Some((key, query)) = parse_engine_override(raw) {
        if query.is_empty() {
            return String::new();
        }
        return search::build_search_url(&query, &key);
    }
    if !raw.contains(' ') && (raw.starts_with("localhost") || raw.starts_with("127.")) {
        return format!("http://{}", raw);
    }
    let tmpl = custom_template.map(str::trim).filter(|s| !s.is_empty()).unwrap_or_else(|| search::search_template(default_engine_key));
    ensure_url(raw, tmpl)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BING: &str = "https://www.bing.com/search?q=";

    #[test]
    fn ensure_url_legacy_cases() {
        assert_eq!(ensure_url("example.com", BING), "https://example.com");
        assert_eq!(ensure_url("hello world", BING), "https://www.bing.com/search?q=hello+world");
        assert_eq!(ensure_url("file:///C:/x", BING), "file:///C:/x");
        assert_eq!(ensure_url("https://a", BING), "https://a");
        assert_eq!(ensure_url("", BING), "");
        assert_eq!(ensure_url("  ", BING), "");
        // documented legacy quirk (Python urlparse sees scheme 'localhost'):
        assert_eq!(ensure_url("localhost:8000", BING), "localhost:8000");
        assert_eq!(ensure_url("127.0.0.1:3000", BING), "http://127.0.0.1:3000");
    }

    #[test]
    fn resolve_guide_10_1_cases() {
        assert_eq!(resolve("example.com", "bing"), "https://example.com");
        assert_eq!(resolve("localhost:8000", "bing"), "http://localhost:8000");
        assert_eq!(resolve("127.0.0.1:3000", "bing"), "http://127.0.0.1:3000");
        assert_eq!(resolve("hello world", "bing"), "https://www.bing.com/search?q=hello+world");
        assert_eq!(resolve("file:///C:/x", "bing"), "file:///C:/x");
        assert_eq!(resolve("https://a", "bing"), "https://a");
        assert_eq!(resolve("", "bing"), "");
        assert_eq!(resolve("   ", "bing"), "");
    }

    #[test]
    fn engine_override_cases() {
        assert_eq!(resolve("@ddg rust", "bing"), "https://duckduckgo.com/?q=rust");
        assert_eq!(resolve("@bd 中文 搜索", "bing"), "https://www.baidu.com/s?wd=%E4%B8%AD%E6%96%87+%E6%90%9C%E7%B4%A2");
        assert_eq!(resolve("@bing hello world", "google"), "https://www.bing.com/search?q=hello+world");
        assert_eq!(resolve("@bd", "bing"), "");
        assert_eq!(resolve("@unknown hi", "bing"), "https://www.bing.com/search?q=%40unknown+hi");
        assert_eq!(parse_engine_override("@bd q").unwrap(), ("baidu".to_string(), "q".to_string()));
        assert_eq!(parse_engine_override("@nope q"), None);
        assert_eq!(parse_engine_override("plain"), None);
    }

    #[test]
    fn explicit_search_override_never_url_heuristic() {
        assert_eq!(resolve("@ddg foo.com", "bing"), "https://duckduckgo.com/?q=foo.com");
        assert_eq!(resolve("@bing example.com/path", "ddg"), "https://www.bing.com/search?q=example.com%2Fpath");
        assert_eq!(resolve("@ddg https://example.com", "bing"), "https://duckduckgo.com/?q=https%3A%2F%2Fexample.com");
        assert_eq!(resolve("example.com", "bing"), "https://example.com");
    }
    #[test]
    fn defaults_and_quoting() {
        assert_eq!(quote_plus("hello world"), "hello+world");
        assert_eq!(quote_plus("中文 搜索"), "%E4%B8%AD%E6%96%87+%E6%90%9C%E7%B4%A2");
        assert_eq!(resolve("hello world", "ddg"), "https://duckduckgo.com/?q=hello+world");
    }

    #[test]
    fn dotted_text_rule_p2_5() {
        assert_eq!(resolve("foo.bar", "bing"), "https://www.bing.com/search?q=foo.bar");
        assert_eq!(resolve("rust language", "bing"), "https://www.bing.com/search?q=rust+language");
        assert_eq!(resolve("中文查询", "bing"), "https://www.bing.com/search?q=%E4%B8%AD%E6%96%87%E6%9F%A5%E8%AF%A2");
        assert_eq!(resolve("foo/bar", "bing"), "https://www.bing.com/search?q=foo%2Fbar");
        assert_eq!(resolve("@ddg rust language", "bing"), "https://duckduckgo.com/?q=rust+language");
        assert_eq!(resolve("example.com", "bing"), "https://example.com");
        assert_eq!(resolve("www.example.com/a b", "bing"), "https://www.bing.com/search?q=www.example.com%2Fa+b");
        assert_eq!(resolve("example.com/path", "bing"), "https://example.com/path");
    }

    #[test]
    fn custom_search_template_and_reset_semantics() {
        assert_eq!(resolve_with_template("hello world", "bing", Some("https://search.test/?q={}")), "https://search.test/?q=hello+world");
        assert_eq!(resolve_with_template("example.com", "bing", Some("https://search.test/?q={}")), "https://example.com");
        assert_eq!(resolve_with_template("hello world", "bing", Some("")), "https://www.bing.com/search?q=hello+world");
        assert_eq!(resolve_with_template("hello world", "bing", None), "https://www.bing.com/search?q=hello+world");
    }
}
