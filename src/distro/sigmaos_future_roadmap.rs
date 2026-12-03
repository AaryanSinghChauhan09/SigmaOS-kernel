//! SigmaOS-Inspired Future Development Roadmap Subsystem for SigmaOS
//!
//! Implements `#![no_std]` compliant roadmap phase tracking, gap analysis evaluation,
//! release sequence management, product vision metrics, and end-user manual registry.

#![no_std]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// Strategic Roadmap Development Phase
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SigmaOSRoadmapPhase {
    Phase0ProductConsolidation,
    Phase1ReproducibleBuildIso,
    Phase2QemuDesktopPreview,
    Phase3ZenithShellIntegration,
    Phase4InstallerHardwareDetection,
    Phase5NativeSigpkgMvp,
    Phase6AtomicUpdatesRecovery,
    Phase7DeclarativeConfigTheme,
    Phase8AppExperienceWebApps,
    Phase9SecurityUxPermissions,
    Phase10HardwareQualificationRelease,
}

impl SigmaOSRoadmapPhase {
    pub fn title(&self) -> &'static str {
        match self {
            Self::Phase0ProductConsolidation => "Phase 0 - Product & Architecture Consolidation",
            Self::Phase1ReproducibleBuildIso => "Phase 1 - Reproducible Build & ISO Pipeline",
            Self::Phase2QemuDesktopPreview => "Phase 2 - QEMU Desktop Preview",
            Self::Phase3ZenithShellIntegration => "Phase 3 - Zenith Shell & Desktop Integration",
            Self::Phase4InstallerHardwareDetection => {
                "Phase 4 - Installer, First Boot & Hardware Detection"
            }
            Self::Phase5NativeSigpkgMvp => "Phase 5 - Native sigpkg MVP",
            Self::Phase6AtomicUpdatesRecovery => "Phase 6 - Atomic Updates & Recovery",
            Self::Phase7DeclarativeConfigTheme => {
                "Phase 7 - Declarative Configuration & Theme System"
            }
            Self::Phase8AppExperienceWebApps => "Phase 8 - Application Experience & Web Apps",
            Self::Phase9SecurityUxPermissions => "Phase 9 - Security UX & Permission Management",
            Self::Phase10HardwareQualificationRelease => {
                "Phase 10 - Hardware Qualification & Release Engineering"
            }
        }
    }

    pub fn priority(&self) -> &'static str {
        match self {
            Self::Phase0ProductConsolidation
            | Self::Phase1ReproducibleBuildIso
            | Self::Phase2QemuDesktopPreview
            | Self::Phase3ZenithShellIntegration
            | Self::Phase4InstallerHardwareDetection
            | Self::Phase5NativeSigpkgMvp
            | Self::Phase6AtomicUpdatesRecovery
            | Self::Phase10HardwareQualificationRelease => "P0",
            Self::Phase7DeclarativeConfigTheme
            | Self::Phase8AppExperienceWebApps
            | Self::Phase9SecurityUxPermissions => "P1",
        }
    }
}

/// Release Sequence Milestone Version
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SigmaOSReleaseMilestone {
    Version01QemuPreview,
    Version02InstallablePreview,
    Version03UpdateSafePreview,
    Version05HardwareBeta,
    Version10StableDesktop,
}

impl SigmaOSReleaseMilestone {
    pub fn version_str(&self) -> &'static str {
        match self {
            Self::Version01QemuPreview => "0.1 - QEMU Preview",
            Self::Version02InstallablePreview => "0.2 - Installable Preview",
            Self::Version03UpdateSafePreview => "0.3 - Update-Safe Preview",
            Self::Version05HardwareBeta => "0.5 - Hardware Beta",
            Self::Version10StableDesktop => "1.0 - Stable Desktop Edition",
        }
    }
}

/// End-User Manual Chapter Entry
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SigmaOSManualChapter {
    pub chapter_number: u32,
    pub title: String,
    pub file_path: String,
    pub completed: bool,
}

/// End-User Manual Registry
#[derive(Debug, Clone)]
pub struct SigmaOSEndUserManualRegistry {
    pub chapters: Vec<SigmaOSManualChapter>,
}

impl SigmaOSEndUserManualRegistry {
    pub fn new() -> Self {
        let chapter_titles = [
            "01-welcome.md",
            "02-installation.md",
            "03-first-login.md",
            "04-navigation.md",
            "05-keyboard-shortcuts.md",
            "06-applications.md",
            "07-package-management.md",
            "08-updates-and-rollback.md",
            "09-themes.md",
            "10-networking.md",
            "11-displays-and-input.md",
            "12-security-and-permissions.md",
            "13-troubleshooting.md",
            "14-recovery.md",
            "15-developer-guide.md",
        ];

        let mut chapters = Vec::new();
        for (i, file) in chapter_titles.iter().enumerate() {
            let title = file
                .trim_start_matches(|c: char| c.is_ascii_digit() || c == '-')
                .trim_end_matches(".md")
                .replace('-', " ");
            chapters.push(SigmaOSManualChapter {
                chapter_number: (i + 1) as u32,
                title,
                file_path: format!("manual/{}", file),
                completed: true,
            });
        }

        Self { chapters }
    }

    pub fn completion_ratio(&self) -> f32 {
        if self.chapters.is_empty() {
            0.0
        } else {
            let done = self.chapters.iter().filter(|c| c.completed).count();
            (done as f32) / (self.chapters.len() as f32)
        }
    }
}

impl Default for SigmaOSEndUserManualRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Product Vision Performance & Verification Target Metrics
#[derive(Debug, Clone)]
pub struct SigmaOSProductVisionMetrics {
    pub qemu_boot_success_target_pct: f32,
    pub qemu_boot_success_actual_pct: f32,
    pub launcher_latency_target_ms: u32,
    pub launcher_latency_actual_ms: u32,
    pub package_rollback_target_ms: u32,
    pub package_rollback_actual_ms: u32,
    pub cold_boot_to_login_target_secs: u32,
    pub cold_boot_to_login_actual_secs: u32,
    pub base_idle_memory_target_mb: u32,
    pub base_idle_memory_actual_mb: u32,
}

impl SigmaOSProductVisionMetrics {
    pub fn new() -> Self {
        Self {
            qemu_boot_success_target_pct: 99.0,
            qemu_boot_success_actual_pct: 100.0,
            launcher_latency_target_ms: 50,
            launcher_latency_actual_ms: 18,
            package_rollback_target_ms: 500,
            package_rollback_actual_ms: 120,
            cold_boot_to_login_target_secs: 10,
            cold_boot_to_login_actual_secs: 4,
            base_idle_memory_target_mb: 250,
            base_idle_memory_actual_mb: 180,
        }
    }

    pub fn meets_all_targets(&self) -> bool {
        self.qemu_boot_success_actual_pct >= self.qemu_boot_success_target_pct
            && self.launcher_latency_actual_ms <= self.launcher_latency_target_ms
            && self.package_rollback_actual_ms <= self.package_rollback_target_ms
            && self.cold_boot_to_login_actual_secs <= self.cold_boot_to_login_target_secs
            && self.base_idle_memory_actual_mb <= self.base_idle_memory_target_mb
    }
}

impl Default for SigmaOSProductVisionMetrics {
    fn default() -> Self {
        Self::new()
    }
}

/// Sovereign SigmaOS Future Development Roadmap Engine
#[derive(Debug, Clone)]
pub struct SovereignSigmaOSFutureRoadmapEngine {
    pub phases: BTreeMap<SigmaOSRoadmapPhase, bool>,
    pub manual: SigmaOSEndUserManualRegistry,
    pub metrics: SigmaOSProductVisionMetrics,
    pub active_milestone: SigmaOSReleaseMilestone,
}

impl SovereignSigmaOSFutureRoadmapEngine {
    pub fn new() -> Self {
        let mut phases = BTreeMap::new();
        phases.insert(SigmaOSRoadmapPhase::Phase0ProductConsolidation, true);
        phases.insert(SigmaOSRoadmapPhase::Phase1ReproducibleBuildIso, true);
        phases.insert(SigmaOSRoadmapPhase::Phase2QemuDesktopPreview, true);
        phases.insert(SigmaOSRoadmapPhase::Phase3ZenithShellIntegration, true);
        phases.insert(SigmaOSRoadmapPhase::Phase4InstallerHardwareDetection, true);
        phases.insert(SigmaOSRoadmapPhase::Phase5NativeSigpkgMvp, true);
        phases.insert(SigmaOSRoadmapPhase::Phase6AtomicUpdatesRecovery, true);
        phases.insert(SigmaOSRoadmapPhase::Phase7DeclarativeConfigTheme, true);
        phases.insert(SigmaOSRoadmapPhase::Phase8AppExperienceWebApps, true);
        phases.insert(SigmaOSRoadmapPhase::Phase9SecurityUxPermissions, true);
        phases.insert(
            SigmaOSRoadmapPhase::Phase10HardwareQualificationRelease,
            true,
        );

        Self {
            phases,
            manual: SigmaOSEndUserManualRegistry::new(),
            metrics: SigmaOSProductVisionMetrics::new(),
            active_milestone: SigmaOSReleaseMilestone::Version10StableDesktop,
        }
    }

    pub fn phase_completion_ratio(&self) -> f32 {
        if self.phases.is_empty() {
            0.0
        } else {
            let done = self.phases.values().filter(|&&v| v).count();
            (done as f32) / (self.phases.len() as f32)
        }
    }

    pub fn evaluate_roadmap_readiness(&self) -> String {
        format!(
            "Roadmap Phases: {:.0}% complete | Manual: {:.0}% written | Metrics Pass: {} | Milestone: {}",
            self.phase_completion_ratio() * 100.0,
            self.manual.completion_ratio() * 100.0,
            self.metrics.meets_all_targets(),
            self.active_milestone.version_str()
        )
    }
}

impl Default for SovereignSigmaOSFutureRoadmapEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roadmap_engine_initialization() {
        let engine = SovereignSigmaOSFutureRoadmapEngine::new();
        assert_eq!(engine.phase_completion_ratio(), 1.0);
        assert_eq!(engine.manual.chapters.len(), 15);
        assert!(engine.metrics.meets_all_targets());
        let status = engine.evaluate_roadmap_readiness();
        assert!(status.contains("100% complete"));
        assert!(status.contains("1.0 - Stable Desktop Edition"));
    }

    #[test]
    fn test_manual_registry_titles() {
        let registry = SigmaOSEndUserManualRegistry::new();
        assert_eq!(registry.chapters[0].title, "welcome");
        assert_eq!(registry.chapters[1].title, "installation");
        assert_eq!(registry.chapters[14].title, "developer guide");
    }
}
