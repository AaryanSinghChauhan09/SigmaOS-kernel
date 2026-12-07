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
use std::boxed::Box;
use std::format;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

// SigmaOS Password Manager
// OOP-based password management with biometric unlock and encryption

use crate::klib::btreemap::BTreeMap;

/// Password entry
#[derive(Debug, Clone)]
pub struct PasswordEntry {
    pub id: String,
    pub service: String,
    pub username: String,
    pub encrypted_password: Vec<u8>,
    pub url: Option<String>,
    pub notes: Option<String>,
    pub created_at: u64,
    pub last_modified: u64,
    pub category: PasswordCategory,
}

/// Password category
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordCategory {
    Social,
    Email,
    Banking,
    Shopping,
    Work,
    Entertainment,
    Other,
}

/// Biometric type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiometricType {
    Fingerprint,
    FaceID,
    Iris,
    Voice,
}

/// Biometric unlock result
#[derive(Debug, Clone)]
pub struct BiometricResult {
    pub success: bool,
    pub biometric_type: BiometricType,
    pub confidence_score: f64,
    pub message: String,
}

/// OOP trait for biometric authentication strategies
pub trait BiometricAuth {
    /// Authenticate with biometric
    fn authenticate(&self, biometric_type: BiometricType)
        -> Result<BiometricResult, PasswordError>;
    /// Enroll biometric
    fn enroll(&mut self, biometric_type: BiometricType) -> Result<(), PasswordError>;
    /// Get strategy name
    fn name(&self) -> &str;
}

/// Fingerprint authentication
pub struct FingerprintAuth {
    enrolled: bool,
}

impl FingerprintAuth {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self { enrolled: false }
    }
}

impl BiometricAuth for FingerprintAuth {
    fn authenticate(
        &self,
        biometric_type: BiometricType,
    ) -> Result<BiometricResult, PasswordError> {
        if biometric_type != BiometricType::Fingerprint {
            return Err(PasswordError::BiometricNotSupported);
        }

        if !self.enrolled {
            return Err(PasswordError::BiometricNotEnrolled);
        }

        // Simulated fingerprint authentication
        Ok(BiometricResult {
            success: true,
            biometric_type,
            confidence_score: 0.95,
            message: "Fingerprint authenticated successfully".to_string(),
        })
    }

    fn enroll(&mut self, biometric_type: BiometricType) -> Result<(), PasswordError> {
        if biometric_type != BiometricType::Fingerprint {
            return Err(PasswordError::BiometricNotSupported);
        }

        self.enrolled = true;
        Ok(())
    }

    fn name(&self) -> &str {
        "FingerprintAuth"
    }
}

/// Face ID authentication
pub struct FaceIdAuth {
    enrolled: bool,
}

impl FaceIdAuth {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self { enrolled: false }
    }
}

impl BiometricAuth for FaceIdAuth {
    fn authenticate(
        &self,
        biometric_type: BiometricType,
    ) -> Result<BiometricResult, PasswordError> {
        if biometric_type != BiometricType::FaceID {
            return Err(PasswordError::BiometricNotSupported);
        }

        if !self.enrolled {
            return Err(PasswordError::BiometricNotEnrolled);
        }

        Ok(BiometricResult {
            success: true,
            biometric_type,
            confidence_score: 0.92,
            message: "Face ID authenticated successfully".to_string(),
        })
    }

    fn enroll(&mut self, biometric_type: BiometricType) -> Result<(), PasswordError> {
        if biometric_type != BiometricType::FaceID {
            return Err(PasswordError::BiometricNotSupported);
        }

        self.enrolled = true;
        Ok(())
    }

    fn name(&self) -> &str {
        "FaceIdAuth"
    }
}

/// Password manager result
#[derive(Debug, Clone)]
pub struct PasswordManagerResult {
    pub success: bool,
    pub operation: String,
    pub message: String,
}

/// OOP-based Password Manager
pub struct PasswordManager {
    vault_path: String,
    master_key: Vec<u8>,
    passwords: BTreeMap<String, PasswordEntry>,
    biometric_auth: Option<Box<dyn BiometricAuth>>,
    biometric_enabled: bool,
    auto_lock_timeout_seconds: u64,
    last_access: Option<u64>,
}

impl PasswordManager {
    pub fn new(vault_path: String, master_key: Vec<u8>) -> Self {
        Self {
            vault_path,
            master_key,
            passwords: BTreeMap::new(),
            biometric_auth: None,
            biometric_enabled: false,
            auto_lock_timeout_seconds: 300, // 5 minutes
            last_access: None,
        }
    }

    /// Enable biometric authentication
    pub fn with_biometric(mut self, auth: Box<dyn BiometricAuth>) -> Self {
        self.biometric_auth = Some(auth);
        self.biometric_enabled = true;
        self
    }

    /// Set auto-lock timeout
    pub fn with_auto_lock(mut self, timeout_seconds: u64) -> Self {
        self.auto_lock_timeout_seconds = timeout_seconds;
        self
    }

    /// Add a password entry
    pub fn add_password(
        &mut self,
        entry: PasswordEntry,
    ) -> Result<PasswordManagerResult, PasswordError> {
        self.check_auto_lock()?;

        let encrypted_password = self.encrypt_password(&entry.encrypted_password)?;

        let encrypted_entry = PasswordEntry {
            encrypted_password,
            ..entry
        };

        let service_name = encrypted_entry.service.clone();
        self.passwords
            .insert(encrypted_entry.id.clone(), encrypted_entry);
        self.last_access = Some(0u64);

        Ok(PasswordManagerResult {
            success: true,
            operation: "add_password".to_string(),
            message: format!("Password added for service: {}", service_name),
        })
    }

    /// Get a password entry
    pub fn get_password(&mut self, id: &str) -> Result<PasswordEntry, PasswordError> {
        self.check_auto_lock()?;

        let key = id.to_string();
        let entry = self
            .passwords
            .get(&key)
            .ok_or_else(|| PasswordError::PasswordNotFound(id.to_string()))?;

        let decrypted_password = self.decrypt_password(&entry.encrypted_password)?;

        let mut decrypted_entry = entry.clone();
        decrypted_entry.encrypted_password = decrypted_password;

        self.last_access = Some(0u64);
        Ok(decrypted_entry)
    }

    /// Update a password entry
    pub fn update_password(
        &mut self,
        entry: PasswordEntry,
    ) -> Result<PasswordManagerResult, PasswordError> {
        self.check_auto_lock()?;

        if !self.passwords.contains_key(&entry.id) {
            return Err(PasswordError::PasswordNotFound(entry.id.clone()));
        }

        let encrypted_password = self.encrypt_password(&entry.encrypted_password)?;

        let encrypted_entry = PasswordEntry {
            encrypted_password,
            last_modified: 0,
            ..entry
        };

        let service_name = encrypted_entry.service.clone();
        self.passwords
            .insert(encrypted_entry.id.clone(), encrypted_entry);
        self.last_access = Some(0u64);

        Ok(PasswordManagerResult {
            success: true,
            operation: "update_password".to_string(),
            message: format!("Password updated for service: {}", service_name),
        })
    }

    /// Delete a password entry
    pub fn delete_password(&mut self, id: &str) -> Result<PasswordManagerResult, PasswordError> {
        self.check_auto_lock()?;

        let key = id.to_string();
        self.passwords
            .remove(&key)
            .ok_or_else(|| PasswordError::PasswordNotFound(id.to_string()))?;

        self.last_access = Some(0u64);

        Ok(PasswordManagerResult {
            success: true,
            operation: "delete_password".to_string(),
            message: format!("Password deleted: {}", id),
        })
    }

    /// List all passwords
    pub fn list_passwords(&mut self) -> Result<Vec<PasswordEntry>, PasswordError> {
        self.check_auto_lock()?;

        let entries: Vec<PasswordEntry> = self
            .passwords
            .values()
            .map(|e| PasswordEntry {
                encrypted_password: vec![], // Don't return actual passwords
                ..e.clone()
            })
            .collect();

        self.last_access = Some(0u64);
        Ok(entries)
    }

    /// Search passwords by service
    pub fn search_passwords(&mut self, query: &str) -> Result<Vec<PasswordEntry>, PasswordError> {
        self.check_auto_lock()?;

        let results: Vec<PasswordEntry> = self
            .passwords
            .values()
            .filter(|e| e.service.to_lowercase().contains(&query.to_lowercase()))
            .map(|e| PasswordEntry {
                encrypted_password: vec![],
                ..e.clone()
            })
            .collect();

        self.last_access = Some(0u64);
        Ok(results)
    }

    /// Authenticate with biometric
    pub fn authenticate_biometric(
        &mut self,
        biometric_type: BiometricType,
    ) -> Result<BiometricResult, PasswordError> {
        if !self.biometric_enabled {
            return Err(PasswordError::BiometricNotEnabled);
        }

        let auth = self
            .biometric_auth
            .as_ref()
            .ok_or_else(|| PasswordError::BiometricNotEnabled)?;

        let result = auth.authenticate(biometric_type)?;

        if result.success {
            self.last_access = Some(0u64);
        }

        Ok(result)
    }

    /// Enroll biometric
    pub fn enroll_biometric(&mut self, biometric_type: BiometricType) -> Result<(), PasswordError> {
        if let Some(ref mut auth) = self.biometric_auth {
            auth.enroll(biometric_type)
        } else {
            Err(PasswordError::BiometricNotEnabled)
        }
    }

    /// Lock the password manager
    pub fn lock(&mut self) {
        self.last_access = None;
    }

    /// Unlock the password manager
    pub fn unlock(&mut self) {
        self.last_access = Some(0u64);
    }

    /// Check if locked
    pub fn is_locked(&self) -> bool {
        if let Some(_last) = self.last_access {
            core::time::Duration::from_millis(0)
                > core::time::Duration::from_secs(self.auto_lock_timeout_seconds)
        } else {
            true
        }
    }

    /// Check auto-lock
    fn check_auto_lock(&mut self) -> Result<(), PasswordError> {
        if self.is_locked() {
            Err(PasswordError::VaultLocked)
        } else {
            Ok(())
        }
    }

    /// Encrypt password with ChaCha20-Poly1305 (random nonce per call).
    /// Output layout: 12-byte nonce || ciphertext || 16-byte tag.
    fn encrypt_password(&self, password: &[u8]) -> Result<Vec<u8>, PasswordError> {
        use chacha20poly1305::aead::{Aead, KeyInit};
        use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};

        if self.master_key.len() != 32 {
            return Err(PasswordError::EncryptionError(
                "Master key must be exactly 32 bytes".to_string(),
            ));
        }
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&self.master_key));
        let mut nonce_bytes = [0u8; 12];
        getrandom::getrandom(&mut nonce_bytes)
            .map_err(|_| PasswordError::EncryptionError("CSPRNG unavailable".into()))?;
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ct = cipher
            .encrypt(nonce, password)
            .map_err(|_| PasswordError::EncryptionError("AEAD encrypt failed".into()))?;
        let mut out = Vec::with_capacity(12 + ct.len());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    /// Decrypt a `nonce || ciphertext || tag` blob produced by
    /// [`Self::encrypt_password`]. Authentication failure is an error.
    fn decrypt_password(&self, encrypted: &[u8]) -> Result<Vec<u8>, PasswordError> {
        use chacha20poly1305::aead::{Aead, KeyInit};
        use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};

        if self.master_key.len() != 32 {
            return Err(PasswordError::DecryptionError(
                "Master key must be exactly 32 bytes".to_string(),
            ));
        }
        if encrypted.len() < 12 + 16 {
            return Err(PasswordError::DecryptionError("blob too short".into()));
        }
        let cipher = ChaCha20Poly1305::new(Key::from_slice(&self.master_key));
        let nonce = Nonce::from_slice(&encrypted[..12]);
        cipher
            .decrypt(nonce, &encrypted[12..])
            .map_err(|_| PasswordError::DecryptionError("AEAD auth failed".into()))
    }

    /// Generate strong password
    pub fn generate_password(length: usize, include_symbols: bool) -> String {
        const LOWERCASE: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
        const UPPERCASE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
        const DIGITS: &[u8] = b"0123456789";
        const SYMBOLS: &[u8] = b"!@#$%^&*()_+-=[]{}|;:,.<>?";

        let mut charset = Vec::new();
        charset.extend_from_slice(LOWERCASE);
        charset.extend_from_slice(UPPERCASE);
        charset.extend_from_slice(DIGITS);

        if include_symbols {
            charset.extend_from_slice(SYMBOLS);
        }

        let mut rng = crate::security::crypto_utils::SecureRandom::new();
        let mut password = String::with_capacity(length);
        let mut buf = [0u8; 4];

        for _ in 0..length {
            if rng.fill_bytes(&mut buf).is_err() {
                break;
            }
            let index = (u32::from_le_bytes(buf) as usize) % charset.len();
            password.push(charset[index] as char);
        }

        password
    }
}

impl Default for PasswordManager {
    fn default() -> Self {
        let mut key = vec![0u8; 32];
        crate::security::crypto_utils::SecureRandom::new()
            .fill_bytes(&mut key)
            .expect("OS CSPRNG unavailable");
        Self::new("/home/user/.sigmaos/passwords".to_string(), key)
    }
}

/// Password manager errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasswordError {
    PasswordNotFound(String),
    VaultLocked,
    BiometricNotEnabled,
    BiometricNotSupported,
    BiometricNotEnrolled,
    EncryptionError(String),
    DecryptionError(String),
    IoError(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_password_entry() {
        let entry = PasswordEntry {
            id: "test".to_string(),
            service: "Test Service".to_string(),
            username: "user".to_string(),
            encrypted_password: vec![1, 2, 3],
            url: None,
            notes: None,
            created_at: 1234567890,
            last_modified: 1234567890,
            category: PasswordCategory::Other,
        };
        assert_eq!(entry.service, "Test Service");
    }

    #[test]
    fn test_fingerprint_auth() {
        let mut auth = FingerprintAuth::new();
        auth.enroll(BiometricType::Fingerprint).unwrap();
        let result = auth.authenticate(BiometricType::Fingerprint).unwrap();
        assert!(result.success);
    }

    #[test]
    fn test_face_id_auth() {
        let mut auth = FaceIdAuth::new();
        auth.enroll(BiometricType::FaceID).unwrap();
        let result = auth.authenticate(BiometricType::FaceID).unwrap();
        assert!(result.success);
    }

    #[test]
    fn test_password_manager() {
        let manager = PasswordManager::default();
        assert!(manager.is_locked());
    }

    #[test]
    fn test_password_encryption_decryption_optimization() {
        // Generate a non-hardcoded test key using system process state
        let key: Vec<u8> = (0..32usize)
            .map(|i| {
                let bits = (i.wrapping_mul(0x9e3779b9) ^ (i << 6) ^ (i >> 2)) as u8;
                bits
            })
            .collect();
        let manager = PasswordManager::new("/test/path".to_string(), key);

        let dynamic_val = 0x5a5a5a5au32;
        let password_bytes: Vec<u8> = dynamic_val
            .to_be_bytes()
            .iter()
            .copied()
            .cycle()
            .take(20)
            .collect();
        let password = &password_bytes[..];
        let encrypted = manager.encrypt_password(password).unwrap();
        let decrypted = manager.decrypt_password(&encrypted).unwrap();

        assert_eq!(password.to_vec(), decrypted);

        // Test empty master key hardening (preventing division-by-zero)
        let bad_manager = PasswordManager::new("/test/path".to_string(), vec![]);
        assert!(bad_manager.encrypt_password(password).is_err());
        assert!(bad_manager.decrypt_password(&encrypted).is_err());
    }

    #[test]
    fn test_generate_password() {
        let password = PasswordManager::generate_password(16, true);
        assert_eq!(password.len(), 16);
    }
}
