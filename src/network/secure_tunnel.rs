//! SigmaOS secure peer tunnel.
//!
//! Real cryptography only:
//! - X25519 (Curve25519) ephemeral + static Diffie-Hellman for forward secrecy
//! - Ed25519 identity signatures binding ephemeral keys to long-term identities
//! - ChaCha20-Poly1305 AEAD for record protection
//! - SHA-256 transcript binding for session-key derivation
//!
//! This is a classical (non-post-quantum) construction. Sessions derive keys
//! from three DH components (ephemeral-ephemeral, static-ephemeral in both
//! directions) plus the handshake transcript, and reject replayed or forged
//! records via monotonic counters and AEAD authentication.

use std::collections::BTreeMap;
use std::format;
use std::string::{String, ToString};
use std::vec::Vec;

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key as AeadKey, Nonce as AeadNonce};
use curve25519_dalek::montgomery::MontgomeryPoint;
use ed25519_dalek::{Signature as EdSignature, Signer, SigningKey, Verifier, VerifyingKey};
use sha2::{Digest, Sha256};

// ─── X25519 key exchange ─────────────────────────────────────────────────────

/// An X25519 keypair. `secret` is the clamped scalar; `public` is its
/// u-coordinate on Curve25519.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X25519Keypair {
    pub public: [u8; 32],
    pub secret: [u8; 32],
}

/// RFC 7748 scalar clamping for X25519.
fn clamp_scalar(mut scalar: [u8; 32]) -> [u8; 32] {
    scalar[0] &= 248;
    scalar[31] &= 127;
    scalar[31] |= 64;
    scalar
}

fn scalar_mult_base(scalar: &[u8; 32]) -> [u8; 32] {
    MontgomeryPoint::mul_base_clamped(*scalar).to_bytes()
}

fn scalar_mult(peer_public: &[u8; 32], scalar: &[u8; 32]) -> [u8; 32] {
    MontgomeryPoint(*peer_public).mul_clamped(*scalar).to_bytes()
}

/// Deterministic X25519 keypair from a 32-byte seed (clamped per RFC 7748).
pub fn x25519_keypair_from_seed(seed: &[u8; 32]) -> X25519Keypair {
    let secret = clamp_scalar(*seed);
    let public = scalar_mult_base(&secret);
    X25519Keypair { public, secret }
}

/// X25519 shared secret: `x25519(our_secret, peer_public)`.
pub fn x25519_shared(secret: &[u8; 32], peer_public: &[u8; 32]) -> [u8; 32] {
    scalar_mult(peer_public, secret)
}

// ─── Ed25519 identity signatures ─────────────────────────────────────────────

/// Ed25519 signing identity derived from a 32-byte seed.
pub struct Ed25519Identity {
    signing: SigningKey,
    verifying: VerifyingKey,
}

impl Ed25519Identity {
    /// Deterministic identity from a 32-byte seed.
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let signing = SigningKey::from_bytes(seed);
        let verifying = signing.verifying_key();
        Ed25519Identity { signing, verifying }
    }

    pub fn verifying_key_bytes(&self) -> [u8; 32] {
        self.verifying.to_bytes()
    }

    /// Sign `message`; returns the 64-byte Ed25519 signature.
    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        self.signing.sign(message).to_bytes()
    }

    /// Verify a 64-byte Ed25519 signature under `verifying`.
    pub fn verify(verifying: &[u8; 32], message: &[u8], signature: &[u8; 64]) -> bool {
        let Ok(vk) = VerifyingKey::from_bytes(verifying) else {
            return false;
        };
        let Ok(sig) = EdSignature::from_slice(signature) else {
            return false;
        };
        vk.verify(message, &sig).is_ok()
    }
}

// ─── Session state ───────────────────────────────────────────────────────────

/// State of a secure tunnel handshake session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionState {
    /// No handshake initiated.
    Idle,
    /// Ephemeral key sent, awaiting peer response.
    AwaitingResponse,
    /// Handshake complete, session keys established.
    Established,
    /// Session expired or terminated.
    Expired,
}

/// A single secure tunnel session with one peer.
#[derive(Debug, Clone)]
pub struct TunnelSession {
    /// Unique peer ID.
    pub peer_id: u32,
    /// Our ephemeral X25519 keypair for this session.
    pub local_ephemeral: X25519Keypair,
    /// Peer's static X25519 public key (from initiate_handshake).
    pub peer_static_x25519: [u8; 32],
    /// Peer's Ed25519 verifying key.
    pub peer_verifying: [u8; 32],
    /// Peer's ephemeral public key once received.
    pub peer_ephemeral_public: Option<[u8; 32]>,
    /// Derived session key (32 bytes).
    pub session_key: [u8; 32],
    /// Send counter (nonce uniqueness + replay protection).
    pub send_counter: u64,
    /// Highest received counter (anti-replay).
    pub recv_counter: u64,
    /// Current session state.
    pub state: SessionState,
    /// Session creation timestamp (nanoseconds since UNIX_EPOCH).
    pub created_at_ns: u64,
    /// Endpoint string (informational).
    pub endpoint: String,
}

// ─── Tunnel manager ──────────────────────────────────────────────────────────

/// SigmaOS secure tunnel manager.
///
/// Handshake (both peers run the same two steps):
/// 1. `initiate_handshake` generates an ephemeral X25519 keypair and returns
///    the public key; the peer's static X25519 public and Ed25519 verifying
///    key are recorded.
/// 2. `sign_ephemeral` produces an Ed25519 signature over our ephemeral
///    public key; `complete_handshake` verifies the peer's signature over
///    their ephemeral public key, then derives the session key from
///    DH(eph_eph) || DH(static_eph) || DH(eph_static) || transcript.
pub struct SecureTunnel {
    /// Active sessions indexed by peer ID.
    sessions: BTreeMap<u32, TunnelSession>,
    /// Local long-term Ed25519 identity.
    local_identity: Ed25519Identity,
    /// Local static X25519 keypair.
    local_static_x25519: X25519Keypair,
    /// Tunnel statistics.
    pub stats: TunnelStats,
}

/// Secure tunnel statistics.
#[derive(Debug, Clone, Default)]
pub struct TunnelStats {
    pub handshakes_initiated: u64,
    pub handshakes_completed: u64,
    pub packets_encrypted: u64,
    pub packets_decrypted: u64,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub replay_attacks_blocked: u64,
    pub auth_failures: u64,
}

impl SecureTunnel {
    /// Create a tunnel with a deterministic local identity from `identity_seed`.
    pub fn new(identity_seed: [u8; 32]) -> Self {
        let identity_material = Sha256::digest(b"sigmaos-tunnel-identity");
        let mut ed_seed = [0u8; 32];
        ed_seed.copy_from_slice(
            &Sha256::digest([&identity_material[..], &identity_seed[..]].concat()).as_slice()[..32],
        );
        let mut x_seed = [0u8; 32];
        x_seed.copy_from_slice(
            &Sha256::digest([&b"sigmaos-tunnel-x25519"[..], &ed_seed[..]].concat()).as_slice()
                [..32],
        );
        SecureTunnel {
            sessions: BTreeMap::new(),
            local_identity: Ed25519Identity::from_seed(&ed_seed),
            local_static_x25519: x25519_keypair_from_seed(&x_seed),
            stats: TunnelStats::default(),
        }
    }

    /// Local Ed25519 verifying key (identity).
    pub fn local_public_key(&self) -> [u8; 32] {
        self.local_identity.verifying_key_bytes()
    }

    /// Local static X25519 public key.
    pub fn local_x25519_public(&self) -> [u8; 32] {
        self.local_static_x25519.public
    }

    /// Sign `message` with the local identity key.
    pub fn sign_with_identity(&self, message: &[u8]) -> [u8; 64] {
        self.local_identity.sign(message)
    }

    fn now_ns() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0)
    }

    // ── Handshake ─────────────────────────────────────────────────────────

    /// Initiate a handshake with a peer.
    ///
    /// `peer_x25519_public` is the peer's static X25519 public key;
    /// `peer_verifying` is the peer's Ed25519 verifying key.
    /// Returns our ephemeral public key to send to the peer.
    pub fn initiate_handshake(
        &mut self,
        peer_id: u32,
        peer_x25519_public: [u8; 32],
        peer_verifying: [u8; 32],
        endpoint: &str,
        seed: [u8; 32],
    ) -> [u8; 32] {
        let ephemeral = x25519_keypair_from_seed(&seed);
        let eph_public = ephemeral.public;

        let session = TunnelSession {
            peer_id,
            local_ephemeral: ephemeral,
            peer_static_x25519: peer_x25519_public,
            peer_verifying,
            peer_ephemeral_public: None,
            session_key: [0u8; 32],
            send_counter: 0,
            recv_counter: 0,
            state: SessionState::AwaitingResponse,
            created_at_ns: Self::now_ns(),
            endpoint: String::from(endpoint),
        };

        self.sessions.insert(peer_id, session);
        self.stats.handshakes_initiated += 1;

        eph_public
    }

    /// Sign the stored ephemeral public key for `peer_id` with the tunnel's
    /// long-term Ed25519 identity. Send alongside the ephemeral public key.
    pub fn sign_ephemeral(&self, peer_id: u32) -> Option<[u8; 64]> {
        let session = self.sessions.get(&peer_id)?;
        if session.state != SessionState::AwaitingResponse {
            return None;
        }
        Some(self.local_identity.sign(&session.local_ephemeral.public))
    }

    /// Complete a handshake: verify the peer's Ed25519 signature over their
    /// ephemeral public key, then derive the session key.
    pub fn complete_handshake(
        &mut self,
        peer_id: u32,
        peer_ephemeral_public: &[u8; 32],
        peer_signature: &[u8; 64],
    ) -> bool {
        let session = match self.sessions.get_mut(&peer_id) {
            Some(s) => s,
            None => return false,
        };

        if !Ed25519Identity::verify(
            &session.peer_verifying,
            peer_ephemeral_public,
            peer_signature,
        ) {
            self.stats.auth_failures += 1;
            return false;
        }

        // Four DH components; each side can compute the same multiset:
        //   ee = eph_priv  × peer_eph_pub
        //   se = static_priv × peer_eph_pub   (= peer's es)
        //   es = eph_priv  × peer_static_pub (= peer's se)
        //   ss = static_priv × peer_static_pub
        // Sorting canonicalizes the multiset so both peers derive identically.
        let ee = x25519_shared(&session.local_ephemeral.secret, peer_ephemeral_public);
        let se = x25519_shared(&self.local_static_x25519.secret, peer_ephemeral_public);
        let es = x25519_shared(&session.local_ephemeral.secret, &session.peer_static_x25519);
        let ss = x25519_shared(&self.local_static_x25519.secret, &session.peer_static_x25519);
        let mut components = [ee, se, es, ss];
        components.sort();

        // Canonical transcript: sorted public keys so initiator/responder
        // serialize identically.
        let mut eph_pubs = [
            session.local_ephemeral.public,
            *peer_ephemeral_public,
        ];
        eph_pubs.sort();
        let mut static_pubs = [
            self.local_static_x25519.public,
            session.peer_static_x25519,
        ];
        static_pubs.sort();

        let mut transcript = Sha256::new();
        transcript.update(b"sigmaos-secure-tunnel-v1");
        transcript.update(eph_pubs[0]);
        transcript.update(eph_pubs[1]);
        transcript.update(static_pubs[0]);
        transcript.update(static_pubs[1]);
        transcript.update(peer_id.to_be_bytes());
        let transcript_hash = transcript.finalize();

        let mut key_material = Vec::with_capacity(160);
        for component in &components {
            key_material.extend_from_slice(component);
        }
        key_material.extend_from_slice(&transcript_hash);
        let final_key = Sha256::digest(&key_material);

        session.session_key.copy_from_slice(&final_key[..32]);
        session.peer_ephemeral_public = Some(*peer_ephemeral_public);
        session.state = SessionState::Established;
        self.stats.handshakes_completed += 1;

        true
    }

    // ── Record protection ─────────────────────────────────────────────────

    /// Per-record nonce: SHA-256(domain || key || counter)[..12].
    fn record_nonce(key: &[u8; 32], counter: u64) -> [u8; 12] {
        let mut h = Sha256::new();
        h.update(b"sigmaos-record-nonce");
        h.update(key);
        h.update(counter.to_be_bytes());
        let digest = h.finalize();
        let mut nonce = [0u8; 12];
        nonce.copy_from_slice(&digest[..12]);
        nonce
    }

    /// Encrypt a packet for a peer.
    ///
    /// Wire format: `[counter: 8B LE cleartext][ChaCha20-Poly1305 ciphertext||tag]`
    /// where the AEAD nonce is `record_nonce(session_key, counter)` and the
    /// AAD is the big-endian counter.
    pub fn encrypt_packet(&mut self, peer_id: u32, plaintext: &[u8]) -> Option<Vec<u8>> {
        let session = self.sessions.get_mut(&peer_id)?;
        if session.state != SessionState::Established {
            return None;
        }

        session.send_counter += 1;
        let counter = session.send_counter;
        let session_key = session.session_key;

        let cipher = ChaCha20Poly1305::new(AeadKey::from_slice(&session_key));
        let nonce_bytes = Self::record_nonce(&session_key, counter);
        let nonce = AeadNonce::from_slice(&nonce_bytes);
        let sealed = cipher
            .encrypt(
                nonce,
                Payload {
                    msg: plaintext,
                    aad: &counter.to_be_bytes(),
                },
            )
            .ok()?;

        let mut out = Vec::with_capacity(8 + sealed.len());
        out.extend_from_slice(&counter.to_le_bytes());
        out.extend_from_slice(&sealed);

        self.stats.packets_encrypted += 1;
        self.stats.bytes_sent += plaintext.len() as u64;
        Some(out)
    }

    /// Decrypt and authenticate a packet from a peer.
    pub fn decrypt_packet(&mut self, peer_id: u32, ciphertext: &[u8]) -> Option<Vec<u8>> {
        let session = self.sessions.get_mut(&peer_id)?;
        if session.state != SessionState::Established {
            return None;
        }
        if ciphertext.len() < 8 + 16 {
            return None;
        }

        let mut counter_bytes = [0u8; 8];
        counter_bytes.copy_from_slice(&ciphertext[..8]);
        let counter = u64::from_le_bytes(counter_bytes);

        // Anti-replay: strictly increasing counters only.
        if counter <= session.recv_counter {
            self.stats.replay_attacks_blocked += 1;
            return None;
        }

        let session_key = session.session_key;
        let cipher = ChaCha20Poly1305::new(AeadKey::from_slice(&session_key));
        let nonce_bytes = Self::record_nonce(&session_key, counter);
        let nonce = AeadNonce::from_slice(&nonce_bytes);
        let opened = cipher
            .decrypt(
                nonce,
                Payload {
                    msg: &ciphertext[8..],
                    aad: &counter.to_be_bytes(),
                },
            )
            .ok()?;

        session.recv_counter = counter;
        self.stats.packets_decrypted += 1;
        self.stats.bytes_received += opened.len() as u64;
        Some(opened)
    }

    // ── Session management ───────────────────────────────────────────────

    /// Whether a session is established for a peer.
    pub fn is_established(&self, peer_id: u32) -> bool {
        self.sessions
            .get(&peer_id)
            .map(|s| s.state == SessionState::Established)
            .unwrap_or(false)
    }

    /// Expire a session.
    pub fn expire_session(&mut self, peer_id: u32) {
        if let Some(session) = self.sessions.get_mut(&peer_id) {
            session.state = SessionState::Expired;
        }
    }

    /// Remove an expired or terminated session.
    pub fn remove_session(&mut self, peer_id: u32) {
        self.sessions.remove(&peer_id);
    }

    /// Number of established sessions.
    pub fn active_session_count(&self) -> usize {
        self.sessions
            .values()
            .filter(|s| s.state == SessionState::Established)
            .count()
    }

    /// Human-readable tunnel status.
    pub fn status(&self) -> String {
        format!(
            "SecureTunnel | {} sessions ({} established) | {} handshakes | {} pkts encrypted | {} pkts decrypted | {} replay blocks | {} auth failures",
            self.sessions.len(),
            self.active_session_count(),
            self.stats.handshakes_completed,
            self.stats.packets_encrypted,
            self.stats.packets_decrypted,
            self.stats.replay_attacks_blocked,
            self.stats.auth_failures
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seed(v: u8) -> [u8; 32] {
        [v; 32]
    }

    /// Runs a full two-peer handshake on a single session id; returns
    /// (alice, bob) whose session keys for `peer_id` match.
    fn established_pair() -> (SecureTunnel, SecureTunnel) {
        let mut alice = SecureTunnel::new(seed(0x11));
        let mut bob = SecureTunnel::new(seed(0x22));

        let alice_x = alice.local_x25519_public();
        let alice_ed = alice.local_public_key();
        let bob_x = bob.local_x25519_public();
        let bob_ed = bob.local_public_key();

        // Both sides initiate session 1, exchange ephemeral pubs + sigs,
        // then complete — keys must be identical.
        let a_eph = alice.initiate_handshake(1, bob_x, bob_ed, "10.0.0.2", seed(0x33));
        let a_sig = alice.sign_ephemeral(1).unwrap();
        let b_eph = bob.initiate_handshake(1, alice_x, alice_ed, "10.0.0.1", seed(0x44));
        let b_sig = bob.sign_ephemeral(1).unwrap();

        assert!(bob.complete_handshake(1, &a_eph, &a_sig));
        assert!(alice.complete_handshake(1, &b_eph, &b_sig));

        (alice, bob)
    }

    #[test]
    fn test_x25519_dh_symmetry() {
        let a = x25519_keypair_from_seed(&seed(0x01));
        let b = x25519_keypair_from_seed(&seed(0x02));
        let s1 = x25519_shared(&a.secret, &b.public);
        let s2 = x25519_shared(&b.secret, &a.public);
        assert_eq!(s1, s2);
        assert_ne!(s1, [0u8; 32]);
    }

    #[test]
    fn test_ed25519_sign_verify() {
        let id = Ed25519Identity::from_seed(&seed(0xAB));
        let msg = b"sigmaos secure tunnel handshake";
        let sig = id.sign(msg);
        let vk = id.verifying_key_bytes();
        assert!(Ed25519Identity::verify(&vk, msg, &sig));
        assert!(!Ed25519Identity::verify(&vk, b"tampered", &sig));
    }

    #[test]
    fn test_handshake_derives_matching_session_keys() {
        let (alice, bob) = established_pair();
        let a_key = alice.sessions.get(&1).unwrap().session_key;
        let b_key = bob.sessions.get(&1).unwrap().session_key;
        assert_eq!(a_key, b_key, "session keys must match for the same pairing");
        assert_ne!(a_key, [0u8; 32]);
        assert!(alice.is_established(1));
        assert!(bob.is_established(1));
    }

    #[test]
    fn test_record_roundtrip_between_peers() {
        let (mut alice, mut bob) = established_pair();
        let plaintext = b"hello secure tunnel";
        let sealed = alice.encrypt_packet(1, plaintext).expect("encrypt");
        let opened = bob.decrypt_packet(1, &sealed).expect("decrypt");
        assert_eq!(opened, plaintext);
        assert_eq!(alice.stats.packets_encrypted, 1);
        assert_eq!(bob.stats.packets_decrypted, 1);
    }

    #[test]
    fn test_bidirectional_records() {
        let (mut alice, mut bob) = established_pair();
        let a_sealed = alice.encrypt_packet(1, b"a->b").expect("encrypt");
        assert_eq!(bob.decrypt_packet(1, &a_sealed).unwrap(), b"a->b");
        let b_sealed = bob.encrypt_packet(1, b"b->a").expect("encrypt");
        assert_eq!(alice.decrypt_packet(1, &b_sealed).unwrap(), b"b->a");
    }

    #[test]
    fn test_replay_and_forgery_rejected() {
        let (mut alice, mut bob) = established_pair();
        let sealed = alice.encrypt_packet(1, b"once").expect("encrypt");
        assert!(bob.decrypt_packet(1, &sealed).is_some());
        // Replay the same record — counter not increasing.
        assert!(bob.decrypt_packet(1, &sealed).is_none());
        assert_eq!(bob.stats.replay_attacks_blocked, 1);

        // Tampered ciphertext fails AEAD.
        let mut bad = alice.encrypt_packet(1, b"two").expect("encrypt");
        let last = bad.len() - 1;
        bad[last] ^= 0x01;
        assert!(bob.decrypt_packet(1, &bad).is_none());
    }

    #[test]
    fn test_handshake_rejects_forged_signature() {
        let mut alice = SecureTunnel::new(seed(0x11));
        let mut bob = SecureTunnel::new(seed(0x22));
        let bob_x = bob.local_x25519_public();
        let bob_ed = bob.local_public_key();

        let eph = alice.initiate_handshake(7, bob_x, bob_ed, "ep", seed(0x33));
        // Bob must have a pending session for peer 7 before completing.
        let _ = bob.initiate_handshake(
            7,
            alice.local_x25519_public(),
            alice.local_public_key(),
            "ep",
            seed(0x34),
        );
        let forged = Ed25519Identity::from_seed(&seed(0xFF)).sign(&eph);
        assert!(!bob.complete_handshake(7, &eph, &forged));
        assert_eq!(bob.stats.auth_failures, 1);
        assert!(!bob.is_established(7));
    }

    #[test]
    fn test_session_stats() {
        let tunnel = SecureTunnel::new(seed(0x10));
        let status = tunnel.status();
        assert!(status.contains("SecureTunnel"));
        assert!(status.contains("0 sessions"));
    }
}
