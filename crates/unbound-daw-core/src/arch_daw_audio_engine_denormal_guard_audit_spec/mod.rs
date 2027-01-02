use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DenormalGuardStrategy {
    FlushToZero,
    DenormalsAreZero,
    DcOffsetInjection,
    BranchlessClamp,
    DualFtzDaz,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FloatPrecision {
    F32,
    F64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DspStageKind {
    IirFilter,
    BiquadEq,
    FeedbackDelay,
    ReverbTank,
    CompressorEnvelope,
    ModulationOsc,
    SaturationShaper,
    MasterLimiter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FindingCode {
    MissingHardwareGuard,
    NanDetected,
    InfinityDetected,
    SubnormalSpike,
    DcBiasDrift,
    FeedbackInstability,
    PrecisionMismatch,
    ThresholdInvalid,
    EmptyBuffer,
    DuplicateStageId,
    InvalidPolicy,
    UnboundedCpuRisk,
    GuardMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StabilityStatus {
    Stable,
    Degraded,
    Unstable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalGuardPolicy {
    pub policy_id: String,
    pub strategy: DenormalGuardStrategy,
    pub precision: FloatPrecision,
    pub subnormal_threshold: f64,
    pub dc_offset_amplitude: f64,
    pub clamp_limit: f64,
    pub max_subnormal_ratio: f64,
    pub max_dc_offset_abs: f64,
    pub require_hardware_ftz: bool,
    pub require_hardware_daz: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HardwareGuardFlags {
    pub ftz_enabled: bool,
    pub daz_enabled: bool,
    pub rounding_nearest: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DspStageProfile {
    pub stage_id: String,
    pub stage_name: String,
    pub kind: DspStageKind,
    pub precision: FloatPrecision,
    pub has_feedback_loop: bool,
    pub max_feedback_gain: f64,
    pub uses_dc_offset: bool,
    pub uses_branchless_clamp: bool,
    pub declared_strategy: DenormalGuardStrategy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioBufferSnapshot {
    pub stage_id: String,
    pub sample_rate_hz: u32,
    pub channel_count: usize,
    pub samples_f64: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageMetrics {
    pub stage_id: String,
    pub total_samples: usize,
    pub normal_count: usize,
    pub zero_count: usize,
    pub subnormal_count: usize,
    pub nan_count: usize,
    pub inf_count: usize,
    pub subnormal_ratio: f64,
    pub dc_mean: f64,
    pub peak_abs: f64,
    pub rms: f64,
    pub status: StabilityStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub code: FindingCode,
    pub severity: AuditSeverity,
    pub stage_id: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSummary {
    pub total_stages: usize,
    pub stable_count: usize,
    pub degraded_count: usize,
    pub unstable_count: usize,
    pub total_subnormal_samples: usize,
    pub total_nan_samples: usize,
    pub total_inf_samples: usize,
    pub critical_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub overall_status: StabilityStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalAuditReport {
    pub policy_id: String,
    pub stage_metrics: BTreeMap<String, StageMetrics>,
    pub findings: Vec<AuditFinding>,
    pub summary: AuditSummary,
    pub remediated_samples_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleClass {
    Zero,
    Normal,
    Subnormal,
    Infinite,
    Nan,
}

#[derive(Debug, Clone)]
pub struct AuditSpecEngine {
    policy: DenormalGuardPolicy,
    hardware_flags: HardwareGuardFlags,
    stages: BTreeMap<String, DspStageProfile>,
    snapshots: BTreeMap<String, AudioBufferSnapshot>,
}

impl Default for DenormalGuardPolicy {
    fn default() -> Self {
        Self {
            policy_id: String::from("daw-default-ftz-daz-v1"),
            strategy: DenormalGuardStrategy::DualFtzDaz,
            precision: FloatPrecision::F32,
            subnormal_threshold: 1.0e-20,
            dc_offset_amplitude: 1.0e-18,
            clamp_limit: 16.0,
            max_subnormal_ratio: 0.001,
            max_dc_offset_abs: 0.005,
            require_hardware_ftz: true,
            require_hardware_daz: true,
        }
    }
}

impl Default for HardwareGuardFlags {
    fn default() -> Self {
        Self {
            ftz_enabled: true,
            daz_enabled: true,
            rounding_nearest: true,
        }
    }
}

pub fn classify_sample_f64(value: f64) -> SampleClass {
    if value.is_nan() {
        SampleClass::Nan
    } else if value.is_infinite() {
        SampleClass::Infinite
    } else if value == 0.0 {
        SampleClass::Zero
    } else if value.is_subnormal() {
        SampleClass::Subnormal
    } else {
        SampleClass::Normal
    }
}

pub fn classify_sample_f32(value: f32) -> SampleClass {
    if value.is_nan() {
        SampleClass::Nan
    } else if value.is_infinite() {
        SampleClass::Infinite
    } else if value == 0.0 {
        SampleClass::Zero
    } else if value.is_subnormal() {
        SampleClass::Subnormal
    } else {
        SampleClass::Normal
    }
}

pub fn validate_policy(policy: &DenormalGuardPolicy) -> Result<(), String> {
    if policy.policy_id.trim().is_empty() {
        return Err(String::from("审计策略编号不能为空"));
    }
    if !policy.subnormal_threshold.is_finite() || policy.subnormal_threshold <= 0.0 {
        return Err(String::from("非规格化阈值必须为大于零的有限浮点数"));
    }
    if !policy.dc_offset_amplitude.is_finite() || policy.dc_offset_amplitude < 0.0 {
        return Err(String::from("直流偏置注入幅度必须为非负有限浮点数"));
    }
    if !policy.clamp_limit.is_finite() || policy.clamp_limit <= 0.0 {
        return Err(String::from("无分支限幅阈值必须为大于零的有限浮点数"));
    }
    if !policy.max_subnormal_ratio.is_finite() || !(0.0..=1.0).contains(&policy.max_subnormal_ratio)
    {
        return Err(String::from("最大允许非规格化占比必须位于 0.0 到 1.0 之间"));
    }
    if !policy.max_dc_offset_abs.is_finite() || policy.max_dc_offset_abs < 0.0 {
        return Err(String::from("最大允许直流偏移绝对值必须为非负有限浮点数"));
    }
    if matches!(policy.strategy, DenormalGuardStrategy::DcOffsetInjection)
        && policy.dc_offset_amplitude == 0.0
    {
        return Err(String::from("启用直流偏置注入策略时注入幅度必须大于零"));
    }
    Ok(())
}

pub fn apply_guard_f64(value: f64, policy: &DenormalGuardPolicy) -> (f64, bool) {
    if value.is_nan() || value.is_infinite() {
        return (0.0, true);
    }
    let clamped = if value > policy.clamp_limit {
        policy.clamp_limit
    } else if value < -policy.clamp_limit {
        -policy.clamp_limit
    } else {
        value
    };
    let was_clamped = clamped != value;

    match policy.strategy {
        DenormalGuardStrategy::FlushToZero
        | DenormalGuardStrategy::DenormalsAreZero
        | DenormalGuardStrategy::DualFtzDaz => {
            if clamped.is_subnormal() || clamped.abs() < policy.subnormal_threshold {
                (0.0, clamped != 0.0 || was_clamped)
            } else {
                (clamped, was_clamped)
            }
        }
        DenormalGuardStrategy::DcOffsetInjection => {
            let shifted = clamped + policy.dc_offset_amplitude;
            if shifted.is_subnormal() {
                (0.0, true)
            } else {
                (shifted, shifted != value)
            }
        }
        DenormalGuardStrategy::BranchlessClamp => {
            if clamped.abs() < policy.subnormal_threshold {
                (0.0, clamped != 0.0 || was_clamped)
            } else {
                (clamped, was_clamped)
            }
        }
    }
}

pub fn apply_guard_f32(value: f32, policy: &DenormalGuardPolicy) -> (f32, bool) {
    let (guarded, changed) = apply_guard_f64(f64::from(value), policy);
    let out = guarded as f32;
    if out.is_nan() || out.is_infinite() || out.is_subnormal() {
        (0.0, true)
    } else {
        (out, changed || out != value)
    }
}

pub fn stage_kind_requires_guard(kind: DspStageKind) -> bool {
    matches!(
        kind,
        DspStageKind::IirFilter
            | DspStageKind::BiquadEq
            | DspStageKind::FeedbackDelay
            | DspStageKind::ReverbTank
            | DspStageKind::CompressorEnvelope
            | DspStageKind::ModulationOsc
            | DspStageKind::SaturationShaper
            | DspStageKind::MasterLimiter
    )
}

pub fn evaluate_snapshot(
    stage_id: &str,
    samples: &[f64],
    policy: &DenormalGuardPolicy,
) -> (StageMetrics, usize, Vec<AuditFinding>) {
    let mut findings = Vec::new();
    let total_samples = samples.len();
    if total_samples == 0 {
        findings.push(AuditFinding {
            code: FindingCode::EmptyBuffer,
            severity: AuditSeverity::Warning,
            stage_id: stage_id.to_owned(),
            message: format!("音频处理阶段 {stage_id} 的采样缓冲区为空"),
        });
        let metrics = StageMetrics {
            stage_id: stage_id.to_owned(),
            total_samples: 0,
            normal_count: 0,
            zero_count: 0,
            subnormal_count: 0,
            nan_count: 0,
            inf_count: 0,
            subnormal_ratio: 0.0,
            dc_mean: 0.0,
            peak_abs: 0.0,
            rms: 0.0,
            status: StabilityStatus::Degraded,
        };
        return (metrics, 0, findings);
    }

    let mut normal_count = 0usize;
    let mut zero_count = 0usize;
    let mut subnormal_count = 0usize;
    let mut nan_count = 0usize;
    let mut inf_count = 0usize;
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut peak_abs = 0.0f64;
    let mut remediated_count = 0usize;

    for &sample in samples {
        match classify_sample_f64(sample) {
            SampleClass::Zero => zero_count += 1,
            SampleClass::Normal => normal_count += 1,
            SampleClass::Subnormal => subnormal_count += 1,
            SampleClass::Infinite => inf_count += 1,
            SampleClass::Nan => nan_count += 1,
        }
        if sample.is_finite() {
            sum += sample;
            sum_sq += sample * sample;
            let abs_val = sample.abs();
            if abs_val > peak_abs {
                peak_abs = abs_val;
            }
        }
        let (_, changed) = apply_guard_f64(sample, policy);
        if changed {
            remediated_count += 1;
        }
    }

    let finite_count = normal_count + zero_count + subnormal_count;
    let dc_mean = if finite_count > 0 {
        sum / (finite_count as f64)
    } else {
        0.0
    };
    let rms = if finite_count > 0 {
        (sum_sq / (finite_count as f64)).sqrt()
    } else {
        0.0
    };
    let subnormal_ratio = (subnormal_count as f64) / (total_samples as f64);

    if nan_count > 0 {
        findings.push(AuditFinding {
            code: FindingCode::NanDetected,
            severity: AuditSeverity::Critical,
            stage_id: stage_id.to_owned(),
            message: format!("阶段 {stage_id} 检测到 {nan_count} 个 NaN 非法数值"),
        });
    }
    if inf_count > 0 {
        findings.push(AuditFinding {
            code: FindingCode::InfinityDetected,
            severity: AuditSeverity::Critical,
            stage_id: stage_id.to_owned(),
            message: format!("阶段 {stage_id} 检测到 {inf_count} 个无穷大溢出采样"),
        });
    }
    if subnormal_ratio > policy.max_subnormal_ratio {
        findings.push(AuditFinding {
            code: FindingCode::SubnormalSpike,
            severity: AuditSeverity::Warning,
            stage_id: stage_id.to_owned(),
            message: format!(
                "阶段 {stage_id} 非规格化采样占比 {subnormal_ratio:.6} 超过阈值 {:.6}",
                policy.max_subnormal_ratio
            ),
        });
    }
    if dc_mean.abs() > policy.max_dc_offset_abs {
        findings.push(AuditFinding {
            code: FindingCode::DcBiasDrift,
            severity: AuditSeverity::Warning,
            stage_id: stage_id.to_owned(),
            message: format!(
                "阶段 {stage_id} 直流均值偏移 {dc_mean:.6} 超过阈值 {:.6}",
                policy.max_dc_offset_abs
            ),
        });
    }

    let status = if nan_count > 0 || inf_count > 0 {
        StabilityStatus::Unstable
    } else if subnormal_ratio > policy.max_subnormal_ratio
        || dc_mean.abs() > policy.max_dc_offset_abs
    {
        StabilityStatus::Degraded
    } else {
        StabilityStatus::Stable
    };

    let metrics = StageMetrics {
        stage_id: stage_id.to_owned(),
        total_samples,
        normal_count,
        zero_count,
        subnormal_count,
        nan_count,
        inf_count,
        subnormal_ratio,
        dc_mean,
        peak_abs,
        rms,
        status,
    };
    (metrics, remediated_count, findings)
}

impl AuditSpecEngine {
    pub fn new(
        policy: DenormalGuardPolicy,
        hardware_flags: HardwareGuardFlags,
    ) -> Result<Self, String> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            hardware_flags,
            stages: BTreeMap::new(),
            snapshots: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &DenormalGuardPolicy {
        &self.policy
    }

    pub fn hardware_flags(&self) -> HardwareGuardFlags {
        self.hardware_flags
    }

    pub fn stage_count(&self) -> usize {
        self.stages.len()
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn register_stage(&mut self, profile: DspStageProfile) -> Result<(), String> {
        if profile.stage_id.trim().is_empty() {
            return Err(String::from("音频处理阶段编号不能为空"));
        }
        if profile.stage_name.trim().is_empty() {
            return Err(String::from("音频处理阶段名称不能为空"));
        }
        if !profile.max_feedback_gain.is_finite() || profile.max_feedback_gain < 0.0 {
            return Err(String::from("反馈增益上限必须为非负有限浮点数"));
        }
        if self.stages.contains_key(&profile.stage_id) {
            return Err(format!("音频处理阶段编号重复: {}", profile.stage_id));
        }
        self.stages.insert(profile.stage_id.clone(), profile);
        Ok(())
    }

    pub fn submit_snapshot(&mut self, snapshot: AudioBufferSnapshot) -> Result<(), String> {
        if snapshot.stage_id.trim().is_empty() {
            return Err(String::from("快照关联的阶段编号不能为空"));
        }
        if !self.stages.contains_key(&snapshot.stage_id) {
            return Err(format!("未找到已注册的音频处理阶段: {}", snapshot.stage_id));
        }
        if snapshot.sample_rate_hz == 0 {
            return Err(String::from("采样率必须大于零"));
        }
        if snapshot.channel_count == 0 {
            return Err(String::from("声道数必须大于零"));
        }
        if snapshot.samples_f64.is_empty() {
            return Err(String::from("采样快照数据不能为空"));
        }
        self.snapshots.insert(snapshot.stage_id.clone(), snapshot);
        Ok(())
    }

    pub fn clear_snapshots(&mut self) {
        self.snapshots.clear();
    }

    pub fn feedback_stages(&self) -> BTreeSet<String> {
        self.stages
            .iter()
            .filter(|(_, s)| s.has_feedback_loop)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn run_audit(&self) -> DenormalAuditReport {
        let mut findings = Vec::new();
        let mut stage_metrics = BTreeMap::new();
        let mut remediated_samples_count = 0usize;

        if self.policy.require_hardware_ftz && !self.hardware_flags.ftz_enabled {
            findings.push(AuditFinding {
                code: FindingCode::MissingHardwareGuard,
                severity: AuditSeverity::Critical,
                stage_id: String::from("hardware"),
                message: String::from("硬件未启用 FTZ（Flush-To-Zero）防护标志"),
            });
        }
        if self.policy.require_hardware_daz && !self.hardware_flags.daz_enabled {
            findings.push(AuditFinding {
                code: FindingCode::MissingHardwareGuard,
                severity: AuditSeverity::Critical,
                stage_id: String::from("hardware"),
                message: String::from("硬件未启用 DAZ（Denormals-Are-Zero）防护标志"),
            });
        }

        for (stage_id, profile) in &self.stages {
            if stage_kind_requires_guard(profile.kind)
                && profile.declared_strategy != self.policy.strategy
            {
                findings.push(AuditFinding {
                    code: FindingCode::GuardMismatch,
                    severity: AuditSeverity::Warning,
                    stage_id: stage_id.clone(),
                    message: format!("阶段 {stage_id} 声明的防护策略与全局审计策略不一致"),
                });
            }
            if profile.precision != self.policy.precision {
                findings.push(AuditFinding {
                    code: FindingCode::PrecisionMismatch,
                    severity: AuditSeverity::Info,
                    stage_id: stage_id.clone(),
                    message: format!("阶段 {stage_id} 浮点精度与审计策略基准精度不同"),
                });
            }
            if profile.has_feedback_loop && profile.max_feedback_gain >= 1.0 {
                findings.push(AuditFinding {
                    code: FindingCode::FeedbackInstability,
                    severity: AuditSeverity::Critical,
                    stage_id: stage_id.clone(),
                    message: format!(
                        "阶段 {stage_id} 存在高风险反馈环且增益上限达到 {:.4}",
                        profile.max_feedback_gain
                    ),
                });
            }
            if profile.has_feedback_loop
                && !profile.uses_dc_offset
                && !profile.uses_branchless_clamp
            {
                findings.push(AuditFinding {
                    code: FindingCode::UnboundedCpuRisk,
                    severity: AuditSeverity::Warning,
                    stage_id: stage_id.clone(),
                    message: format!("阶段 {stage_id} 含反馈环但未启用直流偏置或无分支限幅保护"),
                });
            }

            if let Some(snapshot) = self.snapshots.get(stage_id) {
                let (metrics, remediated, mut snap_findings) =
                    evaluate_snapshot(stage_id, &snapshot.samples_f64, &self.policy);
                remediated_samples_count += remediated;
                findings.append(&mut snap_findings);
                stage_metrics.insert(stage_id.clone(), metrics);
            }
        }

        let mut stable_count = 0usize;
        let mut degraded_count = 0usize;
        let mut unstable_count = 0usize;
        let mut total_subnormal_samples = 0usize;
        let mut total_nan_samples = 0usize;
        let mut total_inf_samples = 0usize;

        for metrics in stage_metrics.values() {
            match metrics.status {
                StabilityStatus::Stable => stable_count += 1,
                StabilityStatus::Degraded => degraded_count += 1,
                StabilityStatus::Unstable => unstable_count += 1,
            }
            total_subnormal_samples += metrics.subnormal_count;
            total_nan_samples += metrics.nan_count;
            total_inf_samples += metrics.inf_count;
        }

        let mut critical_count = 0usize;
        let mut warning_count = 0usize;
        let mut info_count = 0usize;
        for f in &findings {
            match f.severity {
                AuditSeverity::Critical => critical_count += 1,
                AuditSeverity::Warning => warning_count += 1,
                AuditSeverity::Info => info_count += 1,
            }
        }

        let overall_status = if critical_count > 0 || unstable_count > 0 {
            StabilityStatus::Unstable
        } else if warning_count > 0 || degraded_count > 0 {
            StabilityStatus::Degraded
        } else {
            StabilityStatus::Stable
        };

        DenormalAuditReport {
            policy_id: self.policy.policy_id.clone(),
            stage_metrics,
            findings,
            summary: AuditSummary {
                total_stages: self.stages.len(),
                stable_count,
                degraded_count,
                unstable_count,
                total_subnormal_samples,
                total_nan_samples,
                total_inf_samples,
                critical_count,
                warning_count,
                info_count,
                overall_status,
            },
            remediated_samples_count,
        }
    }

    pub fn format_summary_line(report: &DenormalAuditReport) -> String {
        format!(
            "策略={} 阶段={} 稳定={} 降级={} 不稳定={} 非规格化={} NaN={} Inf={} 修复={}",
            report.policy_id,
            report.summary.total_stages,
            report.summary.stable_count,
            report.summary.degraded_count,
            report.summary.unstable_count,
            report.summary.total_subnormal_samples,
            report.summary.total_nan_samples,
            report.summary.total_inf_samples,
            report.remediated_samples_count,
        )
    }
}

pub fn affected_stages(report: &DenormalAuditReport) -> BTreeSet<String> {
    report
        .findings
        .iter()
        .filter(|f| matches!(f.severity, AuditSeverity::Warning | AuditSeverity::Critical))
        .map(|f| f.stage_id.clone())
        .collect()
}

pub fn sanitize_buffer_f64(samples: &mut [f64], policy: &DenormalGuardPolicy) -> usize {
    let mut fixed = 0usize;
    for sample in samples.iter_mut() {
        let (out, changed) = apply_guard_f64(*sample, policy);
        if changed {
            *sample = out;
            fixed += 1;
        }
    }
    fixed
}

pub fn sanitize_buffer_f32(samples: &mut [f32], policy: &DenormalGuardPolicy) -> usize {
    let mut fixed = 0usize;
    for sample in samples.iter_mut() {
        let (out, changed) = apply_guard_f32(*sample, policy);
        if changed {
            *sample = out;
            fixed += 1;
        }
    }
    fixed
}

#[cfg(test)]
mod tests;
