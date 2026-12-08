#![allow(clippy::new_without_default)]
// network_sharing.rs

pub struct SambaShareManager {
    shares: Vec<String>,
}

impl SambaShareManager {
    pub fn new() -> Self {
        Self { shares: Vec::new() }
    }
    pub fn create_share(&mut self, path: &str) {
        self.shares.push(path.to_string());
    }
    pub fn delete_share(&mut self, path: &str) {
        self.shares.retain(|s| s != path);
    }
}

pub struct NfsExportManager {
    exports: Vec<String>,
}
impl NfsExportManager {
    pub fn new() -> Self {
        Self {
            exports: Vec::new(),
        }
    }
    pub fn add_export(&mut self, path: &str) {
        self.exports.push(path.to_string());
    }
}

/// Browse Avahi services of `service_type` (e.g. `_http._tcp`) via
/// `avahi-browse -art`. Returns discovered service instance names.
pub struct AvahiServiceBrowser;
impl AvahiServiceBrowser {
    pub fn browse(&self, service_type: &str) -> Vec<String> {
        if service_type.is_empty()
            || !service_type
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
        {
            return Vec::new();
        }
        let Ok(out) = std::process::Command::new("avahi-browse")
            .args(["-art", service_type])
            .output()
        else {
            return Vec::new();
        };
        if !out.status.success() {
            return Vec::new();
        }
        let mut names = Vec::new();
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            // avahi-browse -r output: "=;eth0;IPv4;name;service_type;domain;..."
            let fields: Vec<&str> = line.split(';').collect();
            if fields.len() >= 7 && fields[0].starts_with('=') {
                names.push(format!("{} ({})", fields[3], fields[6]));
            }
        }
        names.sort();
        names.dedup();
        names
    }
}

/// List network shares from /etc/fstab (cifs/nfs/sshfs/davfs entries)
/// plus Avahi-advertised SMB services.
pub struct NetworkBrowser;
impl NetworkBrowser {
    pub fn list_shares(&self) -> Vec<String> {
        let mut shares = Vec::new();
        if let Ok(fstab) = std::fs::read_to_string("/etc/fstab") {
            for line in fstab.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                let fields: Vec<&str> = line.split_whitespace().collect();
                if fields.len() >= 3
                    && matches!(fields[2], "cifs" | "nfs" | "nfs4" | "sshfs" | "davfs")
                {
                    shares.push(format!("{}:{}", fields[2], fields[0]));
                }
            }
        }
        let browser = AvahiServiceBrowser;
        shares.extend(browser.browse("_smb._tcp"));
        shares.sort();
        shares.dedup();
        shares
    }
}

/// Mount a remote path over SSH via `sshfs user@host:/path /mnt/point`.
pub struct SshfsMount;
impl SshfsMount {
    pub fn mount(&self, host: &str, path: &str, mountpoint: &str) -> bool {
        if host.is_empty() || path.is_empty() || mountpoint.is_empty() {
            return false;
        }
        let mnt = std::path::Path::new(mountpoint);
        if std::fs::create_dir_all(mnt).is_err() {
            return false;
        }
        std::process::Command::new("sshfs")
            .args(["-o", "ConnectTimeout=5"])
            .arg(format!("{host}:{path}"))
            .arg(mnt)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// Unmount a previously mounted sshfs path via `fusermount -u`.
    pub fn unmount(&self, mountpoint: &str) -> bool {
        std::process::Command::new("fusermount")
            .args(["-u", mountpoint])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

/// Probe a WebDAV endpoint with an HTTP `curl -sI` request.
pub struct WebDavClient;
impl WebDavClient {
    pub fn connect(&self, url: &str) -> bool {
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return false;
        }
        std::process::Command::new("curl")
            .args([
                "-sI",
                "--max-time",
                "5",
                "-o",
                "/dev/null",
                "-w",
                "%{http_code}",
            ])
            .arg(url)
            .output()
            .map(|o| {
                o.status.success()
                    && String::from_utf8_lossy(&o.stdout)
                        .trim()
                        .parse::<u16>()
                        .is_ok_and(|c| c < 500)
            })
            .unwrap_or(false)
    }
}

/// Push/pull files to a Bluetooth device over OBEX/OPP using
/// `obexftp` (requires obexftp + a running obexd).
pub struct BluetoothFileTransfer;
impl BluetoothFileTransfer {
    fn obex(&self, device: &str, command: &str, file: &str) -> bool {
        if device.is_empty() || file.is_empty() {
            return false;
        }
        // `put` sends a local file; `get` fetches a remote one.
        if command == "put" && !std::path::Path::new(file).exists() {
            return false;
        }
        use std::io::Write;
        let mut child = match std::process::Command::new("obexftp")
            .arg("-p")
            .arg(device)
            .stdin(std::process::Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => return false,
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = writeln!(stdin, "{command} {file}");
            let _ = writeln!(stdin, "quit");
        }
        child.wait().map(|s| s.success()).unwrap_or(false)
    }

    pub fn push_file(&self, device: &str, file: &str) -> bool {
        self.obex(device, "put", file)
    }
    pub fn pull_file(&self, device: &str, file: &str) -> bool {
        self.obex(device, "get", file)
    }
}

/// Mount remembered network drives via `gio mount` (GVfs).
pub struct NetworkDriveAutoMount {
    drives: Vec<String>,
}
impl NetworkDriveAutoMount {
    pub fn new() -> Self {
        Self { drives: Vec::new() }
    }
    pub fn remember_drive(&mut self, url: &str) {
        self.drives.push(url.to_string());
    }
    /// Attempt to mount every remembered drive; returns true only when
    /// all mounts succeed (or none are registered).
    pub fn automount_all(&self) -> bool {
        self.drives.iter().all(|url| {
            if !(url.starts_with("smb://")
                || url.starts_with("sftp://")
                || url.starts_with("dav://")
                || url.starts_with("davs://"))
            {
                return false;
            }
            std::process::Command::new("gio")
                .args(["mount", url])
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        })
    }
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_samba_manager() {
        let mut smb = SambaShareManager::new();
        smb.create_share("/home/public");
        assert_eq!(smb.shares.len(), 1);
        smb.delete_share("/home/public");
        assert_eq!(smb.shares.len(), 0);
    }

    #[test]
    fn test_nfs_manager() {
        let mut nfs = NfsExportManager::new();
        nfs.add_export("/srv/nfs");
        assert_eq!(nfs.exports.len(), 1);
    }

    #[test]
    fn test_avahi() {
        let avahi = AvahiServiceBrowser;
        // Invalid service type characters are rejected up front.
        assert!(avahi.browse("bad type!").is_empty());
        // A real browse may return zero or more services; just ensure it runs.
        let _ = avahi.browse("_http._tcp");
    }

    #[test]
    fn test_sshfs() {
        let sshfs = SshfsMount;
        // Empty inputs are rejected without invoking sshfs.
        assert!(!sshfs.mount("", "/remote", "/local"));
        assert!(!sshfs.mount("user@host", "", "/local"));
        assert!(!sshfs.mount("user@host", "/remote", ""));
    }

    #[test]
    fn test_bluetooth() {
        let bt = BluetoothFileTransfer;
        // Missing local file fails before touching obexftp.
        assert!(!bt.push_file("AA:BB", "/nonexistent/file.bin"));
        assert!(!bt.pull_file("", "test.txt"));
    }

    #[test]
    fn test_automount() {
        let mut auto = NetworkDriveAutoMount::new();
        auto.remember_drive("smb://server/share");
        assert_eq!(auto.drives.len(), 1);
        // Unsupported scheme is rejected without invoking gio.
        let mut bad = NetworkDriveAutoMount::new();
        bad.remember_drive("ftp://example.com/share");
        assert!(!bad.automount_all());
    }
}
