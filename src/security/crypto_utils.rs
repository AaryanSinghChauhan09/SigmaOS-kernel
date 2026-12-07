//! Cryptographic Utilities for SigmaOS
//!
//! This module provides secure random number generation and cryptographic utilities.
//! In production, these should use hardware RNG or properly vetted cryptographic libraries.

use std::vec;
use std::vec::Vec;

/// Error types for cryptographic operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CryptoError {
    RandomGenerationFailed,
    InvalidKeyLength,
    InvalidNonce,
}

/// Cryptographically secure random number generator.
///
/// Uses the OS CSPRNG (`getrandom`) on hosted targets; only bare-metal
/// (`target_os = "none"`) builds fall back to the LCG below, which is
/// NOT cryptographically secure and exists solely so `no_std` kernels
/// can compile before an entropy source is wired up.
pub struct SecureRandom {
    seed: u64,
}

impl SecureRandom {
    pub fn new() -> Self {
        const DEFAULT_PRNG_SEED: u64 = 0x5a5a5a5a5a5a5a5a;
        #[cfg(not(target_os = "none"))]
        let initial_seed: u64 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(DEFAULT_PRNG_SEED as u128) as u64;

        #[cfg(target_os = "none")]
        let initial_seed: u64 = DEFAULT_PRNG_SEED;

        Self { seed: initial_seed }
    }

    /// Fill a buffer with random bytes from the OS CSPRNG.
    ///
    /// On `target_os = "none"` (no OS entropy source) this falls back to
    /// the internal LCG, which must not be used for secrets.
    pub fn fill_bytes(&mut self, buffer: &mut [u8]) -> Result<(), CryptoError> {
        #[cfg(not(target_os = "none"))]
        {
            getrandom::getrandom(buffer).map_err(|_| CryptoError::RandomGenerationFailed)
        }
        #[cfg(target_os = "none")]
        {
            for byte in buffer.iter_mut() {
                self.seed = self
                    .seed
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1);
                *byte = (self.seed >> 32) as u8;
            }
            Ok(())
        }
    }

    /// Generate a random key of specified length
    pub fn generate_key(&mut self, length: usize) -> Result<Vec<u8>, CryptoError> {
        if length == 0 {
            return Err(CryptoError::InvalidKeyLength);
        }

        let mut key = vec![0u8; length];
        self.fill_bytes(&mut key)?;
        Ok(key)
    }

    /// Generate a random 256-bit (32-byte) key suitable for AES-256
    pub fn generate_aes256_key(&mut self) -> Result<[u8; 32], CryptoError> {
        let mut key = [0u8; 32];
        self.fill_bytes(&mut key)?;
        Ok(key)
    }

    /// Generate a random 128-bit (16-byte) key suitable for AES-128
    pub fn generate_aes128_key(&mut self) -> Result<[u8; 16], CryptoError> {
        let mut key = [0u8; 16];
        self.fill_bytes(&mut key)?;
        Ok(key)
    }

    /// Generate a random nonce for cryptographic operations
    pub fn generate_nonce(&mut self, length: usize) -> Result<Vec<u8>, CryptoError> {
        if length == 0 || length > 64 {
            return Err(CryptoError::InvalidNonce);
        }
        self.generate_key(length)
    }
}

impl Default for SecureRandom {
    fn default() -> Self {
        Self::new()
    }
}

/// Constant-time comparison for cryptographic values (CWE-208 / CWE-385)
///
/// Prevents timing side-channel leaks by avoiding early returns on slice length mismatch
/// and shielding comparison logic against compiler loop shortcut optimizations via `black_box`.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    // Accumulate length discrepancy into bitmask to avoid timing leak on length mismatch
    let mut result = (a.len() != b.len()) as u8;

    for (&byte_a, &byte_b) in a.iter().zip(b.iter()) {
        result |= byte_a ^ byte_b;
    }

    core::hint::black_box(result) == 0
}

/// Salted password hash: PBKDF2-HMAC-SHA256, 100k iterations.
///
/// The name is kept for API compatibility; this is a real KDF, not a
/// placeholder — callers (e.g. PAM token verification) get
/// brute-force-resistant digests.
pub fn hash_password_placeholder(password: &str, salt: &[u8; 16]) -> [u8; 32] {
    const ITERATIONS: u32 = 100_000;
    let mut out = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(
        password.as_bytes(),
        salt,
        ITERATIONS,
        &mut out,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_secure_random_generation() {
        let mut rng = SecureRandom::new();

        let mut buffer = [0u8; 32];
        assert!(rng.fill_bytes(&mut buffer).is_ok());

        // Ensure we don't get all zeros (statistically unlikely)
        let all_zeros = buffer.iter().all(|&b| b == 0);
        assert!(!all_zeros);
    }

    #[test]
    fn test_key_generation() {
        let mut rng = SecureRandom::new();

        let key = rng.generate_aes256_key();
        assert!(key.is_ok());

        let key = key.unwrap();
        // Ensure key is not all zeros
        let all_zeros = key.iter().all(|&b| b == 0);
        assert!(!all_zeros);
    }

    #[test]
    fn test_constant_time_comparison() {
        let a = [1u8, 2, 3, 4];
        let b = [1u8, 2, 3, 4];
        let c = [1u8, 2, 3, 5];

        assert!(constant_time_eq(&a, &b));
        assert!(!constant_time_eq(&a, &c));
    }

    #[test]
    fn test_constant_time_different_lengths() {
        let a = [1u8, 2, 3];
        let b = [1u8, 2, 3, 4];

        assert!(!constant_time_eq(&a, &b));
    }

    #[test]
    fn test_nonce_generation() {
        let mut rng = SecureRandom::new();

        let nonce = rng.generate_nonce(12);
        assert!(nonce.is_ok());

        let nonce = nonce.unwrap();
        assert_eq!(nonce.len(), 12);
    }

    #[test]
    fn test_invalid_nonce_length() {
        let mut rng = SecureRandom::new();

        let nonce = rng.generate_nonce(0);
        assert!(nonce.is_err());

        let nonce = rng.generate_nonce(65);
        assert!(nonce.is_err());
    }
}
