// SPDX-License-Identifier: GPL-2.0-or-later
// SigmaOS - DeepSeek Coder GGUF model metadata parser + code review
// Principles: LOCAL FIRST, USER FREEDOM, MODULARITY, INFORMATION HIDING
//
// This module parses real GGUF model files (header + metadata key/value
// pairs + tensor infos) so callers can inspect quantization, context
// length, and geometry before handing the file to an inference backend.
// Actual token generation requires an inference backend (e.g. llama.cpp);
// `synthesize_code`/`fill_in_middle` report `InferenceUnavailable` until
// one is wired in rather than fabricating output.
use alloc::{string::String, vec::Vec};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum QuantLevel {
    F32,
    F16,
    Q8_0,
    Q6_K,
    Q5_K_M,
    Q4_K_M,
    Q4_0,
    Q3_K_M,
    Q2_K,
    Unknown,
}
impl QuantLevel {
    pub fn bits(&self) -> f32 {
        match self {
            Self::F32 => 32.0,
            Self::F16 => 16.0,
            Self::Q8_0 => 8.0,
            Self::Q6_K => 6.56,
            Self::Q5_K_M => 5.68,
            Self::Q4_K_M => 4.85,
            Self::Q4_0 => 4.0,
            Self::Q3_K_M => 3.35,
            Self::Q2_K => 2.63,
            Self::Unknown => 0.0,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::F32 => "F32",
            Self::F16 => "F16",
            Self::Q8_0 => "Q8_0",
            Self::Q6_K => "Q6_K",
            Self::Q5_K_M => "Q5_K_M",
            Self::Q4_K_M => "Q4_K_M",
            Self::Q4_0 => "Q4_0",
            Self::Q3_K_M => "Q3_K_M",
            Self::Q2_K => "Q2_K",
            Self::Unknown => "unknown",
        }
    }
}

/// Errors produced while parsing a GGUF file or requesting inference.
#[derive(Debug, Clone, PartialEq)]
pub enum GgufError {
    /// Buffer is too short to contain a GGUF header.
    Truncated,
    /// Magic bytes are not `GGUF`.
    BadMagic,
    /// GGUF version newer than this parser supports (v3).
    UnsupportedVersion(u32),
    /// A metadata value or tensor info could not be decoded.
    Malformed(String),
    /// Inference was requested but no backend is attached.
    InferenceUnavailable,
}

impl core::fmt::Display for GgufError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Truncated => write!(f, "gguf: file truncated"),
            Self::BadMagic => write!(f, "gguf: bad magic (expected GGUF)"),
            Self::UnsupportedVersion(v) => write!(f, "gguf: unsupported version {v}"),
            Self::Malformed(m) => write!(f, "gguf: malformed data: {m}"),
            Self::InferenceUnavailable => {
                write!(
                    f,
                    "inference backend not available (attach llama.cpp or similar)"
                )
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct GgufMetadata {
    pub model_name: String,
    pub arch: String,
    pub context_length: u32,
    pub embedding_dim: u32,
    pub num_layers: u32,
    pub num_heads: u32,
    pub quantization: QuantLevel,
    pub size_gb: f32,
    /// Number of tensors declared in the file.
    pub tensor_count: u64,
    /// Number of metadata key/value pairs.
    pub metadata_count: u64,
}
#[derive(Debug, Clone)]
pub struct InferenceConfig {
    pub max_tokens: u32,
    pub temperature: f32,
    pub top_p: f32,
    pub top_k: u32,
    pub repeat_penalty: f32,
    pub npu_offload: bool,
    pub seed: u64,
}
impl Default for InferenceConfig {
    fn default() -> Self {
        Self {
            max_tokens: 2048,
            temperature: 0.1,
            top_p: 0.95,
            top_k: 40,
            repeat_penalty: 1.1,
            npu_offload: false,
            seed: 42,
        }
    }
}
#[derive(Debug, Clone)]
pub struct CodeSynthesisRequest {
    pub prompt: String,
    pub language: String,
    pub fim_prefix: Option<String>,
    pub fim_suffix: Option<String>,
    pub max_tokens: u32,
}
impl CodeSynthesisRequest {
    pub fn new(prompt: &str, lang: &str) -> Self {
        Self {
            prompt: prompt.into(),
            language: lang.into(),
            fim_prefix: Option::None,
            fim_suffix: Option::None,
            max_tokens: 1024,
        }
    }
    pub fn with_fim(prefix: &str, suffix: &str) -> Self {
        Self {
            prompt: String::new(),
            language: String::new(),
            fim_prefix: Some(prefix.into()),
            fim_suffix: Some(suffix.into()),
            max_tokens: 512,
        }
    }
}
#[derive(Debug, Clone, PartialEq)]
pub enum IssueSeverity {
    Error,
    Warning,
    Info,
    Style,
}
#[derive(Debug, Clone)]
pub struct CodeIssue {
    pub line: u32,
    pub col: u32,
    pub severity: IssueSeverity,
    pub description: String,
    pub suggestion: Option<String>,
}
#[derive(Debug, Clone)]
pub struct CodeReviewResult {
    pub issues: Vec<CodeIssue>,
    pub suggestions: Vec<String>,
    pub score: u8,
    pub summary: String,
}

// ---------------------------------------------------------------------------
// GGUF parsing (spec: ggml GGUFv3 — https://github.com/ggerganov/ggml/blob/master/docs/gguf.md)
// ---------------------------------------------------------------------------

const GGUF_MAGIC: &[u8; 4] = b"GGUF";
const GGUF_VERSION_MAX: u32 = 3;

// GGUF value types
const GT_U8: u32 = 0;
const GT_I8: u32 = 1;
const GT_U16: u32 = 2;
const GT_I16: u32 = 3;
const GT_U32: u32 = 4;
const GT_I32: u32 = 5;
const GT_F32: u32 = 6;
const GT_BOOL: u32 = 7;
const GT_STRING: u32 = 8;
const GT_ARRAY: u32 = 9;
const GT_U64: u32 = 10;
const GT_I64: u32 = 11;
const GT_F64: u32 = 12;

/// ggml tensor type ids (subset relevant to quantization reporting).
const GML_F32: u32 = 0;
const GML_F16: u32 = 1;
const GML_Q4_0: u32 = 2;
const GML_Q4_1: u32 = 3;
const GML_Q5_0: u32 = 6;
const GML_Q5_1: u32 = 7;
const GML_Q8_0: u32 = 8;
const GML_Q2_K: u32 = 10;
const GML_Q3_K: u32 = 11;
const GML_Q4_K: u32 = 12;
const GML_Q5_K: u32 = 13;
const GML_Q6_K: u32 = 14;
const GML_Q8_K: u32 = 15;

fn ggml_type_to_quant(t: u32) -> QuantLevel {
    match t {
        GML_F32 => QuantLevel::F32,
        GML_F16 => QuantLevel::F16,
        GML_Q8_0 | GML_Q8_K => QuantLevel::Q8_0,
        GML_Q6_K => QuantLevel::Q6_K,
        GML_Q5_K | GML_Q5_0 | GML_Q5_1 => QuantLevel::Q5_K_M,
        GML_Q4_K | GML_Q4_0 | GML_Q4_1 => QuantLevel::Q4_K_M,
        GML_Q3_K => QuantLevel::Q3_K_M,
        GML_Q2_K => QuantLevel::Q2_K,
        _ => QuantLevel::Unknown,
    }
}

struct Cursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], GgufError> {
        if self.pos + n > self.buf.len() {
            return Err(GgufError::Truncated);
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, GgufError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, GgufError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, GgufError> {
        let len = self.u64()? as usize;
        if len > self.buf.len() {
            return Err(GgufError::Truncated);
        }
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec())
            .map_err(|_| GgufError::Malformed(String::from("non-utf8 string value")))
    }
    /// Skip one value of `vtype`. Arrays recurse into their element type.
    fn skip_value(&mut self, vtype: u32) -> Result<(), GgufError> {
        match vtype {
            GT_U8 | GT_I8 | GT_BOOL => {
                self.take(1)?;
            }
            GT_U16 | GT_I16 => {
                self.take(2)?;
            }
            GT_U32 | GT_I32 | GT_F32 => {
                self.take(4)?;
            }
            GT_U64 | GT_I64 | GT_F64 => {
                self.take(8)?;
            }
            GT_STRING => {
                let _ = self.string()?;
            }
            GT_ARRAY => {
                let elem = self.u32()?;
                let count = self.u64()?;
                for _ in 0..count {
                    self.skip_value(elem)?;
                }
            }
            other => {
                return Err(GgufError::Malformed(alloc::format!(
                    "unknown gguf value type {other}"
                )))
            }
        }
        Ok(())
    }
}

/// Parse a GGUF file image and return model metadata.
///
/// Reads the header, all metadata key/value pairs, and tensor infos.
/// Quantization is reported from the most common tensor type.
pub fn parse_gguf(buf: &[u8]) -> Result<GgufMetadata, GgufError> {
    let mut c = Cursor::new(buf);
    if c.take(4)? != GGUF_MAGIC {
        return Err(GgufError::BadMagic);
    }
    let version = c.u32()?;
    if version > GGUF_VERSION_MAX {
        return Err(GgufError::UnsupportedVersion(version));
    }
    let tensor_count = c.u64()?;
    let metadata_count = c.u64()?;

    let mut arch = String::new();
    let mut model_name = String::new();
    let mut context_length = 0u32;
    let mut embedding_dim = 0u32;
    let mut num_layers = 0u32;
    let mut num_heads = 0u32;

    for _ in 0..metadata_count {
        let key = c.string()?;
        let vtype = c.u32()?;
        match (key.as_str(), vtype) {
            ("general.architecture", GT_STRING) => arch = c.string()?,
            ("general.name", GT_STRING) => model_name = c.string()?,
            (k, GT_U32 | GT_I32) if k.ends_with("context_length") => {
                context_length = c.u32()?;
            }
            (k, GT_U32 | GT_I32) if k.ends_with("embedding_length") => {
                embedding_dim = c.u32()?;
            }
            (k, GT_U32 | GT_I32) if k.ends_with("block_count") => {
                num_layers = c.u32()?;
            }
            (k, GT_U32 | GT_I32) if k.ends_with("head_count") => {
                num_heads = c.u32()?;
            }
            _ => c.skip_value(vtype)?,
        }
    }

    // Tensor infos: name(string), n_dims(u32), dims[n_dims](u64),
    // type(u32), offset(u64). Quantization = most common tensor type.
    let mut type_hist: [u64; 32] = [0; 32];
    for _ in 0..tensor_count {
        let _name = c.string()?;
        let n_dims = c.u32()? as usize;
        if n_dims > 8 {
            return Err(GgufError::Malformed(String::from("tensor n_dims > 8")));
        }
        for _ in 0..n_dims {
            let _ = c.u64()?;
        }
        let ttype = c.u32()?;
        let _offset = c.u64()?;
        if (ttype as usize) < type_hist.len() {
            type_hist[ttype as usize] += 1;
        }
    }
    let dominant = type_hist
        .iter()
        .enumerate()
        .max_by_key(|(_, n)| *n)
        .map(|(t, _)| t as u32)
        .unwrap_or(GML_F32);

    if model_name.is_empty() {
        model_name = String::from("unknown");
    }
    Ok(GgufMetadata {
        model_name,
        arch,
        context_length,
        embedding_dim,
        num_layers,
        num_heads,
        quantization: ggml_type_to_quant(dominant),
        size_gb: buf.len() as f32 / 1024.0 / 1024.0 / 1024.0,
        tensor_count,
        metadata_count,
    })
}

pub struct DeepSeekCoder {
    pub metadata: Option<GgufMetadata>,
    pub config: InferenceConfig,
    /// Whether a real inference backend is attached. Parsing a GGUF file
    /// populates metadata; generation still needs a backend.
    pub backend_ready: bool,
}

impl DeepSeekCoder {
    pub fn new(config: InferenceConfig) -> Self {
        Self {
            metadata: Option::None,
            config,
            backend_ready: false,
        }
    }

    /// Parse a GGUF model image and store its metadata.
    /// Does not load weights — attach an inference backend separately.
    pub fn load_model(&mut self, gguf_bytes: &[u8]) -> Result<&GgufMetadata, GgufError> {
        let meta = parse_gguf(gguf_bytes)?;
        self.metadata = Some(meta);
        Ok(self.metadata.as_ref().unwrap())
    }

    /// Inspect model metadata without keeping it loaded.
    pub fn inspect(bytes: &[u8]) -> Result<GgufMetadata, GgufError> {
        parse_gguf(bytes)
    }

    /// Generate code. Requires `backend_ready` — set by an attached
    /// inference backend (llama.cpp/llama-cpp-2 style bindings).
    pub fn synthesize_code(&self, _req: &CodeSynthesisRequest) -> Result<String, GgufError> {
        if self.metadata.is_none() {
            return Err(GgufError::InferenceUnavailable);
        }
        if !self.backend_ready {
            return Err(GgufError::InferenceUnavailable);
        }
        // No backend binding is attached yet — fail honestly rather
        // than panicking if a caller marks backend_ready prematurely.
        Err(GgufError::InferenceUnavailable)
    }

    /// Fill-in-the-middle completion. Same backend requirement as
    /// `synthesize_code`.
    pub fn fill_in_middle(&self, _prefix: &str, _suffix: &str) -> Result<String, GgufError> {
        if self.metadata.is_none() || !self.backend_ready {
            return Err(GgufError::InferenceUnavailable);
        }
        Err(GgufError::InferenceUnavailable)
    }

    /// Heuristic code review — real lint rules, no model required.
    pub fn review_code(&self, code: &str, _lang: &str) -> CodeReviewResult {
        let mut issues = Vec::new();
        let mut score = 100u8;
        for (line_no, line) in code.lines().enumerate() {
            if line.contains("unwrap()") {
                issues.push(CodeIssue {
                    line: line_no as u32 + 1,
                    col: line.find("unwrap()").unwrap_or(0) as u32,
                    severity: IssueSeverity::Warning,
                    description: String::from("avoid unwrap(), use ? or match"),
                    suggestion: Some(String::from("use .unwrap_or_else() or the ? operator")),
                });
                score = score.saturating_sub(5);
            }
            if line.contains("TODO") || line.contains("FIXME") {
                issues.push(CodeIssue {
                    line: line_no as u32 + 1,
                    col: 0,
                    severity: IssueSeverity::Info,
                    description: String::from("unresolved TODO/FIXME"),
                    suggestion: Option::None,
                });
            }
            if line.contains("dbg!") || line.contains("println!") || line.contains("eprintln!") {
                issues.push(CodeIssue {
                    line: line_no as u32 + 1,
                    col: 0,
                    severity: IssueSeverity::Style,
                    description: String::from("debug output macro left in code"),
                    suggestion: Some(String::from("remove or gate behind a debug feature")),
                });
                score = score.saturating_sub(2);
            }
        }
        let suggestions = if issues.is_empty() {
            alloc::vec![String::from("Code looks good!")]
        } else {
            alloc::vec![String::from("Address warnings before shipping")]
        };
        CodeReviewResult {
            issues,
            suggestions,
            score,
            summary: alloc::format!("Score: {}/100", score),
        }
    }

    pub fn offload_to_npu(&mut self) {
        self.config.npu_offload = true;
    }
    pub fn context_window(&self) -> u32 {
        self.metadata
            .as_ref()
            .map(|m| m.context_length)
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal valid GGUFv3 image with the given metadata and
    /// tensor-type histogram.
    fn gguf_fixture() -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"GGUF");
        b.extend_from_slice(&3u32.to_le_bytes()); // version
        b.extend_from_slice(&2u64.to_le_bytes()); // tensor_count
        b.extend_from_slice(&6u64.to_le_bytes()); // metadata_count

        kv_str(&mut b, "general.architecture", "llama");
        kv_str(&mut b, "general.name", "test-model");
        kv_u32(&mut b, "llama.context_length", 4096);
        kv_u32(&mut b, "llama.embedding_length", 4096);
        kv_u32(&mut b, "llama.block_count", 32);
        kv_u32(&mut b, "llama.head_count", 32);

        // two tensors: both Q4_K (type 12)
        for name in ["blk.0.attn_w", "blk.1.attn_w"] {
            b.extend_from_slice(&(name.len() as u64).to_le_bytes());
            b.extend_from_slice(name.as_bytes());
            b.extend_from_slice(&2u32.to_le_bytes()); // n_dims
            b.extend_from_slice(&4096u64.to_le_bytes());
            b.extend_from_slice(&4096u64.to_le_bytes());
            b.extend_from_slice(&12u32.to_le_bytes()); // Q4_K
            b.extend_from_slice(&0u64.to_le_bytes()); // offset
        }
        b
    }

    fn kv_u32(b: &mut Vec<u8>, key: &str, v: u32) {
        b.extend_from_slice(&(key.len() as u64).to_le_bytes());
        b.extend_from_slice(key.as_bytes());
        b.extend_from_slice(&GT_U32.to_le_bytes());
        b.extend_from_slice(&v.to_le_bytes());
    }
    fn kv_str(b: &mut Vec<u8>, key: &str, v: &str) {
        b.extend_from_slice(&(key.len() as u64).to_le_bytes());
        b.extend_from_slice(key.as_bytes());
        b.extend_from_slice(&GT_STRING.to_le_bytes());
        b.extend_from_slice(&(v.len() as u64).to_le_bytes());
        b.extend_from_slice(v.as_bytes());
    }

    #[test]
    fn test_parse_gguf_metadata() {
        let meta = parse_gguf(&gguf_fixture()).unwrap();
        assert_eq!(meta.arch, "llama");
        assert_eq!(meta.model_name, "test-model");
        assert_eq!(meta.context_length, 4096);
        assert_eq!(meta.embedding_dim, 4096);
        assert_eq!(meta.num_layers, 32);
        assert_eq!(meta.num_heads, 32);
        assert_eq!(meta.tensor_count, 2);
        assert_eq!(meta.metadata_count, 6);
        assert_eq!(meta.quantization, QuantLevel::Q4_K_M);
        assert!(meta.size_gb > 0.0);
    }

    #[test]
    fn test_bad_magic() {
        assert!(matches!(parse_gguf(b"NOPE"), Err(GgufError::BadMagic)));
    }

    #[test]
    fn test_truncated() {
        assert!(matches!(parse_gguf(b"GG"), Err(GgufError::Truncated)));
    }

    #[test]
    fn test_synthesize_requires_backend() {
        let mut ds = DeepSeekCoder::new(InferenceConfig::default());
        ds.load_model(&gguf_fixture()).unwrap();
        let r = ds.synthesize_code(&CodeSynthesisRequest::new("fn main()", "rust"));
        assert_eq!(r, Err(GgufError::InferenceUnavailable));
    }

    #[test]
    fn test_fill_in_middle_requires_backend() {
        let mut ds = DeepSeekCoder::new(InferenceConfig::default());
        ds.load_model(&gguf_fixture()).unwrap();
        let r = ds.fill_in_middle("fn main() {", "}");
        assert_eq!(r, Err(GgufError::InferenceUnavailable));
    }

    #[test]
    fn test_review_detects_unwrap() {
        let ds = DeepSeekCoder::new(InferenceConfig::default());
        let code = "let x = something.unwrap();
let y = 42;";
        let r = ds.review_code(code, "rust");
        assert!(!r.issues.is_empty());
        assert_eq!(r.issues[0].severity, IssueSeverity::Warning);
    }

    #[test]
    fn test_quant_bits() {
        assert_eq!(QuantLevel::F32.bits(), 32.0);
        assert!(QuantLevel::Q4_K_M.bits() < 5.0);
    }
}
