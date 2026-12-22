//! The 7 search engines from ProjectBrim.py SEARCH_ENGINES (L484-L492),
//! verbatim: key / name / template / aliases.

#[derive(Clone, Copy, Debug)]
pub struct SearchEngine {
    pub key: &'static str,
    pub name: &'static str,
    pub template: &'static str,
    pub aliases: &'static [&'static str],
}

pub const SEARCH_ENGINES: [SearchEngine; 7] = [
    SearchEngine { key: "bing", name: "必应", template: "https://www.bing.com/search?q={}", aliases: &["bing", "bi", "b"] },
    SearchEngine { key: "baidu", name: "百度", template: "https://www.baidu.com/s?wd={}", aliases: &["baidu", "bd"] },
    SearchEngine { key: "google", name: "谷歌", template: "https://www.google.com/search?hl=zh-CN&q={}", aliases: &["google", "gg", "g"] },
    SearchEngine { key: "360", name: "360 搜索", template: "https://www.so.com/s?q={}", aliases: &["360", "so"] },
    SearchEngine { key: "sogou", name: "搜狗", template: "https://www.sogou.com/web?query={}", aliases: &["sogou", "sg"] },
    SearchEngine { key: "ddg", name: "DuckDuckGo", template: "https://duckduckgo.com/?q={}", aliases: &["ddg", "duck"] },
    SearchEngine { key: "yandex", name: "Yandex", template: "https://yandex.com/search/?text={}", aliases: &["yandex", "ya"] },
];

/// Mirrors get_search_engine(): unknown key falls back to the first engine (bing).
pub fn get_search_engine(key: &str) -> &'static SearchEngine {
    let k = key.trim().to_lowercase();
    for e in SEARCH_ENGINES.iter() {
        if e.key == k {
            return e;
        }
    }
    &SEARCH_ENGINES[0]
}

pub fn search_template(key: &str) -> &'static str {
    get_search_engine(key).template
}

/// Mirrors resolve_engine_alias(): key or any alias (case-insensitive) -> engine key.
pub fn resolve_engine_alias(alias: &str) -> Option<&'static str> {
    let a = alias.trim().to_lowercase();
    if a.is_empty() {
        return None;
    }
    for e in SEARCH_ENGINES.iter() {
        if e.key == a {
            return Some(e.key);
        }
        for al in e.aliases.iter() {
            if *al == a {
                return Some(e.key);
            }
        }
    }
    None
}

pub fn build_search_url(query: &str, engine_key: &str) -> String {
    // Remaining-fixes #1: an explicit search must always be a search (never URL-heuristicked).
    let t = search_template(engine_key);
    let q = crate::url_input::quote_plus(query.trim());
    if t.contains("{}") { t.replacen("{}", &q, 1) } else { format!("{t}{q}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_engines_and_templates() {
        assert_eq!(SEARCH_ENGINES.len(), 7);
        let keys: Vec<&str> = SEARCH_ENGINES.iter().map(|e| e.key).collect();
        assert_eq!(keys, vec!["bing", "baidu", "google", "360", "sogou", "ddg", "yandex"]);
        assert_eq!(get_search_engine("bing").template, "https://www.bing.com/search?q={}");
        assert_eq!(get_search_engine("360").name, "360 搜索");
        assert_eq!(get_search_engine("nope").key, "bing");
    }

    #[test]
    fn alias_resolution() {
        assert_eq!(resolve_engine_alias("bd"), Some("baidu"));
        assert_eq!(resolve_engine_alias("DDG"), Some("ddg"));
        assert_eq!(resolve_engine_alias("b"), Some("bing"));
        assert_eq!(resolve_engine_alias("nope"), None);
        assert_eq!(resolve_engine_alias(""), None);
    }

    #[test]
    fn build_search_url_never_uses_url_heuristic() {
        assert_eq!(build_search_url("foo.com", "bing"), "https://www.bing.com/search?q=foo.com");
        assert_eq!(build_search_url("example.com/path", "ddg"), "https://duckduckgo.com/?q=example.com%2Fpath");
        assert_eq!(build_search_url("https://example.com", "google"), "https://www.google.com/search?hl=zh-CN&q=https%3A%2F%2Fexample.com");
    }

    #[test]
    fn build_search_url_uses_template() {
        assert_eq!(build_search_url("hello world", "bing"), "https://www.bing.com/search?q=hello+world");
        assert_eq!(build_search_url("rust", "ddg"), "https://duckduckgo.com/?q=rust");
        assert_eq!(build_search_url("x", "google"), "https://www.google.com/search?hl=zh-CN&q=x");
        assert_eq!(build_search_url("a b", "360"), "https://www.so.com/s?q=a+b");
        assert_eq!(build_search_url("a b", "sogou"), "https://www.sogou.com/web?query=a+b");
        assert_eq!(build_search_url("a b", "yandex"), "https://yandex.com/search/?text=a+b");
        assert_eq!(build_search_url("a b", "baidu"), "https://www.baidu.com/s?wd=a+b");
    }
}
