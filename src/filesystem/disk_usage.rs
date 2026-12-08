use std::boxed::Box;
use std::format;
use std::string::{String, ToString};
use std::vec;
use std::vec::Vec;
// SigmaOS Disk Usage Analyzer
// OOP-based disk space analysis with visualization

use crate::klib::HashMap;
// str/String not in no_std

/// Disk usage info
#[derive(Debug, Clone)]
pub struct DiskUsageInfo {
    pub path: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub usage_percent: f64,
}

/// Directory size info
#[derive(Debug, Clone)]
pub struct DirectorySizeInfo {
    pub path: String,
    pub size_bytes: u64,
    pub file_count: u64,
    pub directory_count: u64,
    pub largest_files: Vec<FileSizeInfo>,
}

/// File size info
#[derive(Debug, Clone)]
pub struct FileSizeInfo {
    pub path: String,
    pub size_bytes: u64,
    pub modified_at: u64,
}

/// Analysis mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisMode {
    Quick,
    Deep,
    Recursive,
}

/// OOP trait for analysis strategies
pub trait AnalysisStrategy {
    /// Analyze directory
    fn analyze(&self, path: &str) -> Result<DirectorySizeInfo, DiskUsageError>;
    /// Get strategy name
    fn name(&self) -> &str;
}

/// Walks `root` recursively (up to `max_depth`; `None` = unbounded) and
/// invokes `visit` for every regular file. Unreadable entries are skipped.
fn walk_files<F>(root: &str, max_depth: Option<usize>, include_hidden: bool, mut visit: F)
where
    F: FnMut(&std::path::Path, u64),
{
    let mut stack: Vec<(std::path::PathBuf, usize)> = vec![(root.into(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if max_depth.is_some_and(|d| depth >= d) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !include_hidden && name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            // metadata() follows symlinks; skip symlinked dirs to avoid loops.
            if meta.is_dir() {
                if entry.file_type().map(|t| t.is_symlink()).unwrap_or(false) {
                    continue;
                }
                stack.push((path, depth + 1));
            } else if meta.is_file() {
                visit(&path, meta.len());
            }
        }
    }
}

/// Inserts `info` into a largest-files list kept sorted descending, capped
/// at `cap` entries.
fn push_largest(list: &mut Vec<FileSizeInfo>, info: FileSizeInfo, cap: usize) {
    list.push(info);
    list.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    list.truncate(cap);
}

/// Real directory analysis shared by the quick and deep strategies.
fn analyze_dir(path: &str, max_depth: Option<usize>, include_hidden: bool) -> DirectorySizeInfo {
    let mut size_bytes = 0u64;
    let mut file_count = 0u64;
    let mut directory_count = 0u64;
    let mut largest: Vec<FileSizeInfo> = Vec::new();

    // Count the root directory itself.
    if std::fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false) {
        directory_count = 1;
    }

    walk_files(path, max_depth, include_hidden, |p, len| {
        size_bytes += len;
        file_count += 1;
        let modified_at = std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        push_largest(
            &mut largest,
            FileSizeInfo {
                path: p.to_string_lossy().into_owned(),
                size_bytes: len,
                modified_at,
            },
            10,
        );
    });

    // Count directories visited (approximation: entries discovered during walk
    // are counted via a second shallow pass only when depth allows — instead we
    // count directories directly during the walk above is not tracked, so do a
    // dedicated count pass bounded by the same depth).
    let mut stack: Vec<(std::path::PathBuf, usize)> = vec![(path.into(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if max_depth.is_some_and(|d| depth >= d) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !include_hidden && name.starts_with('.') {
                continue;
            }
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() && !ft.is_symlink() {
                directory_count += 1;
                stack.push((entry.path(), depth + 1));
            }
        }
    }

    DirectorySizeInfo {
        path: path.to_string(),
        size_bytes,
        file_count,
        directory_count,
        largest_files: largest,
    }
}

/// Quick analysis strategy — bounded-depth real directory scan.
pub struct QuickAnalysisStrategy {
    max_depth: usize,
}

impl QuickAnalysisStrategy {
    pub fn new(max_depth: usize) -> Self {
        Self { max_depth }
    }
}

impl AnalysisStrategy for QuickAnalysisStrategy {
    fn analyze(&self, path: &str) -> Result<DirectorySizeInfo, DiskUsageError> {
        if !std::path::Path::new(path).is_dir() {
            return Err(DiskUsageError::PathNotFound(path.to_string()));
        }
        Ok(analyze_dir(path, Some(self.max_depth), false))
    }

    fn name(&self) -> &str {
        "QuickAnalysisStrategy"
    }
}

/// Deep analysis strategy — full recursive scan including hidden files.
pub struct DeepAnalysisStrategy {
    include_hidden: bool,
}

impl DeepAnalysisStrategy {
    pub fn new(include_hidden: bool) -> Self {
        Self { include_hidden }
    }
}

impl AnalysisStrategy for DeepAnalysisStrategy {
    fn analyze(&self, path: &str) -> Result<DirectorySizeInfo, DiskUsageError> {
        if !std::path::Path::new(path).is_dir() {
            return Err(DiskUsageError::PathNotFound(path.to_string()));
        }
        Ok(analyze_dir(path, None, self.include_hidden))
    }

    fn name(&self) -> &str {
        "DeepAnalysisStrategy"
    }
}

/// Returns (total_bytes, free_bytes, available_bytes) for the filesystem
/// containing `path` via `statvfs(2)`, or `None` on failure.
fn statvfs_path(path: &str) -> Option<(u64, u64, u64)> {
    let c_path = std::ffi::CString::new(path.as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut st) };
    if rc != 0 {
        return None;
    }
    let frsize = st.f_frsize as u64;
    let total = st.f_blocks as u64 * frsize;
    let free = st.f_bfree as u64 * frsize;
    let avail = st.f_bavail as u64 * frsize;
    Some((total, free, avail))
}

/// SHA-256 of a file's contents, reading at most the first 256 MiB so very
/// large files don't exhaust memory. Returns `None` if unreadable.
fn hash_file_prefix(path: &std::path::Path, _len: u64) -> Option<[u8; 32]> {
    use sha2::Digest;
    use std::io::Read;
    const MAX_HASH_BYTES: u64 = 256 * 1024 * 1024;
    let mut f = std::fs::File::open(path).ok()?;
    let mut hasher = sha2::Sha256::new();
    let mut remaining = MAX_HASH_BYTES;
    let mut buf = [0u8; 8192];
    loop {
        let want = remaining.min(buf.len() as u64) as usize;
        if want == 0 {
            break;
        }
        let n = f.read(&mut buf[..want]).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        remaining -= n as u64;
    }
    Some(hasher.finalize().into())
}

/// OOP-based Disk Usage Analyzer
pub struct DiskUsageAnalyzer {
    strategy: Box<dyn AnalysisStrategy>,
    cache: HashMap<String, DirectorySizeInfo>,
    cache_enabled: bool,
}

impl DiskUsageAnalyzer {
    pub fn new(strategy: Box<dyn AnalysisStrategy>) -> Self {
        Self {
            strategy,
            cache: HashMap::new(),
            cache_enabled: false,
        }
    }

    /// Enable cache
    pub fn with_cache(mut self, enabled: bool) -> Self {
        self.cache_enabled = enabled;
        self
    }

    /// Analyze directory
    pub fn analyze(&mut self, path: &str) -> Result<DirectorySizeInfo, DiskUsageError> {
        if self.cache_enabled {
            if let Some(cached) = self.cache.get(path) {
                return Ok(cached.clone());
            }
        }

        let result = self.strategy.analyze(path)?;

        if self.cache_enabled {
            self.cache.insert(path.to_string(), result.clone());
        }

        Ok(result)
    }

    /// Get real filesystem usage for the filesystem containing `path`
    /// via the `statvfs(2)` syscall.
    pub fn get_disk_usage(&self, path: &str) -> Result<DiskUsageInfo, DiskUsageError> {
        let (total, free, avail) =
            statvfs_path(path).ok_or_else(|| DiskUsageError::PathNotFound(path.to_string()))?;
        let used = total.saturating_sub(avail);
        Ok(DiskUsageInfo {
            path: path.to_string(),
            total_bytes: total,
            used_bytes: used,
            free_bytes: free,
            usage_percent: if total > 0 {
                (used as f64 / total as f64) * 100.0
            } else {
                0.0
            },
        })
    }

    /// Find large files
    pub fn find_large_files(&self, path: &str, min_size_bytes: u64) -> Vec<FileSizeInfo> {
        let dir_info = self
            .strategy
            .analyze(path)
            .unwrap_or_else(|_| DirectorySizeInfo {
                path: path.to_string(),
                size_bytes: 0,
                file_count: 0,
                directory_count: 0,
                largest_files: Vec::new(),
            });

        dir_info
            .largest_files
            .into_iter()
            .filter(|f| f.size_bytes >= min_size_bytes)
            .collect()
    }

    /// Find real duplicate files under `path` by grouping on
    /// (size, SHA-256 content hash). Files larger than 256 MiB are hashed
    /// on their first 256 MiB plus size to bound memory use.
    pub fn find_duplicates(&self, path: &str) -> Vec<Vec<FileSizeInfo>> {
        let mut by_key: HashMap<(u64, [u8; 32]), Vec<FileSizeInfo>> = HashMap::new();
        walk_files(path, None, true, |p, len| {
            if len == 0 {
                return;
            }
            let hash = match hash_file_prefix(p, len) {
                Some(h) => h,
                None => return,
            };
            let modified_at = std::fs::metadata(p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            by_key.entry((len, hash)).or_default().push(FileSizeInfo {
                path: p.to_string_lossy().into_owned(),
                size_bytes: len,
                modified_at,
            });
        });
        by_key.into_values().filter(|g| g.len() > 1).collect()
    }

    /// Get real total size grouped by file extension under `path`.
    pub fn get_size_by_type(&self, path: &str) -> HashMap<String, u64> {
        let mut sizes = HashMap::new();
        walk_files(path, None, true, |p, len| {
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_else(|| "<none>".to_string());
            *sizes.entry(ext).or_insert(0u64) += len;
        });
        sizes
    }

    /// Clear cache
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Get cache size
    pub fn cache_size(&self) -> usize {
        self.cache.len()
    }
}

impl Default for DiskUsageAnalyzer {
    fn default() -> Self {
        Self::new(Box::new(QuickAnalysisStrategy::new(3))).with_cache(true)
    }
}

/// Disk usage errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskUsageError {
    PathNotFound(String),
    PermissionDenied(String),
    AnalysisFailed(String),
}

/// Represents disk free statistics for a filesystem (Linux df command parity)
#[derive(Debug, Clone)]
pub struct FilesystemDiskUsage {
    pub filesystem: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub free_bytes: u64,
    pub use_percent: f64,
    pub total_inodes: u64,
    pub used_inodes: u64,
    pub free_inodes: u64,
    pub inode_use_percent: f64,
    pub mounted_on: String,
}

/// Sovereign Disk Free (df) Engine implementing multi-filesystem reporting,
/// inode-level metrics (df -i), and custom output colorization and formatting.
pub struct SovereignDfEngine {
    pub mount_entries: Vec<FilesystemDiskUsage>,
}

impl SovereignDfEngine {
    pub fn new() -> Self {
        Self {
            mount_entries: Vec::new(),
        }
    }

    /// Adds a mount entry to the engine database.
    pub fn add_mount_entry(&mut self, entry: FilesystemDiskUsage) {
        self.mount_entries.push(entry);
    }

    /// Probes the real system: parses `/proc/mounts` and calls `statvfs(2)`
    /// on each mount point for block and inode usage. Pseudo filesystems
    /// that report zero blocks are skipped. Returns an error only when
    /// `/proc/mounts` cannot be read at all.
    pub fn probe_system() -> Result<Self, DiskUsageError> {
        let mounts = std::fs::read_to_string("/proc/mounts")
            .map_err(|e| DiskUsageError::AnalysisFailed(format!("/proc/mounts: {e}")))?;
        let mut engine = Self::new();
        for line in mounts.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 4 {
                continue;
            }
            let (device, mount_point, fs_type) = (fields[0], fields[1], fields[2]);
            // Unescape octal sequences in mount point (\040 = space etc.).
            let mount_point = unescape_mount_point(mount_point);
            let Some((total, free, avail)) = statvfs_full(&mount_point) else {
                continue;
            };
            if total == 0 {
                continue; // pseudo filesystem with no block device
            }
            let used = total.saturating_sub(avail);
            let (total_inodes, free_inodes) = statvfs_inodes(&mount_point);
            let used_inodes = total_inodes.saturating_sub(free_inodes);
            engine.mount_entries.push(FilesystemDiskUsage {
                filesystem: device.to_string(),
                fs_type: fs_type.to_string(),
                total_bytes: total,
                used_bytes: used,
                free_bytes: free,
                use_percent: if total > 0 {
                    (used as f64 / total as f64) * 100.0
                } else {
                    0.0
                },
                total_inodes,
                used_inodes,
                free_inodes,
                inode_use_percent: if total_inodes > 0 {
                    (used_inodes as f64 / total_inodes as f64) * 100.0
                } else {
                    0.0
                },
                mounted_on: mount_point,
            });
        }
        Ok(engine)
    }

    /// Formats a byte quantity into a human-readable string (df -h parity)
    pub fn format_human_readable(&self, bytes: u64) -> String {
        if bytes == 0 {
            return "0B".to_string();
        }
        let units = ["B", "K", "M", "G", "T", "P"];
        let mut size = bytes as f64;
        let mut unit_idx = 0;
        while size >= 1024.0 && unit_idx < units.len() - 1 {
            size /= 1024.0;
            unit_idx += 1;
        }
        if unit_idx == 0 {
            format!("{}B", bytes)
        } else {
            format!("{:.1}{}", size, units[unit_idx])
        }
    }

    /// Gets usage alert levels based on standard Linux threshold systems
    pub fn get_usage_alert(&self, entry: &FilesystemDiskUsage) -> &'static str {
        if entry.use_percent >= 90.0 {
            "CRITICAL"
        } else if entry.use_percent >= 75.0 {
            "WARNING"
        } else {
            "NORMAL"
        }
    }

    /// Filters list of mount entries by filesystem type
    pub fn filter_by_type(&self, fs_type: &str) -> Vec<FilesystemDiskUsage> {
        self.mount_entries
            .iter()
            .filter(|m| m.fs_type == fs_type)
            .cloned()
            .collect()
    }

    /// Calculates aggregated usage across all loaded mount points
    pub fn total_aggregated_usage(&self) -> (u64, u64, u64, f64) {
        let mut total = 0;
        let mut used = 0;
        for entry in &self.mount_entries {
            total += entry.total_bytes;
            used += entry.used_bytes;
        }
        let free = total.saturating_sub(used);
        let percent = if total > 0 {
            (used as f64 / total as f64) * 100.0
        } else {
            0.0
        };
        (total, used, free, percent)
    }
}

impl Default for SovereignDfEngine {
    fn default() -> Self {
        // Best-effort real probe; empty engine if /proc/mounts is unreadable.
        Self::probe_system().unwrap_or_else(|_| Self::new())
    }
}

/// Decodes octal escapes (`\040`-style) used in `/proc/mounts` fields.
fn unescape_mount_point(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 3 < bytes.len() {
            let oct = &s[i + 1..i + 4];
            if let Ok(v) = u8::from_str_radix(oct, 8) {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `statvfs` returning (total, free, avail) in bytes.
fn statvfs_full(path: &str) -> Option<(u64, u64, u64)> {
    statvfs_raw(path).map(|(t, f, a, _, _)| (t, f, a))
}

/// `statvfs` returning (total_inodes, free_inodes).
fn statvfs_inodes(path: &str) -> (u64, u64) {
    statvfs_raw(path)
        .map(|(_, _, _, ti, fi)| (ti, fi))
        .unwrap_or((0, 0))
}

/// Raw statvfs: (total_bytes, free_bytes, avail_bytes, total_inodes, free_inodes).
fn statvfs_raw(path: &str) -> Option<(u64, u64, u64, u64, u64)> {
    let c_path = std::ffi::CString::new(path.as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let frsize = st.f_frsize as u64;
    Some((
        st.f_blocks as u64 * frsize,
        st.f_bfree as u64 * frsize,
        st.f_bavail as u64 * frsize,
        st.f_files,
        st.f_ffree,
    ))
}

/// Partition type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionScheme {
    Mbr,
    Gpt,
}

/// Partition filesystem type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsType {
    SigmaFS,
    Ext4,
    Fat32,
    Ntfs,
}

/// Represents a disk partition (GNU Parted parity)
#[derive(Debug, Clone)]
pub struct DiskPartition {
    pub name: String,
    pub index: u32,
    pub start_sector: u64,
    pub end_sector: u64,
    pub fs_type: FsType,
}

/// Sovereign Disk Partition Editor Shard (GNU Parted Parity)
/// Supports unified GPT/MBR partition manipulations and 4KB physical alignment checks.
pub struct SovereignParted {
    pub disk_size_sectors: u64,
    pub scheme: PartitionScheme,
    pub partitions: Vec<DiskPartition>,
}

impl SovereignParted {
    pub fn new(disk_size_sectors: u64, scheme: PartitionScheme) -> Self {
        Self {
            disk_size_sectors,
            scheme,
            partitions: Vec::new(),
        }
    }

    /// Add a partition with strict boundary checks
    pub fn add_partition(
        &mut self,
        name: String,
        start_sector: u64,
        end_sector: u64,
        fs_type: FsType,
    ) -> Result<u32, &'static str> {
        if start_sector >= end_sector || end_sector > self.disk_size_sectors {
            return Err("Invalid sector boundaries");
        }

        // Check for overlaps with existing partitions
        for part in &self.partitions {
            if !(end_sector <= part.start_sector || start_sector >= part.end_sector) {
                return Err("Partition boundaries overlap existing partition");
            }
        }

        let index = (self.partitions.len() + 1) as u32;
        self.partitions.push(DiskPartition {
            name,
            index,
            start_sector,
            end_sector,
            fs_type,
        });

        Ok(index)
    }

    /// User-defined physical alignment validation function
    /// Standard modern disks use 4KB physical sectors (8 logical 512-byte sectors).
    /// GNU Parted warning is generated if start_sector is not divisible by 8.
    pub fn verify_alignment<F>(
        &self,
        index: u32,
        alignment_checker: F,
    ) -> Result<bool, &'static str>
    where
        F: Fn(u64) -> bool,
    {
        for part in &self.partitions {
            if part.index == index {
                return Ok(alignment_checker(part.start_sector));
            }
        }
        Err("Partition not found")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_disk_usage_info() {
        let info = DiskUsageInfo {
            path: String::from("/"),
            total_bytes: 500 * 1024 * 1024 * 1024,
            used_bytes: 250 * 1024 * 1024 * 1024,
            free_bytes: 250 * 1024 * 1024 * 1024,
            usage_percent: 50.0,
        };
        assert_eq!(info.usage_percent, 50.0);
    }

    #[test]
    fn test_quick_analysis_strategy() {
        let strategy = QuickAnalysisStrategy::new(3);
        assert_eq!(strategy.name(), "QuickAnalysisStrategy");
    }

    #[test]
    fn test_deep_analysis_strategy() {
        let strategy = DeepAnalysisStrategy::new(false);
        assert_eq!(strategy.name(), "DeepAnalysisStrategy");
    }

    #[test]
    fn test_disk_usage_analyzer() {
        let analyzer = DiskUsageAnalyzer::default();
        assert!(analyzer.cache_enabled);
    }

    #[test]
    fn test_analyze() {
        let tmp = std::env::temp_dir().join("sigmaos-du-analyze-test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("sub")).unwrap();
        std::fs::write(tmp.join("a.txt"), vec![0u8; 100]).unwrap();
        std::fs::write(tmp.join("sub/b.bin"), vec![0u8; 50]).unwrap();

        let mut analyzer = DiskUsageAnalyzer::default();
        let result = analyzer.analyze(tmp.to_str().unwrap()).unwrap();
        assert_eq!(result.size_bytes, 150);
        assert_eq!(result.file_count, 2);
        assert_eq!(result.directory_count, 2); // root + sub
        assert_eq!(result.largest_files[0].size_bytes, 100);

        // Deep strategy sees the same totals recursively.
        let deep = DeepAnalysisStrategy::new(false);
        let deep_result = deep.analyze(tmp.to_str().unwrap()).unwrap();
        assert_eq!(deep_result.size_bytes, 150);
        assert!(analyzer.analyze("/nonexistent-path-xyz").is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_get_disk_usage() {
        let analyzer = DiskUsageAnalyzer::default();
        let usage = analyzer.get_disk_usage("/").unwrap();
        // Real statvfs: total > 0 and used+avail <= total.
        assert!(usage.total_bytes > 0);
        assert!(usage.used_bytes <= usage.total_bytes);
        assert!((0.0..=100.0).contains(&usage.usage_percent));
        assert!(analyzer.get_disk_usage("/nonexistent-path-xyz").is_err());
    }

    #[test]
    fn test_find_duplicates_and_types() {
        let tmp = std::env::temp_dir().join("sigmaos-du-dup-test");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("dup1.txt"), b"same-content").unwrap();
        std::fs::write(tmp.join("dup2.txt"), b"same-content").unwrap();
        std::fs::write(tmp.join("unique.rs"), b"different").unwrap();

        let analyzer = DiskUsageAnalyzer::default();
        let dups = analyzer.find_duplicates(tmp.to_str().unwrap());
        assert_eq!(dups.len(), 1);
        assert_eq!(dups[0].len(), 2);

        let by_type = analyzer.get_size_by_type(tmp.to_str().unwrap());
        assert_eq!(by_type.get("txt"), Some(&(12 + 12)));
        assert_eq!(by_type.get("rs"), Some(&9));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_sovereign_parted_vs_gnu_parted() {
        let mut parted = SovereignParted::new(1000000, PartitionScheme::Gpt);

        // Add partition 1 (perfectly aligned with 8-sector boundary, start = 2048)
        let idx1 = parted
            .add_partition("SovereignRoot".to_string(), 2048, 100000, FsType::SigmaFS)
            .unwrap();
        assert_eq!(idx1, 1);

        // Add partition 2 (misaligned, start = 100003)
        let idx2 = parted
            .add_partition("UnstructuredData".to_string(), 100003, 200000, FsType::Ext4)
            .unwrap();
        assert_eq!(idx2, 2);

        // Verify alignments with 8-sector 4KB boundary physical alignment checker F
        let align_checker = |sector: u64| sector % 8 == 0;

        let res1 = parted.verify_alignment(idx1, align_checker).unwrap();
        assert!(res1); // Perfectly aligned!

        let res2 = parted.verify_alignment(idx2, align_checker).unwrap();
        assert!(!res2); // Misaligned!
    }

    #[test]
    fn test_sovereign_df_engine_basic() {
        let mut engine = SovereignDfEngine::new();
        let entry = FilesystemDiskUsage {
            filesystem: "/dev/sdb1".to_string(),
            fs_type: "ext4".to_string(),
            total_bytes: 50 * 1024 * 1024 * 1024,
            used_bytes: 46 * 1024 * 1024 * 1024, // 92% used
            free_bytes: 4 * 1024 * 1024 * 1024,
            use_percent: 92.0,
            total_inodes: 1_000_000,
            used_inodes: 200_000,
            free_inodes: 800_000,
            inode_use_percent: 20.0,
            mounted_on: String::from("/mnt/data"),
        };
        engine.add_mount_entry(entry);

        assert_eq!(engine.mount_entries.len(), 1);
        let entry_ref = &engine.mount_entries[0];
        assert_eq!(engine.get_usage_alert(entry_ref), "CRITICAL");
        assert_eq!(engine.format_human_readable(entry_ref.total_bytes), "50.0G");
        assert_eq!(engine.format_human_readable(0), "0B");
        assert_eq!(engine.format_human_readable(512), "512B");

        let filtered = engine.filter_by_type("ext4");
        assert_eq!(filtered.len(), 1);

        let filtered_empty = engine.filter_by_type("btrfs");
        assert_eq!(filtered_empty.len(), 0);

        let (total, used, free, percent) = engine.total_aggregated_usage();
        assert_eq!(total, 50 * 1024 * 1024 * 1024);
        assert_eq!(used, 46 * 1024 * 1024 * 1024);
        assert_eq!(free, 4 * 1024 * 1024 * 1024);
        assert_eq!(percent, 92.0);
    }

    #[test]
    fn test_sovereign_df_engine_default() {
        // Default probes the real system via /proc/mounts + statvfs.
        let engine = SovereignDfEngine::default();
        assert!(!engine.mount_entries.is_empty());
        assert!(engine
            .mount_entries
            .iter()
            .any(|m| m.mounted_on == "/" && m.total_bytes > 0));
        // Aggregation over real entries is self-consistent.
        let (total, used, free, percent) = engine.total_aggregated_usage();
        assert_eq!(total, used + free);
        assert!((0.0..=100.0).contains(&percent));
    }
}
