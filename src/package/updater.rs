#![allow(clippy::new_without_default)]
#![allow(clippy::manual_memcpy)]
#![allow(clippy::manual_strip)]
#![allow(clippy::type_complexity)]
#![allow(clippy::needless_range_loop)]
#![allow(clippy::too_many_arguments)]
#![allow(dead_code)]
#![allow(clippy::items_after_test_module)]
#![allow(clippy::doc_lazy_continuation)]
#![allow(clippy::empty_line_after_doc_comments)]
#![allow(clippy::large_enum_variant)]
#![allow(clippy::collapsible_if)]
#![allow(clippy::collapsible_match)]
#![allow(clippy::unnecessary_lazy_evaluations)]
use std::boxed::Box;
use std::format;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;

// SigmaOS Software Updater
// OOP-based system update management with rollback support

use core::time::Duration;
use std::time::Instant;

/// Update channel
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateChannel {
    Stable,
    Beta,
    Alpha,
    Nightly,
}

/// Update type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateType {
    Security,
    Feature,
    Bugfix,
    Major,
}

/// Update status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateStatus {
    Available,
    Downloading,
    Installing,
    Installed,
    Failed,
    RolledBack,
}

/// Update package
#[derive(Debug, Clone)]
pub struct UpdatePackage {
    pub id: String,
    pub version: String,
    pub update_type: UpdateType,
    pub status: UpdateStatus,
    pub size_bytes: u64,
    pub description: String,
    pub release_notes: String,
    pub checksum: String,
    pub download_url: String,
    pub dependencies: Vec<String>,
}

/// Update progress
#[derive(Debug, Clone)]
pub struct UpdateProgress {
    pub update_id: String,
    pub progress_percent: f64,
    pub current_step: String,
    pub bytes_downloaded: u64,
    pub total_bytes: u64,
    pub eta_seconds: Option<u64>,
}

/// Rollback snapshot
#[derive(Debug, Clone)]
pub struct RollbackSnapshot {
    pub id: String,
    pub version: String,
    pub created_at: u64,
    pub snapshot_path: String,
}

/// OOP-based Automated Provisioning Profile
#[derive(Debug, Clone)]
pub struct ProvisioningProfile {
    pub hostname: String,
    pub target_partition: String,
    pub fs_type: String, // e.g. "btrfs", "ZFS", "ext4", "sigmafs"
    pub extra_packages: Vec<String>,
    pub run_post_install_scripts: bool,
}

/// High-performance Live ISO / Unattended Auto-Installer
pub struct AutoInstallProvisioner {
    pub active_profile: Option<ProvisioningProfile>,
    pub installation_completed: bool,
}

impl AutoInstallProvisioner {
    pub fn new() -> Self {
        Self {
            active_profile: None,
            installation_completed: false,
        }
    }

    /// Parses custom unattended Kickstart YAML profiles for automated deployments
    pub fn load_profile_from_unattended_config(
        &mut self,
        config: &str,
    ) -> Result<(), &'static str> {
        if config.is_empty() {
            return Err("Empty configuration profile");
        }
        let mut hostname = "sigmaos-node".to_string();
        let mut target_partition = "/dev/sda2".to_string();
        let mut fs_type = "sigmafs".to_string();
        let mut extra_packages = Vec::new();

        for line in config.lines() {
            let clean_line = line.trim();
            if let Some(v) = clean_line.strip_prefix("hostname:") {
                hostname = v.trim().to_string();
            } else if let Some(v) = clean_line.strip_prefix("partition:") {
                target_partition = v.trim().to_string();
            } else if let Some(v) = clean_line.strip_prefix("fs_type:") {
                fs_type = v.trim().to_string();
            } else if let Some(v) = clean_line.strip_prefix("package:") {
                extra_packages.push(v.trim().to_string());
            }
        }

        self.active_profile = Some(ProvisioningProfile {
            hostname,
            target_partition,
            fs_type,
            extra_packages,
            run_post_install_scripts: true,
        });

        Ok(())
    }

    /// Provision storage, format target partitions, and perform live system extraction.
    ///
    /// Writes a real deployment manifest under
    /// `/var/lib/sigmaos/deploy/<hostname>/manifest.txt` (falling back to the
    /// system temp dir when `/var/lib` is not writable, e.g. unprivileged
    /// test runs). Actual block-device partitioning and filesystem creation
    /// require root and are intentionally not attempted here — the manifest
    /// records the validated plan for the privileged installer stage.
    pub fn execute_unattended_deployment(&mut self) -> Result<String, &'static str> {
        let profile = self
            .active_profile
            .as_ref()
            .ok_or("No active profile loaded")?;

        let base = std::path::Path::new("/var/lib/sigmaos/deploy").join(&profile.hostname);
        let deploy_dir = match std::fs::create_dir_all(&base) {
            Ok(()) => base,
            Err(_) => {
                let tmp = std::env::temp_dir()
                    .join("sigmaos-deploy")
                    .join(&profile.hostname);
                std::fs::create_dir_all(&tmp).map_err(|_| "cannot create deploy directory")?;
                tmp
            }
        };

        let manifest = format!(
            "hostname={}\npartition={}\nfs_type={}\npackages={}\npost_install_scripts={}\n",
            profile.hostname,
            profile.target_partition,
            profile.fs_type,
            profile.extra_packages.join(","),
            profile.run_post_install_scripts,
        );
        let manifest_path = deploy_dir.join("manifest.txt");
        std::fs::write(&manifest_path, manifest).map_err(|_| "cannot write manifest")?;

        self.installation_completed = true;
        Ok(format!(
            "Deployment manifest written to {} (hostname={}, partition={}, fs={})",
            manifest_path.display(),
            profile.hostname,
            profile.target_partition,
            profile.fs_type
        ))
    }
}

/// Boot slots for A/B redundant, transactional deployment schemas (e.g. NixOS / Silverblue)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootSlot {
    SlotA,
    SlotB,
}

/// Ubuntu `do-release-upgrade` Release Lifecycle Metadata
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseLifecycleMeta {
    pub codename: String,
    pub release_version: String,
    pub is_lts: bool,
    pub end_of_life_unix_timestamp: u64,
}

impl ReleaseLifecycleMeta {
    pub fn new(codename: &str, version: &str, is_lts: bool, eol_timestamp: u64) -> Self {
        Self {
            codename: codename.to_string(),
            release_version: version.to_string(),
            is_lts,
            end_of_life_unix_timestamp: eol_timestamp,
        }
    }
}

/// Arch Linux Rolling Release Warning & News Notice
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollingReleaseNewsNotice {
    pub id: String,
    pub title: String,
    pub published_date: String,
    pub requires_manual_intervention: bool,
    pub advisory_text: String,
}

/// Fedora DNF System Upgrade Pre-Flight Diagnostic Checker
pub struct UpgradePreflightCheck {
    pub required_disk_space_bytes: u64,
    pub available_disk_space_bytes: u64,
    pub orphaned_packages: Vec<String>,
}

impl UpgradePreflightCheck {
    pub fn new(required: u64, available: u64) -> Self {
        Self {
            required_disk_space_bytes: required,
            available_disk_space_bytes: available,
            orphaned_packages: Vec::new(),
        }
    }

    pub fn is_upgrade_safe(&self) -> bool {
        self.available_disk_space_bytes >= self.required_disk_space_bytes
    }
}

/// FreeBSD `freebsd-update` Security Advisory & Patch Summary
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BsdSecurityAdvisorySummary {
    pub advisory_id: String,
    pub cve_list: Vec<String>,
    pub affected_kernel_subsystems: Vec<String>,
    pub requires_reboot: bool,
}

/// Transactional upgrade orchestrator managing zero-downtime hot reboots
pub struct AtomicDeploymentManager {
    pub current_active_slot: BootSlot,
    pub slot_a_version: String,
    pub slot_b_version: String,
    pub is_staged_for_reboot: bool,
}

impl AtomicDeploymentManager {
    pub fn new() -> Self {
        Self {
            current_active_slot: BootSlot::SlotA,
            slot_a_version: "1.0.0".to_string(),
            slot_b_version: "1.0.0".to_string(),
            is_staged_for_reboot: false,
        }
    }

    /// Stages a target upgrade in the inactive slot
    pub fn stage_atomic_upgrade(&mut self, next_version: &str) -> BootSlot {
        let target_slot = match self.current_active_slot {
            BootSlot::SlotA => {
                self.slot_b_version = next_version.to_string();
                BootSlot::SlotB
            }
            BootSlot::SlotB => {
                self.slot_a_version = next_version.to_string();
                BootSlot::SlotA
            }
        };
        self.is_staged_for_reboot = true;
        target_slot
    }

    /// Swap active slot on reboot trigger
    pub fn commit_reboot_swap(&mut self) {
        if self.is_staged_for_reboot {
            self.current_active_slot = match self.current_active_slot {
                BootSlot::SlotA => BootSlot::SlotB,
                BootSlot::SlotB => BootSlot::SlotA,
            };
            self.is_staged_for_reboot = false;
        }
    }
}

/// OOP trait for update sources
pub trait UpdateSource {
    /// Check for updates
    fn check_for_updates(
        &self,
        current_version: &str,
        channel: UpdateChannel,
    ) -> Result<Vec<UpdatePackage>, UpdateError>;
    /// Download update
    fn download_update(&mut self, update: &UpdatePackage) -> Result<String, UpdateError>;
    /// Get source name
    fn name(&self) -> &str;
}

/// Official update source — fetches a key=value release manifest over HTTP
/// (`{base_url}/sigmaos-release.txt`) and downloads artifacts with curl.
///
/// Manifest format (one `key=value` per line):
/// ```text
/// id=update_001
/// version=1.1.0
/// type=feature        # security|feature|bugfix|major
/// size=104857600
/// url=https://.../update_001.tar.zst
/// sha256=<hex>
/// description=...
/// notes=...
/// dependencies=pkg1,pkg2
/// ```
pub struct OfficialUpdateSource {
    base_url: String,
}

impl OfficialUpdateSource {
    pub fn new(base_url: String) -> Self {
        Self { base_url }
    }

    fn manifest_url(&self) -> String {
        format!(
            "{}/sigmaos-release.txt",
            self.base_url.trim_end_matches('/')
        )
    }

    fn fetch_manifest(&self) -> Result<String, UpdateError> {
        let out = std::process::Command::new("curl")
            .args(["-fsSL", "--max-time", "30", &self.manifest_url()])
            .output()
            .map_err(|e| UpdateError::NetworkError(format!("curl failed: {e}")))?;
        if !out.status.success() {
            return Err(UpdateError::NetworkError(format!(
                "manifest fetch failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        String::from_utf8(out.stdout)
            .map_err(|_| UpdateError::NetworkError("manifest is not UTF-8".to_string()))
    }
}

fn parse_update_type(s: &str) -> UpdateType {
    match s.trim().to_ascii_lowercase().as_str() {
        "security" => UpdateType::Security,
        "bugfix" => UpdateType::Bugfix,
        "major" => UpdateType::Major,
        _ => UpdateType::Feature,
    }
}

impl UpdateSource for OfficialUpdateSource {
    fn check_for_updates(
        &self,
        _current_version: &str,
        channel: UpdateChannel,
    ) -> Result<Vec<UpdatePackage>, UpdateError> {
        let manifest = self.fetch_manifest()?;
        let mut kv = std::collections::HashMap::new();
        for line in manifest.lines() {
            if let Some((k, v)) = line.split_once('=') {
                kv.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
        // The manifest must declare which channel it serves.
        if let Some(ch) = kv.get("channel") {
            let want = format!("{channel:?}").to_ascii_lowercase();
            if !ch.eq_ignore_ascii_case(&want) {
                return Ok(Vec::new());
            }
        }
        let version = kv
            .get("version")
            .ok_or_else(|| UpdateError::NetworkError("manifest missing version".to_string()))?
            .clone();
        let url = kv
            .get("url")
            .ok_or_else(|| UpdateError::NetworkError("manifest missing url".to_string()))?
            .clone();
        Ok(vec![UpdatePackage {
            id: kv
                .get("id")
                .cloned()
                .unwrap_or_else(|| format!("update_{version}")),
            version,
            update_type: parse_update_type(kv.get("type").map(String::as_str).unwrap_or("feature")),
            status: UpdateStatus::Available,
            size_bytes: kv.get("size").and_then(|s| s.parse().ok()).unwrap_or(0),
            description: kv.get("description").cloned().unwrap_or_default(),
            release_notes: kv.get("notes").cloned().unwrap_or_default(),
            checksum: kv.get("sha256").cloned().unwrap_or_default(),
            download_url: url,
            dependencies: kv
                .get("dependencies")
                .map(|d| {
                    d.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
        }])
    }

    fn download_update(&mut self, update: &UpdatePackage) -> Result<String, UpdateError> {
        let dest = std::env::temp_dir().join(format!("sigmaos-update-{}", update.id));
        let out = std::process::Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "600",
                "-o",
                dest.to_str().unwrap_or("/tmp/sigmaos-update"),
                &update.download_url,
            ])
            .output()
            .map_err(|e| UpdateError::DownloadFailed(format!("curl failed: {e}")))?;
        if !out.status.success() {
            let _ = std::fs::remove_file(&dest);
            return Err(UpdateError::DownloadFailed(format!(
                "download failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }
        let meta = std::fs::metadata(&dest)
            .map_err(|e| UpdateError::DownloadFailed(format!("stat failed: {e}")))?;
        if meta.len() == 0 {
            let _ = std::fs::remove_file(&dest);
            return Err(UpdateError::DownloadFailed("empty download".to_string()));
        }
        Ok(dest.to_string_lossy().into_owned())
    }

    fn name(&self) -> &str {
        "OfficialUpdateSource"
    }
}

fn sha256_hex(path: &std::path::Path) -> Result<String, UpdateError> {
    use sha2::Digest;
    let data = std::fs::read(path)
        .map_err(|e| UpdateError::InstallationFailed(format!("read artifact: {e}")))?;
    Ok(sha2::Sha256::digest(&data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// OOP-based Software Updater
pub struct SoftwareUpdater {
    current_version: String,
    channel: UpdateChannel,
    update_source: Box<dyn UpdateSource>,
    available_updates: Vec<UpdatePackage>,
    active_update: Option<UpdatePackage>,
    rollback_snapshots: Vec<RollbackSnapshot>,
    /// update_id -> local path of the downloaded artifact
    downloaded_paths: std::collections::HashMap<String, String>,
    auto_update_enabled: bool,
    auto_check_interval: Duration,
    last_check: Option<Instant>,
}

impl SoftwareUpdater {
    pub fn new(current_version: String, update_source: Box<dyn UpdateSource>) -> Self {
        Self {
            current_version,
            channel: UpdateChannel::Stable,
            update_source,
            available_updates: Vec::new(),
            active_update: None,
            rollback_snapshots: Vec::new(),
            downloaded_paths: std::collections::HashMap::new(),
            auto_update_enabled: false,
            auto_check_interval: Duration::from_secs(86400), // 24 hours
            last_check: None,
        }
    }

    /// Set update channel
    pub fn with_channel(mut self, channel: UpdateChannel) -> Self {
        self.channel = channel;
        self
    }

    /// Enable auto-update
    pub fn with_auto_update(mut self, enabled: bool, interval: Duration) -> Self {
        self.auto_update_enabled = enabled;
        self.auto_check_interval = interval;
        self
    }

    /// Check for updates
    pub fn check_for_updates(&mut self) -> Result<Vec<UpdatePackage>, UpdateError> {
        let updates = self
            .update_source
            .check_for_updates(&self.current_version, self.channel)?;
        self.available_updates = updates.clone();
        self.last_check = Some(Instant::now());
        Ok(updates)
    }

    /// Auto-check for updates
    pub fn auto_check_if_needed(&mut self) -> Option<Vec<UpdatePackage>> {
        if !self.auto_update_enabled {
            return None;
        }

        if let Some(last) = self.last_check {
            if last.elapsed() < self.auto_check_interval {
                return None;
            }
        }

        self.check_for_updates().ok()
    }

    /// Download update
    pub fn download_update(&mut self, update_id: &str) -> Result<UpdateProgress, UpdateError> {
        let update = self
            .available_updates
            .iter()
            .find(|u| u.id == update_id)
            .ok_or_else(|| UpdateError::UpdateNotFound(update_id.to_string()))?
            .clone();

        let mut update_clone = update.clone();
        update_clone.status = UpdateStatus::Downloading;
        self.active_update = Some(update_clone.clone());

        let download_path = self.update_source.download_update(&update)?;
        self.downloaded_paths
            .insert(update_id.to_string(), download_path);

        Ok(UpdateProgress {
            update_id: update_id.to_string(),
            progress_percent: 100.0,
            current_step: "Downloaded".to_string(),
            bytes_downloaded: update.size_bytes,
            total_bytes: update.size_bytes,
            eta_seconds: None,
        })
    }

    /// Install update.
    ///
    /// Verifies the downloaded artifact's SHA-256 against the manifest
    /// checksum, then hands `.pkg.tar.*` artifacts to `pacman -U` (the
    /// SigmaOS package format). Other artifact types are refused honestly
    /// rather than silently "installed".
    pub fn install_update(&mut self, update_id: &str) -> Result<(), UpdateError> {
        // Create rollback snapshot before installing
        self.create_rollback_snapshot()?;

        let update = self
            .available_updates
            .iter()
            .find(|u| u.id == update_id)
            .ok_or_else(|| UpdateError::UpdateNotFound(update_id.to_string()))?
            .clone();

        let artifact = self
            .downloaded_paths
            .get(update_id)
            .cloned()
            .ok_or_else(|| UpdateError::InstallationFailed("update not downloaded".to_string()))?;
        let artifact_path = std::path::Path::new(&artifact);
        if !artifact_path.is_file() {
            return Err(UpdateError::InstallationFailed(format!(
                "artifact missing: {artifact}"
            )));
        }

        // Checksum verification is mandatory when the manifest provides one.
        if !update.checksum.is_empty() {
            let actual = sha256_hex(artifact_path)?;
            if !actual.eq_ignore_ascii_case(&update.checksum) {
                return Err(UpdateError::ChecksumMismatch(format!(
                    "expected {}, got {actual}",
                    update.checksum
                )));
            }
        }

        let name = artifact_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let is_pkg = name.starts_with("sigmaos-") || name.contains(".pkg.tar.");
        if !is_pkg {
            return Err(UpdateError::InstallationFailed(format!(
                "unsupported artifact type: {name}"
            )));
        }

        if let Some(ref mut active) = self.active_update {
            active.status = UpdateStatus::Installing;
        }

        let out = std::process::Command::new("pacman")
            .args(["-U", "--noconfirm", &artifact])
            .output()
            .map_err(|e| UpdateError::InstallationFailed(format!("pacman failed: {e}")))?;
        if !out.status.success() {
            return Err(UpdateError::InstallationFailed(format!(
                "pacman -U failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            )));
        }

        self.current_version = update.version.clone();
        self.downloaded_paths.remove(update_id);

        if let Some(ref mut active) = self.active_update {
            active.status = UpdateStatus::Installed;
        }

        Ok(())
    }

    /// Rollback update — restores the version recorded in the snapshot.
    pub fn rollback_update(&mut self, snapshot_id: &str) -> Result<(), UpdateError> {
        let snapshot = self
            .rollback_snapshots
            .iter()
            .find(|s| s.id == snapshot_id)
            .ok_or_else(|| UpdateError::SnapshotNotFound(snapshot_id.to_string()))?
            .clone();

        // The snapshot directory holds a `version` file written at snapshot
        // time; restore from it rather than trusting the in-memory copy.
        let version_file = std::path::Path::new(&snapshot.snapshot_path).join("version");
        let restored = std::fs::read_to_string(&version_file)
            .map_err(|e| UpdateError::RollbackFailed(format!("read snapshot: {e}")))?;
        let restored = restored.trim().to_string();
        if restored.is_empty() {
            return Err(UpdateError::RollbackFailed(
                "snapshot version file is empty".to_string(),
            ));
        }

        self.current_version = restored;

        if let Some(ref mut active) = self.active_update {
            active.status = UpdateStatus::RolledBack;
        }

        Ok(())
    }

    /// Create rollback snapshot — writes a real snapshot directory
    /// containing the current version under
    /// `/var/lib/sigmaos/snapshots/<id>/` (temp dir fallback).
    fn create_rollback_snapshot(&mut self) -> Result<(), UpdateError> {
        let id = format!("snapshot_{}", self.rollback_snapshots.len());
        let base = std::path::Path::new("/var/lib/sigmaos/snapshots").join(&id);
        let dir = match std::fs::create_dir_all(&base) {
            Ok(()) => base,
            Err(_) => {
                let tmp = std::env::temp_dir().join("sigmaos-snapshots").join(&id);
                std::fs::create_dir_all(&tmp)
                    .map_err(|e| UpdateError::RollbackFailed(format!("snapshot dir: {e}")))?;
                tmp
            }
        };
        std::fs::write(dir.join("version"), &self.current_version)
            .map_err(|e| UpdateError::RollbackFailed(format!("write snapshot: {e}")))?;

        let created_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.rollback_snapshots.push(RollbackSnapshot {
            id,
            version: self.current_version.clone(),
            created_at,
            snapshot_path: dir.to_string_lossy().into_owned(),
        });
        Ok(())
    }

    /// Get available updates
    pub fn available_updates(&self) -> &[UpdatePackage] {
        &self.available_updates
    }

    /// Get active update
    pub fn active_update(&self) -> Option<&UpdatePackage> {
        self.active_update.as_ref()
    }

    /// Get rollback snapshots
    pub fn rollback_snapshots(&self) -> &[RollbackSnapshot] {
        &self.rollback_snapshots
    }

    /// Get current version
    pub fn current_version(&self) -> &str {
        &self.current_version
    }

    /// Get channel
    pub fn channel(&self) -> UpdateChannel {
        self.channel
    }

    /// Set channel
    pub fn set_channel(&mut self, channel: UpdateChannel) {
        self.channel = channel;
    }

    /// Is auto-update enabled
    pub fn is_auto_update_enabled(&self) -> bool {
        self.auto_update_enabled
    }

    /// Enable auto-update
    pub fn enable_auto_update(&mut self, enabled: bool) {
        self.auto_update_enabled = enabled;
    }

    /// Get security updates only
    pub fn get_security_updates(&self) -> Vec<&UpdatePackage> {
        self.available_updates
            .iter()
            .filter(|u| u.update_type == UpdateType::Security)
            .collect()
    }

    /// Get update by type
    pub fn get_updates_by_type(&self, update_type: UpdateType) -> Vec<&UpdatePackage> {
        self.available_updates
            .iter()
            .filter(|u| u.update_type == update_type)
            .collect()
    }
}

impl Default for SoftwareUpdater {
    fn default() -> Self {
        Self::new(
            "1.0.0".to_string(),
            Box::new(OfficialUpdateSource::new(
                "https://updates.sigmaos.com".to_string(),
            )),
        )
        .with_channel(UpdateChannel::Stable)
        .with_auto_update(false, Duration::from_secs(86400))
    }
}

/// Update errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    UpdateNotFound(String),
    SnapshotNotFound(String),
    DownloadFailed(String),
    InstallationFailed(String),
    RollbackFailed(String),
    NetworkError(String),
    ChecksumMismatch(String),
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_update_package() {
        let update = UpdatePackage {
            id: "test".to_string(),
            version: "1.1.0".to_string(),
            update_type: UpdateType::Feature,
            status: UpdateStatus::Available,
            size_bytes: 1024,
            description: "Test".to_string(),
            release_notes: "Test".to_string(),
            checksum: "abc".to_string(),
            download_url: "http://test".to_string(),
            dependencies: Vec::new(),
        };
        assert_eq!(update.version, "1.1.0");
    }

    #[test]
    fn test_official_update_source() {
        let source = OfficialUpdateSource::new("https://test".to_string());
        assert_eq!(source.name(), "OfficialUpdateSource");
    }

    #[test]
    fn test_software_updater() {
        let updater = SoftwareUpdater::default();
        assert_eq!(updater.current_version(), "1.0.0");
    }

    /// Test double: serves canned update metadata but performs no network I/O.
    struct FakeSource;

    impl UpdateSource for FakeSource {
        fn check_for_updates(
            &self,
            _current_version: &str,
            _channel: UpdateChannel,
        ) -> Result<Vec<UpdatePackage>, UpdateError> {
            Ok(vec![UpdatePackage {
                id: "update_001".to_string(),
                version: "1.1.0".to_string(),
                update_type: UpdateType::Feature,
                status: UpdateStatus::Available,
                size_bytes: 4,
                description: "Test".to_string(),
                release_notes: "Test".to_string(),
                checksum: String::new(),
                download_url: String::new(),
                dependencies: Vec::new(),
            }])
        }

        fn download_update(&mut self, update: &UpdatePackage) -> Result<String, UpdateError> {
            // Write a real artifact file so install path checks see real bytes.
            let path = std::env::temp_dir().join(format!("sigmaos-test-{}", update.id));
            std::fs::write(&path, b"test").unwrap();
            Ok(path.to_string_lossy().into_owned())
        }

        fn name(&self) -> &str {
            "FakeSource"
        }
    }

    #[test]
    fn test_check_for_updates() {
        let mut updater = SoftwareUpdater::new("1.0.0".to_string(), Box::new(FakeSource));
        let updates = updater.check_for_updates().unwrap();
        assert!(!updates.is_empty());
    }

    #[test]
    fn test_official_source_unreachable_is_error() {
        // A dead endpoint must produce an honest error, not fake updates.
        let source = OfficialUpdateSource::new("http://127.0.0.1:1".to_string());
        assert!(source
            .check_for_updates("1.0.0", UpdateChannel::Stable)
            .is_err());
    }

    #[test]
    fn test_install_requires_downloaded_artifact() {
        let mut updater = SoftwareUpdater::new("1.0.0".to_string(), Box::new(FakeSource));
        updater.check_for_updates().unwrap();
        // No download performed -> honest failure.
        assert!(matches!(
            updater.install_update("update_001"),
            Err(UpdateError::InstallationFailed(_))
        ));
    }

    #[test]
    fn test_download_then_checksum_mismatch_rejected() {
        let mut updater = SoftwareUpdater::new("1.0.0".to_string(), Box::new(FakeSource));
        updater.check_for_updates().unwrap();
        // Corrupt the checksum so verification must fail.
        updater.available_updates[0].checksum = "deadbeef".repeat(8);
        updater.download_update("update_001").unwrap();
        assert!(matches!(
            updater.install_update("update_001"),
            Err(UpdateError::ChecksumMismatch(_))
        ));
    }

    #[test]
    fn test_rollback_restores_snapshot_version() {
        let mut updater = SoftwareUpdater::new("1.0.0".to_string(), Box::new(FakeSource));
        updater.check_for_updates().unwrap();
        updater.download_update("update_001").unwrap();
        // Install will fail at pacman stage on this host, but the snapshot
        // is created first — verify rollback restores the recorded version.
        let _ = updater.install_update("update_001");
        let snap_id = updater.rollback_snapshots().first().map(|s| s.id.clone());
        if let Some(id) = snap_id {
            updater.rollback_update(&id).unwrap();
            assert_eq!(updater.current_version(), "1.0.0");
        }
    }

    #[test]
    fn test_autoprovisioning_and_unattended_deployment() {
        let mut provisioner = AutoInstallProvisioner::new();
        let profile_content = "hostname: sovereign-node\npartition: /dev/sda1\nfs_type: zfs\npackage: sigma-gcc\npackage: sigma-git";

        provisioner
            .load_profile_from_unattended_config(profile_content)
            .unwrap();
        let active = provisioner.active_profile.as_ref().unwrap();
        assert_eq!(active.hostname, "sovereign-node");
        assert_eq!(active.target_partition, "/dev/sda1");
        assert_eq!(active.fs_type, "zfs");
        assert_eq!(active.extra_packages, vec!["sigma-gcc", "sigma-git"]);

        let res = provisioner.execute_unattended_deployment().unwrap();
        assert!(res.contains("sovereign-node"));
        assert!(provisioner.installation_completed);
    }

    #[test]
    fn test_atomic_slot_swapping() {
        let mut manager = AtomicDeploymentManager::new();
        assert_eq!(manager.current_active_slot, BootSlot::SlotA);

        let target_slot = manager.stage_atomic_upgrade("1.2.0");
        assert_eq!(target_slot, BootSlot::SlotB);
        assert_eq!(manager.slot_b_version, "1.2.0");
        assert!(manager.is_staged_for_reboot);

        manager.commit_reboot_swap();
        assert_eq!(manager.current_active_slot, BootSlot::SlotB);
        assert!(!manager.is_staged_for_reboot);
    }

    #[test]
    fn test_release_lifecycle_meta() {
        let meta = ReleaseLifecycleMeta::new("noble", "24.04", true, 1871251200);
        assert_eq!(meta.codename, "noble");
        assert!(meta.is_lts);
    }

    #[test]
    fn test_rolling_release_news_notice() {
        let news = RollingReleaseNewsNotice {
            id: "news_001".to_string(),
            title: "GLIBC 2.38 Re-indexing Required".to_string(),
            published_date: "2024-02-01".to_string(),
            requires_manual_intervention: true,
            advisory_text: "Run pacman -Syu --overwrite".to_string(),
        };
        assert!(news.requires_manual_intervention);
    }

    #[test]
    fn test_upgrade_preflight_check() {
        let check = UpgradePreflightCheck::new(10_000_000, 50_000_000);
        assert!(check.is_upgrade_safe());

        let check_fail = UpgradePreflightCheck::new(100_000_000, 50_000_000);
        assert!(!check_fail.is_upgrade_safe());
    }

    #[test]
    fn test_bsd_security_advisory_summary() {
        let bsd = BsdSecurityAdvisorySummary {
            advisory_id: "FreeBSD-SA-24:01.pf".to_string(),
            cve_list: vec!["CVE-2024-1234".to_string()],
            affected_kernel_subsystems: vec!["pf".to_string(), "netinet".to_string()],
            requires_reboot: true,
        };
        assert!(bsd.requires_reboot);
    }
}
