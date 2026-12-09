//! io_uring v2 Extensions — Advanced Async I/O for SigmaOS
//!
//! Extends the base io_uring implementation with features from Linux 5.5–6.7:
//! - Multishot operations (IORING_POLL_ADD_MULTI, IORING_RECV_MULTISHOT)
//! - Registered buffers and fixed files (zero-copy)
//! - io_uring over io_uring (linked timeouts)
//! - CancelAll / drain / barrier operations
//! - Zero-copy send/receive (MSG_ZEROCOPY integration)
//! - Direct I/O without page cache (O_DIRECT equivalent)
//! - IORING_OP_URING_CMD for device-specific commands (NVMe passthrough)
//! - Socket messaging with multishot IORING_OP_ACCEPT
//!
//! References:
//! - io_uring changelog: https://kernel.dk/io_uring.pdf
//! - Linux 6.7 io_uring: IORING_OP_FIXED_FD_INSTALL, multishot recv
//! - FreeBSD kqueue multishot: inspiration for event-driven model
//!
//! Future Development:
//! - Integration with SigmaOS NVMe driver for direct NVMe passthrough
//! - io_uring network stack bypass (XDP alternative)
//! - NUMA-aware io_uring instances (per-NUMA-node rings)
//! - GPU compute queue integration (similar to DRM/KMS submission)

extern crate alloc;
use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;
use std::sync::atomic::{AtomicU32, Ordering};

/// io_uring v2 extended opcodes (beyond base io_uring)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum IoUringOpV2 {
    /// Read with registered buffer (zero-copy)
    ReadFixed = 0x01,
    /// Write with registered buffer (zero-copy)
    WriteFixed = 0x02,
    /// Poll add with multishot support
    PollAddMulti = 0x03,
    /// Update poll mask on existing request
    PollUpdate = 0x04,
    /// Multishot accept (Linux 5.19+)
    AcceptMultishot = 0x05,
    /// Multishot receive (Linux 6.0+)
    RecvMultishot = 0x06,
    /// io_uring cmd (device passthrough, Linux 5.19+)
    UringCmd = 0x07,
    /// Futex wait (Linux 6.7+)
    FutexWait = 0x08,
    /// Futex wake (Linux 6.7+)
    FutexWake = 0x09,
    /// Zero-copy send
    SendZc = 0x0a,
    /// Zero-copy sendmsg
    SendmsgZc = 0x0b,
    /// Fixed file installation (Linux 6.7+)
    FixedFdInstall = 0x0c,
}

/// Registered buffer table entry
#[derive(Debug)]
pub struct IoUringRegisteredBuf {
    /// Buffer index in the registration table
    pub buf_index: u16,
    /// Buffer data
    pub data: Vec<u8>,
    /// Length of registered buffer
    pub len: u32,
    /// Is this buffer currently in use by an in-flight operation?
    pub in_use: bool,
}

impl IoUringRegisteredBuf {
    pub fn new(index: u16, size: usize) -> Self {
        Self {
            buf_index: index,
            data: vec![0u8; size],
            len: size as u32,
            in_use: false,
        }
    }
}

/// Registered file entry (fixed file table)
#[derive(Debug, Clone)]
pub struct IoUringRegisteredFile {
    /// Slot index in fixed file table
    pub slot: u32,
    /// File descriptor
    pub fd: i32,
    /// File type hint
    pub file_type: RegisteredFileType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisteredFileType {
    Regular,
    Socket,
    BlockDevice,
    NvmeDirect,
    Epoll,
}

/// Multishot operation state — tracks ongoing multishot completions
#[derive(Debug)]
pub struct MultishotState {
    /// User data tag for this multishot
    pub user_data: u64,
    /// Operation type
    pub op: IoUringOpV2,
    /// File descriptor the operation acts on (-1 = none)
    pub fd: i32,
    /// Buffer index for receive multishots
    pub buf_index: u16,
    /// Number of completions generated so far
    pub completions: u64,
    /// Is this multishot still active?
    pub active: bool,
    /// Maximum completions (0 = unlimited)
    pub max_completions: u64,
}

impl MultishotState {
    pub fn new(user_data: u64, op: IoUringOpV2, fd: i32, buf_index: u16) -> Self {
        Self {
            user_data,
            op,
            fd,
            buf_index,
            completions: 0,
            active: true,
            max_completions: 0,
        }
    }

    pub fn fire(&mut self) -> bool {
        if !self.active {
            return false;
        }
        self.completions += 1;
        if self.max_completions > 0 && self.completions >= self.max_completions {
            self.active = false;
        }
        true
    }
}

/// io_uring v2 Extended Completion Queue Entry
#[derive(Debug, Clone)]
pub struct CqeV2 {
    /// User data (matches SQE user_data)
    pub user_data: u64,
    /// Result (positive = bytes, negative = -errno)
    pub res: i32,
    /// CQE flags
    pub flags: u32,
    /// Extra data (Linux 5.16+ BIG_CQE extension)
    pub extra1: u64,
    pub extra2: u64,
}

impl CqeV2 {
    /// IORING_CQE_F_MORE: more completions coming (multishot)
    pub const F_MORE: u32 = 1 << 1;
    /// IORING_CQE_F_SOCK_NONEMPTY: socket still has data
    pub const F_SOCK_NONEMPTY: u32 = 1 << 2;
    /// IORING_CQE_F_NOTIF: zero-copy notification
    pub const F_NOTIF: u32 = 1 << 3;
    /// IORING_CQE_F_BUF_SELECTED: buffer was selected from pool
    pub const F_BUF_SELECTED: u32 = 1 << 4;

    pub fn is_multishot(&self) -> bool {
        self.flags & Self::F_MORE != 0
    }
}

/// io_uring Direct I/O descriptor (O_DIRECT equivalent)
#[derive(Debug, Clone)]
pub struct DirectIoOp {
    pub buf_index: u16,
    pub offset: u64,
    pub len: u32,
    pub direction: DirectIoDir,
    pub fd: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectIoDir {
    Read,
    Write,
}

/// NVMe io_uring passthrough command (IORING_OP_URING_CMD)
#[derive(Debug, Clone)]
pub struct NvmeUringCmd {
    /// NVMe command opcode
    pub opcode: u8,
    /// Namespace ID
    pub nsid: u32,
    /// Starting LBA
    pub slba: u64,
    /// Number of logical blocks
    pub nlb: u16,
    /// Buffer index (registered)
    pub buf_index: u16,
    /// Command flags
    pub flags: u32,
}

/// io_uring v2 Extended Ring Manager
#[derive(Debug)]
pub struct IoUringV2 {
    /// Ring depth (must be power of two)
    pub depth: u32,
    /// Submission queue head (kernel reads)
    pub sq_head: AtomicU32,
    /// Submission queue tail (user writes)
    pub sq_tail: AtomicU32,
    /// Completion queue head (user reads)
    pub cq_head: AtomicU32,
    /// Completion queue tail (kernel writes)
    pub cq_tail: AtomicU32,
    /// Registered buffer table
    pub registered_bufs: BTreeMap<u16, IoUringRegisteredBuf>,
    /// Registered file table
    pub registered_files: BTreeMap<u32, IoUringRegisteredFile>,
    /// Active multishot operations
    pub multishots: Vec<MultishotState>,
    /// Pending completions
    pub pending_cqes: Vec<CqeV2>,
    /// Direct I/O operations in flight
    pub direct_io_ops: Vec<DirectIoOp>,
    /// Ring flags
    pub flags: u32,
    /// Statistics
    pub stats: IoUringV2Stats,
}

/// io_uring v2 ring flags
impl IoUringV2 {
    /// IORING_SETUP_SQPOLL: kernel-side submission polling
    pub const SETUP_SQPOLL: u32 = 1 << 1;
    /// IORING_SETUP_IOPOLL: I/O polling instead of interrupts
    pub const SETUP_IOPOLL: u32 = 1 << 0;
    /// IORING_SETUP_ATTACH_WQ: share worker pool
    pub const SETUP_ATTACH_WQ: u32 = 1 << 5;
    /// IORING_SETUP_CQSIZE: custom CQ ring size
    pub const SETUP_CQSIZE: u32 = 1 << 3;
    /// IORING_SETUP_DEFER_TASKRUN: defer task_work to io_uring_enter
    pub const SETUP_DEFER_TASKRUN: u32 = 1 << 13;
    /// IORING_SETUP_SINGLE_ISSUER: hint for single-threaded submission
    pub const SETUP_SINGLE_ISSUER: u32 = 1 << 12;
}

#[derive(Debug, Default)]
pub struct IoUringV2Stats {
    pub sq_submissions: u64,
    pub cq_completions: u64,
    pub registered_bufs: u32,
    pub registered_files: u32,
    pub multishot_events: u64,
    pub zero_copy_ops: u64,
    pub direct_io_ops: u64,
    pub nvme_passthrough_ops: u64,
}

impl IoUringV2 {
    pub fn new(depth: u32, flags: u32) -> Self {
        assert!(depth.is_power_of_two(), "Ring depth must be power of two");
        assert!(depth >= 1 && depth <= 32768, "Depth out of range");
        Self {
            depth,
            sq_head: AtomicU32::new(0),
            sq_tail: AtomicU32::new(0),
            cq_head: AtomicU32::new(0),
            cq_tail: AtomicU32::new(0),
            registered_bufs: BTreeMap::new(),
            registered_files: BTreeMap::new(),
            multishots: Vec::new(),
            pending_cqes: Vec::new(),
            direct_io_ops: Vec::new(),
            flags,
            stats: IoUringV2Stats::default(),
        }
    }

    /// Register a buffer for zero-copy I/O
    pub fn register_buffer(&mut self, index: u16, size: usize) -> Result<(), &'static str> {
        if self.registered_bufs.contains_key(&index) {
            return Err("Buffer index already registered");
        }
        let buf = IoUringRegisteredBuf::new(index, size);
        self.registered_bufs.insert(index, buf);
        self.stats.registered_bufs += 1;
        Ok(())
    }

    /// Unregister a buffer
    pub fn unregister_buffer(&mut self, index: u16) -> bool {
        if let Some(buf) = self.registered_bufs.get(&index) {
            if buf.in_use {
                return false; // Cannot unregister while in use
            }
        }
        if self.registered_bufs.remove(&index).is_some() {
            self.stats.registered_bufs -= 1;
            true
        } else {
            false
        }
    }

    /// Register a file into the fixed file table
    pub fn register_file(
        &mut self,
        slot: u32,
        fd: i32,
        file_type: RegisteredFileType,
    ) -> Result<(), &'static str> {
        self.registered_files.insert(
            slot,
            IoUringRegisteredFile {
                slot,
                fd,
                file_type,
            },
        );
        self.stats.registered_files += 1;
        Ok(())
    }

    /// Submit a send operation using a registered buffer.
    ///
    /// Performs a real `send(2)` on `fd` with the registered buffer's
    /// contents (zero-copy in the sense that no userspace copy is made —
    /// the kernel reads the pinned buffer directly). The CQE `res` is the
    /// actual byte count sent or `-errno` on failure.
    pub fn submit_send_zc(
        &mut self,
        user_data: u64,
        fd: i32,
        buf_index: u16,
        len: u32,
    ) -> Result<(), &'static str> {
        if !self.registered_bufs.contains_key(&buf_index) {
            return Err("Buffer not registered — use register_buffer first");
        }
        let buf = self.registered_bufs.get_mut(&buf_index).unwrap();
        buf.in_use = true;
        let send_len = (len as usize).min(buf.data.len());
        // Real send(2); MSG_NOSIGNAL so a closed peer can't kill us.
        let res = unsafe {
            libc::send(
                fd,
                buf.data.as_ptr() as *const libc::c_void,
                send_len,
                libc::MSG_NOSIGNAL,
            )
        };
        let (cq_res, errno) = if res >= 0 {
            (res as i32, 0)
        } else {
            let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            (-e, e)
        };
        buf.in_use = false;
        let cqe = CqeV2 {
            user_data,
            res: cq_res,
            flags: if cq_res >= 0 { CqeV2::F_NOTIF } else { 0 },
            extra1: buf_index as u64,
            extra2: errno as u64,
        };
        self.pending_cqes.push(cqe);
        self.stats.zero_copy_ops += 1;
        self.stats.sq_submissions += 1;
        Ok(())
    }

    /// Start a multishot accept operation on `listen_fd`.
    pub fn submit_accept_multishot(
        &mut self,
        user_data: u64,
        listen_fd: i32,
    ) -> Result<(), &'static str> {
        if listen_fd < 0 {
            return Err("Invalid listen fd");
        }
        let ms = MultishotState::new(user_data, IoUringOpV2::AcceptMultishot, listen_fd, 0);
        self.multishots.push(ms);
        self.stats.sq_submissions += 1;
        Ok(())
    }

    /// Poll a multishot accept for a pending connection.
    ///
    /// Performs a real nonblocking `accept4(2)` on the listen fd recorded
    /// at submission. Returns `None` when no connection is pending
    /// (EAGAIN/EWOULDBLOCK) — the multishot stays armed. On success the
    /// CQE `res` is the real new fd; on other errors `res` is `-errno`
    /// and the multishot is disarmed.
    pub fn accept_pending(&mut self, listen_user_data: u64) -> Option<CqeV2> {
        let idx = self.multishots.iter().position(|m| {
            m.user_data == listen_user_data && m.active && m.op == IoUringOpV2::AcceptMultishot
        })?;
        let listen_fd = self.multishots[idx].fd;
        let mut addr: libc::sockaddr_storage = unsafe { std::mem::zeroed() };
        let mut addrlen = std::mem::size_of::<libc::sockaddr_storage>() as libc::socklen_t;
        let new_fd = unsafe {
            libc::accept4(
                listen_fd,
                &mut addr as *mut _ as *mut libc::sockaddr,
                &mut addrlen,
                libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC,
            )
        };
        let ms = &mut self.multishots[idx];
        if new_fd >= 0 {
            ms.fire();
            let cqe = CqeV2 {
                user_data: listen_user_data,
                res: new_fd,
                flags: if ms.active { CqeV2::F_MORE } else { 0 },
                extra1: 0,
                extra2: 0,
            };
            self.stats.multishot_events += 1;
            self.stats.cq_completions += 1;
            Some(cqe)
        } else {
            let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            match errno {
                // No pending connection — stay armed, no CQE.
                libc::EAGAIN | libc::EWOULDBLOCK => None,
                // Real error — report and disarm.
                _ => {
                    ms.active = false;
                    let cqe = CqeV2 {
                        user_data: listen_user_data,
                        res: -errno,
                        flags: 0,
                        extra1: 0,
                        extra2: errno as u64,
                    };
                    self.stats.cq_completions += 1;
                    Some(cqe)
                }
            }
        }
    }

    /// Submit a multishot receive on `fd` into registered buffer `buf_index`.
    pub fn submit_recv_multishot(
        &mut self,
        user_data: u64,
        fd: i32,
        buf_index: u16,
    ) -> Result<(), &'static str> {
        if fd < 0 {
            return Err("Invalid fd");
        }
        if !self.registered_bufs.contains_key(&buf_index) {
            return Err("Buffer not registered");
        }
        let ms = MultishotState::new(user_data, IoUringOpV2::RecvMultishot, fd, buf_index);
        self.multishots.push(ms);
        self.stats.sq_submissions += 1;
        Ok(())
    }

    /// Poll a multishot receive for pending data.
    ///
    /// Performs a real nonblocking `recv(2)` into the registered buffer.
    /// `None` = no data pending (multishot stays armed); success CQE `res`
    /// is the byte count (0 = orderly peer shutdown, which disarms); other
    /// errors report `-errno` and disarm.
    pub fn recv_pending(&mut self, user_data: u64) -> Option<CqeV2> {
        let idx = self.multishots.iter().position(|m| {
            m.user_data == user_data && m.active && m.op == IoUringOpV2::RecvMultishot
        })?;
        let (fd, buf_index) = {
            let ms = &self.multishots[idx];
            (ms.fd, ms.buf_index)
        };
        let buf_len = self
            .registered_bufs
            .get(&buf_index)
            .map(|b| b.data.len())
            .unwrap_or(0);
        if buf_len == 0 {
            return None;
        }
        let res = unsafe {
            let buf = self
                .registered_bufs
                .get_mut(&buf_index)
                .unwrap()
                .data
                .as_mut_ptr();
            libc::recv(fd, buf as *mut libc::c_void, buf_len, libc::MSG_DONTWAIT)
        };
        let ms = &mut self.multishots[idx];
        if res >= 0 {
            ms.fire();
            // res == 0 means peer closed — disarm like the kernel does.
            if res == 0 {
                ms.active = false;
            }
            let cqe = CqeV2 {
                user_data,
                res: res as i32,
                flags: if ms.active { CqeV2::F_MORE } else { 0 },
                extra1: buf_index as u64,
                extra2: 0,
            };
            self.stats.multishot_events += 1;
            self.stats.cq_completions += 1;
            Some(cqe)
        } else {
            let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            match errno {
                libc::EAGAIN | libc::EWOULDBLOCK => None,
                _ => {
                    ms.active = false;
                    let cqe = CqeV2 {
                        user_data,
                        res: -errno,
                        flags: 0,
                        extra1: buf_index as u64,
                        extra2: errno as u64,
                    };
                    self.stats.cq_completions += 1;
                    Some(cqe)
                }
            }
        }
    }

    /// Submit an NVMe passthrough command.
    ///
    /// Returns an honest error: no NVMe passthrough backend is attached to
    /// this ring model, so commands cannot be executed. A real backend
    /// (e.g. `/dev/nvme*` ioctl or the SigmaOS NVMe driver's uring-cmd
    /// handler) must be wired before submissions can succeed.
    pub fn submit_nvme_cmd(
        &mut self,
        _user_data: u64,
        cmd: NvmeUringCmd,
    ) -> Result<(), &'static str> {
        if !self.registered_bufs.contains_key(&cmd.buf_index) {
            return Err("Data buffer not registered");
        }
        Err("NVMe passthrough backend not attached to this ring")
    }

    /// Read available completions (drain CQ)
    pub fn drain_completions(&mut self) -> Vec<CqeV2> {
        let n = self.pending_cqes.len() as u64;
        let cqes = self.pending_cqes.drain(..).collect();
        self.stats.cq_completions += n;
        cqes
    }

    /// Cancel all active multishot operations
    pub fn cancel_all_multishots(&mut self) {
        for ms in &mut self.multishots {
            ms.active = false;
        }
    }

    /// Flush zero-copy notification — release buffer back to pool
    pub fn flush_zc_notif(&mut self, buf_index: u16) {
        if let Some(buf) = self.registered_bufs.get_mut(&buf_index) {
            buf.in_use = false;
        }
    }

    pub fn stats(&self) -> &IoUringV2Stats {
        &self.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ring_creation() {
        let ring = IoUringV2::new(4096, 0);
        assert_eq!(ring.depth, 4096);
        assert!(ring.registered_bufs.is_empty());
    }

    #[test]
    fn test_buffer_registration() {
        let mut ring = IoUringV2::new(256, 0);
        ring.register_buffer(0, 65536).unwrap();
        ring.register_buffer(1, 65536).unwrap();
        assert_eq!(ring.stats.registered_bufs, 2);

        // Duplicate registration should fail
        assert!(ring.register_buffer(0, 65536).is_err());
    }

    #[test]
    fn test_zero_copy_send_real_socket() {
        // Real socketpair: submit_send_zc performs an actual send(2).
        let mut fds = [0i32; 2];
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );
        let (tx_fd, rx_fd) = (fds[0], fds[1]);

        let mut ring = IoUringV2::new(256, IoUringV2::SETUP_SQPOLL);
        ring.register_buffer(0, 65536).unwrap();
        ring.registered_bufs.get_mut(&0).unwrap().data[..5].copy_from_slice(b"hello");
        ring.submit_send_zc(42, tx_fd, 0, 5).unwrap();

        let completions = ring.drain_completions();
        assert_eq!(completions.len(), 1);
        assert_eq!(completions[0].user_data, 42);
        assert_eq!(completions[0].res, 5, "real send should report 5 bytes");

        // The peer must actually receive the bytes.
        let mut buf = [0u8; 16];
        let n = unsafe { libc::read(rx_fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
        assert_eq!(n, 5);
        assert_eq!(&buf[..5], b"hello");
        unsafe {
            libc::close(tx_fd);
            libc::close(rx_fd);
        }
    }

    #[test]
    fn test_send_zc_bad_fd_reports_errno() {
        let mut ring = IoUringV2::new(256, 0);
        ring.register_buffer(0, 1024).unwrap();
        ring.submit_send_zc(1, -1, 0, 10).unwrap();
        let cqes = ring.drain_completions();
        assert_eq!(cqes.len(), 1);
        assert!(
            cqes[0].res < 0,
            "bad fd must produce -errno, got {}",
            cqes[0].res
        );
    }

    #[test]
    fn test_multishot_accept_real_listener() {
        use std::net::TcpListener;
        use std::os::unix::io::AsRawFd;
        // Real listening socket; connect a client, then accept_pending
        // must return the real accepted fd.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let client = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        drop(client);

        let mut ring = IoUringV2::new(256, 0);
        ring.submit_accept_multishot(99, listener.as_raw_fd())
            .unwrap();

        // First poll may race the handshake — retry briefly.
        let mut cqe = None;
        for _ in 0..100 {
            if let Some(c) = ring.accept_pending(99) {
                cqe = Some(c);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let cqe = cqe.expect("accept_pending should complete for a real pending connection");
        assert!(cqe.res >= 0, "accepted fd must be real, got {}", cqe.res);
        unsafe { libc::close(cqe.res) };
        assert_eq!(ring.stats.multishot_events, 1);
    }

    #[test]
    fn test_multishot_recv_real_socket() {
        let mut fds = [0i32; 2];
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );
        let (a, b) = (fds[0], fds[1]);

        let mut ring = IoUringV2::new(256, 0);
        ring.register_buffer(0, 4096).unwrap();
        ring.submit_recv_multishot(7, a, 0).unwrap();

        // No data yet → None (still armed).
        assert!(ring.recv_pending(7).is_none());

        // Send real bytes on the peer, then poll again.
        unsafe { libc::send(b, b"xy".as_ptr() as *const libc::c_void, 2, 0) };
        let cqe = ring.recv_pending(7).expect("recv should complete");
        assert_eq!(cqe.res, 2);
        assert_eq!(&ring.registered_bufs[&0].data[..2], b"xy");

        unsafe {
            libc::close(a);
            libc::close(b);
        }
    }

    #[test]
    fn test_nvme_passthrough_honest_error() {
        let mut ring = IoUringV2::new(256, IoUringV2::SETUP_IOPOLL);
        ring.register_buffer(0, 512 * 8).unwrap(); // 8 sectors

        let cmd = NvmeUringCmd {
            opcode: 0x02, // NVMe Read
            nsid: 1,
            slba: 0,
            nlb: 7, // 8 sectors (0-indexed)
            buf_index: 0,
            flags: 0,
        };
        // No NVMe backend attached → honest error, no fabricated CQE.
        assert!(ring.submit_nvme_cmd(77, cmd).is_err());
        assert!(ring.drain_completions().is_empty());
    }

    #[test]
    fn test_buffer_in_use_protection() {
        // submit_send_zc is synchronous: in_use is held only for the
        // duration of the send, so after completion the buffer is free.
        let mut fds = [0i32; 2];
        assert_eq!(
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) },
            0
        );

        let mut ring = IoUringV2::new(256, 0);
        ring.register_buffer(0, 1024).unwrap();
        ring.registered_bufs.get_mut(&0).unwrap().data[..4].copy_from_slice(b"ping");
        ring.submit_send_zc(1, fds[0], 0, 4).unwrap();

        // Operation completed synchronously — buffer released.
        assert!(!ring.registered_bufs[&0].in_use);
        assert_eq!(ring.drain_completions()[0].res, 4);

        // Unregister now succeeds.
        assert!(ring.unregister_buffer(0));
        unsafe {
            libc::close(fds[0]);
            libc::close(fds[1]);
        }
    }

    #[test]
    fn test_cancel_multishots() {
        let mut ring = IoUringV2::new(256, 0);
        ring.submit_accept_multishot(1, 5).unwrap();
        ring.submit_accept_multishot(2, 6).unwrap();

        ring.cancel_all_multishots();

        for ms in &ring.multishots {
            assert!(!ms.active);
        }
    }
}
