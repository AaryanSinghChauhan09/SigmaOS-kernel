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

// SigmaOS System Restore Snapshots
// OOP-based system snapshot and restore functionality

use crate::klib::btreemap::BTreeMap;
use crate::klib::path::PathBuf;

/// Seconds since the Unix epoch, read from the real system clock.
#[derive(Debug, Clone, Copy)]
pub struct SystemTime {
    secs: u64,
}
pub const UNIX_EPOCH: u64 = 0;

impl SystemTime {
    pub fn now() -> Self {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        SystemTime { secs }
    }
    pub fn duration_since(&self, earlier: u64) -> Result<Duration, ()> {
        Ok(Duration {
            secs: self.secs.saturating_sub(earlier),
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Duration {
    secs: u64,
}
impl Duration {
    pub fn from_secs(s: u64) -> Self {
        Duration { secs: s }
    }
    pub fn as_secs(&self) -> u64 {
        self.secs
    }
}

/// Snapshot metadata
#[derive(Debug, Clone)]
pub struct SnapshotMetadata {
    pub id: String,
    pub name: String,
    pub timestamp: u64,
    pub description: String,
    pub size_bytes: u64,
    pub is_bootable: bool,
}

/// Snapshot configuration
#[derive(Debug, Clone)]
pub struct SnapshotConfig {
    pub max_snapshots: usize,
    pub auto_snapshot_enabled: bool,
    pub auto_snapshot_interval_hours: u64,
    pub include_system_files: bool,
    pub include_user_data: bool,
}

impl Default for SnapshotConfig {
    fn default() -> Self {
        Self {
            max_snapshots: 10,
            auto_snapshot_enabled: false,
            auto_snapshot_interval_hours: 24,
            include_system_files: true,
            include_user_data: false,
        }
    }
}

/// Snapshot result
#[derive(Debug, Clone)]
pub struct SnapshotResult {
    pub success: bool,
    pub snapshot_id: Option<String>,
    pub bytes_written: u64,
    pub duration_seconds: u64,
    pub message: String,
}

/// Restore result
#[derive(Debug, Clone)]
pub struct RestoreResult {
    pub success: bool,
    pub snapshot_id: String,
    pub files_restored: usize,
    pub duration_seconds: u64,
    pub message: String,
}

// ============================================================================
// Real filesystem helpers for snapshot storage
// ============================================================================

fn snap_base_dir(base: &PathBuf) -> std::path::PathBuf {
    std::path::PathBuf::from(base.to_string_lossy())
}

fn snap_dir(base: &PathBuf, id: &str) -> std::path::PathBuf {
    snap_base_dir(base).join(id)
}

fn io_err(context: &str, e: std::io::Error) -> SnapshotError {
    SnapshotError::IoError(format!("{context}: {e}"))
}

fn metadata_json(meta: &SnapshotMetadata) -> String {
    fn esc(s: &str) -> String {
        s.replace('\\', "\\\\").replace('"', "\\\"")
    }
    format!(
        "{{\"id\":\"{}\",\"name\":\"{}\",\"timestamp\":{},\"description\":\"{}\",\"size_bytes\":{},\"is_bootable\":{}}}",
        esc(&meta.id),
        esc(&meta.name),
        meta.timestamp,
        esc(&meta.description),
        meta.size_bytes,
        meta.is_bootable
    )
}

fn json_field(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{key}\":\"");
    let start = text.find(&pat)? + pat.len();
    let rest = &text[start..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(match n {
                        'n' => '\n',
                        't' => '\t',
                        other => other,
                    });
                }
            }
            other => out.push(other),
        }
    }
    None
}

fn parse_metadata_json(text: &str) -> Option<SnapshotMetadata> {
    let get = |k: &str| json_field(text, k);
    let timestamp = text
        .split("\"timestamp\":")
        .nth(1)?
        .split(|c: char| c == ',' || c == '}')
        .next()?
        .trim()
        .parse::<u64>()
        .ok()?;
    let size_bytes = text
        .split("\"size_bytes\":")
        .nth(1)?
        .split(|c: char| c == ',' || c == '}')
        .next()?
        .trim()
        .parse::<u64>()
        .ok()?;
    let is_bootable = text.contains("\"is_bootable\":true");
    Some(SnapshotMetadata {
        id: get("id")?,
        name: get("name")?,
        timestamp,
        description: get("description").unwrap_or_default(),
        size_bytes,
        is_bootable,
    })
}

/// Write metadata.json + snapshot.bin (+ optional merkle_root.txt)
/// into `<base>/<id>/`, creating directories as needed.
fn write_snapshot_dir(
    base: &PathBuf,
    metadata: &SnapshotMetadata,
    data: &[u8],
    merkle_root: Option<&str>,
) -> Result<(), SnapshotError> {
    let dir = snap_dir(base, &metadata.id);
    std::fs::create_dir_all(&dir).map_err(|e| io_err("create snapshot dir", e))?;
    std::fs::write(dir.join("metadata.json"), metadata_json(metadata))
        .map_err(|e| io_err("write metadata.json", e))?;
    std::fs::write(dir.join("snapshot.bin"), data).map_err(|e| io_err("write snapshot.bin", e))?;
    if let Some(root) = merkle_root {
        std::fs::write(dir.join("merkle_root.txt"), root)
            .map_err(|e| io_err("write merkle_root.txt", e))?;
    }
    Ok(())
}

fn read_snapshot_data(base: &PathBuf, id: &str) -> Result<Vec<u8>, SnapshotError> {
    let path = snap_dir(base, id).join("snapshot.bin");
    std::fs::read(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            SnapshotError::FileNotFound(path.display().to_string())
        } else {
            io_err("read snapshot.bin", e)
        }
    })
}

fn remove_snapshot_dir(base: &PathBuf, id: &str) -> Result<(), SnapshotError> {
    let dir = snap_dir(base, id);
    match std::fs::remove_dir_all(&dir) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io_err("remove snapshot dir", e)),
    }
}

/// Scan `<base>/` for snapshot directories with a parseable
/// metadata.json — picks up snapshots created by earlier runs.
fn list_snapshots_disk(base: &PathBuf) -> Vec<SnapshotMetadata> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(snap_base_dir(base)) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let meta_path = dir.join("metadata.json");
        if let Ok(text) = std::fs::read_to_string(&meta_path) {
            if let Some(meta) = parse_metadata_json(&text) {
                if meta.id == entry.file_name().to_string_lossy() {
                    out.push(meta);
                }
            }
        }
    }
    out
}

/// Merge the in-memory registry with on-disk snapshots (disk wins on
/// id collision — it is the durable record).
fn merged_snapshots(
    mem: &BTreeMap<String, SnapshotMetadata>,
    base: &PathBuf,
) -> Vec<SnapshotMetadata> {
    let mut map = BTreeMap::new();
    for (id, m) in mem {
        map.insert(id.clone(), m.clone());
    }
    for m in list_snapshots_disk(base) {
        map.insert(m.id.clone(), m);
    }
    let mut v: Vec<_> = map.values().cloned().collect();
    v.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
    v
}

/// Snapshot payload format: a sequence of framed records
/// `[u32 path_len][path][u64 data_len][data]` bundling real system
/// state files. `capture_system_state` produces this; restore parses
/// it and writes the files back.
const SNAPSHOT_STATE_FILES: &[&str] = &[
    "/etc/os-release",
    "/etc/hostname",
    "/etc/hosts",
    "/etc/resolv.conf",
    "/etc/machine-id",
];

fn capture_state_bundle() -> Vec<u8> {
    let mut out = Vec::new();
    for path in SNAPSHOT_STATE_FILES {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        out.extend_from_slice(&(path.len() as u32).to_le_bytes());
        out.extend_from_slice(path.as_bytes());
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        out.extend_from_slice(&bytes);
    }
    out
}

/// Parse a state bundle and write each file back to its recorded
/// absolute path. Returns the number of files restored.
fn restore_state_bundle(data: &[u8]) -> Result<usize, SnapshotError> {
    let mut count = 0usize;
    let mut i = 0usize;
    while i + 4 <= data.len() {
        let plen = u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as usize;
        i += 4;
        if i + plen + 8 > data.len() {
            return Err(SnapshotError::SerializationError(
                "truncated path record".to_string(),
            ));
        }
        let path = String::from_utf8_lossy(&data[i..i + plen]).into_owned();
        i += plen;
        let dlen = u64::from_le_bytes(data[i..i + 8].try_into().unwrap()) as usize;
        i += 8;
        if i + dlen > data.len() {
            return Err(SnapshotError::SerializationError(
                "truncated data record".to_string(),
            ));
        }
        let bytes = &data[i..i + dlen];
        i += dlen;
        let dest = std::path::Path::new(&path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io_err("restore: create parent", e))?;
        }
        std::fs::write(dest, bytes).map_err(|e| io_err("restore: write file", e))?;
        count += 1;
    }
    Ok(count)
}

/// OOP trait for snapshot storage strategies
pub trait SnapshotStorage {
    /// Create a snapshot
    fn create_snapshot(
        &mut self,
        metadata: SnapshotMetadata,
        data: &[u8],
    ) -> Result<SnapshotResult, SnapshotError>;
    /// Restore from snapshot
    fn restore_snapshot(&mut self, snapshot_id: &str) -> Result<RestoreResult, SnapshotError>;
    /// List snapshots
    fn list_snapshots(&self) -> Vec<SnapshotMetadata>;
    /// Delete snapshot
    fn delete_snapshot(&mut self, snapshot_id: &str) -> Result<(), SnapshotError>;
    /// Get strategy name
    fn name(&self) -> &str;
}

/// File-based snapshot storage
pub struct FileSnapshotStorage {
    base_path: PathBuf,
    snapshots: BTreeMap<String, SnapshotMetadata>,
    config: SnapshotConfig,
}

impl FileSnapshotStorage {
    pub fn new(base_path: PathBuf, config: SnapshotConfig) -> Self {
        Self {
            base_path,
            snapshots: BTreeMap::new(),
            config,
        }
    }
}

impl SnapshotStorage for FileSnapshotStorage {
    fn create_snapshot(
        &mut self,
        metadata: SnapshotMetadata,
        data: &[u8],
    ) -> Result<SnapshotResult, SnapshotError> {
        let start = std::time::Instant::now();

        // Check max snapshots limit
        if self.snapshots.len() >= self.config.max_snapshots {
            if let Some(oldest_id) = self.find_oldest_snapshot() {
                self.delete_snapshot(&oldest_id)?;
            }
        }

        write_snapshot_dir(&self.base_path, &metadata, data, None)?;
        self.snapshots.insert(metadata.id.clone(), metadata.clone());

        Ok(SnapshotResult {
            success: true,
            snapshot_id: Some(metadata.id.clone()),
            bytes_written: data.len() as u64,
            duration_seconds: start.elapsed().as_secs(),
            message: format!("Snapshot created: {}", metadata.name),
        })
    }

    fn restore_snapshot(&mut self, snapshot_id: &str) -> Result<RestoreResult, SnapshotError> {
        let start = std::time::Instant::now();

        // Prefer the on-disk record; fall back to the in-memory map.
        let metadata = list_snapshots_disk(&self.base_path)
            .into_iter()
            .find(|m| m.id == snapshot_id)
            .or_else(|| {
                self.snapshots
                    .get(snapshot_id)
                    .cloned()
                    .ok_or_else(|| SnapshotError::SnapshotNotFound(snapshot_id.to_string()))
                    .ok()
            })
            .ok_or_else(|| SnapshotError::SnapshotNotFound(snapshot_id.to_string()))?;

        let data = read_snapshot_data(&self.base_path, snapshot_id)?;
        let files_restored = restore_state_bundle(&data)?;

        Ok(RestoreResult {
            success: true,
            snapshot_id: snapshot_id.to_string(),
            files_restored,
            duration_seconds: start.elapsed().as_secs(),
            message: format!("Restored from snapshot: {}", metadata.name),
        })
    }

    fn list_snapshots(&self) -> Vec<SnapshotMetadata> {
        merged_snapshots(&self.snapshots, &self.base_path)
    }

    fn delete_snapshot(&mut self, snapshot_id: &str) -> Result<(), SnapshotError> {
        // Require the snapshot to exist either on disk or in memory.
        let on_disk = snap_dir(&self.base_path, snapshot_id)
            .join("metadata.json")
            .exists();
        if !on_disk && !self.snapshots.contains_key(snapshot_id) {
            return Err(SnapshotError::SnapshotNotFound(snapshot_id.to_string()));
        }
        self.snapshots.remove(snapshot_id);
        remove_snapshot_dir(&self.base_path, snapshot_id)
    }

    fn name(&self) -> &str {
        "FileSnapshotStorage"
    }
}

impl FileSnapshotStorage {
    fn find_oldest_snapshot(&self) -> Option<String> {
        self.snapshots
            .iter()
            .min_by_key(|(_, metadata)| metadata.timestamp)
            .map(|(id, _)| id.clone())
    }
}

/// Merkle tree-based snapshot storage (SigmaFS optimized)
pub struct MerkleSnapshotStorage {
    base_path: PathBuf,
    snapshots: BTreeMap<String, SnapshotMetadata>,
    config: SnapshotConfig,
}

impl MerkleSnapshotStorage {
    pub fn new(base_path: PathBuf, config: SnapshotConfig) -> Self {
        Self {
            base_path,
            snapshots: BTreeMap::new(),
            config,
        }
    }
}

impl SnapshotStorage for MerkleSnapshotStorage {
    fn create_snapshot(
        &mut self,
        metadata: SnapshotMetadata,
        data: &[u8],
    ) -> Result<SnapshotResult, SnapshotError> {
        let start = std::time::Instant::now();

        if self.snapshots.len() >= self.config.max_snapshots {
            if let Some(oldest_id) = self.find_oldest_snapshot() {
                self.delete_snapshot(&oldest_id)?;
            }
        }

        let merkle_root = self.compute_merkle_root(data);
        write_snapshot_dir(&self.base_path, &metadata, data, Some(&merkle_root))?;
        self.snapshots.insert(metadata.id.clone(), metadata.clone());

        Ok(SnapshotResult {
            success: true,
            snapshot_id: Some(metadata.id.clone()),
            bytes_written: data.len() as u64,
            duration_seconds: start.elapsed().as_secs(),
            message: format!(
                "Merkle snapshot created: {} (root: {})",
                metadata.name, merkle_root
            ),
        })
    }

    fn restore_snapshot(&mut self, snapshot_id: &str) -> Result<RestoreResult, SnapshotError> {
        let start = std::time::Instant::now();

        let metadata = list_snapshots_disk(&self.base_path)
            .into_iter()
            .find(|m| m.id == snapshot_id)
            .or_else(|| {
                self.snapshots
                    .get(snapshot_id)
                    .cloned()
                    .ok_or_else(|| SnapshotError::SnapshotNotFound(snapshot_id.to_string()))
                    .ok()
            })
            .ok_or_else(|| SnapshotError::SnapshotNotFound(snapshot_id.to_string()))?;

        let data = read_snapshot_data(&self.base_path, snapshot_id)?;

        // Verify Merkle root against the stored value.
        let merkle_path = snap_dir(&self.base_path, snapshot_id).join("merkle_root.txt");
        let stored_root =
            std::fs::read_to_string(&merkle_path).map_err(|e| io_err("read merkle_root.txt", e))?;
        let computed_root = self.compute_merkle_root(&data);
        if computed_root != stored_root.trim() {
            return Err(SnapshotError::IntegrityError(
                "Merkle root mismatch".to_string(),
            ));
        }

        let files_restored = restore_state_bundle(&data)?;

        Ok(RestoreResult {
            success: true,
            snapshot_id: snapshot_id.to_string(),
            files_restored,
            duration_seconds: start.elapsed().as_secs(),
            message: format!(
                "Restored from Merkle snapshot: {} (verified)",
                metadata.name
            ),
        })
    }

    fn list_snapshots(&self) -> Vec<SnapshotMetadata> {
        merged_snapshots(&self.snapshots, &self.base_path)
    }

    fn delete_snapshot(&mut self, snapshot_id: &str) -> Result<(), SnapshotError> {
        let on_disk = snap_dir(&self.base_path, snapshot_id)
            .join("metadata.json")
            .exists();
        if !on_disk && !self.snapshots.contains_key(snapshot_id) {
            return Err(SnapshotError::SnapshotNotFound(snapshot_id.to_string()));
        }
        self.snapshots.remove(snapshot_id);
        remove_snapshot_dir(&self.base_path, snapshot_id)
    }

    fn name(&self) -> &str {
        "MerkleSnapshotStorage"
    }
}

impl MerkleSnapshotStorage {
    fn compute_merkle_root(&self, data: &[u8]) -> String {
        let mut hash_val: u64 = 0xcbf29ce484222325;
        for &byte in data {
            hash_val ^= byte as u64;
            hash_val = hash_val.wrapping_mul(0x100000001b3);
        }
        std::format!("{:x}", hash_val)
    }

    fn find_oldest_snapshot(&self) -> Option<String> {
        self.snapshots
            .iter()
            .min_by_key(|(_, metadata)| metadata.timestamp)
            .map(|(id, _)| id.clone())
    }
}

/// OOP-based System Snapshot Manager
pub struct SystemSnapshotManager {
    storage: Box<dyn SnapshotStorage>,
    config: SnapshotConfig,
}

impl SystemSnapshotManager {
    pub fn new(storage: Box<dyn SnapshotStorage>, config: SnapshotConfig) -> Self {
        Self { storage, config }
    }

    /// Create a system snapshot
    pub fn create_snapshot(
        &mut self,
        name: String,
        description: String,
    ) -> Result<SnapshotResult, SnapshotError> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        // Unique id: epoch seconds + pid + monotonic counter.
        static COUNTER: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
        let seq = COUNTER.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
        let snapshot_id = format!("snapshot_{}_{}_{}", timestamp, std::process::id(), seq);

        let system_data = self.capture_system_state();

        let metadata = SnapshotMetadata {
            id: snapshot_id.clone(),
            name,
            timestamp,
            description,
            size_bytes: system_data.len() as u64,
            is_bootable: true,
        };

        self.storage.create_snapshot(metadata, &system_data)
    }

    /// Restore from a snapshot
    pub fn restore_snapshot(&mut self, snapshot_id: &str) -> Result<RestoreResult, SnapshotError> {
        self.storage.restore_snapshot(snapshot_id)
    }

    /// List all snapshots
    pub fn list_snapshots(&self) -> Vec<SnapshotMetadata> {
        self.storage.list_snapshots()
    }

    /// Delete a snapshot
    pub fn delete_snapshot(&mut self, snapshot_id: &str) -> Result<(), SnapshotError> {
        self.storage.delete_snapshot(snapshot_id)
    }

    /// Get storage name
    pub fn storage_name(&self) -> &str {
        self.storage.name()
    }

    /// Capture the system state bundle: framed copies of the real
    /// configuration/state files that exist on this system.
    fn capture_system_state(&self) -> Vec<u8> {
        capture_state_bundle()
    }
}

impl Default for SystemSnapshotManager {
    fn default() -> Self {
        let config = SnapshotConfig::default();
        let base_path = PathBuf::from("/var/lib/sigmaos/snapshots");
        let storage = Box::new(MerkleSnapshotStorage::new(base_path, config.clone()));
        Self::new(storage, config)
    }
}

/// Snapshot errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SnapshotError {
    SnapshotNotFound(String),
    FileNotFound(String),
    IoError(String),
    SerializationError(String),
    IntegrityError(String),
    PermissionDenied(String),
    StorageFull,
}

/// Profile Generation state representing an atomic state checkpoint
#[derive(Debug, Clone)]
pub struct ProfileGeneration {
    pub generation_id: usize,
    pub profile_name: String,
    pub store_path: String,
    pub timestamp: u64,
    pub active: bool,
}

/// Sovereign Profile Manager for NixOS-style generational rollbacks
pub struct SovereignProfileManager {
    pub profile_name: String,
    pub generations: Vec<ProfileGeneration>,
    pub active_generation: Option<usize>,
}

impl SovereignProfileManager {
    pub fn new(profile_name: &str) -> Self {
        Self {
            profile_name: profile_name.to_string(),
            generations: Vec::new(),
            active_generation: None,
        }
    }

    /// Creates an atomic generational profile checkpoint
    pub fn create_generation(&mut self, store_path: &str) -> usize {
        let generation_id = self.generations.len() + 1;

        // Deactivate old generation
        for gen in &mut self.generations {
            gen.active = false;
        }

        let new_gen = ProfileGeneration {
            generation_id,
            profile_name: self.profile_name.clone(),
            store_path: store_path.to_string(),
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            active: true,
        };

        self.generations.push(new_gen);
        self.active_generation = Some(generation_id);
        generation_id
    }

    /// Roll back to a previous profile generation atomically
    pub fn rollback_generation(&mut self, target_generation: usize) -> Result<(), &'static str> {
        let mut found = false;
        for gen in &mut self.generations {
            if gen.generation_id == target_generation {
                gen.active = true;
                found = true;
            } else {
                gen.active = false;
            }
        }

        if found {
            self.active_generation = Some(target_generation);
            Ok(())
        } else {
            Err("Target profile generation not found")
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_sovereign_profile_manager() {
        let mut pm = SovereignProfileManager::new("system-default");
        let gen1 = pm.create_generation("/nix/store/hash1-system-v1");
        let gen2 = pm.create_generation("/nix/store/hash2-system-v2");

        assert_eq!(gen1, 1);
        assert_eq!(gen2, 2);
        assert_eq!(pm.active_generation, Some(2));

        // Atomic Rollback to Generation 1
        assert!(pm.rollback_generation(1).is_ok());
        assert_eq!(pm.active_generation, Some(1));
        assert!(pm.generations[0].active);
        assert!(!pm.generations[1].active);
    }
    use super::*;

    #[test]
    fn test_snapshot_metadata() {
        let metadata = SnapshotMetadata {
            id: "test".to_string(),
            name: "Test Snapshot".to_string(),
            timestamp: 1234567890,
            description: "Test".to_string(),
            size_bytes: 1024,
            is_bootable: true,
        };
        assert_eq!(metadata.name, "Test Snapshot");
    }

    #[test]
    fn test_file_snapshot_storage() {
        let config = SnapshotConfig::default();
        let storage = FileSnapshotStorage::new(PathBuf::from("/tmp/snapshots"), config);
        assert_eq!(storage.name(), "FileSnapshotStorage");
    }

    #[test]
    fn test_merkle_snapshot_storage() {
        let config = SnapshotConfig::default();
        let storage = MerkleSnapshotStorage::new(PathBuf::from("/tmp/snapshots"), config);
        assert_eq!(storage.name(), "MerkleSnapshotStorage");
    }

    #[test]
    fn test_system_snapshot_manager() {
        let manager = SystemSnapshotManager::default();
        assert_eq!(manager.storage_name(), "MerkleSnapshotStorage");
    }

    #[test]
    fn test_snapshot_storage_roundtrip_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "sigmaos-snap-{}-{:?}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let mut storage = FileSnapshotStorage::new(
            PathBuf::from(dir.to_string_lossy().into_owned()),
            SnapshotConfig::default(),
        );
        let meta = SnapshotMetadata {
            id: "snap_test_1".to_string(),
            name: "Roundtrip".to_string(),
            timestamp: 42,
            description: "d".to_string(),
            size_bytes: 3,
            is_bootable: false,
        };
        let res = storage.create_snapshot(meta.clone(), b"abc").unwrap();
        assert_eq!(res.snapshot_id.as_deref(), Some("snap_test_1"));
        // Real files on disk.
        assert!(dir.join("snap_test_1/snapshot.bin").is_file());
        assert!(dir.join("snap_test_1/metadata.json").is_file());
        // Listed from disk + memory.
        assert!(storage
            .list_snapshots()
            .iter()
            .any(|m| m.id == "snap_test_1"));
        // Bundle with zero records restores cleanly (0 files).
        let restored = storage.restore_snapshot("snap_test_1").unwrap();
        assert!(restored.success);
        // Missing snapshot errors honestly.
        assert!(storage.restore_snapshot("nope").is_err());
        assert!(storage.delete_snapshot("snap_test_1").is_ok());
        assert!(!dir.join("snap_test_1").exists());
        assert!(storage.delete_snapshot("snap_test_1").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
