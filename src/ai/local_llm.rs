use std::format;
// SigmaOS Local LLM & Whisper Speech-to-Text Integration
// Native wrapper interfacing with llama.cpp and OpenAI Whisper GGUF models
// for natural language CLI commands, offline desktop AI assistance, and voice input.
//
// Both wrappers shell out to the real upstream CLIs when installed
// (`llama-cli` for generation, `whisper-cli` for transcription) and
// return explicit errors when the backend or model file is missing —
// no fabricated responses.

use std::path::Path;
use std::process::Command;
use std::string::{String, ToString};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(non_camel_case_types)]
pub enum QuantizationType {
    Q4KM,
    Q4_K_M,
    Q8_0,
    F16,
}

/// Locate the first available binary from `names` on PATH.
pub(crate) fn find_binary(names: &[&str]) -> Option<String> {
    names
        .iter()
        .find(|n| Command::new(n).arg("--version").output().is_ok())
        .map(|s| s.to_string())
}

pub struct LocalLlmWrapper {
    pub model_path: String,
    pub quant_type: QuantizationType,
    pub context_size: usize,
}

impl LocalLlmWrapper {
    pub fn new(model_path: &str, quant_type: QuantizationType) -> Self {
        Self {
            model_path: model_path.to_string(),
            quant_type,
            context_size: 4096,
        }
    }

    /// Generate a completion by invoking a local llama.cpp CLI
    /// (`llama-cli` / `llama-completion` / `llama-simple`).
    ///
    /// Returns `Err` when no backend is installed or the model file
    /// does not exist — callers must handle the failure honestly.
    pub fn generate_response(&self, prompt: &str) -> Result<String, String> {
        if !Path::new(&self.model_path).exists() {
            return Err(format!(
                "model file not found: {}",
                self.model_path
            ));
        }
        let cli = find_binary(&["llama-cli", "llama-completion", "llama-simple"])
            .ok_or_else(|| {
                "llama.cpp CLI not found on PATH (install llama.cpp to enable local inference)"
                    .to_string()
            })?;
        let out = Command::new(cli)
            .arg("-m")
            .arg(&self.model_path)
            .arg("-p")
            .arg(prompt)
            .arg("-n")
            .arg("256")
            .arg("--no-display-prompt")
            .output()
            .map_err(|e| format!("failed to spawn llama.cpp CLI: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "llama.cpp exited {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if text.is_empty() {
            return Err("llama.cpp returned empty completion".to_string());
        }
        Ok(text)
    }
}

pub struct WhisperSpeechToText {
    pub gguf_path: String,
    pub sample_rate_hz: u32,
}

/// Encode mono f32 PCM samples as a 16-bit WAV file in `dir`.
pub(crate) fn write_wav(pcm: &[f32], sample_rate: u32, path: &std::path::Path) -> Result<(), String> {
    use std::io::Write;
    let data_len = (pcm.len() * 2) as u32;
    let mut w = std::io::BufWriter::new(
        std::fs::File::create(path).map_err(|e| format!("create wav: {e}"))?,
    );
    w.write_all(b"RIFF").map_err(|e| e.to_string())?;
    w.write_all(&(36 + data_len).to_le_bytes())
        .map_err(|e| e.to_string())?;
    w.write_all(b"WAVEfmt ").map_err(|e| e.to_string())?;
    w.write_all(&16u32.to_le_bytes()).map_err(|e| e.to_string())?;
    w.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?; // PCM
    w.write_all(&1u16.to_le_bytes()).map_err(|e| e.to_string())?; // mono
    w.write_all(&sample_rate.to_le_bytes())
        .map_err(|e| e.to_string())?;
    w.write_all(&(sample_rate * 2).to_le_bytes())
        .map_err(|e| e.to_string())?; // byte rate
    w.write_all(&2u16.to_le_bytes()).map_err(|e| e.to_string())?; // block align
    w.write_all(&16u16.to_le_bytes()).map_err(|e| e.to_string())?; // bits
    w.write_all(b"data").map_err(|e| e.to_string())?;
    w.write_all(&data_len.to_le_bytes())
        .map_err(|e| e.to_string())?;
    for &s in pcm {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        w.write_all(&v.to_le_bytes()).map_err(|e| e.to_string())?;
    }
    w.flush().map_err(|e| e.to_string())
}

impl WhisperSpeechToText {
    pub fn new(gguf_path: &str) -> Self {
        Self {
            gguf_path: gguf_path.to_string(),
            sample_rate_hz: 16000,
        }
    }

    /// Transcribe raw PCM audio samples into text by invoking a local
    /// whisper.cpp CLI (`whisper-cli`, older `main`) on a temporary WAV.
    pub fn transcribe_audio_pcm(
        &self,
        audio_pcm: &[f32],
    ) -> Result<String, String> {
        if audio_pcm.is_empty() {
            return Err("Empty audio buffer".to_string());
        }
        if !Path::new(&self.gguf_path).exists() {
            return Err(format!("model file not found: {}", self.gguf_path));
        }
        let cli = find_binary(&["whisper-cli", "whisper-cpp", "main"])
            .ok_or_else(|| {
                "whisper.cpp CLI not found on PATH (install whisper.cpp to enable voice input)"
                    .to_string()
            })?;
        let wav = std::env::temp_dir().join(format!(
            "sigmaos-whisper-{}.wav",
            std::process::id()
        ));
        write_wav(audio_pcm, self.sample_rate_hz, &wav)?;
        let result = Command::new(cli)
            .arg("-m")
            .arg(&self.gguf_path)
            .arg("-f")
            .arg(&wav)
            .arg("-nt") // no timestamps
            .output()
            .map_err(|e| format!("failed to spawn whisper.cpp CLI: {e}"));
        let _ = std::fs::remove_file(&wav);
        let out = result?;
        if !out.status.success() {
            return Err(format!(
                "whisper.cpp exited {}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if text.is_empty() {
            return Err("whisper.cpp returned empty transcription".to_string());
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_missing_model_errors() {
        let llm = LocalLlmWrapper::new("/nonexistent/model.gguf", QuantizationType::Q4KM);
        let err = llm.generate_response("hello").unwrap_err();
        assert!(err.contains("model file not found"));

        let whisper = WhisperSpeechToText::new("/nonexistent/whisper.gguf");
        let audio = vec![0.1f32; 1600];
        let err = whisper.transcribe_audio_pcm(&audio).unwrap_err();
        assert!(err.contains("model file not found"));
    }

    #[test]
    fn test_empty_audio_rejected() {
        let whisper = WhisperSpeechToText::new("/tmp/any.gguf");
        assert!(whisper.transcribe_audio_pcm(&[]).is_err());
    }

    #[test]
    fn test_wav_header_written() {
        let dir = std::env::temp_dir();
        let path = dir.join("sigmaos-test-write.wav");
        write_wav(&[0.0f32; 160], 16000, &path).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 16000);
        let _ = std::fs::remove_file(&path);
    }
}
