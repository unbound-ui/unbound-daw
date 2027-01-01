use std::collections::BTreeMap;
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const MIN_LOG_GAIN_FLOOR: f64 = 1.0e-5;
const EXP_CURVE_RATE: f64 = 6.907_755_278_982_137;

#[derive(Debug, Clone, PartialEq)]
pub enum ZipperSmoothingError {
    InvalidSampleRate {
        value: f64,
    },
    InvalidRampTimeMs {
        value: f64,
    },
    InvalidSubBlockBounds {
        min_frames: usize,
        max_frames: usize,
    },
    InvalidStepThreshold {
        value: f64,
    },
    InvalidSettleTolerance {
        value: f64,
    },
    InvalidValueRange {
        min: f64,
        max: f64,
    },
    InvalidBlockFrames,
    NonFiniteValue {
        value: f64,
    },
    ValueOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidNormalizedProgress {
        t: f64,
    },
    EventOffsetOutOfBounds {
        offset: usize,
        block_frames: usize,
    },
    DuplicateEventOffset {
        offset: usize,
    },
    RelativeFrameOutOfBounds {
        frame: usize,
        segment_frames: usize,
    },
    OutputBufferMismatch {
        expected: usize,
        actual: usize,
    },
    EmptyParameterId,
    DuplicateParameterId {
        param_id: String,
    },
    UnknownParameterId {
        param_id: String,
    },
}

impl ZipperSmoothingError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { value } => {
                format!("采样率必须为有限正数，当前值为 {value}")
            }
            Self::InvalidRampTimeMs { value } => {
                format!("默认斜坡时长必须为有限非负数，当前值为 {value}")
            }
            Self::InvalidSubBlockBounds {
                min_frames,
                max_frames,
            } => {
                format!(
                    "子块长度边界无效，最小值 {min_frames} 必须大于零且不大于最大值 {max_frames}"
                )
            }
            Self::InvalidStepThreshold { value } => {
                format!("拉链噪声阶跃阈值必须为有限正数，当前值为 {value}")
            }
            Self::InvalidSettleTolerance { value } => {
                format!("收敛容差必须为有限正数，当前值为 {value}")
            }
            Self::InvalidValueRange { min, max } => {
                format!("参数值范围无效，下限 {min} 必须严格小于上限 {max}")
            }
            Self::InvalidBlockFrames => "音频块采样帧数必须大于零".to_owned(),
            Self::NonFiniteValue { value } => {
                format!("参数值必须为有限浮点数，当前值为 {value}")
            }
            Self::ValueOutOfRange { value, min, max } => {
                format!("参数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidNormalizedProgress { t } => {
                format!("归一化斜坡进度必须位于 [0.0, 1.0]，当前值为 {t}")
            }
            Self::EventOffsetOutOfBounds {
                offset,
                block_frames,
            } => {
                format!("自动化事件偏移 {offset} 超出当前块长度 {block_frames}")
            }
            Self::DuplicateEventOffset { offset } => {
                format!("同一采样偏移 {offset} 存在冲突的重复自动化事件")
            }
            Self::RelativeFrameOutOfBounds {
                frame,
                segment_frames,
            } => {
                format!("相对采样帧 {frame} 超出子块长度 {segment_frames}")
            }
            Self::OutputBufferMismatch { expected, actual } => {
                format!("输出缓冲长度不匹配，期望 {expected}，实际 {actual}")
            }
            Self::EmptyParameterId => "参数标识不能为空".to_owned(),
            Self::DuplicateParameterId { param_id } => {
                format!("参数标识已存在：{param_id}")
            }
            Self::UnknownParameterId { param_id } => {
                format!("未找到指定参数标识：{param_id}")
            }
        }
    }
}

impl fmt::Display for ZipperSmoothingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ZipperSmoothingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampCurveKind {
    Step,
    Linear,
    Exponential,
    SCurveCosine,
    LogarithmicGain,
}

impl RampCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Step => "瞬时阶跃",
            Self::Linear => "线性斜坡",
            Self::Exponential => "指数趋近",
            Self::SCurveCosine => "余弦S曲线",
            Self::LogarithmicGain => "对数增益斜坡",
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Step => 0,
            Self::Linear => 1,
            Self::Exponential => 2,
            Self::SCurveCosine => 3,
            Self::LogarithmicGain => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventMergePolicy {
    OverwriteLatest,
    KeepEarliest,
    RejectDuplicateFrame,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmoothingProfile {
    pub sample_rate_hz: f64,
    pub default_ramp_ms: f64,
    pub min_sub_block_frames: usize,
    pub max_sub_block_frames: usize,
    pub max_allowed_step_delta: f64,
    pub settle_tolerance: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub curve_kind: RampCurveKind,
}

impl Default for SmoothingProfile {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            default_ramp_ms: 5.0,
            min_sub_block_frames: 1,
            max_sub_block_frames: 256,
            max_allowed_step_delta: 0.02,
            settle_tolerance: 1.0e-6,
            min_value: 0.0,
            max_value: 1.0,
            curve_kind: RampCurveKind::Linear,
        }
    }
}

impl SmoothingProfile {
    pub fn validate(&self) -> Result<(), ZipperSmoothingError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(ZipperSmoothingError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.default_ramp_ms.is_finite() || self.default_ramp_ms < 0.0 {
            return Err(ZipperSmoothingError::InvalidRampTimeMs {
                value: self.default_ramp_ms,
            });
        }
        if self.min_sub_block_frames == 0 || self.min_sub_block_frames > self.max_sub_block_frames {
            return Err(ZipperSmoothingError::InvalidSubBlockBounds {
                min_frames: self.min_sub_block_frames,
                max_frames: self.max_sub_block_frames,
            });
        }
        if !self.max_allowed_step_delta.is_finite() || self.max_allowed_step_delta <= 0.0 {
            return Err(ZipperSmoothingError::InvalidStepThreshold {
                value: self.max_allowed_step_delta,
            });
        }
        if !self.settle_tolerance.is_finite() || self.settle_tolerance <= 0.0 {
            return Err(ZipperSmoothingError::InvalidSettleTolerance {
                value: self.settle_tolerance,
            });
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || self.min_value >= self.max_value
        {
            return Err(ZipperSmoothingError::InvalidValueRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        Ok(())
    }

    pub fn default_ramp_frames(&self) -> usize {
        if self.default_ramp_ms <= 0.0 {
            return 0;
        }
        let frames = (self.default_ramp_ms * 0.001 * self.sample_rate_hz).round();
        if !frames.is_finite() || frames < 1.0 {
            0
        } else {
            frames as usize
        }
    }

    pub fn validate_value(&self, value: f64) -> Result<f64, ZipperSmoothingError> {
        if !value.is_finite() {
            return Err(ZipperSmoothingError::NonFiniteValue { value });
        }
        if value < self.min_value || value > self.max_value {
            return Err(ZipperSmoothingError::ValueOutOfRange {
                value,
                min: self.min_value,
                max: self.max_value,
            });
        }
        Ok(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationBlockEvent {
    pub frame_offset: usize,
    pub target_value: f64,
    pub ramp_frames: Option<usize>,
    pub curve_override: Option<RampCurveKind>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SubBlockSegment {
    pub start_frame: usize,
    pub end_frame: usize,
    pub start_value: f64,
    pub end_value: f64,
    pub curve: RampCurveKind,
    pub is_ramping: bool,
    pub is_split_boundary: bool,
}

impl SubBlockSegment {
    pub fn frame_count(&self) -> usize {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn evaluate_at(&self, relative_frame: usize) -> Result<f64, ZipperSmoothingError> {
        let len = self.frame_count();
        if relative_frame >= len {
            return Err(ZipperSmoothingError::RelativeFrameOutOfBounds {
                frame: relative_frame,
                segment_frames: len,
            });
        }
        if !self.is_ramping || len == 0 {
            return Ok(self.end_value);
        }
        let t = (relative_frame + 1) as f64 / (len as f64);
        evaluate_ramp_curve(self.curve, self.start_value, self.end_value, t)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZipperAuditReport {
    pub sample_count: usize,
    pub max_sample_delta: f64,
    pub rms_sample_delta: f64,
    pub max_delta_frame: Option<usize>,
    pub segment_count: usize,
    pub has_zipper_risk: bool,
    pub digest_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockSplitPlan {
    pub block_frames: usize,
    pub initial_value: f64,
    pub final_value: f64,
    pub segments: Vec<SubBlockSegment>,
    pub split_offsets: Vec<usize>,
    pub dropped_events: usize,
    max_allowed_step_delta: f64,
}

impl BlockSplitPlan {
    pub fn render_into(&self, out: &mut [f64]) -> Result<ZipperAuditReport, ZipperSmoothingError> {
        if out.len() != self.block_frames {
            return Err(ZipperSmoothingError::OutputBufferMismatch {
                expected: self.block_frames,
                actual: out.len(),
            });
        }
        for segment in &self.segments {
            let count = segment.frame_count();
            for rel in 0..count {
                let value = segment.evaluate_at(rel)?;
                if let Some(slot) = out.get_mut(segment.start_frame + rel) {
                    *slot = value;
                }
            }
        }
        audit_samples_for_zipper(
            out,
            self.initial_value,
            self.max_allowed_step_delta,
            self.segments.len(),
        )
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_u64(hash, self.block_frames as u64);
        hash = fnv_update_f64(hash, self.initial_value);
        hash = fnv_update_f64(hash, self.final_value);
        hash = fnv_update_u64(hash, self.dropped_events as u64);
        hash = fnv_update_u64(hash, self.segments.len() as u64);
        for segment in &self.segments {
            hash = fnv_update_u64(hash, segment.start_frame as u64);
            hash = fnv_update_u64(hash, segment.end_frame as u64);
            hash = fnv_update_f64(hash, segment.start_value);
            hash = fnv_update_f64(hash, segment.end_value);
            hash = fnv_update_u8(hash, segment.curve.code());
            hash = fnv_update_u8(hash, u8::from(segment.is_ramping));
            hash = fnv_update_u8(hash, u8::from(segment.is_split_boundary));
        }
        hash
    }
}

pub fn evaluate_ramp_curve(
    kind: RampCurveKind,
    start: f64,
    end: f64,
    t: f64,
) -> Result<f64, ZipperSmoothingError> {
    if !start.is_finite() {
        return Err(ZipperSmoothingError::NonFiniteValue { value: start });
    }
    if !end.is_finite() {
        return Err(ZipperSmoothingError::NonFiniteValue { value: end });
    }
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(ZipperSmoothingError::InvalidNormalizedProgress { t });
    }
    if t <= 0.0 {
        return Ok(start);
    }
    if t >= 1.0 {
        return Ok(end);
    }
    let value = match kind {
        RampCurveKind::Step => end,
        RampCurveKind::Linear => start + (end - start) * t,
        RampCurveKind::Exponential => {
            let norm = (1.0 - (-EXP_CURVE_RATE * t).exp()) / (1.0 - (-EXP_CURVE_RATE).exp());
            start + (end - start) * norm
        }
        RampCurveKind::SCurveCosine => {
            let shaped = 0.5 - 0.5 * (PI * t).cos();
            start + (end - start) * shaped
        }
        RampCurveKind::LogarithmicGain => {
            let safe_start = start.abs().max(MIN_LOG_GAIN_FLOOR);
            let safe_end = end.abs().max(MIN_LOG_GAIN_FLOOR);
            let ratio = safe_end / safe_start;
            let raw = safe_start * ratio.powf(t);
            if start < 0.0 && end <= 0.0 {
                -raw
            } else if (start < 0.0) != (end < 0.0) {
                start + (end - start) * t
            } else {
                raw
            }
        }
    };
    if !value.is_finite() {
        return Err(ZipperSmoothingError::NonFiniteValue { value });
    }
    Ok(value)
}

pub fn audit_samples_for_zipper(
    samples: &[f64],
    initial_value: f64,
    max_allowed_step_delta: f64,
    segment_count: usize,
) -> Result<ZipperAuditReport, ZipperSmoothingError> {
    if !initial_value.is_finite() {
        return Err(ZipperSmoothingError::NonFiniteValue {
            value: initial_value,
        });
    }
    if !max_allowed_step_delta.is_finite() || max_allowed_step_delta <= 0.0 {
        return Err(ZipperSmoothingError::InvalidStepThreshold {
            value: max_allowed_step_delta,
        });
    }
    let mut prev = initial_value;
    let mut max_sample_delta = 0.0_f64;
    let mut max_delta_frame = None;
    let mut sum_sq = 0.0_f64;
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_update_u64(hash, samples.len() as u64);

    for (idx, sample_ref) in samples.iter().enumerate() {
        let sample = *sample_ref;
        if !sample.is_finite() {
            return Err(ZipperSmoothingError::NonFiniteValue { value: sample });
        }
        let delta = (sample - prev).abs();
        if delta > max_sample_delta {
            max_sample_delta = delta;
            max_delta_frame = Some(idx);
        }
        sum_sq += delta * delta;
        prev = sample;
        hash = fnv_update_f64(hash, sample);
    }

    let rms_sample_delta = if samples.is_empty() {
        0.0
    } else {
        (sum_sq / (samples.len() as f64)).sqrt()
    };
    let has_zipper_risk = max_sample_delta > max_allowed_step_delta;

    Ok(ZipperAuditReport {
        sample_count: samples.len(),
        max_sample_delta,
        rms_sample_delta,
        max_delta_frame,
        segment_count,
        has_zipper_risk,
        digest_fnv1a64: hash,
    })
}

pub fn build_block_split_plan(
    profile: &SmoothingProfile,
    block_frames: usize,
    initial_value: f64,
    events: &[AutomationBlockEvent],
    merge_policy: EventMergePolicy,
) -> Result<BlockSplitPlan, ZipperSmoothingError> {
    profile.validate()?;
    if block_frames == 0 {
        return Err(ZipperSmoothingError::InvalidBlockFrames);
    }
    let initial = profile.validate_value(initial_value)?;
    let default_ramp = profile.default_ramp_frames();

    let mut merged: BTreeMap<usize, AutomationBlockEvent> = BTreeMap::new();
    let mut dropped_events = 0_usize;

    for event in events {
        if event.frame_offset >= block_frames {
            return Err(ZipperSmoothingError::EventOffsetOutOfBounds {
                offset: event.frame_offset,
                block_frames,
            });
        }
        let validated_target = profile.validate_value(event.target_value)?;
        let sanitized = AutomationBlockEvent {
            frame_offset: event.frame_offset,
            target_value: validated_target,
            ramp_frames: event.ramp_frames,
            curve_override: event.curve_override,
        };
        if merged.contains_key(&event.frame_offset) {
            match merge_policy {
                EventMergePolicy::OverwriteLatest => {
                    merged.insert(event.frame_offset, sanitized);
                    dropped_events += 1;
                }
                EventMergePolicy::KeepEarliest => {
                    dropped_events += 1;
                }
                EventMergePolicy::RejectDuplicateFrame => {
                    return Err(ZipperSmoothingError::DuplicateEventOffset {
                        offset: event.frame_offset,
                    });
                }
            }
        } else {
            merged.insert(event.frame_offset, sanitized);
        }
    }

    let ordered: Vec<AutomationBlockEvent> = merged.into_values().collect();
    let mut segments: Vec<SubBlockSegment> = Vec::new();
    let mut split_offsets: Vec<usize> = Vec::new();
    let mut cursor = 0_usize;
    let mut current_value = initial;

    for (idx, event) in ordered.iter().enumerate() {
        let next_event_offset = ordered
            .get(idx + 1)
            .map_or(block_frames, |next| next.frame_offset);

        if event.frame_offset > cursor {
            push_partitioned_constant(
                &mut segments,
                cursor,
                event.frame_offset,
                current_value,
                profile.curve_kind,
                profile.max_sub_block_frames,
                false,
            );
            cursor = event.frame_offset;
            split_offsets.push(cursor);
        }

        let curve = event.curve_override.unwrap_or(profile.curve_kind);
        let target = event.target_value;
        let gap = next_event_offset.saturating_sub(event.frame_offset);
        let requested_ramp = event.ramp_frames.unwrap_or(default_ramp);
        let needs_ramp = (target - current_value).abs() > profile.settle_tolerance
            && curve != RampCurveKind::Step
            && requested_ramp > 0
            && gap > 0;

        if needs_ramp {
            let effective_ramp = requested_ramp.min(gap);
            let ramp_end = event.frame_offset + effective_ramp;
            let ramp_end_value = if effective_ramp == requested_ramp {
                target
            } else {
                let ratio = (effective_ramp as f64) / (requested_ramp as f64);
                evaluate_ramp_curve(curve, current_value, target, ratio)?
            };
            segments.push(SubBlockSegment {
                start_frame: event.frame_offset,
                end_frame: ramp_end,
                start_value: current_value,
                end_value: ramp_end_value,
                curve,
                is_ramping: true,
                is_split_boundary: event.frame_offset > 0,
            });
            current_value = ramp_end_value;
            cursor = ramp_end;
            if cursor < next_event_offset {
                split_offsets.push(cursor);
                push_partitioned_constant(
                    &mut segments,
                    cursor,
                    next_event_offset,
                    current_value,
                    curve,
                    profile.max_sub_block_frames,
                    true,
                );
                cursor = next_event_offset;
            }
        } else {
            current_value = target;
            if gap > 0 {
                push_partitioned_constant(
                    &mut segments,
                    event.frame_offset,
                    next_event_offset,
                    current_value,
                    curve,
                    profile.max_sub_block_frames,
                    event.frame_offset > 0,
                );
                cursor = next_event_offset;
            }
        }
    }

    if cursor < block_frames {
        push_partitioned_constant(
            &mut segments,
            cursor,
            block_frames,
            current_value,
            profile.curve_kind,
            profile.max_sub_block_frames,
            cursor > 0,
        );
    }

    Ok(BlockSplitPlan {
        block_frames,
        initial_value: initial,
        final_value: current_value,
        segments,
        split_offsets,
        dropped_events,
        max_allowed_step_delta: profile.max_allowed_step_delta,
    })
}

fn push_partitioned_constant(
    segments: &mut Vec<SubBlockSegment>,
    start: usize,
    end: usize,
    value: f64,
    curve: RampCurveKind,
    max_sub_block_frames: usize,
    first_is_split: bool,
) {
    let mut pos = start;
    let mut split_flag = first_is_split;
    while pos < end {
        let span = (end - pos).min(max_sub_block_frames);
        let seg_end = pos + span;
        segments.push(SubBlockSegment {
            start_frame: pos,
            end_frame: seg_end,
            start_value: value,
            end_value: value,
            curve,
            is_ramping: false,
            is_split_boundary: split_flag,
        });
        pos = seg_end;
        split_flag = true;
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ParameterChannelState {
    profile: SmoothingProfile,
    current_value: f64,
}

#[derive(Debug, Default, Clone)]
pub struct ParameterZipperPlanner {
    channels: BTreeMap<String, ParameterChannelState>,
}

impl ParameterZipperPlanner {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn register_parameter(
        &mut self,
        param_id: &str,
        profile: SmoothingProfile,
        initial_value: f64,
    ) -> Result<(), ZipperSmoothingError> {
        if param_id.trim().is_empty() {
            return Err(ZipperSmoothingError::EmptyParameterId);
        }
        if self.channels.contains_key(param_id) {
            return Err(ZipperSmoothingError::DuplicateParameterId {
                param_id: param_id.to_owned(),
            });
        }
        profile.validate()?;
        let clamped_init = profile.validate_value(initial_value)?;
        self.channels.insert(
            param_id.to_owned(),
            ParameterChannelState {
                profile,
                current_value: clamped_init,
            },
        );
        Ok(())
    }

    pub fn plan_block(
        &self,
        param_id: &str,
        block_frames: usize,
        events: &[AutomationBlockEvent],
        merge_policy: EventMergePolicy,
    ) -> Result<BlockSplitPlan, ZipperSmoothingError> {
        let state = self.channels.get(param_id).ok_or_else(|| {
            ZipperSmoothingError::UnknownParameterId {
                param_id: param_id.to_owned(),
            }
        })?;
        build_block_split_plan(
            &state.profile,
            block_frames,
            state.current_value,
            events,
            merge_policy,
        )
    }

    pub fn commit_block_final_value(
        &mut self,
        param_id: &str,
        plan: &BlockSplitPlan,
    ) -> Result<(), ZipperSmoothingError> {
        let state = self.channels.get_mut(param_id).ok_or_else(|| {
            ZipperSmoothingError::UnknownParameterId {
                param_id: param_id.to_owned(),
            }
        })?;
        let validated = state.profile.validate_value(plan.final_value)?;
        state.current_value = validated;
        Ok(())
    }

    pub fn current_value(&self, param_id: &str) -> Result<f64, ZipperSmoothingError> {
        self.channels
            .get(param_id)
            .map(|state| state.current_value)
            .ok_or_else(|| ZipperSmoothingError::UnknownParameterId {
                param_id: param_id.to_owned(),
            })
    }

    pub fn parameter_count(&self) -> usize {
        self.channels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }

    pub fn snapshot_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_u64(hash, self.channels.len() as u64);
        for (id, state) in &self.channels {
            for byte in id.as_bytes() {
                hash = fnv_update_u8(hash, *byte);
            }
            hash = fnv_update_u8(hash, 0xff);
            hash = fnv_update_f64(hash, state.current_value);
            hash = fnv_update_f64(hash, state.profile.sample_rate_hz);
            hash = fnv_update_u8(hash, state.profile.curve_kind.code());
        }
        hash
    }
}

fn fnv_update_u8(hash: u64, byte: u8) -> u64 {
    (hash ^ (byte as u64)).wrapping_mul(FNV_PRIME)
}

fn fnv_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash = fnv_update_u8(hash, byte);
    }
    hash
}

fn fnv_update_f64(hash: u64, value: f64) -> u64 {
    let canonical = if value == 0.0 { 0.0_f64 } else { value };
    fnv_update_u64(hash, canonical.to_bits())
}
