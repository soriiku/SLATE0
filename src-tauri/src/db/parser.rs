use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::Value;
use std::collections::BTreeSet;

static TAG_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?:^|[\s(,;\[])#([a-zA-Z][a-zA-Z0-9_/-]{0,63})").unwrap());
static WIKI_LINK_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\[\[([^\[\]|#]{1,120})(?:[|#][^\[\]]*)?\]\]").unwrap());
static HEX_COLOR_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[0-9a-fA-F]{3}$|^[0-9a-fA-F]{6}$|^[0-9a-fA-F]{8}$").unwrap());
static MARKDOWN_STRIP_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"[`*_~>|#\[\]]").unwrap());
static WHITESPACE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s+").unwrap());

/// Extracts readable plain text from either TipTap JSON (`rich`), Markdown, or LaTeX.
pub fn extract_plain_text(doc_type: &str, content: &str) -> String {
    if doc_type == "rich" {
        if let Ok(val) = serde_json::from_str::<Value>(content) {
            let mut out = String::new();
            collect_tiptap_text(&val, &mut out);
            return out.trim().to_string();
        }
    }
    content.trim().to_string()
}

fn collect_tiptap_text(node: &Value, out: &mut String) {
    if let Some(text) = node.get("text").and_then(|t| t.as_str()) {
        out.push_str(text);
    }
    if let Some(arr) = node.get("content").and_then(|c| c.as_array()) {
        let node_type = node.get("type").and_then(|t| t.as_str()).unwrap_or("");
        for child in arr {
            collect_tiptap_text(child, out);
        }
        if matches!(
            node_type,
            "paragraph" | "heading" | "listItem" | "taskItem" | "blockquote" | "codeBlock" | "tableRow"
        ) {
            out.push('\n');
        }
    }
}

/// Extracts unique normalized lowercase tags (`#work`, `#project/v2`), ignoring hex colors.
pub fn extract_tags(text: &str) -> Vec<String> {
    let mut tags = BTreeSet::new();
    for cap in TAG_RE.captures_iter(text) {
        let raw = cap[1].trim_end_matches(['/', '-', '_']).to_lowercase();
        if raw.is_empty() || HEX_COLOR_RE.is_match(&raw) {
            continue;
        }
        if raw.len() <= 64 {
            tags.insert(raw);
        }
    }
    tags.into_iter().collect()
}

/// Extracts unique `[[Wiki-Link]]` target note titles.
pub fn extract_wiki_links(text: &str) -> Vec<String> {
    let mut links = BTreeSet::new();
    for cap in WIKI_LINK_RE.captures_iter(text) {
        let title = cap[1].trim();
        if !title.is_empty() {
            links.insert(title.to_string());
        }
    }
    links.into_iter().collect()
}

pub fn count_words(text: &str) -> i64 {
    text.split_whitespace().count() as i64
}

pub fn count_chars(text: &str) -> i64 {
    text.chars().count() as i64
}

pub fn build_preview(plain_text: &str) -> String {
    let stripped = MARKDOWN_STRIP_RE.replace_all(plain_text, " ");
    let collapsed = WHITESPACE_RE.replace_all(stripped.trim(), " ");
    let chars: Vec<char> = collapsed.chars().collect();
    if chars.len() <= 140 {
        collapsed.into_owned()
    } else {
        let mut s: String = chars[..139].iter().collect();
        s.push('…');
        s
    }
}

/// Converts arbitrary user search text into a safe FTS5 prefix MATCH expression.
/// Each token is double-quoted with internal quotes escaped so FTS5 operators cannot inject or crash.
pub fn build_safe_fts_query(raw_terms: &[String]) -> Option<String> {
    let mut tokens = Vec::new();
    for term in raw_terms {
        let cleaned = term.replace('\0', "").trim().to_string();
        if cleaned.is_empty() {
            continue;
        }
        let escaped = cleaned.replace('"', "\"\"");
        tokens.push(format!("\"{escaped}\"*"));
    }
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

#[derive(Debug, Default)]
pub struct ParsedSearchQuery {
    pub terms: Vec<String>,
    pub tag: Option<String>,
    pub doc_type: Option<String>,
    pub pinned_only: bool,
}

pub fn parse_search_query(raw: &str) -> ParsedSearchQuery {
    let mut parsed = ParsedSearchQuery::default();
    let truncated: String = raw.chars().take(200).collect();
    for part in truncated.split_whitespace() {
        let lower = part.to_lowercase();
        if let Some(tag) = lower.strip_prefix("tag:") {
            let t = tag.trim_start_matches('#').trim();
            if !t.is_empty() {
                parsed.tag = Some(t.to_string());
            }
        } else if let Some(dt) = lower.strip_prefix("type:") {
            if matches!(dt, "rich" | "markdown" | "latex") {
                parsed.doc_type = Some(dt.to_string());
            }
        } else if lower == "is:pinned" {
            parsed.pinned_only = true;
        } else {
            parsed.terms.push(part.to_string());
        }
    }
    parsed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_tags_and_skips_hex_colors() {
        let text = "Working on #hardware and #project/v2 using #D71921 accent. #abc should skip.";
        let tags = extract_tags(text);
        assert_eq!(tags, vec!["hardware".to_string(), "project/v2".to_string()]);
    }

    #[test]
    fn extracts_wiki_links() {
        let text = "See [[Acoustic Spec]] and [[Power Budget|budget]] and [[Notes#Intro]].";
        assert_eq!(
            extract_wiki_links(text),
            vec!["Acoustic Spec", "Notes", "Power Budget"]
        );
    }

    #[test]
    fn sanitizes_malicious_fts_queries() {
        let q = build_safe_fts_query(&["foo\" OR *".into(), "C++".into()]).unwrap();
        assert_eq!(q, "\"foo\"\" OR *\"* AND \"C++\"*");
    }
}
