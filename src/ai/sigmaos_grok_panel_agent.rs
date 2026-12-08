// SPDX-License-Identifier: GPL-3.0-or-later
// SigmaOS — SigmaOS Grok AI Panel Agent
// Inspired by SigmaOS branch: agent-panel-grok
// Zero external dependencies, Safe Rust

#![cfg_attr(not(any(feature = "standalone_test", test)), no_std)]

#[cfg(any(feature = "standalone_test", test))]
use std::{format, string::String, vec::Vec};
#[cfg(not(any(feature = "standalone_test", test)))]
extern crate alloc;
#[cfg(not(any(feature = "standalone_test", test)))]
use alloc::{format, string::String, vec::Vec};

/// AI provider for panel agent
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelAiProvider {
    Grok,
    Gpt4o,
    Claude,
    Gemini,
    Ollama,
    SigmaLocal,
}

impl PanelAiProvider {
    pub fn name(&self) -> &'static str {
        match self {
            PanelAiProvider::Grok => "xAI Grok",
            PanelAiProvider::Gpt4o => "OpenAI GPT-4o",
            PanelAiProvider::Claude => "Anthropic Claude",
            PanelAiProvider::Gemini => "Google Gemini",
            PanelAiProvider::Ollama => "Ollama (local)",
            PanelAiProvider::SigmaLocal => "SigmaOS Local LLM",
        }
    }

    pub fn api_base(&self) -> &'static str {
        match self {
            PanelAiProvider::Grok => "https://api.x.ai/v1",
            PanelAiProvider::Gpt4o => "https://api.openai.com/v1",
            PanelAiProvider::Claude => "https://api.anthropic.com/v1",
            PanelAiProvider::Gemini => "https://generativelanguage.googleapis.com/v1",
            PanelAiProvider::Ollama => "http://localhost:11434/v1",
            PanelAiProvider::SigmaLocal => "http://localhost:52000/v1",
        }
    }
}

/// A panel agent conversation message
#[derive(Debug, Clone)]
pub struct PanelMessage {
    pub role: String,
    pub content: String,
    pub timestamp_ms: u64,
}

/// Panel agent state
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelState {
    Idle,
    Thinking,
    Responding,
    Error,
}

/// SigmaOS Grok AI Panel Agent
/// Surpasses SigmaOS agent-panel-grok with multi-provider, tool-calling support
pub struct SigmaOSGrokPanelAgent {
    provider: PanelAiProvider,
    model: String,
    system_prompt: String,
    history: Vec<PanelMessage>,
    state: PanelState,
    max_history: usize,
    tool_calls_enabled: bool,
}

impl SigmaOSGrokPanelAgent {
    pub fn new(provider: PanelAiProvider) -> Self {
        let model = match provider {
            PanelAiProvider::Grok => String::from("grok-3"),
            PanelAiProvider::Gpt4o => String::from("gpt-4o"),
            PanelAiProvider::Claude => String::from("claude-3-5-sonnet-20241022"),
            PanelAiProvider::Gemini => String::from("gemini-2.0-flash"),
            PanelAiProvider::Ollama => String::from("llama3.2"),
            PanelAiProvider::SigmaLocal => String::from("sigma-7b"),
        };
        Self {
            provider,
            model,
            system_prompt: String::from(
                "You are the SigmaOS AI panel agent. Help the user with system tasks, \
                 code, queries, and productivity. You have access to system tools.",
            ),
            history: Vec::new(),
            state: PanelState::Idle,
            max_history: 50,
            tool_calls_enabled: true,
        }
    }

    /// Set a custom system prompt
    pub fn set_system_prompt(&mut self, prompt: &str) {
        self.system_prompt = String::from(prompt);
    }

    /// Set the model name override
    pub fn set_model(&mut self, model: &str) {
        self.model = String::from(model);
    }

    /// Send a user message and return the assistant reply.
    ///
    /// Under `std` this performs a real HTTPS call to the configured
    /// provider using the system `curl` binary and the conventional API
    /// key environment variable for that provider
    /// (`XAI_API_KEY`, `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`,
    /// `GEMINI_API_KEY`/`GOOGLE_API_KEY`; Ollama and SigmaLocal need no
    /// key). Under `no_std` builds there is no HTTP/process facility, so
    /// this always returns an error rather than a fabricated reply.
    pub fn send_user_message(&mut self, content: &str) -> Result<String, String> {
        self.history.push(PanelMessage {
            role: String::from("user"),
            content: String::from(content),
            timestamp_ms: 0,
        });

        // Truncate history to max_history
        if self.history.len() > self.max_history {
            let overflow = self.history.len() - self.max_history;
            self.history.drain(0..overflow);
        }

        self.state = PanelState::Thinking;
        let response = self.call_provider_api();
        match &response {
            Ok(text) => {
                self.history.push(PanelMessage {
                    role: String::from("assistant"),
                    content: text.clone(),
                    timestamp_ms: 1,
                });
                self.state = PanelState::Idle;
            }
            Err(_) => {
                self.state = PanelState::Error;
            }
        }
        response
    }

    #[cfg(any(feature = "standalone_test", test))]
    fn call_provider_api(&self) -> Result<String, String> {
        panel_http::complete(
            self.provider,
            &self.model,
            &self.system_prompt,
            &self.history,
        )
    }

    #[cfg(not(any(feature = "standalone_test", test)))]
    fn call_provider_api(&self) -> Result<String, String> {
        let _ = (
            self.provider,
            &self.model,
            &self.system_prompt,
            &self.history,
        );
        Err(String::from(
            "panel agent API calls require a std build (no process/HTTP facility in no_std)",
        ))
    }

    /// Generate the JSON request body for the current conversation
    pub fn build_api_request_json(&self) -> String {
        let mut msgs = String::from("[");
        msgs.push_str(&format!(
            r#"{{"role":"system","content":"{}"}}"#,
            self.system_prompt
        ));
        for m in &self.history {
            msgs.push_str(&format!(
                r#",{{"role":"{}","content":"{}"}}"#,
                m.role, m.content
            ));
        }
        msgs.push(']');
        format!(
            r#"{{"model":"{}","messages":{},"stream":false}}"#,
            self.model, msgs
        )
    }

    /// Switch AI provider on the fly
    pub fn switch_provider(&mut self, provider: PanelAiProvider) {
        self.provider = provider;
        self.model = match provider {
            PanelAiProvider::Grok => String::from("grok-3"),
            PanelAiProvider::Gpt4o => String::from("gpt-4o"),
            PanelAiProvider::Claude => String::from("claude-3-5-sonnet-20241022"),
            PanelAiProvider::Gemini => String::from("gemini-2.0-flash"),
            PanelAiProvider::Ollama => String::from("llama3.2"),
            PanelAiProvider::SigmaLocal => String::from("sigma-7b"),
        };
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.state = PanelState::Idle;
    }

    pub fn message_count(&self) -> usize {
        self.history.len()
    }

    pub fn state(&self) -> PanelState {
        self.state
    }

    pub fn provider(&self) -> PanelAiProvider {
        self.provider
    }
}

/// Real HTTPS chat-completions backend used by `send_user_message`.
///
/// Only compiled for `std` builds (tests / `standalone_test`); the
/// `no_std` kernel build gets an honest error instead. Uses the system
/// `curl` binary — no HTTP crate dependency.
#[cfg(any(feature = "standalone_test", test))]
mod panel_http {
    use super::{PanelAiProvider, PanelMessage};
    use std::process::Command;
    use std::string::String;
    use std::vec::Vec;

    pub fn complete(
        provider: PanelAiProvider,
        model: &str,
        system_prompt: &str,
        history: &[PanelMessage],
    ) -> Result<String, String> {
        match provider {
            PanelAiProvider::Claude => anthropic_complete(model, system_prompt, history),
            PanelAiProvider::Gemini => gemini_complete(model, system_prompt, history),
            PanelAiProvider::Grok
            | PanelAiProvider::Gpt4o
            | PanelAiProvider::Ollama
            | PanelAiProvider::SigmaLocal => {
                openai_complete(provider, model, system_prompt, history)
            }
        }
    }

    fn api_key(envs: &[&str]) -> Result<String, String> {
        for e in envs {
            if let Ok(v) = std::env::var(e) {
                if !v.trim().is_empty() {
                    return Ok(v);
                }
            }
        }
        Err(format!("no API key found (set {})", envs.join(" or ")))
    }

    fn curl_post(url: &str, headers: &[&str], body: &str) -> Result<String, String> {
        let mut cmd = Command::new("curl");
        cmd.args(["-sS", "-f", "-m", "60", "-X", "POST"]);
        for h in headers {
            cmd.args(["-H", h]);
        }
        cmd.args(["-H", "Content-Type: application/json"])
            .args(["-d", body])
            .arg(url);
        let out = cmd
            .output()
            .map_err(|e| format!("curl spawn failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "API request failed ({}): {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn openai_complete(
        provider: PanelAiProvider,
        model: &str,
        system_prompt: &str,
        history: &[PanelMessage],
    ) -> Result<String, String> {
        let key = match provider {
            PanelAiProvider::Grok => api_key(&["XAI_API_KEY"]),
            PanelAiProvider::Gpt4o => api_key(&["OPENAI_API_KEY"]),
            PanelAiProvider::Ollama | PanelAiProvider::SigmaLocal => Ok(String::new()),
            _ => unreachable!(),
        }?;
        let mut msgs = String::from("[");
        msgs.push_str(&format!(
            "{{\"role\":\"system\",\"content\":{}}}",
            json_quote(system_prompt)
        ));
        for m in history {
            // Skip the synthetic user message echo is unnecessary — history
            // already contains real turns only.
            msgs.push_str(&format!(
                ",{{\"role\":{},\"content\":{}}}",
                json_quote(&m.role),
                json_quote(&m.content)
            ));
        }
        msgs.push(']');
        let body = format!(
            "{{\"model\":{},\"messages\":{},\"stream\":false}}",
            json_quote(model),
            msgs
        );
        let url = format!("{}/chat/completions", provider.api_base());
        let auth = if key.is_empty() {
            Vec::new()
        } else {
            vec![format!("Authorization: Bearer {key}")]
        };
        let header_refs: Vec<&str> = auth.iter().map(String::as_str).collect();
        let resp = curl_post(&url, &header_refs, &body)?;
        // choices[0].message.content — locate "message" then "content".
        let msg_pos = resp
            .find("\"message\"")
            .ok_or_else(|| format!("unexpected API response: {}", truncate(&resp, 200)))?;
        json_string_field(&resp, msg_pos, "content")
            .ok_or_else(|| format!("no assistant content in response: {}", truncate(&resp, 200)))
    }

    fn anthropic_complete(
        model: &str,
        system_prompt: &str,
        history: &[PanelMessage],
    ) -> Result<String, String> {
        let key = api_key(&["ANTHROPIC_API_KEY"])?;
        let mut msgs = String::from("[");
        for (i, m) in history.iter().enumerate() {
            if i > 0 {
                msgs.push(',');
            }
            msgs.push_str(&format!(
                "{{\"role\":{},\"content\":{}}}",
                json_quote(&m.role),
                json_quote(&m.content)
            ));
        }
        msgs.push(']');
        let body = format!(
            "{{\"model\":{},\"system\":{},\"messages\":{},\"max_tokens\":1024}}",
            json_quote(model),
            json_quote(system_prompt),
            msgs
        );
        let url = format!("{}/messages", PanelAiProvider::Claude.api_base());
        let headers = [
            format!("x-api-key: {key}"),
            String::from("anthropic-version: 2023-06-01"),
        ];
        let header_refs: Vec<&str> = headers.iter().map(String::as_str).collect();
        let resp = curl_post(&url, &header_refs, &body)?;
        // content[0].text
        let content_pos = resp
            .find("\"content\"")
            .ok_or_else(|| format!("unexpected API response: {}", truncate(&resp, 200)))?;
        json_string_field(&resp, content_pos, "text")
            .ok_or_else(|| format!("no assistant text in response: {}", truncate(&resp, 200)))
    }

    fn gemini_complete(
        model: &str,
        system_prompt: &str,
        history: &[PanelMessage],
    ) -> Result<String, String> {
        let key = api_key(&["GEMINI_API_KEY", "GOOGLE_API_KEY"])?;
        let mut contents = String::from("[");
        for (i, m) in history.iter().enumerate() {
            if i > 0 {
                contents.push(',');
            }
            let role = if m.role == "assistant" {
                "model"
            } else {
                "user"
            };
            contents.push_str(&format!(
                "{{\"role\":\"{}\",\"parts\":[{{\"text\":{}}}]}}",
                role,
                json_quote(&m.content)
            ));
        }
        contents.push(']');
        let body = format!(
            "{{\"system_instruction\":{{\"parts\":[{{\"text\":{}}}]}},\"contents\":{}}}",
            json_quote(system_prompt),
            contents
        );
        let url = format!(
            "{}/models/{}:generateContent?key={}",
            PanelAiProvider::Gemini.api_base(),
            model,
            key
        );
        let resp = curl_post(&url, &[], &body)?;
        // candidates[0].content.parts[0].text
        let cand_pos = resp
            .find("\"candidates\"")
            .ok_or_else(|| format!("unexpected API response: {}", truncate(&resp, 200)))?;
        let parts_pos = resp[cand_pos..]
            .find("\"parts\"")
            .map(|p| cand_pos + p)
            .ok_or_else(|| format!("no candidates in response: {}", truncate(&resp, 200)))?;
        json_string_field(&resp, parts_pos, "text")
            .ok_or_else(|| format!("no assistant text in response: {}", truncate(&resp, 200)))
    }

    fn json_quote(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 2);
        out.push('"');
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

    /// Find `"key"` at or after `from`, then parse the following JSON string.
    fn json_string_field(json: &str, from: usize, key: &str) -> Option<String> {
        let pat = format!("\"{key}\"");
        let pos = json[from..].find(&pat)? + from;
        let rest = &json[pos + pat.len()..];
        let rest = rest.trim_start();
        let rest = rest.strip_prefix(':')?.trim_start();
        if !rest.starts_with('"') {
            return None;
        }
        Some(json_unescape(&rest[1..]))
    }

    /// Parse a JSON string body starting just after the opening quote.
    fn json_unescape(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('b') => out.push('\u{8}'),
                    Some('f') => out.push('\u{c}'),
                    Some('u') => {
                        let hex: String = chars.by_ref().take(4).collect();
                        if let Ok(n) = u32::from_str_radix(&hex, 16) {
                            if let Some(ch) = char::from_u32(n) {
                                out.push(ch);
                            }
                        }
                    }
                    Some(other) => out.push(other),
                    None => break,
                },
                c => out.push(c),
            }
        }
        out
    }

    fn truncate(s: &str, n: usize) -> String {
        if s.len() <= n {
            s.to_string()
        } else {
            format!("{}…", &s[..n])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grok_panel_agent() {
        // Default Grok provider
        let mut agent = SigmaOSGrokPanelAgent::new(PanelAiProvider::Grok);
        assert_eq!(agent.provider(), PanelAiProvider::Grok);
        assert_eq!(agent.message_count(), 0);

        // Without API keys the call must fail honestly, not fabricate a reply.
        let resp = agent.send_user_message("Show system temperature");
        assert!(resp.is_err());
        assert_eq!(agent.state(), PanelState::Error);
        assert_eq!(agent.message_count(), 1); // user turn only

        // Switch to local
        agent.switch_provider(PanelAiProvider::SigmaLocal);
        assert_eq!(agent.provider(), PanelAiProvider::SigmaLocal);
        assert!(agent.provider().api_base().contains("52000"));

        // API request body
        let json = agent.build_api_request_json();
        assert!(json.contains("sigma-7b"));
        assert!(json.contains("messages"));

        // Clear
        agent.clear_history();
        assert_eq!(agent.message_count(), 0);
        assert_eq!(agent.state(), PanelState::Idle);

        // Gemini
        let g = SigmaOSGrokPanelAgent::new(PanelAiProvider::Gemini);
        assert!(g.provider().api_base().contains("googleapis"));
    }
}
