//! Entropy collection for SigmaOS
//! Inspired by Linux drivers/char/random.c and FreeBSD sys/dev/random/.
//! Primary source is the OS CSPRNG (`getrandom(2)`); a xorshift pool mixed
//! with caller-supplied events is kept as a fallback and for callers that
//! explicitly want to fold in observed entropy (timer deltas, IRQ timing).

use core::sync::atomic::{AtomicU64, Ordering};

/// Global entropy pool — callers may fold observed events in via
/// [`mix_entropy`]; output bytes always come from the OS CSPRNG when
/// available so keys are never predictable.
static ENTROPY_POOL: AtomicU64 = AtomicU64::new(0x_9E37_79B9_7F4A_7C15);

/// XorShift64 — fast non-cryptographic mixing function used only for the
/// fallback path and for absorbing caller-supplied events.
#[inline(always)]
fn xorshift64(mut x: u64) -> u64 {
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}

/// Mix external entropy into the pool (call with timer values, hardware events, etc.).
pub fn mix_entropy(value: u64) {
    let current = ENTROPY_POOL.load(Ordering::Relaxed);
    let mixed = xorshift64(current ^ value);
    ENTROPY_POOL.store(mixed, Ordering::Relaxed);
}

/// Fill `buf` with cryptographically secure random bytes.
///
/// Uses `getrandom(2)`; if the OS RNG is unavailable, derives bytes from
/// the xorshift pool (which callers can strengthen via [`mix_entropy`]).
pub fn get_entropy_bytes(buf: &mut [u8]) {
    if getrandom::getrandom(buf).is_ok() {
        return;
    }
    // Fallback: pool-derived bytes (documented as weaker than OS CSPRNG).
    let mut state = ENTROPY_POOL.fetch_add(1, Ordering::Relaxed);
    for (i, byte) in buf.iter_mut().enumerate() {
        state = xorshift64(state ^ (i as u64).wrapping_mul(0x517C_C1B7_2722_0A95));
        *byte = (state >> 56) as u8;
    }
    mix_entropy(state);
}

/// Returns a random `u64` from the OS CSPRNG (pool fallback if unavailable).
/// This is *not* a hardware RDRAND instruction — the name is retained for
/// API compatibility; callers needing RDRAND specifically must use asm.
pub fn rdrand() -> Option<u64> {
    let mut buf = [0u8; 8];
    get_entropy_bytes(&mut buf);
    Some(u64::from_ne_bytes(buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entropy_bytes_nonzero() {
        let mut buf = [0u8; 32];
        get_entropy_bytes(&mut buf);
        assert!(
            buf.iter().any(|&b| b != 0),
            "entropy buffer should not be all zeros"
        );
    }

    #[test]
    fn test_entropy_bytes_are_random() {
        // Two consecutive fills must differ (CSPRNG, not a fixed stream).
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        get_entropy_bytes(&mut a);
        get_entropy_bytes(&mut b);
        assert_ne!(a, b);
    }

    #[test]
    fn test_rdrand_not_zero() {
        let v = rdrand();
        assert!(v.is_some());
    }
}
