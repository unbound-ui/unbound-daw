use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeDirection {
    FadeIn,
    FadeOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeCurveShape {
    Linear,
    EqualPower,
    Logarithmic,
    Exponential,
    SCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FadeError {
    InvalidTension {
        tension: f64,
    },
    InvalidProgress {
        progress: f64,
    },
    InvalidClipRange {
        clip_id: u64,
        start_sample: u64,
        end_sample: u64,
    },
    InvalidFadeDuration {
        clip_id: u64,
        fade_in_samples: u64,
        fade_out_samples: u64,
        clip_len: u64,
    },
    InvalidTolerance {
        tolerance: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    EmptyClipList,
    InvalidCheckPoints {
        check_points: usize,
    },
    SampleOutOfJunction {
        sample_pos: u64,
        overlap_start: u64,
        overlap_end: u64,
    },
    EnergyConservationViolated {
        junction_index: usize,
        progress: f64,
        energy_sum: f64,
        tolerance: f64,
    },
}

impl fmt::Display for FadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTension { tension } => {
                write!(
                    f,
                    "曲率张力参数非法：{tension}，有效范围为 -1.0 到 1.0 且必须为有限值"
                )
            }
            Self::InvalidProgress { progress } => {
                write!(
                    f,
                    "淡化进度参数非法：{progress}，有效范围为 0.0 到 1.0 且必须为有限值"
                )
            }
            Self::InvalidClipRange {
                clip_id,
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "音频片段 {clip_id} 区间非法：起始采样点 {start_sample} 必须小于结束采样点 {end_sample}"
                )
            }
            Self::InvalidFadeDuration {
                clip_id,
                fade_in_samples,
                fade_out_samples,
                clip_len,
            } => {
                write!(
                    f,
                    "音频片段 {clip_id} 淡化长度非法：淡入 {fade_in_samples}、淡出 {fade_out_samples}，片段总长度 {clip_len}"
                )
            }
            Self::InvalidTolerance { tolerance } => {
                write!(
                    f,
                    "能量守恒容差非法：{tolerance}，必须为大于 0.0 且小于等于 1.0 的有限值"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法：{sample_rate_hz} Hz，必须大于 0")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "检测到重复的音频片段标识：{clip_id}")
            }
            Self::EmptyClipList => write!(f, "音频片段列表不能为空"),
            Self::InvalidCheckPoints { check_points } => {
                write!(
                    f,
                    "能量守恒采样校验点数非法：{check_points}，至少需要 2 个点"
                )
            }
            Self::SampleOutOfJunction {
                sample_pos,
                overlap_start,
                overlap_end,
            } => {
                write!(
                    f,
                    "采样位置 {sample_pos} 超出交叉淡化衔接区间 [{overlap_start}, {overlap_end})"
                )
            }
            Self::EnergyConservationViolated {
                junction_index,
                progress,
                energy_sum,
                tolerance,
            } => {
                write!(
                    f,
                    "第 {junction_index} 处衔接在进度 {progress:.4} 处违反能量守恒：功率和为 {energy_sum:.6}，超出容差 {tolerance:.6}"
                )
            }
        }
    }
}

impl std::error::Error for FadeError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeCurveSpec {
    pub shape: FadeCurveShape,
    pub tension: f64,
}

impl FadeCurveSpec {
    pub fn new(shape: FadeCurveShape, tension: f64) -> Result<Self, FadeError> {
        let spec = Self { shape, tension };
        spec.validate()?;
        Ok(spec)
    }

    pub fn neutral(shape: FadeCurveShape) -> Self {
        Self {
            shape,
            tension: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), FadeError> {
        if !self.tension.is_finite() || self.tension < -1.0 || self.tension > 1.0 {
            return Err(FadeError::InvalidTension {
                tension: self.tension,
            });
        }
        Ok(())
    }

    pub fn eval_normalized(
        &self,
        progress: f64,
        direction: FadeDirection,
    ) -> Result<f64, FadeError> {
        self.validate()?;
        validate_progress(progress)?;
        let (out_gain, in_gain) = eval_curve_pair_unchecked(self.shape, self.tension, progress);
        match direction {
            FadeDirection::FadeIn => Ok(in_gain),
            FadeDirection::FadeOut => Ok(out_gain),
        }
    }

    pub fn eval_pair(&self, progress: f64) -> Result<(f64, f64), FadeError> {
        self.validate()?;
        validate_progress(progress)?;
        Ok(eval_curve_pair_unchecked(
            self.shape,
            self.tension,
            progress,
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipFadeSegment {
    pub clip_id: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_in_curve: FadeCurveSpec,
    pub fade_out_curve: FadeCurveSpec,
}

impl ClipFadeSegment {
    pub fn new(
        clip_id: u64,
        start_sample: u64,
        end_sample: u64,
        fade_in_samples: u64,
        fade_out_samples: u64,
        fade_in_curve: FadeCurveSpec,
        fade_out_curve: FadeCurveSpec,
    ) -> Result<Self, FadeError> {
        let segment = Self {
            clip_id,
            start_sample,
            end_sample,
            fade_in_samples,
            fade_out_samples,
            fade_in_curve,
            fade_out_curve,
        };
        segment.validate()?;
        Ok(segment)
    }

    pub fn len_samples(&self) -> u64 {
        self.end_sample.saturating_sub(self.start_sample)
    }

    pub fn validate(&self) -> Result<(), FadeError> {
        if self.start_sample >= self.end_sample {
            return Err(FadeError::InvalidClipRange {
                clip_id: self.clip_id,
                start_sample: self.start_sample,
                end_sample: self.end_sample,
            });
        }
        self.fade_in_curve.validate()?;
        self.fade_out_curve.validate()?;
        Ok(())
    }

    pub fn clip_fade_boundaries(&self) -> (Self, bool) {
        let clip_len = self.len_samples();
        let mut fade_in = self.fade_in_samples.min(clip_len);
        let mut fade_out = self.fade_out_samples.min(clip_len);
        let mut clipped = fade_in != self.fade_in_samples || fade_out != self.fade_out_samples;
        let sum = fade_in.saturating_add(fade_out);
        if sum > clip_len {
            let ratio = clip_len as f64 / sum as f64;
            fade_in = ((fade_in as f64) * ratio).floor() as u64;
            fade_out = clip_len.saturating_sub(fade_in);
            clipped = true;
        }
        (
            Self {
                clip_id: self.clip_id,
                start_sample: self.start_sample,
                end_sample: self.end_sample,
                fade_in_samples: fade_in,
                fade_out_samples: fade_out,
                fade_in_curve: self.fade_in_curve,
                fade_out_curve: self.fade_out_curve,
            },
            clipped,
        )
    }

    pub fn gain_at_sample(&self, sample_pos: u64) -> Result<f64, FadeError> {
        self.validate()?;
        let clip_len = self.len_samples();
        let sum = self.fade_in_samples.saturating_add(self.fade_out_samples);
        if sum > clip_len {
            return Err(FadeError::InvalidFadeDuration {
                clip_id: self.clip_id,
                fade_in_samples: self.fade_in_samples,
                fade_out_samples: self.fade_out_samples,
                clip_len,
            });
        }
        if sample_pos < self.start_sample || sample_pos >= self.end_sample {
            return Ok(0.0);
        }
        let local = sample_pos - self.start_sample;
        let mut gain = 1.0_f64;
        if self.fade_in_samples > 0 && local < self.fade_in_samples {
            let p = normalize_sample_progress(local, self.fade_in_samples);
            gain *= self
                .fade_in_curve
                .eval_normalized(p, FadeDirection::FadeIn)?;
        }
        let from_end = clip_len - local;
        if self.fade_out_samples > 0 && from_end <= self.fade_out_samples {
            let out_local = self.fade_out_samples - from_end;
            let p = normalize_sample_progress(out_local, self.fade_out_samples);
            gain *= self
                .fade_out_curve
                .eval_normalized(p, FadeDirection::FadeOut)?;
        }
        Ok(gain.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyConservationReport {
    pub sample_count: usize,
    pub min_energy: f64,
    pub max_energy: f64,
    pub max_abs_deviation: f64,
    pub mean_energy: f64,
    pub rms_error: f64,
    pub min_linear_sum: f64,
    pub max_linear_sum: f64,
    pub conserved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeJunction {
    pub index: usize,
    pub outgoing_clip_id: u64,
    pub incoming_clip_id: u64,
    pub overlap_start: u64,
    pub overlap_end: u64,
    pub effective_len: u64,
    pub clipped_outgoing_fade: u64,
    pub clipped_incoming_fade: u64,
    pub curve: FadeCurveSpec,
    pub energy_report: EnergyConservationReport,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JunctionPlanPolicy {
    pub default_crossfade_curve: FadeCurveSpec,
    pub max_auto_crossfade_samples: u64,
    pub energy_tolerance: f64,
    pub check_points: usize,
    pub sample_rate_hz: u32,
}

impl JunctionPlanPolicy {
    pub fn equal_power_default(sample_rate_hz: u32) -> Result<Self, FadeError> {
        let policy = Self {
            default_crossfade_curve: FadeCurveSpec::neutral(FadeCurveShape::EqualPower),
            max_auto_crossfade_samples: u64::from(sample_rate_hz) / 10,
            energy_tolerance: 1.0e-6,
            check_points: 65,
            sample_rate_hz,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), FadeError> {
        self.default_crossfade_curve.validate()?;
        if !self.energy_tolerance.is_finite()
            || self.energy_tolerance <= 0.0
            || self.energy_tolerance > 1.0
        {
            return Err(FadeError::InvalidTolerance {
                tolerance: self.energy_tolerance,
            });
        }
        if self.check_points < 2 {
            return Err(FadeError::InvalidCheckPoints {
                check_points: self.check_points,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(FadeError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct JunctionPlanSummary {
    pub clips: Vec<ClipFadeSegment>,
    pub junctions: Vec<CrossfadeJunction>,
    pub clip_index_by_id: BTreeMap<u64, usize>,
    pub clipped_clip_ids: BTreeSet<u64>,
    pub conserved_junction_count: usize,
    pub total_overlap_samples: u64,
}

pub fn evaluate_energy_conservation(
    curve: &FadeCurveSpec,
    check_points: usize,
    tolerance: f64,
) -> Result<EnergyConservationReport, FadeError> {
    curve.validate()?;
    if check_points < 2 {
        return Err(FadeError::InvalidCheckPoints { check_points });
    }
    if !tolerance.is_finite() || tolerance <= 0.0 || tolerance > 1.0 {
        return Err(FadeError::InvalidTolerance { tolerance });
    }

    let denom = (check_points - 1) as f64;
    let mut min_energy = f64::INFINITY;
    let mut max_energy = f64::NEG_INFINITY;
    let mut max_abs_deviation = 0.0_f64;
    let mut energy_acc = 0.0_f64;
    let mut sq_err_acc = 0.0_f64;
    let mut min_linear_sum = f64::INFINITY;
    let mut max_linear_sum = f64::NEG_INFINITY;

    for idx in 0..check_points {
        let p = idx as f64 / denom;
        let (out_gain, in_gain) = eval_curve_pair_unchecked(curve.shape, curve.tension, p);
        let energy = out_gain * out_gain + in_gain * in_gain;
        let linear_sum = out_gain + in_gain;
        let deviation = (energy - 1.0).abs();

        if energy < min_energy {
            min_energy = energy;
        }
        if energy > max_energy {
            max_energy = energy;
        }
        if deviation > max_abs_deviation {
            max_abs_deviation = deviation;
        }
        if linear_sum < min_linear_sum {
            min_linear_sum = linear_sum;
        }
        if linear_sum > max_linear_sum {
            max_linear_sum = linear_sum;
        }
        energy_acc += energy;
        sq_err_acc += deviation * deviation;
    }

    let sample_f = check_points as f64;
    Ok(EnergyConservationReport {
        sample_count: check_points,
        min_energy,
        max_energy,
        max_abs_deviation,
        mean_energy: energy_acc / sample_f,
        rms_error: (sq_err_acc / sample_f).sqrt(),
        min_linear_sum,
        max_linear_sum,
        conserved: max_abs_deviation <= tolerance,
    })
}

pub fn validate_energy_conservation(
    curve: &FadeCurveSpec,
    check_points: usize,
    tolerance: f64,
    junction_index: usize,
) -> Result<EnergyConservationReport, FadeError> {
    let report = evaluate_energy_conservation(curve, check_points, tolerance)?;
    if !report.conserved {
        let denom = (check_points - 1) as f64;
        for idx in 0..check_points {
            let p = idx as f64 / denom;
            let (out_gain, in_gain) = eval_curve_pair_unchecked(curve.shape, curve.tension, p);
            let energy = out_gain * out_gain + in_gain * in_gain;
            if (energy - 1.0).abs() > tolerance {
                return Err(FadeError::EnergyConservationViolated {
                    junction_index,
                    progress: p,
                    energy_sum: energy,
                    tolerance,
                });
            }
        }
    }
    Ok(report)
}

pub fn build_junction_plan(
    clips: &[ClipFadeSegment],
    policy: &JunctionPlanPolicy,
) -> Result<JunctionPlanSummary, FadeError> {
    policy.validate()?;
    if clips.is_empty() {
        return Err(FadeError::EmptyClipList);
    }

    let mut seen = BTreeSet::new();
    let mut normalized = Vec::with_capacity(clips.len());
    let mut clipped_clip_ids = BTreeSet::new();

    for clip in clips {
        clip.validate()?;
        if !seen.insert(clip.clip_id) {
            return Err(FadeError::DuplicateClipId {
                clip_id: clip.clip_id,
            });
        }
        let (bounded, was_clipped) = clip.clip_fade_boundaries();
        if was_clipped {
            clipped_clip_ids.insert(clip.clip_id);
        }
        normalized.push(bounded);
    }

    normalized.sort_by_key(|c| (c.start_sample, c.end_sample, c.clip_id));

    let mut clip_index_by_id = BTreeMap::new();
    for (idx, clip) in normalized.iter().enumerate() {
        clip_index_by_id.insert(clip.clip_id, idx);
    }

    let mut junctions = Vec::new();
    let mut conserved_junction_count = 0_usize;
    let mut total_overlap_samples = 0_u64;

    let default_report = evaluate_energy_conservation(
        &policy.default_crossfade_curve,
        policy.check_points,
        policy.energy_tolerance,
    )?;

    for idx in 0..normalized.len().saturating_sub(1) {
        let out_start = normalized[idx].start_sample;
        let out_end = normalized[idx].end_sample;
        let out_len = normalized[idx].len_samples();
        let out_id = normalized[idx].clip_id;
        let out_fade_orig = normalized[idx].fade_out_samples;

        let in_start = normalized[idx + 1].start_sample;
        let in_end = normalized[idx + 1].end_sample;
        let in_len = normalized[idx + 1].len_samples();
        let in_id = normalized[idx + 1].clip_id;
        let in_fade_orig = normalized[idx + 1].fade_in_samples;

        if in_start > out_end {
            continue;
        }

        let max_len = out_len.min(in_len);
        let (overlap_start, overlap_end, effective_len) = if in_start < out_end {
            let raw_overlap = out_end.min(in_end).saturating_sub(in_start);
            let bounded = raw_overlap.min(max_len);
            let start = in_start;
            let end = start.saturating_add(bounded);
            (start, end, bounded)
        } else {
            let requested = if out_fade_orig > 0 || in_fade_orig > 0 {
                out_fade_orig.max(in_fade_orig)
            } else {
                policy.max_auto_crossfade_samples
            };
            let bounded = requested
                .min(max_len)
                .min(policy.max_auto_crossfade_samples);
            let half_left = bounded / 2;
            let half_right = bounded.saturating_sub(half_left);
            let start = out_end.saturating_sub(half_left).max(out_start);
            let end = in_start.saturating_add(half_right).min(in_end);
            (start, end, end.saturating_sub(start))
        };

        if effective_len == 0 {
            continue;
        }

        let clipped_out = effective_len.min(out_len);
        let clipped_in = effective_len.min(in_len);

        if normalized[idx].fade_out_samples != clipped_out {
            normalized[idx].fade_out_samples = clipped_out;
            clipped_clip_ids.insert(out_id);
        }
        if normalized[idx + 1].fade_in_samples != clipped_in {
            normalized[idx + 1].fade_in_samples = clipped_in;
            clipped_clip_ids.insert(in_id);
        }

        let (bounded_out, out_reclipped) = normalized[idx].clip_fade_boundaries();
        if out_reclipped {
            normalized[idx] = bounded_out;
            clipped_clip_ids.insert(out_id);
        }
        let (bounded_in, in_reclipped) = normalized[idx + 1].clip_fade_boundaries();
        if in_reclipped {
            normalized[idx + 1] = bounded_in;
            clipped_clip_ids.insert(in_id);
        }

        if default_report.conserved {
            conserved_junction_count += 1;
        }
        total_overlap_samples = total_overlap_samples.saturating_add(effective_len);

        junctions.push(CrossfadeJunction {
            index: junctions.len(),
            outgoing_clip_id: out_id,
            incoming_clip_id: in_id,
            overlap_start,
            overlap_end,
            effective_len,
            clipped_outgoing_fade: normalized[idx].fade_out_samples,
            clipped_incoming_fade: normalized[idx + 1].fade_in_samples,
            curve: policy.default_crossfade_curve,
            energy_report: default_report.clone(),
        });
    }

    Ok(JunctionPlanSummary {
        clips: normalized,
        junctions,
        clip_index_by_id,
        clipped_clip_ids,
        conserved_junction_count,
        total_overlap_samples,
    })
}

pub fn sample_junction_gains(
    junction: &CrossfadeJunction,
    sample_pos: u64,
) -> Result<(f64, f64), FadeError> {
    if sample_pos < junction.overlap_start || sample_pos >= junction.overlap_end {
        return Err(FadeError::SampleOutOfJunction {
            sample_pos,
            overlap_start: junction.overlap_start,
            overlap_end: junction.overlap_end,
        });
    }
    let len = junction.overlap_end.saturating_sub(junction.overlap_start);
    let local = sample_pos.saturating_sub(junction.overlap_start);
    let progress = normalize_sample_progress(local, len);
    junction.curve.eval_pair(progress)
}

fn validate_progress(progress: f64) -> Result<(), FadeError> {
    if !progress.is_finite() || progress < 0.0 || progress > 1.0 {
        return Err(FadeError::InvalidProgress { progress });
    }
    Ok(())
}

fn normalize_sample_progress(local: u64, len: u64) -> f64 {
    if len <= 1 {
        return 0.5;
    }
    (local as f64 / (len - 1) as f64).clamp(0.0, 1.0)
}

fn apply_tension(progress: f64, tension: f64) -> f64 {
    let u = progress.clamp(0.0, 1.0);
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    let exponent = 2.0_f64.powf(-tension);
    u.powf(exponent).clamp(0.0, 1.0)
}

fn eval_logarithmic(u: f64, tension: f64) -> f64 {
    let k = 9.0 + tension * 6.0;
    let denom = (1.0 + k).ln();
    if denom <= 0.0 {
        return u;
    }
    ((1.0 + k * u).ln() / denom).clamp(0.0, 1.0)
}

fn eval_exponential(u: f64, tension: f64) -> f64 {
    let alpha = 3.0 + tension * 2.0;
    let denom = alpha.exp() - 1.0;
    if denom <= 0.0 {
        return u;
    }
    (((alpha * u).exp() - 1.0) / denom).clamp(0.0, 1.0)
}

fn eval_scurve(u: f64) -> f64 {
    let t = u.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)).clamp(0.0, 1.0)
}

fn eval_curve_pair_unchecked(shape: FadeCurveShape, tension: f64, progress: f64) -> (f64, f64) {
    let u = progress.clamp(0.0, 1.0);
    if u <= 0.0 {
        return (1.0, 0.0);
    }
    if u >= 1.0 {
        return (0.0, 1.0);
    }
    match shape {
        FadeCurveShape::Linear => {
            let w = apply_tension(u, tension);
            (1.0 - w, w)
        }
        FadeCurveShape::EqualPower => {
            let w = apply_tension(u, tension);
            let angle = w * FRAC_PI_2;
            (angle.cos().clamp(0.0, 1.0), angle.sin().clamp(0.0, 1.0))
        }
        FadeCurveShape::Logarithmic => {
            let in_gain = eval_logarithmic(u, tension);
            let out_gain = eval_logarithmic(1.0 - u, tension);
            (out_gain, in_gain)
        }
        FadeCurveShape::Exponential => {
            let in_gain = eval_exponential(u, tension);
            let out_gain = eval_exponential(1.0 - u, tension);
            (out_gain, in_gain)
        }
        FadeCurveShape::SCurve => {
            let w = apply_tension(u, tension);
            let in_gain = eval_scurve(w);
            let out_gain = eval_scurve(1.0 - w);
            (out_gain, in_gain)
        }
    }
}

#[cfg(test)]
mod tests;
