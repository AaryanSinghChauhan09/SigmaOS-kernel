use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq)]
pub enum FsFormat {
    FAT32,
    ExFAT,
    EXT4,
    NTFS,
}

impl FsFormat {
    /// mkfs binary / `-t` argument for this filesystem.
    fn mkfs_spec(&self) -> (&'static str, &'static str) {
        match self {
            FsFormat::FAT32 => ("mkfs.vfat", "vfat"),
            FsFormat::ExFAT => ("mkfs.exfat", "exfat"),
            FsFormat::EXT4 => ("mkfs.ext4", "ext4"),
            FsFormat::NTFS => ("mkfs.ntfs", "ntfs"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlockDevice {
    pub path: String,
    pub is_system_partition: bool,
    pub is_mounted: bool,
    pub size_bytes: u64,
}

pub struct MintstickFlasher {
    pub target_device: BlockDevice,
    pub iso_path: String,
    pub progress: f64,
    /// Expected SHA-256 (hex) of the ISO image. When `None`,
    /// `verify_checksum` falls back to a `<iso>.sha256` sidecar file.
    pub expected_checksum: Option<String>,
}

impl MintstickFlasher {
    pub fn new(target_device: BlockDevice, iso_path: String) -> Self {
        Self {
            target_device,
            iso_path,
            progress: 0.0,
            expected_checksum: None,
        }
    }

    pub fn with_checksum(mut self, sha256_hex: &str) -> Self {
        self.expected_checksum = Some(sha256_hex.to_lowercase());
        self
    }

    pub fn validate_safety(&self) -> Result<(), &'static str> {
        if self.target_device.is_system_partition {
            return Err("Cannot flash system partition");
        }
        if self.target_device.is_mounted {
            return Err("Target device is mounted");
        }
        if self.target_device.path.is_empty() {
            return Err("Empty device path");
        }
        Ok(())
    }

    /// Format the target device with the requested filesystem by
    /// running the real mkfs backend for that filesystem.
    pub fn format_device(&mut self, format: FsFormat) -> Result<(), String> {
        self.validate_safety().map_err(str::to_string)?;
        let (bin_name, fs_type) = format.mkfs_spec();
        // SIGMAOS_MKFS overrides the mkfs binary (tests/custom setups);
        // otherwise prefer the fs-specific mkfs.* tool, then `mkfs -t`.
        let bin = std::env::var_os("SIGMAOS_MKFS")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_file())
            .or_else(|| find_on_path(bin_name))
            .or_else(|| find_on_path("mkfs"));
        let Some(bin) = bin else {
            return Err(format!("no mkfs backend found for {fs_type}"));
        };
        let specific = bin.file_name().map(|n| n == bin_name).unwrap_or(false);
        let mut cmd = std::process::Command::new(&bin);
        if !specific {
            cmd.arg("-t").arg(fs_type);
        }
        cmd.arg(&self.target_device.path);
        let out = cmd.output().map_err(|e| format!("mkfs: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "mkfs {} failed ({}): {}",
                fs_type,
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(())
    }

    /// Write the ISO image to the target device byte-for-byte
    /// (dd-style streaming copy), updating `progress` as bytes are
    /// written and fsyncing before reporting completion.
    pub fn start_flashing(&mut self) -> Result<(), String> {
        self.validate_safety().map_err(str::to_string)?;
        let iso = std::path::Path::new(&self.iso_path);
        if !iso.is_file() {
            return Err(format!("ISO image not found: {}", self.iso_path));
        }
        let total = std::fs::metadata(iso)
            .map_err(|e| format!("stat iso: {e}"))?
            .len();
        let mut src = std::fs::File::open(iso).map_err(|e| format!("open iso: {e}"))?;
        let mut dst = std::fs::OpenOptions::new()
            .write(true)
            .open(&self.target_device.path)
            .map_err(|e| format!("open device {}: {e}", self.target_device.path))?;

        use std::io::{Read, Write};
        self.progress = 0.0;
        let mut buf = vec![0u8; 1 << 20];
        let mut written = 0u64;
        loop {
            let n = src.read(&mut buf).map_err(|e| format!("read iso: {e}"))?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n])
                .map_err(|e| format!("write device: {e}"))?;
            written += n as u64;
            self.progress = if total > 0 {
                written as f64 / total as f64 * 100.0
            } else {
                100.0
            };
        }
        dst.flush().map_err(|e| format!("flush device: {e}"))?;
        dst.sync_all().map_err(|e| format!("sync device: {e}"))?;
        self.progress = 100.0;
        Ok(())
    }

    /// Compute the SHA-256 of the ISO image and compare it against
    /// the configured checksum (or a `<iso>.sha256` sidecar file).
    /// Returns `false` when no reference checksum is available —
    /// verification cannot be claimed without one.
    pub fn verify_checksum(&self) -> bool {
        let Some(expected) = self.expected_checksum.clone().or_else(|| {
            let sidecar = format!("{}.sha256", self.iso_path);
            std::fs::read_to_string(&sidecar)
                .ok()
                .and_then(|c| c.split_whitespace().next().map(str::to_string))
        }) else {
            return false;
        };
        let Ok(bytes) = std::fs::read(&self.iso_path) else {
            return false;
        };
        let digest = format!("{:x}", Sha256::digest(&bytes));
        digest == expected.to_lowercase()
    }
}

fn find_on_path(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(tag: &str, contents: &[u8]) -> String {
        let p = std::env::temp_dir().join(format!(
            "sigmaos-flasher-{tag}-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::write(&p, contents).unwrap();
        p.to_string_lossy().into_owned()
    }

    fn dev(path: &str, system: bool, mounted: bool) -> BlockDevice {
        BlockDevice {
            path: path.to_string(),
            is_system_partition: system,
            is_mounted: mounted,
            size_bytes: 1 << 20,
        }
    }

    #[test]
    fn test_safety_validator_system() {
        let flasher = MintstickFlasher::new(dev("/dev/sda1", true, false), "image.iso".into());
        assert!(flasher.validate_safety().is_err());
    }

    #[test]
    fn test_safety_validator_mounted() {
        let flasher = MintstickFlasher::new(dev("/dev/sdb1", false, true), "image.iso".into());
        assert!(flasher.validate_safety().is_err());
    }

    #[test]
    fn test_safety_validator_ok() {
        let target = temp_file("dev-ok", b"");
        let flasher = MintstickFlasher::new(dev(&target, false, false), "image.iso".into());
        assert!(flasher.validate_safety().is_ok());
    }

    // SIGMAOS_MKFS/PATH are process-global; keep both backend cases in
    // one test so parallel tests cannot race on them.
    #[test]
    fn test_formatting_backends() {
        // Success path: fake mkfs honoring -t <fs> <dev>.
        let target = temp_file("fmt-target", b"");
        let fake_mkfs = temp_file(
            "mkfs",
            b"#!/bin/sh\nfor last; do :; done\n[ -n \"$last\" ] && exit 0 || exit 1\n",
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake_mkfs, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::env::set_var("SIGMAOS_MKFS", &fake_mkfs);
        let mut flasher = MintstickFlasher::new(dev(&target, false, false), "image.iso".into());
        assert!(flasher.format_device(FsFormat::FAT32).is_ok());

        // Failure path: no backend resolvable -> honest error.
        let saved_path = std::env::var_os("PATH");
        std::env::set_var("SIGMAOS_MKFS", "/nonexistent-mkfs");
        let empty_dir = std::env::temp_dir().join(format!(
            "sigmaos-empty-path-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&empty_dir).unwrap();
        std::env::set_var("PATH", &empty_dir);
        let target2 = temp_file("fmt-fail", b"");
        let mut flasher2 = MintstickFlasher::new(dev(&target2, false, false), "image.iso".into());
        assert!(flasher2.format_device(FsFormat::EXT4).is_err());

        if let Some(p) = saved_path {
            std::env::set_var("PATH", p);
        }
        std::env::remove_var("SIGMAOS_MKFS");
    }

    #[test]
    fn test_flashing_writes_real_bytes() {
        let payload = b"SIGMAOS-ISO-PAYLOAD-0123456789";
        let iso = temp_file("iso", payload);
        let target = temp_file("flash-target", &vec![0u8; payload.len() * 2]);
        let mut flasher = MintstickFlasher::new(dev(&target, false, false), iso);
        assert!(flasher.start_flashing().is_ok());
        assert_eq!(flasher.progress, 100.0);
        let written = std::fs::read(&target).unwrap();
        assert_eq!(&written[..payload.len()], payload);
    }

    #[test]
    fn test_flashing_missing_iso_errors() {
        let target = temp_file("flash-missing", b"");
        let mut flasher =
            MintstickFlasher::new(dev(&target, false, false), "/nonexistent/image.iso".into());
        assert!(flasher.start_flashing().is_err());
    }

    #[test]
    fn test_verify_checksum() {
        let payload = b"checksum-me";
        let iso = temp_file("iso-sum", payload);
        let digest = format!("{:x}", Sha256::digest(payload));
        let flasher =
            MintstickFlasher::new(dev("/tmp/x", false, false), iso.clone()).with_checksum(&digest);
        assert!(flasher.verify_checksum());

        let bad = MintstickFlasher::new(dev("/tmp/x", false, false), iso).with_checksum("deadbeef");
        assert!(!bad.verify_checksum());

        // No checksum configured and no sidecar -> honest false.
        let iso2 = temp_file("iso-nosum", payload);
        let none = MintstickFlasher::new(dev("/tmp/x", false, false), iso2);
        assert!(!none.verify_checksum());
    }
}
