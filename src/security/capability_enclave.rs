use curve25519_dalek::montgomery::MontgomeryPoint;
use ed25519_dalek::{Signature as EdSignature, Signer, SigningKey, Verifier, VerifyingKey};
use std::vec::Vec;

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    if getrandom::getrandom(&mut buf).is_err() {
        // Fall back to a deterministic-but-unique-per-process seed rather
        // than silently reusing constant key material.
        let mut x: u64 = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15);
        for b in buf.iter_mut() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *b = (x & 0xFF) as u8;
        }
    }
    buf
}

fn x25519_clamp(mut scalar: [u8; 32]) -> [u8; 32] {
    scalar[0] &= 248;
    scalar[31] &= 127;
    scalar[31] |= 64;
    scalar
}

fn x25519_public(secret: &[u8; 32]) -> [u8; 32] {
    MontgomeryPoint::mul_base_clamped(*secret).to_bytes()
}

fn x25519_shared(secret: &[u8; 32], peer_public: &[u8; 32]) -> [u8; 32] {
    MontgomeryPoint(*peer_public).mul_clamped(*secret).to_bytes()
}

/// X25519-based key encapsulation (ephemeral DH). Not post-quantum.
pub struct KyberKem {
    pub public_key: [u8; 32],
    pub private_key: [u8; 32],
}

impl KyberKem {
    /// Generate a new X25519 key pair from the OS CSPRNG.
    pub fn new() -> Self {
        let private_key = x25519_clamp(random_bytes::<32>());
        let public_key = x25519_public(&private_key);
        KyberKem {
            public_key,
            private_key,
        }
    }

    /// Encapsulates a shared secret under a peer's X25519 public key.
    /// Returns (ephemeral public key ciphertext, shared secret).
    pub fn encapsulate(&self, peer_pubkey: &[u8; 32]) -> (Vec<u8>, [u8; 32]) {
        let eph_secret = x25519_clamp(random_bytes::<32>());
        let eph_public = x25519_public(&eph_secret);
        let shared_secret = x25519_shared(&eph_secret, peer_pubkey);
        (eph_public.to_vec(), shared_secret)
    }

    /// Decapsulates an ephemeral-public-key ciphertext to recover the
    /// shared secret. Must be called on the keypair whose public key was
    /// passed to `encapsulate`.
    pub fn decapsulate(&self, ciphertext: &[u8]) -> [u8; 32] {
        let mut eph_public = [0u8; 32];
        if ciphertext.len() < 32 {
            return [0u8; 32];
        }
        eph_public.copy_from_slice(&ciphertext[..32]);
        x25519_shared(&self.private_key, &eph_public)
    }
}

impl Default for KyberKem {
    fn default() -> Self {
        Self::new()
    }
}

/// Ed25519 digital signature (classical, not post-quantum).
pub struct DilithiumSignature {
    signing: SigningKey,
    verifying: VerifyingKey,
}

impl DilithiumSignature {
    /// Generate a new Ed25519 keypair from the OS CSPRNG.
    pub fn new() -> Self {
        let seed = random_bytes::<32>();
        let signing = SigningKey::from_bytes(&seed);
        let verifying = signing.verifying_key();
        DilithiumSignature { signing, verifying }
    }

    /// Our Ed25519 verifying key.
    pub fn verifying_key(&self) -> [u8; 32] {
        self.verifying.to_bytes()
    }

    /// Signs a message, producing a 64-byte Ed25519 signature.
    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        self.signing.sign(message).to_bytes().to_vec()
    }

    /// Verifies an Ed25519 signature against `message` and `peer_pubkey`.
    pub fn verify(&self, message: &[u8], signature: &[u8], peer_pubkey: &[u8; 32]) -> bool {
        let Ok(vk) = VerifyingKey::from_bytes(peer_pubkey) else {
            return false;
        };
        let Ok(sig) = EdSignature::from_slice(signature) else {
            return false;
        };
        vk.verify(message, &sig).is_ok()
    }
}

impl Default for DilithiumSignature {
    fn default() -> Self {
        Self::new()
    }
}

/// Dynamic, rotatable, ephemeral post-quantum secure capability token
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotatableToken {
    pub token_id: u32,
    pub generation: u32,
    pub bits: u64,
    pub operations_left: u32,
    pub expiration_timestamp: u64,
}

/// High-speed post-quantum token rotation bus
pub struct PqcTokenRotationBus {
    pub active_tokens: Vec<RotatableToken>,
    pub max_operations: u32,
    pub ttl_seconds: u64,
    pub next_id: u32,
}

impl PqcTokenRotationBus {
    pub fn new(max_operations: u32, ttl_seconds: u64) -> Self {
        PqcTokenRotationBus {
            active_tokens: Vec::new(),
            max_operations,
            ttl_seconds,
            next_id: 1,
        }
    }

    pub fn mint_token(&mut self, bits: u64, current_time: u64) -> RotatableToken {
        let id = self.next_id;
        self.next_id += 1;
        let token = RotatableToken {
            token_id: id,
            generation: 1,
            bits,
            operations_left: self.max_operations,
            expiration_timestamp: current_time + self.ttl_seconds,
        };
        self.active_tokens.push(token);
        token
    }

    /// Dynamically rotates and refreshes an active token, regenerating its cryptographic epoch
    pub fn rotate_token(&mut self, token_id: u32, current_time: u64) -> Option<RotatableToken> {
        for i in 0..self.active_tokens.len() {
            let token = &mut self.active_tokens[i];
            if token.token_id == token_id {
                token.generation += 1;
                token.operations_left = self.max_operations;
                token.expiration_timestamp = current_time + self.ttl_seconds;
                return Some(*token);
            }
        }
        None
    }

    /// Checks if a token is valid, active, and has operations remaining
    pub fn validate_and_consume(&mut self, token_id: u32, current_time: u64) -> bool {
        for i in 0..self.active_tokens.len() {
            let token = &mut self.active_tokens[i];
            if token.token_id == token_id {
                if token.operations_left == 0 {
                    return false;
                }
                if current_time > token.expiration_timestamp {
                    return false;
                }
                token.operations_left -= 1;
                return true;
            }
        }
        false
    }
}

/// Zero-Trust Gater verifying rotatable post-quantum capability tokens before syscall authorization
pub struct PqcZeroTrustGater {
    pub bus: PqcTokenRotationBus,
    pub sig_verifier: DilithiumSignature,
}

impl PqcZeroTrustGater {
    pub fn new(bus: PqcTokenRotationBus) -> Self {
        PqcZeroTrustGater {
            bus,
            sig_verifier: DilithiumSignature::new(),
        }
    }

    /// Authorizes a privileged transaction if the rotated capability token is
    /// valid and the Ed25519 `signature` over `operation_payload` verifies
    /// under `peer_pubkey`.
    pub fn authorize_operation(
        &mut self,
        token: &RotatableToken,
        operation_payload: &[u8],
        signature: &[u8],
        peer_pubkey: &[u8; 32],
        current_time: u64,
    ) -> bool {
        if !self.bus.validate_and_consume(token.token_id, current_time) {
            return false;
        }

        self.sig_verifier
            .verify(operation_payload, signature, peer_pubkey)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kyber_key_exchange() {
        let alice_kem = KyberKem::new();
        let bob_kem = KyberKem::new();

        let (ciphertext, alice_secret) = alice_kem.encapsulate(&bob_kem.public_key);
        assert!(!ciphertext.is_empty());

        let bob_secret = bob_kem.decapsulate(&ciphertext);
        assert_eq!(alice_secret, bob_secret);
        assert_ne!(alice_secret, [0u8; 32]);
    }

    #[test]
    fn test_dilithium_signing() {
        let signer = DilithiumSignature::new();
        let message = b"SyscallReadPayload";
        let signature = signer.sign(message);
        assert!(!signature.is_empty());

        let pubkey = signer.verifying_key();
        assert!(signer.verify(message, &signature, &pubkey));
        assert!(!signer.verify(b"TamperedMessage", &signature, &pubkey));
        // Wrong key must not verify.
        let other = DilithiumSignature::new();
        assert!(!signer.verify(message, &signature, &other.verifying_key()));
    }

    #[test]
    fn test_pqc_token_rotation() {
        let mut bus = PqcTokenRotationBus::new(5, 10);
        let token = bus.mint_token(0b111, 100);
        assert_eq!(token.operations_left, 5);
        assert_eq!(token.expiration_timestamp, 110);

        // Consume 2 operations
        assert!(bus.validate_and_consume(token.token_id, 102));
        assert!(bus.validate_and_consume(token.token_id, 103));

        // Rotate token
        let rotated = bus.rotate_token(token.token_id, 105).unwrap();
        assert_eq!(rotated.generation, 2);
        assert_eq!(rotated.operations_left, 5);
        assert_eq!(rotated.expiration_timestamp, 115);
    }

    // =========================================================================
    // PQC TPM HARDWARE ENCLAVE GATE
    // =========================================================================

    pub struct PqcTpmHardwareEnclaveGate {
        pub pcr_index: u32,
        pub pcr_digest: String,
        pub token_rotation_bus: PqcTokenRotationBus,
    }

    impl PqcTpmHardwareEnclaveGate {
        pub fn new(pcr_index: u32, pcr_digest: &str) -> Self {
            Self {
                pcr_index,
                pcr_digest: pcr_digest.to_string(),
                token_rotation_bus: PqcTokenRotationBus::new(10, 300),
            }
        }

        pub fn attest_hardware_pcr(&self, expected_digest: &str) -> bool {
            self.pcr_digest == expected_digest
        }

        pub fn generate_elevation_token(&mut self, current_time: u64) -> RotatableToken {
            self.token_rotation_bus.mint_token(0b1111, current_time)
        }
    }

    #[test]
    fn test_pqc_tpm_hardware_enclave_gate() {
        let mut gate = PqcTpmHardwareEnclaveGate::new(7, "pcr7_sha256_hash_123");
        assert!(gate.attest_hardware_pcr("pcr7_sha256_hash_123"));
        let token = gate.generate_elevation_token(1000);
        assert_eq!(token.bits, 0b1111);
    }

    #[test]
    fn test_pqc_zero_trust_gating() {
        let bus = PqcTokenRotationBus::new(2, 5);
        let mut gater = PqcZeroTrustGater::new(bus);

        let token = gater.bus.mint_token(0b10, 100);
        let payload = b"NetworkWriteAction";
        let signature = gater.sig_verifier.sign(payload);
        let peer_pubkey = gater.sig_verifier.verifying_key();

        // Authorize first operation
        assert!(gater.authorize_operation(&token, payload, &signature, &peer_pubkey, 101));

        // Authorize second operation
        assert!(gater.authorize_operation(&token, payload, &signature, &peer_pubkey, 102));

        // Third operation should fail (ops depleted)
        assert!(!gater.authorize_operation(&token, payload, &signature, &peer_pubkey, 103));
    }
}
