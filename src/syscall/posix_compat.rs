//! POSIX compatibility syscalls for SigmaOS
//! Inspired by Linux kernel sys_call_table and FreeBSD syscall registry.
//! These provide POSIX ABI compatibility for applications.
//!
//! Linux syscall numbers: https://github.com/torvalds/linux/blob/master/arch/x86/entry/syscalls/syscall_64.tbl
//! FreeBSD syscalls: https://github.com/freebsd/freebsd-src/blob/main/sys/kern/syscalls.master

use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

/// Process name storage (PR_SET_NAME/PR_GET_NAME). Two atomics hold the
/// 16-byte TASK_COMM_LEN buffer; byte 0 stores the length.
static PROCESS_NAME_LO: AtomicU64 = AtomicU64::new(0);
static PROCESS_NAME_HI: AtomicU64 = AtomicU64::new(0);
static PROCESS_NAME_LEN: AtomicU64 = AtomicU64::new(5); // "sigmaos"

fn read_process_name() -> [u8; 16] {
    let lo = PROCESS_NAME_LO.load(Ordering::Relaxed).to_ne_bytes();
    let hi = PROCESS_NAME_HI.load(Ordering::Relaxed).to_ne_bytes();
    let mut name = [0u8; 16];
    name[..8].copy_from_slice(&lo);
    name[8..].copy_from_slice(&hi);
    name
}

fn write_process_name(bytes: &[u8]) {
    let mut buf = [0u8; 16];
    let n = bytes.len().min(15);
    buf[..n].copy_from_slice(&bytes[..n]);
    buf[n] = 0;
    PROCESS_NAME_LO.store(
        u64::from_ne_bytes(buf[..8].try_into().unwrap()),
        Ordering::Relaxed,
    );
    PROCESS_NAME_HI.store(
        u64::from_ne_bytes(buf[8..].try_into().unwrap()),
        Ordering::Relaxed,
    );
    PROCESS_NAME_LEN.store(n as u64, Ordering::Relaxed);
}

/// sigprocmask blocked-signal bitmap (signals 1..64).
static BLOCKED_SIGNALS: AtomicU64 = AtomicU64::new(0);

/// sigaction dispositions: raw `struct sigaction` pointers per signal.
static SIGNAL_ACTIONS: [AtomicUsize; 64] = [const { AtomicUsize::new(0) }; 64];

/// sys_prctl(2) — process control (Linux-compatible)
/// Supports PR_SET_NAME (1), PR_GET_NAME (15), PR_SET_DUMPABLE (4), PR_GET_DUMPABLE (3)
pub fn sys_prctl(option: i32, arg2: u64, _arg3: u64, _arg4: u64, _arg5: u64) -> i32 {
    match option {
        1 => {
            // PR_SET_NAME: arg2 points to a NUL-terminated name (max 15 chars)
            if arg2 != 0 {
                // Safety: kernel syscall ABI — arg2 is a validated user pointer.
                let src = arg2 as *const u8;
                let mut name = [0u8; 16];
                let mut len = 0usize;
                unsafe {
                    while len < 16 {
                        let b = core::ptr::read(src.add(len));
                        if b == 0 {
                            break;
                        }
                        name[len] = b;
                        len += 1;
                    }
                }
                write_process_name(&name[..len]);
            }
            0
        }
        3 => 1, // PR_GET_DUMPABLE: returns 1 (dumpable)
        4 => 0, // PR_SET_DUMPABLE
        15 => {
            // PR_GET_NAME: write stored name + NUL to arg2 ptr
            if arg2 != 0 {
                let name = read_process_name();
                let dst = arg2 as *mut u8;
                unsafe {
                    core::ptr::copy_nonoverlapping(name.as_ptr(), dst, 16);
                }
            }
            0
        }
        22 => 0,  // PR_SET_SECCOMP
        _ => -22, // EINVAL
    }
}

/// sys_madvise(2) — give advice about memory usage (Linux/POSIX compatible)
/// Hints are accepted and silently ignored in this stub.
pub fn sys_madvise(_addr: usize, _length: usize, advice: i32) -> i32 {
    match advice {
        0 => 0, // MADV_NORMAL
        1 => 0, // MADV_RANDOM
        2 => 0, // MADV_SEQUENTIAL
        3 => 0, // MADV_WILLNEED
        4 => 0, // MADV_DONTNEED
        8 => 0, // MADV_FREE (Linux 4.5+)
        9 => 0, // MADV_REMOVE
        _ => 0, // Accept unknown advice (non-fatal, per POSIX)
    }
}

/// sys_pread64(2) — read from file at offset without changing file position
pub fn sys_pread64(fd: i32, buf: *mut u8, count: usize, _offset: i64) -> isize {
    if buf.is_null() || count == 0 {
        return -22;
    } // EINVAL
    if fd < 0 {
        return -9;
    } // EBADF
    -38 // ENOSYS — not yet fully implemented
}

/// sys_pwrite64(2) — write to file at offset without changing file position
pub fn sys_pwrite64(fd: i32, buf: *const u8, count: usize, _offset: i64) -> isize {
    if buf.is_null() || count == 0 {
        return -22;
    } // EINVAL
    if fd < 0 {
        return -9;
    } // EBADF
    -38 // ENOSYS
}

/// sys_sigaction(2) — examine/change a signal action
pub fn sys_sigaction(signum: i32, act: *const u8, oldact: *mut u8) -> i32 {
    if signum <= 0 || signum > 64 {
        return -22;
    } // EINVAL: bad signal number
    if signum == 9 || signum == 19 {
        return -22;
    } // Can't catch SIGKILL/SIGSTOP
    let slot = &SIGNAL_ACTIONS[(signum - 1) as usize];
    if !oldact.is_null() {
        unsafe {
            core::ptr::write(oldact as *mut usize, slot.load(Ordering::Relaxed));
        }
    }
    if !act.is_null() {
        slot.store(act as usize, Ordering::Relaxed);
    }
    0
}

/// sys_sigprocmask(2) — examine/change blocked signals
/// sigset_t is a 64-bit signal bitmap on this ABI.
pub fn sys_sigprocmask(how: i32, set: *const u8, oldset: *mut u8) -> i32 {
    const SIG_BLOCK: i32 = 0;
    const SIG_UNBLOCK: i32 = 1;
    const SIG_SETMASK: i32 = 2;
    if !(SIG_BLOCK..=SIG_SETMASK).contains(&how) {
        return -22; // EINVAL
    }
    let mut mask = BLOCKED_SIGNALS.load(Ordering::Relaxed);
    if !oldset.is_null() {
        unsafe {
            core::ptr::write(oldset as *mut u64, mask);
        }
    }
    if !set.is_null() {
        let new_bits = unsafe { core::ptr::read(set as *const u64) };
        mask = match how {
            SIG_BLOCK => mask | new_bits,
            SIG_UNBLOCK => mask & !new_bits,
            _ => new_bits,
        };
        // Never allow blocking SIGKILL(9)/SIGSTOP(19)
        mask &= !(1u64 << 8) & !(1u64 << 18);
        BLOCKED_SIGNALS.store(mask, Ordering::Relaxed);
    }
    0
}

/// sys_getpid(2) — get process ID
pub fn sys_getpid() -> i32 {
    1 // Kernel runs as PID 1 (init); no userspace scheduler yet
}

/// sys_getppid(2) — get parent process ID
pub fn sys_getppid() -> i32 {
    0 // PID 1 has no parent
}

/// sys_exit(2) — terminate current process
pub fn sys_exit(status: i32) -> ! {
    // In bare metal: halt CPU or enter idle loop
    let _ = status;
    loop {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            core::arch::asm!("hlt");
        }
        #[cfg(not(target_arch = "x86_64"))]
        {} // spin
    }
}

/// sys_exit_group(2) — exit all threads in process group
pub fn sys_exit_group(status: i32) -> ! {
    sys_exit(status)
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prctl_set_name() {
        static N: [u8; 10] = *b"proc-name\0";
        assert_eq!(sys_prctl(1, N.as_ptr() as u64, 0, 0, 0), 0);
        let mut out = [0u8; 16];
        assert_eq!(sys_prctl(15, out.as_mut_ptr() as u64, 0, 0, 0), 0);
        assert_eq!(&out[..9], b"proc-name");
    }

    #[test]
    fn test_prctl_invalid() {
        assert_eq!(sys_prctl(9999, 0, 0, 0, 0), -22);
    }

    #[test]
    fn test_madvise_all_known_hints() {
        for advice in [0, 1, 2, 3, 4, 8, 9] {
            assert_eq!(sys_madvise(0x1000, 4096, advice), 0);
        }
    }

    #[test]
    fn test_pread64_null_buf() {
        assert_eq!(sys_pread64(3, core::ptr::null_mut(), 128, 0), -22);
    }

    #[test]
    fn test_sigaction_invalid_signal() {
        assert_eq!(
            sys_sigaction(-1, core::ptr::null(), core::ptr::null_mut()),
            -22
        );
    }

    #[test]
    fn test_sigaction_sigkill_blocked() {
        assert_eq!(
            sys_sigaction(9, core::ptr::null(), core::ptr::null_mut()),
            -22
        );
    }

    #[test]
    fn test_getpid() {
        assert_eq!(sys_getpid(), 1);
    }

    #[test]
    fn test_prctl_name_roundtrip() {
        let mut buf = [0u8; 16];
        let name = b"sigmaos-test";
        // PR_SET_NAME reads a NUL-terminated string at arg2 — emulate with a static.
        static NAME_BUF: [u8; 16] = *b"sigmaos-test\0\0\0\0";
        let _ = &mut buf;
        assert_eq!(sys_prctl(1, NAME_BUF.as_ptr() as u64, 0, 0, 0), 0);
        let mut out = [0u8; 16];
        let dst = out.as_mut_ptr() as u64;
        assert_eq!(sys_prctl(15, dst, 0, 0, 0), 0);
        assert_eq!(&out[..12], name);
        assert_eq!(out[12], 0);
    }

    #[test]
    fn test_sigprocmask_block_unblock() {
        let mut set: u64 = 1 << 3; // signal 4
        assert_eq!(
            sys_sigprocmask(0, &mut set as *mut u64 as *const u8, core::ptr::null_mut()),
            0
        );
        let mut old: u64 = 0;
        assert_eq!(
            sys_sigprocmask(2, core::ptr::null(), &mut old as *mut u64 as *mut u8),
            0
        );
        assert_ne!(old & (1 << 3), 0);
        // Unblock
        assert_eq!(
            sys_sigprocmask(1, &mut set as *mut u64 as *const u8, core::ptr::null_mut()),
            0
        );
        assert_eq!(
            sys_sigprocmask(2, core::ptr::null(), &mut old as *mut u64 as *mut u8),
            0
        );
        assert_eq!(old & (1 << 3), 0);
    }
}
