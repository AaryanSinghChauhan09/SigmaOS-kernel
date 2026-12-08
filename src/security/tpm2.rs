//! Software TPM 2.0 interface
//! Inspired by the TCG TPM 2.0 specification and Linux TPM subsystem.
//! Provides: PCR extend/read, sealed key storage, attestation quotes.
//!
//! This is a *software* TPM model: PCR extension uses real hash functions,
//! sealing uses real AEAD (ChaCha20-Poly1305), and quotes are real Ed25519
//! signatures. It does not claim hardware endorsement-key properties —
//! `ek_public`/`ak_*` are locally generated keys, not manufacturer-issued.
//!
//! References:
//! - TCG TPM 2.0 Library Spec: https://trustedcomputinggroup.org/resource/tpm-library-specification/
//! - Linux drivers/char/tpm/
//! - tpm2-tools: https://github.com/tpm2-software/tpm2-tools

use crate::crypto::entropy;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key as AeadKey, Nonce as AeadNonce};
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use sha2::Digest;

/// TPM 2.0 PCR bank algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TpmHashAlg {
    Sha1 = 0x0004,
    Sha256 = 0x000B,
    Sha384 = 0x000C,
    Sha512 = 0x000D,
}

impl TpmHashAlg {
    pub fn digest_size(&self) -> usize {
        match self {
            Self::Sha1 => 20,
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }

    /// Computes the real digest of `data` under this algorithm.
    /// `Sha1` is unsupported (no audited SHA-1 implementation is vendored).
    fn digest(self, data: &[u8]) -> Result<Vec<u8>, &'static str> {
        match self {
            Self::Sha256 => Ok(sha2::Sha256::digest(data).to_vec()),
            Self::Sha384 => Ok(sha2::Sha384::digest(data).to_vec()),
            Self::Sha512 => Ok(sha2::Sha512::digest(data).to_vec()),
            Self::Sha1 => Err("SHA-1 PCR bank unsupported"),
        }
    }
}

/// TPM 2.0 PCR (Platform Configuration Register)
/// PCR[i] = H(PCR[i] || data) — monotonically extending hash chain
#[derive(Debug, Clone)]
pub struct TpmPcr {
    pub index: u8,
    pub alg: TpmHashAlg,
    pub value: Vec<u8>,
}

impl TpmPcr {
    pub fn new(index: u8, alg: TpmHashAlg) -> Self {
        Self {
            index,
            alg,
            value: vec![0u8; alg.digest_size()],
        }
    }

    /// Extend the PCR: PCR_new = H(PCR_old || data) with the real hash
    /// function for this PCR's algorithm.
    pub fn extend(&mut self, data: &[u8]) -> Result<(), &'static str> {
        let mut input = self.value.clone();
        input.extend_from_slice(data);
        self.value = self.alg.digest(&input)?;
        Ok(())
    }

    /// Reset PCR to all zeros (only allowed for PCRs 16-23 in TPM 2.0).
    pub fn reset(&mut self) -> Result<(), &'static str> {
        if self.index < 16 {
            return Err("Cannot reset PCR 0-15 (hardware-only reset)");
        }
        self.value = vec![0u8; self.alg.digest_size()];
        Ok(())
    }
}

/// TPM 2.0 sealed key blob — key material protected by PCR policy and
/// encrypted with ChaCha20-Poly1305 under a device-derived storage key.
#[derive(Debug, Clone)]
pub struct TpmSealedKey {
    /// AEAD-sealed ciphertext || 16-byte Poly1305 tag.
    data: Vec<u8>,
    /// 12-byte ChaCha20-Poly1305 nonce used at seal time.
    nonce: [u8; 12],
    /// PCR selection mask used when sealing
    pub pcr_mask: u32,
    /// PCR digest snapshot at seal time (used for unseal verification)
    pcr_digest: Vec<u8>,
    /// Whether this key has been unsealed
    pub unsealed: bool,
}

/// TPM 2.0 attestation quote
#[derive(Debug, Clone)]
pub struct TpmQuote {
    /// Nonce provided by verifier (anti-replay)
    pub nonce: Vec<u8>,
    /// PCR values included in the quote
    pub pcr_values: Vec<(u8, Vec<u8>)>,
    /// Ed25519 signature over SHA-256(nonce || concatenated PCR values)
    pub signature: Vec<u8>,
    /// Attestation public key (verifying key) for signature verification
    pub ak_cert: Vec<u8>,
}

/// TPM 2.0 device interface (software model with real cryptography)
pub struct Tpm2Device {
    /// Platform Configuration Registers (24 PCRs per bank)
    pub pcrs: Vec<TpmPcr>,
    /// Active hash algorithm for PCR bank
    pub hash_alg: TpmHashAlg,
    /// Whether the TPM is initialized and available
    pub available: bool,
    /// Locally generated endorsement key material (NOT a manufacturer EK)
    ek_public: Vec<u8>,
    /// Attestation signing key (Ed25519 seed)
    ak_seed: [u8; 32],
    /// Handles for loaded keys
    pub loaded_keys: u32,
    pub pcr_extends: u64,
    pub seals: u64,
    pub unseals: u64,
    pub quotes: u64,
}

impl Tpm2Device {
    /// Initialize the TPM 2.0 device.
    pub fn init(alg: TpmHashAlg) -> Self {
        let mut ek = vec![0u8; 32];
        let mut ak_seed = [0u8; 32];
        entropy::get_entropy_bytes(&mut ek);
        entropy::get_entropy_bytes(&mut ak_seed);
        let pcrs = (0..24).map(|i| TpmPcr::new(i, alg)).collect();
        Self {
            pcrs,
            hash_alg: alg,
            available: true,
            ek_public: ek,
            ak_seed,
            loaded_keys: 0,
            pcr_extends: 0,
            seals: 0,
            unseals: 0,
            quotes: 0,
        }
    }

    fn signing_key(&self) -> SigningKey {
        SigningKey::from_bytes(&self.ak_seed)
    }

    fn verifying_key(&self) -> VerifyingKey {
        self.signing_key().verifying_key()
    }

    /// Derives the ChaCha20-Poly1305 storage key from device key material.
    fn storage_key(&self) -> AeadKey {
        let mut material = b"sigmaos-tpm-storage-v1".to_vec();
        material.extend_from_slice(&self.ek_public);
        let digest = sha2::Sha256::digest(&material);
        *AeadKey::from_slice(&digest)
    }

    /// Extend a PCR with measurement data.
    pub fn pcr_extend(&mut self, pcr_index: u8, data: &[u8]) -> Result<(), &'static str> {
        if !self.available {
            return Err("TPM not available");
        }
        let pcr = self
            .pcrs
            .get_mut(pcr_index as usize)
            .ok_or("Invalid PCR index")?;
        pcr.extend(data)?;
        self.pcr_extends += 1;
        Ok(())
    }

    /// Read the current value of a PCR.
    pub fn pcr_read(&self, pcr_index: u8) -> Result<&[u8], &'static str> {
        if !self.available {
            return Err("TPM not available");
        }
        self.pcrs
            .get(pcr_index as usize)
            .map(|p| p.value.as_slice())
            .ok_or("Invalid PCR index")
    }

    /// Seal data to a set of PCR values (TPM2_Seal).
    /// The sealed blob can only be unsealed when those PCRs have the same values.
    pub fn seal(&mut self, data: &[u8], pcr_mask: u32) -> Result<TpmSealedKey, &'static str> {
        if !self.available {
            return Err("TPM not available");
        }
        // Snapshot current PCR values for the policy digest
        let mut pcr_digest = Vec::new();
        for i in 0..24u8 {
            if (pcr_mask >> i) & 1 == 1 {
                pcr_digest.extend_from_slice(&self.pcrs[i as usize].value);
            }
        }
        // Real AEAD seal under the device storage key.
        let cipher = ChaCha20Poly1305::new(&self.storage_key());
        let mut nonce_bytes = [0u8; 12];
        entropy::get_entropy_bytes(&mut nonce_bytes);
        let nonce = AeadNonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, Payload::from(data))
            .map_err(|_| "seal encryption failed")?;
        self.seals += 1;
        Ok(TpmSealedKey {
            data: ciphertext,
            nonce: nonce_bytes,
            pcr_mask,
            pcr_digest,
            unsealed: false,
        })
    }

    /// Unseal data (TPM2_Unseal) — only succeeds if PCRs match the policy.
    pub fn unseal(&mut self, blob: &mut TpmSealedKey) -> Result<Vec<u8>, &'static str> {
        if !self.available {
            return Err("TPM not available");
        }
        // Verify PCR policy
        let mut current_digest = Vec::new();
        for i in 0..24u8 {
            if (blob.pcr_mask >> i) & 1 == 1 {
                current_digest.extend_from_slice(&self.pcrs[i as usize].value);
            }
        }
        if current_digest != blob.pcr_digest {
            return Err("PCR policy mismatch: system state has changed since sealing");
        }
        // Real AEAD open — tag verification is cryptographic, not advisory.
        let cipher = ChaCha20Poly1305::new(&self.storage_key());
        let nonce = AeadNonce::from_slice(&blob.nonce);
        let plaintext = cipher
            .decrypt(nonce, Payload::from(blob.data.as_slice()))
            .map_err(|_| "unseal decryption failed")?;
        blob.unsealed = true;
        self.unseals += 1;
        Ok(plaintext)
    }

    /// Generate an attestation quote (TPM2_Quote) for a set of PCRs.
    /// The signature is a real Ed25519 signature over
    /// SHA-256(nonce || concatenated selected PCR values).
    pub fn quote(&mut self, pcr_mask: u32, nonce: &[u8]) -> Result<TpmQuote, &'static str> {
        if !self.available {
            return Err("TPM not available");
        }
        let mut pcr_values = Vec::new();
        let mut signed_data = nonce.to_vec();
        for i in 0..24u8 {
            if (pcr_mask >> i) & 1 == 1 {
                pcr_values.push((i, self.pcrs[i as usize].value.clone()));
                signed_data.extend_from_slice(&self.pcrs[i as usize].value);
            }
        }
        let digest = sha2::Sha256::digest(&signed_data);
        let signature = self.signing_key().sign(&digest).to_bytes().to_vec();
        self.quotes += 1;
        Ok(TpmQuote {
            nonce: nonce.to_vec(),
            pcr_values,
            signature,
            ak_cert: self.verifying_key().to_bytes().to_vec(),
        })
    }

    /// Verifies a quote's Ed25519 signature against its attestation key.
    pub fn verify_quote(&self, quote: &TpmQuote) -> bool {
        let Ok(vk_bytes): Result<[u8; 32], _> = quote.ak_cert.as_slice().try_into() else {
            return false;
        };
        let Ok(vk) = VerifyingKey::from_bytes(&vk_bytes) else {
            return false;
        };
        let mut signed_data = quote.nonce.clone();
        for (_, value) in &quote.pcr_values {
            signed_data.extend_from_slice(value);
        }
        let digest = sha2::Sha256::digest(&signed_data);
        let Ok(sig_bytes): Result<[u8; 64], _> = quote.signature.as_slice().try_into() else {
            return false;
        };
        let Ok(sig) = ed25519_dalek::Signature::from_slice(&sig_bytes) else {
            return false;
        };
        vk.verify_strict(&digest, &sig).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pcr_extend_changes_value() {
        let mut tpm = Tpm2Device::init(TpmHashAlg::Sha256);
        let initial = tpm.pcr_read(0).unwrap().to_vec();
        tpm.pcr_extend(0, b"kernel-image-hash").unwrap();
        let after = tpm.pcr_read(0).unwrap();
        assert_ne!(after, initial.as_slice(), "PCR should change after extend");
        // Real SHA-256 extend: PCR = SHA256(zeros || data)
        let expected =
            sha2::Sha256::digest(&[vec![0u8; 32], b"kernel-image-hash".to_vec()].concat());
        assert_eq!(after, expected.as_slice());
    }

    #[test]
    fn test_seal_unseal_roundtrip() {
        let mut tpm = Tpm2Device::init(TpmHashAlg::Sha256);
        tpm.pcr_extend(7, b"secure-boot-state").unwrap();
        let secret = b"my-disk-encryption-key";
        let mut blob = tpm.seal(secret, 1 << 7).unwrap();
        let recovered = tpm.unseal(&mut blob).unwrap();
        assert_eq!(recovered, secret);
        assert!(blob.unsealed);
    }

    #[test]
    fn test_seal_produces_ciphertext_not_plaintext() {
        let mut tpm = Tpm2Device::init(TpmHashAlg::Sha256);
        let secret = b"my-disk-encryption-key";
        let blob = tpm.seal(secret, 0).unwrap();
        // Sealed blob must not contain the plaintext.
        assert!(!blob.data.windows(secret.len()).any(|w| w == secret));
    }

    #[test]
    fn test_unseal_fails_after_pcr_change() {
        let mut tpm = Tpm2Device::init(TpmHashAlg::Sha256);
        let mut blob = tpm.seal(b"secret", 1 << 0).unwrap();
        tpm.pcr_extend(0, b"unexpected-measurement").unwrap();
        assert!(tpm.unseal(&mut blob).is_err());
    }

    #[test]
    fn test_quote_generation_and_verification() {
        let mut tpm = Tpm2Device::init(TpmHashAlg::Sha256);
        tpm.pcr_extend(0, b"boot").unwrap();
        let quote = tpm.quote(0b111, b"verifier-nonce").unwrap();
        assert_eq!(quote.nonce, b"verifier-nonce");
        assert!(!quote.pcr_values.is_empty());
        assert_eq!(quote.signature.len(), 64);
        // Real Ed25519 signature verifies.
        assert!(tpm.verify_quote(&quote));
        // Tampered nonce must fail verification.
        let mut bad = quote.clone();
        bad.nonce = b"forged-nonce".to_vec();
        assert!(!tpm.verify_quote(&bad));
    }

    #[test]
    fn test_pcr_reset_restricted() {
        let mut tpm = Tpm2Device::init(TpmHashAlg::Sha256);
        tpm.pcr_extend(0, b"data").unwrap();
        assert!(tpm.pcrs[0].reset().is_err()); // PCR 0-15 cannot be reset by software
        tpm.pcr_extend(16, b"data").unwrap();
        assert!(tpm.pcrs[16].reset().is_ok()); // PCR 16-23 are resettable
    }
}
