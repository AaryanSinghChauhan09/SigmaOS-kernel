use std::boxed::Box;
use std::format;
use std::string::{String, ToString};
use std::vec::Vec;
// SigmaOS Performance Enhancer
// Auto resource optimizer with OOP-based design
// Enhanced with Fedora/Linux-inspired systemd-analyze, Autoruns, and Soluto startup boot-delay optimizers.

use core::time::Duration;
// Instant not in no_std

/// OOP trait for optimization strategies
pub trait OptimizationStrategy {
    /// Apply optimization
    fn apply(&mut self) -> Result<OptimizationResult, OptimizationError>;
    /// Get strategy name
    fn name(&self) -> &str;
    /// Check if optimization is applicable
    fn is_applicable(&self) -> bool;
}

/// Optimization result
#[derive(Debug, Clone)]
pub struct OptimizationResult {
    pub strategy_name: String,
    pub success: bool,
    pub memory_freed_mb: u64,
    pub cpu_saved_percent: f64,
    pub message: String,
}

/// Memory optimization strategy
pub struct MemoryOptimization {
    target_free_percent: f64,
    aggressive: bool,
}

impl MemoryOptimization {
    pub fn new() -> Self {
        Self {
            target_free_percent: 20.0,
            aggressive: false,
        }
    }

    pub fn with_target(mut self, percent: f64) -> Self {
        self.target_free_percent = percent;
        self
    }

    pub fn aggressive(mut self) -> Self {
        self.aggressive = true;
        self
    }
}

impl OptimizationStrategy for MemoryOptimization {
    fn apply(&mut self) -> Result<OptimizationResult, OptimizationError> {
        let start_memory = Self::get_memory_usage_mb();

        // Real reclaim: drop page cache/dentries/inodes, then compact.
        // Requires privileges; failure is reported honestly.
        let mut actions = Vec::new();
        match Self::write_sysctl("/proc/sys/vm/drop_caches", "3") {
            Ok(()) => actions.push("drop_caches"),
            Err(e) => return Err(e),
        }
        if self.aggressive {
            // compact_memory is optional — absent on kernels without the knob.
            let _ = Self::write_sysctl("/proc/sys/vm/compact_memory", "1");
            actions.push("compact_memory");
        }

        // Measure the real delta after letting the kernel settle.
        std::thread::sleep(Duration::from_millis(100));
        let end_memory = Self::get_memory_usage_mb();
        let freed = start_memory.saturating_sub(end_memory);

        Ok(OptimizationResult {
            strategy_name: self.name().to_string(),
            success: true,
            memory_freed_mb: freed,
            cpu_saved_percent: 0.0,
            message: format!(
                "Freed {} MB of memory ({})",
                freed,
                actions.join("+")
            ),
        })
    }

    fn name(&self) -> &str {
        "MemoryOptimization"
    }

    fn is_applicable(&self) -> bool {
        let current_usage = Self::get_memory_usage_mb();
        let total_memory = Self::get_total_memory_mb();
        if total_memory == 0 {
            return false;
        }
        let used_percent = (current_usage as f64 / total_memory as f64) * 100.0;
        used_percent > (100.0 - self.target_free_percent)
    }
}

impl MemoryOptimization {
    /// Real memory usage in MiB from /proc/meminfo (MemTotal - MemAvailable).
    fn get_memory_usage_mb() -> u64 {
        let (total_kb, avail_kb) = Self::meminfo_kb();
        total_kb.saturating_sub(avail_kb) / 1024
    }

    /// Real total memory in MiB from /proc/meminfo.
    fn get_total_memory_mb() -> u64 {
        Self::meminfo_kb().0 / 1024
    }

    fn meminfo_kb() -> (u64, u64) {
        let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
            return (0, 0);
        };
        let mut total = 0u64;
        let mut avail = 0u64;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                total = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
            }
        }
        (total, avail)
    }

    fn write_sysctl(path: &str, value: &str) -> Result<(), OptimizationError> {
        std::fs::write(path, value).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                OptimizationError::PermissionDenied(format!("{}: {}", path, e))
            } else {
                OptimizationError::SystemError(format!("{}: {}", path, e))
            }
        })
    }
}

/// CPU optimization strategy
pub struct CpuOptimization {
    target_idle_percent: f64,
    reduce_background_processes: bool,
}

impl CpuOptimization {
    pub fn new() -> Self {
        Self {
            target_idle_percent: 15.0,
            reduce_background_processes: true,
        }
    }

    pub fn with_target_idle(mut self, percent: f64) -> Self {
        self.target_idle_percent = percent;
        self
    }
}

impl OptimizationStrategy for CpuOptimization {
    fn apply(&mut self) -> Result<OptimizationResult, OptimizationError> {
        let start_cpu = Self::get_cpu_usage_percent();

        // Real actions: renice same-uid background processes and switch the
        // cpufreq governor to powersave where the kernel exposes it.
        let mut actions = Vec::new();
        if self.reduce_background_processes {
            let n = self.throttle_background_processes();
            if n > 0 {
                actions.push(format!("reniced {} processes", n));
            }
        }
        if self.adjust_cpu_governor().is_ok() {
            actions.push("governor=powersave".to_string());
        }

        // Measure the real delta over a short window.
        std::thread::sleep(Duration::from_millis(200));
        let end_cpu = Self::get_cpu_usage_percent();
        let saved = (start_cpu - end_cpu).max(0.0);

        Ok(OptimizationResult {
            strategy_name: self.name().to_string(),
            success: true,
            memory_freed_mb: 0,
            cpu_saved_percent: saved,
            message: format!(
                "CPU usage {}% -> {}% ({})",
                start_cpu,
                end_cpu,
                if actions.is_empty() {
                    "no applicable knobs".to_string()
                } else {
                    actions.join(", ")
                }
            ),
        })
    }

    fn name(&self) -> &str {
        "CpuOptimization"
    }

    fn is_applicable(&self) -> bool {
        let current_usage = Self::get_cpu_usage_percent();
        let idle_percent = 100.0 - current_usage;
        idle_percent < self.target_idle_percent
    }
}

impl CpuOptimization {
    /// Real aggregate CPU busy percentage sampled from /proc/stat.
    fn get_cpu_usage_percent() -> f64 {
        let Some((busy1, total1)) = Self::cpu_jiffies() else {
            return 0.0;
        };
        std::thread::sleep(Duration::from_millis(100));
        let Some((busy2, total2)) = Self::cpu_jiffies() else {
            return 0.0;
        };
        let d_total = total2.saturating_sub(total1);
        if d_total == 0 {
            return 0.0;
        }
        let d_busy = busy2.saturating_sub(busy1);
        (d_busy as f64 / d_total as f64) * 100.0
    }

    /// Reads aggregate jiffies from the "cpu" line of /proc/stat.
    /// busy = user + nice + system + irq + softirq + steal.
    fn cpu_jiffies() -> Option<(u64, u64)> {
        let text = std::fs::read_to_string("/proc/stat").ok()?;
        let line = text.lines().find(|l| l.starts_with("cpu "))?;
        let vals: Vec<u64> = line
            .split_whitespace()
            .skip(1)
            .filter_map(|v| v.parse().ok())
            .collect();
        if vals.len() < 4 {
            return None;
        }
        let at = |i: usize| vals.get(i).copied().unwrap_or(0);
        let busy = at(0) + at(1) + at(2) + at(5) + at(6) + at(7);
        let total: u64 = vals.iter().sum();
        Some((busy, total))
    }

    /// Renice same-uid non-ancestor processes to nice level 10.
    /// Returns the number of processes successfully reniced.
    fn throttle_background_processes(&self) -> usize {
        let own_uid = std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|s| {
                s.lines()
                    .find(|l| l.starts_with("Uid:"))
                    .and_then(|l| l.split_whitespace().nth(1))
                    .and_then(|v| v.parse::<u32>().ok())
            });
        let Some(own_uid) = own_uid else { return 0 };
        let own_pid = std::process::id();
        let Ok(entries) = std::fs::read_dir("/proc") else {
            return 0;
        };
        let mut reniced = 0usize;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let Ok(pid) = name.parse::<u32>() else { continue };
            if pid == own_pid {
                continue;
            }
            let Ok(status) = std::fs::read_to_string(entry.path().join("status")) else {
                continue;
            };
            let uid_match = status
                .lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse::<u32>().ok())
                == Some(own_uid);
            if !uid_match || Self::is_ancestor(pid) {
                continue;
            }
            if std::process::Command::new("renice")
                .args(["-n", "10", "-p", &pid.to_string()])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
            {
                reniced += 1;
            }
        }
        reniced
    }

    /// True if `pid` is an ancestor of the current process.
    fn is_ancestor(pid: u32) -> bool {
        let mut cur = std::process::id();
        for _ in 0..64 {
            let Ok(stat) = std::fs::read_to_string(format!("/proc/{}/stat", cur)) else {
                return false;
            };
            let Some(rparen) = stat.rfind(')') else {
                return false;
            };
            let fields: Vec<&str> = stat[rparen + 1..].split_whitespace().collect();
            let Some(ppid) = fields.get(1).and_then(|v| v.parse::<u32>().ok()) else {
                return false;
            };
            if ppid == pid {
                return true;
            }
            if ppid <= 1 || ppid == cur {
                return false;
            }
            cur = ppid;
        }
        false
    }

    /// Sets every cpufreq governor to "powersave". Err when no cpufreq
    /// knobs exist or all writes fail.
    fn adjust_cpu_governor(&self) -> Result<(), OptimizationError> {
        let mut wrote = false;
        let mut last_err = "no cpufreq devices".to_string();
        if let Ok(entries) = std::fs::read_dir("/sys/devices/system/cpu") {
            for entry in entries.flatten() {
                let gov = entry.path().join("cpufreq/scaling_governor");
                if gov.exists() {
                    match std::fs::write(&gov, "powersave") {
                        Ok(()) => wrote = true,
                        Err(e) => last_err = e.to_string(),
                    }
                }
            }
        }
        if wrote {
            Ok(())
        } else {
            Err(OptimizationError::SystemError(format!(
                "no writable cpufreq governor ({})",
                last_err
            )))
        }
    }
}

/// I/O optimization strategy
pub struct IoOptimization {
    enable_write_caching: bool,
    increase_queue_depth: bool,
}

impl IoOptimization {
    pub fn new() -> Self {
        Self {
            enable_write_caching: true,
            increase_queue_depth: true,
        }
    }
}

impl OptimizationStrategy for IoOptimization {
    fn apply(&mut self) -> Result<OptimizationResult, OptimizationError> {
        let mut actions = Vec::new();
        let mut errors = Vec::new();

        if self.enable_write_caching {
            match Self::set_all_block_queue("write_cache", "write back") {
                Ok(n) if n > 0 => actions.push(format!("write_cache on {} devices", n)),
                Ok(_) => {}
                Err(e) => errors.push(format!("{:?}", e)),
            }
        }
        if self.increase_queue_depth {
            match Self::set_all_block_queue("nr_requests", "256") {
                Ok(n) if n > 0 => actions.push(format!("nr_requests on {} devices", n)),
                Ok(_) => {}
                Err(e) => errors.push(format!("{:?}", e)),
            }
        }

        if actions.is_empty() && !errors.is_empty() {
            return Err(OptimizationError::PermissionDenied(errors.join("; ")));
        }

        Ok(OptimizationResult {
            strategy_name: self.name().to_string(),
            success: true,
            memory_freed_mb: 0,
            cpu_saved_percent: 0.0,
            message: if errors.is_empty() {
                format!("I/O optimization applied: {}", actions.join(", "))
            } else {
                format!(
                    "I/O optimization partially applied: {} (errors: {})",
                    actions.join(", "),
                    errors.join("; ")
                )
            },
        })
    }

    fn name(&self) -> &str {
        "IoOptimization"
    }

    fn is_applicable(&self) -> bool {
        std::fs::read_dir("/sys/block")
            .map(|rd| {
                rd.flatten().any(|e| {
                    e.path().join("queue/nr_requests").exists()
                        || e.path().join("queue/write_cache").exists()
                })
            })
            .unwrap_or(false)
    }
}

impl IoOptimization {
    /// Writes `value` to `<queue>/<knob>` for every block device exposing it.
    /// Returns the number of devices successfully written.
    fn set_all_block_queue(knob: &str, value: &str) -> Result<usize, OptimizationError> {
        let entries = std::fs::read_dir("/sys/block")
            .map_err(|e| OptimizationError::SystemError(format!("/sys/block: {}", e)))?;
        let mut wrote = 0usize;
        let mut saw_knob = false;
        for entry in entries.flatten() {
            let path = entry.path().join("queue").join(knob);
            if !path.exists() {
                continue;
            }
            saw_knob = true;
            match std::fs::write(&path, value) {
                Ok(()) => wrote += 1,
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    return Err(OptimizationError::PermissionDenied(format!(
                        "{}: {}",
                        path.display(),
                        e
                    )));
                }
                Err(_) => {}
            }
        }
        if !saw_knob && wrote == 0 {
            return Err(OptimizationError::SystemError(format!(
                "no block device exposes queue/{}",
                knob
            )));
        }
        Ok(wrote)
    }
}

/// Network optimization strategy
pub struct NetworkOptimization {
    enable_tcp_fast_open: bool,
    optimize_mtu: bool,
}

impl NetworkOptimization {
    pub fn new() -> Self {
        Self {
            enable_tcp_fast_open: true,
            optimize_mtu: true,
        }
    }
}

impl OptimizationStrategy for NetworkOptimization {
    fn apply(&mut self) -> Result<OptimizationResult, OptimizationError> {
        let mut actions: Vec<String> = Vec::new();
        let mut errors = Vec::new();

        if self.enable_tcp_fast_open {
            match std::fs::write("/proc/sys/net/ipv4/tcp_fastopen", "1") {
                Ok(()) => actions.push("tcp_fastopen=1".to_string()),
                Err(e) => errors.push(format!("tcp_fastopen: {}", e)),
            }
        }
        if self.optimize_mtu {
            match Self::normalize_mtu(1500) {
                Ok(n) if n > 0 => actions.push(format!("mtu clamped on {} ifaces", n)),
                Ok(_) => {}
                Err(e) => errors.push(format!("{:?}", e)),
            }
        }

        if actions.is_empty() && !errors.is_empty() {
            return Err(OptimizationError::SystemError(errors.join("; ")));
        }

        Ok(OptimizationResult {
            strategy_name: self.name().to_string(),
            success: true,
            memory_freed_mb: 0,
            cpu_saved_percent: 0.0,
            message: if errors.is_empty() {
                format!("Network optimization applied: {}", actions.join(", "))
            } else {
                format!(
                    "Network optimization partially applied: {} (errors: {})",
                    actions.join(", "),
                    errors.join("; ")
                )
            },
        })
    }

    fn name(&self) -> &str {
        "NetworkOptimization"
    }

    fn is_applicable(&self) -> bool {
        std::fs::read_dir("/sys/class/net")
            .map(|rd| rd.flatten().count() > 1)
            .unwrap_or(false)
    }
}

impl NetworkOptimization {
    /// Clamps every non-loopback interface MTU down to `target` when the
    /// current MTU is larger (e.g. jumbo frames on a non-jumbo path).
    fn normalize_mtu(target: u32) -> Result<usize, OptimizationError> {
        let entries = std::fs::read_dir("/sys/class/net")
            .map_err(|e| OptimizationError::SystemError(format!("/sys/class/net: {}", e)))?;
        let mut changed = 0usize;
        for entry in entries.flatten() {
            if entry.file_name() == "lo" {
                continue;
            }
            let mtu_path = entry.path().join("mtu");
            let Ok(cur) = std::fs::read_to_string(&mtu_path) else {
                continue;
            };
            let Ok(cur) = cur.trim().parse::<u32>() else {
                continue;
            };
            if cur > target && std::fs::write(&mtu_path, target.to_string()).is_ok() {
                changed += 1;
            }
        }
        Ok(changed)
    }
}

// ==========================================================
// Fedora/Linux-inspired Autoruns & Soluto Startup Optimizer
// ==========================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupImpact {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone)]
pub struct SovereignStartupEntry {
    pub name: String,
    pub is_enabled: bool,
    pub boot_delay_ms: u32,       // Time taken to initialize during boot
    pub memory_footprint_mb: u64, // RAM consumed by background daemon
    pub impact: StartupImpact,
    pub postponed_delay_sec: u32, // Delay configured before launching daemon (Soluto-style)
}

impl SovereignStartupEntry {
    pub fn new(name: &str, boot_delay_ms: u32, mem_mb: u64) -> Self {
        let impact = if boot_delay_ms > 1000 || mem_mb > 128 {
            StartupImpact::High
        } else if boot_delay_ms > 250 || mem_mb > 32 {
            StartupImpact::Medium
        } else {
            StartupImpact::Low
        };

        Self {
            name: name.to_string(),
            is_enabled: true,
            boot_delay_ms,
            memory_footprint_mb: mem_mb,
            impact,
            postponed_delay_sec: 0,
        }
    }
}

/// SovereignStartupOptimizer manages startup entries.
/// - Calculates cumulative boot delay penalties (like Fedora's systemd-analyze blame).
/// - Delays/Postpones execution of heavy, non-essential services (Soluto-style timeline management).
/// - Safely disables unneeded diagnostic tasks or background daemons (Sysinternals Autoruns-style).
pub struct SovereignStartupOptimizer {
    pub entries: Vec<SovereignStartupEntry>,
}

impl SovereignStartupOptimizer {
    pub fn new() -> Self {
        let mut optimizer = Self {
            entries: Vec::new(),
        };
        optimizer.seed_default_services();
        optimizer
    }

    fn seed_default_services(&mut self) {
        // Enumerate real systemd unit files. Boot delay and memory cost are
        // not knowable without systemd-analyze, so they are recorded as zero
        // rather than fabricated.
        let mut dirs = vec![
            "/etc/systemd/system".to_string(),
            "/run/systemd/system".to_string(),
            "/usr/lib/systemd/system".to_string(),
            "/lib/systemd/system".to_string(),
        ];
        if let Ok(home) = std::env::var("HOME") {
            dirs.push(format!("{}/.config/systemd/user", home));
        }
        for dir in dirs {
            let Ok(rd) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in rd.flatten() {
                let name = entry.file_name();
                let Some(name) = name.to_str() else { continue };
                if !name.ends_with(".service") || name.ends_with(".wants") {
                    continue;
                }
                self.entries.push(SovereignStartupEntry {
                    name: name.trim_end_matches(".service").to_string(),
                    is_enabled: true,
                    boot_delay_ms: 0,
                    memory_footprint_mb: 0,
                    impact: StartupImpact::Low,
                    postponed_delay_sec: 0,
                });
            }
        }
        self.entries.sort_by(|a, b| a.name.cmp(&b.name));
        self.entries.dedup_by(|a, b| a.name == b.name);
    }

    /// Toggles a service's enabled state (Sysinternals Autoruns-style toggle-off)
    pub fn toggle_service(&mut self, name: &str, is_enabled: bool) -> Result<(), &'static str> {
        for entry in &mut self.entries {
            if entry.name == name {
                entry.is_enabled = is_enabled;
                return Ok(());
            }
        }
        Err("Startup service not found")
    }

    /// Sets a launch delay to postpone execution and reduce boot concurrency bottlenecks (Soluto-style)
    pub fn postpone_service(&mut self, name: &str, delay_sec: u32) -> Result<(), &'static str> {
        for entry in &mut self.entries {
            if entry.name == name {
                entry.postponed_delay_sec = delay_sec;
                return Ok(());
            }
        }
        Err("Startup service not found")
    }

    /// Analyzes the boot timeline and returns total boot savings and recommendation descriptions
    pub fn generate_boot_recommendations(&self) -> (u32, Vec<String>) {
        let mut total_delay_saved_ms = 0;
        let mut recommendations = Vec::new();

        for entry in &self.entries {
            if !entry.is_enabled {
                total_delay_saved_ms += entry.boot_delay_ms;
                recommendations.push(format!("Disabled high-impact service: {}", entry.name));
            } else if entry.postponed_delay_sec > 0 {
                total_delay_saved_ms += entry.boot_delay_ms;
                recommendations.push(format!(
                    "Postponed launching '{}' by {}s to clear boot concurrency",
                    entry.name, entry.postponed_delay_sec
                ));
            } else if entry.impact == StartupImpact::High {
                recommendations.push(format!(
                    "Recommendation: Postpone or disable '{}' to save {}ms at startup",
                    entry.name, entry.boot_delay_ms
                ));
            }
        }

        (total_delay_saved_ms, recommendations)
    }
}

impl Default for SovereignStartupOptimizer {
    fn default() -> Self {
        Self::new()
    }
}

impl OptimizationStrategy for SovereignStartupOptimizer {
    fn apply(&mut self) -> Result<OptimizationResult, OptimizationError> {
        let before_enabled_count = self.entries.iter().filter(|e| e.is_enabled).count();

        // Auto-optimize: Disable high impact telemetry and postpone medium impact checkers
        let mut delay_freed_ms = 0;
        for entry in &mut self.entries {
            if entry.name.contains("telemetry") && entry.is_enabled {
                entry.is_enabled = false;
                delay_freed_ms += entry.boot_delay_ms;
            } else if entry.impact == StartupImpact::Medium && entry.postponed_delay_sec == 0 {
                entry.postponed_delay_sec = 30; // Postpone by 30 seconds
                delay_freed_ms += entry.boot_delay_ms;
            }
        }

        let after_enabled_count = self.entries.iter().filter(|e| e.is_enabled).count();
        let services_optimized = before_enabled_count - after_enabled_count;

        Ok(OptimizationResult {
            strategy_name: self.name().to_string(),
            success: true,
            // This strategy only mutates the in-memory plan; no real daemon is
            // stopped here, so no RAM is actually freed.
            memory_freed_mb: 0,
            cpu_saved_percent: 0.0,
            message: format!(
                "Planned startup optimization: {} services disabled/postponed, projected boot-delay reduction {}ms",
                services_optimized, delay_freed_ms
            ),
        })
    }

    fn name(&self) -> &str {
        "SovereignStartupOptimizer"
    }

    fn is_applicable(&self) -> bool {
        // Always applicable to trim boot lag
        true
    }
}

/// Performance profile
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PerformanceProfile {
    Balanced,
    Performance,
    PowerSaver,
    Extreme,
}

/// OOP-based Performance Enhancer Manager
pub struct PerformanceEnhancer {
    strategies: Vec<Box<dyn OptimizationStrategy>>,
    profile: PerformanceProfile,
    auto_optimize: bool,
    optimization_interval: Duration,
    last_optimization: Option<u64>,
    results: Vec<OptimizationResult>,
}

impl PerformanceEnhancer {
    pub fn new() -> Self {
        Self {
            strategies: Vec::new(),
            profile: PerformanceProfile::Balanced,
            auto_optimize: false,
            optimization_interval: Duration::from_secs(300), // 5 minutes
            last_optimization: None,
            results: Vec::new(),
        }
    }

    /// Add an optimization strategy (OOP Factory pattern)
    pub fn add_strategy(mut self, strategy: Box<dyn OptimizationStrategy>) -> Self {
        self.strategies.push(strategy);
        self
    }

    /// Set performance profile
    pub fn with_profile(mut self, profile: PerformanceProfile) -> Self {
        self.profile = profile;
        self
    }

    /// Enable auto-optimization
    pub fn with_auto_optimize(mut self, auto: bool, interval: Duration) -> Self {
        self.auto_optimize = auto;
        self.optimization_interval = interval;
        self
    }

    /// Run all applicable optimizations
    pub fn optimize(&mut self) -> Result<Vec<OptimizationResult>, OptimizationError> {
        let mut results = Vec::new();

        for strategy in &mut self.strategies {
            if strategy.is_applicable() {
                match strategy.apply() {
                    Ok(result) => results.push(result),
                    Err(e) => {
                        results.push(OptimizationResult {
                            strategy_name: strategy.name().to_string(),
                            success: false,
                            memory_freed_mb: 0,
                            cpu_saved_percent: 0.0,
                            message: format!("Failed: {:?}", e),
                        });
                    }
                }
            }
        }

        self.last_optimization = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|d| d.as_secs());
        self.results = results.clone();

        Ok(results)
    }

    /// Auto-optimize if interval has elapsed
    pub fn auto_optimize_if_needed(&mut self) -> Option<Vec<OptimizationResult>> {
        if !self.auto_optimize {
            return None;
        }

        Some(self.optimize().unwrap_or_default())
    }

    /// Get optimization results
    pub fn results(&self) -> &[OptimizationResult] {
        &self.results
    }

    /// Get total memory freed
    pub fn total_memory_freed(&self) -> u64 {
        self.results.iter().map(|r| r.memory_freed_mb).sum()
    }

    /// Get total CPU saved
    pub fn total_cpu_saved(&self) -> f64 {
        self.results.iter().map(|r| r.cpu_saved_percent).sum()
    }
}

impl Default for PerformanceEnhancer {
    fn default() -> Self {
        Self::new()
    }
}

/// Optimization errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptimizationError {
    PermissionDenied(String),
    ResourceBusy(String),
    InvalidConfiguration(String),
    SystemError(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_memory_optimization() {
        let strategy = MemoryOptimization::new();
        assert!(strategy.name() == "MemoryOptimization");
    }

    #[test]
    fn test_cpu_optimization() {
        let strategy = CpuOptimization::new();
        assert!(strategy.name() == "CpuOptimization");
    }

    #[test]
    fn test_performance_enhancer_creation() {
        let enhancer = PerformanceEnhancer::new()
            .add_strategy(Box::new(MemoryOptimization::new()))
            .add_strategy(Box::new(CpuOptimization::new()))
            .add_strategy(Box::new(SovereignStartupOptimizer::new()))
            .with_profile(PerformanceProfile::Performance);
        assert_eq!(enhancer.strategies.len(), 3);
    }

    #[test]
    fn test_optimization() {
        let mut enhancer = PerformanceEnhancer::new().add_strategy(Box::new(
            MemoryOptimization::new().aggressive().with_target(90.0),
        ));
        let results = enhancer.optimize().unwrap();
        assert!(!results.is_empty());
    }

    #[test]
    fn test_auto_optimize() {
        let mut enhancer = PerformanceEnhancer::new()
            .add_strategy(Box::new(MemoryOptimization::new()))
            .with_auto_optimize(true, Duration::from_secs(0));
        let results = enhancer.auto_optimize_if_needed();
        assert!(results.is_some());
    }

    #[test]
    fn test_startup_optimizer_autoruns_soluto() {
        let mut opt = SovereignStartupOptimizer::new();

        // Entries are seeded from real systemd units; on hosts without
        // systemd dirs the list is legitimately empty.
        if let Some(first) = opt.entries.first() {
            let name = first.name.clone();
            assert!(opt.toggle_service(&name, false).is_ok());
            assert!(opt.postpone_service(&name, 45).is_ok());
            let entry = opt.entries.iter().find(|e| e.name == name).unwrap();
            assert_eq!(entry.postponed_delay_sec, 45);
            assert!(!entry.is_enabled);

            let (saved_ms, _recs) = opt.generate_boot_recommendations();
            let _ = saved_ms; // real units report zero boot delay
        }
        assert!(opt.toggle_service("definitely-not-a-real-unit-xyz", false).is_err());

        // Apply strategy — planning only, no fabricated RAM savings.
        let mut opt_strategy = SovereignStartupOptimizer::new();
        let res = opt_strategy.apply().unwrap();
        assert!(res.success);
        assert_eq!(res.memory_freed_mb, 0);
        assert!(res.message.contains("Planned startup optimization"));
    }
}
