use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleAnomalyKind {
    Clean,
    Subnormal,
    NearSilence,
    PositiveInf,
    NegativeInf,
    NaN,
    ExceedsPeakLimit,
}

impl SampleAnomalyKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clean => "正常",
            Self::Subnormal => "非规格化数",
            Self::NearSilence => "近静音残余",
            Self::PositiveInf => "正无穷大",
            Self::NegativeInf => "负无穷大",
            Self::NaN => "非数值",
            Self::ExceedsPeakLimit => "超出峰值上限",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuardMode {
    FlushToZero,
    AddDcOffset,
    ClampAndFlush,
}

impl GuardMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FlushToZero => "清零冲洗",
            Self::AddDcOffset => "注入微偏置",
            Self::ClampAndFlush => "限幅并清零",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditStatus {
    Passed,
    Warning,
    Failed,
}

impl AuditStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Passed => "通过",
            Self::Warning => "告警",
            Self::Failed => "失败",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DenormalAuditError {
    InvalidSampleRate,
    InvalidThreshold,
    InvalidDcOffset,
    InvalidPeakLimit,
    InvalidTailBlockLimit,
    InvalidMaxRatio,
    EmptyBuffer,
    EmptyStageName,
    DuplicateStageName,
    NotFiniteParameter,
}

impl DenormalAuditError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为正数且位于合法范围内",
            Self::InvalidThreshold => "静默衰减阈值必须为有限正数且大于零",
            Self::InvalidDcOffset => "防非规格化微偏置必须为有限正数",
            Self::InvalidPeakLimit => "峰值上限必须为有限正数",
            Self::InvalidTailBlockLimit => "静默尾部最大连续块数必须大于零",
            Self::InvalidMaxRatio => "非规格化数占比上限必须位于零到一之间",
            Self::EmptyBuffer => "音频缓冲不能为空",
            Self::EmptyStageName => "处理阶段名称不能为空",
            Self::DuplicateStageName => "处理阶段名称不能重复",
            Self::NotFiniteParameter => "配置参数不能为无穷大或非数值",
        }
    }
}

impl fmt::Display for DenormalAuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DenormalAuditError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DenormalGuardPolicy {
    pub sample_rate_hz: f64,
    pub guard_mode: GuardMode,
    pub silence_threshold: f32,
    pub dc_offset_value: f32,
    pub peak_limit: f32,
    pub max_tail_silent_blocks: u32,
    pub max_subnormal_ratio: f64,
}

impl DenormalGuardPolicy {
    pub fn strict_realtime(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            guard_mode: GuardMode::ClampAndFlush,
            silence_threshold: 1.0e-6,
            dc_offset_value: 1.0e-20,
            peak_limit: 4.0,
            max_tail_silent_blocks: 64,
            max_subnormal_ratio: 0.0,
        }
    }

    pub fn offline_diagnostic(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            guard_mode: GuardMode::FlushToZero,
            silence_threshold: 1.0e-7,
            dc_offset_value: 1.0e-22,
            peak_limit: 8.0,
            max_tail_silent_blocks: 256,
            max_subnormal_ratio: 0.001,
        }
    }

    pub fn validate(&self) -> Result<(), DenormalAuditError> {
        if !self.sample_rate_hz.is_finite() {
            return Err(DenormalAuditError::NotFiniteParameter);
        }
        if self.sample_rate_hz < 8000.0 || self.sample_rate_hz > 384000.0 {
            return Err(DenormalAuditError::InvalidSampleRate);
        }
        if !self.silence_threshold.is_finite()
            || !self.dc_offset_value.is_finite()
            || !self.peak_limit.is_finite()
            || !self.max_subnormal_ratio.is_finite()
        {
            return Err(DenormalAuditError::NotFiniteParameter);
        }
        if self.silence_threshold <= 0.0 || self.silence_threshold >= 1.0 {
            return Err(DenormalAuditError::InvalidThreshold);
        }
        if self.dc_offset_value <= 0.0 || self.dc_offset_value >= self.silence_threshold {
            return Err(DenormalAuditError::InvalidDcOffset);
        }
        if self.peak_limit <= 0.0 {
            return Err(DenormalAuditError::InvalidPeakLimit);
        }
        if self.max_tail_silent_blocks == 0 {
            return Err(DenormalAuditError::InvalidTailBlockLimit);
        }
        if self.max_subnormal_ratio < 0.0 || self.max_subnormal_ratio > 1.0 {
            return Err(DenormalAuditError::InvalidMaxRatio);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockAuditMetrics {
    pub sample_count: usize,
    pub subnormal_count: usize,
    pub near_silence_count: usize,
    pub nan_count: usize,
    pub pos_inf_count: usize,
    pub neg_inf_count: usize,
    pub peak_exceed_count: usize,
    pub max_abs_peak: f32,
    pub rms_level: f64,
    pub sanitized_count: usize,
}

impl BlockAuditMetrics {
    pub fn subnormal_ratio(&self) -> f64 {
        if self.sample_count == 0 {
            return 0.0;
        }
        self.subnormal_count as f64 / self.sample_count as f64
    }

    pub fn fatal_count(&self) -> usize {
        self.nan_count + self.pos_inf_count + self.neg_inf_count
    }

    pub fn is_block_silent(&self, threshold: f32) -> bool {
        self.max_abs_peak <= threshold && self.fatal_count() == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TailDecayTracker {
    pub consecutive_silent_blocks: u32,
    pub peak_silent_streak: u32,
    pub total_silent_blocks: u64,
    pub total_blocks: u64,
    pub tail_stalled: bool,
}

impl TailDecayTracker {
    pub fn new() -> Self {
        Self {
            consecutive_silent_blocks: 0,
            peak_silent_streak: 0,
            total_silent_blocks: 0,
            total_blocks: 0,
            tail_stalled: false,
        }
    }

    pub fn observe_block(&mut self, is_silent: bool, max_allowed_streak: u32) {
        self.total_blocks += 1;
        if is_silent {
            self.total_silent_blocks += 1;
            self.consecutive_silent_blocks = self.consecutive_silent_blocks.saturating_add(1);
            if self.consecutive_silent_blocks > self.peak_silent_streak {
                self.peak_silent_streak = self.consecutive_silent_blocks;
            }
            if self.consecutive_silent_blocks > max_allowed_streak {
                self.tail_stalled = true;
            }
        } else {
            self.consecutive_silent_blocks = 0;
        }
    }
}

impl Default for TailDecayTracker {
    fn default() -> Self {
        Self::new()
    }
}

pub fn classify_sample(sample: f32, policy: &DenormalGuardPolicy) -> SampleAnomalyKind {
    if sample.is_nan() {
        return SampleAnomalyKind::NaN;
    }
    if sample.is_infinite() {
        if sample.is_sign_positive() {
            return SampleAnomalyKind::PositiveInf;
        }
        return SampleAnomalyKind::NegativeInf;
    }
    if sample.is_subnormal() {
        return SampleAnomalyKind::Subnormal;
    }
    let abs_val = sample.abs();
    if abs_val > policy.peak_limit {
        return SampleAnomalyKind::ExceedsPeakLimit;
    }
    if abs_val > 0.0 && abs_val < policy.silence_threshold {
        return SampleAnomalyKind::NearSilence;
    }
    SampleAnomalyKind::Clean
}

pub fn audit_block_readonly(
    samples: &[f32],
    policy: &DenormalGuardPolicy,
) -> Result<BlockAuditMetrics, DenormalAuditError> {
    policy.validate()?;
    if samples.is_empty() {
        return Err(DenormalAuditError::EmptyBuffer);
    }
    let mut metrics = BlockAuditMetrics {
        sample_count: samples.len(),
        subnormal_count: 0,
        near_silence_count: 0,
        nan_count: 0,
        pos_inf_count: 0,
        neg_inf_count: 0,
        peak_exceed_count: 0,
        max_abs_peak: 0.0,
        rms_level: 0.0,
        sanitized_count: 0,
    };
    let mut sum_sq = 0.0_f64;
    for &sample in samples {
        match classify_sample(sample, policy) {
            SampleAnomalyKind::Clean => {}
            SampleAnomalyKind::Subnormal => metrics.subnormal_count += 1,
            SampleAnomalyKind::NearSilence => metrics.near_silence_count += 1,
            SampleAnomalyKind::PositiveInf => metrics.pos_inf_count += 1,
            SampleAnomalyKind::NegativeInf => metrics.neg_inf_count += 1,
            SampleAnomalyKind::NaN => metrics.nan_count += 1,
            SampleAnomalyKind::ExceedsPeakLimit => metrics.peak_exceed_count += 1,
        }
        if sample.is_finite() {
            let abs_val = sample.abs();
            if abs_val > metrics.max_abs_peak {
                metrics.max_abs_peak = abs_val;
            }
            let val_f64 = sample as f64;
            sum_sq += val_f64 * val_f64;
        }
    }
    metrics.rms_level = (sum_sq / samples.len() as f64).sqrt();
    Ok(metrics)
}

pub fn sanitize_block(
    samples: &mut [f32],
    policy: &DenormalGuardPolicy,
) -> Result<BlockAuditMetrics, DenormalAuditError> {
    policy.validate()?;
    if samples.is_empty() {
        return Err(DenormalAuditError::EmptyBuffer);
    }
    let mut metrics = BlockAuditMetrics {
        sample_count: samples.len(),
        subnormal_count: 0,
        near_silence_count: 0,
        nan_count: 0,
        pos_inf_count: 0,
        neg_inf_count: 0,
        peak_exceed_count: 0,
        max_abs_peak: 0.0,
        rms_level: 0.0,
        sanitized_count: 0,
    };
    let mut sum_sq = 0.0_f64;
    for sample in samples.iter_mut() {
        let orig = *sample;
        let kind = classify_sample(orig, policy);
        let replaced = match kind {
            SampleAnomalyKind::Clean => {
                if policy.guard_mode == GuardMode::AddDcOffset && orig == 0.0 {
                    metrics.sanitized_count += 1;
                    policy.dc_offset_value
                } else {
                    orig
                }
            }
            SampleAnomalyKind::Subnormal => {
                metrics.subnormal_count += 1;
                metrics.sanitized_count += 1;
                match policy.guard_mode {
                    GuardMode::AddDcOffset => policy.dc_offset_value,
                    GuardMode::FlushToZero | GuardMode::ClampAndFlush => 0.0,
                }
            }
            SampleAnomalyKind::NearSilence => {
                metrics.near_silence_count += 1;
                match policy.guard_mode {
                    GuardMode::AddDcOffset => orig,
                    GuardMode::FlushToZero | GuardMode::ClampAndFlush => {
                        metrics.sanitized_count += 1;
                        0.0
                    }
                }
            }
            SampleAnomalyKind::PositiveInf => {
                metrics.pos_inf_count += 1;
                metrics.sanitized_count += 1;
                0.0
            }
            SampleAnomalyKind::NegativeInf => {
                metrics.neg_inf_count += 1;
                metrics.sanitized_count += 1;
                0.0
            }
            SampleAnomalyKind::NaN => {
                metrics.nan_count += 1;
                metrics.sanitized_count += 1;
                0.0
            }
            SampleAnomalyKind::ExceedsPeakLimit => {
                metrics.peak_exceed_count += 1;
                if policy.guard_mode == GuardMode::ClampAndFlush {
                    metrics.sanitized_count += 1;
                    orig.clamp(-policy.peak_limit, policy.peak_limit)
                } else {
                    orig
                }
            }
        };
        *sample = replaced;
        if replaced.is_finite() {
            let abs_val = replaced.abs();
            if abs_val > metrics.max_abs_peak {
                metrics.max_abs_peak = abs_val;
            }
            let val_f64 = replaced as f64;
            sum_sq += val_f64 * val_f64;
        }
    }
    metrics.rms_level = (sum_sq / samples.len() as f64).sqrt();
    Ok(metrics)
}

#[derive(Debug, Clone, PartialEq)]
pub struct StageAuditRecord {
    pub stage_name: String,
    pub status: AuditStatus,
    pub metrics: BlockAuditMetrics,
    pub tracker: TailDecayTracker,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalAuditReport {
    pub policy: DenormalGuardPolicy,
    pub stages: BTreeMap<String, StageAuditRecord>,
    pub overall_status: AuditStatus,
}

impl DenormalAuditReport {
    pub fn new(policy: DenormalGuardPolicy) -> Result<Self, DenormalAuditError> {
        policy.validate()?;
        Ok(Self {
            policy,
            stages: BTreeMap::new(),
            overall_status: AuditStatus::Passed,
        })
    }

    pub fn record_stage(
        &mut self,
        stage_name: &str,
        metrics: BlockAuditMetrics,
        tracker: TailDecayTracker,
    ) -> Result<AuditStatus, DenormalAuditError> {
        let trimmed = stage_name.trim();
        if trimmed.is_empty() {
            return Err(DenormalAuditError::EmptyStageName);
        }
        if self.stages.contains_key(trimmed) {
            return Err(DenormalAuditError::DuplicateStageName);
        }
        let status = if metrics.fatal_count() > 0
            || metrics.subnormal_ratio() > self.policy.max_subnormal_ratio
        {
            AuditStatus::Failed
        } else if tracker.tail_stalled || metrics.peak_exceed_count > 0 {
            AuditStatus::Warning
        } else {
            AuditStatus::Passed
        };
        if status == AuditStatus::Failed {
            self.overall_status = AuditStatus::Failed;
        } else if status == AuditStatus::Warning && self.overall_status == AuditStatus::Passed {
            self.overall_status = AuditStatus::Warning;
        }
        self.stages.insert(
            trimmed.to_string(),
            StageAuditRecord {
                stage_name: trimmed.to_string(),
                status,
                metrics,
                tracker,
            },
        );
        Ok(status)
    }

    pub fn fnv1a_checksum(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let prime: u64 = 0x00000100000001b3;
        for (name, rec) in &self.stages {
            for b in name.as_bytes() {
                hash ^= *b as u64;
                hash = hash.wrapping_mul(prime);
            }
            for v in [
                rec.metrics.sample_count as u64,
                rec.metrics.subnormal_count as u64,
                rec.metrics.nan_count as u64,
                rec.metrics.pos_inf_count as u64,
                rec.metrics.neg_inf_count as u64,
                rec.metrics.peak_exceed_count as u64,
                rec.metrics.sanitized_count as u64,
                rec.tracker.peak_silent_streak as u64,
            ] {
                for b in v.to_le_bytes() {
                    hash ^= b as u64;
                    hash = hash.wrapping_mul(prime);
                }
            }
        }
        hash
    }

    pub fn render_summary_zh(&self) -> String {
        let mut out = String::new();
        out.push_str("非规格化数防护与静默尾部衰减审计报告\n");
        out.push_str("防护模式: ");
        out.push_str(self.policy.guard_mode.label_zh());
        out.push('\n');
        out.push_str("总体状态: ");
        out.push_str(self.overall_status.label_zh());
        out.push('\n');
        for rec in self.stages.values() {
            out.push_str("- 阶段 ");
            out.push_str(&rec.stage_name);
            out.push_str(" | 状态: ");
            out.push_str(rec.status.label_zh());
            out.push_str(" | 非规格化数: ");
            out.push_str(&rec.metrics.subnormal_count.to_string());
            out.push_str(" | 致命异常: ");
            out.push_str(&rec.metrics.fatal_count().to_string());
            out.push_str(" | 清洗样本: ");
            out.push_str(&rec.metrics.sanitized_count.to_string());
            out.push('\n');
        }
        out
    }
}
