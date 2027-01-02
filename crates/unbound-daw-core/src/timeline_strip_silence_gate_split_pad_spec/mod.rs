use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNEL_COUNT: usize = 64;
const MIN_THRESHOLD_DBFS: f64 = -120.0;
const MAX_THRESHOLD_DBFS: f64 = 0.0;
const MAX_DURATION_MS: f64 = 60_000.0;
const MAX_ZERO_CROSS_WINDOW_MS: f64 = 100.0;
const FLOOR_LINEAR_EPSILON: f64 = 1.0e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum StripSilenceError {
    InvalidSampleRate(u32),
    InvalidChannelCount(usize),
    EmptyAudioClip(u64),
    ChannelLengthMismatch(usize, usize, usize),
    NonFiniteSample(usize, usize),
    InvalidThresholdRange(String, f64),
    InvalidHysteresisOrder(f64, f64),
    InvalidDurationParameter(String, f64),
    InvalidRatioParameter(String, f64),
    InvalidZeroCrossTolerance(f64),
    BufferDimensionMismatch(usize, usize, usize, usize),
    InvariantViolation(String),
}

impl fmt::Display for StripSilenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(
                f,
                "采样率超出允许范围：当前为 {} Hz，需介于 {} Hz 与 {} Hz 之间",
                sr, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidChannelCount(ch) => write!(
                f,
                "声道数量无效：当前为 {}，需介于 1 与 {} 之间",
                ch, MAX_CHANNEL_COUNT
            ),
            Self::EmptyAudioClip(id) => {
                write!(f, "音频片段 {} 不包含任何采样帧，无法执行静音剥离", id)
            }
            Self::ChannelLengthMismatch(c, e, a) => write!(
                f,
                "声道 {} 的采样帧长度不一致：期望 {} 帧，实际为 {} 帧",
                c, e, a
            ),
            Self::NonFiniteSample(c, i) => {
                write!(f, "声道 {} 第 {} 帧存在非有限浮点采样值，已中止分析", c, i)
            }
            Self::InvalidThresholdRange(n, v) => write!(
                f,
                "门限参数「{}」取值 {:.2} dBFS 非法，需介于 {:.1} 至 {:.1} dBFS",
                n, v, MIN_THRESHOLD_DBFS, MAX_THRESHOLD_DBFS
            ),
            Self::InvalidHysteresisOrder(o, c) => write!(
                f,
                "双阈值滞回关系非法：关闭阈值 {:.2} dBFS 不能高于开启阈值 {:.2} dBFS",
                c, o
            ),
            Self::InvalidDurationParameter(n, v) => write!(
                f,
                "时长参数「{}」取值 {:.3} 毫秒非法，需为非负有限值且不超过 {:.1} 毫秒",
                n, v, MAX_DURATION_MS
            ),
            Self::InvalidRatioParameter(n, v) => write!(
                f,
                "比例参数「{}」取值 {:.4} 非法，需位于 [0.0, 1.0] 区间",
                n, v
            ),
            Self::InvalidZeroCrossTolerance(t) => {
                write!(f, "过零点振幅容差 {:.6} 非法，需位于 [0.0, 1.0] 区间", t)
            }
            Self::BufferDimensionMismatch(ec, ac, ef, af) => write!(
                f,
                "音频缓冲区维度不匹配：期望 {} 声道 × {} 帧，实际为 {} 声道 × {} 帧",
                ec, ef, ac, af
            ),
            Self::InvariantViolation(d) => write!(f, "静音剥离规划不变量校验失败：{}", d),
        }
    }
}

impl std::error::Error for StripSilenceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeDetectionMode {
    PeakInstantaneous,
    RmsSlidingWindow,
    HybridPeakRms,
    TruePeakOversampled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLinkMode {
    MaxPeakLinked,
    RmsPowerSumLinked,
    MidSideCenterWeighted,
    PrimaryChannelOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StripOperationMode {
    SplitAndRemoveSilence,
    SplitAndMuteSilence,
    SplitOnlyMarkers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MinActiveScope {
    CoreActiveOnly,
    AfterPadExpansion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipBoundaryPolicy {
    PreserveSourceBounds,
    KeepLeadingSilence,
    KeepTrailingSilence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadOverlapPolicy {
    MergeOverlappingRegions,
    SplitAtMidpoint,
    TrimProportionally,
    AllowOverlapForCrossfade,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZeroCrossingPolicy {
    Disabled,
    NearestWithinWindow,
    OutwardExpandOnly,
    InwardShrinkOnly,
    RisingEdgeOnly,
    FallingEdgeOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MultiChannelZeroCrossStrategy {
    PrimaryChannelZero,
    MinimumCombinedAmplitude,
    ExactAllChannelsWithinTolerance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZeroCrossingStatus {
    Disabled,
    AlignedExact,
    AlignedMinAmplitude,
    FallbackNoCrossing,
    ClampedToBound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadeCurveShape {
    Linear,
    EqualPowerSinCos,
    Logarithmic,
    Exponential,
    SCurveHann,
    QuarterSine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FadePlacementMode {
    InsideSegmentBounds,
    InsidePadZoneOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ShortSegmentFadePolicy {
    ProportionalScale,
    ClampHalfEach,
    PrioritizeFadeOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateState {
    ClosedSilent,
    AttackConfirming,
    OpenActive,
    HoldPending,
    ReleaseConfirming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BridgeReason {
    BelowMinSilence,
    PadOverlapMerged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiscardReason {
    BelowMinActiveDuration,
    BelowMinPeakMargin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HysteresisGateConfig {
    pub open_threshold_dbfs: f64,
    pub close_threshold_dbfs: f64,
    pub detection_mode: EnvelopeDetectionMode,
    pub channel_link: ChannelLinkMode,
    pub rms_window_ms: f64,
    pub hybrid_peak_weight: f64,
    pub attack_confirm_ms: f64,
    pub hold_ms: f64,
    pub release_confirm_ms: f64,
    pub enable_dc_blocker: bool,
    pub dc_blocker_r: f64,
}

impl Default for HysteresisGateConfig {
    fn default() -> Self {
        Self {
            open_threshold_dbfs: -34.0,
            close_threshold_dbfs: -42.0,
            detection_mode: EnvelopeDetectionMode::RmsSlidingWindow,
            channel_link: ChannelLinkMode::MaxPeakLinked,
            rms_window_ms: 10.0,
            hybrid_peak_weight: 0.4,
            attack_confirm_ms: 2.0,
            hold_ms: 45.0,
            release_confirm_ms: 20.0,
            enable_dc_blocker: true,
            dc_blocker_r: 0.995,
        }
    }
}

impl HysteresisGateConfig {
    pub fn hysteresis_db(&self) -> f64 {
        self.open_threshold_dbfs - self.close_threshold_dbfs
    }

    pub fn validate(&self) -> Result<(), StripSilenceError> {
        for (n, v) in [
            ("开启阈值", self.open_threshold_dbfs),
            ("关闭阈值", self.close_threshold_dbfs),
        ] {
            if !v.is_finite() || !(MIN_THRESHOLD_DBFS..=MAX_THRESHOLD_DBFS).contains(&v) {
                return Err(StripSilenceError::InvalidThresholdRange(String::from(n), v));
            }
        }
        if self.close_threshold_dbfs > self.open_threshold_dbfs {
            return Err(StripSilenceError::InvalidHysteresisOrder(
                self.open_threshold_dbfs,
                self.close_threshold_dbfs,
            ));
        }
        for (n, v) in [
            ("均方根窗口时长", self.rms_window_ms),
            ("开启确认时长", self.attack_confirm_ms),
            ("保持时长", self.hold_ms),
            ("释放确认时长", self.release_confirm_ms),
        ] {
            check_duration(n, v, MAX_DURATION_MS)?;
        }
        if matches!(
            self.detection_mode,
            EnvelopeDetectionMode::RmsSlidingWindow | EnvelopeDetectionMode::HybridPeakRms
        ) && self.rms_window_ms <= 0.0
        {
            return Err(StripSilenceError::InvalidDurationParameter(
                String::from("均方根窗口时长"),
                self.rms_window_ms,
            ));
        }
        check_ratio("混合峰值权重", self.hybrid_peak_weight)?;
        if !self.dc_blocker_r.is_finite() || self.dc_blocker_r <= 0.0 || self.dc_blocker_r >= 1.0 {
            return Err(StripSilenceError::InvalidRatioParameter(
                String::from("直流阻断系数"),
                self.dc_blocker_r,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceSpec {
    pub gate: HysteresisGateConfig,
    pub min_silence_ms: f64,
    pub min_active_ms: f64,
    pub min_active_scope: MinActiveScope,
    pub min_peak_margin_db: f64,
    pub operation_mode: StripOperationMode,
    pub boundary_policy: ClipBoundaryPolicy,
    pub pre_pad_ms: f64,
    pub post_pad_ms: f64,
    pub overlap_policy: PadOverlapPolicy,
    pub merge_gap_threshold_ms: f64,
    pub crossfade_overlap_ms: f64,
    pub zero_crossing_policy: ZeroCrossingPolicy,
    pub multichannel_zc_strategy: MultiChannelZeroCrossStrategy,
    pub zero_crossing_window_ms: f64,
    pub zero_tolerance_linear: f64,
    pub align_start_zero_crossing: bool,
    pub align_end_zero_crossing: bool,
    pub enable_fade_in: bool,
    pub enable_fade_out: bool,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub fade_in_shape: FadeCurveShape,
    pub fade_out_shape: FadeCurveShape,
    pub fade_placement: FadePlacementMode,
    pub short_segment_fade_policy: ShortSegmentFadePolicy,
    pub max_fade_coverage_ratio: f64,
}

impl Default for StripSilenceSpec {
    fn default() -> Self {
        Self {
            gate: HysteresisGateConfig::default(),
            min_silence_ms: 180.0,
            min_active_ms: 60.0,
            min_active_scope: MinActiveScope::CoreActiveOnly,
            min_peak_margin_db: 0.0,
            operation_mode: StripOperationMode::SplitAndRemoveSilence,
            boundary_policy: ClipBoundaryPolicy::PreserveSourceBounds,
            pre_pad_ms: 25.0,
            post_pad_ms: 60.0,
            overlap_policy: PadOverlapPolicy::MergeOverlappingRegions,
            merge_gap_threshold_ms: 10.0,
            crossfade_overlap_ms: 8.0,
            zero_crossing_policy: ZeroCrossingPolicy::OutwardExpandOnly,
            multichannel_zc_strategy: MultiChannelZeroCrossStrategy::MinimumCombinedAmplitude,
            zero_crossing_window_ms: 5.0,
            zero_tolerance_linear: 0.002,
            align_start_zero_crossing: true,
            align_end_zero_crossing: true,
            enable_fade_in: true,
            enable_fade_out: true,
            fade_in_ms: 8.0,
            fade_out_ms: 20.0,
            fade_in_shape: FadeCurveShape::EqualPowerSinCos,
            fade_out_shape: FadeCurveShape::Logarithmic,
            fade_placement: FadePlacementMode::InsideSegmentBounds,
            short_segment_fade_policy: ShortSegmentFadePolicy::ProportionalScale,
            max_fade_coverage_ratio: 0.9,
        }
    }
}

impl StripSilenceSpec {
    pub fn validate(&self, sr: u32) -> Result<(), StripSilenceError> {
        check_sr(sr)?;
        self.gate.validate()?;
        for (n, v, cap) in [
            ("最短静音时长", self.min_silence_ms, MAX_DURATION_MS),
            ("最短保留片段时长", self.min_active_ms, MAX_DURATION_MS),
            ("前置缓冲时长", self.pre_pad_ms, MAX_DURATION_MS),
            ("后置缓冲时长", self.post_pad_ms, MAX_DURATION_MS),
            (
                "重叠合并间隙阈值",
                self.merge_gap_threshold_ms,
                MAX_DURATION_MS,
            ),
            (
                "交叉淡化重叠窗口",
                self.crossfade_overlap_ms,
                MAX_DURATION_MS,
            ),
            (
                "过零点搜索窗口",
                self.zero_crossing_window_ms,
                MAX_ZERO_CROSS_WINDOW_MS,
            ),
            ("自动淡入时长", self.fade_in_ms, MAX_DURATION_MS),
            ("自动淡出时长", self.fade_out_ms, MAX_DURATION_MS),
        ] {
            check_duration(n, v, cap)?;
        }
        if !self.min_peak_margin_db.is_finite() || !(0.0..=60.0).contains(&self.min_peak_margin_db)
        {
            return Err(StripSilenceError::InvalidThresholdRange(
                String::from("最低峰值裕度"),
                self.min_peak_margin_db,
            ));
        }
        if !self.zero_tolerance_linear.is_finite()
            || !(0.0..=1.0).contains(&self.zero_tolerance_linear)
        {
            return Err(StripSilenceError::InvalidZeroCrossTolerance(
                self.zero_tolerance_linear,
            ));
        }
        check_ratio("最大淡化占比上限", self.max_fade_coverage_ratio)?;
        if self.max_fade_coverage_ratio <= 0.0 {
            return Err(StripSilenceError::InvalidRatioParameter(
                String::from("最大淡化占比上限"),
                self.max_fade_coverage_ratio,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioClipDescriptor {
    pub clip_id: u64,
    pub track_id: u64,
    pub clip_name: String,
    pub sample_rate_hz: u32,
    pub channel_count: usize,
    pub timeline_start_frame: u64,
    pub source_offset_frame: u64,
    pub total_frames: usize,
}

impl AudioClipDescriptor {
    pub fn validate(&self) -> Result<(), StripSilenceError> {
        check_sr(self.sample_rate_hz)?;
        if self.channel_count == 0 || self.channel_count > MAX_CHANNEL_COUNT {
            return Err(StripSilenceError::InvalidChannelCount(self.channel_count));
        }
        if self.total_frames == 0 {
            return Err(StripSilenceError::EmptyAudioClip(self.clip_id));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiChannelAudioBuffer {
    pub sample_rate_hz: u32,
    pub channels: Vec<Vec<f64>>,
}

impl MultiChannelAudioBuffer {
    pub fn new(sample_rate_hz: u32, channels: Vec<Vec<f64>>) -> Result<Self, StripSilenceError> {
        check_sr(sample_rate_hz)?;
        if channels.is_empty() || channels.len() > MAX_CHANNEL_COUNT {
            return Err(StripSilenceError::InvalidChannelCount(channels.len()));
        }
        let expected = channels[0].len();
        if expected == 0 {
            return Err(StripSilenceError::EmptyAudioClip(0));
        }
        for (ci, ch) in channels.iter().enumerate() {
            if ch.len() != expected {
                return Err(StripSilenceError::ChannelLengthMismatch(
                    ci,
                    expected,
                    ch.len(),
                ));
            }
            if let Some((fi, _)) = ch.iter().enumerate().find(|(_, s)| !s.is_finite()) {
                return Err(StripSilenceError::NonFiniteSample(ci, fi));
            }
        }
        Ok(Self {
            sample_rate_hz,
            channels,
        })
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }
    pub fn frame_count(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }
    pub fn sample_at(&self, ch: usize, frame: usize) -> f64 {
        match self.channels.get(ch).and_then(|c| c.get(frame)) {
            Some(&v) => v,
            None => 0.0,
        }
    }
    pub fn max_abs_at_frame(&self, frame: usize) -> f64 {
        self.channels
            .iter()
            .filter_map(|c| c.get(frame))
            .fold(0.0_f64, |m, &v| m.max(v.abs()))
    }
    pub fn sum_abs_at_frame(&self, frame: usize) -> f64 {
        self.channels
            .iter()
            .filter_map(|c| c.get(frame))
            .map(|&v| v.abs())
            .sum()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GateTransitionEvent {
    pub frame_index: usize,
    pub from_state: GateState,
    pub to_state: GateState,
    pub envelope_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawActiveSpan {
    pub start_frame: usize,
    pub end_frame: usize,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GateAnalysisTrace {
    pub envelope_dbfs: Vec<f64>,
    pub raw_active_spans: Vec<RawActiveSpan>,
    pub transitions: Vec<GateTransitionEvent>,
    pub noise_floor_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZeroCrossingAdjustment {
    pub original_frame: usize,
    pub aligned_frame: usize,
    pub offset_frames: i64,
    pub offset_ms: f64,
    pub boundary_max_abs: f64,
    pub status: ZeroCrossingStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FadeSegmentSpec {
    pub enabled: bool,
    pub requested_frames: usize,
    pub applied_frames: usize,
    pub applied_ms: f64,
    pub shape: FadeCurveShape,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetainedSegmentSpec {
    pub segment_id: u64,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub local_start_frame: usize,
    pub local_end_frame: usize,
    pub core_active_start_frame: usize,
    pub core_active_end_frame: usize,
    pub pre_pad_applied_frames: usize,
    pub post_pad_applied_frames: usize,
    pub zero_cross_start: ZeroCrossingAdjustment,
    pub zero_cross_end: ZeroCrossingAdjustment,
    pub fade_in: FadeSegmentSpec,
    pub fade_out: FadeSegmentSpec,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
}

impl RetainedSegmentSpec {
    pub fn duration_frames(&self) -> usize {
        self.local_end_frame.saturating_sub(self.local_start_frame)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrippedSilenceRegion {
    pub region_id: u64,
    pub timeline_start_frame: u64,
    pub timeline_end_frame: u64,
    pub local_start_frame: usize,
    pub local_end_frame: usize,
    pub duration_ms: f64,
    pub average_level_dbfs: f64,
    pub muted_in_place: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscardedShortSegment {
    pub local_start_frame: usize,
    pub local_end_frame: usize,
    pub duration_ms: f64,
    pub peak_dbfs: f64,
    pub reason: DiscardReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgedGapRecord {
    pub gap_start_frame: usize,
    pub gap_end_frame: usize,
    pub gap_duration_ms: f64,
    pub reason: BridgeReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilenceAuditMetrics {
    pub total_input_frames: usize,
    pub retained_total_frames: usize,
    pub stripped_total_frames: usize,
    pub silence_reduction_ratio: f64,
    pub retained_segment_count: usize,
    pub stripped_region_count: usize,
    pub discard_counts_by_reason: BTreeMap<DiscardReason, usize>,
    pub bridge_counts_by_reason: BTreeMap<BridgeReason, usize>,
    pub zero_cross_hits: usize,
    pub clamped_fade_count: usize,
    pub noise_floor_dbfs: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StripSilencePlan {
    pub clip_id: u64,
    pub track_id: u64,
    pub sample_rate_hz: u32,
    pub operation_mode: StripOperationMode,
    pub retained_segments: Vec<RetainedSegmentSpec>,
    pub stripped_silences: Vec<StrippedSilenceRegion>,
    pub discarded_glitches: Vec<DiscardedShortSegment>,
    pub bridged_gaps: Vec<BridgedGapRecord>,
    pub split_markers: BTreeSet<u64>,
    pub gate_transitions: Vec<GateTransitionEvent>,
    pub audit: StripSilenceAuditMetrics,
}

pub fn linear_to_dbfs(linear: f64) -> f64 {
    20.0 * linear.abs().max(FLOOR_LINEAR_EPSILON).log10()
}
pub fn dbfs_to_linear(dbfs: f64) -> f64 {
    if dbfs <= MIN_THRESHOLD_DBFS {
        0.0
    } else {
        10.0_f64.powf(dbfs / 20.0)
    }
}
pub fn ms_to_frames(ms: f64, sr: u32) -> usize {
    if ms <= 0.0 || !ms.is_finite() {
        0
    } else {
        ((ms * (sr as f64)) / 1000.0).round() as usize
    }
}
pub fn frames_to_ms(frames: usize, sr: u32) -> f64 {
    if sr == 0 {
        0.0
    } else {
        ((frames as f64) * 1000.0) / (sr as f64)
    }
}

pub fn evaluate_fade_gain(shape: FadeCurveShape, progress: f64) -> f64 {
    let t = progress.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    match shape {
        FadeCurveShape::Linear => t,
        FadeCurveShape::EqualPowerSinCos => (t * (PI * 0.5)).sin(),
        FadeCurveShape::Logarithmic => (1.0 + 9.0 * t).ln() / 10.0_f64.ln(),
        FadeCurveShape::Exponential => ((4.0 * t).exp() - 1.0) / (4.0_f64.exp() - 1.0),
        FadeCurveShape::SCurveHann => 0.5 * (1.0 - (PI * t).cos()),
        FadeCurveShape::QuarterSine => (t * (PI * 0.5)).sin().powf(0.85),
    }
}

pub fn apply_segment_fades_to_buffer(
    buf: &MultiChannelAudioBuffer,
    seg: &RetainedSegmentSpec,
) -> Result<Vec<Vec<f64>>, StripSilenceError> {
    if seg.local_end_frame > buf.frame_count() || seg.local_start_frame > seg.local_end_frame {
        return Err(StripSilenceError::InvariantViolation(format!(
            "片段 {} 局部帧区间 [{}..{}] 超出缓冲区总帧数 {}",
            seg.segment_id,
            seg.local_start_frame,
            seg.local_end_frame,
            buf.frame_count()
        )));
    }
    let len = seg.duration_frames();
    let fi = if seg.fade_in.enabled {
        seg.fade_in.applied_frames.min(len)
    } else {
        0
    };
    let fo = if seg.fade_out.enabled {
        seg.fade_out.applied_frames.min(len)
    } else {
        0
    };
    Ok(buf
        .channels
        .iter()
        .map(|ch| {
            (0..len)
                .map(|off| {
                    let mut g = 1.0_f64;
                    if fi > 0 && off < fi {
                        g *= evaluate_fade_gain(
                            seg.fade_in.shape,
                            if fi == 1 {
                                1.0
                            } else {
                                (off as f64) / ((fi - 1) as f64)
                            },
                        );
                    }
                    if fo > 0 && off >= len - fo {
                        g *= evaluate_fade_gain(
                            seg.fade_out.shape,
                            if fo == 1 {
                                0.0
                            } else {
                                ((len - 1 - off) as f64) / ((fo - 1) as f64)
                            },
                        );
                    }
                    ch[seg.local_start_frame + off] * g
                })
                .collect()
        })
        .collect())
}

pub fn analyze_gate_envelope(
    buf: &MultiChannelAudioBuffer,
    cfg: &HysteresisGateConfig,
) -> Result<GateAnalysisTrace, StripSilenceError> {
    cfg.validate()?;
    let sidechain: Vec<Vec<f64>> = buf
        .channels
        .iter()
        .map(|ch| {
            let mut work = ch.clone();
            if cfg.enable_dc_blocker && !work.is_empty() {
                let (mut px, mut py) = (work[0], 0.0_f64);
                for s in &mut work {
                    let y = *s - px + cfg.dc_blocker_r * py;
                    px = *s;
                    py = y;
                    *s = y;
                }
            }
            work
        })
        .collect();
    let linked = link_sidechain_channels(&sidechain, cfg.channel_link);
    let envelope_dbfs: Vec<f64> = compute_envelope_linear(&linked, buf.sample_rate_hz, cfg)
        .into_iter()
        .map(linear_to_dbfs)
        .collect();
    let (atk, hold, rel) = (
        ms_to_frames(cfg.attack_confirm_ms, buf.sample_rate_hz),
        ms_to_frames(cfg.hold_ms, buf.sample_rate_hz),
        ms_to_frames(cfg.release_confirm_ms, buf.sample_rate_hz),
    );
    let (mut st, mut cnt, mut atk_origin) = (GateState::ClosedSilent, 0_usize, 0_usize);
    let mut active_start: Option<usize> = None;
    let (mut raw_active_spans, mut transitions) = (Vec::new(), Vec::new());
    let mut enter = |state: &mut GateState, frame: usize, next: GateState, db: f64| {
        transitions.push(GateTransitionEvent {
            frame_index: frame,
            from_state: *state,
            to_state: next,
            envelope_dbfs: db,
        });
        *state = next;
    };
    let mut close_span = |start_opt: &mut Option<usize>, end: usize| {
        if let Some(s) = start_opt.take() {
            let e = end.max(s + 1).min(buf.frame_count());
            if e > s {
                raw_active_spans.push(measure_raw_span(buf, s, e));
            }
        }
    };
    for (idx, &db) in envelope_dbfs.iter().enumerate() {
        let (above_open, below_close) =
            (db >= cfg.open_threshold_dbfs, db < cfg.close_threshold_dbfs);
        match st {
            GateState::ClosedSilent if above_open => {
                if atk == 0 {
                    enter(&mut st, idx, GateState::OpenActive, db);
                    active_start = Some(idx);
                } else {
                    enter(&mut st, idx, GateState::AttackConfirming, db);
                    atk_origin = idx;
                    cnt = 1;
                }
            }
            GateState::AttackConfirming if above_open => {
                cnt += 1;
                if cnt >= atk {
                    enter(&mut st, idx, GateState::OpenActive, db);
                    active_start = Some(atk_origin);
                    cnt = 0;
                }
            }
            GateState::AttackConfirming => {
                enter(&mut st, idx, GateState::ClosedSilent, db);
                cnt = 0;
            }
            GateState::OpenActive if below_close => {
                if hold > 0 {
                    enter(&mut st, idx, GateState::HoldPending, db);
                    cnt = 1;
                } else if rel > 0 {
                    enter(&mut st, idx, GateState::ReleaseConfirming, db);
                    cnt = 1;
                } else {
                    enter(&mut st, idx, GateState::ClosedSilent, db);
                    close_span(&mut active_start, idx);
                }
            }
            GateState::HoldPending | GateState::ReleaseConfirming if !below_close => {
                enter(&mut st, idx, GateState::OpenActive, db);
                cnt = 0;
            }
            GateState::HoldPending => {
                cnt += 1;
                if cnt >= hold {
                    if rel > 0 {
                        enter(&mut st, idx, GateState::ReleaseConfirming, db);
                        cnt = 1;
                    } else {
                        enter(&mut st, idx, GateState::ClosedSilent, db);
                        close_span(&mut active_start, idx);
                        cnt = 0;
                    }
                }
            }
            GateState::ReleaseConfirming => {
                cnt += 1;
                if cnt >= rel {
                    let close_pos = idx.saturating_sub(rel.saturating_sub(1));
                    enter(&mut st, close_pos, GateState::ClosedSilent, db);
                    close_span(&mut active_start, close_pos.min(envelope_dbfs.len()));
                    cnt = 0;
                }
            }
            _ => {}
        }
    }
    close_span(&mut active_start, envelope_dbfs.len());
    let noise_floor_dbfs = if envelope_dbfs.is_empty() {
        MIN_THRESHOLD_DBFS
    } else {
        let mut sorted = envelope_dbfs.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        sorted[(((sorted.len() as f64) * 0.1).floor() as usize).min(sorted.len() - 1)]
    };
    Ok(GateAnalysisTrace {
        envelope_dbfs,
        raw_active_spans,
        transitions,
        noise_floor_dbfs,
    })
}

pub fn build_strip_silence_plan(
    desc: &AudioClipDescriptor,
    buf: &MultiChannelAudioBuffer,
    spec: &StripSilenceSpec,
) -> Result<StripSilencePlan, StripSilenceError> {
    desc.validate()?;
    spec.validate(desc.sample_rate_hz)?;
    if buf.sample_rate_hz != desc.sample_rate_hz {
        return Err(StripSilenceError::InvalidSampleRate(buf.sample_rate_hz));
    }
    if buf.channel_count() != desc.channel_count || buf.frame_count() != desc.total_frames {
        return Err(StripSilenceError::BufferDimensionMismatch(
            desc.channel_count,
            buf.channel_count(),
            desc.total_frames,
            buf.frame_count(),
        ));
    }
    let trace = analyze_gate_envelope(buf, &spec.gate)?;
    let (total, sr) = (desc.total_frames, desc.sample_rate_hz);
    let (min_sil, min_act) = (
        ms_to_frames(spec.min_silence_ms, sr),
        ms_to_frames(spec.min_active_ms, sr),
    );
    let (pre_pad, post_pad) = (
        ms_to_frames(spec.pre_pad_ms, sr),
        ms_to_frames(spec.post_pad_ms, sr),
    );
    let (merge_gap, xfade_ov) = (
        ms_to_frames(spec.merge_gap_threshold_ms, sr),
        ms_to_frames(spec.crossfade_overlap_ms, sr),
    );

    let (mut bridged_gaps, mut discarded_glitches) = (Vec::new(), Vec::new());
    let mut merged: Vec<RawActiveSpan> = Vec::new();
    for span in trace.raw_active_spans {
        if let Some(prev) = merged.last_mut() {
            if span.start_frame <= prev.end_frame {
                *prev = measure_raw_span(buf, prev.start_frame, prev.end_frame.max(span.end_frame));
                continue;
            }
            let gap = span.start_frame - prev.end_frame;
            if gap < min_sil {
                bridged_gaps.push(BridgedGapRecord {
                    gap_start_frame: prev.end_frame,
                    gap_end_frame: span.start_frame,
                    gap_duration_ms: frames_to_ms(gap, sr),
                    reason: BridgeReason::BelowMinSilence,
                });
                *prev = measure_raw_span(buf, prev.start_frame, span.end_frame);
                continue;
            }
        }
        merged.push(span);
    }

    let req_peak = spec.gate.open_threshold_dbfs + spec.min_peak_margin_db;
    let mut surviving = Vec::new();
    for s in merged {
        let len = s.end_frame.saturating_sub(s.start_frame);
        let reason = if spec.min_active_scope == MinActiveScope::CoreActiveOnly && len < min_act {
            Some(DiscardReason::BelowMinActiveDuration)
        } else if spec.min_peak_margin_db > 0.0 && s.peak_dbfs < req_peak {
            Some(DiscardReason::BelowMinPeakMargin)
        } else {
            None
        };
        if let Some(reason) = reason {
            discarded_glitches.push(DiscardedShortSegment {
                local_start_frame: s.start_frame,
                local_end_frame: s.end_frame,
                duration_ms: frames_to_ms(len, sr),
                peak_dbfs: s.peak_dbfs,
                reason,
            });
        } else {
            surviving.push(s);
        }
    }

    let padded: Vec<PadTuple> = surviving
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut ls = s.start_frame.saturating_sub(pre_pad);
            let mut le = s.end_frame.saturating_add(post_pad).min(total);
            if i == 0 && spec.boundary_policy == ClipBoundaryPolicy::KeepLeadingSilence {
                ls = 0;
            }
            if i + 1 == surviving.len()
                && spec.boundary_policy == ClipBoundaryPolicy::KeepTrailingSilence
            {
                le = total;
            }
            (ls, le, s.start_frame, s.end_frame)
        })
        .collect();
    let resolved = resolve_pad_overlaps(
        padded,
        spec.overlap_policy,
        (pre_pad, post_pad, merge_gap, xfade_ov),
        sr,
        &mut bridged_gaps,
    );

    let mut post_filtered = Vec::with_capacity(resolved.len());
    for c in resolved {
        let len = c.1.saturating_sub(c.0);
        if spec.min_active_scope == MinActiveScope::AfterPadExpansion && len < min_act {
            let m = measure_raw_span(buf, c.0, c.1);
            discarded_glitches.push(DiscardedShortSegment {
                local_start_frame: c.0,
                local_end_frame: c.1,
                duration_ms: frames_to_ms(len, sr),
                peak_dbfs: m.peak_dbfs,
                reason: DiscardReason::BelowMinActiveDuration,
            });
            continue;
        }
        post_filtered.push(c);
    }

    let aligned = align_all_candidates(buf, &post_filtered, spec, xfade_ov, total);
    let mut retained_segments = Vec::with_capacity(aligned.len());
    let mut split_markers = BTreeSet::new();
    for (idx, ((ls, le, cs, ce), zc_s, zc_e)) in aligned.into_iter().enumerate() {
        let (pre_app, post_app) = (cs.saturating_sub(ls), le.saturating_sub(ce));
        let (fade_in, fade_out) =
            compute_segment_fades(le.saturating_sub(ls), pre_app, post_app, sr, spec);
        let m = measure_raw_span(buf, ls, le);
        let (tl_s, tl_e) = (
            desc.timeline_start_frame.saturating_add(ls as u64),
            desc.timeline_start_frame.saturating_add(le as u64),
        );
        if ls > 0 {
            split_markers.insert(tl_s);
        }
        if le < total {
            split_markers.insert(tl_e);
        }
        retained_segments.push(RetainedSegmentSpec {
            segment_id: (idx as u64) + 1,
            timeline_start_frame: tl_s,
            timeline_end_frame: tl_e,
            source_start_frame: desc.source_offset_frame.saturating_add(ls as u64),
            source_end_frame: desc.source_offset_frame.saturating_add(le as u64),
            local_start_frame: ls,
            local_end_frame: le,
            core_active_start_frame: cs,
            core_active_end_frame: ce,
            pre_pad_applied_frames: pre_app,
            post_pad_applied_frames: post_app,
            zero_cross_start: zc_s,
            zero_cross_end: zc_e,
            fade_in,
            fade_out,
            peak_dbfs: m.peak_dbfs,
            rms_dbfs: m.rms_dbfs,
        });
    }

    let stripped_silences = build_stripped_silences(
        desc,
        &trace.envelope_dbfs,
        &retained_segments,
        spec.operation_mode == StripOperationMode::SplitAndMuteSilence,
    );
    let audit = compute_audit_metrics(
        total,
        &retained_segments,
        &stripped_silences,
        &discarded_glitches,
        &bridged_gaps,
        trace.noise_floor_dbfs,
    );
    Ok(StripSilencePlan {
        clip_id: desc.clip_id,
        track_id: desc.track_id,
        sample_rate_hz: sr,
        operation_mode: spec.operation_mode,
        retained_segments,
        stripped_silences,
        discarded_glitches,
        bridged_gaps,
        split_markers,
        gate_transitions: trace.transitions,
        audit,
    })
}

pub fn verify_plan_invariants(
    desc: &AudioClipDescriptor,
    spec: &StripSilenceSpec,
    plan: &StripSilencePlan,
) -> Result<(), StripSilenceError> {
    let max_zc = ms_to_frames(spec.zero_crossing_window_ms, desc.sample_rate_hz) as i64;
    let max_ov = if spec.overlap_policy == PadOverlapPolicy::AllowOverlapForCrossfade {
        ms_to_frames(spec.crossfade_overlap_ms, desc.sample_rate_hz)
    } else {
        0
    };
    let inv = |s: String| Err(StripSilenceError::InvariantViolation(s));
    for (idx, seg) in plan.retained_segments.iter().enumerate() {
        if seg.local_start_frame >= seg.local_end_frame || seg.local_end_frame > desc.total_frames {
            return inv(format!(
                "保留片段 {} 区间 [{}..{}] 非法或超出总帧数 {}",
                seg.segment_id, seg.local_start_frame, seg.local_end_frame, desc.total_frames
            ));
        }
        if seg.fade_in.applied_frames + seg.fade_out.applied_frames > seg.duration_frames() {
            return inv(format!(
                "保留片段 {} 淡入淡出总帧数超过片段长度 {}",
                seg.segment_id,
                seg.duration_frames()
            ));
        }
        if seg.zero_cross_start.offset_frames.abs() > max_zc
            || seg.zero_cross_end.offset_frames.abs() > max_zc
        {
            return inv(format!(
                "保留片段 {} 过零点偏移超过允许窗口 {} 帧",
                seg.segment_id, max_zc
            ));
        }
        if idx > 0 {
            let prev = &plan.retained_segments[idx - 1];
            if seg.local_start_frame < prev.local_start_frame {
                return inv(format!("保留片段 {} 起始帧早于前一片段", seg.segment_id));
            }
            if prev.local_end_frame > seg.local_start_frame
                && prev.local_end_frame - seg.local_start_frame > max_ov
            {
                return inv(format!(
                    "保留片段 {} 与前一片段重叠超过允许上限 {} 帧",
                    seg.segment_id, max_ov
                ));
            }
        }
    }
    Ok(())
}

type PadTuple = (usize, usize, usize, usize);

fn resolve_pad_overlaps(
    cands: Vec<PadTuple>,
    policy: PadOverlapPolicy,
    (pre, post, merge_gap, xfade): (usize, usize, usize, usize),
    sr: u32,
    bridged: &mut Vec<BridgedGapRecord>,
) -> Vec<PadTuple> {
    let mut out: Vec<PadTuple> = Vec::with_capacity(cands.len());
    for mut curr in cands {
        if let Some(prev) = out.last_mut() {
            let ov = curr.0 < prev.1;
            let near = !ov && curr.0 - prev.1 <= merge_gap;
            match policy {
                PadOverlapPolicy::MergeOverlappingRegions if ov || near => {
                    bridged.push(BridgedGapRecord {
                        gap_start_frame: prev.3,
                        gap_end_frame: curr.2,
                        gap_duration_ms: frames_to_ms(curr.2.saturating_sub(prev.3), sr),
                        reason: BridgeReason::PadOverlapMerged,
                    });
                    prev.1 = prev.1.max(curr.1);
                    prev.3 = prev.3.max(curr.3);
                    continue;
                }
                PadOverlapPolicy::SplitAtMidpoint if ov => {
                    let mid = ((curr.0 + prev.1) / 2).clamp(prev.3, curr.2);
                    prev.1 = mid;
                    curr.0 = mid;
                }
                PadOverlapPolicy::TrimProportionally if ov => {
                    let avail = curr.2.saturating_sub(prev.3);
                    let req = post.saturating_add(pre);
                    let share = if req == 0 {
                        avail / 2
                    } else {
                        ((avail as f64) * (post as f64) / (req as f64)).round() as usize
                    };
                    let split = prev.3.saturating_add(share).min(curr.2);
                    prev.1 = split;
                    curr.0 = split;
                }
                PadOverlapPolicy::AllowOverlapForCrossfade if ov && prev.1 - curr.0 > xfade => {
                    let excess = (prev.1 - curr.0) - xfade;
                    prev.1 = prev.1.saturating_sub(excess / 2).max(prev.3);
                    curr.0 = curr.0.saturating_add(excess - excess / 2).min(curr.2);
                }
                _ => {}
            }
        }
        out.push(curr);
    }
    out
}

fn align_all_candidates(
    buf: &MultiChannelAudioBuffer,
    cands: &[PadTuple],
    spec: &StripSilenceSpec,
    xfade: usize,
    total: usize,
) -> Vec<(PadTuple, ZeroCrossingAdjustment, ZeroCrossingAdjustment)> {
    let mut out: Vec<(PadTuple, ZeroCrossingAdjustment, ZeroCrossingAdjustment)> =
        Vec::with_capacity(cands.len());
    let allow_xf = spec.overlap_policy == PadOverlapPolicy::AllowOverlapForCrossfade;
    let mk_disabled = |frame: usize| ZeroCrossingAdjustment {
        original_frame: frame,
        aligned_frame: frame,
        offset_frames: 0,
        offset_ms: 0.0,
        boundary_max_abs: buf.max_abs_at_frame(frame.min(total.saturating_sub(1))),
        status: ZeroCrossingStatus::Disabled,
    };
    for (i, &(ls, le, cs, ce)) in cands.iter().enumerate() {
        let left_lim = if i == 0 {
            0
        } else if allow_xf {
            out[i - 1].0.1.saturating_sub(xfade)
        } else {
            out[i - 1].0.1
        };
        let right_lim = if i + 1 == cands.len() {
            total
        } else if allow_xf {
            cands[i + 1].0.saturating_add(xfade).min(total)
        } else {
            cands[i + 1].0
        };
        let zc_s = if spec.align_start_zero_crossing {
            align_zero_crossing(buf, ls, (left_lim, cs.max(ls)), true, spec)
        } else {
            mk_disabled(ls)
        };
        let zc_e = if spec.align_end_zero_crossing {
            align_zero_crossing(
                buf,
                le,
                (ce.max(zc_s.aligned_frame + 1).min(right_lim), right_lim),
                false,
                spec,
            )
        } else {
            mk_disabled(le)
        };
        let fs = zc_s.aligned_frame;
        let fe = zc_e.aligned_frame.max(fs + 1).min(total);
        out.push(((fs, fe, cs.clamp(fs, fe), ce.clamp(fs, fe)), zc_s, zc_e));
    }
    out
}

fn align_zero_crossing(
    buf: &MultiChannelAudioBuffer,
    target: usize,
    (min_b, max_b): (usize, usize),
    is_start: bool,
    spec: &StripSilenceSpec,
) -> ZeroCrossingAdjustment {
    let total = buf.frame_count();
    let clamped = target.clamp(min_b, max_b);
    if spec.zero_crossing_policy == ZeroCrossingPolicy::Disabled {
        return ZeroCrossingAdjustment {
            original_frame: clamped,
            aligned_frame: clamped,
            offset_frames: 0,
            offset_ms: 0.0,
            boundary_max_abs: buf.max_abs_at_frame(clamped.min(total.saturating_sub(1))),
            status: ZeroCrossingStatus::Disabled,
        };
    }
    let win = ms_to_frames(spec.zero_crossing_window_ms, buf.sample_rate_hz);
    let (lo, hi) = match spec.zero_crossing_policy {
        ZeroCrossingPolicy::OutwardExpandOnly if is_start => {
            (clamped.saturating_sub(win).max(min_b), clamped)
        }
        ZeroCrossingPolicy::OutwardExpandOnly => (clamped, clamped.saturating_add(win).min(max_b)),
        ZeroCrossingPolicy::InwardShrinkOnly if is_start => {
            (clamped, clamped.saturating_add(win).min(max_b))
        }
        ZeroCrossingPolicy::InwardShrinkOnly => (clamped.saturating_sub(win).max(min_b), clamped),
        _ => (
            clamped.saturating_sub(win).max(min_b),
            clamped.saturating_add(win).min(max_b),
        ),
    };
    let hi_c = hi.min(total.saturating_sub(1));
    let (mut best_ex, mut best_min): (Option<(usize, f64, usize)>, Option<(usize, f64, usize)>) =
        (None, None);
    let update = |slot: &mut Option<(usize, f64, usize)>, idx: usize, score: f64, dist: usize| {
        if match *slot {
            None => true,
            Some((_, bs, bd)) => score < bs - 1.0e-9 || ((score - bs).abs() <= 1.0e-9 && dist < bd),
        } {
            *slot = Some((idx, score, dist));
        }
    };
    for idx in lo.min(hi_c)..=hi_c {
        let (dist, amp, zc) = (
            idx.abs_diff(clamped),
            buf.max_abs_at_frame(idx),
            is_zero_crossing_at(buf, idx, spec.zero_crossing_policy),
        );
        let (exact, score) = match spec.multichannel_zc_strategy {
            MultiChannelZeroCrossStrategy::PrimaryChannelZero => (zc, buf.sample_at(0, idx).abs()),
            MultiChannelZeroCrossStrategy::MinimumCombinedAmplitude => (
                zc || amp <= spec.zero_tolerance_linear,
                buf.sum_abs_at_frame(idx),
            ),
            MultiChannelZeroCrossStrategy::ExactAllChannelsWithinTolerance => {
                (zc && amp <= spec.zero_tolerance_linear, amp)
            }
        };
        if exact {
            update(&mut best_ex, idx, score, dist);
        }
        update(&mut best_min, idx, score, dist);
    }
    let (chosen, status) = if let Some((idx, _, _)) = best_ex {
        (
            idx,
            if buf.max_abs_at_frame(idx) <= spec.zero_tolerance_linear {
                ZeroCrossingStatus::AlignedExact
            } else {
                ZeroCrossingStatus::AlignedMinAmplitude
            },
        )
    } else if let Some((idx, _, _)) = best_min {
        if spec.multichannel_zc_strategy
            == MultiChannelZeroCrossStrategy::ExactAllChannelsWithinTolerance
            && buf.max_abs_at_frame(idx) > spec.zero_tolerance_linear
        {
            (idx, ZeroCrossingStatus::FallbackNoCrossing)
        } else {
            (idx, ZeroCrossingStatus::AlignedMinAmplitude)
        }
    } else {
        (clamped, ZeroCrossingStatus::ClampedToBound)
    };
    let aligned_frame = if !is_start && target == total && chosen == total - 1 {
        total
    } else {
        chosen.clamp(min_b, max_b)
    };
    let offset_frames = (aligned_frame as i64) - (target as i64);
    let offset_ms = if offset_frames < 0 {
        -frames_to_ms(offset_frames.unsigned_abs() as usize, buf.sample_rate_hz)
    } else {
        frames_to_ms(offset_frames as usize, buf.sample_rate_hz)
    };
    ZeroCrossingAdjustment {
        original_frame: target,
        aligned_frame,
        offset_frames,
        offset_ms,
        boundary_max_abs: buf.max_abs_at_frame(aligned_frame.min(total.saturating_sub(1))),
        status,
    }
}

fn is_zero_crossing_at(
    buf: &MultiChannelAudioBuffer,
    frame: usize,
    policy: ZeroCrossingPolicy,
) -> bool {
    if frame == 0 || frame >= buf.frame_count() {
        return buf
            .sample_at(0, frame.min(buf.frame_count().saturating_sub(1)))
            .abs()
            <= FLOOR_LINEAR_EPSILON;
    }
    let (prev, curr) = (buf.sample_at(0, frame - 1), buf.sample_at(0, frame));
    match policy {
        ZeroCrossingPolicy::RisingEdgeOnly => {
            prev <= 0.0 && curr >= 0.0 && (prev < 0.0 || curr > 0.0)
        }
        ZeroCrossingPolicy::FallingEdgeOnly => {
            prev >= 0.0 && curr <= 0.0 && (prev > 0.0 || curr < 0.0)
        }
        _ => (prev <= 0.0 && curr >= 0.0) || (prev >= 0.0 && curr <= 0.0),
    }
}

fn compute_segment_fades(
    seg_len: usize,
    pre_pad: usize,
    post_pad: usize,
    sr: u32,
    spec: &StripSilenceSpec,
) -> (FadeSegmentSpec, FadeSegmentSpec) {
    let req_in = if spec.enable_fade_in {
        ms_to_frames(spec.fade_in_ms, sr)
    } else {
        0
    };
    let req_out = if spec.enable_fade_out {
        ms_to_frames(spec.fade_out_ms, sr)
    } else {
        0
    };
    let (mut app_in, mut app_out) = (req_in, req_out);
    if spec.fade_placement == FadePlacementMode::InsidePadZoneOnly {
        app_in = app_in.min(pre_pad);
        app_out = app_out.min(post_pad);
    }
    let budget = (((seg_len as f64) * spec.max_fade_coverage_ratio).floor() as usize).min(seg_len);
    if app_in.saturating_add(app_out) > budget {
        match spec.short_segment_fade_policy {
            ShortSegmentFadePolicy::ProportionalScale => {
                app_in = ((budget as f64) * (app_in as f64)
                    / (app_in.saturating_add(app_out).max(1) as f64))
                    .floor() as usize;
                app_out = budget.saturating_sub(app_in);
            }
            ShortSegmentFadePolicy::ClampHalfEach => {
                app_in = app_in.min(budget / 2);
                app_out = app_out.min(budget.saturating_sub(app_in));
            }
            ShortSegmentFadePolicy::PrioritizeFadeOut => {
                app_out = app_out.min(budget);
                app_in = app_in.min(budget.saturating_sub(app_out));
            }
        }
    }
    let mk = |en: bool, req: usize, app: usize, shape: FadeCurveShape| FadeSegmentSpec {
        enabled: en && app > 0,
        requested_frames: req,
        applied_frames: app,
        applied_ms: frames_to_ms(app, sr),
        shape,
        was_clamped: en && app < req,
    };
    (
        mk(spec.enable_fade_in, req_in, app_in, spec.fade_in_shape),
        mk(spec.enable_fade_out, req_out, app_out, spec.fade_out_shape),
    )
}

fn link_sidechain_channels(chs: &[Vec<f64>], mode: ChannelLinkMode) -> Vec<f64> {
    let (frames, n) = (chs.first().map_or(0, Vec::len), chs.len());
    (0..frames)
        .map(|i| match mode {
            ChannelLinkMode::PrimaryChannelOnly => chs[0][i].abs(),
            ChannelLinkMode::MaxPeakLinked => chs.iter().fold(0.0_f64, |m, c| m.max(c[i].abs())),
            ChannelLinkMode::RmsPowerSumLinked => {
                (chs.iter().map(|c| c[i] * c[i]).sum::<f64>() / (n as f64)).sqrt()
            }
            ChannelLinkMode::MidSideCenterWeighted if n >= 2 => {
                let (mid, side) = (0.5 * (chs[0][i] + chs[1][i]), 0.5 * (chs[0][i] - chs[1][i]));
                (0.75 * mid.abs() + 0.25 * side.abs()).max(mid.abs())
            }
            ChannelLinkMode::MidSideCenterWeighted => chs[0][i].abs(),
        })
        .collect()
}

fn compute_envelope_linear(linked: &[f64], sr: u32, cfg: &HysteresisGateConfig) -> Vec<f64> {
    let n = linked.len();
    if n == 0 {
        return Vec::new();
    }
    let sliding_rms = |win_frames: usize| -> Vec<f64> {
        let win = win_frames.max(1);
        let (mut out, mut sum_sq) = (Vec::with_capacity(n), 0.0_f64);
        for (i, &v) in linked.iter().enumerate() {
            sum_sq += v * v;
            if i >= win {
                sum_sq = (sum_sq - linked[i - win] * linked[i - win]).max(0.0);
            }
            out.push((sum_sq / ((i + 1).min(win) as f64)).sqrt());
        }
        out
    };
    match cfg.detection_mode {
        EnvelopeDetectionMode::PeakInstantaneous => linked.to_vec(),
        EnvelopeDetectionMode::RmsSlidingWindow => sliding_rms(ms_to_frames(cfg.rms_window_ms, sr)),
        EnvelopeDetectionMode::HybridPeakRms => {
            let rms = sliding_rms(ms_to_frames(cfg.rms_window_ms, sr));
            let wp = cfg.hybrid_peak_weight;
            (0..n)
                .map(|i| wp * linked[i] + (1.0 - wp) * rms[i])
                .collect()
        }
        EnvelopeDetectionMode::TruePeakOversampled => (0..n)
            .map(|i| {
                let (s0, s1, s2, s3) = (
                    linked[i.saturating_sub(1)],
                    linked[i],
                    linked[(i + 1).min(n - 1)],
                    linked[(i + 2).min(n - 1)],
                );
                s1.max((0.5625 * (s1 + s2) - 0.0625 * (s0 + s3)).abs())
            })
            .collect(),
    }
}

fn measure_raw_span(buf: &MultiChannelAudioBuffer, start: usize, end: usize) -> RawActiveSpan {
    let ce = end.min(buf.frame_count());
    let cs = start.min(ce);
    let (mut peak, mut sum_sq, mut cnt) = (0.0_f64, 0.0_f64, 0_usize);
    for ch in &buf.channels {
        for &s in &ch[cs..ce] {
            peak = peak.max(s.abs());
            sum_sq += s * s;
            cnt += 1;
        }
    }
    RawActiveSpan {
        start_frame: cs,
        end_frame: ce,
        peak_dbfs: linear_to_dbfs(peak),
        rms_dbfs: linear_to_dbfs(if cnt > 0 {
            (sum_sq / (cnt as f64)).sqrt()
        } else {
            0.0
        }),
    }
}

fn build_stripped_silences(
    desc: &AudioClipDescriptor,
    env: &[f64],
    retained: &[RetainedSegmentSpec],
    muted_in_place: bool,
) -> Vec<StrippedSilenceRegion> {
    let mut regions = Vec::new();
    let (mut cursor, mut next_id) = (0_usize, 1_u64);
    let mut push_region = |s: usize, e: usize| {
        if e <= s {
            return;
        }
        let (ce, cs) = (e.min(env.len()), s.min(e.min(env.len())));
        let avg = if cs >= ce {
            MIN_THRESHOLD_DBFS
        } else {
            env[cs..ce].iter().sum::<f64>() / ((ce - cs) as f64)
        };
        regions.push(StrippedSilenceRegion {
            region_id: next_id,
            timeline_start_frame: desc.timeline_start_frame.saturating_add(s as u64),
            timeline_end_frame: desc.timeline_start_frame.saturating_add(e as u64),
            local_start_frame: s,
            local_end_frame: e,
            duration_ms: frames_to_ms(e - s, desc.sample_rate_hz),
            average_level_dbfs: avg,
            muted_in_place,
        });
        next_id += 1;
    };
    for seg in retained {
        push_region(cursor, seg.local_start_frame);
        cursor = cursor.max(seg.local_end_frame);
    }
    push_region(cursor, desc.total_frames);
    regions
}

fn compute_audit_metrics(
    total_input_frames: usize,
    retained: &[RetainedSegmentSpec],
    stripped: &[StrippedSilenceRegion],
    discarded: &[DiscardedShortSegment],
    bridged: &[BridgedGapRecord],
    noise_floor_dbfs: f64,
) -> StripSilenceAuditMetrics {
    let stripped_total: usize = stripped
        .iter()
        .map(|r| r.local_end_frame.saturating_sub(r.local_start_frame))
        .sum();
    let (mut zc_hits, mut clamped_fade_count) = (0_usize, 0_usize);
    for seg in retained {
        for adj in [&seg.zero_cross_start, &seg.zero_cross_end] {
            if matches!(
                adj.status,
                ZeroCrossingStatus::AlignedExact | ZeroCrossingStatus::AlignedMinAmplitude
            ) {
                zc_hits += 1;
            }
        }
        clamped_fade_count +=
            usize::from(seg.fade_in.was_clamped) + usize::from(seg.fade_out.was_clamped);
    }
    let (mut discard_counts_by_reason, mut bridge_counts_by_reason) =
        (BTreeMap::new(), BTreeMap::new());
    for d in discarded {
        *discard_counts_by_reason.entry(d.reason).or_insert(0) += 1;
    }
    for b in bridged {
        *bridge_counts_by_reason.entry(b.reason).or_insert(0) += 1;
    }
    StripSilenceAuditMetrics {
        total_input_frames,
        retained_total_frames: total_input_frames.saturating_sub(stripped_total),
        stripped_total_frames: stripped_total,
        silence_reduction_ratio: if total_input_frames == 0 {
            0.0
        } else {
            (stripped_total as f64) / (total_input_frames as f64)
        },
        retained_segment_count: retained.len(),
        stripped_region_count: stripped.len(),
        discard_counts_by_reason,
        bridge_counts_by_reason,
        zero_cross_hits: zc_hits,
        clamped_fade_count,
        noise_floor_dbfs,
    }
}

fn check_sr(sr: u32) -> Result<(), StripSilenceError> {
    if (MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
        Ok(())
    } else {
        Err(StripSilenceError::InvalidSampleRate(sr))
    }
}
fn check_duration(n: &str, v: f64, cap: f64) -> Result<(), StripSilenceError> {
    if v.is_finite() && v >= 0.0 && v <= cap {
        Ok(())
    } else {
        Err(StripSilenceError::InvalidDurationParameter(
            String::from(n),
            v,
        ))
    }
}
fn check_ratio(n: &str, v: f64) -> Result<(), StripSilenceError> {
    if v.is_finite() && (0.0..=1.0).contains(&v) {
        Ok(())
    } else {
        Err(StripSilenceError::InvalidRatioParameter(String::from(n), v))
    }
}

#[cfg(test)]
mod tests;
