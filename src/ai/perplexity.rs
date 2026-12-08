#![allow(clippy::new_without_default)]
#![allow(clippy::manual_memcpy)]
#![allow(clippy::manual_strip)]
#![allow(clippy::type_complexity)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]
#![allow(dead_code)]
#![allow(clippy::items_after_test_module)]
#![allow(clippy::doc_lazy_continuation)]
#![allow(clippy::empty_line_after_doc_comments)]
#![allow(clippy::large_enum_variant)]
#![allow(clippy::collapsible_if)]
#![allow(clippy::collapsible_match)]
#![allow(clippy::unnecessary_lazy_evaluations)]
use std::format;
use std::io::Read;
use std::process::{Command, Stdio};
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

// Perplexity Search integration module.
//
// Talks to the real Perplexity Sonar API (OpenAI-compatible chat
// completions endpoint) via the system `curl` binary — no HTTP crate
// dependency. `execute_search` returns the model's answer plus its
// citations; `extract_snippets` fetches each URL and strips markup to
// plain text. Both fail honestly on missing auth, missing curl, or
// network errors.

const API_URL: &str = "https://api.perplexity.ai/chat/completions";
const SONAR_MODEL: &str = "sonar";
const MAX_FETCH_BYTES: usize = 2 * 1024 * 1024;

pub struct PerplexitySearchResult {
    pub url: String,
    pub title: String,
    pub domain: String,
    pub snippet: String,
}

pub struct PerplexitySnippetResult {
    pub url: String,
    pub text: String,
    pub tokens_count: usize,
    pub error: Option<String>,
}

pub struct PerplexitySearchCli {
    pub api_key: Option<String>,
    pub token_budget: usize,
    pub search_history: Vec<String>,
}

/// Run `curl` with args; returns stdout on success.
fn curl(args: &[&str]) -> Result<String, String> {
    let out = Command::new("curl")
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "curl exited {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Extract the first JSON string value for `key` (handles \" and \\ escapes).
fn json_string_field(json: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\"");
    let start = json.find(&pat)? + pat.len();
    let rest = json[start..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => return None,
            },
            _ => out.push(c),
        }
    }
    None
}

/// Extract all string elements of the top-level `"citations":[...]` array.
fn json_string_array(json: &str, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let pat = format!("\"{key}\"");
    let Some(pos) = json.find(&pat) else {
        return out;
    };
    let rest = &json[pos + pat.len()..];
    let Some(bracket) = rest.find('[') else {
        return out;
    };
    let inner = &rest[bracket + 1..];
    let end = inner.find(']').unwrap_or(inner.len());
    let mut cur = String::new();
    let mut in_str = false;
    let mut esc = false;
    for c in inner[..end].chars() {
        if in_str {
            if esc {
                cur.push(c);
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                out.push(std::mem::take(&mut cur));
                in_str = false;
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_str = true;
        }
    }
    out
}

/// Case-insensitive ASCII substring search on bytes (UTF-8 safe: only
/// matches pure-ASCII needles at ASCII boundaries).
fn find_ci(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len())
        .position(|w| w.eq_ignore_ascii_case(needle))
}

/// Remove `<tag .....</tag>` blocks (script/style/head/...) case-insensitively.
fn strip_tag_block(s: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    loop {
        // Find `<tag` followed by a non-name byte (>, space, /) — a real tag.
        let mut search_from = 0usize;
        let open_pos = loop {
            let Some(pos) = find_ci(rest.as_bytes()[search_from..].as_ref(), open.as_bytes())
                .map(|p| p + search_from)
            else {
                out.push_str(rest);
                return out;
            };
            let after = rest.as_bytes().get(pos + open.len()).copied();
            match after {
                Some(b) if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' => {
                    search_from = pos + 1;
                    continue;
                }
                _ => break pos,
            }
        };
        out.push_str(&rest[..open_pos]);
        let after_open = &rest[open_pos..];
        let Some(gt) = after_open.find('>') else {
            out.push_str(after_open);
            return out;
        };
        let body = &after_open[gt + 1..];
        match find_ci(body.as_bytes(), close.as_bytes()) {
            Some(cpos) => rest = &body[cpos + close.len()..],
            None => return out,
        }
    }
}

/// Strip HTML to readable text: drop script/style/head blocks, tags,
/// decode common entities, collapse whitespace. UTF-8 safe.
fn html_to_text(html: &str) -> String {
    let mut s = html.to_string();
    for tag in ["script", "style", "head", "noscript", "template"] {
        s = strip_tag_block(&s, tag);
    }
    // Remove remaining tags.
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    // Collapse whitespace, decode a few common entities.
    let mut text = String::new();
    let mut ws = false;
    for c in out.chars() {
        if c.is_whitespace() {
            if !ws {
                text.push(' ');
                ws = true;
            }
        } else {
            text.push(c);
            ws = false;
        }
    }
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

fn domain_of(url: &str) -> String {
    url.trim_start_matches("https://")
        .trim_start_matches("http://")
        .split('/')
        .next()
        .unwrap_or(url)
        .to_string()
}

impl PerplexitySearchCli {
    pub fn new(token_budget: usize) -> Self {
        Self {
            api_key: None,
            token_budget,
            search_history: Vec::new(),
        }
    }

    pub fn authenticate(&mut self, key: &str) {
        self.api_key = Some(key.to_string());
    }

    /// Ask the Perplexity Sonar API. Returns one result per citation URL
    /// (falling back to a single result carrying the answer text when the
    /// response has no citations).
    pub fn execute_search(
        &mut self,
        query: &str,
        limit: usize,
    ) -> Result<Vec<PerplexitySearchResult>, String> {
        let key = self
            .api_key
            .clone()
            .ok_or_else(|| "Missing Perplexity API Key authentication".to_string())?;
        self.search_history.push(query.to_string());

        let body = format!(
            r#"{{"model":"{SONAR_MODEL}","messages":[{{"role":"user","content":{}}}],"max_tokens":1024}}"#,
            json_quote(query)
        );
        let raw = curl(&[
            "-fsS",
            "-X",
            "POST",
            API_URL,
            "-H",
            &format!("Authorization: Bearer {key}"),
            "-H",
            "Content-Type: application/json",
            "-d",
            &body,
        ])?;
        let content = json_string_field(&raw, "content")
            .ok_or_else(|| "Perplexity response missing message content".to_string())?;
        let citations = json_string_array(&raw, "citations");

        let mut results: Vec<PerplexitySearchResult> = citations
            .into_iter()
            .take(limit)
            .map(|url| PerplexitySearchResult {
                domain: domain_of(&url),
                url: url.clone(),
                title: domain_of(&url),
                snippet: content.lines().next().unwrap_or("").to_string(),
            })
            .collect();
        if results.is_empty() {
            results.push(PerplexitySearchResult {
                url: String::new(),
                title: "Perplexity answer".to_string(),
                domain: String::new(),
                snippet: content,
            });
        }
        Ok(results)
    }

    /// Fetch each URL and return its text content, capped by the token
    /// budget (1 token ≈ 4 bytes).
    pub fn extract_snippets(
        &mut self,
        urls: &[&str],
        max_tokens_per_page: usize,
    ) -> Result<Vec<PerplexitySnippetResult>, String> {
        if self.api_key.is_none() {
            return Err("Missing Perplexity API Key authentication".to_string());
        }

        let mut results = Vec::new();
        for &url in urls {
            let tokens = max_tokens_per_page.min(100);
            if self.token_budget < tokens {
                results.push(PerplexitySnippetResult {
                    url: url.to_string(),
                    text: String::new(),
                    tokens_count: 0,
                    error: Some("Token budget exceeded".to_string()),
                });
                continue;
            }
            self.token_budget -= tokens;
            match fetch_page_text(url, tokens * 4) {
                Ok(text) => results.push(PerplexitySnippetResult {
                    url: url.to_string(),
                    text,
                    tokens_count: tokens,
                    error: None,
                }),
                Err(e) => results.push(PerplexitySnippetResult {
                    url: url.to_string(),
                    text: String::new(),
                    tokens_count: 0,
                    error: Some(e),
                }),
            }
        }
        Ok(results)
    }
}

/// JSON-encode a string literal (quotes + backslash + control chars).
fn json_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// GET a URL (max MAX_FETCH_BYTES) and return stripped text capped at `max_chars`.
fn fetch_page_text(url: &str, max_chars: usize) -> Result<String, String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(format!("refusing non-http(s) URL: {url}"));
    }
    let mut child = Command::new("curl")
        .args(["-fsSL", "--max-time", "20", "--max-filesize", "2097152"])
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    let mut buf = Vec::new();
    let mut stdout = child.stdout.take().ok_or("curl stdout not piped")?;
    stdout
        .by_ref()
        .take(MAX_FETCH_BYTES as u64)
        .read_to_end(&mut buf)
        .map_err(|e| format!("read failed: {e}"))?;
    let status = child.wait().map_err(|e| format!("wait failed: {e}"))?;
    if !status.success() {
        return Err(format!("curl exited {status} for {url}"));
    }
    let html = String::from_utf8_lossy(&buf);
    let text = html_to_text(&html);
    Ok(text.chars().take(max_chars).collect())
}

impl Default for PerplexitySearchCli {
    fn default() -> Self {
        Self::new(4096)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_requires_auth() {
        let mut cli = PerplexitySearchCli::new(2048);
        assert!(cli.execute_search("rust async", 1).is_err());
        assert!(cli.extract_snippets(&["https://example.com"], 10).is_err());
        assert!(cli.search_history.is_empty());
    }

    #[test]
    fn test_json_string_field() {
        let json = r#"{"choices":[{"message":{"content":"hello \"world\"\nline2"}}]}"#;
        assert_eq!(
            json_string_field(json, "content"),
            Some("hello \"world\"\nline2".to_string())
        );
        assert_eq!(json_string_field(json, "missing"), None);
    }

    #[test]
    fn test_json_string_array() {
        let json = r#"{"citations":["https://a.com","https://b.com"],"x":1}"#;
        assert_eq!(
            json_string_array(json, "citations"),
            vec!["https://a.com".to_string(), "https://b.com".to_string()]
        );
        assert!(json_string_array(json, "nope").is_empty());
    }

    #[test]
    fn test_html_to_text_strips_markup() {
        let html = "<html><head><title>t</title></head><body><p>Hello <b>world</b></p><script>x()</script></body></html>";
        let text = html_to_text(html);
        assert!(text.contains("Hello world"));
        assert!(!text.contains("<p>"));
        assert!(!text.contains("x()"));
        assert!(!text.contains("title"));
    }

    #[test]
    fn test_domain_of() {
        assert_eq!(domain_of("https://docs.rs/serde"), "docs.rs");
        assert_eq!(domain_of("http://a.b.c/x"), "a.b.c");
    }

    #[test]
    fn test_fetch_rejects_non_http() {
        assert!(fetch_page_text("file:///etc/passwd", 100).is_err());
        assert!(fetch_page_text("ftp://x", 100).is_err());
    }

    #[test]
    fn test_json_quote() {
        assert_eq!(json_quote("a\"b\\c\nd"), "\"a\\\"b\\\\c\\nd\"");
    }
}
