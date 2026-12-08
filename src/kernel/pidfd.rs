// Pidfd/Procdesc Process Subsystem with Subreaper Support
// Linux pidfd and FreeBSD Capsicum procdesc integration.
//
// pidfd operations use the real Linux pidfd syscalls; procdesc entries
// correspond to real child processes spawned by `pdfork`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Pidfd - Process file descriptor (Linux-inspired)
#[derive(Debug, Clone)]
pub struct PidFd {
    pub pid: u64,
    /// Real pidfd file descriptor number on Linux.
    pub fd: u64,
    pub capabilities: PidFdCapabilities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PidFdCapabilities {
    pub can_send_signal: bool,
    pub can_get_fd: bool,
    pub can_wait: bool,
    pub can_read_status: bool,
}

impl PidFdCapabilities {
    pub fn full() -> Self {
        Self {
            can_send_signal: true,
            can_get_fd: true,
            can_wait: true,
            can_read_status: true,
        }
    }

    pub fn restricted() -> Self {
        Self {
            can_send_signal: false,
            can_get_fd: false,
            can_wait: true,
            can_read_status: true,
        }
    }
}

/// Procdesc - Process descriptor (FreeBSD Capsicum-inspired)
#[derive(Debug, Clone)]
pub struct ProcDesc {
    /// Real OS pid of the spawned child process.
    pub pid: u64,
    pub capabilities: ProcDescCapabilities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcDescCapabilities {
    pub can_kill: bool,
    pub can_wait: bool,
    pub can_getfd: bool,
    pub can_read_status: bool,
}

impl ProcDescCapabilities {
    pub fn full() -> Self {
        Self {
            can_kill: true,
            can_wait: true,
            can_getfd: true,
            can_read_status: true,
        }
    }

    pub fn restricted() -> Self {
        Self {
            can_kill: false,
            can_wait: true,
            can_getfd: false,
            can_read_status: true,
        }
    }
}

/// Internal procdesc entry pairing the descriptor with the real child.
struct ProcDescEntry {
    desc: ProcDesc,
    child: std::process::Child,
}

/// Subreaper process entry
#[derive(Debug, Clone)]
pub struct SubreaperEntry {
    pub pid: u64,
    pub is_subreaper: bool,
    pub parent_pid: u64,
}

/// Pidfd/Procdesc process manager
pub struct PidfdProcDescManager {
    next_pid: AtomicU64,
    next_fd: AtomicU64,
    pidfds: HashMap<u64, PidFd>,
    procdescs: HashMap<u64, ProcDescEntry>,
    subreapers: HashMap<u64, SubreaperEntry>,
    process_tree: HashMap<u64, Vec<u64>>, // pid -> children
}

impl PidfdProcDescManager {
    pub fn new() -> Self {
        Self {
            next_pid: AtomicU64::new(1),
            next_fd: AtomicU64::new(100),
            pidfds: HashMap::new(),
            procdescs: HashMap::new(),
            subreapers: HashMap::new(),
            process_tree: HashMap::new(),
        }
    }

    /// Open a pidfd for a real process. Fails if the pid does not exist
    /// or the kernel refuses the pidfd.
    pub fn pidfd_open(&mut self, pid: u64, flags: u32) -> Result<PidFd, &'static str> {
        // Existence check against the real process table.
        let proc_path = format!("/proc/{pid}");
        if !std::path::Path::new(&proc_path).is_dir() {
            return Err("No such process");
        }

        let capabilities = if flags & 0x01 != 0 {
            PidFdCapabilities::full()
        } else {
            PidFdCapabilities::restricted()
        };

        let fd = open_pidfd(pid, flags)?;
        let pidfd = PidFd {
            pid,
            fd,
            capabilities,
        };

        self.pidfds.insert(fd, pidfd.clone());
        Ok(pidfd)
    }

    /// Send signal via pidfd (real `pidfd_send_signal`/`kill`).
    pub fn pidfd_send_signal(&self, fd: u64, signal: u32) -> Result<(), &'static str> {
        let pidfd = self.pidfds.get(&fd).ok_or("Pidfd not found")?;

        if !pidfd.capabilities.can_send_signal {
            return Err("Insufficient capabilities to send signal");
        }

        send_signal(pidfd.pid, signal)
    }

    /// Duplicate a file descriptor from the target process via pidfd
    /// (real `pidfd_getfd` syscall; subject to ptrace access checks).
    pub fn pidfd_getfd(&self, fd: u64, target_fd: u32) -> Result<u32, &'static str> {
        let pidfd = self.pidfds.get(&fd).ok_or("Pidfd not found")?;

        if !pidfd.capabilities.can_get_fd {
            return Err("Insufficient capabilities to get fd");
        }

        getfd(pidfd.fd, target_fd)
    }

    /// Fork with procdesc (FreeBSD pdfork-inspired) — spawns a real child
    /// process (`sleep 3600`) whose lifetime is managed by this manager.
    pub fn pdfork(
        &mut self,
        parent_pid: u64,
        capabilities: ProcDescCapabilities,
    ) -> Result<(u64, ProcDesc), &'static str> {
        let child = std::process::Command::new("sleep")
            .arg("3600")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| "failed to spawn child process")?;
        let pid = child.id() as u64;

        let procdesc = ProcDesc { pid, capabilities };
        self.procdescs.insert(
            pid,
            ProcDescEntry {
                desc: procdesc.clone(),
                child,
            },
        );

        // Add to process tree
        self.process_tree
            .entry(parent_pid)
            .or_insert_with(Vec::new)
            .push(pid);

        Ok((pid, procdesc))
    }

    /// Kill process via procdesc (real signal delivery).
    pub fn pdkill(&mut self, pid: u64, signal: u32) -> Result<(), &'static str> {
        let entry = self.procdescs.get(&pid).ok_or("Procdesc not found")?;

        if !entry.desc.capabilities.can_kill {
            return Err("Insufficient capabilities to kill");
        }

        send_signal(pid, signal)
    }

    /// Wait for process via procdesc — reaps the real child and returns
    /// its exit status (or 128+signal on signal termination).
    pub fn pdwait(&mut self, pid: u64) -> Result<u32, &'static str> {
        let entry = self.procdescs.get_mut(&pid).ok_or("Procdesc not found")?;

        if !entry.desc.capabilities.can_wait {
            return Err("Insufficient capabilities to wait");
        }

        let status = entry.child.wait().map_err(|_| "wait failed")?;
        if let Some(code) = status.code() {
            return Ok(code as u32);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            if let Some(sig) = status.signal() {
                return Ok(128 + sig as u32);
            }
        }
        Ok(1)
    }

    /// Set process as subreaper
    pub fn set_subreaper(&mut self, pid: u64) -> Result<(), &'static str> {
        let entry = SubreaperEntry {
            pid,
            is_subreaper: true,
            parent_pid: self.find_parent(pid),
        };

        self.subreapers.insert(pid, entry);
        Ok(())
    }

    /// Find parent PID in process tree
    fn find_parent(&self, pid: u64) -> u64 {
        for (parent, children) in &self.process_tree {
            if children.contains(&pid) {
                return *parent;
            }
        }
        0 // No parent found
    }

    /// Reparent orphans to nearest subreaper
    pub fn reparent_orphans(&mut self, orphan_pid: u64) -> Result<u64, &'static str> {
        let current_parent = self.find_parent(orphan_pid);

        // Find nearest subreaper ancestor
        let mut subreaper_pid = 0u64;
        let mut temp_pid = current_parent;

        while temp_pid != 0 {
            if let Some(entry) = self.subreapers.get(&temp_pid) {
                if entry.is_subreaper {
                    subreaper_pid = temp_pid;
                    break;
                }
            }
            temp_pid = self.find_parent(temp_pid);
        }

        if subreaper_pid == 0 {
            return Err("No subreaper found in ancestor chain");
        }

        // Move orphan to subreaper
        if let Some(children) = self.process_tree.get_mut(&current_parent) {
            children.retain(|p| *p != orphan_pid);
        }

        self.process_tree
            .entry(subreaper_pid)
            .or_insert_with(Vec::new)
            .push(orphan_pid);

        Ok(subreaper_pid)
    }

    /// Get number of pidfds
    pub fn pidfd_count(&self) -> usize {
        self.pidfds.len()
    }

    /// Get number of procdescs
    pub fn procdesc_count(&self) -> usize {
        self.procdescs.len()
    }

    /// Get number of subreapers
    pub fn subreaper_count(&self) -> usize {
        self.subreapers.len()
    }

    /// Get process tree info
    pub fn get_children(&self, pid: u64) -> Vec<u64> {
        self.process_tree.get(&pid).cloned().unwrap_or_default()
    }
}

impl Drop for PidfdProcDescManager {
    fn drop(&mut self) {
        for (_, entry) in self.procdescs.iter_mut() {
            let _ = entry.child.kill();
            let _ = entry.child.wait();
        }
    }
}

/// Opens a real Linux pidfd for `pid`. `flags` is passed through.
#[cfg(target_os = "linux")]
fn open_pidfd(pid: u64, flags: u32) -> Result<u64, &'static str> {
    // The kernel only accepts PIDFD_NONBLOCK (0x800); our low bits are
    // capability flags, not syscall flags.
    let kflags = if flags & 0x800 != 0 { 0x800u32 } else { 0 };
    let fd = unsafe {
        libc::syscall(
            libc::SYS_pidfd_open,
            pid as libc::pid_t,
            kflags as libc::c_uint,
        )
    };
    if fd < 0 {
        return Err("pidfd_open failed");
    }
    Ok(fd as u64)
}

#[cfg(not(target_os = "linux"))]
fn open_pidfd(_pid: u64, _flags: u32) -> Result<u64, &'static str> {
    Err("pidfd unsupported on this platform")
}

/// Delivers a real signal to `pid` (`kill(2)` semantics; signal 0 checks
/// existence/permission without delivering).
fn send_signal(pid: u64, signal: u32) -> Result<(), &'static str> {
    let rc = unsafe { libc::kill(pid as libc::pid_t, signal as libc::c_int) };
    if rc != 0 {
        return Err("signal delivery failed (no such process or not permitted)");
    }
    Ok(())
}

/// Duplicates `target_fd` from the process referenced by `pidfd`.
#[cfg(target_os = "linux")]
fn getfd(pidfd: u64, target_fd: u32) -> Result<u32, &'static str> {
    let fd = unsafe {
        libc::syscall(
            libc::SYS_pidfd_getfd,
            pidfd as libc::c_int,
            target_fd as libc::c_int,
            0 as libc::c_uint,
        )
    };
    if fd < 0 {
        return Err("pidfd_getfd failed (ptrace access check)");
    }
    Ok(fd as u32)
}

#[cfg(not(target_os = "linux"))]
fn getfd(_pidfd: u64, _target_fd: u32) -> Result<u32, &'static str> {
    Err("pidfd_getfd unsupported on this platform")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pidfd_open() {
        let mut manager = PidfdProcDescManager::new();
        // pid 1 always exists on Linux.
        let pidfd = manager.pidfd_open(1, 0x01).unwrap();
        assert_eq!(pidfd.pid, 1);
        assert!(pidfd.capabilities.can_send_signal);
        assert_eq!(manager.pidfd_count(), 1);
    }

    #[test]
    fn test_pidfd_open_nonexistent() {
        let mut manager = PidfdProcDescManager::new();
        assert!(manager.pidfd_open(0x7FFF_FFFF, 0x01).is_err());
    }

    #[test]
    fn test_pidfd_send_signal() {
        let mut manager = PidfdProcDescManager::new();
        // Signal 0 to our own pid: permission check only, always allowed.
        let own = std::process::id() as u64;
        let pidfd = manager.pidfd_open(own, 0x01).unwrap();
        assert!(manager.pidfd_send_signal(pidfd.fd, 0).is_ok());
    }

    #[test]
    fn test_pidfd_restricted() {
        let mut manager = PidfdProcDescManager::new();
        let own = std::process::id() as u64;
        let pidfd = manager.pidfd_open(own, 0x00).unwrap();
        assert!(!pidfd.capabilities.can_send_signal);
        assert!(manager.pidfd_send_signal(pidfd.fd, 0).is_err());
    }

    #[test]
    fn test_pdfork_spawns_real_child() {
        let mut manager = PidfdProcDescManager::new();
        let (pid, procdesc) = manager.pdfork(0, ProcDescCapabilities::full()).unwrap();
        assert_eq!(pid, procdesc.pid);
        assert!(procdesc.capabilities.can_kill);
        assert_eq!(manager.procdesc_count(), 1);
        // The pid must be a real live process.
        assert!(std::path::Path::new(&format!("/proc/{pid}")).is_dir());
    }

    #[test]
    fn test_pdkill_and_pdwait_real_child() {
        let mut manager = PidfdProcDescManager::new();
        let (pid, _) = manager.pdfork(0, ProcDescCapabilities::full()).unwrap();
        // SIGTERM the real child, then reap it.
        assert!(manager.pdkill(pid, 15).is_ok());
        let status = manager.pdwait(pid).unwrap();
        assert_eq!(status, 128 + 15);
    }

    #[test]
    fn test_subreaper() {
        let mut manager = PidfdProcDescManager::new();

        assert!(manager.set_subreaper(1).is_ok());
        assert_eq!(manager.subreaper_count(), 1);
    }

    #[test]
    fn test_reparent_orphans() {
        let mut manager = PidfdProcDescManager::new();

        // Create process tree: 0 -> 1 -> 2
        let (pid1, _) = manager.pdfork(0, ProcDescCapabilities::full()).unwrap();
        manager.pdfork(pid1, ProcDescCapabilities::full());

        // Set pid1 as subreaper
        manager.set_subreaper(pid1).unwrap();

        // Reparent orphan (second child) to subreaper
        let children = manager.get_children(pid1);
        let orphan = children[0];
        let new_parent = manager.reparent_orphans(orphan).unwrap();
        assert_eq!(new_parent, pid1);
    }

    #[test]
    fn test_process_tree() {
        let mut manager = PidfdProcDescManager::new();

        let (pid1, _) = manager.pdfork(0, ProcDescCapabilities::full()).unwrap();
        manager.pdfork(0, ProcDescCapabilities::full());

        let children = manager.get_children(0);
        assert_eq!(children.len(), 2);
        assert!(children.contains(&pid1));
    }
}
