use core::f64::consts::{FRAC_PI_2, PI};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_DECLICK_MICRO_FADE_MS: f64 = 2.5;
const MIN_DECLICK_MICRO_FADE_MS: f64 = 0.25;
const MAX_DECLICK_MICRO_FADE_MS: f64 = 25.0;
const DEFAULT_DECLICK_JUMP_THRESHOLD: f64 = 0.015;
const DEFAULT_PHASE_WARN_THRESHOLD: f64 = -0.35;
const DEFAULT_PHASE_CRITICAL_THRESHOLD: f64 = -0.70;
const DEFAULT_PHASE_MIN_RMS: f64 = 1.0e-5;
const MIN_ASYMMETRIC_EXPONENT: f64 = 0.25;
const MAX_ASYMMETRIC_EXPONENT: f64 = 6.0;
const DEFAULT_MIN_CLIP_BODY_SAMPLES: u64 = 64;
const EQUAL_POWER_EPSILON: f64 = 1.0e-6;

fn check_range(
    section_zh: &'static str,
    name_zh: &str,
    val: f64,
    min: f64,
    max: f64,
) -> Result<(), SpliceGuardError> {
    if !val.is_finite() || !(min..=max).contains(&val) {
        return Err(SpliceGuardError::InvalidConfig(
            section_zh,
            format!("{} {} 超出允许范围 [{}, {}]", name_zh, val, min, max),
        ));
    }
    Ok(())
}

pub fn equal_power_tolerance() -> f64 {
    EQUAL_POWER_EPSILON
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CrossfadeCurveKind {
    Linear,
    EqualPower,
    SCurve,
    LogExpAsymmetric { out_exponent: f64, in_exponent: f64 },
}

impl CrossfadeCurveKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Linear => "线性等增益",
            Self::EqualPower => "正余弦等功率",
            Self::SCurve => "余弦S型平滑",
            Self::LogExpAsymmetric { .. } => "对数指数不对称",
        }
    }

    pub fn validate(&self) -> Result<(), SpliceGuardError> {
        let Self::LogExpAsymmetric {
            out_exponent,
            in_exponent,
        } = self
        else {
            return Ok(());
        };
        let range = MIN_ASYMMETRIC_EXPONENT..=MAX_ASYMMETRIC_EXPONENT;
        for (name, val) in [("淡出指数", out_exponent), ("淡入指数", in_exponent)] {
            if !val.is_finite() || !range.contains(val) {
                return Err(SpliceGuardError::InvalidCurveParameter(format!(
                    "{} {} 超出允许范围 [{}, {}]",
                    name, val, MIN_ASYMMETRIC_EXPONENT, MAX_ASYMMETRIC_EXPONENT
                )));
            }
        }
        Ok(())
    }

    pub fn evaluate_gains(&self, progress: f64) -> Result<CrossfadeGainPair, SpliceGuardError> {
        self.validate()?;
        if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
            return Err(SpliceGuardError::InvalidProgress(progress));
        }
        let (fade_out_gain, fade_in_gain) = match self {
            Self::Linear => (1.0 - progress, progress),
            Self::EqualPower => {
                let angle = progress * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let s = 0.5 - 0.5 * (PI * progress).cos();
                (1.0 - s, s)
            }
            Self::LogExpAsymmetric {
                out_exponent,
                in_exponent,
            } => (
                if progress >= 1.0 {
                    0.0
                } else {
                    (1.0 - progress).powf(*out_exponent)
                },
                if progress <= 0.0 {
                    0.0
                } else {
                    progress.powf(*in_exponent)
                },
            ),
        };
        Ok(CrossfadeGainPair {
            fade_out_gain,
            fade_in_gain,
        })
    }

    pub fn power_sum_at(&self, progress: f64) -> Result<f64, SpliceGuardError> {
        Ok(self.evaluate_gains(progress)?.power_sum())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub fade_out_gain: f64,
    pub fade_in_gain: f64,
}

impl CrossfadeGainPair {
    pub fn amplitude_sum(&self) -> f64 {
        self.fade_out_gain + self.fade_in_gain
    }

    pub fn power_sum(&self) -> f64 {
        self.fade_out_gain * self.fade_out_gain + self.fade_in_gain * self.fade_in_gain
    }

    pub fn power_deviation_db(&self) -> f64 {
        10.0 * self.power_sum().max(1.0e-12).log10()
    }

    pub fn mix_sample(&self, outgoing: f64, incoming: f64) -> f64 {
        outgoing * self.fade_out_gain + incoming * self.fade_in_gain
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CrossfadeAlignment {
    Symmetric,
    PreSplice,
    PostSplice,
    Weighted { pre_ratio: f64 },
}

impl CrossfadeAlignment {
    pub fn validate(&self) -> Result<(), SpliceGuardError> {
        if let Self::Weighted { pre_ratio } = self {
            if !pre_ratio.is_finite() || !(0.0..=1.0).contains(pre_ratio) {
                return Err(SpliceGuardError::InvalidAlignmentRatio(*pre_ratio));
            }
        }
        Ok(())
    }

    pub fn split_lengths(&self, total_samples: u64) -> Result<(u64, u64), SpliceGuardError> {
        self.validate()?;
        Ok(match self {
            Self::Symmetric => (total_samples / 2, total_samples - total_samples / 2),
            Self::PreSplice => (total_samples, 0),
            Self::PostSplice => (0, total_samples),
            Self::Weighted { pre_ratio } => {
                let pre = (((total_samples as f64) * (*pre_ratio)).round().max(0.0) as u64)
                    .min(total_samples);
                (pre, total_samples - pre)
            }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleShortagePolicy {
    AutoShrink,
    AsymmetricShift,
    TruncateToAvailable,
    StrictReject,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeclickPolicy {
    pub enabled: bool,
    pub micro_fade_ms: f64,
    pub boundary_jump_threshold: f64,
    pub apply_when_crossfade_zero: bool,
    pub apply_on_truncated_edge: bool,
}

impl DeclickPolicy {
    pub fn default_spec() -> Self {
        Self {
            enabled: true,
            micro_fade_ms: DEFAULT_DECLICK_MICRO_FADE_MS,
            boundary_jump_threshold: DEFAULT_DECLICK_JUMP_THRESHOLD,
            apply_when_crossfade_zero: true,
            apply_on_truncated_edge: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpliceGuardError> {
        check_range(
            "自动防爆音微淡化",
            "微淡化时长(毫秒)",
            self.micro_fade_ms,
            MIN_DECLICK_MICRO_FADE_MS,
            MAX_DECLICK_MICRO_FADE_MS,
        )?;
        check_range(
            "自动防爆音微淡化",
            "边界跳变阈值",
            self.boundary_jump_threshold,
            0.0,
            2.0,
        )
    }

    pub fn micro_fade_samples(&self, sample_rate_hz: u32) -> u64 {
        (((sample_rate_hz as f64) * self.micro_fade_ms / 1000.0).ceil()).max(1.0) as u64
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseCheckConfig {
    pub warn_threshold: f64,
    pub critical_threshold: f64,
    pub min_rms_energy: f64,
    pub recommend_linear_on_anti_phase: bool,
}

impl PhaseCheckConfig {
    pub fn default_spec() -> Self {
        Self {
            warn_threshold: DEFAULT_PHASE_WARN_THRESHOLD,
            critical_threshold: DEFAULT_PHASE_CRITICAL_THRESHOLD,
            min_rms_energy: DEFAULT_PHASE_MIN_RMS,
            recommend_linear_on_anti_phase: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpliceGuardError> {
        check_range(
            "相位相关性预检",
            "相位告警阈值",
            self.warn_threshold,
            -1.0,
            1.0,
        )?;
        check_range(
            "相位相关性预检",
            "严重反相阈值",
            self.critical_threshold,
            -1.0,
            1.0,
        )?;
        if self.critical_threshold > self.warn_threshold {
            return Err(SpliceGuardError::InvalidConfig(
                "相位相关性预检",
                format!(
                    "严重反相阈值 {} 不得高于告警阈值 {}",
                    self.critical_threshold, self.warn_threshold
                ),
            ));
        }
        if !self.min_rms_energy.is_finite() || self.min_rms_energy < 0.0 {
            return Err(SpliceGuardError::InvalidConfig(
                "相位相关性预检",
                format!(
                    "最小有效均方根底噪 {} 无效，必须为非负有限值",
                    self.min_rms_energy
                ),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpliceGuardConfig {
    pub sample_rate_hz: u32,
    pub min_clip_body_samples: u64,
    pub handle_policy: HandleShortagePolicy,
    pub declick: DeclickPolicy,
    pub phase_check: PhaseCheckConfig,
    pub allow_zero_length_butt_splice: bool,
}

impl SpliceGuardConfig {
    pub fn default_spec() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            min_clip_body_samples: DEFAULT_MIN_CLIP_BODY_SAMPLES,
            handle_policy: HandleShortagePolicy::AutoShrink,
            declick: DeclickPolicy::default_spec(),
            phase_check: PhaseCheckConfig::default_spec(),
            allow_zero_length_butt_splice: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpliceGuardError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(SpliceGuardError::InvalidSampleRate(self.sample_rate_hz));
        }
        self.declick.validate()?;
        self.phase_check.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineAudioClip {
    pub clip_id: String,
    pub track_id: String,
    pub timeline_start_sample: u64,
    pub timeline_end_sample: u64,
    pub head_handle_samples: u64,
    pub tail_handle_samples: u64,
    pub start_boundary_amplitude: f64,
    pub end_boundary_amplitude: f64,
    pub tail_preview_samples: Vec<f64>,
    pub head_preview_samples: Vec<f64>,
}

impl TimelineAudioClip {
    pub fn duration_samples(&self) -> u64 {
        self.timeline_end_sample
            .saturating_sub(self.timeline_start_sample)
    }

    pub fn validate(&self) -> Result<(), SpliceGuardError> {
        if self.clip_id.trim().is_empty() || self.timeline_end_sample <= self.timeline_start_sample
        {
            let clip_id = if self.clip_id.trim().is_empty() {
                "空片段标识".to_string()
            } else {
                self.clip_id.clone()
            };
            return Err(SpliceGuardError::InvalidClipBounds(
                clip_id,
                self.timeline_start_sample,
                self.timeline_end_sample,
            ));
        }
        let finite = self.start_boundary_amplitude.is_finite()
            && self.end_boundary_amplitude.is_finite()
            && self.tail_preview_samples.iter().all(|s| s.is_finite())
            && self.head_preview_samples.iter().all(|s| s.is_finite());
        if !finite {
            return Err(SpliceGuardError::NonFiniteAmplitude(self.clip_id.clone()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpliceCrossfadeRequest {
    pub splice_id: String,
    pub track_id: String,
    pub outgoing_clip_id: String,
    pub incoming_clip_id: String,
    pub requested_length_samples: u64,
    pub curve: CrossfadeCurveKind,
    pub alignment: CrossfadeAlignment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarginLimitingSide {
    IncomingHeadHandle,
    OutgoingTailHandle,
    OutgoingClipBody,
    IncomingClipBody,
    BothSides,
}

impl MarginLimitingSide {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::IncomingHeadHandle => "入片段头部句柄余量不足",
            Self::OutgoingTailHandle => "出片段尾部句柄余量不足",
            Self::OutgoingClipBody => "出片段本体最小安全长度受限",
            Self::IncomingClipBody => "入片段本体最小安全长度受限",
            Self::BothSides => "前后两侧余量均受限",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleAdjustmentOutcome {
    FullRequested,
    ShiftedToPreserveLength {
        pre_samples: u64,
        post_samples: u64,
    },
    ShrunkToMargin {
        requested_samples: u64,
        resolved_samples: u64,
        limiting_side: MarginLimitingSide,
    },
    TruncatedToMargin {
        requested_samples: u64,
        resolved_samples: u64,
        limiting_side: MarginLimitingSide,
    },
    ButtSpliceProtected,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeclickActivation {
    pub applied: bool,
    pub fade_out_micro_samples: u64,
    pub fade_in_micro_samples: u64,
    pub detected_boundary_jump: f64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseSeverity {
    InPhase,
    MildCancellationRisk,
    SevereAntiPhase,
    InsufficientSignal,
}

impl PhaseSeverity {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::InPhase => "相位安全",
            Self::MildCancellationRisk => "轻度反相抵消风险",
            Self::SevereAntiPhase => "严重反相抵消告警",
            Self::InsufficientSignal => "有效信号不足跳过相位判定",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseCorrelationReport {
    pub correlation: f64,
    pub outgoing_rms: f64,
    pub incoming_rms: f64,
    pub analyzed_samples: usize,
    pub severity: PhaseSeverity,
    pub recommended_action_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticCode {
    HandleMarginAdjusted,
    HandleMarginTruncated,
    DeclickMicroFadeInjected,
    PhaseCancellationWarning,
    PhaseCancellationCritical,
    CrossfadeIntervalOverlap,
    ClipBodyExhausted,
    ButtSpliceWithoutDeclick,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpliceDiagnostic {
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub splice_id: String,
    pub track_id: String,
    pub message_zh: String,
}

fn make_diag(
    code: DiagnosticCode,
    severity: DiagnosticSeverity,
    splice_id: &str,
    track_id: &str,
    message_zh: String,
) -> SpliceDiagnostic {
    SpliceDiagnostic {
        code,
        severity,
        splice_id: splice_id.to_string(),
        track_id: track_id.to_string(),
        message_zh,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedCrossfadeSpan {
    pub splice_id: String,
    pub track_id: String,
    pub outgoing_clip_id: String,
    pub incoming_clip_id: String,
    pub splice_point_sample: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub pre_samples: u64,
    pub post_samples: u64,
    pub curve: CrossfadeCurveKind,
    pub alignment: CrossfadeAlignment,
    pub handle_outcome: HandleAdjustmentOutcome,
    pub declick: DeclickActivation,
    pub phase_report: PhaseCorrelationReport,
    pub diagnostics: Vec<SpliceDiagnostic>,
}

impl ResolvedCrossfadeSpan {
    pub fn total_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn overlaps_with(&self, other: &Self) -> bool {
        self.track_id == other.track_id
            && self.total_samples() > 0
            && other.total_samples() > 0
            && self.start_sample < other.end_sample
            && other.start_sample < self.end_sample
    }

    pub fn overlap_samples(&self, other: &Self) -> u64 {
        if !self.overlaps_with(other) {
            return 0;
        }
        self.end_sample
            .min(other.end_sample)
            .saturating_sub(self.start_sample.max(other.start_sample))
    }

    pub fn sample_gain_table(
        &self,
        steps: usize,
    ) -> Result<Vec<CrossfadeGainPair>, SpliceGuardError> {
        if steps == 0 {
            return Ok(Vec::new());
        }
        if steps == 1 {
            return Ok(vec![self.curve.evaluate_gains(0.5)?]);
        }
        let denom = (steps - 1) as f64;
        (0..steps)
            .map(|i| self.curve.evaluate_gains((i as f64) / denom))
            .collect()
    }

    pub fn render_crossfade_window(
        &self,
        outgoing_window: &[f64],
        incoming_window: &[f64],
    ) -> Result<Vec<f64>, SpliceGuardError> {
        let expected = self.total_samples() as usize;
        if outgoing_window.len() != expected || incoming_window.len() != expected {
            return Err(SpliceGuardError::WindowLengthMismatch(
                expected,
                outgoing_window.len(),
                incoming_window.len(),
            ));
        }
        if expected == 0 {
            return Ok(Vec::new());
        }
        let gains = self.sample_gain_table(expected)?;
        let mut output = Vec::with_capacity(expected);
        for i in 0..expected {
            let (o, n) = (outgoing_window[i], incoming_window[i]);
            if !o.is_finite() || !n.is_finite() {
                return Err(SpliceGuardError::NonFiniteAmplitude(self.splice_id.clone()));
            }
            output.push(gains[i].mix_sample(o, n));
        }
        Ok(output)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapConflict {
    pub track_id: String,
    pub earlier_splice_id: String,
    pub later_splice_id: String,
    pub earlier_end_sample: u64,
    pub later_start_sample: u64,
    pub overlap_samples: u64,
    pub message_zh: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackSpliceSummary {
    pub track_id: String,
    pub total_splices: usize,
    pub adjusted_count: usize,
    pub declick_protected_count: usize,
    pub anti_phase_warning_count: usize,
    pub overlap_conflict_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchSpliceAuditReport {
    pub resolved_spans: Vec<ResolvedCrossfadeSpan>,
    pub overlap_conflicts: Vec<OverlapConflict>,
    pub diagnostics: Vec<SpliceDiagnostic>,
    pub track_summaries: BTreeMap<String, TrackSpliceSummary>,
    pub curve_distribution: BTreeMap<String, usize>,
    pub affected_tracks: BTreeSet<String>,
    pub render_safe: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpliceGuardError {
    InvalidSampleRate(u32),
    InvalidCurveParameter(String),
    InvalidAlignmentRatio(f64),
    InvalidProgress(f64),
    InvalidConfig(&'static str, String),
    InvalidClipBounds(String, u64, u64),
    NonFiniteAmplitude(String),
    DuplicateClipId(String),
    DuplicateSpliceId(String),
    ClipNotFound(String, String),
    TrackMismatch(String, String, String),
    ClipsNotAdjacent(String, u64, u64),
    InsufficientHandleMargin(String, u64, u64, u64, u64),
    ZeroLengthSpliceForbidden(String),
    WindowLengthMismatch(usize, usize, usize),
}

impl fmt::Display for SpliceGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(hz) => {
                write!(
                    f,
                    "采样率 {} 赫兹超出允许范围 [{}, {}]",
                    hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidCurveParameter(detail) => write!(f, "交叉淡化曲线参数无效：{}", detail),
            Self::InvalidAlignmentRatio(r) => {
                write!(f, "交叉区间前偏比例 {} 无效，必须位于 [0.0, 1.0]", r)
            }
            Self::InvalidProgress(p) => write!(f, "归一化进度值 {} 无效，必须位于 [0.0, 1.0]", p),
            Self::InvalidConfig(sec, detail) => write!(f, "{}配置无效：{}", sec, detail),
            Self::InvalidClipBounds(id, s, e) => {
                write!(
                    f,
                    "音频片段 {} 的时间轴范围 [{}, {}) 非法，结束采样点必须大于起始采样点",
                    id, s, e
                )
            }
            Self::NonFiniteAmplitude(id) => {
                write!(f, "音频片段或拼接点 {} 包含非有限振幅采样值", id)
            }
            Self::DuplicateClipId(id) => write!(f, "存在重复的音频片段标识：{}", id),
            Self::DuplicateSpliceId(id) => write!(f, "存在重复的拼接点标识：{}", id),
            Self::ClipNotFound(sp, clip) => {
                write!(f, "拼接点 {} 引用的音频片段 {} 不存在", sp, clip)
            }
            Self::TrackMismatch(sp, exp, act) => {
                write!(
                    f,
                    "拼接点 {} 轨道不一致：期望轨道 {}，实际轨道 {}",
                    sp, exp, act
                )
            }
            Self::ClipsNotAdjacent(sp, out_end, in_start) => {
                write!(
                    f,
                    "拼接点 {} 的前后片段未首尾相邻：出片段结束于 {}，入片段起始于 {}",
                    sp, out_end, in_start
                )
            }
            Self::InsufficientHandleMargin(sp, rp, ap, rpo, apo) => write!(
                f,
                "拼接点 {} 源素材句柄余量不足：前段请求 {} 采样（可用 {}），后段请求 {} 采样（可用 {}）",
                sp, rp, ap, rpo, apo
            ),
            Self::ZeroLengthSpliceForbidden(sp) => {
                write!(f, "拼接点 {} 当前配置禁止零长度硬接", sp)
            }
            Self::WindowLengthMismatch(exp, out_l, in_l) => write!(
                f,
                "交叉淡化渲染窗口长度不匹配：期望 {} 采样，出片段 {} 采样，入片段 {} 采样",
                exp, out_l, in_l
            ),
        }
    }
}

impl std::error::Error for SpliceGuardError {}

pub fn compute_phase_correlation(
    outgoing_window: &[f64],
    incoming_window: &[f64],
    config: &PhaseCheckConfig,
) -> Result<PhaseCorrelationReport, SpliceGuardError> {
    config.validate()?;
    let n = outgoing_window.len().min(incoming_window.len());
    let (mut dot, mut sq_out, mut sq_in) = (0.0, 0.0, 0.0);
    for (&a, &b) in outgoing_window.iter().zip(incoming_window.iter()) {
        if !a.is_finite() || !b.is_finite() {
            return Err(SpliceGuardError::NonFiniteAmplitude(
                "相位预检窗口".to_string(),
            ));
        }
        dot += a * b;
        sq_out += a * a;
        sq_in += b * b;
    }
    let (outgoing_rms, incoming_rms) = if n == 0 {
        (0.0, 0.0)
    } else {
        ((sq_out / n as f64).sqrt(), (sq_in / n as f64).sqrt())
    };
    let (correlation, severity, advice) = if n == 0 {
        (
            0.0,
            PhaseSeverity::InsufficientSignal,
            "未提供相位预检窗口采样，已跳过反相抵消检测",
        )
    } else if outgoing_rms < config.min_rms_energy || incoming_rms < config.min_rms_energy {
        (
            0.0,
            PhaseSeverity::InsufficientSignal,
            "交叉边界能量低于有效静音底噪，跳过反相抵消告警",
        )
    } else {
        let denom = (sq_out * sq_in).sqrt();
        let corr = if denom <= 0.0 {
            0.0
        } else {
            (dot / denom).clamp(-1.0, 1.0)
        };
        if corr <= config.critical_threshold {
            let msg = if config.recommend_linear_on_anti_phase {
                "检测到严重反相抵消，建议反转入片段极性、微调拼接点相位对齐或改用线性等增益淡化"
            } else {
                "检测到严重反相抵消，建议反转入片段极性或重新对齐过零相位"
            };
            (corr, PhaseSeverity::SevereAntiPhase, msg)
        } else if corr <= config.warn_threshold {
            let msg = if config.recommend_linear_on_anti_phase {
                "检测到轻度反相抵消风险，建议复核重叠区音量凹陷并评估改用线性等增益曲线"
            } else {
                "检测到轻度反相抵消风险，建议试听交叉过渡区间能量变化"
            };
            (corr, PhaseSeverity::MildCancellationRisk, msg)
        } else {
            (
                corr,
                PhaseSeverity::InPhase,
                "前后片段相位相关性良好，可直接使用等功率交叉淡化",
            )
        }
    };
    Ok(PhaseCorrelationReport {
        correlation,
        outgoing_rms,
        incoming_rms,
        analyzed_samples: n,
        severity,
        recommended_action_zh: advice.to_string(),
    })
}

pub fn evaluate_declick_protection(
    outgoing: &TimelineAudioClip,
    incoming: &TimelineAudioClip,
    resolved_crossfade_samples: u64,
    was_truncated: bool,
    sample_rate_hz: u32,
    policy: &DeclickPolicy,
) -> Result<DeclickActivation, SpliceGuardError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SpliceGuardError::InvalidSampleRate(sample_rate_hz));
    }
    policy.validate()?;
    outgoing.validate()?;
    incoming.validate()?;

    let jump = (outgoing.end_boundary_amplitude - incoming.start_boundary_amplitude)
        .abs()
        .max(outgoing.end_boundary_amplitude.abs())
        .max(incoming.start_boundary_amplitude.abs());
    let target = policy.micro_fade_samples(sample_rate_hz);
    let need_zero = policy.enabled
        && resolved_crossfade_samples == 0
        && policy.apply_when_crossfade_zero
        && jump >= policy.boundary_jump_threshold;
    let need_trunc = policy.enabled && was_truncated && policy.apply_on_truncated_edge;
    let need_short = policy.enabled
        && resolved_crossfade_samples > 0
        && resolved_crossfade_samples < target
        && jump >= policy.boundary_jump_threshold;

    let (applied, fade_out_micro_samples, fade_in_micro_samples, reason_zh) =
        if need_zero || need_trunc || need_short {
            let msg = if need_zero {
                format!(
                    "零长度硬接边界存在 {:.4} 电平跳变，已注入前后防爆音微淡化",
                    jump
                )
            } else if need_trunc {
                "句柄余量不足导致交叉区间被截断，已对边缘注入防爆音微淡化保护".to_string()
            } else {
                format!(
                    "交叉淡化长度短于微淡化阈值且边界跳变为 {:.4}，已启用防爆音微淡化兜底",
                    jump
                )
            };
            (
                true,
                target.min((outgoing.duration_samples() / 2).max(1)),
                target.min((incoming.duration_samples() / 2).max(1)),
                msg,
            )
        } else if !policy.enabled {
            (false, 0, 0, "自动防爆音微淡化保护已关闭".to_string())
        } else {
            (
                false,
                0,
                0,
                "交叉淡化区间已具备足够平滑长度，无需额外微淡化".to_string(),
            )
        };
    Ok(DeclickActivation {
        applied,
        fade_out_micro_samples,
        fade_in_micro_samples,
        detected_boundary_jump: jump,
        reason_zh,
    })
}

fn resolve_handle_bounds(
    request: &SpliceCrossfadeRequest,
    req_pre: u64,
    req_post: u64,
    max_pre: u64,
    max_post: u64,
    side: MarginLimitingSide,
    policy: HandleShortagePolicy,
    diagnostics: &mut Vec<SpliceDiagnostic>,
) -> Result<(u64, u64, HandleAdjustmentOutcome, bool), SpliceGuardError> {
    let req_total = request.requested_length_samples;
    let (pre, post, outcome, truncated, code, sev, verb) = match policy {
        HandleShortagePolicy::StrictReject => {
            return Err(SpliceGuardError::InsufficientHandleMargin(
                request.splice_id.clone(),
                req_pre,
                max_pre,
                req_post,
                max_post,
            ));
        }
        HandleShortagePolicy::AutoShrink => {
            let (pre, post) = if req_pre > 0 && req_post > 0 {
                let scale = ((max_pre as f64) / (req_pre as f64))
                    .min((max_post as f64) / (req_post as f64))
                    .clamp(0.0, 1.0);
                (
                    (((req_pre as f64) * scale).floor() as u64).min(max_pre),
                    (((req_post as f64) * scale).floor() as u64).min(max_post),
                )
            } else {
                (req_pre.min(max_pre), req_post.min(max_post))
            };
            let out = HandleAdjustmentOutcome::ShrunkToMargin {
                requested_samples: req_total,
                resolved_samples: pre + post,
                limiting_side: side,
            };
            (
                pre,
                post,
                out,
                false,
                DiagnosticCode::HandleMarginAdjusted,
                DiagnosticSeverity::Warning,
                "已按等比收缩",
            )
        }
        HandleShortagePolicy::AsymmetricShift => {
            let (mut pre, mut post) = (req_pre.min(max_pre), req_post.min(max_post));
            let rem = req_total.saturating_sub(pre + post);
            let add_pre = max_pre.saturating_sub(pre).min(rem);
            pre += add_pre;
            post += max_post.saturating_sub(post).min(rem - add_pre);
            let total = pre + post;
            let (out, sev, verb) = if total == req_total {
                (
                    HandleAdjustmentOutcome::ShiftedToPreserveLength {
                        pre_samples: pre,
                        post_samples: post,
                    },
                    DiagnosticSeverity::Info,
                    "已非对称平移保长",
                )
            } else {
                (
                    HandleAdjustmentOutcome::ShrunkToMargin {
                        requested_samples: req_total,
                        resolved_samples: total,
                        limiting_side: side,
                    },
                    DiagnosticSeverity::Warning,
                    "非对称平移后仍不足并收缩",
                )
            };
            (
                pre,
                post,
                out,
                false,
                DiagnosticCode::HandleMarginAdjusted,
                sev,
                verb,
            )
        }
        HandleShortagePolicy::TruncateToAvailable => {
            let (pre, post) = (req_pre.min(max_pre), req_post.min(max_post));
            let out = HandleAdjustmentOutcome::TruncatedToMargin {
                requested_samples: req_total,
                resolved_samples: pre + post,
                limiting_side: side,
            };
            (
                pre,
                post,
                out,
                true,
                DiagnosticCode::HandleMarginTruncated,
                DiagnosticSeverity::Warning,
                "已按余量硬截断",
            )
        }
    };
    let msg = format!(
        "{}，交叉区间{}：由 {} 采样调整为 {} 采样（前 {} / 后 {}）",
        side.label_zh(),
        verb,
        req_total,
        pre + post,
        pre,
        post
    );
    diagnostics.push(make_diag(
        code,
        sev,
        &request.splice_id,
        &request.track_id,
        msg,
    ));
    Ok((pre, post, outcome, truncated))
}

pub fn resolve_single_splice(
    request: &SpliceCrossfadeRequest,
    outgoing: &TimelineAudioClip,
    incoming: &TimelineAudioClip,
    config: &SpliceGuardConfig,
) -> Result<ResolvedCrossfadeSpan, SpliceGuardError> {
    config.validate()?;
    request.curve.validate()?;
    request.alignment.validate()?;
    outgoing.validate()?;
    incoming.validate()?;

    for actual_track in [&outgoing.track_id, &incoming.track_id] {
        if actual_track != &request.track_id {
            return Err(SpliceGuardError::TrackMismatch(
                request.splice_id.clone(),
                request.track_id.clone(),
                actual_track.clone(),
            ));
        }
    }
    if outgoing.timeline_end_sample != incoming.timeline_start_sample {
        return Err(SpliceGuardError::ClipsNotAdjacent(
            request.splice_id.clone(),
            outgoing.timeline_end_sample,
            incoming.timeline_start_sample,
        ));
    }

    let splice_point = outgoing.timeline_end_sample;
    let mut diagnostics = Vec::new();
    let (resolved_pre, resolved_post, handle_outcome, was_truncated) =
        if request.requested_length_samples == 0 {
            if !config.allow_zero_length_butt_splice {
                return Err(SpliceGuardError::ZeroLengthSpliceForbidden(
                    request.splice_id.clone(),
                ));
            }
            (0, 0, HandleAdjustmentOutcome::ButtSpliceProtected, false)
        } else {
            let (req_pre, req_post) = request
                .alignment
                .split_lengths(request.requested_length_samples)?;
            let out_cap = outgoing
                .duration_samples()
                .saturating_sub(config.min_clip_body_samples);
            let in_cap = incoming
                .duration_samples()
                .saturating_sub(config.min_clip_body_samples);
            let max_pre = incoming.head_handle_samples.min(out_cap);
            let max_post = outgoing.tail_handle_samples.min(in_cap);
            if req_pre <= max_pre && req_post <= max_post {
                (
                    req_pre,
                    req_post,
                    HandleAdjustmentOutcome::FullRequested,
                    false,
                )
            } else {
                let side = match (req_pre > max_pre, req_post > max_post) {
                    (true, true) => MarginLimitingSide::BothSides,
                    (true, false) if out_cap < incoming.head_handle_samples => {
                        MarginLimitingSide::OutgoingClipBody
                    }
                    (true, false) => MarginLimitingSide::IncomingHeadHandle,
                    (false, _) if in_cap < outgoing.tail_handle_samples => {
                        MarginLimitingSide::IncomingClipBody
                    }
                    (false, _) => MarginLimitingSide::OutgoingTailHandle,
                };
                let res = resolve_handle_bounds(
                    request,
                    req_pre,
                    req_post,
                    max_pre,
                    max_post,
                    side,
                    config.handle_policy,
                    &mut diagnostics,
                )?;
                if res.0 + res.1 == 0 && (out_cap == 0 || in_cap == 0) {
                    diagnostics.push(make_diag(
                        DiagnosticCode::ClipBodyExhausted,
                        DiagnosticSeverity::Warning,
                        &request.splice_id,
                        &request.track_id,
                        "片段本体长度不足以在保留最小安全体长后展开交叉淡化，已退化为零长度拼接"
                            .to_string(),
                    ));
                }
                res
            }
        };

    let declick = evaluate_declick_protection(
        outgoing,
        incoming,
        resolved_pre + resolved_post,
        was_truncated,
        config.sample_rate_hz,
        &config.declick,
    )?;
    if declick.applied {
        diagnostics.push(make_diag(
            DiagnosticCode::DeclickMicroFadeInjected,
            DiagnosticSeverity::Info,
            &request.splice_id,
            &request.track_id,
            declick.reason_zh.clone(),
        ));
    } else if request.requested_length_samples == 0
        && !config.declick.enabled
        && declick.detected_boundary_jump >= config.declick.boundary_jump_threshold
    {
        let msg = format!(
            "零长度硬接未开启防爆音微淡化且边界存在 {:.4} 电平跳变，可能产生爆音",
            declick.detected_boundary_jump
        );
        diagnostics.push(make_diag(
            DiagnosticCode::ButtSpliceWithoutDeclick,
            DiagnosticSeverity::Warning,
            &request.splice_id,
            &request.track_id,
            msg,
        ));
    }

    let phase_report = compute_phase_correlation(
        &outgoing.tail_preview_samples,
        &incoming.head_preview_samples,
        &config.phase_check,
    )?;
    if let Some((code, sev)) = match phase_report.severity {
        PhaseSeverity::SevereAntiPhase => Some((
            DiagnosticCode::PhaseCancellationCritical,
            DiagnosticSeverity::Error,
        )),
        PhaseSeverity::MildCancellationRisk => Some((
            DiagnosticCode::PhaseCancellationWarning,
            DiagnosticSeverity::Warning,
        )),
        PhaseSeverity::InPhase | PhaseSeverity::InsufficientSignal => None,
    } {
        let msg = format!(
            "拼接点 {} 相位相关系数为 {:.3}，{}：{}",
            request.splice_id,
            phase_report.correlation,
            phase_report.severity.label_zh(),
            phase_report.recommended_action_zh
        );
        diagnostics.push(make_diag(
            code,
            sev,
            &request.splice_id,
            &request.track_id,
            msg,
        ));
    }

    Ok(ResolvedCrossfadeSpan {
        splice_id: request.splice_id.clone(),
        track_id: request.track_id.clone(),
        outgoing_clip_id: outgoing.clip_id.clone(),
        incoming_clip_id: incoming.clip_id.clone(),
        splice_point_sample: splice_point,
        start_sample: splice_point.saturating_sub(resolved_pre),
        end_sample: splice_point.saturating_add(resolved_post),
        pre_samples: resolved_pre,
        post_samples: resolved_post,
        curve: request.curve,
        alignment: request.alignment,
        handle_outcome,
        declick,
        phase_report,
        diagnostics,
    })
}

pub fn detect_track_overlap_conflicts(spans: &[ResolvedCrossfadeSpan]) -> Vec<OverlapConflict> {
    let mut by_track: BTreeMap<&str, Vec<&ResolvedCrossfadeSpan>> = BTreeMap::new();
    for span in spans.iter().filter(|s| s.total_samples() > 0) {
        by_track
            .entry(span.track_id.as_str())
            .or_default()
            .push(span);
    }
    let mut conflicts = Vec::new();
    for (track_id, mut track_spans) in by_track {
        track_spans.sort_by(|a, b| {
            a.start_sample
                .cmp(&b.start_sample)
                .then_with(|| a.end_sample.cmp(&b.end_sample))
                .then_with(|| a.splice_id.cmp(&b.splice_id))
        });
        for idx in 0..track_spans.len() {
            let earlier = track_spans[idx];
            for later in track_spans.iter().skip(idx + 1) {
                if later.start_sample >= earlier.end_sample {
                    break;
                }
                let overlap_samples = earlier.overlap_samples(later);
                if overlap_samples > 0 {
                    conflicts.push(OverlapConflict {
                        track_id: track_id.to_string(),
                        earlier_splice_id: earlier.splice_id.clone(),
                        later_splice_id: later.splice_id.clone(),
                        earlier_end_sample: earlier.end_sample,
                        later_start_sample: later.start_sample,
                        overlap_samples,
                        message_zh: format!(
                            "轨道 {} 的拼接点 {} 与 {} 交叉淡化区间重叠 {} 采样（前段结束 {} > 后段起始 {}）",
                            track_id,
                            earlier.splice_id,
                            later.splice_id,
                            overlap_samples,
                            earlier.end_sample,
                            later.start_sample
                        ),
                    });
                }
            }
        }
    }
    conflicts
}

pub fn audit_batch_splices(
    clips: &[TimelineAudioClip],
    requests: &[SpliceCrossfadeRequest],
    config: &SpliceGuardConfig,
) -> Result<BatchSpliceAuditReport, SpliceGuardError> {
    config.validate()?;
    let mut clip_index: BTreeMap<&str, &TimelineAudioClip> = BTreeMap::new();
    for clip in clips {
        clip.validate()?;
        if clip_index.insert(clip.clip_id.as_str(), clip).is_some() {
            return Err(SpliceGuardError::DuplicateClipId(clip.clip_id.clone()));
        }
    }

    let mut seen_splices: BTreeSet<&str> = BTreeSet::new();
    let mut resolved_spans = Vec::with_capacity(requests.len());
    let mut diagnostics = Vec::new();
    let mut track_summaries: BTreeMap<String, TrackSpliceSummary> = BTreeMap::new();
    let mut curve_distribution: BTreeMap<String, usize> = BTreeMap::new();
    let mut affected_tracks: BTreeSet<String> = BTreeSet::new();

    for req in requests {
        if !seen_splices.insert(req.splice_id.as_str()) {
            return Err(SpliceGuardError::DuplicateSpliceId(req.splice_id.clone()));
        }
        let get_clip = |cid: &str| {
            clip_index.get(cid).copied().ok_or_else(|| {
                SpliceGuardError::ClipNotFound(req.splice_id.clone(), cid.to_string())
            })
        };
        let span = resolve_single_splice(
            req,
            get_clip(&req.outgoing_clip_id)?,
            get_clip(&req.incoming_clip_id)?,
            config,
        )?;
        affected_tracks.insert(span.track_id.clone());
        *curve_distribution
            .entry(span.curve.label_zh().to_string())
            .or_insert(0) += 1;

        let summary = track_summaries
            .entry(span.track_id.clone())
            .or_insert_with(|| TrackSpliceSummary {
                track_id: span.track_id.clone(),
                ..TrackSpliceSummary::default()
            });
        summary.total_splices += 1;
        summary.adjusted_count += usize::from(!matches!(
            span.handle_outcome,
            HandleAdjustmentOutcome::FullRequested | HandleAdjustmentOutcome::ButtSpliceProtected
        ));
        summary.declick_protected_count += usize::from(span.declick.applied);
        summary.anti_phase_warning_count += usize::from(matches!(
            span.phase_report.severity,
            PhaseSeverity::MildCancellationRisk | PhaseSeverity::SevereAntiPhase
        ));
        diagnostics.extend(span.diagnostics.iter().cloned());
        resolved_spans.push(span);
    }

    let overlap_conflicts = detect_track_overlap_conflicts(&resolved_spans);
    for c in &overlap_conflicts {
        if let Some(summary) = track_summaries.get_mut(&c.track_id) {
            summary.overlap_conflict_count += 1;
        }
        diagnostics.push(make_diag(
            DiagnosticCode::CrossfadeIntervalOverlap,
            DiagnosticSeverity::Error,
            &format!("{}<->{}", c.earlier_splice_id, c.later_splice_id),
            &c.track_id,
            c.message_zh.clone(),
        ));
    }

    let error_count = diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Error)
        .count();
    let warning_count = diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Warning)
        .count();
    let render_safe = error_count == 0;
    let summary_zh = format!(
        "批量拼接审计完成：共覆盖 {} 条轨道、{} 个拼接点，发现 {} 处区间重叠冲突、{} 条错误、{} 条告警，渲染安全状态：{}",
        affected_tracks.len(),
        resolved_spans.len(),
        overlap_conflicts.len(),
        error_count,
        warning_count,
        if render_safe {
            "通过"
        } else {
            "存在阻塞风险"
        }
    );
    Ok(BatchSpliceAuditReport {
        resolved_spans,
        overlap_conflicts,
        diagnostics,
        track_summaries,
        curve_distribution,
        affected_tracks,
        render_safe,
        summary_zh,
    })
}

#[cfg(test)]
mod tests;
