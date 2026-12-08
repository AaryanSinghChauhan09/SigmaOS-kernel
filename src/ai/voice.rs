//! SigmaOS Voice Recognition and Synthesis Module
//!
//! This module provides voice recognition (speech-to-text) and synthesis (text-to-speech)
//! capabilities for the SigmaOS AI ecosystem, including local inference and AI integration.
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

extern crate alloc;

use std::format;
use std::vec;

// (no_std only applicable at crate root - removed)

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::string::{String, ToString};
use std::vec::Vec;

/// Voice recognition model type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceModel {
    WhisperTiny,
    WhisperBase,
    WhisperSmall,
    WhisperMedium,
    WhisperLarge,
}

/// Voice synthesis model type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SynthesisModel {
    ESpeak,
    Festival,
    Tacotron2,
    WaveGlow,
}

/// Audio format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFormat {
    Pcm16,
    Pcm32,
    Mp3,
    Opus,
}

/// Voice recognition result
#[derive(Debug, Clone)]
pub struct RecognitionResult {
    pub text: String,
    pub confidence: f32,
    pub language: String,
    pub duration_ms: u32,
}

impl RecognitionResult {
    pub fn new(text: String, confidence: f32, language: String, duration_ms: u32) -> Self {
        Self {
            text,
            confidence,
            language,
            duration_ms,
        }
    }
}

/// Voice synthesis result
#[derive(Debug, Clone)]
pub struct SynthesisResult {
    pub audio_data: Vec<u8>,
    pub format: AudioFormat,
    pub sample_rate: u32,
    pub duration_ms: u32,
}

impl SynthesisResult {
    pub fn new(
        audio_data: Vec<u8>,
        format: AudioFormat,
        sample_rate: u32,
        duration_ms: u32,
    ) -> Self {
        Self {
            audio_data,
            format,
            sample_rate,
            duration_ms,
        }
    }
}

/// Voice recognition engine
pub struct VoiceRecognizer {
    model: VoiceModel,
    language: String,
    sample_rate: u32,
    /// Optional whisper.cpp GGUF model enabling real transcription.
    whisper_gguf: Option<String>,
}

impl VoiceRecognizer {
    pub fn new(model: VoiceModel, language: String, sample_rate: u32) -> Self {
        Self {
            model,
            language,
            sample_rate,
            whisper_gguf: None,
        }
    }

    /// Attach a whisper.cpp GGUF model to enable real speech recognition.
    pub fn set_whisper_model(&mut self, gguf_path: &str) {
        self.whisper_gguf = Some(gguf_path.to_string());
    }

    /// Recognize speech from PCM audio data by invoking a local
    /// whisper.cpp CLI on a temporary WAV file.
    ///
    /// Returns `Err` for unsupported formats, a missing model, or a
    /// missing/failed whisper.cpp backend — never fabricated text.
    pub fn recognize(
        &self,
        audio_data: &[u8],
        format: AudioFormat,
    ) -> Result<RecognitionResult, String> {
        if format != AudioFormat::Pcm16 && format != AudioFormat::Pcm32 {
            return Err("Unsupported audio format for recognition".to_string());
        }
        if audio_data.is_empty() {
            return Err("Empty audio buffer".to_string());
        }
        let model = self.whisper_gguf.as_deref().ok_or_else(|| {
            "no whisper model configured (call set_whisper_model)".to_string()
        })?;
        if !Path::new(model).exists() {
            return Err(format!("whisper model not found: {model}"));
        }
        let cli = crate::ai::local_llm::find_binary(&["whisper-cli", "whisper-cpp", "main"])
            .ok_or_else(|| {
                "whisper.cpp CLI not found on PATH (install whisper.cpp to enable voice input)"
                    .to_string()
            })?;

        // Decode PCM bytes to f32 samples for the WAV encoder.
        let pcm: Vec<f32> = match format {
            AudioFormat::Pcm16 => audio_data
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / i16::MAX as f32)
                .collect(),
            AudioFormat::Pcm32 => audio_data
                .chunks_exact(4)
                .map(|c| {
                    i32::from_le_bytes([c[0], c[1], c[2], c[3]]) as f32
                        / i32::MAX as f32
                })
                .collect(),
            _ => unreachable!(),
        };
        let duration_ms = (pcm.len() as u64 * 1000 / self.sample_rate as u64) as u32;

        let wav = std::env::temp_dir().join(format!(
            "sigmaos-voice-rec-{}.wav",
            std::process::id()
        ));
        crate::ai::local_llm::write_wav(&pcm, self.sample_rate, &wav)?;
        let out = Command::new(cli)
            .arg("-m")
            .arg(model)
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
        Ok(RecognitionResult::new(
            text,
            0.0, // whisper.cpp CLI does not report a confidence score
            self.language.clone(),
            duration_ms,
        ))
    }

    /// Set recognition language
    pub fn set_language(&mut self, language: String) {
        self.language = language;
    }

    /// Set voice model
    pub fn set_model(&mut self, model: VoiceModel) {
        self.model = model;
    }

    /// Get current model
    pub fn get_model(&self) -> VoiceModel {
        self.model
    }

    /// Get current language
    pub fn get_language(&self) -> &str {
        &self.language
    }
}

impl Default for VoiceRecognizer {
    fn default() -> Self {
        Self::new(VoiceModel::WhisperBase, "en-US".to_string(), 16000)
    }
}

/// Voice synthesis engine
pub struct VoiceSynthesizer {
    model: SynthesisModel,
    voice_id: String,
    sample_rate: u32,
}

impl VoiceSynthesizer {
    pub fn new(model: SynthesisModel, voice_id: String, sample_rate: u32) -> Self {
        Self {
            model,
            voice_id,
            sample_rate,
        }
    }

    /// Synthesize speech from text using a local TTS CLI
    /// (espeak-ng / espeak / flite / pico2wave), returning the WAV bytes.
    ///
    /// Only PCM WAV output is supported; compressed formats (`Mp3`,
    /// `Opus`) return `Err` rather than silently emitting the wrong
    /// container. Returns `Err` when no TTS backend is installed.
    pub fn synthesize(&self, text: &str, format: AudioFormat) -> Result<SynthesisResult, String> {
        if text.is_empty() {
            return Err("Text cannot be empty".to_string());
        }
        if format != AudioFormat::Pcm16 && format != AudioFormat::Pcm32 {
            return Err(format!(
                "synthesis to {:?} not supported (TTS backends emit PCM WAV)",
                format
            ));
        }
        let wav = std::env::temp_dir().join(format!(
            "sigmaos-tts-{}-{}.wav",
            std::process::id(),
            text.len()
        ));
        let _ = std::fs::remove_file(&wav);

        let backend = [
            ("espeak-ng", vec!["-v", "en", "-w"]),
            ("espeak", vec!["-v", "en", "-w"]),
            ("flite", vec![]),
            ("pico2wave", vec!["-w"]),
        ]
        .into_iter()
        .find(|(name, _)| {
            Command::new(name)
                .arg("--version")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok()
        })
        .ok_or_else(|| {
            "no TTS backend found on PATH (install espeak-ng, espeak, flite, or pico2wave)"
                .to_string()
        })?;

        // flite syntax: `flite -t <text> -o <wav>`; the others take
        // `<opts> -w <wav> <text>`.
        let mut cmd = Command::new(backend.0);
        if backend.0 == "flite" {
            cmd.arg("-t").arg(text).arg("-o").arg(&wav);
        } else {
            for a in &backend.1 {
                cmd.arg(a);
            }
            cmd.arg(&wav).arg(text);
        }
        let out = cmd
            .output()
            .map_err(|e| format!("{} spawn failed: {e}", backend.0))?;
        if !out.status.success() {
            return Err(format!(
                "{} exited {}: {}",
                backend.0,
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let audio_data = std::fs::read(&wav)
            .map_err(|e| format!("failed to read synthesized WAV: {e}"))?;
        let _ = std::fs::remove_file(&wav);
        if audio_data.is_empty() {
            return Err("TTS backend produced empty audio".to_string());
        }
        let (rate, duration_ms) = wav_rate_and_duration(&audio_data);
        Ok(SynthesisResult::new(
            audio_data,
            format,
            rate.unwrap_or(self.sample_rate),
            duration_ms.unwrap_or(0),
        ))
    }

    /// Set voice
    pub fn set_voice(&mut self, voice_id: String) {
        self.voice_id = voice_id;
    }

    /// Set synthesis model
    pub fn set_model(&mut self, model: SynthesisModel) {
        self.model = model;
    }

    /// Get current model
    pub fn get_model(&self) -> SynthesisModel {
        self.model
    }

    /// Get current voice
    pub fn get_voice(&self) -> &str {
        &self.voice_id
    }
}

impl Default for VoiceSynthesizer {
    fn default() -> Self {
        Self::new(SynthesisModel::ESpeak, "default".to_string(), 22050)
    }
}

/// Voice assistant - combines recognition and synthesis
pub struct VoiceAssistant {
    recognizer: VoiceRecognizer,
    synthesizer: VoiceSynthesizer,
    context: BTreeMap<String, String>,
}

impl VoiceAssistant {
    pub fn new(recognizer: VoiceRecognizer, synthesizer: VoiceSynthesizer) -> Self {
        Self {
            recognizer,
            synthesizer,
            context: BTreeMap::new(),
        }
    }

    /// Process voice input and generate response
    pub fn process(
        &mut self,
        audio_input: &[u8],
        format: AudioFormat,
    ) -> Result<SynthesisResult, String> {
        // Recognize speech
        let recognition = self.recognizer.recognize(audio_input, format)?;

        // Process the recognized text (in a real implementation, this would use an AI agent)
        let response_text = self.generate_response(&recognition.text);

        // Synthesize response
        let synthesis = self.synthesizer.synthesize(&response_text, format)?;

        Ok(synthesis)
    }

    /// Generate response from recognized text
    fn generate_response(&self, text: &str) -> String {
        // In a real implementation, this would use the AI orchestrator
        // For now, return a simple response
        format!("I heard: {}", text)
    }

    /// Set context value
    pub fn set_context(&mut self, key: String, value: String) {
        self.context.insert(key, value);
    }

    /// Get context value
    pub fn get_context(&self, key: &str) -> Option<&String> {
        self.context.get(key)
    }

    /// Clear context
    pub fn clear_context(&mut self) {
        self.context.clear();
    }

    /// Get recognizer
    pub fn recognizer(&self) -> &VoiceRecognizer {
        &self.recognizer
    }

    /// Get recognizer mutably
    pub fn recognizer_mut(&mut self) -> &mut VoiceRecognizer {
        &mut self.recognizer
    }

    /// Get synthesizer
    pub fn synthesizer(&self) -> &VoiceSynthesizer {
        &self.synthesizer
    }

    /// Get synthesizer mutably
    pub fn synthesizer_mut(&mut self) -> &mut VoiceSynthesizer {
        &mut self.synthesizer
    }
}

impl Default for VoiceAssistant {
    fn default() -> Self {
        Self::new(VoiceRecognizer::default(), VoiceSynthesizer::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_voice_recognizer_creation() {
        let recognizer = VoiceRecognizer::new(VoiceModel::WhisperBase, "en-US".to_string(), 16000);
        assert_eq!(recognizer.get_model(), VoiceModel::WhisperBase);
        assert_eq!(recognizer.get_language(), "en-US");
    }

    #[test]
    fn test_voice_recognizer_recognize() {
        let recognizer = VoiceRecognizer::default();
        let audio_data = vec![0u8; 32000]; // 1 second of 16kHz PCM16
        // No whisper model configured → honest error, never fake text.
        let result = recognizer.recognize(&audio_data, AudioFormat::Pcm16);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("no whisper model"));

        // A configured-but-missing model path fails honestly too.
        let mut r = VoiceRecognizer::default();
        r.set_whisper_model("/nonexistent/model.gguf");
        assert!(r.recognize(&audio_data, AudioFormat::Pcm16).is_err());
    }

    #[test]
    fn test_voice_recognizer_unsupported_format() {
        let recognizer = VoiceRecognizer::default();
        let audio_data = vec![0u8; 32000];
        let result = recognizer.recognize(&audio_data, AudioFormat::Mp3);
        assert!(result.is_err());
    }

    #[test]
    fn test_voice_synthesizer_creation() {
        let synthesizer =
            VoiceSynthesizer::new(SynthesisModel::ESpeak, "default".to_string(), 22050);
        assert_eq!(synthesizer.get_model(), SynthesisModel::ESpeak);
        assert_eq!(synthesizer.get_voice(), "default");
    }

    #[test]
    fn test_voice_synthesizer_synthesize() {
        let synthesizer = VoiceSynthesizer::default();
        let result = synthesizer.synthesize("Hello world", AudioFormat::Pcm16);
        match result {
            // With a TTS backend installed we get real WAV bytes back.
            Ok(synthesis) => {
                assert_eq!(synthesis.format, AudioFormat::Pcm16);
                assert!(synthesis.audio_data.starts_with(b"RIFF"));
            }
            // Without one, an honest error — never silent fake audio.
            Err(e) => assert!(e.contains("TTS backend")),
        }
        // Compressed formats are refused rather than mislabeled.
        assert!(synthesizer.synthesize("Hello", AudioFormat::Mp3).is_err());
    }

    #[test]
    fn test_voice_synthesizer_empty_text() {
        let synthesizer = VoiceSynthesizer::default();
        let result = synthesizer.synthesize("", AudioFormat::Pcm16);
        assert!(result.is_err());
    }

    #[test]
    fn test_voice_assistant_creation() {
        let assistant = VoiceAssistant::default();
        assert_eq!(assistant.recognizer().get_language(), "en-US");
        assert_eq!(assistant.synthesizer().get_voice(), "default");
    }

    #[test]
    fn test_voice_assistant_process() {
        let mut assistant = VoiceAssistant::default();
        let audio_data = vec![0u8; 32000];
        // Recognition needs a configured whisper model — without one the
        // pipeline fails honestly at the first stage.
        assert!(assistant.process(&audio_data, AudioFormat::Pcm16).is_err());
    }

    #[test]
    fn test_voice_assistant_context() {
        let mut assistant = VoiceAssistant::default();
        assistant.set_context("user".to_string(), "test".to_string());
        assert_eq!(assistant.get_context("user"), Some(&"test".to_string()));
        assistant.clear_context();
        assert_eq!(assistant.get_context("user"), None);
    }

    #[test]
    fn test_recognition_result_creation() {
        let result = RecognitionResult::new("test".to_string(), 0.9, "en".to_string(), 100);
        assert_eq!(result.text, "test");
        assert_eq!(result.confidence, 0.9);
    }

    #[test]
    fn test_synthesis_result_creation() {
        let audio = vec![1, 2, 3];
        let result = SynthesisResult::new(audio, AudioFormat::Pcm16, 22050, 100);
        assert_eq!(result.audio_data.len(), 3);
        assert_eq!(result.format, AudioFormat::Pcm16);
    }

    #[test]
    fn test_whisper_gguf_decoder() {
        let decoder = WhisperGgufDecoder::new(VoiceModel::WhisperTiny, true);
        let audio = vec![0u8; 16000];
        // Empty input and missing model both fail honestly.
        assert!(decoder.transcribe_pcm16(&[]).is_err());
        let err = decoder.transcribe_pcm16(&audio).unwrap_err();
        assert!(err.contains("no whisper model"));

        let decoder = decoder.with_model_path("/nonexistent/model.gguf");
        assert!(decoder.transcribe_pcm16(&audio).is_err());
    }
}

/// Parse a PCM WAV buffer for its sample rate and playback duration.
/// Returns `(sample_rate, duration_ms)`; `None` fields when the header
/// is malformed.
fn wav_rate_and_duration(wav: &[u8]) -> (Option<u32>, Option<u32>) {
    if wav.len() < 44 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return (None, None);
    }
    let mut pos = 12usize;
    let mut sample_rate = 0u32;
    let mut byte_rate = 0u32;
    let mut data_size = 0u32;
    while pos + 8 <= wav.len() {
        let id = &wav[pos..pos + 4];
        let size = u32::from_le_bytes([wav[pos + 4], wav[pos + 5], wav[pos + 6], wav[pos + 7]])
            as usize;
        let body = pos + 8;
        if body + size > wav.len() {
            break;
        }
        match id {
            b"fmt " if size >= 12 => {
                sample_rate = u32::from_le_bytes([
                    wav[body + 4],
                    wav[body + 5],
                    wav[body + 6],
                    wav[body + 7],
                ]);
                byte_rate = u32::from_le_bytes([
                    wav[body + 8],
                    wav[body + 9],
                    wav[body + 10],
                    wav[body + 11],
                ]);
            }
            b"data" => data_size = size as u32,
            _ => {}
        }
        pos = body + size + (size & 1); // chunks are word-aligned
    }
    let duration = if byte_rate > 0 {
        Some((data_size as u64 * 1000 / byte_rate as u64) as u32)
    } else {
        None
    };
    (
        if sample_rate > 0 {
            Some(sample_rate)
        } else {
            None
        },
        duration,
    )
}

/// Quantized Whisper GGUF STT Decoder for local speech-to-text input commands
pub struct WhisperGgufDecoder {
    pub model: VoiceModel,
    pub is_4bit_quantized: bool,
    /// whisper.cpp GGUF model path; required for real transcription.
    pub gguf_path: Option<String>,
}

impl WhisperGgufDecoder {
    pub fn new(model: VoiceModel, is_4bit_quantized: bool) -> Self {
        Self {
            model,
            is_4bit_quantized,
            gguf_path: None,
        }
    }

    /// Attach the GGUF model file used for transcription.
    pub fn with_model_path(mut self, path: &str) -> Self {
        self.gguf_path = Some(path.to_string());
        self
    }

    /// Transcribe PCM16 audio (16 kHz mono) via a local whisper.cpp CLI.
    /// Returns `Err` when no model is configured or the backend fails.
    pub fn transcribe_pcm16(&self, audio_data: &[u8]) -> Result<String, String> {
        if audio_data.is_empty() {
            return Err("Empty audio buffer".to_string());
        }
        let model = self
            .gguf_path
            .as_deref()
            .ok_or_else(|| "no whisper model configured (use with_model_path)".to_string())?;
        if !Path::new(model).exists() {
            return Err(format!("whisper model not found: {model}"));
        }
        let cli = crate::ai::local_llm::find_binary(&["whisper-cli", "whisper-cpp", "main"])
            .ok_or_else(|| {
                "whisper.cpp CLI not found on PATH (install whisper.cpp to enable voice input)"
                    .to_string()
            })?;
        // PCM16 bytes → f32 samples for the WAV encoder.
        let pcm: Vec<f32> = audio_data
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / i16::MAX as f32)
            .collect();
        let wav = std::env::temp_dir().join(format!(
            "sigmaos-whisper-dec-{}.wav",
            std::process::id()
        ));
        crate::ai::local_llm::write_wav(&pcm, 16000, &wav)?;
        let out = Command::new(cli)
            .arg("-m")
            .arg(model)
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
        Ok(text)
    }
}
