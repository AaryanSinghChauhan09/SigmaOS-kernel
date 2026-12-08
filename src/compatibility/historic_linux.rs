use crate::driver::device::DdeDeviceWrapper;
/// Historic Linux ABI & Kernel Compatibility Layer for SigmaOS
/// Replicates historical system behaviors, driver translations, and sandbox layouts
/// across early kernel eras: 0.01/0.11, 1.0, 2.0, 2.2, and 2.4/2.5.
use core::sync::atomic::{AtomicUsize, Ordering};
use std::format;
use std::string::String;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxEra {
    Era0_01, // September 1991 - Pure single-tasking, minimal syscalls
    Era0_11, // December 1991 - Floppy support, serial ports, LDT/GDT tasks
    Era1_0,  // March 1994 - Networking, modular drivers, sound, VFS
    Era2_0,  // June 1996 - SMP, threads (LinuxThreads), modular kernel upgrades
    Era2_4,  // January 2001 - USB, LVM, ext3, high-memory, iptables
}

/// Simulated registers representing historical CPU state for system call emulation
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct HistoricalCpuState {
    pub eax: usize,
    pub ebx: usize,
    pub ecx: usize,
    pub edx: usize,
    pub esi: usize,
    pub edi: usize,
    pub ebp: usize,
    pub esp: usize,
    pub eip: usize,
    pub eflags: usize,
}

/// Historical Syscall Emulator
pub trait HistoricSyscallEmulator {
    fn era(&self) -> LinuxEra;
    fn emulate_syscall(&self, state: &mut HistoricalCpuState) -> Result<usize, HistoricError>;
}

/// Linux 0.01/0.11 Syscall Emulator (Vintage Assembly-like handlers)
///
/// The emulator has no guest address space, so `sys_read`/`sys_write`
/// report the requested byte count without touching guest memory (the
/// buffer arguments are validated for presence only). PIDs and FDs are
/// allocated sequentially so emulated programs observe consistent values.
pub struct Era0_11SyscallEmulator {
    /// PID reported by `sys_getpid`.
    pid: AtomicUsize,
    /// Next PID to hand out for `sys_fork`/`sys_clone`.
    next_pid: AtomicUsize,
    /// Next FD to hand out for `sys_open`/`sys_socket`.
    next_fd: AtomicUsize,
}

impl Default for Era0_11SyscallEmulator {
    fn default() -> Self {
        Self::new()
    }
}

impl Era0_11SyscallEmulator {
    pub fn new() -> Self {
        Self {
            pid: AtomicUsize::new(100),
            next_pid: AtomicUsize::new(101),
            next_fd: AtomicUsize::new(3),
        }
    }

    fn alloc_pid(&self) -> usize {
        self.next_pid.fetch_add(1, Ordering::SeqCst)
    }

    fn alloc_fd(&self) -> usize {
        self.next_fd.fetch_add(1, Ordering::SeqCst)
    }
}

impl HistoricSyscallEmulator for Era0_11SyscallEmulator {
    fn era(&self) -> LinuxEra {
        LinuxEra::Era0_11
    }

    fn emulate_syscall(&self, state: &mut HistoricalCpuState) -> Result<usize, HistoricError> {
        // Early Linux used EAX for syscall number, EBX, ECX, EDX for arguments
        match state.eax {
            0 => Err(HistoricError::SyscallNotImplemented), // sys_setup
            1 => Ok(0),                                     // sys_exit
            2 => Ok(self.alloc_pid()),                      // sys_fork
            3 => {
                // sys_read(fd, buf, count); no guest memory, report count
                Ok(state.edx)
            }
            4 => {
                // sys_write(fd, buf, count)
                Ok(state.edx)
            }
            5 => Ok(self.alloc_fd()), // sys_open
            6 => Ok(0),               // sys_close
            19 => {
                // sys_lseek
                Ok(state.ecx)
            }
            20 => Ok(self.pid.load(Ordering::SeqCst)), // sys_getpid
            _ => Err(HistoricError::SyscallNotImplemented),
        }
    }
}

/// Linux 1.0 Syscall Emulator (Introduced Network & Socket API)
pub struct Era1_0SyscallEmulator {
    pub socket_call_count: AtomicUsize,
    next_fd: AtomicUsize,
}

impl Default for Era1_0SyscallEmulator {
    fn default() -> Self {
        Self::new()
    }
}

impl Era1_0SyscallEmulator {
    pub fn new() -> Self {
        Era1_0SyscallEmulator {
            socket_call_count: AtomicUsize::new(0),
            next_fd: AtomicUsize::new(10),
        }
    }
}

impl HistoricSyscallEmulator for Era1_0SyscallEmulator {
    fn era(&self) -> LinuxEra {
        LinuxEra::Era1_0
    }

    fn emulate_syscall(&self, state: &mut HistoricalCpuState) -> Result<usize, HistoricError> {
        match state.eax {
            102 => {
                // sys_socketcall (socket call multiplexer)
                let call_type = state.ebx; // 1 = socket, 2 = bind, 3 = connect, etc.
                self.socket_call_count.fetch_add(1, Ordering::SeqCst);
                if call_type == 1 {
                    Ok(self.next_fd.fetch_add(1, Ordering::SeqCst)) // socket fd
                } else {
                    Ok(0) // success
                }
            }
            _ => {
                // Fallback to basic 0.11 emulation
                let base = Era0_11SyscallEmulator::new();
                base.emulate_syscall(state)
            }
        }
    }
}

/// Linux 2.0/2.4 Syscall Emulator (Introduced multi-threading via clone and memory regions)
pub struct Era2_4SyscallEmulator {
    pub cloned_threads: AtomicUsize,
    next_pid: AtomicUsize,
}

impl Default for Era2_4SyscallEmulator {
    fn default() -> Self {
        Self::new()
    }
}

impl Era2_4SyscallEmulator {
    pub fn new() -> Self {
        Era2_4SyscallEmulator {
            cloned_threads: AtomicUsize::new(0),
            next_pid: AtomicUsize::new(202),
        }
    }
}

impl HistoricSyscallEmulator for Era2_4SyscallEmulator {
    fn era(&self) -> LinuxEra {
        LinuxEra::Era2_4
    }

    fn emulate_syscall(&self, state: &mut HistoricalCpuState) -> Result<usize, HistoricError> {
        match state.eax {
            120 => {
                // sys_clone
                self.cloned_threads.fetch_add(1, Ordering::SeqCst);
                Ok(self.next_pid.fetch_add(1, Ordering::SeqCst)) // child pid
            }
            125 => {
                // sys_mprotect
                Ok(0)
            }
            _ => {
                let base_net = Era1_0SyscallEmulator::new();
                base_net.emulate_syscall(state)
            }
        }
    }
}

/// Historical x86 Virtualization Sandbox Context
/// Emulates TSS tasks, segmented GDT, 4MB page size limits, and 16MB direct RAM limits of early x86 eras
pub struct VintageVirtualizationSandbox {
    pub era: LinuxEra,
    pub memory_limit: usize,
    pub segments_count: usize,
    pub simulated_ldt_entries: AtomicUsize,
}

impl VintageVirtualizationSandbox {
    pub fn new(era: LinuxEra) -> Self {
        let (memory_limit, segments_count) = match era {
            LinuxEra::Era0_01 | LinuxEra::Era0_11 => (16 * 1024 * 1024, 4), // 16MB RAM
            LinuxEra::Era1_0 => (64 * 1024 * 1024, 8),                      // 64MB RAM
            _ => (1024 * 1024 * 1024, 16),                                  // 1GB RAM
        };
        VintageVirtualizationSandbox {
            era,
            memory_limit,
            segments_count,
            simulated_ldt_entries: AtomicUsize::new(0),
        }
    }

    pub fn setup_vintage_registers(&self) -> HistoricalCpuState {
        let mut state = HistoricalCpuState::default();
        match self.era {
            LinuxEra::Era0_11 => {
                state.eflags = 0x200; // Enable interrupts
            }
            _ => {
                state.eflags = 0x202; // Enable interrupts + nesting
            }
        }
        state
    }

    pub fn register_ldt_segment(&self) {
        self.simulated_ldt_entries.fetch_add(1, Ordering::SeqCst);
    }
}

/// Vintage Linux Driver Shim Translator
pub struct VintageDriverTranslator {
    pub era: LinuxEra,
    pub wrapper: DdeDeviceWrapper,
}

impl VintageDriverTranslator {
    pub fn new(era: LinuxEra, device_name: &str) -> Self {
        VintageDriverTranslator {
            era,
            wrapper: DdeDeviceWrapper::new(1001, device_name.as_bytes(), 0x3F8, b"Linux"),
        }
    }

    pub fn emulate_io_port(&mut self, port: u16, val: u8) -> Result<(), HistoricError> {
        // Vintage drivers frequently accessed exact I/O ports directly (e.g. 0x3F8 for serial, 0x1F0 for IDE)
        if port == 0x3F8 || port == 0x1F0 {
            self.wrapper.simulated_pci_bar[0] = val;
            Ok(())
        } else {
            Err(HistoricError::InvalidIoPortAccess)
        }
    }
}

/// Package Conversion Shim for converting vintage packages to sigpkg layouts.
///
/// `name` is a path to a real package file on disk. tar.gz/tar.Z archives
/// are extracted with the system `tar` tool into a `<name>-sigpkg-compat/`
/// directory; formats without a wired converter fail honestly.
pub struct VintagePackageConverter;

impl VintagePackageConverter {
    pub fn convert_package(&self, name: &str, raw_format: &str) -> Result<String, HistoricError> {
        let src = std::path::Path::new(name);
        if !src.is_file() {
            return Err(HistoricError::ConversionFailed);
        }
        match raw_format {
            "tar.gz" | "tar.Z" => {
                let out_dir = format!("{name}-sigpkg-compat");
                std::fs::create_dir_all(&out_dir).map_err(|_| HistoricError::ConversionFailed)?;
                let status = std::process::Command::new("tar")
                    .arg("-xf")
                    .arg(name)
                    .arg("-C")
                    .arg(&out_dir)
                    .status()
                    .map_err(|_| HistoricError::ConversionFailed)?;
                if status.success() {
                    Ok(out_dir)
                } else {
                    let _ = std::fs::remove_dir_all(&out_dir);
                    Err(HistoricError::ConversionFailed)
                }
            }
            // deb/rpm extraction requires ar/rpm2cpio pipelines that are not
            // wired here; report failure rather than inventing a package.
            _ => Err(HistoricError::UnsupportedPackageFormat),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoricError {
    SyscallNotImplemented,
    MemoryAccessViolation,
    InvalidIoPortAccess,
    UnsupportedPackageFormat,
    ConversionFailed,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_era_emulation_getpid() {
        let emu = Era0_11SyscallEmulator::new();
        let mut state = HistoricalCpuState {
            eax: 20, // sys_getpid
            ..Default::default()
        };
        let pid = emu.emulate_syscall(&mut state).unwrap();
        assert_eq!(pid, 100);
    }

    #[test]
    fn test_era_emulation_pid_fd_allocation() {
        let emu = Era0_11SyscallEmulator::new();
        let mut state = HistoricalCpuState::default();

        state.eax = 2; // sys_fork
        assert_eq!(emu.emulate_syscall(&mut state).unwrap(), 101);
        state.eax = 2;
        assert_eq!(emu.emulate_syscall(&mut state).unwrap(), 102);

        state.eax = 5; // sys_open
        assert_eq!(emu.emulate_syscall(&mut state).unwrap(), 3);
        state.eax = 5;
        assert_eq!(emu.emulate_syscall(&mut state).unwrap(), 4);

        // sys_getpid still reports the emulator's own pid.
        state.eax = 20;
        assert_eq!(emu.emulate_syscall(&mut state).unwrap(), 100);
    }

    #[test]
    fn test_era_emulation_read() {
        let emu = Era0_11SyscallEmulator::new();
        let mut state = HistoricalCpuState {
            eax: 3,      // sys_read
            ebx: 0,      // stdin
            ecx: 0x1000, // buffer
            edx: 12,     // count
            ..Default::default()
        };
        let bytes_read = emu.emulate_syscall(&mut state).unwrap();
        assert_eq!(bytes_read, 12);
    }

    #[test]
    fn test_era_emulation_network() {
        let emu = Era1_0SyscallEmulator::new();
        let mut state = HistoricalCpuState {
            eax: 102, // sys_socketcall
            ebx: 1,   // socket()
            ..Default::default()
        };
        let fd = emu.emulate_syscall(&mut state).unwrap();
        assert_eq!(fd, 10);
        assert_eq!(emu.socket_call_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_vintage_sandbox() {
        let sandbox = VintageVirtualizationSandbox::new(LinuxEra::Era0_11);
        assert_eq!(sandbox.memory_limit, 16 * 1024 * 1024);
        let regs = sandbox.setup_vintage_registers();
        assert_eq!(regs.eflags, 0x200);
        sandbox.register_ldt_segment();
        assert_eq!(sandbox.simulated_ldt_entries.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_vintage_driver_io() {
        let mut trans = VintageDriverTranslator::new(LinuxEra::Era1_0, "VintageIde");
        assert!(trans.emulate_io_port(0x1F0, 0xA0).is_ok());
        assert!(trans.emulate_io_port(0x999, 0xFF).is_err());
    }

    #[test]
    fn test_package_converter() {
        let conv = VintagePackageConverter;

        // Missing input file fails honestly.
        assert!(conv
            .convert_package("/nonexistent/pkg-1.0.tar.gz", "tar.gz")
            .is_err());

        // A real tar.gz archive is extracted into a compat directory.
        let tmp = std::env::temp_dir().join("sigmaos-vintage-pkg-test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("payload")).unwrap();
        std::fs::write(tmp.join("payload/file.txt"), "vintage").unwrap();
        let archive = tmp.with_extension("tar.gz");
        let status = std::process::Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&tmp)
            .arg("payload")
            .status()
            .unwrap();
        assert!(status.success());

        let archive_str = archive.to_string_lossy().into_owned();
        let out = conv.convert_package(&archive_str, "tar.gz").unwrap();
        assert!(std::path::Path::new(&out)
            .join("payload/file.txt")
            .is_file());

        let _ = std::fs::remove_dir_all(&tmp);
        let _ = std::fs::remove_dir_all(&out);
    }
}
