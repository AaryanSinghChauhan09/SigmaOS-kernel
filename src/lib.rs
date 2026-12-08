#![allow(warnings, unused)]
#![allow(clippy::all)]
// SigmaOS Library
// Core library for SigmaOS operating system

extern crate alloc;

// Temporary stubs for missing implementations
pub mod stubs;

pub mod ai;
pub mod arch_kernel_inspirations;
pub mod arch_sigmaos_design;
pub mod auth;
pub mod compositor;
pub mod graphics;

pub mod access;
pub mod accessibility;
pub mod audio;
pub mod automation;
pub mod branding;
pub mod build;
pub mod clipboard;
pub mod community;
pub mod compatibility;
pub mod container;
pub mod contributing;
pub mod creative;
pub use creative::anicraft::*;
pub use creative::anicraft_advancements_pr::*;
pub use creative::artcraft_advancements_pr::*;
pub use creative::designcraft::*;
pub use creative::deckcraft::*;
pub use creative::fontcraft::*;
pub use creative::printcraft::*;
pub use creative::threedcraft_spatial_computing_pr::*;
pub use creative::voicecraft::*;
pub use creative::wordcraft::*;
pub mod customization;
pub mod dashboard;
pub mod database;
pub mod desktop;
pub mod development;
pub mod device;
pub use device::*;
pub mod diagnostics;
pub use diagnostics::*;
pub mod distro;
pub mod input;
pub mod ipc;
pub mod storage;
pub use storage::*;
pub mod system;
pub use distro::sovereign_linux_bsd_wiki_master_engine::*;
pub use system::sovereign_init_and_supervisor_advancements_v67::*;
pub use system::*;
pub mod driver;
pub mod drivers;
pub use drivers::sovereign_comprehensive_drivers::*;
pub mod crypto;
pub mod filesystem;
pub mod futuristic_modules;
pub mod governance;
pub use governance::*;
pub mod gaming;
pub mod gpu;
pub mod init;
pub mod kernel;
pub mod klib;
pub mod memory;
pub use memory::low_level;
pub use memory::page_compaction::*;
pub mod network;
pub mod observability;
pub mod orchestration;
pub mod package;
pub mod quickshell;
pub mod sigmaos;
pub mod sigmaos_bar;
pub mod sigmaos_overlay;
pub mod sigmaos_plugin;
pub mod wallpaper_palette;
pub use package::{
    ForeignRepoIndexParser, PkgConfig, SandboxActionType, SandboxedScriptletResult, SigmaPkg,
    SovereignDistroPackageAdvancementsSuiteV10, SovereignDistroPackageAdvancementsSuiteV11,
    SovereignDistroPackageAdvancementsSuiteV14, SovereignDistroPackageAdvancementsSuiteV19,
    SovereignDistroPackageAdvancementsSuiteV20, SovereignDistroPackageAdvancementsSuiteV32,
    SovereignDistroPackageAdvancementsSuiteV33, SovereignDistroPackageAdvancementsSuiteV40,
    SovereignDistroPackageAdvancementsSuiteV41, SovereignDistroPackageAdvancementsSuiteV47,
    SovereignDistroPackageAdvancementsSuiteV50, SovereignDistroPackageAdvancementsSuiteV64,
    SovereignDistroPackageAdvancementsSuiteV66, SovereignDistroPackageAdvancementsSuiteV67,
    SovereignDistroPackageAdvancementsSuiteV68, SovereignDistroPackageAdvancementsSuiteV86,
    SovereignDistroPackagePrGatewayV68, SovereignDistroPackagePrGatewayV86,
    SovereignUniversalPackageVerifier, UniversalDistroPackageOrchestrator,
    UniversalForeignPackageFormat, UniversalForeignPackageFormatConverter, UniversalPackageFormat,
    UniversalPackageImporter, UniversalPackageTriggerEngine, UniversalPackageTriggerType,
    UniversalPackageVerificationResult,
};
pub mod process;
pub mod productivity;
pub use productivity::*;
pub mod remote;
pub mod resilience;
pub mod runtime;
pub use runtime::*;
pub mod security;
pub mod shell;
pub mod sigpkg;
pub use filesystem::{
    AutofsMountTrigger, EphemeralTmpfsMountGovernor, FscryptInodeRecord, FscryptPolicy,
    SovereignAtomicGenerationRootfsGuard, SovereignCanonicalFhsResolver,
    SovereignFscryptAutofsEngine, SovereignMultiDistroFhsHierarchyEngine,
    SyntheticProcSysfsProvider,
};
pub use package::{
    SovereignDistroPackageAdvancementsSuiteV5, SovereignDistroPackageAdvancementsSuiteV8,
    SovereignUniversalPackageFormatMasterEngine, UniversalPackageFormatKind,
};
pub use sigpkg::{
    SovereignUniversalPackageManagerInteropEngine, SovereignUniversalPackageTranslationBridge,
};
pub mod hardware;
pub mod installer;
pub use installer::*;
pub mod interrupt;
pub mod ml;
pub mod thread;
pub mod virtualization;
pub use desktop::sovereign_desktop_toolkits_and_services::*;
pub use desktop::{
    CachyosGamescopeHandheldOverlay, Gnome46MutterEngine, ItsFossQuickShareAndBackupHud,
    KdePlasma6Engine, LuminaBsdDesktopEngine, PhoronixPerformanceBenchmarkWidget,
    PopOsKdeTilingWorkspaceGridEngine, SovereignUxMasterEngine, SwayRegolithWmEngine,
    WindowsCopilotAiAssistantSidebar, Xfce418Engine,
};
pub use kernel::{
    CfiFunctionSignature, KptrRestrictLevel, SovereignHardenedSecurityMitigationsEngine,
    SovereignKernelDistroParityPrGateway, SovereignKernelNextGenDistroInnovationsPrGateway,
    SovereignKernelOpenSourceInnovationsPrGateway,
    SovereignKernelOpenSourceOsDistroAdvancementsV65PrGateway,
    SovereignKernelOpenSourceOsDistroAdvancementsV68PrGateway,
    SovereignKernelOpenSourceOsDistroAdvancementsV75PrGateway,
    SovereignKernelOpenSourceOsDistroBreakthroughsPrGateway,
    SovereignKernelOpenSourceOsDistroInnovationsV72PrGateway,
    SovereignLinuxBsdKernelInnovationsPrGateway,
};
pub use process::{
    AdvancedIpcHub, BsdRusage, CancellationType, CoreDumpMetadata, EventFd,
    JobControlLifecycleEngine, JobState, Pid, PidAllocator, PidError, PosixMessage,
    PosixMessageQueue, ProcessCancelState, ProcessCancellationAndTerminationManager,
    ProcessControlError, ProcessEntry, ProcessJobEntry, ProcessLifecycleTracker, ProcessState,
    ProcessStateError, ProcessTable, ProcessTableError, ProcessVmReadWriteEngine,
    ProcessWaiterAndRusageCollector, SigQueuePayload, SovereignProcess, SovereignProcessManager,
    SovereignProcessState, WaitStatus, ZeroCopyIpcChannel, WCONTINUED, WNOHANG, WUNTRACED,
};
pub mod linuxmint_inspirations;
pub use linuxmint_inspirations::{
    AppTheme, BackupFileEntry, BulkyRenamer, CaptainInstaller, CaptainSource, CatalogPackage,
    ConfigBackend, DebPackage, DesktopIconFlags, DiagnosticField, DocumentBookmark,
    DocumentSearchMatch, DriverPackageSource, FsFormat, HypnotixIptvPlayer, IptvProvider,
    IsolationMode, LanPeer, LanWarpEngine, MintBackupEngine, MintConfigHub, MintDesktopEngine,
    MintDriverIsoMountEngine, MintLocaleEngine, MintMenuEngine, MintMenuItem,
    MintMirrorSpeedTester, MintNannyFilter, MintReportDiagnostics, MintSoftwareCatalogEngine,
    MintStickFormatter, MintStickIsoVerifier, MintUpgradeEngine, MintUpgradePhase, MintWelcomeFlow,
    NannyDecision, PackageListEntry, PartitionScheme, ProviderType, RenameConflict, RenameRule,
    RenamedFile, RepositoryMirror, RequestIncoming, SessionControlAction, StickyNote,
    StickyNotesManager, ThingyEntry, ThingyKind, ThingyRecentDocs, TransferOutcome,
    TransferRequest, TvChannel, UsbDevice, WebEngineKind, Webapp, WebappManager, WelcomeStep,
    XAppDocumentReader, XAppImageViewer, XAppStatusIconBadgeManager, XAppTextEditor,
    XAppThemeEngine, XAppTrayBadge, WARP_AUTH_PORT, WARP_MDNS_UDP_PORT, WARP_TRANSFER_PORT,
};
pub mod distro_inspirations;
pub mod tools;
pub use desktop::elementary_os_ecosystem_expansion_v64::*;
pub use distro::additional_linux_bsd_components::*;
// Module-path re-exports so `crate::<module>` resolves under cfg(test)/standalone_test
pub use distro::open_source_os_debian_unimplemented_ideas_pr::*;
pub use distro::sigmaos_omakase_ultimate_parity::*;
pub use distro::sovereign_2050_distro_supremacy_engine::*;
pub use distro::sovereign_2055_distro_supremacy_engine::*;
pub use distro::sovereign_2060_distro_supremacy_engine::*;
pub use distro::sovereign_2070_distro_supremacy_engine::*;
pub use distro::sovereign_2075_distro_supremacy_engine::*;
pub use distro::sovereign_freebsd_advanced_subsystems_pr::*;
pub use distro::sovereign_lfs_bsd_nextgen_advancements_pr::*;
pub use distro::sovereign_linux_bsd_all_subsystems_harmony::*;
pub use distro::sovereign_linux_bsd_master_synthesis::*;
pub use distro::sovereign_media_and_distro_unimplemented_innovations::*;
pub use distro::sovereign_mint_sigmaos_apex_dominance_v30::*;
pub use distro::sovereign_mint_sigmaos_innovations_v31::*;
pub use distro::sovereign_mint_sigmaos_v32_apex_arsenal::*;
pub use distro::sovereign_mint_sigmaos_v33_apex_vanguard::*;
pub use distro::sovereign_mint_sigmaos_v34_apex_pantheon::*;
pub use distro::sovereign_thousands_distro_components::*;
pub use distro::sovereign_universal_subsystem_interop::*;
pub use distro::sovereign_universal_subsystem_interop::*;
pub use distro::tech_media_publication_innovations::*;
pub use distro::SovereignMasterSubsystemDistroHarmonizer;
pub use kernel::tss_ring3_user_mode::*;
pub use package::sovereign_distro_package_advancements_v73::*;
pub use package::sovereign_distro_package_advancements_v74::*;
pub use package::sovereign_distro_package_advancements_v87::*;
pub use package::sovereign_distro_package_advancements_v88::*;
pub use package::sovereign_distro_package_advancements_v89::*;
pub use package::sovereign_distro_package_advancements_v90::*;
pub use tools::tech_media_extended_suite::*;
pub mod sovereign_wiki_master_engine;
pub use sovereign_wiki_master_engine::*;
pub mod unimplemented_features;
pub mod unimplemented_tools;
pub mod wiki_unimplemented_ideas;
pub use wiki_unimplemented_ideas::*;
pub mod arch;
pub use arch::sovereign_rust_osdev_synthesis::*;
pub mod compiler;
pub mod userland;

pub mod audit;
pub mod backup;
pub mod bluetooth;
pub mod boot;
pub use boot::start_assembly_entry::*;
pub use boot::*;
pub mod browser_handoff;
pub mod toolchain {
    pub mod adapter;
    pub mod bootstrap;
    pub mod capsule;
    pub mod codex;
    pub mod cross_compile;
    pub mod self_host;
    pub mod sovereign_toolchain_development_advancements_pr;
}
pub use toolchain::sovereign_toolchain_development_advancements_pr::*;
pub mod scheduler;

pub use accessibility::{
    AccessibilityCategory, AccessibilityError, AccessibilityFeature, AccessibilityFramework,
    AccessibilityProfile, AccessibilitySetting, BrailleDisplay, ColorFilter, KeyID, KeyType,
    Magnifier, MagnifierID, MagnifierManager, OnScreenKeyboard, ScreenReader, SimpleBrailleDisplay,
    SimpleColorFilter, SimpleMagnifier, SimpleMagnifierManager, SimpleOnScreenKeyboard,
    SimpleScreenReader, SimpleStickyKeys, SimpleVirtualKey, SimpleVoice, StickyKeys, VirtualKey,
    Voice, VoiceGender, VoiceID,
};
pub use automation::{
    AiOptimizer, AutomationError, OptimizationCategory, OptimizationError,
    OptimizationRecommendation, PerformanceProfile, PredictiveModel, ScriptArgumentRouter,
    SystemAction, SystemAutomationManager, SystemAutomationRule, SystemEventType, SystemPrediction,
    SystemState,
};
pub use compatibility::general_purpose_os_transformation_suite::*;
pub use compatibility::mint_sigmaos_coexistence_interop_engine::*;
pub use compatibility::mint_sigmaos_complete_gap_closure::*;
pub use compatibility::mint_sigmaos_federated_desktop_engine::*;
pub use compatibility::mint_sigmaos_migration_bridge::*;
pub use compatibility::mint_sigmaos_vanguard_subsystem_suite::*;
pub use compatibility::{
    ApplicationBinary, BinaryFormat, CompatibilityError, CompatibilityManager, CompatibilityMode,
    ContainerRuntime, FedoraMasterPrDeploymentSuite, MintMasterPrDeploymentSuite, TargetPlatform,
    TranslationLayer,
};
pub use container::{
    ContainerError, ContainerID, ContainerInfo, ContainerRuntime as CoreContainerRuntime,
    ContainerState, RuntimeCapability, RuntimeStats, SimpleContainer, SimpleContainerRuntime,
};
pub use customization::{
    Action, Condition, CustomizationEngine, CustomizationError, Routine, Theme, TriggerType,
};
pub use dashboard::statutory_compliance::{
    ComplianceRuleStatus, DisputeAuditRollbackEngine, PenaltyBreachNotifier, StatutoryBreachAlert,
    StatutoryFramework, StatutoryGovernanceLayer, StatutoryGovernanceRule,
};
pub use dashboard::{
    DashboardWidget, MetricData, MetricType, SystemMonitor, UnifiedDashboard, WidgetType,
};
pub use distro::{
    AdminAction, AiSysAdmin, ApexFlakeInput, AppBundleRuntime, AppManifest, AppsAuditTool,
    AptCacheSimulator, ArchBuildSystem, ArchMirror, ArchPacmanHooksManager, ArchRepoType,
    AuditResult, AuditRule, AurHelper, AurPackage, BackupSnapshot, BackupSystem,
    BoreSchedulerGovernor, BountyStatus, BsdSecureNtpConstraintSync, BsdStatefulPacketFilter,
    BugBountyProgram, BugBountyReport, BuildJob, BuildStatus, BundleError, CachyKernelVariant,
    CachyPackageRepo, CanFrame, CertificationStatus, ChannelManager, CloudInitBootstrapEngine,
    CommunityConference, ComplianceAuditor, ComponentType, ConferenceTalk, ConfigHook,
    CpuArchitecture, CpuCapabilities, CrossBuildPipeline, CrossbowVnic, DaxMemoryRegion,
    DebianPolicyEnforcer, DebianSocialContract, DevTool, DeveloperToolkit, DirectoryService,
    DirectoryUser, DllLoader, DllModule, DpkgMultiArch,
    DragonFlyBsdMissingComponentsParityPrGateway, DragonFlyHammerFs, EcuController, EduChallenge,
    EduPlayground, ForumChannel, ForumPost, FreezeBasedStabilization, GNUGuixShepherdSupervisor,
    GdiObjectType, GentooPortageUseFlagsEngine, GuixDerivation, GuixFunctionalStore, HalError,
    Hammer2MultiMasterPfsReplication, Hammer2Snapshot, Hammer2TxgRecord, HardwareAbstractionLayer,
    HardwareCertificate, HardwareCertificationProgram, HardwareProfile, HardwareRegressionSuite,
    HelpSystem, HookAction, HookWhen, HowToGuide, HpcClusterJob, HpcJobState, ImeCandidate,
    InputMethodEngine, InstallationTarget, InstallerError, InstallerStep, IntegrityState,
    KernelTrace, LanguagePack, LinuxSyscall, LiveDebugger, LiveInstaller, LivepatchManager,
    LivepatchPatch, LocaleManager, ManPage, MicroArchLevel, MpiCommunicator, NetBsdRumpKernel,
    NetplanConfig, NetplanInterface, NetplanManager, NetplanYamlRenderer, NixOSFlakeEngine,
    OstreeDeployment, OstreeDeploymentEngine, P2pNode, PackageBuildService, PacmanHook,
    PacmanSyncManager, PacmanSyncPackage, PfRuleAction, PfStateEntry, PfStateSynchronizationEngine,
    PfSyncMessage, PfSyncMsgType, PfsClusterNode, PortagePackage, PosixTranslation, PqcSelfHealing,
    QAStagedRelease, RegionalSettings, RegistryType, RegistryValue, ReleaseStage, RescueISO,
    RescueISOManager, RumpKernelServer, RunitService, RunitServiceState, ServiceState,
    ShepherdService, ShepherdServiceState, SigmaAppBundle, SlackBuildCompiler, SlackPackage,
    SlackwarePkgTools, SnapperBtrfsEngine, SnapperSnapshot, SnapperType,
    SoftwareCertificationProgram, SolarisCrossbowVnicEngine, SovereignAnonScrubber,
    SovereignBundleRuntime, SovereignChannelManager, SovereignDeltaPackageSigner,
    SovereignDeltaPatch, SovereignHal, SovereignInstaller, SovereignP2PSync, SystemClosure,
    SystemStateStatus, TargetArch, TczExtensionManager, ThreeTierReleaseModel,
    TimeTravelCheckpoint, TimeTravelEngine, TinyCoreMode, TinyCoreRAMEngine, TlsConstraint,
    UpdateChannel, UpdateError, VirtioFsZeroCopyBridge, VoidRunitManager, VoidRunitSupervisor,
    WikiPage, Win32Gdi, WindowsRegistry, Yast2ControlCenter, YastSetting,
};
pub use drivers::pci_bus::{
    PciAddress, PciBarInfo, PciBarType, PciBusManager, PciDeviceNode, PciDriverMatchRule,
    PciHardwareAccess, PciHeaderType, PciInterruptMode, PcieAerLog, PcieAerSeverity, PcieAspmState,
    SimulatedPciHardwareAccess,
};
pub use drivers::{
    AudioDspStream, AudioSampleFormat, Bluetooth54LeAudioDriver, BusType, DriverCapability,
    DriverIsolationRingGuard, DrmAtomicKmsState, DrmConnectorType, DrmDisplayMode, EvdevEvent,
    EvdevEventType, EvdevInputDevice, FreeBsdDrmConnector, GpioDirection, GpioState, GpuCommand,
    GpuDriver, GpuError, HidError, HidKeyboardEvent, HidReportType, I2cSpiGpioBusController,
    InputDriver, InputEvent, InputType, IsochannelMode, IsolationRingLevel, LeAudioCodec,
    LinuxBsdWifi6e7Driver, LinuxUrb, LinuxUrbQueue, MultiTouchSlot, NetBsdRumpDriverHost,
    NetworkCommand, NetworkDriver, NetworkError, NetworkType, Nvme2ZnsFabricsDriver,
    NvmeFabricsTransport, NvmeZoneDescriptor, NvmeZoneState, OpenBsdDriverPledge, PacketSlot,
    StorageCommand, StorageDriver, StorageError, StorageType, Uac3IntelHdaAudioDspDriver,
    UrbTransferType, UsbHidDriver, VesaDriver, VesaError, VesaModeInfo, Virgl3dCmd,
    Virgl3dResource, VirtioGpuVirgl3dDriver, WifiBand, WifiMloLink, WifiProtocolMode,
    ZeroCopyPacketDriverEngine,
};
pub use filesystem::{
    FileDescriptor, FilePermissions, FileType, FsError, Inode, VirtualFilesystem,
};
pub use kernel::qemu_runtime_foundational_parity_suite::*;
pub use kernel::roundrobin::SchedulerError as RoundRobinSchedulerError;
pub use kernel::{
    AiNativeRuntime, AndroidBroadcastReceiverRegistry, BottomHalfKernelThread,
    BoundedBufferProducerConsumer, BroadcastReceiver, BuddyAllocator, CgroupResourceLimits,
    Channel, CleanCodeMetricsEvaluator, CompletionQueueEntry, CowBlock, CowStorageEngine,
    EnergyAwareScheduler, FastPacketFrame, FastPathIpc, Hammer2PfsSnapshot, HybridTask,
    InteractiveHybridScheduler, InterruptMechanism, IoUringEngine, IoUringOpcode, IpcError,
    IpcManager, KernelAccessController, KernelFastPacketEngine, LandlockAccessRight,
    LandlockPathRule, MemoryBlock, MemoryCompactionSuperpagesAllocator, Message,
    PhysicalFrameBlock, PolicyError, PolicyManager, Priority, PrivacyFirstSandbox, PrivilegeLevel,
    Process, ProtectionDomain, ResourceAllocationGraph, ResourceBroker, RoundRobinConfig,
    RoundRobinScheduler, Scheduler, SchedulerError, SelfHealingKernel, SigmaFsPlusPlus,
    SoftIrqType, SolidDesignValidator, SovereignCgroupGovernor,
    SovereignCleanCodeAndOsPrinciplesEngine, SubmissionQueueEntry, UniversalAbiTranslator,
    UserDefinedKernelFunctions, VirtualCpu, XdpAction, PAGE_SIZE,
};
pub use network::{
    compute_checksum as compute_net_checksum, IPv4Address, NetworkPacket, PacketRingBuffer,
    RingTcpState, TcpConnection, TcpError, TcpSegment, TcpSocket, TcpStack, TcpState,
    ETHERNET_HEADER_LEN, IPV4_HEADER_LEN, TCP_HEADER_LEN, UDP_HEADER_LEN,
};
pub use observability::{
    ObservabilityError, ObservabilityStack, SigmaDebug, SigmaMetrics, SigmaTrace,
    SimpleObservabilityStack,
};
pub use orchestration::{
    AutomationRule as CrossDeviceAutomationRule, AutomationTrigger, ConnectedDevice,
    ConnectionStatus, CrossDeviceAction, CrossDeviceOrchestrator, DeviceCapability,
    DeviceType as CrossDeviceType, OrchestrationError, SmartHomeDevice,
};
pub use package::{
    ConflictResolution, DependencyResolver, PackageAdapter, PackageError, PackageFormat,
    PackageSource, UnifiedPackage, UniversalPackageManager,
};
pub use productivity::{
    Achievement, AchievementType, GamifiedProductivity, Goal, LayoutPreset as TmuxLayoutPreset,
    PomodoroState, PomodoroTimer, ProductivityScore, SplitDirection as TmuxSplitDirection,
    TmuxPane, TmuxSession, TmuxSessionManager, TmuxWindow,
};
pub use remote::{
    FileTransfer, RemoteDesktop, RemoteError, RemoteSession, RemoteShell, SessionID, SessionState,
    ShellError, ShellID, ShellManager, SimpleFileTransfer, SimpleRemoteDesktop,
    SimpleRemoteSession, SimpleScreenSharing, SimpleShellManager,
};
pub use resilience::{
    RecoveryAction, RecoveryEventType, RecoveryRule, ResilienceError, SelfHealingModule,
    SystemSnapshot,
};
pub use security::hardening;
pub use security::{
    AnonSurfShunt, AntivirusAndCryptoEngineV80Engine, AntivirusAndCryptoEngineV89Engine,
    AntivirusAndCryptoEngineV90Engine, AppSandboxEngine, ArithmeticSubstitutionDeobfuscator,
    AuditAndIntrusionPreventionV80Engine, AuditAndIntrusionPreventionV89Engine,
    AuditAndIntrusionPreventionV90Engine, BsdHardeningAndIsolationV80Engine,
    BsdHardeningAndIsolationV89Engine, BsdHardeningAndIsolationV90Engine, CapabilityGate,
    CapabilityToken, ForensicStorageFilter, IdentityAndEnterpriseAuthV80Engine,
    IdentityAndEnterpriseAuthV89Engine, IdentityAndEnterpriseAuthV90Engine,
    LinuxAccessControlAndSandboxingV80Engine, LinuxAccessControlAndSandboxingV89Engine,
    LinuxAccessControlAndSandboxingV90Engine, Permission, PledgeManager, PledgePromise,
    RoutingMode, SandboxPolicy, SecurityV80PrProposalManifest, SecurityV89PrProposalManifest,
    SecurityV90PrProposalManifest, SovereignSecurityAndHardeningParityPrGateway,
    SovereignSecurityAndHardeningParityV61Gateway, SovereignSecurityAndHardeningParityV64Gateway,
    SovereignSecurityAndHardeningParityV68Gateway, SovereignSecurityAndHardeningParityV70Gateway,
    SovereignSecurityAndHardeningParityV76Gateway, SovereignSecurityAndHardeningParityV77Gateway,
    SovereignSecurityAndHardeningParityV80Gateway, SovereignSecurityAndHardeningParityV89Gateway,
    SovereignSecurityAndHardeningParityV90Gateway,
};
pub use shell::sovereign_command_interpreter::*;
pub use shell::{
    ContextualCompleter, HistoryExpansionEngine, InitSupervisorsAndTimersPrEngine,
    JobControlManager, ParameterExpansionEngine, PipelineExecutor, PosixAndAdvancedShellsPrEngine,
    ShellCommand, ShellManager as ShellProfileManager, ShellPledgeUnveilGuard, ShellProfile,
    ShellStatistics, ShellSyntaxHighlighter, ShellType,
    ShellsTerminalsSupervisorsPrProposalManifest, SimpleShellSession as ShellRepl,
    SovereignShellsTerminalsSupervisorsParityPrGateway,
    SovereignShellsTerminalsSupervisorsParityV78Gateway,
    SovereignShellsTerminalsSupervisorsParityV83Gateway,
    SovereignShellsTerminalsSupervisorsParityV89Gateway,
    SovereignShellsTerminalsSupervisorsParityV90Gateway,
    SovereignShellsTerminalsSupervisorsV78PrSuite, SovereignShellsTerminalsSupervisorsV83PrSuite,
    SovereignShellsTerminalsSupervisorsV89PrSuite, SovereignShellsTerminalsSupervisorsV90PrSuite,
    TerminalMultiplexersAndEmulatorsPrEngine, ZshPromptFormatter,
};
pub use sigpkg::{
    AdapterError, BuildSystem, ContentAddressedStore, CryptoVerifier, DebAdapter,
    PackageDependencyResolver, PacmanAdapter, RecipeError, RecipeManager, RpmAdapter, SatSolver,
    Transaction, Version, MAX_RECIPE_DEPENDENCIES,
};
pub use userland::coreutils_pr_gateway::*;
pub use userland::init::*;
pub use userland::init::*;
pub use userland::init::*;
pub use userland::init::*;
pub use userland::init::*;
pub use userland::init::*;
pub use userland::shell::{
    Parser as UserlandShellParser, RedirectSpec, RedirectionEngine, Shell as UserlandShell,
    StreamTarget,
};
pub use userland::system_utilities::*;
pub use virtualization::{
    Container, FirecrackerCloudHypervisorV61Engine, FirecrackerCloudHypervisorV63Engine,
    FirecrackerCloudHypervisorV67Engine, FirecrackerCloudHypervisorV68Engine,
    FirecrackerCloudHypervisorV80Engine, FreeBsdJailsZonesV61Engine, FreeBsdJailsZonesV63Engine,
    FreeBsdJailsZonesV67Engine, FreeBsdJailsZonesV68Engine, FreeBsdJailsZonesV80Engine,
    GvisorKataAppleHvV61Engine, GvisorKataAppleHvV63Engine, GvisorKataAppleHvV67Engine,
    GvisorKataAppleHvV68Engine, GvisorKataAppleHvV80Engine, KubernetesK3sRancherV61Engine,
    KubernetesK3sRancherV63Engine, KubernetesK3sRancherV67Engine, KubernetesK3sRancherV68Engine,
    KubernetesK3sRancherV80Engine, KubernetesPod, KvmQemuV61Engine, KvmQemuV63Engine,
    KvmQemuV67Engine, KvmQemuV68Engine, KvmQemuV80Engine, LibvirtDomainV61Engine,
    LibvirtDomainV63Engine, LibvirtDomainV67Engine, LibvirtDomainV68Engine, LibvirtDomainV80Engine,
    LxcLxdNspawnV61Engine, LxcLxdNspawnV63Engine, LxcLxdNspawnV67Engine, LxcLxdNspawnV68Engine,
    LxcLxdNspawnV80Engine, OciDockerPodmanRuncV61Engine, OciDockerPodmanRuncV63Engine,
    OciDockerPodmanRuncV67Engine, OciDockerPodmanRuncV68Engine, OciDockerPodmanRuncV80Engine,
    ResourcePool, SovereignVirtualizationAndContainersParityV61Gateway,
    SovereignVirtualizationAndContainersParityV63Gateway,
    SovereignVirtualizationAndContainersParityV67Gateway,
    SovereignVirtualizationAndContainersParityV68Gateway,
    SovereignVirtualizationAndContainersParityV80Gateway,
    SovereignVirtualizationAndContainersParityV81Gateway,
    SovereignVirtualizationAndContainersParityV88Gateway,
    SovereignVirtualizationAndContainersV80PrGatewayEngine,
    SovereignVirtualizationAndContainersV81PrGatewayEngine, VirtualBoxBhyveVmmV61Engine,
    VirtualBoxBhyveVmmV63Engine, VirtualBoxBhyveVmmV67Engine, VirtualBoxBhyveVmmV68Engine,
    VirtualBoxBhyveVmmV80Engine, VirtualMachine, VirtualizationError, VirtualizationOrchestrator,
    VirtualizationTech, VmState, XenHypervisorV61Engine, XenHypervisorV63Engine,
    XenHypervisorV67Engine, XenHypervisorV68Engine, XenHypervisorV80Engine,
};

pub use thread::{Mutex as ThreadMutex, Thread, ThreadError};

pub use memory::segmentation_paging::{
    AddressBindingMode, AddressType, AslrEntropyConfig, CpuRing, ExecutableAddressBinding,
    RandomizedAddressSpace, SegmentDescriptor, SegmentSelector, SegmentationPagingEngine,
    SpaceProtectionFlags, SystemControlRegisters,
};
pub use process::activity_manager::{
    ActivityManager, ActivityState, AddressSpaceBinding, ProcessActivityRecord, RegisterSnapshot,
};
pub use process::spawn::{
    Process as SpawnProcess, ProcessError, ProcessGroup, ProcessID, ProcessSpawner,
    ProcessState as LibProcessState, ProcessWaiter, SimpleProcess, SimpleProcessGroup,
    SimpleProcessSpawner, SimpleProcessWaiter, CLONE_NEWNET, CLONE_NEWNS, CLONE_NEWPID,
};

pub use community::toolkit::{
    ArticleCategory, CommunityHandbookCatalog, HandbookArticle, PackageRecipe, RecipeSourceFormat,
    ReproduciblePackageRecipeManager, SecurityModelType, SecurityProfileTemplateStore,
    SecurityTemplate,
};

pub use tools::{
    AccessibilityFeature as LibAccessibilityFeature, ClusterNode as LibClusterNode,
    NodeState as LibNodeState, SigmaAccess as LibSigmaAccess, SigmaCluster as LibSigmaCluster,
    SigmaDeploy as LibSigmaDeploy, SigmaIdentity as LibSigmaIdentity,
    SigmaToolError as LibSigmaToolError, SovereignAptDuo, SovereignDpkgEtcher,
    SovereignImageToDataUri, SovereignImeConvertCase, SovereignIsWebsiteDown,
    SovereignKeyboardTester, SovereignTableConverter, SovereignTextFixer, SovereignWordCounter,
    UserIdentity as LibUserIdentity,
};
pub mod iso;
pub mod lang;
pub mod launch_ready;
pub mod launcher;
pub mod legal;
pub mod loader;
pub use loader::sovereign_ld_sigma_linker_pr_engine::*;
pub mod location;
pub mod logging;
pub mod media;
pub mod microphone;
pub mod mm;
pub mod monitoring;
pub mod net;
pub use net::*;
pub mod networking;
pub mod nlp;
pub mod notification;
pub mod onboarding;
pub mod performance;
pub mod pillars;
pub mod plugin;
pub mod power;
pub use power::sovereign_acpi_slit_pr_engine::*;
pub mod print;
pub mod printing;
pub use printing::*;
pub mod privacy;
pub mod provisioning;
pub mod recovery;
pub mod release;
pub mod reminder;
pub mod resource;
pub mod robotics;
pub mod rt;
pub mod scientific;
pub mod secure;
pub mod sensor;
#[path = "sigma-boot/mod.rs"]
pub mod sigma_boot;
pub mod sigma_sandbox;
pub mod sigma_validation;
pub mod signal;
pub use signal::*;
pub mod smartcard;
pub mod support;
pub mod syscall;
pub mod testing;
pub mod theming;
pub mod thermal;
pub mod time;
pub mod timer;
pub mod touchscreen;
pub mod tpm;
pub mod tracing;
pub mod ui;
pub mod update;
pub mod usb;
pub mod userspace;
pub mod vfs;
pub mod virt;
pub mod vm;
pub mod wireless;
pub mod workflow;

pub mod io;

pub use crate::distro::continuous_open_source_os_improvement_pr::*;
pub use crate::distro::repeatable_agent_operating_loop_pr::*;
pub use crate::distro::sigmaos_gap_closing_evidence_gated_roadmap_pr::*;
pub use crate::distro::sovereign_open_source_os_apex_inspirations_v54::*;
pub use crate::distro::sovereign_open_source_os_apex_inspirations_v55::*;
pub use crate::distro::sovereign_open_source_os_apex_inspirations_v70::*;

pub mod screen;
pub mod software_manager;
