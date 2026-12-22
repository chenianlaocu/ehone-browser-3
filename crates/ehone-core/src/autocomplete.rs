//! Autocomplete index (S2): scoring copied from ProjectBrim._rebuild_autocomplete_index (L8522-L8594)
//! and behavior of AutocompleteIndex.search (L1113-L1180): prefix trie-like lookup, fuzzy fallback,
//! dedupe, max_results. Pinyin: self-built table from ProjectBrim _COMMON_PINYIN (initials only).

use serde::{Deserialize, Serialize};
use crate::pinyin_table::COMMON_PINYIN;
use crate::search;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct AcEntry {
    pub key: String,
    pub title: String,
    pub url: String,
    pub kind: String,
    pub score: i64,
    pub dedupe: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

#[derive(Clone, Debug)]
pub struct HistoryLike { pub title: String, pub url: String, pub visit_count: i64, pub timestamp: i64 }
#[derive(Clone, Debug)]
pub struct BookmarkLike { pub title: String, pub url: String, pub visit_count: i64, pub timestamp: i64 }

pub const COMMAND_ENTRIES: [(&str, &str); 12] = [
    ("设置", "ehone://settings"), ("历史", "ehone://history"), ("收藏", "ehone://bookmarks"),
    ("下载", "ehone://downloads"), ("版本信息", "ehone://version"), ("内部页面列表", "ehone://pages"),
    ("媒体播放器", "ehone://media"), ("私密标签页", "ehone://private"), ("恢复关闭标签页", "ehone://restore"),
    ("恢复上次未关闭页面", "ehone://restore-session"), ("引导向导", "ehone://intro"), ("恐龙游戏", "ehone://dino"),
];

pub fn pinyin_initials(text: &str) -> Vec<String> {
    let mut s = String::new();
    for ch in text.chars() {
        if ('\u{4e00}'..='\u{9fff}').contains(&ch) {
            if let Some((_, v)) = COMMON_PINYIN.iter().find(|(k, _)| *k == ch.to_string()) { s.push_str(v); }
        } else if ch.is_alphanumeric() { s.push(ch.to_ascii_lowercase()); }
    }
    let mut out = Vec::new();
    if !s.is_empty() { out.push(s); }
    out
}

pub fn score(kind: &str, visit_count: i64, ts: i64, now: i64) -> i64 {
    let age_days = if ts <= 0 { 999.0 } else { ((now - ts).max(0) as f64) / 86400.0 };
    let decay = (1.0 - age_days.min(180.0) / 180.0).max(0.0);
    let vc = visit_count.max(1) as f64;
    match kind {
        "command" => 1200,
        "engine_hint" => 900,
        "bookmark" => (800.0 + vc.min(50.0) * 2.0 + decay * 120.0).floor() as i64,
        _ => (220.0 + vc.min(200.0) * 12.0 + decay * 280.0).floor() as i64,
    }
}

fn push_entry(out: &mut Vec<AcEntry>, key: &str, title: &str, url: &str, kind: &str, score: i64, dedupe: &str, hint: Option<&str>) {
    let k = key.trim();
    if k.is_empty() { return; }
    out.push(AcEntry { key: k.to_string(), title: if title.is_empty() { if url.is_empty() { k.to_string() } else { url.to_string() } } else { title.to_string() },
        url: url.to_string(), kind: kind.to_string(), score, dedupe: dedupe.to_string(), hint: hint.map(|x| x.to_string()) });
}

pub fn build_entries(now: i64, history: &[HistoryLike], bookmarks: &[BookmarkLike]) -> Vec<AcEntry> {
    let mut out = Vec::new();
    for (title, url) in COMMAND_ENTRIES.iter() { push_entry(&mut out, title, title, url, "command", score("command",1,0,now), &format!("cmd:{url}"), None); push_entry(&mut out, url, title, url, "command", score("command",1,0,now), &format!("cmd:{url}"), None); }
    for e in search::SEARCH_ENGINES.iter() {
        let base = score("engine_hint",1,0,now);
        let hint = format!("@{} ", e.key);
        push_entry(&mut out, &format!("@{}", e.key), &format!("使用 @{} 搜索", e.key), "", "engine_hint", base, &format!("eng:{}", e.key), Some(&hint));
        push_entry(&mut out, e.name, &format!("使用 @{} 搜索", e.key), "", "engine_hint", base - 10, &format!("eng:{}", e.key), Some(&hint));
        for al in e.aliases.iter() { push_entry(&mut out, al, &format!("使用 @{} 搜索", e.key), "", "engine_hint", base - 20, &format!("eng:{}", e.key), Some(&hint)); }
    }
    for b in bookmarks.iter() {
        let sc = score("bookmark", b.visit_count, b.timestamp, now);
        push_entry(&mut out, &b.title, &b.title, &b.url, "bookmark", sc, &format!("bm:{}", b.url), None);
        push_entry(&mut out, &b.url, &b.title, &b.url, "bookmark", sc - 5, &format!("bm:{}", b.url), None);
    }
    for h in history.iter() {
        let sc = score("history", h.visit_count, h.timestamp, now);
        push_entry(&mut out, &h.title, &h.title, &h.url, "history", sc, &format!("his:{}:{}", h.url, h.timestamp), None);
        push_entry(&mut out, &h.url, &h.title, &h.url, "history", sc - 3, &format!("his:{}:{}", h.url, h.timestamp), None);
    }
    out
}

pub struct AutocompleteIndex { entries: Vec<AcEntry>, variants: Vec<Vec<String>>, max_results: usize }

impl AutocompleteIndex {
    pub fn new(max_results: usize) -> Self { Self { entries: Vec::new(), variants: Vec::new(), max_results: max_results.max(5) } }
    pub fn rebuild(&mut self, entries: Vec<AcEntry>) {
        self.variants.clear();
        for e in &entries {
            let k = e.key.to_lowercase();
            let mut v = vec![k.clone()];
            let compact: String = k.chars().filter(|c| !c.is_whitespace()).collect();
            if compact != k && !compact.is_empty() { v.push(compact); }
            for p in pinyin_initials(&k) { if !v.contains(&p) { v.push(p); } }
            self.variants.push(v);
        }
        self.entries = entries;
    }
    pub fn search(&self, prefix: &str) -> Vec<AcEntry> {
        let p = prefix.trim().to_lowercase();
        if p.is_empty() { return vec![]; }
        let mut idxs: Vec<usize> = (0..self.entries.len()).filter(|i| self.variants[*i].iter().any(|v| v.starts_with(&p))).collect();
        idxs.sort_by(|a,b| self.entries[*b].score.cmp(&self.entries[*a].score));
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for i in idxs { let d = self.entries[i].dedupe.clone(); if seen.insert(d) { out.push(self.entries[i].clone()); if out.len() >= self.max_results { break; } } }
        if out.len() < self.max_results {
            let compact: String = p.chars().filter(|c| !c.is_whitespace()).collect();
            let mut extra: Vec<AcEntry> = Vec::new();
            for e in self.entries.iter() {
                let kl = e.key.to_lowercase(); let tl = e.title.to_lowercase(); let ul = e.url.to_lowercase();
                let mut hit = false;
                if kl.contains(&p) || tl.contains(&p) || ul.contains(&p) { hit = true; }
                else if !compact.is_empty() && kl.replace(char::is_whitespace, "").contains(&compact) { hit = true; }
                if !hit { continue; }
                if seen.contains(&e.dedupe) { continue; }
                let mut x = e.clone();
                x.score = x.score - if kl.contains(&p) || tl.contains(&p) || ul.contains(&p) { 20 } else { 30 };
                extra.push(x);
            }
            extra.sort_by(|a,b| b.score.cmp(&a.score));
            for e in extra { if seen.insert(e.dedupe.clone()) { out.push(e); if out.len() >= self.max_results { break; } } }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pinyin_lsjl() { let v = pinyin_initials("历史记录"); assert!(v.contains(&"lsjl".to_string()), "{:?}", v); }
    #[test] fn scoring_order() { let now=1_700_000_000; assert!(score("command",1,0,now) > score("engine_hint",1,0,now)); assert!(score("engine_hint",1,0,now) > score("bookmark",1,0,now)); assert!(score("bookmark",1,0,now) > score("history",1,0,now)); }
    #[test] fn search_pref_dedupe_max12() {
        let mut hist=Vec::new(); for i in 0..20 { hist.push(HistoryLike{title:format!("history {i}"),url:format!("https://h.test/{i}"),visit_count:1,timestamp:1_700_000_000}); }
        let mut idx=AutocompleteIndex::new(12); idx.rebuild(build_entries(1_700_000_000,&hist,&[]));
        let r=idx.search("his"); assert!(r.len()<=12); assert!(r[0].score>=r.last().unwrap().score);
    }
    #[test] fn search_pinyin_entry() {
        let hist=vec![HistoryLike{title:"历史记录".into(),url:"https://h.test".into(),visit_count:1,timestamp:1_700_000_000}];
        let mut idx=AutocompleteIndex::new(12); idx.rebuild(build_entries(1_700_000_000,&hist,&[]));
        assert!(idx.search("lsjl").iter().any(|e| e.url=="https://h.test"));
    }
    #[test] fn benchmark_1000_history_under_50ms() {
        let mut hist=Vec::new(); for i in 0..1000 { hist.push(HistoryLike{title:format!("历史条目 {i}"),url:format!("https://site{i}.test/page"),visit_count:1,timestamp:1_700_000_000}); }
        let entries=build_entries(1_700_000_000,&hist,&[]);
        let mut idx=AutocompleteIndex::new(10); idx.rebuild(entries);
        let t=std::time::Instant::now();
        for _ in 0..10 { let _ = idx.search("历史"); }
        let per=t.elapsed()/10;
        println!("BENCH_1000_HISTORY per_query_ms={:.3}", per.as_secs_f64()*1000.0);
        assert!(per.as_millis() < 50, "per query {:?}", per);
    }
}
