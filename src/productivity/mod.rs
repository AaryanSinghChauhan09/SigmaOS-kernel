// SigmaOS Productivity Module
pub mod advanced_app_absorber;
pub mod calendar;
pub mod clipboard_manager;
pub mod document_engine;
pub mod editor;
pub mod email;
pub mod enterprise_productivity_suite;
pub mod finance;
pub mod flint_chart;
pub mod gamification;
pub mod itsfoss_apps_synthesis;
pub mod linux_bsd_tools;
pub mod media;
pub mod mind_map;
pub mod mint_competitor;
pub mod notes;
pub mod pdf;
pub mod reminders_advanced;
pub mod screen_recorder;
pub mod screenshot;
pub mod sigma_office;
pub mod sigmadev;
pub mod sovereign_apps;
pub mod sovereign_office_suite_innovations_v5;
pub mod sovereign_office_suite_innovations_v6;
pub mod sovereign_office_suite_innovations_v7;
pub mod sovereign_office_suite_innovations_v8;
pub mod sovereign_office_suite_innovations_v9;
pub mod subtitle_editor;
pub mod system_settings;
pub mod tasks;
pub mod terminal;
pub mod tmux;
pub mod utility_suite;

pub use enterprise_productivity_suite::*;
pub use sovereign_office_suite_innovations_v5::*;
pub use sovereign_office_suite_innovations_v6::*;
pub use sovereign_office_suite_innovations_v7::*;
pub use sovereign_office_suite_innovations_v8::*;
pub use sovereign_office_suite_innovations_v9::*;

pub use itsfoss_apps_synthesis::{
    IptvChannelNode, ItsFossBulkyBatchRenamerEngine, ItsFossHypnotixIptvEngine,
    ItsFossStickyNotesEngine, ItsFossWarpinatorLanSharingEngine, RenameRuleResult,
    SovereignItsFossAppsSuite, StickyNoteEntry, WarpinatorLanPeer,
};

pub use gamification::{
    Achievement, AchievementType, GamifiedProductivity, Goal, PomodoroState, PomodoroTimer,
    ProductivityScore,
};
pub use media::{AudioChannel, SigmaMediaEngine, GLOBAL_MEDIA_ENGINE};
pub use reminders_advanced::{
    EnhancedRemindersEngine, RecurrencePattern, ReminderItem, ReminderPriority,
};
pub use sovereign_apps::{
    ProductivityTask, SigmaOfficeDocument, SigmaTasksBoard, SigmaVaultContainer, TaskPriority,
    TextNode,
};
pub use tmux::{
    LayoutPreset, SplitDirection, TmuxPane, TmuxSession, TmuxSessionManager, TmuxWindow,
};

pub use mind_map::{
    IndentedTextMindMapParserEngine, MindMapCreator, MindMapLayout, MindMapNode, NodeShape,
    NodeStyle, RelationshipConnection,
};

pub use sigma_office::{
    AgentSkillMatch, ArrayFormulaSpillResult, BatchSerialItem, BinLocationSpec, BlendJoinKind,
    BlendedModelConfig, BlendedModelResult, CalculationDagResult, CallLogEntry, CellValue,
    ChurnRiskLevel, CitationItem, CitationStyle, CoTermRule, CoauthorOpKind, CoauthorOperation,
    CommunicationChannel, CommunicationChannelKind, ComplianceRuleFlag, ConditionalFormatType,
    ConflictResolutionResult, CpqProductBundleItem, CrdtOperation, CustomConditionalFormatRule,
    CustomerMetrics, DataStoryStep, DataverseEntityMetadata, DaxMeasureResult, DbColumnType, DbRow,
    DbTable, DbTableColumn, DealEscalationLevel, DeferredRevenueResult,
    DeferredRevenueScheduleEntry, DependencyNode, DiagramConnector, DiagramNode, DiagramNodeType,
    DigitalSignatureStamp, DocumentBranch, DocumentDiffChunk, DocumentNode, DocumentTocEntry,
    DocumentType, DripStep, DtpPageLayout, DynamicArraySpillResult, EinsteinLeadScoreResult,
    EnterpriseDeal, EnterpriseInvoice, EquipmentMaintenanceSchedule, EvaluatedCellFormatting,
    ExecutiveKpiItem, ExpenseApprovalStatus, ExpenseClaimItem, FieldServiceJob, FormQuestion,
    FormResponse, FxAccountBalance, FxRevaluationResult, HeaderFooterSection, HelpdeskTicket,
    IncomingChannelTicket, InlineDocComment, IntercompanyConsolidationResult, IntercompanyTransfer,
    InventoryItem, InventoryMovementResult, IvrCallFlowResult, JournalEntryLine,
    KanbanAutomationResult, KanbanTaskItem, KbArticleMetadata, KdsOrderTicket, KdsTicketStatus,
    KnowledgeArticle, KnowledgeGraphEdge, KnowledgeGraphNode, KnowledgeGraphNodeType,
    KpiMetricStatus, LambdaFormulaScope, LambdaParamBinding, LeadAssignmentRule, LeadBehaviorEvent,
    LeadScoreRecord, LeadScoringInput, LiveCoAuthoringManager, LookerChartWidget,
    LookerFilterControl, LookerGaugeWidget, LookerMetricCard, LoopComponent, MacroExecutor,
    MaintenanceReliabilityResult, ModelScenarioSpec, MultiEntityJournalTransaction,
    ODataFilterSpec, OdfDocumentKind, OeeCalculationResult, OmnichannelMessage, OmnichannelSlaRule,
    OmnichannelTicketRoutingResult, ParagraphStyle, PipelineHealthScore, PivotAggregateFunc,
    PivotSummaryResult, PosOrderItem, PowerBiCalculatedTableResult, PresentationProcessor,
    PresenterSlideCue, PublishStatus, PutawayStrategyRule, QuestionType, QuickNoteItem,
    RenderedPageHeaderFooter, RenewalQuote, ResourceAllocation, RevisionType,
    ScenarioComparisonResult, ScriptExecutionRecord, ScriptTriggerEvent, SectionHeaderFooterConfig,
    SensitivityDataPoint, SharedDriveFileLock, SharedDriveMember, SharedDriveRole,
    SheetDataValidationRule, SigmaFormulaParserEngine, SigmaOdfPackageEngine, SigmaOffice,
    SigmaSlideDetails, SigmaSpellCheckerEngine, SigmaStyleThemeEngine, SigmaTrackChangesEngine,
    SlaStatus, SlaViolationAlert, SmartCanvasChip, SmartCanvasChipKind, SmartChipKind,
    SmartChipMetadata, SourceTableColumnSpec, SovereignAcademicCitationEngine,
    SovereignAiDocumentSummarizerEngine, SovereignAppsScriptTriggerEngine,
    SovereignBitrix24CrmVoiceIvrCallFlowEngine, SovereignBitrix24OmnichannelRoutingEngine,
    SovereignBitrix24OmnichannelSlaEscalationRouterEngine,
    SovereignBitrix24OmnichannelTaskKanbanAutomationEngine,
    SovereignBitrix24OmnichannelTelephonyCrmEngine,
    SovereignBitrix24OmnichannelVoiceSentimentMetricsEngine,
    SovereignChurnPredictionRetentionEngine, SovereignCollaborativeWhiteboardEngine,
    SovereignCpqEngine, SovereignCrmLeadScoringEngine, SovereignCrmPipeline,
    SovereignDataStorytellingEngine, SovereignDigitalContractSignatureEngine,
    SovereignDynamicArrayFormulaSpillEngine, SovereignEmployeeOrgChartEngine,
    SovereignEnterpriseChatSpaceEngine, SovereignEnterpriseIntranetPortalEngine,
    SovereignEnterpriseKnowledgeGraphEngine, SovereignEnterpriseResourceAllocationEngine,
    SovereignEquipmentMaintenanceEngine, SovereignExecutiveKpiScorecardEngine,
    SovereignExpenseClaimApprovalEngine, SovereignFinancialValuationEngine,
    SovereignFleetFieldServiceEngine, SovereignFormsSurveyEngine, SovereignGoalSeekSolverEngine,
    SovereignGoogleDocsPaginatedHeaderFooterEngine, SovereignGoogleDocsPaginatedOutlineEngine,
    SovereignGoogleDocsSmartChipMetadataEngine,
    SovereignGoogleDocsWatermarkAndHeaderFooterLayoutEngine,
    SovereignGoogleLookerStudioBlendedDataModelEngine,
    SovereignGoogleSheetsCustomArrayFormulaEngine,
    SovereignGoogleSheetsCustomConditionalFormattingRuleEngine,
    SovereignGoogleSheetsCustomLambdaFormulaEngine,
    SovereignGoogleSheetsDataValidationListFormulaEngine,
    SovereignGoogleSheetsFormulaDependencyTreeEngine,
    SovereignGoogleSlidesPresenterTimingAndTimelineEngine, SovereignGoogleSmartCanvasChipEngine,
    SovereignGoogleWorkspaceGeminiSmartSummaryEngine, SovereignHelpdeskSlaEngine,
    SovereignIntegrationWorkflowEngine, SovereignInventoryWarehouseEngine,
    SovereignLandingPageCmsEngine, SovereignLookerAdvancedVisualizationEngine,
    SovereignLoopPortableComponentEngine, SovereignLowCodeBusinessProcessEngine,
    SovereignLowCodeDatabaseEngine, SovereignMacroAutomationSandbox,
    SovereignManufacturingMrpEngine, SovereignMarketingCampaignEngine,
    SovereignMicrosoft365CoauthoringConflictResolverEngine,
    SovereignMicrosoft365CoauthoringOperationalTransformEngine,
    SovereignMicrosoftExcelSolverScenarioManagerEngine,
    SovereignMicrosoftExcelWhatIfDataSensitivityEngine,
    SovereignMicrosoftPowerAppsDataverseConnectorEngine,
    SovereignMicrosoftPowerBiCalculatedTableEngine, SovereignMicrosoftPowerBiDaxEngine,
    SovereignMicrosoftWordDocumentComparingDeltaEngine,
    SovereignOdooInventoryBatchSerialTrackingEngine,
    SovereignOdooInventoryMultiLocationPutawayEngine, SovereignOdooInventorySupplyChainMrpEngine,
    SovereignOdooMrpWorkCenterOeeEfficiencyEngine, SovereignOdooMrpWorkCenterOeeEngine,
    SovereignOdooPreventiveMaintenanceScheduleEngine, SovereignOmnichannelCommunicationGateway,
    SovereignOmnichannelLiveChatEngine, SovereignPbxCallCenterEngine,
    SovereignPivotTableSummaryEngine, SovereignPosKitchenDisplayEngine,
    SovereignPublisherDtpEngine, SovereignQuickNotesEngine, SovereignQuoteToCashEngine,
    SovereignSalesforceCpqSubscriptionRenewalDiscountEngine,
    SovereignSalesforceCpqUsageBasedBillingEngine,
    SovereignSalesforceEinsteinAnalyticsPipelineEngine,
    SovereignSalesforceEinsteinLeadScoringEngine, SovereignSalesforceEinsteinPipelineScoringEngine,
    SovereignSalesforceRevenueCloudSubscriptionScheduleEngine,
    SovereignServiceCloudKnowledgeEngine, SovereignSharedDrivePermissionEngine,
    SovereignSmartCanvasEngine, SovereignSmartDocumentTemplateEngine,
    SovereignTaxGstAccountingEngine, SovereignVidsPresentationEngine,
    SovereignVisioDiagrammingEngine, SovereignWebConferencingEngine, SovereignWebPublisherEngine,
    SovereignWorkgroupActivityStreamEngine, SovereignWorkgroupGanttEngine,
    SovereignWorkspaceAddonExtensionEngine, SovereignZohoBooksDeferredRevenueEngine,
    SovereignZohoBooksMultiCurrencyFxRevaluationEngine,
    SovereignZohoBooksMultiEntityIntercompanyEngine, SovereignZohoDeskEscalationSlaEngine,
    SovereignZohoDeskMultiChannelKnowledgeBaseEngine, SpreadsheetProcessor, SubscriptionContract,
    SubscriptionSchedulePeriod, SuggestionEdit, TextProcessor, TicketPriority, TicketStatus,
    TimelineCueState, TocLevelFormat, TypographyRenderer, UsageBillingResult, UsageConsumptionTier,
    ValidationRuleKind, VersionHistoryManager, VidScene, VoiceSentimentMetricResult, WatermarkSpec,
    WebLayoutBlock, WhatIfSensitivityResult, WhiteboardElement, WhiteboardElementType,
    WorkCenterOeeCalculationResult, WorkCenterOeeMetrics, WorkflowAction, WorkflowRule,
    WorkflowTrigger, WorkgroupChannelMessage, WorkgroupTask, WorkspaceSmartSummary,
};

// ─── Extended Modules ──────────────────────────────────────
pub mod libreoffice_parity;
pub use libreoffice_parity::*;
pub mod openoffice_parity;
pub use openoffice_parity::*;

pub mod sovereign_office_suites_engine;
pub use sovereign_office_suites_engine::*;

pub mod office_suites;
pub use office_suites::*;
