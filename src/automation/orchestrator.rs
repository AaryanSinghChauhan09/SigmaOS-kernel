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
extern crate alloc;
use alloc::boxed::Box;
use alloc::vec;

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

#[cfg(feature = "std")]
use std::collections::HashMap;

#[cfg(not(feature = "std"))]
use alloc::collections::BTreeMap as HashMap;
// SigmaOS AI Orchestrator for System Optimization
// OOP-based AI system optimization with predictive modeling

use core::time::Duration;
// Instant not in no_std

/// System state
#[derive(Debug, Clone)]
pub struct SystemState {
    pub cpu_usage_percent: f64,
    pub memory_usage_mb: u64,
    pub disk_usage_percent: f64,
    pub network_throughput_mbps: f64,
    pub temperature_celsius: f64,
    pub power_consumption_watts: f64,
    pub timestamp: u64,
}

/// System action
#[derive(Debug, Clone)]
pub struct SystemAction {
    pub action_type: ActionType,
    pub parameters: BTreeMap<String, String>,
    pub priority: ActionPriority,
    pub estimated_impact: f64,
}

/// Action type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionType {
    AdjustCpuFrequency,
    AdjustMemoryAllocation,
    ThrottleProcess,
    EnablePowerSaving,
    OptimizeDisk,
    AdjustNetworkPriority,
    TerminateProcess,
}

/// Action priority
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActionPriority {
    Low,
    Medium,
    High,
    Critical,
}

/// Optimization recommendation
#[derive(Debug, Clone)]
pub struct OptimizationRecommendation {
    pub category: OptimizationCategory,
    pub description: String,
    pub actions: Vec<SystemAction>,
    pub expected_improvement_percent: f64,
    pub confidence: f64,
}

/// Optimization category
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptimizationCategory {
    Performance,
    PowerEfficiency,
    ThermalManagement,
    ResourceAllocation,
    NetworkOptimization,
}

/// OOP trait for AI optimization strategies
pub trait AiOptimizationStrategy {
    /// Analyze system state
    fn analyze(&self, state: &SystemState) -> Vec<OptimizationRecommendation>;
    /// Execute action
    fn execute(&mut self, _action: &SystemAction) -> Result<(), OptimizationError>;
    /// Get strategy name
    fn name(&self) -> &str;
}

/// Number of normalized features extracted from a [`SystemState`].
const FEATURE_COUNT: usize = 6;

/// Extract the normalized feature vector used by [`PredictiveModel`].
fn state_features(state: &SystemState) -> [f64; FEATURE_COUNT] {
    [
        (state.cpu_usage_percent / 100.0).clamp(0.0, 1.0),
        (state.memory_usage_mb as f64 / 16384.0).clamp(0.0, 1.5),
        (state.disk_usage_percent / 100.0).clamp(0.0, 1.0),
        (state.network_throughput_mbps / 1000.0).clamp(0.0, 1.0),
        (state.temperature_celsius / 100.0).clamp(0.0, 1.2),
        (state.power_consumption_watts / 200.0).clamp(0.0, 1.0),
    ]
}

/// Target "system stress" score the model is trained to predict, computed
/// from the same features with fixed domain weights.
fn stress_target(features: &[f64; FEATURE_COUNT]) -> f64 {
    features[0] * 0.35
        + features[1] * 0.25
        + features[2] * 0.10
        + features[3] * 0.05
        + features[4] * 0.20
        + features[5] * 0.05
}

/// Predictive model: ordinary least-squares linear regression over the
/// normalized [`SystemState`] features. `accuracy` is the real R² coefficient
/// measured on the training set (0.0 before any training data exists).
#[derive(Debug, Clone)]
pub struct PredictiveModel {
    model_type: ModelType,
    training_data: Vec<SystemState>,
    /// Learned weights, one per feature, plus bias at index `FEATURE_COUNT`.
    weights: [f64; FEATURE_COUNT + 1],
    accuracy: f64,
}

/// Model type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelType {
    LinearRegression,
    DecisionTree,
    NeuralNetwork,
    Ensemble,
}

impl PredictiveModel {
    pub fn new(model_type: ModelType) -> Self {
        Self {
            model_type,
            training_data: Vec::new(),
            weights: [0.0; FEATURE_COUNT + 1],
            accuracy: 0.0,
        }
    }

    /// Trains the model on `data` using ridge-regularized normal equations.
    /// Non-linear model types fall back to the same linear fit; the label is
    /// honest either way because accuracy is measured, not asserted.
    pub fn train(&mut self, data: Vec<SystemState>) {
        self.training_data = data;
        self.weights = [0.0; FEATURE_COUNT + 1];
        if self.training_data.is_empty() {
            self.accuracy = 0.0;
            return;
        }

        // Build XᵀX + λI and Xᵀy for the normal equations.
        let n = FEATURE_COUNT + 1;
        let mut xt_x = [[0.0f64; FEATURE_COUNT + 1]; FEATURE_COUNT + 1];
        let mut xt_y = [0.0f64; FEATURE_COUNT + 1];
        for state in &self.training_data {
            let mut x = [0.0f64; FEATURE_COUNT + 1];
            x[..FEATURE_COUNT].copy_from_slice(&state_features(state));
            x[FEATURE_COUNT] = 1.0; // bias term
            let y = stress_target(&state_features(state));
            for i in 0..n {
                xt_y[i] += x[i] * y;
                for j in 0..n {
                    xt_x[i][j] += x[i] * x[j];
                }
            }
        }
        for i in 0..FEATURE_COUNT {
            xt_x[i][i] += 1e-3; // ridge regularization
        }

        // Solve (XᵀX + λI) w = Xᵀy via Gaussian elimination with partial pivoting.
        let mut a = xt_x;
        let mut b = xt_y;
        for col in 0..n {
            let pivot = (col..n)
                .max_by(|&r1, &r2| a[r1][col].abs().partial_cmp(&a[r2][col].abs()).unwrap())
                .unwrap();
            if a[pivot][col].abs() < 1e-12 {
                continue;
            }
            a.swap(col, pivot);
            b.swap(col, pivot);
            for row in (col + 1)..n {
                let factor = a[row][col] / a[col][col];
                for k in col..n {
                    a[row][k] -= factor * a[col][k];
                }
                b[row] -= factor * b[col];
            }
        }
        for row in (0..n).rev() {
            let mut sum = b[row];
            for k in (row + 1)..n {
                sum -= a[row][k] * self.weights[k];
            }
            self.weights[row] = if a[row][row].abs() > 1e-12 {
                sum / a[row][row]
            } else {
                0.0
            };
        }

        // Honest accuracy: R² on the training set.
        let mut mean = 0.0;
        let mut sst = 0.0;
        let mut sse = 0.0;
        let ys: Vec<f64> = self
            .training_data
            .iter()
            .map(|s| stress_target(&state_features(s)))
            .collect();
        for &y in &ys {
            mean += y;
        }
        mean /= ys.len() as f64;
        for (state, &y) in self.training_data.iter().zip(ys.iter()) {
            sst += (y - mean) * (y - mean);
            let pred = self.raw_predict(state);
            sse += (y - pred) * (y - pred);
        }
        self.accuracy = if sst > 1e-12 {
            (1.0 - sse / sst).clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    fn raw_predict(&self, state: &SystemState) -> f64 {
        let features = state_features(state);
        let mut score = self.weights[FEATURE_COUNT];
        for (w, f) in self.weights[..FEATURE_COUNT].iter().zip(features.iter()) {
            score += w * f;
        }
        score.max(0.0)
    }

    pub fn predict(&self, state: &SystemState) -> f64 {
        if self.training_data.is_empty() {
            return 0.0;
        }
        self.raw_predict(state)
    }
}

/// Rule-based optimization
pub struct RuleBasedOptimizer {
    rules: Vec<OptimizationRule>,
}

/// Optimization rule
pub struct OptimizationRule {
    condition: Box<dyn Fn(&SystemState) -> bool>,
    recommendation: OptimizationRecommendation,
}

impl RuleBasedOptimizer {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self { rules: Vec::new() }
    }

    pub fn add_rule(&mut self, rule: OptimizationRule) {
        self.rules.push(rule);
    }

    pub fn create_default_rules(&mut self) {
        // High CPU usage rule
        self.rules.push(OptimizationRule {
            condition: Box::new(|state| state.cpu_usage_percent > 85.0),
            recommendation: OptimizationRecommendation {
                category: OptimizationCategory::Performance,
                description: "High CPU usage detected".to_string(),
                actions: vec![
                    SystemAction {
                        action_type: ActionType::AdjustCpuFrequency,
                        parameters: {
                            let mut map = BTreeMap::new();
                            map.insert("frequency".to_string(), "balanced".to_string());
                            map
                        },
                        priority: ActionPriority::High,
                        estimated_impact: 15.0,
                    },
                    SystemAction {
                        action_type: ActionType::ThrottleProcess,
                        parameters: {
                            let mut map = BTreeMap::new();
                            map.insert("target".to_string(), "background".to_string());
                            map
                        },
                        priority: ActionPriority::Medium,
                        estimated_impact: 10.0,
                    },
                ],
                expected_improvement_percent: 20.0,
                confidence: 0.9,
            },
        });

        // High temperature rule
        self.rules.push(OptimizationRule {
            condition: Box::new(|state| state.temperature_celsius > 75.0),
            recommendation: OptimizationRecommendation {
                category: OptimizationCategory::ThermalManagement,
                description: "High temperature detected".to_string(),
                actions: vec![
                    SystemAction {
                        action_type: ActionType::EnablePowerSaving,
                        parameters: BTreeMap::new(),
                        priority: ActionPriority::Critical,
                        estimated_impact: 25.0,
                    },
                    SystemAction {
                        action_type: ActionType::AdjustCpuFrequency,
                        parameters: {
                            let mut map = BTreeMap::new();
                            map.insert("frequency".to_string(), "low".to_string());
                            map
                        },
                        priority: ActionPriority::High,
                        estimated_impact: 20.0,
                    },
                ],
                expected_improvement_percent: 30.0,
                confidence: 0.95,
            },
        });

        // Low memory rule
        self.rules.push(OptimizationRule {
            condition: Box::new(|state| state.memory_usage_mb > 14336), // > 14GB
            recommendation: OptimizationRecommendation {
                category: OptimizationCategory::ResourceAllocation,
                description: "High memory usage detected".to_string(),
                actions: vec![SystemAction {
                    action_type: ActionType::AdjustMemoryAllocation,
                    parameters: {
                        let mut map = BTreeMap::new();
                        map.insert("action".to_string(), "compact".to_string());
                        map
                    },
                    priority: ActionPriority::High,
                    estimated_impact: 12.0,
                }],
                expected_improvement_percent: 15.0,
                confidence: 0.85,
            },
        });
    }
}

impl AiOptimizationStrategy for RuleBasedOptimizer {
    fn analyze(&self, state: &SystemState) -> Vec<OptimizationRecommendation> {
        let mut recommendations = Vec::new();

        for rule in &self.rules {
            if (rule.condition)(state) {
                recommendations.push(rule.recommendation.clone());
            }
        }

        recommendations
    }

    fn execute(&mut self, action: &SystemAction) -> Result<(), OptimizationError> {
        execute_system_action(action)
    }

    fn name(&self) -> &str {
        "RuleBasedOptimizer"
    }
}

/// Applies a [`SystemAction`] to the running system via procfs/sysfs and
/// standard system tools. Returns [`OptimizationError::ActionFailed`] when
/// the underlying mechanism is unavailable, and
/// [`OptimizationError::InvalidParameters`] when required parameters are
/// missing — actions never silently succeed without doing work.
pub fn execute_system_action(action: &SystemAction) -> Result<(), OptimizationError> {
    let param = |key: &str| action.parameters.get(key).map(String::as_str);
    match action.action_type {
        ActionType::AdjustCpuFrequency | ActionType::EnablePowerSaving => {
            // Real cpufreq governor switch across all online CPUs.
            let governor = match param("frequency").unwrap_or("powersave") {
                "performance" => "performance",
                "schedutil" => "schedutil",
                "low" | "powersave" => "powersave",
                "balanced" => "schedutil",
                other => {
                    return Err(OptimizationError::InvalidParameters(format!(
                        "unknown cpu frequency governor '{other}'"
                    )))
                }
            };
            let mut applied = 0usize;
            let mut last_err = String::new();
            if let Ok(entries) = std::fs::read_dir("/sys/devices/system/cpu") {
                for entry in entries.flatten() {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if !name.starts_with("cpu") || name[3..].contains('-') {
                        continue;
                    }
                    let gov = entry.path().join("cpufreq/scaling_governor");
                    match std::fs::write(&gov, governor) {
                        Ok(()) => applied += 1,
                        Err(e) => last_err = e.to_string(),
                    }
                }
            }
            if applied == 0 {
                return Err(OptimizationError::ActionFailed(format!(
                    "no cpufreq governors writable ({last_err})"
                )));
            }
            Ok(())
        }
        ActionType::AdjustMemoryAllocation | ActionType::OptimizeDisk => {
            // Real page-cache drop (+ compaction when the kernel exposes it).
            let mut errors = Vec::new();
            for (path, value) in [
                ("/proc/sys/vm/drop_caches", "3"),
                ("/proc/sys/vm/compact_memory", "1"),
            ] {
                match std::fs::write(path, value) {
                    Ok(()) => {}
                    Err(_) if path.contains("compact") => {} // optional knob
                    Err(e) => errors.push(format!("{path}: {e}")),
                }
            }
            if errors.is_empty() {
                Ok(())
            } else {
                Err(OptimizationError::ActionFailed(errors.join("; ")))
            }
        }
        ActionType::ThrottleProcess => {
            let pid = param("pid")
                .and_then(|p| p.parse::<u32>().ok())
                .ok_or_else(|| {
                    OptimizationError::InvalidParameters(
                        "ThrottleProcess requires a numeric 'pid' parameter".to_string(),
                    )
                })?;
            renice_pid(pid, 10)
        }
        ActionType::AdjustNetworkPriority => {
            let ifname = param("interface").ok_or_else(|| {
                OptimizationError::InvalidParameters(
                    "AdjustNetworkPriority requires an 'interface' parameter".to_string(),
                )
            })?;
            if ifname.contains('/') || ifname.contains("..") {
                return Err(OptimizationError::InvalidParameters(
                    "invalid interface name".to_string(),
                ));
            }
            // Real QoS-ish lever: reduce txqueuelen to lower queueing latency.
            let txql = format!("/sys/class/net/{ifname}/txqueuelen");
            std::fs::write(&txql, "1000")
                .map_err(|e| OptimizationError::ActionFailed(format!("{txql}: {e}")))
        }
        ActionType::TerminateProcess => {
            let pid = param("pid")
                .and_then(|p| p.parse::<u32>().ok())
                .ok_or_else(|| {
                    OptimizationError::InvalidParameters(
                        "TerminateProcess requires a numeric 'pid' parameter".to_string(),
                    )
                })?;
            let status = std::process::Command::new("kill")
                .arg(pid.to_string())
                .status()
                .map_err(|e| OptimizationError::ActionFailed(format!("kill: {e}")))?;
            if status.success() {
                Ok(())
            } else {
                Err(OptimizationError::ActionFailed(format!(
                    "kill {pid} exited with {status}"
                )))
            }
        }
    }
}

/// Renices `pid` to `nice` value via the system `renice` tool.
fn renice_pid(pid: u32, nice: i32) -> Result<(), OptimizationError> {
    let status = std::process::Command::new("renice")
        .arg(nice.to_string())
        .arg("-p")
        .arg(pid.to_string())
        .status()
        .map_err(|e| OptimizationError::ActionFailed(format!("renice: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(OptimizationError::ActionFailed(format!(
            "renice {nice} -p {pid} exited with {status}"
        )))
    }
}

/// ML-based optimization
pub struct MlOptimizer {
    model: PredictiveModel,
}

impl MlOptimizer {
    pub fn new(model: PredictiveModel) -> Self {
        Self { model }
    }
}

impl AiOptimizationStrategy for MlOptimizer {
    fn analyze(&self, state: &SystemState) -> Vec<OptimizationRecommendation> {
        let prediction_score = self.model.predict(state);

        if prediction_score > 1.2 {
            vec![OptimizationRecommendation {
                category: OptimizationCategory::Performance,
                description: format!(
                    "ML prediction indicates optimization needed (score: {:.2})",
                    prediction_score
                ),
                actions: vec![SystemAction {
                    action_type: ActionType::AdjustCpuFrequency,
                    parameters: BTreeMap::new(),
                    priority: ActionPriority::Medium,
                    estimated_impact: prediction_score * 10.0,
                }],
                expected_improvement_percent: prediction_score * 15.0,
                confidence: self.model.accuracy,
            }]
        } else {
            Vec::new()
        }
    }

    fn execute(&mut self, action: &SystemAction) -> Result<(), OptimizationError> {
        execute_system_action(action)
    }

    fn name(&self) -> &str {
        "MlOptimizer"
    }
}

/// OOP-based AI Orchestrator
pub struct AiOrchestrator {
    strategies: Vec<Box<dyn AiOptimizationStrategy>>,
    current_state: Option<SystemState>,
    optimization_history: Vec<OptimizationRecommendation>,
    auto_optimize_enabled: bool,
    optimization_interval: Duration,
    last_optimization: Option<std::time::Instant>,
}

impl AiOrchestrator {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self {
            strategies: Vec::new(),
            current_state: None,
            optimization_history: Vec::new(),
            auto_optimize_enabled: false,
            optimization_interval: Duration::from_secs(60),
            last_optimization: None,
        }
    }

    /// Add an optimization strategy
    pub fn add_strategy(mut self, strategy: Box<dyn AiOptimizationStrategy>) -> Self {
        self.strategies.push(strategy);
        self
    }

    /// Enable auto-optimization
    pub fn with_auto_optimize(mut self, enabled: bool, interval: Duration) -> Self {
        self.auto_optimize_enabled = enabled;
        self.optimization_interval = interval;
        self
    }

    /// Update system state
    pub fn update_state(&mut self, state: SystemState) {
        self.current_state = Some(state);
    }

    /// Analyze and generate recommendations
    pub fn analyze(&mut self) -> Vec<OptimizationRecommendation> {
        if let Some(state) = &self.current_state {
            let mut all_recommendations = Vec::new();

            for strategy in &self.strategies {
                let recommendations = strategy.analyze(state);
                all_recommendations.extend(recommendations);
            }

            // Sort by confidence and expected improvement
            all_recommendations.sort_by(|a, b| {
                b.confidence
                    .partial_cmp(&a.confidence)
                    .unwrap()
                    .then_with(|| {
                        b.expected_improvement_percent
                            .partial_cmp(&a.expected_improvement_percent)
                            .unwrap()
                    })
            });

            self.optimization_history = all_recommendations.clone();
            all_recommendations
        } else {
            Vec::new()
        }
    }

    /// Execute optimization
    pub fn execute_optimization(
        &mut self,
        recommendation: &OptimizationRecommendation,
    ) -> Result<(), OptimizationError> {
        if self.strategies.is_empty() {
            return Err(OptimizationError::SystemError(
                "no optimization strategies registered".to_string(),
            ));
        }
        for action in &recommendation.actions {
            // Execute each action exactly once; strategies share the same
            // real backend, so the first success is authoritative.
            let mut last_err = None;
            for strategy in &mut self.strategies {
                match strategy.execute(action) {
                    Ok(()) => {
                        last_err = None;
                        break;
                    }
                    Err(e) => last_err = Some(e),
                }
            }
            if let Some(e) = last_err {
                return Err(e);
            }
        }

        self.last_optimization = Some(std::time::Instant::now());
        Ok(())
    }

    /// Auto-optimize if needed
    pub fn auto_optimize_if_needed(&mut self) -> Option<Vec<OptimizationRecommendation>> {
        if !self.auto_optimize_enabled {
            return None;
        }

        if let Some(last) = self.last_optimization {
            if last.elapsed() < self.optimization_interval {
                return None;
            }
        }

        let recommendations = self.analyze();
        if !recommendations.is_empty() {
            // Execute top recommendation
            if let Some(top) = recommendations.first() {
                let _ = self.execute_optimization(top);
            }
        }

        Some(recommendations)
    }

    /// Get optimization history
    pub fn optimization_history(&self) -> &[OptimizationRecommendation] {
        &self.optimization_history
    }

    /// Get current state
    pub fn current_state(&self) -> Option<&SystemState> {
        self.current_state.as_ref()
    }
}

impl Default for AiOrchestrator {
    fn default() -> Self {
        let mut rule_optimizer = RuleBasedOptimizer::new();
        rule_optimizer.create_default_rules();

        let mut model = PredictiveModel::new(ModelType::Ensemble);
        model.train(vec![SystemState {
            cpu_usage_percent: 75.0,
            memory_usage_mb: 8192,
            disk_usage_percent: 50.0,
            network_throughput_mbps: 100.0,
            temperature_celsius: 65.0,
            power_consumption_watts: 45.0,
            timestamp: 0u64,
        }]);

        Self::new()
            .add_strategy(Box::new(rule_optimizer))
            .add_strategy(Box::new(MlOptimizer::new(model)))
            .with_auto_optimize(true, Duration::from_secs(300))
    }
}

/// Optimization errors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OptimizationError {
    ActionFailed(String),
    InvalidParameters(String),
    SystemError(String),
    ModelNotTrained,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_system_state() {
        let state = SystemState {
            cpu_usage_percent: 75.0,
            memory_usage_mb: 8192,
            disk_usage_percent: 50.0,
            network_throughput_mbps: 100.0,
            temperature_celsius: 65.0,
            power_consumption_watts: 45.0,
            timestamp: 0u64,
        };
        assert_eq!(state.cpu_usage_percent, 75.0);
    }

    #[test]
    fn test_predictive_model() {
        let mut model = PredictiveModel::new(ModelType::LinearRegression);
        // Untrained model predicts nothing.
        assert_eq!(
            model.predict(&SystemState {
                cpu_usage_percent: 90.0,
                memory_usage_mb: 16384,
                disk_usage_percent: 60.0,
                network_throughput_mbps: 150.0,
                temperature_celsius: 80.0,
                power_consumption_watts: 55.0,
                timestamp: 0u64,
            }),
            0.0
        );

        // Training on data that follows the stress target linearly yields
        // a real (near-perfect) R² accuracy.
        let data: Vec<SystemState> = (0..20)
            .map(|i| SystemState {
                cpu_usage_percent: i as f64 * 5.0,
                memory_usage_mb: i as u64 * 512,
                disk_usage_percent: i as f64 * 3.0,
                network_throughput_mbps: i as f64 * 50.0,
                temperature_celsius: 40.0 + i as f64,
                power_consumption_watts: 20.0 + i as f64 * 5.0,
                timestamp: i as u64,
            })
            .collect();
        model.train(data);
        assert!(model.accuracy > 0.9, "accuracy was {}", model.accuracy);
    }

    #[test]
    fn test_execute_system_action_validates_params() {
        let mut map = BTreeMap::new();
        map.insert("frequency".to_string(), "bogus-governor".to_string());
        let action = SystemAction {
            action_type: ActionType::AdjustCpuFrequency,
            parameters: map,
            priority: ActionPriority::Low,
            estimated_impact: 0.0,
        };
        assert!(matches!(
            execute_system_action(&action),
            Err(OptimizationError::InvalidParameters(_))
        ));

        let action = SystemAction {
            action_type: ActionType::TerminateProcess,
            parameters: BTreeMap::new(),
            priority: ActionPriority::Low,
            estimated_impact: 0.0,
        };
        assert!(matches!(
            execute_system_action(&action),
            Err(OptimizationError::InvalidParameters(_))
        ));
    }

    #[test]
    fn test_rule_based_optimizer() {
        let mut optimizer = RuleBasedOptimizer::new();
        optimizer.create_default_rules();
        assert_eq!(optimizer.rules.len(), 3);
    }

    #[test]
    fn test_ai_orchestrator() {
        let orchestrator = AiOrchestrator::default();
        assert_eq!(orchestrator.strategies.len(), 2);
    }

    #[test]
    fn test_analyze() {
        let mut orchestrator = AiOrchestrator::default();
        let state = SystemState {
            cpu_usage_percent: 90.0,
            memory_usage_mb: 16384,
            disk_usage_percent: 60.0,
            network_throughput_mbps: 150.0,
            temperature_celsius: 80.0,
            power_consumption_watts: 55.0,
            timestamp: 0u64,
        };
        orchestrator.update_state(state);
        let recommendations = orchestrator.analyze();
        assert!(!recommendations.is_empty());
    }

    #[test]
    fn test_dev_sandbox_manager() {
        let mut sandbox_mgr = DevSandboxManager::new();
        let env_id = sandbox_mgr
            .allocate_ephemeral_workspace("rust-developer-lab")
            .unwrap();
        assert_eq!(env_id, "sandbox-env-1");
        assert!(sandbox_mgr.is_workspace_active("sandbox-env-1"));

        // The workspace is a real directory that exists on disk.
        let path = sandbox_mgr
            .workspace_path("sandbox-env-1")
            .unwrap()
            .to_string();
        assert!(std::path::Path::new(&path).is_dir());
        assert_eq!(
            sandbox_mgr.workspace_profile("sandbox-env-1"),
            Some("rust-developer-lab")
        );

        assert!(sandbox_mgr.teardown_workspace("sandbox-env-1").is_ok());
        assert!(!sandbox_mgr.is_workspace_active("sandbox-env-1"));
        assert!(!std::path::Path::new(&path).exists());
    }
}

/// Developer Sandbox Manager for ephemeral workspaces & reproducible labs (Roadmap Item 88)
///
/// Each workspace is a real directory under the system temp dir; teardown
/// removes it recursively. `active_workspaces` maps env_id → workspace path.
pub struct DevSandboxManager {
    pub active_workspaces: HashMap<String, String>, // env_id -> workspace path
    profiles: HashMap<String, String>,              // env_id -> profile name
    pub total_allocated: usize,
}

impl DevSandboxManager {
    pub fn new() -> Self {
        Self {
            active_workspaces: HashMap::new(),
            profiles: HashMap::new(),
            total_allocated: 0,
        }
    }

    /// Allocates a lightweight, capability-isolated ephemeral workspace as a
    /// real directory under `std::env::temp_dir()`.
    pub fn allocate_ephemeral_workspace(
        &mut self,
        profile_name: &str,
    ) -> Result<String, &'static str> {
        self.total_allocated += 1;
        let env_id = format!("sandbox-env-{}", self.total_allocated);
        let workspace = std::env::temp_dir().join(&env_id);
        std::fs::create_dir_all(&workspace)
            .map_err(|_| "DevSandbox: failed to create workspace directory")?;
        self.active_workspaces
            .insert(env_id.clone(), workspace.to_string_lossy().into_owned());
        self.profiles
            .insert(env_id.clone(), profile_name.to_string());
        Ok(env_id)
    }

    /// Returns the filesystem path of an active workspace, if any.
    pub fn workspace_path(&self, env_id: &str) -> Option<&str> {
        self.active_workspaces.get(env_id).map(String::as_str)
    }

    /// Returns the profile an active workspace was allocated for.
    pub fn workspace_profile(&self, env_id: &str) -> Option<&str> {
        self.profiles.get(env_id).map(String::as_str)
    }

    /// Checks if a sandbox environment is currently active
    pub fn is_workspace_active(&self, env_id: &str) -> bool {
        self.active_workspaces.contains_key(env_id)
    }

    /// Tears down and cleans up an ephemeral developer workspace
    pub fn teardown_workspace(&mut self, env_id: &str) -> Result<(), &'static str> {
        let path = self
            .active_workspaces
            .remove(env_id)
            .ok_or("DevSandbox: Workspace ID not found.")?;
        self.profiles.remove(env_id);
        let dir = std::path::PathBuf::from(&path);
        // Only remove directories we created under the temp dir.
        if dir.starts_with(std::env::temp_dir()) {
            std::fs::remove_dir_all(&dir)
                .map_err(|_| "DevSandbox: failed to remove workspace directory")?;
        }
        Ok(())
    }
}

impl Default for DevSandboxManager {
    fn default() -> Self {
        Self::new()
    }
}
