use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;

const DEFAULT_MIN_CURVATURE: f64 = -1.0;
const DEFAULT_MAX_CURVATURE: f64 = 1.0;
const POWER_LAW_OCTAVE_SPAN: f64 = 3.0;
const S_CURVE_STEEPNESS_SPAN: f64 = 3.0;
const LOG_CURVE_ALPHA: f64 = 9.0;
const DEFAULT_EQUAL_POWER_TOLERANCE: f64 = 1e-5;
const DEFAULT_MIN_FADE_MS: f64 = 2.0;
const DEFAULT_MAX_FADE_MS: f64 = 50.0;

pub fn min_curvature() -> f64 {
    DEFAULT_MIN_CURVATURE
}

pub fn max_curvature() -> f64 {
    DEFAULT_MAX_CURVATURE
}

pub fn equal_power_tolerance() -> f64 {
    DEFAULT_EQUAL_POWER_TOLERANCE
}

pub fn default_fade_range_ms() -> (f64, f64) {
    (DEFAULT_MIN_FADE_MS, DEFAULT_MAX_FADE_MS)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FadeHandleId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeDirection {
    #[default]
    FadeIn,
    FadeOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeCurveLaw {
    Linear,
    PowerLaw,
    SCurve,
    #[default]
    EqualPower,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FadeHandleError {
    ClipNotFound(ClipId),
    DuplicateClip(ClipId),
    ClipLocked(ClipId),
    InvalidClipLength,
    NonFiniteCurvature,
    CurvatureOutOfRange,
    InvalidLengthBounds,
    FadeOverlapDetected,
    ZeroSampleRate,
    InvalidSampleCount,
    InvalidTolerance,
}

impl fmt::Display for FadeHandleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ClipNotFound(id) => write!(f, "未找到编号为 {} 的时间轴片段", id.0),
            Self::DuplicateClip(id) => write!(f, "时间轴片段编号 {} 已存在，无法重复注册", id.0),
            Self::ClipLocked(id) => write!(f, "时间轴片段 {} 已锁定，禁止拖拽淡入淡出句柄", id.0),
            Self::InvalidClipLength => write!(f, "时间轴片段长度必须大于零采样帧"),
            Self::NonFiniteCurvature => write!(f, "曲率参数必须为有限实数"),
            Self::CurvatureOutOfRange => write!(f, "曲率参数超出允许范围 [-1.0, 1.0]"),
            Self::InvalidLengthBounds => write!(f, "淡化长度边界无效，最小值不得大于最大值"),
            Self::FadeOverlapDetected => write!(f, "淡入与淡出区间总长度超出片段总长度"),
            Self::ZeroSampleRate => write!(f, "采样率必须大于零"),
            Self::InvalidSampleCount => write!(f, "采样点数量必须至少为 2"),
            Self::InvalidTolerance => write!(f, "等功率校验容差必须为有限正数"),
        }
    }
}

impl Error for FadeHandleError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeHandleSpec {
    pub handle_id: FadeHandleId,
    pub direction: FadeDirection,
    pub curve_law: FadeCurveLaw,
    pub length_frames: u64,
    pub curvature: f64,
    pub min_length_frames: u64,
    pub max_length_frames: u64,
    pub zero_cross_snap_radius_frames: u64,
}

impl FadeHandleSpec {
    pub fn validate(&self) -> Result<(), FadeHandleError> {
        if !self.curvature.is_finite() {
            return Err(FadeHandleError::NonFiniteCurvature);
        }
        if self.curvature < DEFAULT_MIN_CURVATURE || self.curvature > DEFAULT_MAX_CURVATURE {
            return Err(FadeHandleError::CurvatureOutOfRange);
        }
        if self.min_length_frames > self.max_length_frames {
            return Err(FadeHandleError::InvalidLengthBounds);
        }
        if self.length_frames < self.min_length_frames
            || self.length_frames > self.max_length_frames
        {
            return Err(FadeHandleError::InvalidLengthBounds);
        }
        Ok(())
    }

    pub fn label_zh(&self) -> &'static str {
        match (self.direction, self.curve_law) {
            (FadeDirection::FadeIn, FadeCurveLaw::Linear) => "线性淡入",
            (FadeDirection::FadeIn, FadeCurveLaw::PowerLaw) => "指数律淡入",
            (FadeDirection::FadeIn, FadeCurveLaw::SCurve) => "S曲线淡入",
            (FadeDirection::FadeIn, FadeCurveLaw::EqualPower) => "等功率淡入",
            (FadeDirection::FadeIn, FadeCurveLaw::Logarithmic) => "对数律淡入",
            (FadeDirection::FadeOut, FadeCurveLaw::Linear) => "线性淡出",
            (FadeDirection::FadeOut, FadeCurveLaw::PowerLaw) => "指数律淡出",
            (FadeDirection::FadeOut, FadeCurveLaw::SCurve) => "S曲线淡出",
            (FadeDirection::FadeOut, FadeCurveLaw::EqualPower) => "等功率淡出",
            (FadeDirection::FadeOut, FadeCurveLaw::Logarithmic) => "对数律淡出",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandleDragDelta {
    pub direction: FadeDirection,
    pub delta_length_frames: i64,
    pub delta_curvature: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundaryProtectionReport {
    pub clamped_length: bool,
    pub clamped_curvature: bool,
    pub prevented_overlap: bool,
    pub applied_length_frames: u64,
    pub applied_curvature: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqualPowerCheckReport {
    pub sample_count: usize,
    pub max_power_sum_deviation: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipFadeEnvelope {
    pub clip_id: ClipId,
    pub clip_length_frames: u64,
    pub fade_in: FadeHandleSpec,
    pub fade_out: FadeHandleSpec,
}

impl ClipFadeEnvelope {
    pub fn new(
        clip_id: ClipId,
        clip_length_frames: u64,
        fade_in: FadeHandleSpec,
        fade_out: FadeHandleSpec,
    ) -> Result<Self, FadeHandleError> {
        if clip_length_frames == 0 {
            return Err(FadeHandleError::InvalidClipLength);
        }
        fade_in.validate()?;
        fade_out.validate()?;
        let sum = fade_in.length_frames.saturating_add(fade_out.length_frames);
        if sum > clip_length_frames {
            return Err(FadeHandleError::FadeOverlapDetected);
        }
        Ok(Self {
            clip_id,
            clip_length_frames,
            fade_in,
            fade_out,
        })
    }

    pub fn apply_drag(
        &mut self,
        drag: HandleDragDelta,
    ) -> Result<BoundaryProtectionReport, FadeHandleError> {
        if !drag.delta_curvature.is_finite() {
            return Err(FadeHandleError::NonFiniteCurvature);
        }
        let other_length = match drag.direction {
            FadeDirection::FadeIn => self.fade_out.length_frames,
            FadeDirection::FadeOut => self.fade_in.length_frames,
        };
        let target = match drag.direction {
            FadeDirection::FadeIn => &mut self.fade_in,
            FadeDirection::FadeOut => &mut self.fade_out,
        };

        let raw_len = (target.length_frames as i128) + (drag.delta_length_frames as i128);
        let min_len = target.min_length_frames as i128;
        let max_len = target.max_length_frames as i128;
        let available_non_overlap = self.clip_length_frames.saturating_sub(other_length) as i128;

        let mut clamped_length = false;
        let mut prevented_overlap = false;

        let mut next_len = raw_len;
        if next_len < min_len {
            next_len = min_len;
            clamped_length = true;
        }
        if next_len > max_len {
            next_len = max_len;
            clamped_length = true;
        }
        if next_len > available_non_overlap {
            next_len = available_non_overlap;
            prevented_overlap = true;
        }

        let final_len = if next_len < 0 { 0 } else { next_len as u64 };
        let raw_curvature = target.curvature + drag.delta_curvature;
        let mut clamped_curvature = false;
        let final_curvature = if raw_curvature < DEFAULT_MIN_CURVATURE {
            clamped_curvature = true;
            DEFAULT_MIN_CURVATURE
        } else if raw_curvature > DEFAULT_MAX_CURVATURE {
            clamped_curvature = true;
            DEFAULT_MAX_CURVATURE
        } else {
            raw_curvature
        };

        target.length_frames = final_len;
        target.curvature = final_curvature;

        Ok(BoundaryProtectionReport {
            clamped_length,
            clamped_curvature,
            prevented_overlap,
            applied_length_frames: final_len,
            applied_curvature: final_curvature,
        })
    }

    pub fn gain_at_frame(&self, frame_index: u64) -> f64 {
        if frame_index >= self.clip_length_frames {
            return 0.0;
        }
        let mut gain = 1.0_f64;

        if self.fade_in.length_frames > 0 && frame_index < self.fade_in.length_frames {
            let t = (frame_index as f64) / (self.fade_in.length_frames as f64);
            let fade_gain = evaluate_fade_curve(
                t,
                self.fade_in.curve_law,
                self.fade_in.curvature,
                FadeDirection::FadeIn,
            );
            gain *= fade_gain;
        }

        let fade_out_start = self
            .clip_length_frames
            .saturating_sub(self.fade_out.length_frames);
        if self.fade_out.length_frames > 0 && frame_index >= fade_out_start {
            let elapsed = frame_index.saturating_sub(fade_out_start);
            let t = (elapsed as f64) / (self.fade_out.length_frames as f64);
            let fade_gain = evaluate_fade_curve(
                t,
                self.fade_out.curve_law,
                self.fade_out.curvature,
                FadeDirection::FadeOut,
            );
            gain *= fade_gain;
        }

        gain.clamp(0.0, 1.0)
    }

    pub fn verify_equal_power_boundary(
        &self,
        sample_count: usize,
        tolerance: f64,
    ) -> Result<EqualPowerCheckReport, FadeHandleError> {
        check_equal_power_pair(
            self.fade_in.curvature,
            self.fade_out.curvature,
            sample_count,
            tolerance,
        )
    }
}

pub fn curvature_to_exponent(curvature: f64) -> f64 {
    let c = curvature.clamp(DEFAULT_MIN_CURVATURE, DEFAULT_MAX_CURVATURE);
    2.0_f64.powf(c * POWER_LAW_OCTAVE_SPAN)
}

pub fn exponent_to_curvature(exponent: f64) -> Result<f64, FadeHandleError> {
    if !exponent.is_finite() || exponent <= 0.0 {
        return Err(FadeHandleError::NonFiniteCurvature);
    }
    let raw = exponent.log2() / POWER_LAW_OCTAVE_SPAN;
    if raw < DEFAULT_MIN_CURVATURE || raw > DEFAULT_MAX_CURVATURE {
        return Err(FadeHandleError::CurvatureOutOfRange);
    }
    Ok(raw)
}

pub fn evaluate_power_law(t: f64, curvature: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    if u == 0.0 || u == 1.0 {
        return u;
    }
    let p = curvature_to_exponent(curvature);
    u.powf(p).clamp(0.0, 1.0)
}

pub fn evaluate_s_curve(t: f64, curvature: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    if u == 0.0 || u == 1.0 {
        return u;
    }
    let c = curvature.clamp(DEFAULT_MIN_CURVATURE, DEFAULT_MAX_CURVATURE);
    let p = if c >= 0.0 {
        1.0 + c * S_CURVE_STEEPNESS_SPAN
    } else {
        1.0 / (1.0 + (-c) * S_CURVE_STEEPNESS_SPAN)
    };
    let y = if u <= 0.5 {
        0.5 * (2.0 * u).powf(p)
    } else {
        1.0 - 0.5 * (2.0 * (1.0 - u)).powf(p)
    };
    y.clamp(0.0, 1.0)
}

pub fn evaluate_logarithmic(t: f64, curvature: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    if u == 0.0 || u == 1.0 {
        return u;
    }
    let c = curvature.clamp(DEFAULT_MIN_CURVATURE, DEFAULT_MAX_CURVATURE);
    let alpha = LOG_CURVE_ALPHA * (1.0 + 0.5 * c).max(0.25);
    let y = (1.0 + alpha * u).ln() / (1.0 + alpha).ln();
    y.clamp(0.0, 1.0)
}

pub fn evaluate_equal_power_pair(t: f64, curvature: f64) -> (f64, f64) {
    let u = t.clamp(0.0, 1.0);
    let warped = evaluate_power_law(u, curvature);
    let angle = warped * FRAC_PI_2;
    (angle.sin().clamp(0.0, 1.0), angle.cos().clamp(0.0, 1.0))
}

pub fn evaluate_fade_curve(
    progress: f64,
    curve_law: FadeCurveLaw,
    curvature: f64,
    direction: FadeDirection,
) -> f64 {
    let u = progress.clamp(0.0, 1.0);
    match curve_law {
        FadeCurveLaw::Linear => match direction {
            FadeDirection::FadeIn => u,
            FadeDirection::FadeOut => 1.0 - u,
        },
        FadeCurveLaw::PowerLaw => match direction {
            FadeDirection::FadeIn => evaluate_power_law(u, curvature),
            FadeDirection::FadeOut => 1.0 - evaluate_power_law(u, curvature),
        },
        FadeCurveLaw::SCurve => match direction {
            FadeDirection::FadeIn => evaluate_s_curve(u, curvature),
            FadeDirection::FadeOut => 1.0 - evaluate_s_curve(u, curvature),
        },
        FadeCurveLaw::EqualPower => {
            let (fade_in_g, fade_out_g) = evaluate_equal_power_pair(u, curvature);
            match direction {
                FadeDirection::FadeIn => fade_in_g,
                FadeDirection::FadeOut => fade_out_g,
            }
        }
        FadeCurveLaw::Logarithmic => match direction {
            FadeDirection::FadeIn => evaluate_logarithmic(u, curvature),
            FadeDirection::FadeOut => 1.0 - evaluate_logarithmic(u, curvature),
        },
    }
}

pub fn check_equal_power_pair(
    fade_in_curvature: f64,
    fade_out_curvature: f64,
    sample_count: usize,
    tolerance: f64,
) -> Result<EqualPowerCheckReport, FadeHandleError> {
    if !fade_in_curvature.is_finite() || !fade_out_curvature.is_finite() {
        return Err(FadeHandleError::NonFiniteCurvature);
    }
    if sample_count < 2 {
        return Err(FadeHandleError::InvalidSampleCount);
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(FadeHandleError::InvalidTolerance);
    }
    let shared_curvature = 0.5 * (fade_in_curvature + fade_out_curvature);
    let mut max_dev = 0.0_f64;
    let denom = (sample_count - 1) as f64;
    for idx in 0..sample_count {
        let t = (idx as f64) / denom;
        let (in_g, out_g) = evaluate_equal_power_pair(t, shared_curvature);
        let power_sum = in_g * in_g + out_g * out_g;
        let dev = (power_sum - 1.0).abs();
        if dev > max_dev {
            max_dev = dev;
        }
    }
    Ok(EqualPowerCheckReport {
        sample_count,
        max_power_sum_deviation: max_dev,
        within_tolerance: max_dev <= tolerance,
    })
}

pub fn ms_to_frames_clamped(duration_ms: f64, sample_rate_hz: u32) -> Result<u64, FadeHandleError> {
    if sample_rate_hz == 0 {
        return Err(FadeHandleError::ZeroSampleRate);
    }
    if !duration_ms.is_finite() {
        return Err(FadeHandleError::NonFiniteCurvature);
    }
    let clamped_ms = duration_ms.clamp(DEFAULT_MIN_FADE_MS, DEFAULT_MAX_FADE_MS);
    let frames = (clamped_ms * (sample_rate_hz as f64) / 1000.0).round();
    Ok(frames.max(0.0) as u64)
}

#[derive(Debug, Clone, Default)]
pub struct FadeCurveRegistry {
    envelopes: BTreeMap<ClipId, ClipFadeEnvelope>,
    locked_clips: BTreeSet<ClipId>,
}

impl FadeCurveRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_clip(&mut self, envelope: ClipFadeEnvelope) -> Result<(), FadeHandleError> {
        if self.envelopes.contains_key(&envelope.clip_id) {
            return Err(FadeHandleError::DuplicateClip(envelope.clip_id));
        }
        self.envelopes.insert(envelope.clip_id, envelope);
        Ok(())
    }

    pub fn lock_clip(&mut self, clip_id: ClipId) -> Result<(), FadeHandleError> {
        if !self.envelopes.contains_key(&clip_id) {
            return Err(FadeHandleError::ClipNotFound(clip_id));
        }
        self.locked_clips.insert(clip_id);
        Ok(())
    }

    pub fn unlock_clip(&mut self, clip_id: ClipId) -> Result<(), FadeHandleError> {
        if !self.envelopes.contains_key(&clip_id) {
            return Err(FadeHandleError::ClipNotFound(clip_id));
        }
        self.locked_clips.remove(&clip_id);
        Ok(())
    }

    pub fn apply_handle_drag(
        &mut self,
        clip_id: ClipId,
        drag: HandleDragDelta,
    ) -> Result<BoundaryProtectionReport, FadeHandleError> {
        if self.locked_clips.contains(&clip_id) {
            return Err(FadeHandleError::ClipLocked(clip_id));
        }
        let env = self
            .envelopes
            .get_mut(&clip_id)
            .ok_or(FadeHandleError::ClipNotFound(clip_id))?;
        env.apply_drag(drag)
    }

    pub fn get(&self, clip_id: ClipId) -> Option<&ClipFadeEnvelope> {
        self.envelopes.get(&clip_id)
    }

    pub fn evaluate_clip_gain_at(
        &self,
        clip_id: ClipId,
        frame_index: u64,
    ) -> Result<f64, FadeHandleError> {
        let env = self
            .envelopes
            .get(&clip_id)
            .ok_or(FadeHandleError::ClipNotFound(clip_id))?;
        Ok(env.gain_at_frame(frame_index))
    }

    pub fn clip_count(&self) -> usize {
        self.envelopes.len()
    }

    pub fn locked_count(&self) -> usize {
        self.locked_clips.len()
    }

    pub fn summary_digest(&self) -> BTreeMap<ClipId, (u64, u64, bool)> {
        let mut out = BTreeMap::new();
        for (id, env) in &self.envelopes {
            out.insert(
                *id,
                (
                    env.fade_in.length_frames,
                    env.fade_out.length_frames,
                    self.locked_clips.contains(id),
                ),
            );
        }
        out
    }
}

#[cfg(test)]
mod tests;
