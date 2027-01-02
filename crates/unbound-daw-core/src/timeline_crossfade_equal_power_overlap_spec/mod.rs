use core::f64::consts::{FRAC_PI_2, PI};
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MIN_CROSSFADE_MS: f64 = 2.0;
const DEFAULT_MAX_CROSSFADE_MS: f64 = 50.0;
const DEFAULT_CROSSFADE_MS: f64 = 10.0;
const DEFAULT_MAX_CLIP_RATIO: f64 = 0.5;
const DEFAULT_ZERO_CROSS_RADIUS_MS: f64 = 5.0;
const DEFAULT_EQUAL_POWER_TOLERANCE: f64 = 1e-5;
const DEFAULT_EQUAL_GAIN_TOLERANCE: f64 = 1e-6;
const DEFAULT_ZERO_CLICK_EDGE_EPS: f64 = 1e-6;
const DEFAULT_SYMMETRY_TOLERANCE: f64 = 1e-6;
const DEFAULT_LOG_TENSION: f64 = 2.0;
const MAX_TRACK_CROSSFADES: usize = 2048;
const MIN_VERIFY_SAMPLES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OverlapKey {
    pub track_id: TrackId,
    pub outgoing_clip_id: ClipId,
    pub incoming_clip_id: ClipId,
}

impl OverlapKey {
    pub fn new(track_id: TrackId, outgoing_clip_id: ClipId, incoming_clip_id: ClipId) -> Self {
        Self {
            track_id,
            outgoing_clip_id,
            incoming_clip_id,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CrossfadeCurveType {
    #[default]
    EqualPower,
    EqualGain,
    SCurve,
    Logarithmic,
}

impl CrossfadeCurveType {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率曲线",
            Self::EqualGain => "等增益线性曲线",
            Self::SCurve => "余弦平缓曲线",
            Self::Logarithmic => "对数曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverlapClampReason {
    None,
    ClampedToMinMs,
    ClampedToMaxMs,
    ClampedToOutgoingRatio,
    ClampedToIncomingRatio,
    ClampedToHandleLimit,
    ZeroCrossSnapped,
}

impl OverlapClampReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "未触发钳位",
            Self::ClampedToMinMs => "已钳位至最小时长",
            Self::ClampedToMaxMs => "已钳位至最大时长",
            Self::ClampedToOutgoingRatio => "已钳位至前切片占比上限",
            Self::ClampedToIncomingRatio => "已钳位至后切片占比上限",
            Self::ClampedToHandleLimit => "已钳位至可用余量上限",
            Self::ZeroCrossSnapped => "已吸附至零交叉点",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CrossfadeSpecError {
    EmptyClipDuration {
        clip_id: ClipId,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    NonFiniteParameter,
    InvalidDurationBounds,
    InvalidClipRatio {
        ratio: f64,
    },
    InvalidNormalizedPosition {
        position: f64,
    },
    InvalidCenterBias {
        bias: f64,
    },
    InvalidLogTension {
        tension: f64,
    },
    InvalidTolerance,
    SameClipOverlap {
        clip_id: ClipId,
    },
    CrossTrackOverlap {
        outgoing_track: TrackId,
        incoming_track: TrackId,
    },
    NonAdjacentClips {
        outgoing_clip_id: ClipId,
        incoming_clip_id: ClipId,
    },
    TrackCapacityExceeded {
        track_id: TrackId,
        limit: usize,
    },
    OverlapNotFound,
    SampleCountTooSmall,
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    ZeroClickBoundaryViolation,
    SymmetryViolation,
    EnergyConservationViolation,
    FrameOverflow,
    FrameUnderflow,
}

impl fmt::Display for CrossfadeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipDuration { clip_id } => {
                write!(f, "切片 {} 的时长必须大于零", clip_id.0)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {} 无效，必须大于零", sample_rate_hz)
            }
            Self::NonFiniteParameter => write!(f, "交叉淡化参数包含非有限数值"),
            Self::InvalidDurationBounds => {
                write!(f, "交叉淡化最小时长、默认时长与最大时长范围无效")
            }
            Self::InvalidClipRatio { ratio } => {
                write!(f, "切片占比上限 {} 无效，必须位于零与零点五之间", ratio)
            }
            Self::InvalidNormalizedPosition { position } => {
                write!(f, "归一化位置 {} 无效，必须位于零到一之间", position)
            }
            Self::InvalidCenterBias { bias } => {
                write!(f, "中心偏移 {} 无效，必须位于负一到一之间", bias)
            }
            Self::InvalidLogTension { tension } => {
                write!(f, "对数曲线张力 {} 无效，必须大于零", tension)
            }
            Self::InvalidTolerance => write!(f, "校验容差必须为正有限数值"),
            Self::SameClipOverlap { clip_id } => {
                write!(f, "切片 {} 不能与自身建立交叉淡化", clip_id.0)
            }
            Self::CrossTrackOverlap {
                outgoing_track,
                incoming_track,
            } => {
                write!(
                    f,
                    "跨轨道切片不能建立交叉淡化（轨道 {} 与轨道 {}）",
                    outgoing_track.0, incoming_track.0
                )
            }
            Self::NonAdjacentClips {
                outgoing_clip_id,
                incoming_clip_id,
            } => {
                write!(
                    f,
                    "切片 {} 与切片 {} 之间不存在有效衔接或重叠区间",
                    outgoing_clip_id.0, incoming_clip_id.0
                )
            }
            Self::TrackCapacityExceeded { track_id, limit } => {
                write!(f, "轨道 {} 的交叉淡化记录已达上限 {}", track_id.0, limit)
            }
            Self::OverlapNotFound => write!(f, "未找到指定的交叉淡化记录"),
            Self::SampleCountTooSmall => write!(f, "采样点数量过少，无法执行曲线校验"),
            Self::BufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "音频缓冲长度不匹配，期望 {} 帧，实际 {} 帧",
                    expected, actual
                )
            }
            Self::ZeroClickBoundaryViolation => write!(f, "交叉淡化边界不满足零点击收敛约束"),
            Self::SymmetryViolation => write!(f, "交叉淡化曲线不满足对称性约束"),
            Self::EnergyConservationViolation => write!(f, "交叉淡化曲线能量或增益守恒校验失败"),
            Self::FrameOverflow => write!(f, "采样帧位置发生正向溢出"),
            Self::FrameUnderflow => write!(f, "采样帧位置发生负向溢出"),
        }
    }
}

impl core::error::Error for CrossfadeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlapClampPolicy {
    pub min_duration_ms: f64,
    pub max_duration_ms: f64,
    pub default_duration_ms: f64,
    pub max_clip_ratio: f64,
    pub zero_cross_radius_ms: f64,
    pub equal_power_tolerance: f64,
    pub equal_gain_tolerance: f64,
    pub zero_click_edge_eps: f64,
    pub symmetry_tolerance: f64,
}

impl Default for OverlapClampPolicy {
    fn default() -> Self {
        Self {
            min_duration_ms: DEFAULT_MIN_CROSSFADE_MS,
            max_duration_ms: DEFAULT_MAX_CROSSFADE_MS,
            default_duration_ms: DEFAULT_CROSSFADE_MS,
            max_clip_ratio: DEFAULT_MAX_CLIP_RATIO,
            zero_cross_radius_ms: DEFAULT_ZERO_CROSS_RADIUS_MS,
            equal_power_tolerance: DEFAULT_EQUAL_POWER_TOLERANCE,
            equal_gain_tolerance: DEFAULT_EQUAL_GAIN_TOLERANCE,
            zero_click_edge_eps: DEFAULT_ZERO_CLICK_EDGE_EPS,
            symmetry_tolerance: DEFAULT_SYMMETRY_TOLERANCE,
        }
    }
}

impl OverlapClampPolicy {
    pub fn validate(&self) -> Result<(), CrossfadeSpecError> {
        let values = [
            self.min_duration_ms,
            self.max_duration_ms,
            self.default_duration_ms,
            self.max_clip_ratio,
            self.zero_cross_radius_ms,
            self.equal_power_tolerance,
            self.equal_gain_tolerance,
            self.zero_click_edge_eps,
            self.symmetry_tolerance,
        ];
        if values.iter().any(|v| !v.is_finite()) {
            return Err(CrossfadeSpecError::NonFiniteParameter);
        }
        if self.min_duration_ms <= 0.0
            || self.max_duration_ms < self.min_duration_ms
            || self.default_duration_ms < self.min_duration_ms
            || self.default_duration_ms > self.max_duration_ms
            || self.zero_cross_radius_ms < 0.0
        {
            return Err(CrossfadeSpecError::InvalidDurationBounds);
        }
        if self.max_clip_ratio <= 0.0 || self.max_clip_ratio > DEFAULT_MAX_CLIP_RATIO {
            return Err(CrossfadeSpecError::InvalidClipRatio {
                ratio: self.max_clip_ratio,
            });
        }
        if self.equal_power_tolerance <= 0.0
            || self.equal_gain_tolerance <= 0.0
            || self.zero_click_edge_eps <= 0.0
            || self.symmetry_tolerance <= 0.0
        {
            return Err(CrossfadeSpecError::InvalidTolerance);
        }
        Ok(())
    }

    pub fn min_duration_default_ms() -> f64 {
        DEFAULT_MIN_CROSSFADE_MS
    }

    pub fn max_duration_default_ms() -> f64 {
        DEFAULT_MAX_CROSSFADE_MS
    }

    pub fn default_duration_default_ms() -> f64 {
        DEFAULT_CROSSFADE_MS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipSpan {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_frame: u64,
    pub end_frame: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
}

impl ClipSpan {
    pub fn duration_frames(&self) -> Result<u64, CrossfadeSpecError> {
        if self.end_frame <= self.start_frame {
            return Err(CrossfadeSpecError::EmptyClipDuration {
                clip_id: self.clip_id,
            });
        }
        Ok(self.end_frame - self.start_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeCurveParams {
    pub curve: CrossfadeCurveType,
    pub center_bias: f64,
    pub log_tension: f64,
}

impl Default for CrossfadeCurveParams {
    fn default() -> Self {
        Self::symmetric(CrossfadeCurveType::EqualPower)
    }
}

impl CrossfadeCurveParams {
    pub fn symmetric(curve: CrossfadeCurveType) -> Self {
        Self {
            curve,
            center_bias: 0.0,
            log_tension: DEFAULT_LOG_TENSION,
        }
    }

    pub fn validate(&self) -> Result<(), CrossfadeSpecError> {
        if !self.center_bias.is_finite() || !self.log_tension.is_finite() {
            return Err(CrossfadeSpecError::NonFiniteParameter);
        }
        if !(-1.0..=1.0).contains(&self.center_bias) {
            return Err(CrossfadeSpecError::InvalidCenterBias {
                bias: self.center_bias,
            });
        }
        if self.log_tension <= 0.0 {
            return Err(CrossfadeSpecError::InvalidLogTension {
                tension: self.log_tension,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeGains {
    pub out_gain: f64,
    pub in_gain: f64,
}

impl FadeGains {
    pub fn gain_sum(self) -> f64 {
        self.out_gain + self.in_gain
    }

    pub fn power_sum(self) -> f64 {
        self.out_gain * self.out_gain + self.in_gain * self.in_gain
    }

    pub fn power_db(self) -> f64 {
        let p = self.power_sum();
        if p <= 0.0 {
            f64::NEG_INFINITY
        } else {
            10.0 * p.log10()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClampedOverlapWindow {
    pub start_frame: u64,
    pub end_frame: u64,
    pub center_frame: u64,
    pub duration_frames: u64,
    pub requested_ms: f64,
    pub duration_ms: f64,
    pub clamp_reasons: BTreeSet<OverlapClampReason>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SeamVerificationReport {
    pub sample_count: usize,
    pub max_equal_power_error: f64,
    pub max_equal_gain_error: f64,
    pub start_edge_error: f64,
    pub end_edge_error: f64,
    pub max_symmetry_error: f64,
    pub midpoint_out_gain: f64,
    pub midpoint_in_gain: f64,
    pub is_zero_click_valid: bool,
    pub is_symmetric: bool,
    pub is_energy_preserving: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeRecord {
    pub key: OverlapKey,
    pub window: ClampedOverlapWindow,
    pub params: CrossfadeCurveParams,
    pub report: SeamVerificationReport,
}

pub fn ms_to_frames(duration_ms: f64, sample_rate_hz: u32) -> Result<u64, CrossfadeSpecError> {
    if sample_rate_hz == 0 {
        return Err(CrossfadeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(CrossfadeSpecError::NonFiniteParameter);
    }
    let frames = (duration_ms * f64::from(sample_rate_hz) / 1000.0).round();
    if !frames.is_finite() || frames < 0.0 || frames > u64::MAX as f64 {
        return Err(CrossfadeSpecError::FrameOverflow);
    }
    Ok(frames as u64)
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> Result<f64, CrossfadeSpecError> {
    if sample_rate_hz == 0 {
        return Err(CrossfadeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(frames as f64 * 1000.0 / f64::from(sample_rate_hz))
}

fn shape_log(u: f64, tension: f64) -> f64 {
    let denom = 1.0 - (-tension).exp();
    if denom.abs() <= f64::EPSILON {
        u
    } else {
        (1.0 - (-tension * u).exp()) / denom
    }
}

pub fn evaluate_curve(
    params: CrossfadeCurveParams,
    position: f64,
) -> Result<FadeGains, CrossfadeSpecError> {
    params.validate()?;
    if !position.is_finite() || !(0.0..=1.0).contains(&position) {
        return Err(CrossfadeSpecError::InvalidNormalizedPosition { position });
    }
    let t = if position == 0.0 {
        0.0
    } else if position == 1.0 {
        1.0
    } else if params.center_bias == 0.0 {
        position
    } else {
        let exponent = 2.0_f64.powf(-params.center_bias);
        position.powf(exponent).clamp(0.0, 1.0)
    };
    let (out_gain, in_gain) = match params.curve {
        CrossfadeCurveType::EqualPower => {
            let angle = t * FRAC_PI_2;
            (angle.cos(), angle.sin())
        }
        CrossfadeCurveType::EqualGain => (1.0 - t, t),
        CrossfadeCurveType::SCurve => {
            let smooth = 0.5 * (1.0 - (t * PI).cos());
            (1.0 - smooth, smooth)
        }
        CrossfadeCurveType::Logarithmic => {
            let in_val = shape_log(t, params.log_tension);
            let out_val = shape_log(1.0 - t, params.log_tension);
            (out_val, in_val)
        }
    };
    Ok(FadeGains {
        out_gain: out_gain.clamp(0.0, 1.0),
        in_gain: in_gain.clamp(0.0, 1.0),
    })
}

pub fn find_nearest_zero_cross(
    samples: &[f64],
    anchor_index: usize,
    radius_frames: usize,
) -> Option<usize> {
    if samples.len() < 2 || anchor_index >= samples.len() {
        return None;
    }
    let low = anchor_index.saturating_sub(radius_frames);
    let high = anchor_index
        .saturating_add(radius_frames)
        .min(samples.len() - 1);
    let mut best: Option<(usize, usize)> = None;
    for idx in low..high {
        let a = samples[idx];
        let b = samples[idx + 1];
        if !a.is_finite() || !b.is_finite() {
            continue;
        }
        let crosses = (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0);
        if crosses {
            let chosen = if a.abs() <= b.abs() { idx } else { idx + 1 };
            let dist = chosen.abs_diff(anchor_index);
            match best {
                None => best = Some((dist, chosen)),
                Some((best_dist, best_idx))
                    if dist < best_dist || (dist == best_dist && chosen < best_idx) =>
                {
                    best = Some((dist, chosen));
                }
                _ => {}
            }
        }
    }
    best.map(|(_, idx)| idx)
}

pub fn clamp_overlap_window(
    outgoing: ClipSpan,
    incoming: ClipSpan,
    requested_ms: f64,
    sample_rate_hz: u32,
    policy: &OverlapClampPolicy,
) -> Result<ClampedOverlapWindow, CrossfadeSpecError> {
    policy.validate()?;
    if sample_rate_hz == 0 {
        return Err(CrossfadeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    if !requested_ms.is_finite() {
        return Err(CrossfadeSpecError::NonFiniteParameter);
    }
    if outgoing.clip_id == incoming.clip_id {
        return Err(CrossfadeSpecError::SameClipOverlap {
            clip_id: outgoing.clip_id,
        });
    }
    if outgoing.track_id != incoming.track_id {
        return Err(CrossfadeSpecError::CrossTrackOverlap {
            outgoing_track: outgoing.track_id,
            incoming_track: incoming.track_id,
        });
    }
    let out_len = outgoing.duration_frames()?;
    let in_len = incoming.duration_frames()?;
    if incoming.start_frame > outgoing.end_frame || incoming.end_frame <= outgoing.start_frame {
        return Err(CrossfadeSpecError::NonAdjacentClips {
            outgoing_clip_id: outgoing.clip_id,
            incoming_clip_id: incoming.clip_id,
        });
    }

    let mut reasons = BTreeSet::new();
    let mut target_ms = requested_ms;
    if target_ms < policy.min_duration_ms {
        target_ms = policy.min_duration_ms;
        reasons.insert(OverlapClampReason::ClampedToMinMs);
    }
    if target_ms > policy.max_duration_ms {
        target_ms = policy.max_duration_ms;
        reasons.insert(OverlapClampReason::ClampedToMaxMs);
    }

    let mut target_frames = ms_to_frames(target_ms, sample_rate_hz)?.max(1);

    let max_out_frames = ((out_len as f64) * policy.max_clip_ratio).floor() as u64;
    let max_in_frames = ((in_len as f64) * policy.max_clip_ratio).floor() as u64;
    let safe_out_cap = max_out_frames.max(1);
    let safe_in_cap = max_in_frames.max(1);

    if target_frames > safe_out_cap {
        target_frames = safe_out_cap;
        reasons.insert(OverlapClampReason::ClampedToOutgoingRatio);
    }
    if target_frames > safe_in_cap {
        target_frames = safe_in_cap;
        reasons.insert(OverlapClampReason::ClampedToIncomingRatio);
    }

    let natural_overlap = outgoing.end_frame.saturating_sub(incoming.start_frame);
    let handle_budget = outgoing
        .post_handle_frames
        .saturating_add(incoming.pre_handle_frames)
        .saturating_add(natural_overlap)
        .max(1);
    if target_frames > handle_budget {
        target_frames = handle_budget;
        reasons.insert(OverlapClampReason::ClampedToHandleLimit);
    }

    let center_frame = if natural_overlap > 0 {
        incoming
            .start_frame
            .checked_add(natural_overlap / 2)
            .ok_or(CrossfadeSpecError::FrameOverflow)?
    } else {
        outgoing.end_frame
    };

    let half_left = target_frames / 2;
    let half_right = target_frames - half_left;
    let mut start_frame = center_frame
        .checked_sub(half_left)
        .ok_or(CrossfadeSpecError::FrameUnderflow)?;
    let mut end_frame = center_frame
        .checked_add(half_right)
        .ok_or(CrossfadeSpecError::FrameOverflow)?;

    let min_allowed_start = outgoing.start_frame.max(
        incoming
            .start_frame
            .saturating_sub(incoming.pre_handle_frames),
    );
    let max_allowed_end = incoming.end_frame.min(
        outgoing
            .end_frame
            .saturating_add(outgoing.post_handle_frames),
    );

    if start_frame < min_allowed_start {
        start_frame = min_allowed_start;
        reasons.insert(OverlapClampReason::ClampedToHandleLimit);
    }
    if end_frame > max_allowed_end {
        end_frame = max_allowed_end;
        reasons.insert(OverlapClampReason::ClampedToHandleLimit);
    }
    if end_frame <= start_frame {
        return Err(CrossfadeSpecError::NonAdjacentClips {
            outgoing_clip_id: outgoing.clip_id,
            incoming_clip_id: incoming.clip_id,
        });
    }

    let final_frames = end_frame - start_frame;
    if reasons.is_empty() {
        reasons.insert(OverlapClampReason::None);
    }
    let duration_ms = frames_to_ms(final_frames, sample_rate_hz)?;

    Ok(ClampedOverlapWindow {
        start_frame,
        end_frame,
        center_frame: start_frame + final_frames / 2,
        duration_frames: final_frames,
        requested_ms,
        duration_ms,
        clamp_reasons: reasons,
    })
}

pub fn verify_seam_curve(
    params: CrossfadeCurveParams,
    sample_count: usize,
    policy: &OverlapClampPolicy,
) -> Result<SeamVerificationReport, CrossfadeSpecError> {
    params.validate()?;
    policy.validate()?;
    if sample_count < MIN_VERIFY_SAMPLES {
        return Err(CrossfadeSpecError::SampleCountTooSmall);
    }

    let denom = (sample_count - 1) as f64;
    let mut max_equal_power_error = 0.0_f64;
    let mut max_equal_gain_error = 0.0_f64;
    let mut max_symmetry_error = 0.0_f64;

    for idx in 0..sample_count {
        let t = idx as f64 / denom;
        let g = evaluate_curve(params, t)?;
        let g_mirror = evaluate_curve(params, 1.0 - t)?;
        let power_err = (g.power_sum() - 1.0).abs();
        let gain_err = (g.gain_sum() - 1.0).abs();
        let sym_out_err = (g.out_gain - g_mirror.in_gain).abs();
        let sym_in_err = (g.in_gain - g_mirror.out_gain).abs();
        let sym_err = sym_out_err.max(sym_in_err);
        if power_err > max_equal_power_error {
            max_equal_power_error = power_err;
        }
        if gain_err > max_equal_gain_error {
            max_equal_gain_error = gain_err;
        }
        if sym_err > max_symmetry_error {
            max_symmetry_error = sym_err;
        }
    }

    let start = evaluate_curve(params, 0.0)?;
    let end = evaluate_curve(params, 1.0)?;
    let mid = evaluate_curve(params, 0.5)?;
    let start_edge_error = (start.out_gain - 1.0).abs().max(start.in_gain.abs());
    let end_edge_error = end.out_gain.abs().max((end.in_gain - 1.0).abs());

    let is_zero_click_valid = start_edge_error <= policy.zero_click_edge_eps
        && end_edge_error <= policy.zero_click_edge_eps;
    let is_symmetric = max_symmetry_error <= policy.symmetry_tolerance;
    let is_energy_preserving = match params.curve {
        CrossfadeCurveType::EqualPower => max_equal_power_error <= policy.equal_power_tolerance,
        CrossfadeCurveType::EqualGain | CrossfadeCurveType::SCurve => {
            max_equal_gain_error <= policy.equal_gain_tolerance
        }
        CrossfadeCurveType::Logarithmic => true,
    };

    Ok(SeamVerificationReport {
        sample_count,
        max_equal_power_error,
        max_equal_gain_error,
        start_edge_error,
        end_edge_error,
        max_symmetry_error,
        midpoint_out_gain: mid.out_gain,
        midpoint_in_gain: mid.in_gain,
        is_zero_click_valid,
        is_symmetric,
        is_energy_preserving,
    })
}

pub fn render_crossfade_samples(
    params: CrossfadeCurveParams,
    outgoing_samples: &[f64],
    incoming_samples: &[f64],
) -> Result<Vec<f64>, CrossfadeSpecError> {
    params.validate()?;
    if outgoing_samples.len() != incoming_samples.len() {
        return Err(CrossfadeSpecError::BufferLengthMismatch {
            expected: outgoing_samples.len(),
            actual: incoming_samples.len(),
        });
    }
    if outgoing_samples.is_empty() {
        return Err(CrossfadeSpecError::SampleCountTooSmall);
    }
    let len = outgoing_samples.len();
    let mut output = Vec::with_capacity(len);
    for idx in 0..len {
        let t = if len == 1 {
            0.5
        } else {
            idx as f64 / (len - 1) as f64
        };
        let gains = evaluate_curve(params, t)?;
        output.push(outgoing_samples[idx] * gains.out_gain + incoming_samples[idx] * gains.in_gain);
    }
    Ok(output)
}

#[derive(Debug, Clone)]
pub struct CrossfadeSpecLedger {
    sample_rate_hz: u32,
    policy: OverlapClampPolicy,
    records: BTreeMap<OverlapKey, CrossfadeRecord>,
}

impl CrossfadeSpecLedger {
    pub fn new(
        sample_rate_hz: u32,
        policy: OverlapClampPolicy,
    ) -> Result<Self, CrossfadeSpecError> {
        if sample_rate_hz == 0 {
            return Err(CrossfadeSpecError::InvalidSampleRate { sample_rate_hz });
        }
        policy.validate()?;
        Ok(Self {
            sample_rate_hz,
            policy,
            records: BTreeMap::new(),
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn policy(&self) -> &OverlapClampPolicy {
        &self.policy
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    pub fn upsert_seam(
        &mut self,
        outgoing: ClipSpan,
        incoming: ClipSpan,
        requested_ms: f64,
        params: CrossfadeCurveParams,
    ) -> Result<CrossfadeRecord, CrossfadeSpecError> {
        let key = OverlapKey::new(outgoing.track_id, outgoing.clip_id, incoming.clip_id);
        if !self.records.contains_key(&key) {
            let track_count = self
                .records
                .keys()
                .filter(|k| k.track_id == outgoing.track_id)
                .count();
            if track_count >= MAX_TRACK_CROSSFADES {
                return Err(CrossfadeSpecError::TrackCapacityExceeded {
                    track_id: outgoing.track_id,
                    limit: MAX_TRACK_CROSSFADES,
                });
            }
        }
        let window = clamp_overlap_window(
            outgoing,
            incoming,
            requested_ms,
            self.sample_rate_hz,
            &self.policy,
        )?;
        let verify_len = (window.duration_frames as usize).clamp(MIN_VERIFY_SAMPLES, 4096);
        let report = verify_seam_curve(params, verify_len, &self.policy)?;
        if !report.is_zero_click_valid {
            return Err(CrossfadeSpecError::ZeroClickBoundaryViolation);
        }
        if params.center_bias == 0.0 && !report.is_symmetric {
            return Err(CrossfadeSpecError::SymmetryViolation);
        }
        if !report.is_energy_preserving {
            return Err(CrossfadeSpecError::EnergyConservationViolation);
        }
        let record = CrossfadeRecord {
            key,
            window,
            params,
            report,
        };
        self.records.insert(key, record.clone());
        Ok(record)
    }

    pub fn get(&self, key: &OverlapKey) -> Option<&CrossfadeRecord> {
        self.records.get(key)
    }

    pub fn remove(&mut self, key: &OverlapKey) -> Result<CrossfadeRecord, CrossfadeSpecError> {
        self.records
            .remove(key)
            .ok_or(CrossfadeSpecError::OverlapNotFound)
    }

    pub fn records_for_track(&self, track_id: TrackId) -> Vec<&CrossfadeRecord> {
        self.records
            .values()
            .filter(|r| r.key.track_id == track_id)
            .collect()
    }

    pub fn keys(&self) -> BTreeSet<OverlapKey> {
        self.records.keys().copied().collect()
    }

    pub fn all_valid(&self) -> bool {
        self.records.values().all(|r| {
            r.report.is_zero_click_valid
                && r.report.is_energy_preserving
                && (r.params.center_bias != 0.0 || r.report.is_symmetric)
        })
    }
}

#[cfg(test)]
mod tests;
