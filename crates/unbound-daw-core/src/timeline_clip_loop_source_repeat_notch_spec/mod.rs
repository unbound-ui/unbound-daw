use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_SEAM_NOTCH_MS: f64 = 5.0;
const MAX_SEAM_NOTCH_MS: f64 = 50.0;
const DEFAULT_TAIL_FADE_MS: f64 = 8.0;
const MAX_TAIL_FADE_MS: f64 = 200.0;
const DEFAULT_ZERO_CROSS_RADIUS_FRAMES: u32 = 128;
const DEFAULT_MAX_CYCLES: u32 = 4096;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoopClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoopCycleIndex(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopSeamCurve {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    RaisedCosine,
    HardCut,
}

impl LoopSeamCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => "等功率交叉",
            Self::Linear => "线性交叉",
            Self::SCurve => "S形曲线",
            Self::RaisedCosine => "升余弦平滑",
            Self::HardCut => "硬切无淡化",
        }
    }

    pub fn gain_pair(self, progress: f64) -> Result<(f64, f64), LoopRepeatSpecError> {
        if !progress.is_finite() {
            return Err(LoopRepeatSpecError::NonFiniteGainParameter);
        }
        let t = progress.clamp(0.0, 1.0);
        let pair = match self {
            Self::EqualPower => {
                let angle = t * (PI * 0.5);
                (angle.cos(), angle.sin())
            }
            Self::Linear => (1.0 - t, t),
            Self::SCurve => {
                let fade_in = t * t * (3.0 - 2.0 * t);
                (1.0 - fade_in, fade_in)
            }
            Self::RaisedCosine => {
                let fade_in = 0.5 * (1.0 - (PI * t).cos());
                (1.0 - fade_in, fade_in)
            }
            Self::HardCut => {
                if t < 0.5 {
                    (1.0, 0.0)
                } else {
                    (0.0, 1.0)
                }
            }
        };
        if !pair.0.is_finite() || !pair.1.is_finite() {
            return Err(LoopRepeatSpecError::NonFiniteGainParameter);
        }
        Ok((pair.0.clamp(0.0, 1.0), pair.1.clamp(0.0, 1.0)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopTailMode {
    TruncateHard,
    #[default]
    FadeOutTail,
    SnapToZeroCross,
    PreserveReleaseTail,
}

impl LoopTailMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TruncateHard => "硬截断尾部",
            Self::FadeOutTail => "尾部微淡出",
            Self::SnapToZeroCross => "吸附零交叉截断",
            Self::PreserveReleaseTail => "保留释放尾音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopRepeatPolicy {
    ExactSourceBounds,
    TrimToMusicalGrid,
    #[default]
    AllowUnalignedPartialTail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopStretchStatus {
    #[default]
    Idle,
    Active,
    Clamped,
    Truncated,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoopRepeatSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptySourceWindow {
        start_frames: u64,
        end_frames: u64,
    },
    SourceWindowExceedsLength {
        end_frames: u64,
        source_total_frames: u64,
    },
    SourceOffsetOutOfRange {
        offset_frames: u64,
        loop_len_frames: u64,
    },
    ZeroTargetDuration,
    ExceedsMaxCycles {
        requested: u64,
        max_allowed: u32,
    },
    InvalidNotchDurationMs {
        duration_ms: f64,
    },
    InvalidTailFadeDurationMs {
        duration_ms: f64,
    },
    NonFiniteGainParameter,
    ZeroCrossRadiusInvalid {
        radius_frames: u32,
    },
    FrameOverflow,
    ClipNotFound {
        clip_id: u64,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    NotchExceedsHalfCycle {
        notch_frames: u64,
        max_frames: u64,
    },
    InvalidGridStep {
        step_frames: u64,
    },
    InvariantViolation {
        detail: &'static str,
    },
}

impl fmt::Display for LoopRepeatSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于零，当前值：{sample_rate_hz}")
            }
            Self::EmptySourceWindow {
                start_frames,
                end_frames,
            } => {
                write!(
                    f,
                    "源循环区间无效：起始帧 {start_frames} 必须小于结束帧 {end_frames}"
                )
            }
            Self::SourceWindowExceedsLength {
                end_frames,
                source_total_frames,
            } => {
                write!(
                    f,
                    "源循环结束帧 {end_frames} 超出素材总长度 {source_total_frames}"
                )
            }
            Self::SourceOffsetOutOfRange {
                offset_frames,
                loop_len_frames,
            } => {
                write!(
                    f,
                    "循环相位偏移 {offset_frames} 必须小于单周期长度 {loop_len_frames}"
                )
            }
            Self::ZeroTargetDuration => {
                write!(f, "目标循环拉伸时长必须大于零")
            }
            Self::ExceedsMaxCycles {
                requested,
                max_allowed,
            } => {
                write!(f, "循环周期数 {requested} 超出允许上限 {max_allowed}")
            }
            Self::InvalidNotchDurationMs { duration_ms } => {
                write!(
                    f,
                    "接缝微淡化时长无效：{duration_ms} 毫秒，必须在 0 至 50 毫秒之间"
                )
            }
            Self::InvalidTailFadeDurationMs { duration_ms } => {
                write!(
                    f,
                    "尾部淡出时长无效：{duration_ms} 毫秒，必须在 0 至 200 毫秒之间"
                )
            }
            Self::NonFiniteGainParameter => {
                write!(f, "淡化曲线或增益参数包含非有限数值")
            }
            Self::ZeroCrossRadiusInvalid { radius_frames } => {
                write!(f, "零交叉吸附搜索半径 {radius_frames} 超过单周期长度的一半")
            }
            Self::FrameOverflow => {
                write!(f, "采样帧位置计算发生溢出")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "找不到指定的循环片段编号：{clip_id}")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "循环片段编号已存在：{clip_id}")
            }
            Self::NotchExceedsHalfCycle {
                notch_frames,
                max_frames,
            } => {
                write!(
                    f,
                    "接缝微淡化帧数 {notch_frames} 超过单周期半长上限 {max_frames}"
                )
            }
            Self::InvalidGridStep { step_frames } => {
                write!(f, "网格对齐步长必须大于零，当前值：{step_frames}")
            }
            Self::InvariantViolation { detail } => {
                write!(f, "循环拉伸规范不变量校验失败：{detail}")
            }
        }
    }
}

impl std::error::Error for LoopRepeatSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopNotchConfig {
    pub seam_duration_ms: f64,
    pub seam_curve: LoopSeamCurve,
    pub tail_mode: LoopTailMode,
    pub tail_fade_ms: f64,
    pub zero_cross_snap: bool,
    pub zero_cross_radius_frames: u32,
    pub repeat_policy: LoopRepeatPolicy,
    pub max_cycles: u32,
}

impl Default for LoopNotchConfig {
    fn default() -> Self {
        Self {
            seam_duration_ms: DEFAULT_SEAM_NOTCH_MS,
            seam_curve: LoopSeamCurve::EqualPower,
            tail_mode: LoopTailMode::FadeOutTail,
            tail_fade_ms: DEFAULT_TAIL_FADE_MS,
            zero_cross_snap: true,
            zero_cross_radius_frames: DEFAULT_ZERO_CROSS_RADIUS_FRAMES,
            repeat_policy: LoopRepeatPolicy::AllowUnalignedPartialTail,
            max_cycles: DEFAULT_MAX_CYCLES,
        }
    }
}

impl LoopNotchConfig {
    pub fn validate(
        &self,
        sample_rate_hz: u32,
        loop_len_frames: u64,
    ) -> Result<(), LoopRepeatSpecError> {
        if sample_rate_hz == 0 {
            return Err(LoopRepeatSpecError::InvalidSampleRate { sample_rate_hz });
        }
        if !self.seam_duration_ms.is_finite()
            || self.seam_duration_ms < 0.0
            || self.seam_duration_ms > MAX_SEAM_NOTCH_MS
        {
            return Err(LoopRepeatSpecError::InvalidNotchDurationMs {
                duration_ms: self.seam_duration_ms,
            });
        }
        if !self.tail_fade_ms.is_finite()
            || self.tail_fade_ms < 0.0
            || self.tail_fade_ms > MAX_TAIL_FADE_MS
        {
            return Err(LoopRepeatSpecError::InvalidTailFadeDurationMs {
                duration_ms: self.tail_fade_ms,
            });
        }
        if self.max_cycles == 0 {
            return Err(LoopRepeatSpecError::ExceedsMaxCycles {
                requested: 1,
                max_allowed: 0,
            });
        }
        let half_cycle = loop_len_frames / 2;
        if self.zero_cross_snap
            && u64::from(self.zero_cross_radius_frames) > half_cycle
            && half_cycle > 0
        {
            return Err(LoopRepeatSpecError::ZeroCrossRadiusInvalid {
                radius_frames: self.zero_cross_radius_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceLoopWindow {
    pub source_total_frames: u64,
    pub start_frames: u64,
    pub end_frames: u64,
    pub phase_offset_frames: u64,
}

impl SourceLoopWindow {
    pub fn loop_len_frames(&self) -> Result<u64, LoopRepeatSpecError> {
        if self.start_frames >= self.end_frames {
            return Err(LoopRepeatSpecError::EmptySourceWindow {
                start_frames: self.start_frames,
                end_frames: self.end_frames,
            });
        }
        Ok(self.end_frames - self.start_frames)
    }

    pub fn validate(&self) -> Result<u64, LoopRepeatSpecError> {
        let loop_len = self.loop_len_frames()?;
        if self.end_frames > self.source_total_frames {
            return Err(LoopRepeatSpecError::SourceWindowExceedsLength {
                end_frames: self.end_frames,
                source_total_frames: self.source_total_frames,
            });
        }
        if self.phase_offset_frames >= loop_len {
            return Err(LoopRepeatSpecError::SourceOffsetOutOfRange {
                offset_frames: self.phase_offset_frames,
                loop_len_frames: loop_len,
            });
        }
        Ok(loop_len)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipLoopStretchRequest {
    pub clip_id: LoopClipId,
    pub sample_rate_hz: u32,
    pub timeline_start_frames: u64,
    pub target_duration_frames: u64,
    pub source_window: SourceLoopWindow,
    pub notch_config: LoopNotchConfig,
    pub grid_step_frames: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CycleSegmentPlan {
    pub cycle_index: LoopCycleIndex,
    pub timeline_start_frames: u64,
    pub timeline_end_frames: u64,
    pub source_start_frames: u64,
    pub source_end_frames: u64,
    pub duration_frames: u64,
    pub is_partial_tail: bool,
    pub fade_in_frames: u64,
    pub fade_out_frames: u64,
    pub in_curve: LoopSeamCurve,
    pub out_curve: LoopSeamCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeamNotchRecord {
    pub seam_index: u32,
    pub left_cycle: LoopCycleIndex,
    pub right_cycle: LoopCycleIndex,
    pub boundary_timeline_frame: u64,
    pub notch_frames: u64,
    pub notch_start_frame: u64,
    pub notch_end_frame: u64,
    pub curve: LoopSeamCurve,
    pub clamped_by_half_cycle: bool,
    pub zero_cross_shifted_frames: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TailTruncationReport {
    pub mode: LoopTailMode,
    pub has_partial_tail: bool,
    pub raw_tail_frames: u64,
    pub rendered_tail_frames: u64,
    pub truncated_frames: u64,
    pub tail_fade_frames: u64,
    pub tail_fade_start_frame: u64,
    pub tail_fade_end_frame: u64,
    pub zero_cross_snapped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRepeatPlan {
    pub clip_id: LoopClipId,
    pub status: LoopStretchStatus,
    pub sample_rate_hz: u32,
    pub timeline_start_frames: u64,
    pub effective_duration_frames: u64,
    pub loop_len_frames: u64,
    pub full_cycle_count: u32,
    pub cycles: Vec<CycleSegmentPlan>,
    pub seams: Vec<SeamNotchRecord>,
    pub tail_report: TailTruncationReport,
}

impl LoopRepeatPlan {
    pub fn timeline_end_frames(&self) -> Result<u64, LoopRepeatSpecError> {
        self.timeline_start_frames
            .checked_add(self.effective_duration_frames)
            .ok_or(LoopRepeatSpecError::FrameOverflow)
    }

    pub fn source_frame_at_timeline_frame(&self, frame: u64) -> Option<u64> {
        let cycle = self
            .cycles
            .iter()
            .find(|seg| frame >= seg.timeline_start_frames && frame < seg.timeline_end_frames)?;
        let offset = frame.checked_sub(cycle.timeline_start_frames)?;
        cycle.source_start_frames.checked_add(offset)
    }

    pub fn gain_at_timeline_frame(&self, frame: u64) -> Option<f64> {
        let end_frame = self.timeline_end_frames().ok()?;
        if frame < self.timeline_start_frames || frame >= end_frame {
            return None;
        }
        let mut gain = 1.0_f64;
        for seam in &self.seams {
            if seam.notch_frames > 0
                && frame >= seam.notch_start_frame
                && frame < seam.notch_end_frame
            {
                let progress = (frame - seam.notch_start_frame) as f64 / seam.notch_frames as f64;
                if let Ok((fade_out, fade_in)) = seam.curve.gain_pair(progress) {
                    let combined = (fade_out * fade_out + fade_in * fade_in).sqrt();
                    gain = gain.min(combined.clamp(0.0, 1.0));
                }
            }
        }
        if self.tail_report.tail_fade_frames > 0
            && frame >= self.tail_report.tail_fade_start_frame
            && frame < self.tail_report.tail_fade_end_frame
        {
            let tail_pos = (frame - self.tail_report.tail_fade_start_frame) as f64
                / self.tail_report.tail_fade_frames as f64;
            let tail_curve = match self.tail_report.mode {
                LoopTailMode::TruncateHard => LoopSeamCurve::HardCut,
                LoopTailMode::FadeOutTail => LoopSeamCurve::EqualPower,
                LoopTailMode::SnapToZeroCross => LoopSeamCurve::Linear,
                LoopTailMode::PreserveReleaseTail => LoopSeamCurve::RaisedCosine,
            };
            if let Ok((tail_gain, _)) = tail_curve.gain_pair(tail_pos) {
                gain = gain.min(tail_gain);
            }
        }
        Some(gain.clamp(0.0, 1.0))
    }

    pub fn digest_hex(&self) -> String {
        let mut hash = FNV1A_OFFSET_BASIS;
        for b in self.clip_id.0.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for b in self.sample_rate_hz.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for b in self.timeline_start_frames.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for b in self.effective_duration_frames.to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for b in (self.cycles.len() as u64).to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for b in (self.seams.len() as u64).to_le_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for seg in &self.cycles {
            for val in [
                seg.timeline_start_frames,
                seg.timeline_end_frames,
                seg.source_start_frames,
                seg.source_end_frames,
                seg.fade_in_frames,
                seg.fade_out_frames,
            ] {
                for b in val.to_le_bytes() {
                    hash ^= u64::from(b);
                    hash = hash.wrapping_mul(FNV1A_PRIME);
                }
            }
        }
        for seam in &self.seams {
            for val in [
                seam.boundary_timeline_frame,
                seam.notch_frames,
                seam.zero_cross_shifted_frames as u64,
            ] {
                for b in val.to_le_bytes() {
                    hash ^= u64::from(b);
                    hash = hash.wrapping_mul(FNV1A_PRIME);
                }
            }
        }
        format!("{hash:016x}")
    }

    pub fn validate_invariants(&self) -> Result<(), LoopRepeatSpecError> {
        if self.cycles.is_empty() {
            return Err(LoopRepeatSpecError::InvariantViolation {
                detail: "周期列表不能为空",
            });
        }
        let mut cursor = self.timeline_start_frames;
        for (idx, seg) in self.cycles.iter().enumerate() {
            if seg.cycle_index.0 as usize != idx {
                return Err(LoopRepeatSpecError::InvariantViolation {
                    detail: "周期编号不连续",
                });
            }
            if seg.timeline_start_frames != cursor {
                return Err(LoopRepeatSpecError::InvariantViolation {
                    detail: "相邻周期时间轴首尾不衔接",
                });
            }
            let expected_end = seg
                .timeline_start_frames
                .checked_add(seg.duration_frames)
                .ok_or(LoopRepeatSpecError::FrameOverflow)?;
            if seg.timeline_end_frames != expected_end {
                return Err(LoopRepeatSpecError::InvariantViolation {
                    detail: "周期结束帧与时长不一致",
                });
            }
            let max_fade = seg.duration_frames / 2;
            if seg.fade_in_frames > max_fade && seg.duration_frames > 1 {
                return Err(LoopRepeatSpecError::NotchExceedsHalfCycle {
                    notch_frames: seg.fade_in_frames,
                    max_frames: max_fade,
                });
            }
            cursor = expected_end;
        }
        let plan_end = self.timeline_end_frames()?;
        if cursor != plan_end {
            return Err(LoopRepeatSpecError::InvariantViolation {
                detail: "总时长与末周期结束帧不一致",
            });
        }
        if self.seams.len() + 1 != self.cycles.len() {
            return Err(LoopRepeatSpecError::InvariantViolation {
                detail: "接缝记录数量与周期数不匹配",
            });
        }
        Ok(())
    }
}

pub fn ms_to_frames(duration_ms: f64, sample_rate_hz: u32) -> Result<u64, LoopRepeatSpecError> {
    if sample_rate_hz == 0 {
        return Err(LoopRepeatSpecError::InvalidSampleRate { sample_rate_hz });
    }
    if !duration_ms.is_finite() || duration_ms < 0.0 {
        return Err(LoopRepeatSpecError::NonFiniteGainParameter);
    }
    let frames = (duration_ms * f64::from(sample_rate_hz) / 1000.0).round();
    if !frames.is_finite() || frames < 0.0 || frames > u64::MAX as f64 {
        return Err(LoopRepeatSpecError::FrameOverflow);
    }
    Ok(frames as u64)
}

pub fn clamp_notch_frames(raw_notch_frames: u64, left_len: u64, right_len: u64) -> (u64, bool) {
    let max_left = left_len / 2;
    let max_right = right_len / 2;
    let limit = max_left.min(max_right);
    if raw_notch_frames > limit {
        (limit, true)
    } else {
        (raw_notch_frames, false)
    }
}

pub fn preview_seam_notch_gain(
    curve: LoopSeamCurve,
    sample_index: u64,
    notch_frames: u64,
) -> Result<(f64, f64), LoopRepeatSpecError> {
    if notch_frames == 0 {
        return Ok((0.0, 1.0));
    }
    let clamped_index = sample_index.min(notch_frames);
    let progress = clamped_index as f64 / notch_frames as f64;
    curve.gain_pair(progress)
}

pub fn find_nearest_zero_crossing(
    samples: &[f32],
    target_index: usize,
    max_radius: usize,
) -> Option<i64> {
    if samples.len() < 2 || target_index >= samples.len() {
        return None;
    }
    let mut best_offset: Option<i64> = None;
    for radius in 0..=max_radius {
        if target_index >= radius {
            let idx = target_index - radius;
            if idx + 1 < samples.len() {
                let a = samples[idx];
                let b = samples[idx + 1];
                if a.is_finite()
                    && b.is_finite()
                    && (a == 0.0 || (a < 0.0 && b >= 0.0) || (a > 0.0 && b <= 0.0))
                {
                    best_offset = Some(-(radius as i64));
                    break;
                }
            }
        }
        if radius > 0 {
            if let Some(idx) = target_index.checked_add(radius) {
                if idx + 1 < samples.len() {
                    let a = samples[idx];
                    let b = samples[idx + 1];
                    if a.is_finite()
                        && b.is_finite()
                        && (a == 0.0 || (a < 0.0 && b >= 0.0) || (a > 0.0 && b <= 0.0))
                    {
                        best_offset = Some(radius as i64);
                        break;
                    }
                }
            }
        }
    }
    best_offset
}

fn resolve_effective_duration(
    target_duration_frames: u64,
    loop_len_frames: u64,
    policy: LoopRepeatPolicy,
    grid_step_frames: Option<u64>,
) -> Result<(u64, u64), LoopRepeatSpecError> {
    if target_duration_frames == 0 {
        return Err(LoopRepeatSpecError::ZeroTargetDuration);
    }
    match policy {
        LoopRepeatPolicy::ExactSourceBounds => {
            let full_cycles = target_duration_frames / loop_len_frames;
            if full_cycles == 0 {
                Ok((loop_len_frames, 0))
            } else {
                let effective = full_cycles
                    .checked_mul(loop_len_frames)
                    .ok_or(LoopRepeatSpecError::FrameOverflow)?;
                let truncated = target_duration_frames - effective;
                Ok((effective, truncated))
            }
        }
        LoopRepeatPolicy::TrimToMusicalGrid => {
            let step = match grid_step_frames {
                Some(s) if s > 0 => s,
                Some(s) => {
                    return Err(LoopRepeatSpecError::InvalidGridStep { step_frames: s });
                }
                None => loop_len_frames,
            };
            let snapped = (target_duration_frames / step)
                .checked_mul(step)
                .ok_or(LoopRepeatSpecError::FrameOverflow)?;
            if snapped == 0 {
                Ok((target_duration_frames, 0))
            } else {
                Ok((snapped, target_duration_frames - snapped))
            }
        }
        LoopRepeatPolicy::AllowUnalignedPartialTail => Ok((target_duration_frames, 0)),
    }
}

pub fn compile_loop_repeat_plan(
    request: &ClipLoopStretchRequest,
    zero_cross_offsets: &BTreeMap<u32, i64>,
) -> Result<LoopRepeatPlan, LoopRepeatSpecError> {
    let loop_len = request.source_window.validate()?;
    request
        .notch_config
        .validate(request.sample_rate_hz, loop_len)?;

    let (effective_duration, policy_truncated) = resolve_effective_duration(
        request.target_duration_frames,
        loop_len,
        request.notch_config.repeat_policy,
        request.grid_step_frames,
    )?;

    let total_cycles_u64 = effective_duration.div_ceil(loop_len);
    if total_cycles_u64 > u64::from(request.notch_config.max_cycles) {
        return Err(LoopRepeatSpecError::ExceedsMaxCycles {
            requested: total_cycles_u64,
            max_allowed: request.notch_config.max_cycles,
        });
    }

    let raw_notch_frames = match request.notch_config.seam_curve {
        LoopSeamCurve::HardCut => 0,
        _ => ms_to_frames(
            request.notch_config.seam_duration_ms,
            request.sample_rate_hz,
        )?,
    };
    let raw_tail_fade_frames = match request.notch_config.tail_mode {
        LoopTailMode::TruncateHard => 0,
        _ => ms_to_frames(request.notch_config.tail_fade_ms, request.sample_rate_hz)?,
    };

    let mut cycles: Vec<CycleSegmentPlan> = Vec::with_capacity(total_cycles_u64 as usize);
    let mut seams: Vec<SeamNotchRecord> =
        Vec::with_capacity(total_cycles_u64.saturating_sub(1) as usize);
    let mut cursor = request.timeline_start_frames;
    let mut remaining = effective_duration;
    let mut full_cycle_count: u32 = 0;
    let mut any_clamped = false;

    let first_offset = request.source_window.phase_offset_frames;
    let mut cycle_idx: u32 = 0;

    while remaining > 0 {
        let source_offset = if cycle_idx == 0 { first_offset } else { 0 };
        let available_in_cycle = loop_len - source_offset;
        let seg_len = remaining.min(available_in_cycle);
        let is_partial = seg_len < loop_len && (cycle_idx > 0 || first_offset == 0);
        if !is_partial {
            full_cycle_count = full_cycle_count.saturating_add(1);
        }
        let seg_end = cursor
            .checked_add(seg_len)
            .ok_or(LoopRepeatSpecError::FrameOverflow)?;
        let src_start = request
            .source_window
            .start_frames
            .checked_add(source_offset)
            .ok_or(LoopRepeatSpecError::FrameOverflow)?;
        let src_end = src_start
            .checked_add(seg_len)
            .ok_or(LoopRepeatSpecError::FrameOverflow)?;

        cycles.push(CycleSegmentPlan {
            cycle_index: LoopCycleIndex(cycle_idx),
            timeline_start_frames: cursor,
            timeline_end_frames: seg_end,
            source_start_frames: src_start,
            source_end_frames: src_end,
            duration_frames: seg_len,
            is_partial_tail: remaining <= available_in_cycle && is_partial,
            fade_in_frames: 0,
            fade_out_frames: 0,
            in_curve: request.notch_config.seam_curve,
            out_curve: request.notch_config.seam_curve,
        });

        cursor = seg_end;
        remaining -= seg_len;
        cycle_idx = cycle_idx.saturating_add(1);
    }

    for seam_idx in 0..cycles.len().saturating_sub(1) {
        let left_len = cycles[seam_idx].duration_frames;
        let right_len = cycles[seam_idx + 1].duration_frames;
        let (notch_frames, clamped) = clamp_notch_frames(raw_notch_frames, left_len, right_len);
        if clamped {
            any_clamped = true;
        }
        let boundary = cycles[seam_idx].timeline_end_frames;
        let half_notch = notch_frames / 2;
        let requested_shift = if request.notch_config.zero_cross_snap {
            let raw_shift = zero_cross_offsets
                .get(&(seam_idx as u32))
                .copied()
                .unwrap_or(0);
            let max_r = i64::from(request.notch_config.zero_cross_radius_frames);
            raw_shift.clamp(-max_r, max_r)
        } else {
            0
        };
        let notch_start = boundary.saturating_sub(half_notch);
        let notch_end = notch_start
            .checked_add(notch_frames)
            .ok_or(LoopRepeatSpecError::FrameOverflow)?;

        cycles[seam_idx].fade_out_frames = half_notch;
        cycles[seam_idx + 1].fade_in_frames = notch_frames - half_notch;

        seams.push(SeamNotchRecord {
            seam_index: seam_idx as u32,
            left_cycle: LoopCycleIndex(seam_idx as u32),
            right_cycle: LoopCycleIndex((seam_idx + 1) as u32),
            boundary_timeline_frame: boundary,
            notch_frames,
            notch_start_frame: notch_start,
            notch_end_frame: notch_end,
            curve: request.notch_config.seam_curve,
            clamped_by_half_cycle: clamped,
            zero_cross_shifted_frames: requested_shift,
        });
    }

    let last_cycle = cycles
        .last_mut()
        .ok_or(LoopRepeatSpecError::InvariantViolation {
            detail: "周期列表不能为空",
        })?;
    let has_partial_tail = last_cycle.is_partial_tail || policy_truncated > 0;
    let max_tail_fade = last_cycle.duration_frames / 2;
    let tail_fade_frames = if has_partial_tail || raw_tail_fade_frames > 0 {
        raw_tail_fade_frames.min(max_tail_fade)
    } else {
        0
    };
    if tail_fade_frames < raw_tail_fade_frames
        && request.notch_config.tail_mode != LoopTailMode::TruncateHard
    {
        any_clamped = true;
    }
    let tail_fade_end = last_cycle.timeline_end_frames;
    let tail_fade_start = tail_fade_end.saturating_sub(tail_fade_frames);
    if tail_fade_frames > last_cycle.fade_out_frames {
        last_cycle.fade_out_frames = tail_fade_frames;
    }

    let tail_report = TailTruncationReport {
        mode: request.notch_config.tail_mode,
        has_partial_tail,
        raw_tail_frames: last_cycle.duration_frames.saturating_add(policy_truncated),
        rendered_tail_frames: last_cycle.duration_frames,
        truncated_frames: policy_truncated,
        tail_fade_frames,
        tail_fade_start_frame: tail_fade_start,
        tail_fade_end_frame: tail_fade_end,
        zero_cross_snapped: request.notch_config.tail_mode == LoopTailMode::SnapToZeroCross
            && request.notch_config.zero_cross_snap,
    };

    let status = if has_partial_tail {
        LoopStretchStatus::Truncated
    } else if any_clamped {
        LoopStretchStatus::Clamped
    } else {
        LoopStretchStatus::Active
    };

    let plan = LoopRepeatPlan {
        clip_id: request.clip_id,
        status,
        sample_rate_hz: request.sample_rate_hz,
        timeline_start_frames: request.timeline_start_frames,
        effective_duration_frames: effective_duration,
        loop_len_frames: loop_len,
        full_cycle_count,
        cycles,
        seams,
        tail_report,
    };
    plan.validate_invariants()?;
    Ok(plan)
}

#[derive(Debug, Default, Clone)]
pub struct LoopRepeatSpecRegistry {
    plans: BTreeMap<LoopClipId, LoopRepeatPlan>,
    truncated_clips: BTreeSet<LoopClipId>,
}

impl LoopRepeatSpecRegistry {
    pub fn new() -> Self {
        Self {
            plans: BTreeMap::new(),
            truncated_clips: BTreeSet::new(),
        }
    }

    pub fn register_plan(
        &mut self,
        request: &ClipLoopStretchRequest,
        zero_cross_offsets: &BTreeMap<u32, i64>,
    ) -> Result<LoopRepeatPlan, LoopRepeatSpecError> {
        if self.plans.contains_key(&request.clip_id) {
            return Err(LoopRepeatSpecError::DuplicateClipId {
                clip_id: request.clip_id.0,
            });
        }
        let plan = compile_loop_repeat_plan(request, zero_cross_offsets)?;
        if plan.tail_report.has_partial_tail {
            self.truncated_clips.insert(request.clip_id);
        }
        self.plans.insert(request.clip_id, plan.clone());
        Ok(plan)
    }

    pub fn update_plan(
        &mut self,
        request: &ClipLoopStretchRequest,
        zero_cross_offsets: &BTreeMap<u32, i64>,
    ) -> Result<LoopRepeatPlan, LoopRepeatSpecError> {
        if !self.plans.contains_key(&request.clip_id) {
            return Err(LoopRepeatSpecError::ClipNotFound {
                clip_id: request.clip_id.0,
            });
        }
        let plan = compile_loop_repeat_plan(request, zero_cross_offsets)?;
        if plan.tail_report.has_partial_tail {
            self.truncated_clips.insert(request.clip_id);
        } else {
            self.truncated_clips.remove(&request.clip_id);
        }
        self.plans.insert(request.clip_id, plan.clone());
        Ok(plan)
    }

    pub fn remove_plan(&mut self, clip_id: LoopClipId) -> Option<LoopRepeatPlan> {
        self.truncated_clips.remove(&clip_id);
        self.plans.remove(&clip_id)
    }

    pub fn get_plan(&self, clip_id: LoopClipId) -> Option<&LoopRepeatPlan> {
        self.plans.get(&clip_id)
    }

    pub fn truncated_clip_ids(&self) -> &BTreeSet<LoopClipId> {
        &self.truncated_clips
    }

    pub fn total_seams(&self) -> usize {
        self.plans.values().map(|p| p.seams.len()).sum()
    }

    pub fn len(&self) -> usize {
        self.plans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plans.is_empty()
    }
}

#[cfg(test)]
mod tests;
