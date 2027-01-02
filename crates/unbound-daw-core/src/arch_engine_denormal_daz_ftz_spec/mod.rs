use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const F32_MIN_NORMAL: f64 = f32::MIN_POSITIVE as f64;
const F64_MIN_NORMAL: f64 = f64::MIN_POSITIVE;
const F32_DEFAULT_FLUSH_THRESHOLD: f64 = 1.0e-20;
const F64_DEFAULT_FLUSH_THRESHOLD: f64 = 1.0e-120;
const F32_DEFAULT_DITHER_AMP: f64 = 1.0e-24;
const F64_DEFAULT_DITHER_AMP: f64 = 1.0e-130;
const MAX_ALLOWED_DITHER_AMP: f64 = 1.0e-6;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const LCG_MULTIPLIER: u64 = 6_364_136_223_846_793_005;
const LCG_INCREMENT: u64 = 1_442_695_040_888_963_407;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FloatPrecision {
    F32,
    F64,
}

impl FloatPrecision {
    pub fn min_normal(self) -> f64 {
        match self {
            Self::F32 => F32_MIN_NORMAL,
            Self::F64 => F64_MIN_NORMAL,
        }
    }

    pub fn default_flush_threshold(self) -> f64 {
        match self {
            Self::F32 => F32_DEFAULT_FLUSH_THRESHOLD,
            Self::F64 => F64_DEFAULT_FLUSH_THRESHOLD,
        }
    }

    pub fn default_dither_amplitude(self) -> f64 {
        match self {
            Self::F32 => F32_DEFAULT_DITHER_AMP,
            Self::F64 => F64_DEFAULT_DITHER_AMP,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::F32 => "单精度浮点",
            Self::F64 => "双精度浮点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DenormalMode {
    Disabled,
    FlushToZero,
    DenormalAsZero,
    FtzAndDaz,
    AdaptiveAntiDenormal,
}

impl DenormalMode {
    pub fn enables_ftz(self) -> bool {
        matches!(
            self,
            Self::FlushToZero | Self::FtzAndDaz | Self::AdaptiveAntiDenormal
        )
    }

    pub fn enables_daz(self) -> bool {
        matches!(
            self,
            Self::DenormalAsZero | Self::FtzAndDaz | Self::AdaptiveAntiDenormal
        )
    }

    pub fn injects_dither(self) -> bool {
        matches!(self, Self::AdaptiveAntiDenormal)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DitherWaveform {
    DcOffset,
    AlternatingSquare,
    TriangularPdf,
    WhiteNoiseLcg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CpuArchProfile {
    X86Sse,
    Aarch64Neon,
    WasmSimd,
    PortableScalar,
}

impl CpuArchProfile {
    pub fn supports_hardware_ftz_daz(self) -> bool {
        matches!(self, Self::X86Sse | Self::Aarch64Neon)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::X86Sse => "x86-SSE",
            Self::Aarch64Neon => "ARM64-NEON",
            Self::WasmSimd => "WASM-SIMD",
            Self::PortableScalar => "可移植标量",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuardStage {
    EngineInit,
    AudioBlockEntry,
    FeedbackLoopReturn,
    FilterStateUpdate,
    MeterEnvelopeDecay,
}

impl GuardStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::EngineInit => "引擎初始化",
            Self::AudioBlockEntry => "音频块入口",
            Self::FeedbackLoopReturn => "反馈回路回传",
            Self::FilterStateUpdate => "滤波器状态更新",
            Self::MeterEnvelopeDecay => "电平包络衰减",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskLevel {
    Low,
    Elevated,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DenormalGuardError {
    InvalidSampleRate { hz: u32 },
    NonFiniteValue { field: &'static str },
    InvalidThreshold { threshold: f64, min_normal: f64 },
    DitherAmplitudeOutOfRange { amplitude: f64 },
    MissingRequiredStage { stage: GuardStage },
    ConsecutiveSubnormalsExceeded { observed: u64, limit: u64 },
    StageOverrideInvalid { stage: GuardStage, threshold: f64 },
}

impl fmt::Display for DenormalGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { hz } => {
                write!(
                    f,
                    "采样率超出允许范围：{hz} 赫兹（要求 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）"
                )
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限浮点值（NaN 或无穷大）")
            }
            Self::InvalidThreshold {
                threshold,
                min_normal,
            } => {
                write!(
                    f,
                    "刷新阈值无效：{threshold:e}（必须大于 0 且不低于最小规格化正数 {min_normal:e}）"
                )
            }
            Self::DitherAmplitudeOutOfRange { amplitude } => {
                write!(
                    f,
                    "防非规格化抖动幅值越界：{amplitude:e}（必须位于 [0, {MAX_ALLOWED_DITHER_AMP:e}]）"
                )
            }
            Self::MissingRequiredStage { stage } => {
                write!(f, "缺少必需的防护阶段配置：{}", stage.label())
            }
            Self::ConsecutiveSubnormalsExceeded { observed, limit } => {
                write!(
                    f,
                    "连续非规格化采样点数量超过上限：观测 {observed}，上限 {limit}"
                )
            }
            Self::StageOverrideInvalid { stage, threshold } => {
                write!(f, "阶段 {} 的覆盖阈值无效：{threshold:e}", stage.label())
            }
        }
    }
}

impl std::error::Error for DenormalGuardError {}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalPolicySpec {
    pub precision: FloatPrecision,
    pub mode: DenormalMode,
    pub dither_waveform: DitherWaveform,
    pub sample_rate_hz: u32,
    pub flush_threshold: f64,
    pub dither_amplitude: f64,
    pub max_consecutive_subnormals: u64,
    pub cpu_profile: CpuArchProfile,
    pub enabled_stages: BTreeSet<GuardStage>,
    pub stage_thresholds: BTreeMap<GuardStage, f64>,
}

impl DenormalPolicySpec {
    pub fn recommended(precision: FloatPrecision, sample_rate_hz: u32) -> Self {
        let mut enabled_stages = BTreeSet::new();
        enabled_stages.insert(GuardStage::EngineInit);
        enabled_stages.insert(GuardStage::AudioBlockEntry);
        enabled_stages.insert(GuardStage::FeedbackLoopReturn);
        enabled_stages.insert(GuardStage::FilterStateUpdate);
        enabled_stages.insert(GuardStage::MeterEnvelopeDecay);

        let mut stage_thresholds = BTreeMap::new();
        let base_threshold = precision.default_flush_threshold();
        stage_thresholds.insert(GuardStage::FeedbackLoopReturn, base_threshold * 10.0);
        stage_thresholds.insert(GuardStage::MeterEnvelopeDecay, base_threshold * 100.0);

        Self {
            precision,
            mode: DenormalMode::AdaptiveAntiDenormal,
            dither_waveform: DitherWaveform::AlternatingSquare,
            sample_rate_hz,
            flush_threshold: base_threshold,
            dither_amplitude: precision.default_dither_amplitude(),
            max_consecutive_subnormals: 64,
            cpu_profile: CpuArchProfile::X86Sse,
            enabled_stages,
            stage_thresholds,
        }
    }

    pub fn validate(&self) -> Result<(), DenormalGuardError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(DenormalGuardError::InvalidSampleRate {
                hz: self.sample_rate_hz,
            });
        }
        if !self.flush_threshold.is_finite() {
            return Err(DenormalGuardError::NonFiniteValue {
                field: "flush_threshold",
            });
        }
        let min_normal = self.precision.min_normal();
        if self.flush_threshold <= 0.0 || self.flush_threshold < min_normal {
            return Err(DenormalGuardError::InvalidThreshold {
                threshold: self.flush_threshold,
                min_normal,
            });
        }
        if !self.dither_amplitude.is_finite() {
            return Err(DenormalGuardError::NonFiniteValue {
                field: "dither_amplitude",
            });
        }
        if self.dither_amplitude < 0.0 || self.dither_amplitude > MAX_ALLOWED_DITHER_AMP {
            return Err(DenormalGuardError::DitherAmplitudeOutOfRange {
                amplitude: self.dither_amplitude,
            });
        }
        if self.mode != DenormalMode::Disabled
            && !self.enabled_stages.contains(&GuardStage::AudioBlockEntry)
        {
            return Err(DenormalGuardError::MissingRequiredStage {
                stage: GuardStage::AudioBlockEntry,
            });
        }
        for (stage, threshold) in &self.stage_thresholds {
            if !threshold.is_finite() || *threshold <= 0.0 || *threshold < min_normal {
                return Err(DenormalGuardError::StageOverrideInvalid {
                    stage: *stage,
                    threshold: *threshold,
                });
            }
        }
        Ok(())
    }

    pub fn threshold_for_stage(&self, stage: GuardStage) -> f64 {
        self.stage_thresholds
            .get(&stage)
            .copied()
            .unwrap_or(self.flush_threshold)
    }

    pub fn dither_floor_db(&self) -> f64 {
        if self.dither_amplitude <= 0.0 {
            return f64::NEG_INFINITY;
        }
        20.0 * self.dither_amplitude.log10()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DenormalSampleStats {
    pub total_samples: u64,
    pub subnormal_detected: u64,
    pub flushed_to_zero: u64,
    pub dither_injected: u64,
    pub non_finite_sanitized: u64,
    pub current_subnormal_streak: u64,
    pub max_subnormal_streak: u64,
    pub peak_abs_input: f64,
    pub peak_abs_output: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DitherEmitter {
    waveform: DitherWaveform,
    amplitude: f64,
    state: u64,
    phase_positive: bool,
}

impl DitherEmitter {
    pub fn new(waveform: DitherWaveform, amplitude: f64, seed: u64) -> Self {
        let safe_seed = if seed == 0 {
            0x9E37_79B9_7F4A_7C15
        } else {
            seed
        };
        Self {
            waveform,
            amplitude,
            state: safe_seed,
            phase_positive: true,
        }
    }

    fn next_unit_signed(&mut self) -> f64 {
        self.state = self
            .state
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_INCREMENT);
        let shifted = (self.state >> 11) as f64;
        let norm = shifted / ((1_u64 << 53) as f64);
        norm * 2.0 - 1.0
    }

    pub fn next_sample(&mut self) -> f64 {
        if self.amplitude <= 0.0 || !self.amplitude.is_finite() {
            return 0.0;
        }
        match self.waveform {
            DitherWaveform::DcOffset => self.amplitude,
            DitherWaveform::AlternatingSquare => {
                let sign = if self.phase_positive { 1.0 } else { -1.0 };
                self.phase_positive = !self.phase_positive;
                sign * self.amplitude
            }
            DitherWaveform::WhiteNoiseLcg => self.next_unit_signed() * self.amplitude,
            DitherWaveform::TriangularPdf => {
                let a = self.next_unit_signed();
                let b = self.next_unit_signed();
                0.5 * (a + b) * self.amplitude
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DenormalAuditReport {
    pub risk_level: RiskLevel,
    pub dither_floor_db: f64,
    pub hardware_assisted: bool,
    pub total_samples: u64,
    pub subnormal_ratio: f64,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DenormalGuardProcessor {
    policy: DenormalPolicySpec,
    dither: DitherEmitter,
    stats: DenormalSampleStats,
}

impl DenormalGuardProcessor {
    pub fn new(policy: DenormalPolicySpec, seed: u64) -> Result<Self, DenormalGuardError> {
        policy.validate()?;
        let dither = DitherEmitter::new(policy.dither_waveform, policy.dither_amplitude, seed);
        Ok(Self {
            policy,
            dither,
            stats: DenormalSampleStats::default(),
        })
    }

    pub fn policy(&self) -> &DenormalPolicySpec {
        &self.policy
    }

    pub fn stats(&self) -> &DenormalSampleStats {
        &self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = DenormalSampleStats::default();
    }

    fn is_denormal_value(&self, value: f64) -> bool {
        match self.policy.precision {
            FloatPrecision::F32 => (value as f32).is_subnormal(),
            FloatPrecision::F64 => value.is_subnormal(),
        }
    }

    pub fn process_sample(&mut self, stage: GuardStage, sample: f64) -> f64 {
        self.stats.total_samples = self.stats.total_samples.saturating_add(1);

        if !sample.is_finite() {
            self.stats.non_finite_sanitized = self.stats.non_finite_sanitized.saturating_add(1);
            self.stats.current_subnormal_streak = 0;
            return 0.0;
        }

        let abs_in = sample.abs();
        if abs_in > self.stats.peak_abs_input {
            self.stats.peak_abs_input = abs_in;
        }

        let stage_active = self.policy.enabled_stages.contains(&stage);
        let threshold = self.policy.threshold_for_stage(stage);
        let is_sub = self.is_denormal_value(sample);

        if is_sub {
            self.stats.subnormal_detected = self.stats.subnormal_detected.saturating_add(1);
            self.stats.current_subnormal_streak =
                self.stats.current_subnormal_streak.saturating_add(1);
            if self.stats.current_subnormal_streak > self.stats.max_subnormal_streak {
                self.stats.max_subnormal_streak = self.stats.current_subnormal_streak;
            }
        } else {
            self.stats.current_subnormal_streak = 0;
        }

        if !stage_active || self.policy.mode == DenormalMode::Disabled {
            if abs_in > self.stats.peak_abs_output {
                self.stats.peak_abs_output = abs_in;
            }
            return sample;
        }

        let mut out = sample;
        if self.policy.mode.enables_daz() && (is_sub || (abs_in > 0.0 && abs_in < threshold)) {
            out = 0.0;
            self.stats.flushed_to_zero = self.stats.flushed_to_zero.saturating_add(1);
        }

        if self.policy.mode.injects_dither()
            && matches!(
                stage,
                GuardStage::FeedbackLoopReturn | GuardStage::FilterStateUpdate
            )
        {
            out += self.dither.next_sample();
            self.stats.dither_injected = self.stats.dither_injected.saturating_add(1);
        }

        if self.policy.mode.enables_ftz() {
            let abs_out = out.abs();
            if self.is_denormal_value(out)
                || (abs_out > 0.0 && abs_out < threshold && !self.policy.mode.injects_dither())
            {
                out = 0.0;
                self.stats.flushed_to_zero = self.stats.flushed_to_zero.saturating_add(1);
            }
        }

        let final_abs = out.abs();
        if final_abs > self.stats.peak_abs_output {
            self.stats.peak_abs_output = final_abs;
        }
        out
    }

    pub fn process_block_in_place(&mut self, stage: GuardStage, buffer: &mut [f64]) {
        for slot in buffer.iter_mut() {
            *slot = self.process_sample(stage, *slot);
        }
    }

    pub fn check_streak_limit(&self) -> Result<(), DenormalGuardError> {
        if self.stats.max_subnormal_streak > self.policy.max_consecutive_subnormals {
            return Err(DenormalGuardError::ConsecutiveSubnormalsExceeded {
                observed: self.stats.max_subnormal_streak,
                limit: self.policy.max_consecutive_subnormals,
            });
        }
        Ok(())
    }

    pub fn audit_report(&self) -> DenormalAuditReport {
        let mut diagnostics = Vec::new();
        let hardware_assisted = self.policy.cpu_profile.supports_hardware_ftz_daz();
        let dither_floor_db = self.policy.dither_floor_db();
        let total = self.stats.total_samples;
        let subnormal_ratio = if total == 0 {
            0.0
        } else {
            self.stats.subnormal_detected as f64 / total as f64
        };

        let risk_level = if self.policy.mode == DenormalMode::Disabled
            || (!hardware_assisted && self.stats.subnormal_detected > 0)
            || self.stats.max_subnormal_streak > self.policy.max_consecutive_subnormals
        {
            RiskLevel::Critical
        } else if self.stats.non_finite_sanitized > 0 || subnormal_ratio > 0.05 {
            RiskLevel::Elevated
        } else {
            RiskLevel::Low
        };

        if self.policy.mode == DenormalMode::Disabled {
            diagnostics.push("非规格化浮点防护处于禁用状态，存在实时线程尖峰风险。".to_string());
        }
        if !hardware_assisted {
            diagnostics.push(format!(
                "当前架构 {} 缺少硬件 DAZ/FTZ 支持，建议启用软件刷新与防非规格化抖动。",
                self.policy.cpu_profile.label()
            ));
        }
        if self.stats.non_finite_sanitized > 0 {
            diagnostics.push(format!(
                "已净化 {} 个非有限浮点采样点。",
                self.stats.non_finite_sanitized
            ));
        }
        if self.stats.max_subnormal_streak > self.policy.max_consecutive_subnormals {
            diagnostics.push(format!(
                "连续非规格化采样点峰值 {} 超过规范上限 {}。",
                self.stats.max_subnormal_streak, self.policy.max_consecutive_subnormals
            ));
        }
        if diagnostics.is_empty() {
            diagnostics.push(format!(
                "防护规范合规（精度：{}，模式已启用）。",
                self.policy.precision.label()
            ));
        }

        DenormalAuditReport {
            risk_level,
            dither_floor_db,
            hardware_assisted,
            total_samples: total,
            subnormal_ratio,
            diagnostics,
        }
    }
}

#[cfg(test)]
mod tests;
