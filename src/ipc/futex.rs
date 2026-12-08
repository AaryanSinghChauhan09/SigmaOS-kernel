//! SigmaOS — Futex (Fast Userspace Mutex) Implementation
//! SPDX-License-Identifier: GPL-3.0-or-later
//! Inspired by Linux kernel futex implementation (futex.c)
//! Syscalls: futex(2) with FUTEX_WAIT, FUTEX_WAKE, FUTEX_REQUEUE

#![allow(dead_code)]

use core::sync::atomic::{AtomicU32, Ordering};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::vec::Vec;

// ── Error types ────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FutexError {
    /// Value at address did not match expected (EAGAIN)
    ValueMismatch,
    /// Wait timed out (ETIMEDOUT)
    TimedOut,
    /// Invalid arguments (EINVAL)
    InvalidArgs,
    /// Operation not supported
    NotSupported,
    /// Memory fault (EFAULT)
    Fault,
}

impl core::fmt::Display for FutexError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ValueMismatch => write!(f, "futex: value mismatch (EAGAIN)"),
            Self::TimedOut => write!(f, "futex: timed out (ETIMEDOUT)"),
            Self::InvalidArgs => write!(f, "futex: invalid arguments (EINVAL)"),
            Self::NotSupported => write!(f, "futex: operation not supported"),
            Self::Fault => write!(f, "futex: memory fault (EFAULT)"),
        }
    }
}

// ── FutexOp ───────────────────────────────────────────────────────────────────

/// Futex operations — mirrors Linux FUTEX_* constants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FutexOp {
    /// FUTEX_WAIT — sleep if *addr == val
    Wait,
    /// FUTEX_WAKE — wake up to count waiters
    Wake,
    /// FUTEX_REQUEUE — wake some, move rest to addr2
    Requeue,
    /// FUTEX_WAKE_OP — wake + conditional atomic operation
    WakeOp,
    /// FUTEX_WAIT_BITSET — wait with bitset mask
    WaitBitset,
    /// FUTEX_WAKE_BITSET — wake waiters matching bitset
    WakeBitset,
    /// FUTEX_WAIT_REQUEUE_PI — private wait-requeue for PI
    WaitRequeuePrivate,
}

impl FutexOp {
    /// Convert from raw u32 syscall argument
    pub fn from_raw(val: u32) -> Option<Self> {
        match val & 0x7F {
            0 => Some(Self::Wait),
            1 => Some(Self::Wake),
            3 => Some(Self::Requeue),
            5 => Some(Self::WakeOp),
            9 => Some(Self::WaitBitset),
            10 => Some(Self::WakeBitset),
            11 => Some(Self::WaitRequeuePrivate),
            _ => None,
        }
    }
}

// ── FutexKey ──────────────────────────────────────────────────────────────────

/// Unique key identifying a futex word in a process address space
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FutexKey {
    /// Address space / mm ID (0 = global for shared futexes)
    pub mm: u64,
    /// Virtual address of the futex word
    pub address: u64,
    /// Whether this is a private (process-local) futex
    pub private: bool,
}

impl FutexKey {
    pub fn new(mm: u64, address: u64, private: bool) -> Self {
        Self {
            mm,
            address,
            private,
        }
    }

    /// For shared futexes the mm is zeroed so different processes can share
    pub fn shared(address: u64) -> Self {
        Self {
            mm: 0,
            address,
            private: false,
        }
    }

    pub fn private(mm: u64, address: u64) -> Self {
        Self {
            mm,
            address,
            private: true,
        }
    }
}

// ── FutexWaiter ───────────────────────────────────────────────────────────────

/// A task blocked on a futex
#[derive(Debug, Clone)]
pub struct FutexWaiter {
    /// ID of the blocked task
    pub task_id: u64,
    /// Expected value (the value that was in *addr when we went to sleep)
    pub value: u32,
    /// Bitset for FUTEX_WAIT_BITSET / FUTEX_WAKE_BITSET (0xFFFFFFFF = match all)
    pub bitset: u32,
    /// Optional absolute deadline in nanoseconds; None = block indefinitely
    pub timeout_ns: Option<u64>,
    /// True once this waiter has been woken
    pub woken: bool,
}

impl FutexWaiter {
    pub fn new(task_id: u64, value: u32, timeout_ns: Option<u64>) -> Self {
        Self {
            task_id,
            value,
            bitset: 0xFFFF_FFFF,
            timeout_ns,
            woken: false,
        }
    }

    pub fn with_bitset(mut self, bitset: u32) -> Self {
        self.bitset = bitset;
        self
    }
}

// ── Hash table bucket ─────────────────────────────────────────────────────────

const FUTEX_HASH_BUCKETS: usize = 256;

/// Per-waiter wakeup signal — a real blocking primitive.
/// The waiting thread parks on `cv` until `wake` sets `woken` and notifies.
#[derive(Debug)]
struct WaitSignal {
    woken: Mutex<bool>,
    cv: std::sync::Condvar,
}

impl WaitSignal {
    fn new() -> Self {
        Self {
            woken: Mutex::new(false),
            cv: std::sync::Condvar::new(),
        }
    }

    /// Block until woken or `timeout` elapses. Returns true if woken.
    fn wait(&self, timeout: Option<std::time::Duration>) -> bool {
        let mut woken = self.woken.lock().unwrap();
        loop {
            if *woken {
                return true;
            }
            match timeout {
                Some(d) => {
                    let (guard, wait_res) = self.cv.wait_timeout(woken, d).unwrap();
                    woken = guard;
                    if wait_res.timed_out() {
                        return *woken;
                    }
                }
                None => {
                    woken = self.cv.wait(woken).unwrap();
                }
            }
        }
    }

    fn wake(&self) {
        *self.woken.lock().unwrap() = true;
        self.cv.notify_one();
    }
}

/// A queued waiter plus its blocking signal handle.
#[derive(Debug)]
pub struct WaiterSlot {
    waiter: FutexWaiter,
    signal: Arc<WaitSignal>,
}

/// A single hash bucket containing waiters for one or more futex addresses
#[derive(Debug, Default)]
pub struct FutexBucket {
    /// Map from FutexKey → list of waiters
    pub waiters: HashMap<FutexKey, Vec<WaiterSlot>>,
}

impl FutexBucket {
    pub fn new() -> Self {
        Self {
            waiters: HashMap::new(),
        }
    }

    /// Add a waiter for the given key; returns its wakeup handle.
    pub fn add_waiter(&mut self, key: FutexKey, waiter: FutexWaiter) -> Arc<WaitSignal> {
        let signal = Arc::new(WaitSignal::new());
        self.waiters.entry(key).or_default().push(WaiterSlot {
            waiter,
            signal: Arc::clone(&signal),
        });
        signal
    }

    /// Wake up to `count` waiters matching `bitset`; return number woken.
    /// Each woken waiter's condvar is notified so blocked threads resume.
    pub fn wake(&mut self, key: &FutexKey, count: u32, bitset: u32) -> u32 {
        let mut woken = 0u32;
        let mut signals = Vec::new();
        if let Some(list) = self.waiters.get_mut(key) {
            for slot in list.iter_mut() {
                if woken >= count {
                    break;
                }
                let w = &mut slot.waiter;
                if !w.woken && (w.bitset & bitset) != 0 {
                    w.woken = true;
                    signals.push(Arc::clone(&slot.signal));
                    woken += 1;
                }
            }
            list.retain(|s| !s.waiter.woken);
        }
        for sig in signals {
            sig.wake();
        }
        woken
    }

    /// Drain up to `count` waiters from `key` into another bucket/key
    pub fn requeue(
        &mut self,
        from: &FutexKey,
        to: &FutexKey,
        wake_count: u32,
        requeue_count: u32,
        dest: &mut FutexBucket,
    ) -> (u32, u32) {
        let mut woken = 0u32;
        let mut requeued = 0u32;

        if let Some(list) = self.waiters.get_mut(from) {
            // Wake first `wake_count`
            let mut signals = Vec::new();
            for slot in list.iter_mut() {
                if woken >= wake_count {
                    break;
                }
                if !slot.waiter.woken {
                    slot.waiter.woken = true;
                    signals.push(Arc::clone(&slot.signal));
                    woken += 1;
                }
            }
            list.retain(|s| !s.waiter.woken);
            for sig in signals {
                sig.wake();
            }

            // Requeue next `requeue_count` to dest bucket
            let mut to_move = Vec::new();
            for _ in 0..requeue_count {
                if list.is_empty() {
                    break;
                }
                to_move.push(list.remove(0));
                requeued += 1;
            }
            dest.waiters.entry(to.clone()).or_default().extend(to_move);
        }
        (woken, requeued)
    }
}

// ── FutexHashTable ────────────────────────────────────────────────────────────

/// Global futex hash table: 256 buckets, each guarded by its own Mutex
pub struct FutexHashTable {
    buckets: Vec<Arc<Mutex<FutexBucket>>>,
}

impl FutexHashTable {
    pub fn new() -> Self {
        let mut buckets = Vec::with_capacity(FUTEX_HASH_BUCKETS);
        for _ in 0..FUTEX_HASH_BUCKETS {
            buckets.push(Arc::new(Mutex::new(FutexBucket::new())));
        }
        Self { buckets }
    }

    /// Hash a FutexKey to a bucket index
    pub fn hash(&self, key: &FutexKey) -> usize {
        // Simple multiplicative hash of address + mm
        let h = key.address.wrapping_mul(0x9e37_79b9_7f4a_7c15)
            ^ key.mm.wrapping_mul(0x6c62_272e_07bb_0142);
        (h as usize) & (FUTEX_HASH_BUCKETS - 1)
    }

    /// Get bucket arc for a key
    pub fn bucket(&self, key: &FutexKey) -> Arc<Mutex<FutexBucket>> {
        Arc::clone(&self.buckets[self.hash(key)])
    }
}

impl Default for FutexHashTable {
    fn default() -> Self {
        Self::new()
    }
}

// ── Public Futex API ──────────────────────────────────────────────────────────

/// futex_wait — atomically verifies `*addr == val`, enqueues the caller,
/// then blocks on a real condvar until `futex_wake`/`futex_requeue`
/// delivers the wakeup or `timeout_ns` elapses.
///
/// `timeout_ns` is a relative timeout in nanoseconds (None = forever).
///
/// Returns:
/// * `Ok(())` — woken normally
/// * `Err(FutexError::ValueMismatch)` — *addr != val at wait time
/// * `Err(FutexError::TimedOut)` — timeout expired
pub fn futex_wait(
    table: &FutexHashTable,
    key: FutexKey,
    addr: &AtomicU32,
    val: u32,
    task_id: u64,
    timeout_ns: Option<u64>,
) -> Result<(), FutexError> {
    // Atomic check: EAGAIN if the value already changed
    if addr.load(Ordering::Acquire) != val {
        return Err(FutexError::ValueMismatch);
    }

    let timeout = timeout_ns.map(std::time::Duration::from_nanos);
    let bucket = table.bucket(&key);
    let signal = {
        let mut b = bucket.lock().unwrap();
        let waiter = FutexWaiter::new(task_id, val, timeout_ns);
        b.add_waiter(key.clone(), waiter)
    };

    // Narrow the lost-wakeup window: if the value changed between the
    // first check and enqueue, remove ourselves and report EAGAIN.
    // (A fully race-free check would require the word and queue under one
    // lock, as the kernel does with the mm — documented limitation.)
    if addr.load(Ordering::Acquire) != val {
        let mut b = bucket.lock().unwrap();
        if let Some(list) = b.waiters.get_mut(&key) {
            list.retain(|s| s.waiter.task_id != task_id || s.waiter.value != val);
        }
        return Err(FutexError::ValueMismatch);
    }

    if signal.wait(timeout) {
        return Ok(());
    }
    // Timed out — remove our waiter slot if still queued.
    let mut b = bucket.lock().unwrap();
    if let Some(list) = b.waiters.get_mut(&key) {
        list.retain(|s| !Arc::ptr_eq(&s.signal, &signal));
    }
    Err(FutexError::TimedOut)
}

/// futex_wake — wakes up to `count` waiters on `key` (matching `bitset`).
///
/// Wakes up to `count` waiters on `addr` (matching `bitset`).
/// Returns the number of tasks actually woken.
pub fn futex_wake(table: &FutexHashTable, key: &FutexKey, count: u32, bitset: u32) -> u32 {
    let bucket = table.bucket(key);
    let mut b = bucket.lock().unwrap();
    b.wake(key, count, bitset)
}

/// futex_requeue — wakes `wake_count` waiters on `from_key`, then moves
///
/// Wakes `wake_count` waiters on `from_key`, then moves up to `requeue_count`
/// remaining waiters to `to_key`.
/// Returns (woken, requeued).
pub fn futex_requeue(
    table: &FutexHashTable,
    from_key: &FutexKey,
    to_key: &FutexKey,
    wake_count: u32,
    requeue_count: u32,
) -> (u32, u32) {
    // To avoid deadlock, lock both buckets in a consistent order.
    let from_idx = table.hash(from_key);
    let to_idx = table.hash(to_key);

    if from_idx == to_idx {
        // Same bucket — safe to lock once
        let bucket = table.bucket(from_key);
        let mut b = bucket.lock().unwrap();
        let mut dest_tmp = FutexBucket::new();
        let (woken, requeued) =
            b.requeue(from_key, to_key, wake_count, requeue_count, &mut dest_tmp);
        // Merge dest_tmp back into the same bucket
        for (k, mut v) in dest_tmp.waiters {
            b.waiters.entry(k).or_default().append(&mut v);
        }
        (woken, requeued)
    } else {
        // Different buckets
        let (lo, hi) = if from_idx < to_idx {
            (
                Arc::clone(&table.buckets[from_idx]),
                Arc::clone(&table.buckets[to_idx]),
            )
        } else {
            (
                Arc::clone(&table.buckets[to_idx]),
                Arc::clone(&table.buckets[from_idx]),
            )
        };
        let (mut lo_g, mut hi_g) = (lo.lock().unwrap(), hi.lock().unwrap());
        let (from_g, to_g) = if from_idx < to_idx {
            (&mut *lo_g, &mut *hi_g)
        } else {
            (&mut *hi_g, &mut *lo_g)
        };
        from_g.requeue(from_key, to_key, wake_count, requeue_count, to_g)
    }
}

/// Robust list entry — mirrors Linux robust_list
#[derive(Debug, Clone)]
pub struct RobustListEntry {
    pub lock_addr: u64,
    pub task_id: u64,
}

/// Process robust futex list — maintained by the kernel on behalf of userspace.
/// When a task dies, the kernel walks this list and marks each owned futex
/// with FUTEX_OWNER_DIED so other waiters can clean up.
#[derive(Debug, Default)]
pub struct RobustFutexList {
    entries: Vec<RobustListEntry>,
}

impl RobustFutexList {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a lock acquisition
    pub fn register(&mut self, lock_addr: u64, task_id: u64) {
        self.entries.push(RobustListEntry { lock_addr, task_id });
    }

    /// Deregister a lock release
    pub fn deregister(&mut self, lock_addr: u64, task_id: u64) {
        self.entries
            .retain(|e| !(e.lock_addr == lock_addr && e.task_id == task_id));
    }

    /// Handle process exit: mark all owned futexes with FUTEX_OWNER_DIED (bit 30)
    pub fn handle_exit(&self, atomics: &HashMap<u64, Arc<AtomicU32>>, dead_task: u64) {
        for entry in &self.entries {
            if entry.task_id == dead_task {
                if let Some(atom) = atomics.get(&entry.lock_addr) {
                    // Set FUTEX_OWNER_DIED bit and clear TID
                    atom.fetch_or(0x4000_0000, Ordering::Release);
                }
            }
        }
    }

    pub fn entries(&self) -> &[RobustListEntry] {
        &self.entries
    }
}

// ── Unit tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    fn make_table() -> FutexHashTable {
        FutexHashTable::new()
    }

    fn make_key(addr: u64) -> FutexKey {
        FutexKey::private(1, addr)
    }

    /// Wait until `n` waiters are queued on `key` (avoids wake-before-enqueue races).
    fn wait_for_waiters(table: &FutexHashTable, key: &FutexKey, n: usize) {
        for _ in 0..400 {
            let count = table
                .bucket(key)
                .lock()
                .unwrap()
                .waiters
                .get(key)
                .map(|v| v.len())
                .unwrap_or(0);
            if count >= n {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("timed out waiting for {n} futex waiters");
    }

    #[test]
    fn test_futex_wait_wake_basic() {
        let table = Arc::new(make_table());
        let atom = Arc::new(AtomicU32::new(0));
        let key = Arc::new(make_key(0x1000));

        std::thread::scope(|s| {
            let t = s.spawn(|| futex_wait(&table, (*key).clone(), &atom, 0, 42, None));
            wait_for_waiters(&table, &key, 1);
            assert_eq!(futex_wake(&table, &key, 1, 0xFFFF_FFFF), 1);
            assert!(t.join().unwrap().is_ok());

            // Second wake: no more waiters
            assert_eq!(futex_wake(&table, &key, 1, 0xFFFF_FFFF), 0);
        });
    }

    #[test]
    fn test_futex_wait_value_mismatch() {
        let table = make_table();
        let atom = AtomicU32::new(99); // does NOT match expected val=0
        let key = make_key(0x2000);
        let res = futex_wait(&table, key, &atom, 0, 1, None);
        assert_eq!(res, Err(FutexError::ValueMismatch));
    }

    #[test]
    fn test_futex_wait_timeout() {
        let table = make_table();
        let atom = AtomicU32::new(0);
        let key = make_key(0x2500);
        let start = std::time::Instant::now();
        let res = futex_wait(&table, key, &atom, 0, 1, Some(50_000_000)); // 50ms
        assert_eq!(res, Err(FutexError::TimedOut));
        assert!(start.elapsed() >= std::time::Duration::from_millis(40));
    }

    #[test]
    fn test_futex_wake_multiple() {
        let table = Arc::new(make_table());
        let atom = Arc::new(AtomicU32::new(0));
        let key = Arc::new(make_key(0x3000));

        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for tid in 1..=3u64 {
                let (t, a, k) = (Arc::clone(&table), Arc::clone(&atom), Arc::clone(&key));
                handles.push(s.spawn(move || futex_wait(&t, (*k).clone(), &a, 0, tid, None)));
            }
            wait_for_waiters(&table, &key, 3);
            // Wake only 2
            assert_eq!(futex_wake(&table, &key, 2, 0xFFFF_FFFF), 2);
            for h in handles.drain(..2) {
                assert!(h.join().unwrap().is_ok());
            }
            // One still waiting
            assert_eq!(futex_wake(&table, &key, 10, 0xFFFF_FFFF), 1);
            assert!(handles.pop().unwrap().join().unwrap().is_ok());
        });
    }

    #[test]
    fn test_futex_requeue() {
        let table = Arc::new(make_table());
        let atom = Arc::new(AtomicU32::new(0));
        let key1 = Arc::new(make_key(0x4000));
        let key2 = Arc::new(make_key(0x5000));

        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for tid in 1..=4u64 {
                let (t, a, k) = (Arc::clone(&table), Arc::clone(&atom), Arc::clone(&key1));
                handles.push(s.spawn(move || futex_wait(&t, (*k).clone(), &a, 0, tid, None)));
            }
            wait_for_waiters(&table, &key1, 4);
            // Wake 1, requeue 2 to key2
            let (woken, requeued) = futex_requeue(&table, &key1, &key2, 1, 2);
            assert_eq!(woken, 1);
            assert_eq!(requeued, 2);
            assert!(handles.remove(0).join().unwrap().is_ok());

            // 1 still on key1
            assert_eq!(futex_wake(&table, &key1, 10, 0xFFFF_FFFF), 1);
            // 2 moved to key2
            assert_eq!(futex_wake(&table, &key2, 10, 0xFFFF_FFFF), 2);
            for h in handles {
                assert!(h.join().unwrap().is_ok());
            }
        });
    }

    #[test]
    fn test_robust_list_owner_died() {
        let mut rlist = RobustFutexList::new();
        let atom = Arc::new(AtomicU32::new(1)); // TID=1 owns it
        let addr = 0xDEAD_BEEF_u64;

        rlist.register(addr, 1);

        let mut atomics = HashMap::new();
        atomics.insert(addr, Arc::clone(&atom));

        rlist.handle_exit(&atomics, 1);

        // FUTEX_OWNER_DIED bit should be set
        assert!(atom.load(Ordering::Relaxed) & 0x4000_0000 != 0);
    }

    #[test]
    fn test_futex_op_from_raw() {
        assert_eq!(FutexOp::from_raw(0), Some(FutexOp::Wait));
        assert_eq!(FutexOp::from_raw(1), Some(FutexOp::Wake));
        assert_eq!(FutexOp::from_raw(3), Some(FutexOp::Requeue));
        assert_eq!(FutexOp::from_raw(128), Some(FutexOp::Wait)); // bit 7 is PRIVATE flag
        assert_eq!(FutexOp::from_raw(99), None);
    }
}
