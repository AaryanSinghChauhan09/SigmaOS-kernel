#![allow(clippy::new_without_default)]
// localization.rs

use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum TextDirection {
    LTR,
    RTL,
    Auto,
}

pub struct LocaleManager {
    pub current_locale: String,
    pub fallback_chain: Vec<String>,
}

impl LocaleManager {
    pub fn new(locale: &str) -> Self {
        Self {
            current_locale: locale.to_string(),
            fallback_chain: vec!["en_US".to_string(), "en".to_string()],
        }
    }
}

pub struct TranslationCatalog {
    messages: HashMap<String, String>,
}

impl TranslationCatalog {
    pub fn new() -> Self {
        Self {
            messages: HashMap::new(),
        }
    }
    pub fn add_message(&mut self, key: &str, value: &str) {
        self.messages.insert(key.to_string(), value.to_string());
    }
    pub fn get_message(&self, key: &str) -> Option<&String> {
        self.messages.get(key)
    }
}

pub struct InputMethodFramework {
    pub active_engine: String,
}
impl InputMethodFramework {
    pub fn new() -> Self {
        Self {
            active_engine: "ibus".to_string(),
        }
    }
    pub fn switch_engine(&mut self, engine: &str) {
        self.active_engine = engine.to_string();
    }
}

pub struct DateTimeFormatter {
    pub locale: String,
}
impl DateTimeFormatter {
    /// Format a Unix-epoch timestamp as `YYYY-MM-DD HH:MM:SS UTC`
    /// using the proleptic Gregorian calendar (no external deps).
    pub fn format(&self, timestamp: i64) -> String {
        let secs = timestamp.rem_euclid(86_400);
        let days = timestamp.div_euclid(86_400);
        let (hh, mm, ss) = (secs / 3600, secs % 3600 / 60, secs % 60);
        // days since 1970-01-01 -> civil (y, m, d), Hinnant's algorithm
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        format!("{y:04}-{m:02}-{d:02} {hh:02}:{mm:02}:{ss:02} UTC")
    }
}

pub struct NumberFormatter {
    pub locale: String,
}
impl NumberFormatter {
    pub fn format(&self, number: f64) -> String {
        format!("{:.2}", number)
    }
}

pub struct KeyboardLayoutManager {
    pub layouts: Vec<String>,
    pub current_index: usize,
}
impl KeyboardLayoutManager {
    pub fn new() -> Self {
        Self {
            layouts: vec!["us".to_string()],
            current_index: 0,
        }
    }
    pub fn add_layout(&mut self, layout: &str) {
        self.layouts.push(layout.to_string());
    }
    pub fn switch_next(&mut self) {
        if !self.layouts.is_empty() {
            self.current_index = (self.current_index + 1) % self.layouts.len();
        }
    }
}

pub struct SpellChecker {
    pub language: String,
}
impl SpellChecker {
    /// Check `word` against the system dictionary: `/usr/share/dict/words`
    /// (or `$SIGMAOS_DICT`) first, then `hunspell -l` as a fallback.
    /// Returns false when no dictionary backend is available.
    pub fn check(&self, word: &str) -> bool {
        if word.is_empty() || !word.chars().all(|c| c.is_alphabetic()) {
            return false;
        }
        if self.check_dict_file(word) {
            return true;
        }
        self.hunspell_check(word).unwrap_or(false)
    }

    fn dict_path(&self) -> Option<std::path::PathBuf> {
        if let Some(p) = std::env::var_os("SIGMAOS_DICT") {
            return Some(std::path::PathBuf::from(p));
        }
        let lang = self.language.split(['_', '-']).next().unwrap_or("en");
        for cand in [
            format!("/usr/share/dict/{lang}"),
            format!("/usr/share/dict/words-{lang}"),
            "/usr/share/dict/words".to_string(),
        ] {
            let p = std::path::PathBuf::from(cand);
            if p.is_file() {
                return Some(p);
            }
        }
        None
    }

    fn check_dict_file(&self, word: &str) -> bool {
        static CACHE: std::sync::OnceLock<
            std::sync::Mutex<Option<std::collections::HashSet<String>>>,
        > = std::sync::OnceLock::new();
        let cache = CACHE.get_or_init(|| std::sync::Mutex::new(None));
        let mut guard = cache.lock().unwrap();
        if guard.is_none() {
            *guard = self.dict_path().and_then(|p| {
                std::fs::read_to_string(p).ok().map(|data| {
                    data.lines()
                        .map(|l| l.split_whitespace().next().unwrap_or("").to_lowercase())
                        .filter(|w| !w.is_empty())
                        .collect()
                })
            });
        }
        guard
            .as_ref()
            .is_some_and(|set| set.contains(&word.to_lowercase()))
    }

    /// Some(true) = hunspell reports the word correct,
    /// Some(false) = misspelled, None = hunspell unavailable/failed.
    fn hunspell_check(&self, word: &str) -> Option<bool> {
        let lang = self.language.split(['_', '-']).next().unwrap_or("en");
        let out = std::process::Command::new("hunspell")
            .args(["-l", "-d", lang])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .and_then(|mut c| {
                use std::io::Write;
                if let Some(mut stdin) = c.stdin.take() {
                    let _ = writeln!(stdin, "{word}");
                }
                c.wait_with_output()
            });
        match out {
            Ok(o) if o.status.success() => {
                // `hunspell -l` echoes only misspelled words
                let misspelled = String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .any(|l| l.split_whitespace().next() == Some(word));
                Some(!misspelled)
            }
            _ => None,
        }
    }
}

pub struct FontFallbackResolver;
impl FontFallbackResolver {
    pub fn resolve(&self, script: &str) -> String {
        match script {
            "CJK" => "Noto Sans CJK".to_string(),
            "Arabic" => "Noto Naskh Arabic".to_string(),
            _ => "Noto Sans".to_string(),
        }
    }
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_locale_manager() {
        let lm = LocaleManager::new("fr_FR");
        assert_eq!(lm.current_locale, "fr_FR");
        assert_eq!(lm.fallback_chain[0], "en_US");
    }

    #[test]
    fn test_translation_catalog() {
        let mut catalog = TranslationCatalog::new();
        catalog.add_message("hello", "bonjour");
        assert_eq!(catalog.get_message("hello"), Some(&"bonjour".to_string()));
    }

    #[test]
    fn test_imf() {
        let mut imf = InputMethodFramework::new();
        assert_eq!(imf.active_engine, "ibus");
        imf.switch_engine("fcitx");
        assert_eq!(imf.active_engine, "fcitx");
    }

    #[test]
    fn test_keyboard_manager() {
        let mut km = KeyboardLayoutManager::new();
        km.add_layout("fr");
        km.switch_next();
        assert_eq!(km.layouts[km.current_index], "fr");
    }

    #[test]
    fn test_spell_checker() {
        let sc = SpellChecker {
            language: "en".to_string(),
        };
        // Non-alphabetic and empty input is always rejected.
        assert!(!sc.check(""));
        assert!(!sc.check("hello123"));
        // Dictionary-backed assertions only run when a backend exists.
        if std::path::Path::new("/usr/share/dict/words").is_file()
            || std::process::Command::new("hunspell")
                .arg("--version")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        {
            assert!(sc.check("the"));
            assert!(!sc.check("teh"));
        }
    }

    #[test]
    fn test_datetime_formatter() {
        let fmt = DateTimeFormatter {
            locale: "en_US".to_string(),
        };
        assert_eq!(fmt.format(0), "1970-01-01 00:00:00 UTC");
        assert_eq!(fmt.format(1_700_000_000), "2023-11-14 22:13:20 UTC");
        assert_eq!(fmt.format(-1), "1969-12-31 23:59:59 UTC");
    }

    #[test]
    fn test_font_fallback() {
        let resolver = FontFallbackResolver;
        assert_eq!(resolver.resolve("CJK"), "Noto Sans CJK");
        assert_eq!(resolver.resolve("Latin"), "Noto Sans");
    }
}
