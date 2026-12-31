use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const DEFAULT_CROSSFADE_MS: f64 = 10.0;
const MIN_CROSSFADE_MS: f64 = 2.0;
const MAX_CROSSFADE_MS: f64 = 50.0;
const MAX_ADJACENT_CLIP_RATIO: f64 = 0.5;
const EQUAL_POWER_TOLERANCE: f64 = 1e-5;
const EQUAL_GAIN_TOLERANCE: f64 = 1e-6;
const DEFAULT_ZERO_CROSS_RADIUS_MS: f64 = 5.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_OVERLAP_INTERVALS: usize = 4_096;
const MIN_CENTER_BIAS: f64 = -1.0;
const MAX_CENTER_BIAS: f64 = 1.0;
const CURVE_SHAPE_MIN: f64 = 0.25;
const CURVE_SHAPE_MAX: f64 = 4.0;
const CURVE_SHAPE_DEFAULT: f64 = 1.0;
const MS_PER_SECOND: f64 = 1_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPower,
    EqualGain,
    SCurve,
}

impl CrossfadeCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率",
            Self::EqualGain => "等增益",
            Self::SCurve => "S曲线",
        }
    }

    pub fn is_energy_preserving(self) -> bool {
        matches!(self, Self::EqualPower)
    }

    pub fn is_amplitude_preserving(self) -> bool {
        matches!(self, Self::EqualGain | Self::SCurve)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGainPair {
    pub fade_out: f64,
    pub fade_in: f64,
}

impl CrossfadeGainPair {
    pub fn amplitude_sum(self) -> f64 {
        self.fade_out + self.fade_in
    }

    pub fn power_sum(self) -> f64 {
        self.fade_out * self.fade_out + self.fade_in * self.fade_in
    }

    pub fn is_valid(self) -> bool {
        self.fade_out.is_finite()
            && self.fade_in.is_finite()
            && (0.0..=1.0).contains(&self.fade_out)
            && (0.0..=1.0).contains(&self.fade_in)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeCurveSpec {
    pub curve: CrossfadeCurveKind,
    pub duration_ms: f64,
    pub center_bias: f64,
    pub shape: f64,
    pub zero_cross_snap: bool,
    pub zero_cross_radius_ms: f64,
}

impl Default for CrossfadeCurveSpec {
    fn default() -> Self {
        Self {
            curve: CrossfadeCurveKind::EqualPower,
            duration_ms: DEFAULT_CROSSFADE_MS,
            center_bias: 0.0,
            shape: CURVE_SHAPE_DEFAULT,
            zero_cross_snap: true,
            zero_cross_radius_ms: DEFAULT_ZERO_CROSS_RADIUS_MS,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveInvariantReport {
    pub curve: CrossfadeCurveKind,
    pub sample_count: usize,
    pub max_power_error: f64,
    pub max_amplitude_error: f64,
    pub monotonic_fade_in: bool,
    pub monotonic_fade_out: bool,
    pub passed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimelineClipSpan {
    pub clip_id: u64,
    pub track_id: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
}

impl TimelineClipSpan {
    pub fn len_frames(self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn validate(self) -> Result<(), CrossfadeSpecError> {
        if self.end_frame <= self.start_frame {
            return Err(CrossfadeSpecError::EmptyClipInterval(self.clip_id));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlapInterval {
    pub outgoing_clip_id: u64,
    pub incoming_clip_id: u64,
    pub track_id: u64,
    pub start_frame: u64,
    pub end_frame: u64,
    pub spec: CrossfadeCurveSpec,
}

impl OverlapInterval {
    pub fn len_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn duration_ms(&self, sample_rate_hz: u32) -> Result<f64, CrossfadeSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        if self.end_frame <= self.start_frame {
            return Err(CrossfadeSpecError::InvalidFadeInterval);
        }
        Ok((self.len_frames() as f64) * MS_PER_SECOND / f64::from(sample_rate_hz))
    }

    pub fn eval_at_frame(&self, frame: u64) -> Result<CrossfadeGainPair, CrossfadeSpecError> {
        if self.end_frame <= self.start_frame {
            return Err(CrossfadeSpecError::InvalidFadeInterval);
        }
        if frame < self.start_frame || frame > self.end_frame {
            return Err(CrossfadeSpecError::InvalidPosition);
        }
        let span = self.len_frames() as f64;
        let offset = frame.saturating_sub(self.start_frame) as f64;
        self.spec.eval_gain(offset / span)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlapValidationReport {
    pub intervals: Vec<OverlapInterval>,
    pub total_overlap_frames: u64,
    pub clamped_count: usize,
    pub rejected_pairs: Vec<(u64, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeSpecError {
    InvalidSampleRate(u32),
    NonFiniteParameter,
    DurationOutOfRange,
    DurationExceedsClipLimit,
    CenterBiasOutOfRange,
    CurveShapeOutOfRange,
    EmptyClipInterval(u64),
    ClipNotFound(u64),
    OverlapNotDetected,
    OverlapExceedsClipBounds,
    InvalidFadeInterval,
    InsufficientHandleMargin,
    TooManyIntervals,
    DuplicateClipId(u64),
    InvalidPosition,
    InvalidZeroCrossRadius,
    InvalidTableSteps,
    TrackMismatch,
    ZeroCrossSpanEmpty,
}

impl fmt::Display for CrossfadeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率 {rate} 赫兹超出允许范围（8000 至 384000 赫兹）")
            }
            Self::NonFiniteParameter => write!(f, "交叉淡化参数包含非有限数值"),
            Self::DurationOutOfRange => {
                write!(f, "交叉淡化时长超出允许范围（2 至 50 毫秒）")
            }
            Self::DurationExceedsClipLimit => {
                write!(f, "交叉淡化时长超过相邻片段长度的 50%")
            }
            Self::CenterBiasOutOfRange => {
                write!(f, "交叉淡化中心偏移超出允许范围（-1.0 至 1.0）")
            }
            Self::CurveShapeOutOfRange => {
                write!(f, "交叉淡化曲线斜率超出允许范围（0.25 至 4.0）")
            }
            Self::EmptyClipInterval(id) => write!(f, "片段 {id} 的时间区间为空或起止无效"),
            Self::ClipNotFound(id) => write!(f, "未找到编号为 {id} 的片段"),
            Self::OverlapNotDetected => write!(f, "两个片段之间不存在有效重叠区间"),
            Self::OverlapExceedsClipBounds => write!(f, "交叉淡化重叠区间越过片段边界"),
            Self::InvalidFadeInterval => write!(f, "交叉淡化起止时间无效"),
            Self::InsufficientHandleMargin => {
                write!(f, "片段前后余量不足以支撑指定的交叉淡化时长")
            }
            Self::TooManyIntervals => write!(f, "重叠交叉淡化区间数量超过上限"),
            Self::DuplicateClipId(id) => write!(f, "存在重复的片段编号：{id}"),
            Self::InvalidPosition => write!(f, "归一化时间或采样位置参数无效"),
            Self::InvalidZeroCrossRadius => {
                write!(f, "零交叉吸附半径超出允许范围（0 至 50 毫秒）")
            }
            Self::InvalidTableSteps => write!(f, "曲线采样表步数必须不少于 2"),
            Self::TrackMismatch => write!(f, "相邻片段不属于同一轨道，无法创建交叉淡化"),
            Self::ZeroCrossSpanEmpty => write!(f, "零交叉搜索区间为空"),
        }
    }
}

impl Error for CrossfadeSpecError {}

pub struct CrossfadeSpecDefaults;

impl CrossfadeSpecDefaults {
    pub fn default_duration_ms() -> f64 {
        DEFAULT_CROSSFADE_MS
    }

    pub fn min_duration_ms() -> f64 {
        MIN_CROSSFADE_MS
    }

    pub fn max_duration_ms() -> f64 {
        MAX_CROSSFADE_MS
    }

    pub fn max_adjacent_clip_ratio() -> f64 {
        MAX_ADJACENT_CLIP_RATIO
    }

    pub fn default_zero_cross_radius_ms() -> f64 {
        DEFAULT_ZERO_CROSS_RADIUS_MS
    }

    pub fn equal_power_tolerance() -> f64 {
        EQUAL_POWER_TOLERANCE
    }

    pub fn equal_gain_tolerance() -> f64 {
        EQUAL_GAIN_TOLERANCE
    }
}

impl CrossfadeCurveSpec {
    pub fn new(
        curve: CrossfadeCurveKind,
        duration_ms: f64,
        center_bias: f64,
        shape: f64,
        zero_cross_snap: bool,
        zero_cross_radius_ms: f64,
    ) -> Result<Self, CrossfadeSpecError> {
        let spec = Self {
            curve,
            duration_ms,
            center_bias,
            shape,
            zero_cross_snap,
            zero_cross_radius_ms,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), CrossfadeSpecError> {
        if !self.duration_ms.is_finite()
            || !self.center_bias.is_finite()
            || !self.shape.is_finite()
            || !self.zero_cross_radius_ms.is_finite()
        {
            return Err(CrossfadeSpecError::NonFiniteParameter);
        }
        if !(MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&self.duration_ms) {
            return Err(CrossfadeSpecError::DurationOutOfRange);
        }
        if !(MIN_CENTER_BIAS..=MAX_CENTER_BIAS).contains(&self.center_bias) {
            return Err(CrossfadeSpecError::CenterBiasOutOfRange);
        }
        if !(CURVE_SHAPE_MIN..=CURVE_SHAPE_MAX).contains(&self.shape) {
            return Err(CrossfadeSpecError::CurveShapeOutOfRange);
        }
        if !(0.0..=MAX_CROSSFADE_MS).contains(&self.zero_cross_radius_ms) {
            return Err(CrossfadeSpecError::InvalidZeroCrossRadius);
        }
        Ok(())
    }

    pub fn duration_frames(&self, sample_rate_hz: u32) -> Result<u64, CrossfadeSpecError> {
        self.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        let frames = (self.duration_ms * f64::from(sample_rate_hz) / MS_PER_SECOND).round();
        if !frames.is_finite() || frames < 1.0 {
            return Err(CrossfadeSpecError::InvalidFadeInterval);
        }
        Ok(frames as u64)
    }

    pub fn clamp_for_clips(
        &self,
        left_len_frames: u64,
        right_len_frames: u64,
        sample_rate_hz: u32,
    ) -> Result<u64, CrossfadeSpecError> {
        let requested = self.duration_frames(sample_rate_hz)?;
        let min_len = left_len_frames.min(right_len_frames);
        let limit = ((min_len as f64) * MAX_ADJACENT_CLIP_RATIO).floor() as u64;
        if limit == 0 {
            return Err(CrossfadeSpecError::DurationExceedsClipLimit);
        }
        Ok(requested.min(limit))
    }

    pub fn eval_gain(&self, normalized_t: f64) -> Result<CrossfadeGainPair, CrossfadeSpecError> {
        self.validate()?;
        if !normalized_t.is_finite() {
            return Err(CrossfadeSpecError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&normalized_t) {
            return Err(CrossfadeSpecError::InvalidPosition);
        }
        let biased = apply_center_bias(normalized_t, self.center_bias);
        let pair = match self.curve {
            CrossfadeCurveKind::EqualPower => {
                let shaped = biased.powf(self.shape);
                let angle = shaped * FRAC_PI_2;
                CrossfadeGainPair {
                    fade_out: angle.cos().clamp(0.0, 1.0),
                    fade_in: angle.sin().clamp(0.0, 1.0),
                }
            }
            CrossfadeCurveKind::EqualGain => {
                let fade_in = biased.powf(self.shape).clamp(0.0, 1.0);
                CrossfadeGainPair {
                    fade_out: (1.0 - fade_in).clamp(0.0, 1.0),
                    fade_in,
                }
            }
            CrossfadeCurveKind::SCurve => {
                let fade_in = eval_scurve(biased, self.shape).clamp(0.0, 1.0);
                CrossfadeGainPair {
                    fade_out: (1.0 - fade_in).clamp(0.0, 1.0),
                    fade_in,
                }
            }
        };
        Ok(pair)
    }

    pub fn eval_curve_table(
        &self,
        steps: usize,
    ) -> Result<Vec<CrossfadeGainPair>, CrossfadeSpecError> {
        if steps < 2 {
            return Err(CrossfadeSpecError::InvalidTableSteps);
        }
        let mut table = Vec::with_capacity(steps);
        let denom = (steps - 1) as f64;
        for i in 0..steps {
            let t = (i as f64) / denom;
            table.push(self.eval_gain(t)?);
        }
        Ok(table)
    }

    pub fn verify_curve_invariant(
        &self,
        steps: usize,
    ) -> Result<CurveInvariantReport, CrossfadeSpecError> {
        let table = self.eval_curve_table(steps)?;
        let mut max_power_error = 0.0_f64;
        let mut max_amplitude_error = 0.0_f64;
        let mut monotonic_fade_in = true;
        let mut monotonic_fade_out = true;
        let mut prev: Option<CrossfadeGainPair> = None;

        for pair in &table {
            let p_err = (pair.power_sum() - 1.0).abs();
            if p_err > max_power_error {
                max_power_error = p_err;
            }
            let a_err = (pair.amplitude_sum() - 1.0).abs();
            if a_err > max_amplitude_error {
                max_amplitude_error = a_err;
            }
            if let Some(last) = prev {
                if pair.fade_in + 1e-12 < last.fade_in {
                    monotonic_fade_in = false;
                }
                if pair.fade_out > last.fade_out + 1e-12 {
                    monotonic_fade_out = false;
                }
            }
            prev = Some(*pair);
        }

        let invariant_ok = match self.curve {
            CrossfadeCurveKind::EqualPower => max_power_error <= EQUAL_POWER_TOLERANCE,
            CrossfadeCurveKind::EqualGain | CrossfadeCurveKind::SCurve => {
                max_amplitude_error <= EQUAL_GAIN_TOLERANCE
            }
        };
        let passed = invariant_ok && monotonic_fade_in && monotonic_fade_out;

        Ok(CurveInvariantReport {
            curve: self.curve,
            sample_count: table.len(),
            max_power_error,
            max_amplitude_error,
            monotonic_fade_in,
            monotonic_fade_out,
            passed,
        })
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), CrossfadeSpecError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(CrossfadeSpecError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn apply_center_bias(t: f64, bias: f64) -> f64 {
    if bias.abs() <= f64::EPSILON {
        return t;
    }
    let exponent = 2.0_f64.powf(bias);
    t.powf(exponent).clamp(0.0, 1.0)
}

fn eval_scurve(t: f64, shape: f64) -> f64 {
    if (shape - CURVE_SHAPE_DEFAULT).abs() <= f64::EPSILON {
        return t * t * (3.0 - 2.0 * t);
    }
    let a = t.powf(shape);
    let b = (1.0 - t).powf(shape);
    let denom = a + b;
    if denom <= 0.0 || !denom.is_finite() {
        return t;
    }
    a / denom
}

pub fn validate_overlap_interval(
    outgoing: TimelineClipSpan,
    incoming: TimelineClipSpan,
    start_frame: u64,
    end_frame: u64,
    spec: CrossfadeCurveSpec,
    sample_rate_hz: u32,
) -> Result<OverlapInterval, CrossfadeSpecError> {
    outgoing.validate()?;
    incoming.validate()?;
    spec.validate()?;
    validate_sample_rate(sample_rate_hz)?;

    if outgoing.track_id != incoming.track_id {
        return Err(CrossfadeSpecError::TrackMismatch);
    }
    if end_frame <= start_frame {
        return Err(CrossfadeSpecError::InvalidFadeInterval);
    }
    if start_frame < outgoing.start_frame || end_frame > outgoing.end_frame {
        return Err(CrossfadeSpecError::OverlapExceedsClipBounds);
    }
    if start_frame < incoming.start_frame || end_frame > incoming.end_frame {
        return Err(CrossfadeSpecError::OverlapExceedsClipBounds);
    }

    let len = end_frame.saturating_sub(start_frame);
    let left_limit = ((outgoing.len_frames() as f64) * MAX_ADJACENT_CLIP_RATIO).floor() as u64;
    let right_limit = ((incoming.len_frames() as f64) * MAX_ADJACENT_CLIP_RATIO).floor() as u64;
    if len > left_limit || len > right_limit {
        return Err(CrossfadeSpecError::DurationExceedsClipLimit);
    }

    Ok(OverlapInterval {
        outgoing_clip_id: outgoing.clip_id,
        incoming_clip_id: incoming.clip_id,
        track_id: outgoing.track_id,
        start_frame,
        end_frame,
        spec,
    })
}

pub fn compute_centered_crossfade(
    outgoing: TimelineClipSpan,
    incoming: TimelineClipSpan,
    boundary_frame: u64,
    spec: CrossfadeCurveSpec,
    sample_rate_hz: u32,
) -> Result<OverlapInterval, CrossfadeSpecError> {
    outgoing.validate()?;
    incoming.validate()?;
    spec.validate()?;
    validate_sample_rate(sample_rate_hz)?;

    if outgoing.track_id != incoming.track_id {
        return Err(CrossfadeSpecError::TrackMismatch);
    }

    let clamped_frames =
        spec.clamp_for_clips(outgoing.len_frames(), incoming.len_frames(), sample_rate_hz)?;
    let left_half = clamped_frames / 2;
    let right_half = clamped_frames.saturating_sub(left_half);

    let start_frame = boundary_frame
        .checked_sub(left_half)
        .ok_or(CrossfadeSpecError::InvalidFadeInterval)?;
    let end_frame = boundary_frame
        .checked_add(right_half)
        .ok_or(CrossfadeSpecError::InvalidFadeInterval)?;

    let outgoing_avail_end = outgoing
        .end_frame
        .saturating_add(outgoing.post_handle_frames);
    let incoming_avail_start = incoming
        .start_frame
        .saturating_sub(incoming.pre_handle_frames);

    if end_frame > outgoing_avail_end || start_frame < incoming_avail_start {
        return Err(CrossfadeSpecError::InsufficientHandleMargin);
    }
    if start_frame < outgoing.start_frame || end_frame > incoming.end_frame {
        return Err(CrossfadeSpecError::OverlapExceedsClipBounds);
    }

    Ok(OverlapInterval {
        outgoing_clip_id: outgoing.clip_id,
        incoming_clip_id: incoming.clip_id,
        track_id: outgoing.track_id,
        start_frame,
        end_frame,
        spec,
    })
}

pub fn detect_and_validate_track_overlaps(
    clips: &[TimelineClipSpan],
    spec: CrossfadeCurveSpec,
    sample_rate_hz: u32,
) -> Result<OverlapValidationReport, CrossfadeSpecError> {
    spec.validate()?;
    validate_sample_rate(sample_rate_hz)?;

    let mut seen_ids: BTreeMap<u64, ()> = BTreeMap::new();
    let mut by_track: BTreeMap<u64, Vec<TimelineClipSpan>> = BTreeMap::new();

    for &clip in clips {
        clip.validate()?;
        if seen_ids.insert(clip.clip_id, ()).is_some() {
            return Err(CrossfadeSpecError::DuplicateClipId(clip.clip_id));
        }
        by_track.entry(clip.track_id).or_default().push(clip);
    }

    let mut intervals = Vec::new();
    let mut rejected_pairs = Vec::new();
    let mut total_overlap_frames = 0_u64;
    let mut clamped_count = 0_usize;

    for track_clips in by_track.values_mut() {
        track_clips.sort_by_key(|c| (c.start_frame, c.end_frame, c.clip_id));
        for pair in track_clips.windows(2) {
            let Some(&outgoing) = pair.first() else {
                continue;
            };
            let Some(&incoming) = pair.get(1) else {
                continue;
            };
            if outgoing.end_frame <= incoming.start_frame {
                continue;
            }
            let overlap_start = incoming.start_frame;
            let raw_overlap_end = outgoing.end_frame.min(incoming.end_frame);
            if raw_overlap_end <= overlap_start {
                rejected_pairs.push((outgoing.clip_id, incoming.clip_id));
                continue;
            }
            let raw_len = raw_overlap_end.saturating_sub(overlap_start);
            let left_limit =
                ((outgoing.len_frames() as f64) * MAX_ADJACENT_CLIP_RATIO).floor() as u64;
            let right_limit =
                ((incoming.len_frames() as f64) * MAX_ADJACENT_CLIP_RATIO).floor() as u64;
            let max_allowed = left_limit.min(right_limit);
            if max_allowed == 0 {
                rejected_pairs.push((outgoing.clip_id, incoming.clip_id));
                continue;
            }
            let effective_len = raw_len.min(max_allowed);
            if effective_len < raw_len {
                clamped_count += 1;
            }
            let effective_end = overlap_start.saturating_add(effective_len);
            if intervals.len() >= MAX_OVERLAP_INTERVALS {
                return Err(CrossfadeSpecError::TooManyIntervals);
            }
            let interval = validate_overlap_interval(
                outgoing,
                incoming,
                overlap_start,
                effective_end,
                spec,
                sample_rate_hz,
            )?;
            total_overlap_frames = total_overlap_frames.saturating_add(interval.len_frames());
            intervals.push(interval);
        }
    }

    Ok(OverlapValidationReport {
        intervals,
        total_overlap_frames,
        clamped_count,
        rejected_pairs,
    })
}

pub fn validate_interval_batch(
    clips: &[TimelineClipSpan],
    intervals: &[OverlapInterval],
    sample_rate_hz: u32,
) -> Result<OverlapValidationReport, CrossfadeSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    if intervals.len() > MAX_OVERLAP_INTERVALS {
        return Err(CrossfadeSpecError::TooManyIntervals);
    }

    let mut clip_map: BTreeMap<u64, TimelineClipSpan> = BTreeMap::new();
    for &clip in clips {
        clip.validate()?;
        if clip_map.insert(clip.clip_id, clip).is_some() {
            return Err(CrossfadeSpecError::DuplicateClipId(clip.clip_id));
        }
    }

    let mut validated = Vec::with_capacity(intervals.len());
    let mut total_overlap_frames = 0_u64;

    for &item in intervals {
        let outgoing = clip_map
            .get(&item.outgoing_clip_id)
            .copied()
            .ok_or(CrossfadeSpecError::ClipNotFound(item.outgoing_clip_id))?;
        let incoming = clip_map
            .get(&item.incoming_clip_id)
            .copied()
            .ok_or(CrossfadeSpecError::ClipNotFound(item.incoming_clip_id))?;
        let checked = validate_overlap_interval(
            outgoing,
            incoming,
            item.start_frame,
            item.end_frame,
            item.spec,
            sample_rate_hz,
        )?;
        if checked.track_id != item.track_id {
            return Err(CrossfadeSpecError::TrackMismatch);
        }
        total_overlap_frames = total_overlap_frames.saturating_add(checked.len_frames());
        validated.push(checked);
    }

    Ok(OverlapValidationReport {
        intervals: validated,
        total_overlap_frames,
        clamped_count: 0,
        rejected_pairs: Vec::new(),
    })
}

pub fn snap_frame_to_zero_cross(
    candidate_index: usize,
    radius_frames: usize,
    samples: &[f32],
) -> Result<usize, CrossfadeSpecError> {
    if samples.is_empty() {
        return Err(CrossfadeSpecError::ZeroCrossSpanEmpty);
    }
    let last_idx = samples.len() - 1;
    if candidate_index > last_idx {
        return Err(CrossfadeSpecError::InvalidPosition);
    }
    if samples.len() < 2 {
        return Ok(candidate_index);
    }

    let lo = candidate_index.saturating_sub(radius_frames);
    let hi = candidate_index.saturating_add(radius_frames).min(last_idx);

    let mut best_idx = candidate_index;
    let mut best_dist = usize::MAX;
    let mut best_amp = f32::INFINITY;

    for idx in lo..hi {
        let Some(&a) = samples.get(idx) else {
            continue;
        };
        let Some(&b) = samples.get(idx + 1) else {
            continue;
        };
        if !a.is_finite() || !b.is_finite() {
            continue;
        }
        let crosses = (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0);
        if crosses {
            let pick = if a.abs() <= b.abs() { idx } else { idx + 1 };
            let amp = a.abs().min(b.abs());
            let dist = pick.abs_diff(candidate_index);
            if dist < best_dist || (dist == best_dist && amp < best_amp) {
                best_dist = dist;
                best_amp = amp;
                best_idx = pick;
            }
        }
    }

    Ok(best_idx)
}

#[cfg(test)]
mod tests;
