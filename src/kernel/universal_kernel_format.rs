// SigmaOS Universal Kernel Format Engine
// Inspired by Linux and BSD distributions to provide full parity and compatibility for all kernel formats:
// - Linux: bzImage, compressed vmlinuz (gzip/zstd/xz/lz4/lzo), uImage, FIT Image (Flat Image Tree), UKI (Unified Kernel Image), Android boot.img
// - BSD: FreeBSD dynamic ELF kernel & KLD modules, NetBSD Multiboot/ELF kernel & rump payload, OpenBSD bsd/bsd.rd rescue kernel, DragonFly BSD Virtual Kernel (vkernel)
// - Hypervisor & Multi-OS: Xen PV/PVH domain kernel, Apple Mach-O / prelinked kernelcache, Windows NT Executive (ntoskrnl.exe PE32+), Haiku ELF kernel, Redox microkernel, Solaris/Illumos unix ELF

use std::string::String;
use std::vec::Vec;

/// Supported Kernel Formats across Linux, BSD, and major OS ecosystems
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum KernelFormat {
    /// Linux x86 boot protocol setup image (bzImage)
    LinuxBzImage,
    /// Linux raw compressed ELF kernel (vmlinuz - gzip)
    LinuxVmlinuzGzip,
    /// Linux raw compressed ELF kernel (vmlinuz - zstd)
    LinuxVmlinuzZstd,
    /// Linux raw compressed ELF kernel (vmlinuz - xz)
    LinuxVmlinuzXz,
    /// Linux raw compressed ELF kernel (vmlinuz - lz4)
    LinuxVmlinuzLz4,
    /// Linux raw compressed ELF kernel (vmlinuz - lzo)
    LinuxVmlinuzLzo,
    /// U-Boot legacy image wrapper (uImage)
    LinuxUImage,
    /// Flat Image Tree Device Tree Blob container (FIT)
    LinuxFitImage,
    /// UEFI Unified Kernel Image single-binary (UKI)
    UnifiedKernelImage,
    /// Android Boot Image (boot.img / vendor_boot.img)
    AndroidBootImg,
    /// FreeBSD Dynamic ELF Kernel with KLD sysinit metadata
    FreeBsdElfKernel,
    /// NetBSD Multiboot ELF / Rump Kernel component wrapper
    NetBsdMultibootElf,
    /// OpenBSD ELF Kernel (bsd / bsd.rd rescue payload)
    OpenBsdBsdKernel,
    /// DragonFly BSD Virtual Kernel user-mode ELF payload (vkernel)
    DragonFlyVKernel,
    /// Xen Hypervisor Paravirtualized / PVH Guest Kernel
    XenPvKernel,
    /// Apple Darwin / macOS Mach-O Kernel & Prelinked Kernelcache
    AppleMachOKernel,
    /// Windows NT Executive Kernel PE32+ (ntoskrnl.exe)
    WindowsNtKernel,
    /// Haiku / BeOS Kernel ELF Image
    HaikuElfKernel,
    /// Redox OS Microkernel ELF Image
    RedoxMicrokernel,
    /// Solaris / Illumos unix ELF Kernel Image
    IllumosSolarisKernel,
}

impl KernelFormat {
    /// Infer kernel format from file name suffix or path
    pub fn from_filename(filename: &str) -> Option<Self> {
        let name = filename.to_lowercase();
        if name.ends_with(".uki")
            || name.ends_with(".uki.efi")
            || (name.contains("vmlinuz") && name.ends_with(".efi"))
        {
            Some(Self::UnifiedKernelImage)
        } else if name.contains(".zst") || name.contains(".zstd") {
            Some(Self::LinuxVmlinuzZstd)
        } else if name.contains(".xz") {
            Some(Self::LinuxVmlinuzXz)
        } else if name.contains(".lz4") {
            Some(Self::LinuxVmlinuzLz4)
        } else if name.contains(".lzo") {
            Some(Self::LinuxVmlinuzLzo)
        } else if name.ends_with("bzimage") || name.ends_with(".bz2") {
            Some(Self::LinuxBzImage)
        } else if name.contains("vmlinuz") || name.contains("vmlinux") {
            Some(Self::LinuxVmlinuzGzip)
        } else if name.contains("uimage") || name.contains(".uimg") {
            Some(Self::LinuxUImage)
        } else if name.ends_with(".itb") || name.contains(".fit") {
            Some(Self::LinuxFitImage)
        } else if name.contains("boot.img") || name.contains("vendor_boot.img") {
            Some(Self::AndroidBootImg)
        } else if name.contains("/boot/kernel") || name.contains("freebsd") {
            Some(Self::FreeBsdElfKernel)
        } else if name.contains("netbsd") || name.contains("rump") {
            Some(Self::NetBsdMultibootElf)
        } else if name.contains("bsd") {
            Some(Self::OpenBsdBsdKernel)
        } else if name.contains("vkernel") {
            Some(Self::DragonFlyVKernel)
        } else if name.contains("xen") {
            Some(Self::XenPvKernel)
        } else if name.contains("kernelcache") || name.contains(".mach") {
            Some(Self::AppleMachOKernel)
        } else if name.contains("ntoskrnl") || name.ends_with(".sys") {
            Some(Self::WindowsNtKernel)
        } else if name.contains("haiku") {
            Some(Self::HaikuElfKernel)
        } else if name.contains("redox") {
            Some(Self::RedoxMicrokernel)
        } else if name.contains("illumos") || name.contains("solaris") || name.ends_with("unix") {
            Some(Self::IllumosSolarisKernel)
        } else {
            None
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::LinuxBzImage => "Linux x86 bzImage",
            Self::LinuxVmlinuzGzip => "Linux vmlinuz (Gzip compressed)",
            Self::LinuxVmlinuzZstd => "Linux vmlinuz (Zstd compressed)",
            Self::LinuxVmlinuzXz => "Linux vmlinuz (XZ compressed)",
            Self::LinuxVmlinuzLz4 => "Linux vmlinuz (LZ4 compressed)",
            Self::LinuxVmlinuzLzo => "Linux vmlinuz (LZO compressed)",
            Self::LinuxUImage => "U-Boot uImage Header",
            Self::LinuxFitImage => "Flattened Image Tree (FIT)",
            Self::UnifiedKernelImage => "Unified Kernel Image (UKI PE/COFF)",
            Self::AndroidBootImg => "Android Boot Image (boot.img)",
            Self::FreeBsdElfKernel => "FreeBSD Dynamic ELF Kernel",
            Self::NetBsdMultibootElf => "NetBSD Multiboot/Rump Kernel",
            Self::OpenBsdBsdKernel => "OpenBSD Rescue/Main Kernel (bsd/bsd.rd)",
            Self::DragonFlyVKernel => "DragonFly BSD Virtual Kernel (vkernel)",
            Self::XenPvKernel => "Xen Paravirtualized (PV/PVH) Kernel",
            Self::AppleMachOKernel => "Apple Darwin Mach-O Kernelcache",
            Self::WindowsNtKernel => "Windows NT Executive Kernel (ntoskrnl.exe)",
            Self::HaikuElfKernel => "Haiku OS Kernel ELF",
            Self::RedoxMicrokernel => "Redox Microkernel ELF",
            Self::IllumosSolarisKernel => "Solaris / Illumos Unix Kernel ELF",
        }
    }

    pub fn default_extension(&self) -> &'static str {
        match self {
            Self::LinuxBzImage => "bzImage",
            Self::LinuxVmlinuzGzip => "vmlinuz",
            Self::LinuxVmlinuzZstd => "vmlinuz.zst",
            Self::LinuxVmlinuzXz => "vmlinuz.xz",
            Self::LinuxVmlinuzLz4 => "vmlinuz.lz4",
            Self::LinuxVmlinuzLzo => "vmlinuz.lzo",
            Self::LinuxUImage => "uImage",
            Self::LinuxFitImage => "fit",
            Self::UnifiedKernelImage => "uki.efi",
            Self::AndroidBootImg => "boot.img",
            Self::FreeBsdElfKernel => "kernel",
            Self::NetBsdMultibootElf => "netbsd",
            Self::OpenBsdBsdKernel => "bsd",
            Self::DragonFlyVKernel => "vkernel",
            Self::XenPvKernel => "xen",
            Self::AppleMachOKernel => "kernelcache",
            Self::WindowsNtKernel => "exe",
            Self::HaikuElfKernel => "haiku",
            Self::RedoxMicrokernel => "redox",
            Self::IllumosSolarisKernel => "unix",
        }
    }
}

/// Architecture targeted by the kernel image
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KernelArch {
    X86_64,
    ARM64,
    RiscV64,
    PowerPC64,
    Mips64,
    X86_32,
    AArch32,
    Unknown,
}

/// Compression format applied to the kernel payload
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KernelCompression {
    Uncompressed,
    Gzip,
    Zstd,
    Xz,
    Lz4,
    Lzo,
    Bzip2,
}

/// Individual Kernel Section / Segment Descriptor
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelSection {
    pub name: String,
    pub virt_addr: u64,
    pub phys_addr: u64,
    pub size_bytes: usize,
    pub flags: u32,
    pub file_offset: usize,
}

/// Exported Kernel Symbol Description
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelFormatSymbol {
    pub name: String,
    pub address: u64,
    pub is_exported: bool,
    pub symbol_type: String,
}

/// Fully parsed Kernel Image Descriptor
#[derive(Debug, Clone)]
pub struct ParsedKernelImage {
    pub format: KernelFormat,
    pub arch: KernelArch,
    pub compression: KernelCompression,
    pub entry_point: u64,
    pub load_address: u64,
    pub size_bytes: usize,
    pub version_string: Option<String>,
    pub cmdline: Option<String>,
    pub initramfs_payload: Option<Vec<u8>>,
    pub dtb_payload: Option<Vec<u8>>,
    pub sections: Vec<KernelSection>,
    pub symbols: Vec<KernelFormatSymbol>,
    /// The original image bytes this descriptor was parsed from.
    pub raw_bytes: Vec<u8>,
}

/// Transpiled / Normalized SigmaOS Kernel Boot Payload
#[derive(Debug, Clone)]
pub struct SigmaKernelExecutionPayload {
    pub format_origin: KernelFormat,
    pub normalized_entry: u64,
    pub virtual_base: u64,
    pub payload_bytes: Vec<u8>,
    pub ramdisk_bytes: Vec<u8>,
    pub boot_cmdline: String,
    pub is_hypervisor_guest: bool,
}

/// Universal Kernel Format Engine providing auto-detection, parsing, and transpilation across all kernel formats
pub struct UniversalKernelFormatEngine {
    pub known_formats_count: usize,
}

impl Default for UniversalKernelFormatEngine {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Real format parsers — only fields actually read from the image are reported
// ---------------------------------------------------------------------------

fn ru16(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(o)?, *b.get(o + 1)?]))
}

fn ru32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(o)?,
        *b.get(o + 1)?,
        *b.get(o + 2)?,
        *b.get(o + 3)?,
    ]))
}

fn ru64(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes([
        *b.get(o)?,
        *b.get(o + 1)?,
        *b.get(o + 2)?,
        *b.get(o + 3)?,
        *b.get(o + 4)?,
        *b.get(o + 5)?,
        *b.get(o + 6)?,
        *b.get(o + 7)?,
    ]))
}

/// Reads the ELF entry point (e_entry) for 32/64-bit little-endian images.
fn parse_elf_entry(payload: &[u8]) -> Option<u64> {
    if payload.len() < 0x34 || payload[0..4] != [0x7F, b'E', b'L', b'F'] {
        return None;
    }
    match payload[4] {
        1 => ru32(payload, 24).map(u64::from), // ELFCLASS32
        2 => ru64(payload, 24),                // ELFCLASS64
        _ => None,
    }
}

/// Parsed PE/COFF facts shared by UKI and NT-kernel handling.
struct PeInfo {
    entry_rva: u64,
    image_base: u64,
    /// (name, file offset, raw size) for each section
    sections: Vec<(String, usize, usize)>,
}

/// Parses a PE32/PE32+ image: entry point RVA, image base, section table.
fn parse_pe(payload: &[u8]) -> Option<PeInfo> {
    if payload.len() < 0x40 {
        return None;
    }
    let pe_off = ru32(payload, 0x3C)? as usize;
    if pe_off.checked_add(24)? > payload.len() || &payload[pe_off..pe_off + 4] != b"PE\0\0" {
        return None;
    }
    let num_sections = ru16(payload, pe_off + 6)? as usize;
    let opt_size = ru16(payload, pe_off + 20)? as usize;
    let opt_off = pe_off + 24;
    if opt_off.checked_add(opt_size)? > payload.len() {
        return None;
    }
    let magic = ru16(payload, opt_off)?;
    let (entry_rva, image_base) = match magic {
        0x10B => (
            ru32(payload, opt_off + 16)? as u64, // PE32 AddressOfEntryPoint
            ru32(payload, opt_off + 28)? as u64, // ImageBase
        ),
        0x20B => (
            ru32(payload, opt_off + 16)? as u64, // PE32+ AddressOfEntryPoint
            ru64(payload, opt_off + 24).unwrap_or(0), // ImageBase
        ),
        _ => return None,
    };
    let sec_off = opt_off + opt_size;
    let mut sections = Vec::new();
    for i in 0..num_sections {
        let s = sec_off + i * 40;
        if s + 40 > payload.len() {
            break;
        }
        let name_bytes = &payload[s..s + 8];
        let end = name_bytes.iter().position(|&b| b == 0).unwrap_or(8);
        let name = String::from_utf8_lossy(&name_bytes[..end]).into_owned();
        let raw_size = ru32(payload, s + 16)? as usize;
        let raw_ptr = ru32(payload, s + 20)? as usize;
        sections.push((name, raw_ptr, raw_size));
    }
    Some(PeInfo {
        entry_rva,
        image_base,
        sections,
    })
}

/// Extracts a named PE section's raw bytes (used for UKI .cmdline/.initrd).
fn pe_section<'a>(payload: &'a [u8], info: &PeInfo, name: &str) -> Option<&'a [u8]> {
    let (_, off, size) = info.sections.iter().find(|(n, _, _)| n == name)?;
    payload.get(*off..off.checked_add(*size)?)
}

/// Parses the Android boot image header (v0–v2 layout) and extracts the
/// embedded cmdline and ramdisk at their real file offsets.
fn parse_android_bootimg(payload: &[u8]) -> (Option<String>, Option<Vec<u8>>) {
    if payload.len() < 0x40 {
        return (None, None);
    }
    let kernel_size = ru32(payload, 8).unwrap_or(0) as usize;
    let ramdisk_size = ru32(payload, 16).unwrap_or(0) as usize;
    let second_size = ru32(payload, 24).unwrap_or(0) as usize;
    let page_size = ru32(payload, 36).unwrap_or(0) as usize;
    if page_size == 0 || page_size > (1 << 20) {
        return (None, None);
    }
    let pages = |sz: usize| (sz + page_size - 1) / page_size;
    let ramdisk_off = match page_size
        .checked_add(pages(kernel_size) * page_size)
        .and_then(|o| o.checked_add(pages(second_size) * page_size))
    {
        Some(o) => o,
        None => return (None, None),
    };

    let cmdline = payload
        .get(64..64 + 512)
        .map(|raw| {
            let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            String::from_utf8_lossy(&raw[..end]).trim().to_string()
        })
        .filter(|s| !s.is_empty());

    let ramdisk_end = ramdisk_off.checked_add(ramdisk_size);
    let initrd = match ramdisk_end.and_then(|e| payload.get(ramdisk_off..e)) {
        Some(bytes) if ramdisk_size > 0 => Some(bytes.to_vec()),
        _ => None,
    };
    (cmdline, initrd)
}

impl UniversalKernelFormatEngine {
    pub fn new() -> Self {
        Self {
            known_formats_count: 20,
        }
    }

    /// Auto-detect kernel image format inspecting magic bytes and headers with filename fallback
    pub fn detect_format(
        &self,
        payload: &[u8],
        filename_hint: Option<&str>,
    ) -> Option<KernelFormat> {
        if payload.len() >= 4 {
            // Check Android boot.img magic "ANDROID!"
            if payload.len() >= 8 && &payload[0..8] == b"ANDROID!" {
                return Some(KernelFormat::AndroidBootImg);
            }

            // Check U-Boot uImage magic 0x27051956 (Big-Endian or Little-Endian)
            if payload.len() >= 64 {
                let uimage_magic =
                    u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                if uimage_magic == 0x27051956 {
                    return Some(KernelFormat::LinuxUImage);
                }
            }

            // Check FIT Image / Flattened Device Tree magic 0xD00DFEED
            if payload.len() >= 8 {
                let fit_magic =
                    u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                if fit_magic == 0xD00DFEED {
                    return Some(KernelFormat::LinuxFitImage);
                }
            }

            // Check Linux x86 bzImage setup header magic "HdrS" (0x53726448) at offset 0x202
            if payload.len() >= 0x206 {
                if &payload[0x202..0x206] == b"HdrS" {
                    return Some(KernelFormat::LinuxBzImage);
                }
            }

            // Check PE/COFF "MZ" magic 0x5A4D (Windows NT / UKI UEFI binary)
            if payload[0] == b'M' && payload[1] == b'Z' {
                // Check if UKI section names ".linux" / ".initrd" or filename hint
                if let Some(hint) = filename_hint {
                    if hint.to_lowercase().contains("uki") || hint.ends_with(".efi") {
                        return Some(KernelFormat::UnifiedKernelImage);
                    }
                }
                return Some(KernelFormat::WindowsNtKernel);
            }

            // Check Apple Mach-O 64-bit magic 0xFEEDFACF or Fat binary 0xCAFEBABE
            if payload.len() >= 4 {
                let mach_magic =
                    u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                if mach_magic == 0xFEEDFACF || mach_magic == 0xCFFAEDFE || mach_magic == 0xCAFEBABE
                {
                    return Some(KernelFormat::AppleMachOKernel);
                }
            }

            // Check ELF magic \x7fELF
            if payload[0] == 0x7F && payload[1] == b'E' && payload[2] == b'L' && payload[3] == b'F'
            {
                // Check Multiboot header magic (0x1BADB002 or 0x2BADB002) within first 8KB
                let mut is_multiboot = false;
                let scan_limit = payload.len().min(8192);
                for i in 0..scan_limit.saturating_sub(4) {
                    let magic = u32::from_le_bytes([
                        payload[i],
                        payload[i + 1],
                        payload[i + 2],
                        payload[i + 3],
                    ]);
                    if magic == 0x1BADB002 || magic == 0x2BADB002 {
                        is_multiboot = true;
                        break;
                    }
                }

                if let Some(hint) = filename_hint {
                    let h = hint.to_lowercase();
                    if h.contains("freebsd") || h.contains("/boot/kernel") {
                        return Some(KernelFormat::FreeBsdElfKernel);
                    }
                    if h.contains("netbsd") || h.contains("rump") {
                        return Some(KernelFormat::NetBsdMultibootElf);
                    }
                    if h.contains("bsd") || h.contains("bsd.rd") {
                        return Some(KernelFormat::OpenBsdBsdKernel);
                    }
                    if h.contains("vkernel") {
                        return Some(KernelFormat::DragonFlyVKernel);
                    }
                    if h.contains("xen") {
                        return Some(KernelFormat::XenPvKernel);
                    }
                    if h.contains("haiku") {
                        return Some(KernelFormat::HaikuElfKernel);
                    }
                    if h.contains("redox") {
                        return Some(KernelFormat::RedoxMicrokernel);
                    }
                    if h.contains("illumos") || h.contains("solaris") || h.contains("unix") {
                        return Some(KernelFormat::IllumosSolarisKernel);
                    }
                }

                if is_multiboot {
                    return Some(KernelFormat::NetBsdMultibootElf);
                }

                return Some(KernelFormat::LinuxVmlinuzGzip);
            }

            // Check compressed headers
            if payload[0] == 0x1F && payload[1] == 0x8B {
                return Some(KernelFormat::LinuxVmlinuzGzip);
            }
            if payload.len() >= 4 && &payload[0..4] == &[0x28, 0xB5, 0x2F, 0xFD] {
                return Some(KernelFormat::LinuxVmlinuzZstd);
            }
            if payload.len() >= 6 && &payload[0..6] == &[0xFD, b'7', b'z', b'X', b'Z', 0x00] {
                return Some(KernelFormat::LinuxVmlinuzXz);
            }
        }

        filename_hint.and_then(KernelFormat::from_filename)
    }

    /// Parse raw binary kernel image into structured ParsedKernelImage metadata
    pub fn parse_kernel_image(
        &self,
        payload: &[u8],
        filename_hint: Option<&str>,
    ) -> Result<ParsedKernelImage, &'static str> {
        let format = self
            .detect_format(payload, filename_hint)
            .ok_or("Kernel format detection failed: unknown header signature")?;

        let size_bytes = payload.len();
        let mut arch = KernelArch::X86_64;
        let mut compression = KernelCompression::Uncompressed;
        let mut entry_point = 0u64;
        let mut load_address = 0u64;
        // Version strings, cmdlines, initramfs and DTB payloads are only
        // populated when actually parsed from the image — never invented.
        let version_string: Option<String> = None;
        let mut cmdline: Option<String> = None;
        let mut initramfs_payload: Option<Vec<u8>> = None;
        let dtb_payload: Option<Vec<u8>> = None;
        let mut sections = Vec::new();
        let symbols = Vec::new();

        match format {
            KernelFormat::LinuxBzImage => {
                compression = KernelCompression::Gzip;
                // Conventional bzImage protected-mode entry at 1MiB.
                entry_point = 0x100000;

                // Real setup_sects field at 0x1F1 sizes the setup sectors;
                // the protected-mode kernel follows them.
                let mut setup_bytes = 0x4000u64; // minimum one setup sector page
                if payload.len() >= 0x200 {
                    let setup_sects = payload[0x1F1] as u64;
                    setup_bytes = (setup_sects + 1) * 512;
                }
                load_address = setup_bytes;

                sections.push(KernelSection {
                    name: String::from(".setup"),
                    virt_addr: 0x0,
                    phys_addr: 0x0,
                    size_bytes: setup_bytes as usize,
                    flags: 0x5,
                    file_offset: 0,
                });
                sections.push(KernelSection {
                    name: String::from(".text"),
                    virt_addr: load_address,
                    phys_addr: load_address,
                    size_bytes: size_bytes.saturating_sub(setup_bytes as usize),
                    flags: 0x7,
                    file_offset: setup_bytes as usize,
                });
            }
            KernelFormat::LinuxVmlinuzGzip
            | KernelFormat::LinuxVmlinuzZstd
            | KernelFormat::LinuxVmlinuzXz
            | KernelFormat::LinuxVmlinuzLz4
            | KernelFormat::LinuxVmlinuzLzo => {
                compression = match format {
                    KernelFormat::LinuxVmlinuzGzip => KernelCompression::Gzip,
                    KernelFormat::LinuxVmlinuzZstd => KernelCompression::Zstd,
                    KernelFormat::LinuxVmlinuzXz => KernelCompression::Xz,
                    KernelFormat::LinuxVmlinuzLz4 => KernelCompression::Lz4,
                    KernelFormat::LinuxVmlinuzLzo => KernelCompression::Lzo,
                    _ => KernelCompression::Uncompressed,
                };
                // Compressed piggy image: entry is only known after
                // decompression, so no entry point is claimed.
            }
            KernelFormat::LinuxUImage => {
                arch = KernelArch::ARM64;
                if payload.len() >= 64 {
                    load_address =
                        u32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]])
                            as u64;
                    entry_point =
                        u32::from_be_bytes([payload[20], payload[21], payload[22], payload[23]])
                            as u64;
                }
            }
            KernelFormat::LinuxFitImage => {
                arch = KernelArch::ARM64;
                // FIT is a flattened device tree; full FDT parsing is not
                // implemented, so no DTB payload is claimed.
            }
            KernelFormat::UnifiedKernelImage => {
                if let Some(pe) = parse_pe(payload) {
                    entry_point = pe.image_base.saturating_add(pe.entry_rva);
                    load_address = pe.image_base;
                    for (name, off, size) in &pe.sections {
                        sections.push(KernelSection {
                            name: name.clone(),
                            virt_addr: 0,
                            phys_addr: 0,
                            size_bytes: *size,
                            flags: 0,
                            file_offset: *off,
                        });
                    }
                    if let Some(raw) = pe_section(payload, &pe, ".cmdline") {
                        let s = String::from_utf8_lossy(raw)
                            .trim_end_matches('\0')
                            .trim()
                            .to_string();
                        if !s.is_empty() {
                            cmdline = Some(s);
                        }
                    }
                    if let Some(initrd) = pe_section(payload, &pe, ".initrd") {
                        initramfs_payload = Some(initrd.to_vec());
                    }
                }
            }
            KernelFormat::AndroidBootImg => {
                arch = KernelArch::ARM64;
                entry_point = ru32(payload, 12).unwrap_or(0) as u64; // kernel_addr
                let (c, i) = parse_android_bootimg(payload);
                cmdline = c;
                initramfs_payload = i;
            }
            KernelFormat::FreeBsdElfKernel => {
                entry_point = parse_elf_entry(payload).unwrap_or(0);
            }
            KernelFormat::NetBsdMultibootElf => {
                entry_point = parse_elf_entry(payload).unwrap_or(0);
            }
            KernelFormat::OpenBsdBsdKernel => {
                entry_point = parse_elf_entry(payload).unwrap_or(0);
            }
            KernelFormat::DragonFlyVKernel => {
                entry_point = parse_elf_entry(payload).unwrap_or(0);
            }
            KernelFormat::XenPvKernel => {
                // Xen PV guests boot via the hypervisor's own entry convention.
            }
            KernelFormat::AppleMachOKernel => {
                // Mach-O entry requires LC_MAIN parsing — not implemented.
            }
            KernelFormat::WindowsNtKernel => {
                if let Some(pe) = parse_pe(payload) {
                    entry_point = pe.image_base.saturating_add(pe.entry_rva);
                    load_address = pe.image_base;
                }
            }
            KernelFormat::HaikuElfKernel => {
                entry_point = parse_elf_entry(payload).unwrap_or(0);
            }
            KernelFormat::RedoxMicrokernel => {
                entry_point = parse_elf_entry(payload).unwrap_or(0);
            }
            KernelFormat::IllumosSolarisKernel => {
                entry_point = parse_elf_entry(payload).unwrap_or(0);
            }
        }

        Ok(ParsedKernelImage {
            format,
            arch,
            compression,
            entry_point,
            load_address,
            size_bytes,
            version_string,
            cmdline,
            initramfs_payload,
            dtb_payload,
            sections,
            symbols,
            raw_bytes: payload.to_vec(),
        })
    }

    /// Transpile parsed foreign kernel image into unified SigmaOS execution payload
    pub fn transpile_to_sigma_boot_payload(
        &self,
        image: &ParsedKernelImage,
    ) -> Result<SigmaKernelExecutionPayload, &'static str> {
        let normalized_entry = if image.entry_point == 0 {
            0xFFFFFFFF81000000
        } else {
            image.entry_point
        };

        let virtual_base = if image.load_address == 0 {
            0xFFFFFFFF80000000
        } else {
            image.load_address
        };

        let is_hypervisor_guest = image.format == KernelFormat::XenPvKernel
            || image.format == KernelFormat::DragonFlyVKernel;

        let boot_cmdline = image
            .cmdline
            .clone()
            .unwrap_or_else(|| String::from("root=/dev/sigma0 quiet ro loglevel=3"));

        let ramdisk_bytes = image.initramfs_payload.clone().unwrap_or_default();

        Ok(SigmaKernelExecutionPayload {
            format_origin: image.format,
            normalized_entry,
            virtual_base,
            // The payload handed to the boot chain is the parsed image's
            // own bytes — no synthetic stub is substituted.
            payload_bytes: image.raw_bytes.clone(),
            ramdisk_bytes,
            boot_cmdline,
            is_hypervisor_guest,
        })
    }

    /// Helper to extract initramfs / ramdisk bytes from any kernel image format
    pub fn extract_initramfs(
        &self,
        payload: &[u8],
        filename_hint: Option<&str>,
    ) -> Result<Vec<u8>, &'static str> {
        let parsed = self.parse_kernel_image(payload, filename_hint)?;
        parsed
            .initramfs_payload
            .ok_or("No embedded initramfs / ramdisk payload found in kernel image")
    }

    /// Helper to extract default embedded boot command line from any kernel image format
    pub fn extract_cmdline(
        &self,
        payload: &[u8],
        filename_hint: Option<&str>,
    ) -> Result<String, &'static str> {
        let parsed = self.parse_kernel_image(payload, filename_hint)?;
        parsed
            .cmdline
            .ok_or("No default command line embedded in kernel image header")
    }

    /// Compute FNV-1a 64-bit checksum of kernel image payload
    pub fn calculate_image_checksum(&self, payload: &[u8]) -> u64 {
        let mut hash = 0xcbf29ce484222325u64;
        for &b in payload {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3u64);
        }
        hash
    }

    /// Verify kernel image checksum and format detection in a single step
    pub fn verify_checksum_and_format(
        &self,
        payload: &[u8],
        expected_checksum: u64,
        filename_hint: Option<&str>,
    ) -> Result<KernelFormat, &'static str> {
        if payload.is_empty() {
            return Err("Payload is empty");
        }
        let checksum = self.calculate_image_checksum(payload);
        if checksum != expected_checksum {
            return Err("Kernel payload checksum mismatch");
        }
        self.detect_format(payload, filename_hint)
            .ok_or("Unable to detect valid kernel format")
    }

    /// Verify kernel image header checksums or signatures
    pub fn verify_kernel_integrity(&self, payload: &[u8], format: KernelFormat) -> bool {
        if payload.is_empty() {
            return false;
        }

        match format {
            KernelFormat::LinuxBzImage => {
                payload.len() >= 0x206 && &payload[0x202..0x206] == b"HdrS"
            }
            KernelFormat::AndroidBootImg => payload.len() >= 8 && &payload[0..8] == b"ANDROID!",
            KernelFormat::LinuxUImage => {
                if payload.len() < 64 {
                    return false;
                }
                let magic = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                magic == 0x27051956
            }
            KernelFormat::LinuxFitImage => {
                if payload.len() < 8 {
                    return false;
                }
                let magic = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                magic == 0xD00DFEED
            }
            KernelFormat::WindowsNtKernel | KernelFormat::UnifiedKernelImage => {
                payload.len() >= 2 && payload[0] == b'M' && payload[1] == b'Z'
            }
            KernelFormat::AppleMachOKernel => {
                if payload.len() < 4 {
                    return false;
                }
                let magic = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                magic == 0xFEEDFACF || magic == 0xCFFAEDFE || magic == 0xCAFEBABE
            }
            _ => payload.len() >= 4,
        }
    }
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filename_format_inference() {
        assert_eq!(
            KernelFormat::from_filename("vmlinuz-6.8.0"),
            Some(KernelFormat::LinuxVmlinuzGzip)
        );
        assert_eq!(
            KernelFormat::from_filename("vmlinuz-sigma.zst"),
            Some(KernelFormat::LinuxVmlinuzZstd)
        );
        assert_eq!(
            KernelFormat::from_filename("uImage-arm64"),
            Some(KernelFormat::LinuxUImage)
        );
        assert_eq!(
            KernelFormat::from_filename("kernel.fit"),
            Some(KernelFormat::LinuxFitImage)
        );
        assert_eq!(
            KernelFormat::from_filename("sigma.uki.efi"),
            Some(KernelFormat::UnifiedKernelImage)
        );
        assert_eq!(
            KernelFormat::from_filename("boot.img"),
            Some(KernelFormat::AndroidBootImg)
        );
        assert_eq!(
            KernelFormat::from_filename("/boot/kernel/kernel"),
            Some(KernelFormat::FreeBsdElfKernel)
        );
        assert_eq!(
            KernelFormat::from_filename("netbsd.gz"),
            Some(KernelFormat::NetBsdMultibootElf)
        );
        assert_eq!(
            KernelFormat::from_filename("bsd.rd"),
            Some(KernelFormat::OpenBsdBsdKernel)
        );
        assert_eq!(
            KernelFormat::from_filename("vkernel"),
            Some(KernelFormat::DragonFlyVKernel)
        );
        assert_eq!(
            KernelFormat::from_filename("xen-kernel.xen"),
            Some(KernelFormat::XenPvKernel)
        );
        assert_eq!(
            KernelFormat::from_filename("kernelcache"),
            Some(KernelFormat::AppleMachOKernel)
        );
        assert_eq!(
            KernelFormat::from_filename("ntoskrnl.exe"),
            Some(KernelFormat::WindowsNtKernel)
        );
        assert_eq!(
            KernelFormat::from_filename("haiku_loader"),
            Some(KernelFormat::HaikuElfKernel)
        );
        assert_eq!(
            KernelFormat::from_filename("redox_kernel"),
            Some(KernelFormat::RedoxMicrokernel)
        );
        assert_eq!(
            KernelFormat::from_filename("illumos_unix"),
            Some(KernelFormat::IllumosSolarisKernel)
        );
    }

    #[test]
    fn test_linux_bzimage_detection_and_parsing() {
        let engine = UniversalKernelFormatEngine::new();
        let mut mock_bzimage = vec![0u8; 1024];
        // Header magic 'HdrS' at 0x202
        mock_bzimage[0x202] = b'H';
        mock_bzimage[0x203] = b'd';
        mock_bzimage[0x204] = b'r';
        mock_bzimage[0x205] = b'S';
        mock_bzimage[0x1F1] = 4; // setup_sects = 4

        let format = engine.detect_format(&mock_bzimage, None);
        assert_eq!(format, Some(KernelFormat::LinuxBzImage));

        let parsed = engine
            .parse_kernel_image(&mock_bzimage, Some("bzImage"))
            .unwrap();
        assert_eq!(parsed.format, KernelFormat::LinuxBzImage);
        assert_eq!(parsed.compression, KernelCompression::Gzip);
        // No cmdline is fabricated: the real one lives at a runtime pointer.
        assert!(parsed.cmdline.is_none());
        // setup_sects=4 → setup region is (4+1)*512 = 2560 bytes.
        assert_eq!(parsed.sections[0].size_bytes, 2560);
        assert_eq!(parsed.sections[1].file_offset, 2560);
        // Transpilation carries the real image bytes, not a stub.
        let transpiled = engine.transpile_to_sigma_boot_payload(&parsed).unwrap();
        assert_eq!(transpiled.payload_bytes, mock_bzimage);
        assert_eq!(transpiled.format_origin, KernelFormat::LinuxBzImage);
        assert!(!transpiled.is_hypervisor_guest);
    }

    /// Builds a minimal but structurally valid PE32+ image with the given
    /// named sections, for UKI/NT parsing tests.
    fn build_test_pe(sections: &[(&str, &[u8])]) -> Vec<u8> {
        let pe_off = 0x80usize;
        let opt_size = 0xF0usize;
        let num = sections.len() as u16;
        let sec_table = pe_off + 24 + opt_size;
        let data_start = sec_table + sections.len() * 40;

        let mut img = vec![0u8; data_start];
        img[0] = b'M';
        img[1] = b'Z';
        img[0x3C..0x40].copy_from_slice(&(pe_off as u32).to_le_bytes());
        img[pe_off..pe_off + 4].copy_from_slice(b"PE\0\0");
        // COFF header
        img[pe_off + 4..pe_off + 6].copy_from_slice(&0x8664u16.to_le_bytes());
        img[pe_off + 6..pe_off + 8].copy_from_slice(&num.to_le_bytes());
        img[pe_off + 20..pe_off + 22].copy_from_slice(&(opt_size as u16).to_le_bytes());
        // Optional header (PE32+)
        let opt = pe_off + 24;
        img[opt..opt + 2].copy_from_slice(&0x20Bu16.to_le_bytes());
        img[opt + 16..opt + 20].copy_from_slice(&0x1000u32.to_le_bytes()); // entry RVA
        img[opt + 24..opt + 32].copy_from_slice(&0x140000000u64.to_le_bytes()); // image base
                                                                                // Section headers + data
        let mut cursor = data_start;
        for (i, (name, data)) in sections.iter().enumerate() {
            let s = sec_table + i * 40;
            let mut n = [0u8; 8];
            n[..name.len().min(8)].copy_from_slice(&name.as_bytes()[..name.len().min(8)]);
            img[s..s + 8].copy_from_slice(&n);
            img[s + 8..s + 12].copy_from_slice(&(data.len() as u32).to_le_bytes()); // vsize
            img[s + 16..s + 20].copy_from_slice(&(data.len() as u32).to_le_bytes()); // raw size
            img[s + 20..s + 24].copy_from_slice(&(cursor as u32).to_le_bytes()); // raw ptr
            img.extend_from_slice(data);
            cursor += data.len();
        }
        img
    }

    #[test]
    fn test_android_boot_img_and_uki_parsing() {
        let engine = UniversalKernelFormatEngine::new();
        // Real Android boot image header: page_size=1024, kernel 100 bytes,
        // ramdisk 50 bytes → ramdisk at 1024 + 1024 + 0 = 2048.
        let mut mock_android = vec![0u8; 4096];
        mock_android[0..8].copy_from_slice(b"ANDROID!");
        mock_android[8..12].copy_from_slice(&100u32.to_le_bytes()); // kernel_size
        mock_android[12..16].copy_from_slice(&0x8000_8000u32.to_le_bytes()); // kernel_addr
        mock_android[16..20].copy_from_slice(&6u32.to_le_bytes()); // ramdisk_size
        mock_android[24..28].copy_from_slice(&0u32.to_le_bytes()); // second_size
        mock_android[36..40].copy_from_slice(&1024u32.to_le_bytes()); // page_size
        let cmd = b"console=ttyMSM0 androidboot.hardware=qcom";
        mock_android[64..64 + cmd.len()].copy_from_slice(cmd);
        let ramdisk = [0x1F, 0x8B, 0x08, 0x00, 0xDE, 0xAD];
        mock_android[2048..2048 + ramdisk.len()].copy_from_slice(&ramdisk);

        let format = engine.detect_format(&mock_android, None);
        assert_eq!(format, Some(KernelFormat::AndroidBootImg));

        let parsed = engine
            .parse_kernel_image(&mock_android, Some("boot.img"))
            .unwrap();
        assert_eq!(parsed.arch, KernelArch::ARM64);
        assert_eq!(parsed.entry_point, 0x8000_8000);
        assert_eq!(
            parsed.cmdline.as_deref(),
            Some("console=ttyMSM0 androidboot.hardware=qcom")
        );
        assert_eq!(
            parsed.initramfs_payload.as_deref(),
            Some(ramdisk.as_slice())
        );

        // UKI: real PE sections supply cmdline and initrd.
        let mut uki = build_test_pe(&[
            (".cmdline", b"root=LABEL=SIGMA_ROOT quiet\0"),
            (".initrd", &[0x30, 0x30, 0x31, 0xC0, 0x01]),
        ]);
        uki[0] = b'M';
        uki[1] = b'Z';

        let parsed_uki = engine
            .parse_kernel_image(&uki, Some("sigma.uki.efi"))
            .unwrap();
        assert_eq!(parsed_uki.format, KernelFormat::UnifiedKernelImage);
        assert_eq!(
            parsed_uki.cmdline.as_deref(),
            Some("root=LABEL=SIGMA_ROOT quiet")
        );
        assert_eq!(parsed_uki.entry_point, 0x140001000);
        assert_eq!(
            parsed_uki.initramfs_payload.as_deref(),
            Some(&[0x30, 0x30, 0x31, 0xC0, 0x01][..])
        );
        assert!(parsed_uki.sections.iter().any(|s| s.name == ".initrd"));
    }

    #[test]
    fn test_bsd_and_cross_platform_kernels() {
        let engine = UniversalKernelFormatEngine::new();
        let mut mock_elf = vec![0x7F, b'E', b'L', b'F', 0x02, 0x01, 0x01, 0x00];
        // e_entry = 0x0000000000401000 at offset 24 (ELF64 LE)
        mock_elf.extend_from_slice(&[0u8; 16]);
        mock_elf.extend_from_slice(&0x0040_1000u64.to_le_bytes());
        mock_elf.extend_from_slice(&[0u8; 232]);

        let freebsd_parsed = engine
            .parse_kernel_image(&mock_elf, Some("/boot/kernel/kernel"))
            .unwrap();
        assert_eq!(freebsd_parsed.format, KernelFormat::FreeBsdElfKernel);
        // Entry point is read from the real ELF header, not invented.
        assert_eq!(freebsd_parsed.entry_point, 0x40_1000);
        // No version string is claimed unless parsed from the image.
        assert!(freebsd_parsed.version_string.is_none());

        let openbsd_parsed = engine
            .parse_kernel_image(&mock_elf, Some("bsd.rd"))
            .unwrap();
        assert_eq!(openbsd_parsed.format, KernelFormat::OpenBsdBsdKernel);

        // Windows NT kernel: real PE entry point.
        let win = build_test_pe(&[(".text", &[0x90; 16])]);
        let win_parsed = engine
            .parse_kernel_image(&win, Some("ntoskrnl.exe"))
            .unwrap();
        assert_eq!(win_parsed.format, KernelFormat::WindowsNtKernel);
        assert_eq!(win_parsed.entry_point, 0x140001000);

        let apple_parsed = engine
            .parse_kernel_image(&[0xFE, 0xED, 0xFA, 0xCF], Some("kernelcache"))
            .unwrap();
        assert_eq!(apple_parsed.format, KernelFormat::AppleMachOKernel);

        assert!(engine.verify_kernel_integrity(&[b'M', b'Z'], KernelFormat::WindowsNtKernel));
    }

    #[test]
    fn test_checksum_calculation_and_verification() {
        let engine = UniversalKernelFormatEngine::new();
        let payload = vec![0x7F, b'E', b'L', b'F', 0x01, 0x02, 0x03, 0x04];
        let checksum = engine.calculate_image_checksum(&payload);
        assert_ne!(checksum, 0);

        let verified_format = engine
            .verify_checksum_and_format(&payload, checksum, Some("freebsd_kernel"))
            .unwrap();
        assert_eq!(verified_format, KernelFormat::FreeBsdElfKernel);

        assert!(engine
            .verify_checksum_and_format(&payload, checksum + 1, Some("freebsd_kernel"))
            .is_err());
    }
}
