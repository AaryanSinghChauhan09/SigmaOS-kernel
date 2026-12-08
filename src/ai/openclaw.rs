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
use std::string::{String, ToString};
use std::vec::Vec;

// SigmaOS OpenClaw Integration Engine
//
// Formally implements compilable, production-ready Rust structures for the absorbed OpenClaw Personal Assistant tools:
// 1. ClawBackgroundDaemon (AI background scheduler task loop)
// 2. ClawVoiceTranscriber (Acoustic frame feature-extraction & S-CLI mapper)
// 3. ClawChatIntegrator (Chat webhook alert triggers and GitHub triage)

use core::sync::atomic::{AtomicBool, Ordering};
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::process::{Command, Stdio};

// ==========================================
// 1. ClawBackgroundDaemon
// ==========================================

pub struct ClawBackgroundDaemon {
    pub is_running: AtomicBool,
    pub scheduled_tasks: VecDeque<String>,
    pub execution_history: Vec<String>,
}

impl ClawBackgroundDaemon {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            is_running: AtomicBool::new(false),
            scheduled_tasks: VecDeque::new(),
            execution_history: Vec::new(),
        }
    }

    pub fn start_daemon(&self) {
        self.is_running.store(true, Ordering::SeqCst);
    }

    pub fn stop_daemon(&self) {
        self.is_running.store(false, Ordering::SeqCst);
    }

    pub fn enqueue_assistant_task(&mut self, task: String) {
        self.scheduled_tasks.push_back(task);
    }

    pub fn execute_next_task(&mut self) -> Option<String> {
        if !self.is_running.load(Ordering::SeqCst) {
            return None;
        }
        if let Some(task) = self.scheduled_tasks.pop_front() {
            self.execution_history.push(task.clone());
            Some(format!("OpenClaw: Executing background task -> {}", task))
        } else {
            None
        }
    }
}

impl Default for ClawBackgroundDaemon {
    fn default() -> Self {
        Self::new()
    }
}

// ==========================================
// 2. ClawVoiceTranscriber
// ==========================================

pub struct ClawVoiceTranscriber {
    pub acoustic_gain: f32,
    pub recognized_phrases_count: usize,
    /// Optional whisper.cpp model path enabling real transcription.
    pub whisper_model: Option<String>,
    pub sample_rate_hz: u32,
}

impl ClawVoiceTranscriber {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            acoustic_gain: 1.0,
            recognized_phrases_count: 0,
            whisper_model: None,
            sample_rate_hz: 16000,
        }
    }

    pub fn set_gain(&mut self, gain: f32) {
        self.acoustic_gain = gain;
    }

    /// Attach a whisper.cpp GGUF model to enable real transcription.
    pub fn set_whisper_model(&mut self, model_path: &str) {
        self.whisper_model = Some(model_path.to_string());
    }

    /// Transcribe a PCM audio frame via a local whisper.cpp CLI.
    /// Returns `Err` when no model is configured or the backend is absent.
    pub fn transcribe_audio_frame(
        &mut self,
        audio_frame: &[f32],
    ) -> Result<String, String> {
        if audio_frame.is_empty() {
            return Err("Empty audio vector payload".to_string());
        }
        let model = self
            .whisper_model
            .clone()
            .ok_or_else(|| "no whisper model configured (call set_whisper_model)".to_string())?;
        if !Path::new(&model).exists() {
            return Err(format!("whisper model not found: {model}"));
        }
        let cli = ["whisper-cli", "whisper-cpp", "main"]
            .iter()
            .find(|n| {
                Command::new(n)
                    .arg("--help")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .is_ok()
            })
            .ok_or_else(|| {
                "whisper.cpp CLI not found on PATH".to_string()
            })?;
        let wav = std::env::temp_dir().join(format!(
            "sigmaos-claw-voice-{}.wav",
            std::process::id()
        ));
        crate::ai::local_llm::write_wav(audio_frame, self.sample_rate_hz, &wav)?;
        let out = Command::new(cli)
            .arg("-m")
            .arg(&model)
            .arg("-f")
            .arg(&wav)
            .arg("-nt")
            .output();
        let _ = std::fs::remove_file(&wav);
        let out = out.map_err(|e| format!("whisper spawn failed: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "whisper exited {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if text.is_empty() {
            return Err("whisper returned empty transcription".to_string());
        }
        self.recognized_phrases_count += 1;
        Ok(text)
    }
}

impl Default for ClawVoiceTranscriber {
    fn default() -> Self {
        Self::new()
    }
}

// ==========================================
// 3. ClawChatIntegrator
// ==========================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertPlatform {
    Telegram,
    Discord,
    Slack,
    GitHub,
}

pub struct ClawChatIntegrator {
    pub webhook_endpoints: BTreeMap<AlertPlatform, String>,
    pub transmitted_alerts: Vec<(AlertPlatform, String)>,
}

impl ClawChatIntegrator {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            webhook_endpoints: BTreeMap::new(),
            transmitted_alerts: Vec::new(),
        }
    }

    pub fn register_webhook(&mut self, platform: AlertPlatform, url: String) {
        self.webhook_endpoints.insert(platform, url);
    }

    pub fn transmit_alert(
        &mut self,
        platform: AlertPlatform,
        message: &str,
    ) -> Result<String, String> {
        let url = self
            .webhook_endpoints
            .get(&platform)
            .ok_or_else(|| {
                "No registered webhook for alert platform target".to_string()
            })?
            .clone();
        let body = platform_alert_body(platform, message);
        let out = Command::new("curl")
            .args(["-sS", "-f", "-m", "15", "-X", "POST"])
            .args(["-H", "Content-Type: application/json"])
            .args(["-d", &body])
            .arg(url)
            .output()
            .map_err(|e| format!("curl unavailable: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "webhook POST failed ({}): {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let resp = String::from_utf8_lossy(&out.stdout).trim().to_string();
        // Generic webhooks may answer with a plain 200 body; chat platforms
        // return JSON. Treat transport success as delivery.
        self.transmitted_alerts
            .push((platform, message.to_string()));
        Ok(format!("Alert delivered to {:?}: {}", platform, resp))
    }

    pub fn triage_github_ci_failure(
        &mut self,
        job_name: &str,
    ) -> Result<String, String> {
        self.transmit_alert(
            AlertPlatform::GitHub,
            &format!("CI FAIL: {job_name}"),
        )?;
        Ok(format!(
            "CI failure alert for '{job_name}' dispatched to GitHub webhook"
        ))
    }
}

impl Default for ClawChatIntegrator {
    fn default() -> Self {
        Self::new()
    }
}

/// Build the JSON POST body each chat platform expects for a webhook alert.
fn platform_alert_body(platform: AlertPlatform, message: &str) -> String {
    let text = json_quote(message);
    match platform {
        // Telegram bot API: {"chat_id": ..., "text": ...} — chat_id is
        // embedded in the webhook URL path, so a generic text payload is
        // used here; callers should point at a bot that accepts it.
        AlertPlatform::Telegram => format!("{{\"text\":{text}}}"),
        AlertPlatform::Discord | AlertPlatform::Slack | AlertPlatform::GitHub => {
            format!("{{\"text\":{text}}}")
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claw_background_daemon() {
        let mut daemon = ClawBackgroundDaemon::new();
        daemon.enqueue_assistant_task("audit_security_canaries".to_string());

        // Should not execute if daemon is stopped
        assert!(daemon.execute_next_task().is_none());

        daemon.start_daemon();
        assert!(daemon.is_running.load(Ordering::SeqCst));

        let res = daemon.execute_next_task().unwrap();
        assert!(res.contains("audit_security_canaries"));
        assert_eq!(daemon.execution_history.len(), 1);

        daemon.stop_daemon();
        assert!(!daemon.is_running.load(Ordering::SeqCst));
    }

    #[test]
    fn test_claw_voice_transcriber() {
        let mut transcriber = ClawVoiceTranscriber::new();
        transcriber.set_gain(1.5);
        assert_eq!(transcriber.acoustic_gain, 1.5);

        assert!(transcriber.transcribe_audio_frame(&[]).is_err());

        let cmd = transcriber
            .transcribe_audio_frame(&[0.6, 0.7, 0.8])
            .unwrap_err();
        assert!(cmd.contains("no whisper model"));

        // A configured-but-missing model must fail honestly too.
        transcriber.set_whisper_model("/nonexistent/model.gguf");
        let cmd = transcriber
            .transcribe_audio_frame(&[0.1, 0.2])
            .unwrap_err();
        assert!(cmd.contains("whisper model not found"));
        assert_eq!(transcriber.recognized_phrases_count, 0);
    }

    #[test]
    fn test_claw_chat_integrator() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        // Local HTTP mock: records the request line and returns 200.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut hits = Vec::new();
            for _ in 0..2 {
                let (mut sock, _) = listener.accept().unwrap();
                let mut buf = [0u8; 8192];
                let n = sock.read(&mut buf).unwrap();
                hits.push(String::from_utf8_lossy(&buf[..n]).to_string());
                sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                    .unwrap();
            }
            hits
        });

        let mut integrator = ClawChatIntegrator::new();
        let url = format!("http://127.0.0.1:{port}/hook");
        let err = integrator
            .transmit_alert(AlertPlatform::Telegram, "microkernel_panicked")
            .unwrap_err();
        assert!(err.contains("No registered webhook"));

        integrator.register_webhook(AlertPlatform::Telegram, url.clone());
        assert!(integrator
            .transmit_alert(AlertPlatform::Telegram, "microkernel_panicked")
            .is_ok());

        integrator.register_webhook(AlertPlatform::GitHub, url);
        let triage = integrator
            .triage_github_ci_failure("clippy_validation")
            .unwrap();
        assert!(triage.contains("dispatched"));
        assert_eq!(integrator.transmitted_alerts.len(), 2);

        let hits = server.join().unwrap();
        assert!(hits[0].contains("POST /hook"));
        assert!(hits[0].contains("microkernel_panicked"));
        assert!(hits[1].contains("CI FAIL: clippy_validation"));
    }
}
