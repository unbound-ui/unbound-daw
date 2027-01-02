use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::f64::consts::PI;
use std::fmt;

const DEFAULT_LUT_RESOLUTION: usize = 512;
const MIN_LUT_RESOLUTION: usize = 2;
const MAX_LUT_RESOLUTION: usize = 65_536;
const DEFAULT_CURVATURE: f64 = 9.0;
const MIN_CURVATURE: f64 = 1.0e-3;
const MAX_CURVATURE: f64 = 100.0;
const DEFAULT_POWER_TOLERANCE: f64 = 1.0e-4;
const MIN_GAIN_DB: f64 = -120.0;
const MAX_GAIN_DB: f64 = 24.0;
const SILENCE_FLOOR_DB: f64 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FadeCurveKind {
    Linear,
    EqualPower,
    Logarithmic,
    Exponential,
    SCurve,
}

impl FadeCurveKind {
    pub fn all_kinds() -> [Self; 5] {
        [
            Self::Linear,
            Self::EqualPower,
            Self::Logarithmic,
            Self::Exponential,
            Self::SCurve,
        ]
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Linear => "线性淡变",
            Self::EqualPower => "等功率正弦余弦淡变",
            Self::Logarithmic => "对数淡变",
            Self::Exponential => "指数淡变",
            Self::SCurve => "S 曲线淡变",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum GainFadeLutError {
    InvalidResolution {
        resolution: usize,
        min_allowed: usize,
        max_allowed: usize,
    },
    InvalidCurvature {
        curvature: f64,
        min_allowed: f64,
        max_allowed: f64,
    },
    NonFiniteNormalizedPosition {
        position: f64,
    },
    InvalidClipDuration {
        duration_samples: u64,
    },
    InvalidGainDb {
        gain_db: f64,
        min_allowed: f64,
        max_allowed: f64,
    },
    InvalidAutomationPoint {
        sample_offset: u64,
        clip_duration_samples: u64,
    },
    NonMonotonicAutomation {
        previous_offset: u64,
        current_offset: u64,
    },
    InvalidProbeCount {
        probe_count: usize,
    },
    InvalidTolerance {
        tolerance: f64,
    },
    SampleIndexOutOfRange {
        sample_index: u64,
        clip_duration_samples: u64,
    },
    PowerConservationExceeded {
        max_error: f64,
        tolerance: f64,
        worst_position: f64,
    },
    BoundaryClickRisk {
        boundary_name: &'static str,
        actual_gain: f64,
        target_gain: f64,
    },
}

impl fmt::Display for GainFadeLutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidResolution {
                resolution,
                min_allowed,
                max_allowed,
            } => write!(
                f,
                "查找表分辨率 {} 超出允许范围 [{}..={}]",
                resolution, min_allowed, max_allowed
            ),
            Self::InvalidCurvature {
                curvature,
                min_allowed,
                max_allowed,
            } => write!(
                f,
                "曲线曲率参数 {} 非法，必须为有限值且位于 [{}..={}]",
                curvature, min_allowed, max_allowed
            ),
            Self::NonFiniteNormalizedPosition { position } => {
                write!(f, "归一化时间位置 {} 不是有效有限浮点数", position)
            }
            Self::InvalidClipDuration { duration_samples } => {
                write!(
                    f,
                    "音频片段时长 {} 采样帧非法，必须大于 0",
                    duration_samples
                )
            }
            Self::InvalidGainDb {
                gain_db,
                min_allowed,
                max_allowed,
            } => write!(
                f,
                "片段增益 {} dB 超出合法范围 [{}..={}] dB",
                gain_db, min_allowed, max_allowed
            ),
            Self::InvalidAutomationPoint {
                sample_offset,
                clip_duration_samples,
            } => write!(
                f,
                "增益包络控制点位置 {} 超出片段总长度 {} 采样帧",
                sample_offset, clip_duration_samples
            ),
            Self::NonMonotonicAutomation {
                previous_offset,
                current_offset,
            } => write!(
                f,
                "增益包络控制点时间轴非严格递增：前序位置 {}，当前位置 {}",
                previous_offset, current_offset
            ),
            Self::InvalidProbeCount { probe_count } => {
                write!(
                    f,
                    "交叉淡变审计采样点数 {} 非法，至少需要 2 个采样点",
                    probe_count
                )
            }
            Self::InvalidTolerance { tolerance } => {
                write!(f, "功率守恒容差 {} 非法，必须为有限正数", tolerance)
            }
            Self::SampleIndexOutOfRange {
                sample_index,
                clip_duration_samples,
            } => write!(
                f,
                "采样索引 {} 超出片段有效范围 [0..{})",
                sample_index, clip_duration_samples
            ),
            Self::PowerConservationExceeded {
                max_error,
                tolerance,
                worst_position,
            } => write!(
                f,
                "交叉淡变互补功率守恒误差 {:.8} 超过阈值 {:.8}（最差位置 t={:.6}）",
                max_error, tolerance, worst_position
            ),
            Self::BoundaryClickRisk {
                boundary_name,
                actual_gain,
                target_gain,
            } => write!(
                f,
                "零爆音边界校验失败（{}）：实际增益 {:.8}，目标增益 {:.8}",
                boundary_name, actual_gain, target_gain
            ),
        }
    }
}

impl Error for GainFadeLutError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FadeLutKey {
    pub curve_kind: FadeCurveKind,
    pub resolution: usize,
    pub curvature_millis: u32,
}

impl FadeLutKey {
    pub fn from_params(
        curve_kind: FadeCurveKind,
        resolution: usize,
        curvature: f64,
    ) -> Result<Self, GainFadeLutError> {
        validate_lut_params(resolution, curvature)?;
        let normalized_curvature = match curve_kind {
            FadeCurveKind::Logarithmic | FadeCurveKind::Exponential => curvature,
            FadeCurveKind::Linear | FadeCurveKind::EqualPower | FadeCurveKind::SCurve => {
                DEFAULT_CURVATURE
            }
        };
        let curvature_millis = (normalized_curvature * 1000.0).round() as u32;
        Ok(Self {
            curve_kind,
            resolution,
            curvature_millis,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FadeCurveLut {
    curve_kind: FadeCurveKind,
    resolution: usize,
    curvature: f64,
    samples: Vec<f64>,
}

impl FadeCurveLut {
    pub fn build_default(curve_kind: FadeCurveKind) -> Result<Self, GainFadeLutError> {
        Self::build(curve_kind, DEFAULT_LUT_RESOLUTION, DEFAULT_CURVATURE)
    }

    pub fn build(
        curve_kind: FadeCurveKind,
        resolution: usize,
        curvature: f64,
    ) -> Result<Self, GainFadeLutError> {
        validate_lut_params(resolution, curvature)?;
        let segments = (resolution - 1) as f64;
        let mut samples = Vec::with_capacity(resolution);
        for index in 0..resolution {
            let gain = if index == 0 {
                0.0
            } else if index + 1 == resolution {
                1.0
            } else {
                let t = (index as f64) / segments;
                evaluate_analytic_curve(curve_kind, t, curvature).clamp(0.0, 1.0)
            };
            samples.push(gain);
        }
        Ok(Self {
            curve_kind,
            resolution,
            curvature,
            samples,
        })
    }

    pub fn curve_kind(&self) -> FadeCurveKind {
        self.curve_kind
    }

    pub fn resolution(&self) -> usize {
        self.resolution
    }

    pub fn curvature(&self) -> f64 {
        self.curvature
    }

    pub fn samples(&self) -> &[f64] {
        &self.samples
    }

    pub fn evaluate_fade_in(&self, normalized_t: f64) -> Result<f64, GainFadeLutError> {
        if !normalized_t.is_finite() {
            return Err(GainFadeLutError::NonFiniteNormalizedPosition {
                position: normalized_t,
            });
        }
        if normalized_t <= 0.0 {
            return Ok(0.0);
        }
        if normalized_t >= 1.0 {
            return Ok(1.0);
        }
        let max_index = self.samples.len() - 1;
        let scaled = normalized_t * (max_index as f64);
        let lower_index = (scaled.floor() as usize).min(max_index - 1);
        let upper_index = lower_index + 1;
        let fraction = scaled - (lower_index as f64);
        let lower_value = self.samples[lower_index];
        let upper_value = self.samples[upper_index];
        Ok((lower_value + fraction * (upper_value - lower_value)).clamp(0.0, 1.0))
    }

    pub fn evaluate_fade_out(&self, normalized_t: f64) -> Result<f64, GainFadeLutError> {
        if !normalized_t.is_finite() {
            return Err(GainFadeLutError::NonFiniteNormalizedPosition {
                position: normalized_t,
            });
        }
        if normalized_t <= 0.0 {
            return Ok(1.0);
        }
        if normalized_t >= 1.0 {
            return Ok(0.0);
        }
        self.evaluate_fade_in(1.0 - normalized_t)
    }

    pub fn verify_zero_click_endpoints(&self) -> Result<(), GainFadeLutError> {
        let fade_in_start = self.evaluate_fade_in(0.0)?;
        if fade_in_start != 0.0 {
            return Err(GainFadeLutError::BoundaryClickRisk {
                boundary_name: "淡入起点",
                actual_gain: fade_in_start,
                target_gain: 0.0,
            });
        }
        let fade_in_end = self.evaluate_fade_in(1.0)?;
        if fade_in_end != 1.0 {
            return Err(GainFadeLutError::BoundaryClickRisk {
                boundary_name: "淡入终点",
                actual_gain: fade_in_end,
                target_gain: 1.0,
            });
        }
        let fade_out_start = self.evaluate_fade_out(0.0)?;
        if fade_out_start != 1.0 {
            return Err(GainFadeLutError::BoundaryClickRisk {
                boundary_name: "淡出起点",
                actual_gain: fade_out_start,
                target_gain: 1.0,
            });
        }
        let fade_out_end = self.evaluate_fade_out(1.0)?;
        if fade_out_end != 0.0 {
            return Err(GainFadeLutError::BoundaryClickRisk {
                boundary_name: "淡出终点",
                actual_gain: fade_out_end,
                target_gain: 0.0,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadePowerAudit {
    pub fade_out_curve: FadeCurveKind,
    pub fade_in_curve: FadeCurveKind,
    pub probe_count: usize,
    pub tolerance: f64,
    pub max_power_error: f64,
    pub rms_power_error: f64,
    pub worst_position: f64,
    pub max_amplitude_sum_error: f64,
    pub passed: bool,
    pub diagnostic_summary: String,
}

pub fn audit_crossfade_power_conservation(
    fade_out_lut: &FadeCurveLut,
    fade_in_lut: &FadeCurveLut,
    probe_count: usize,
    tolerance: f64,
) -> Result<CrossfadePowerAudit, GainFadeLutError> {
    if probe_count < 2 {
        return Err(GainFadeLutError::InvalidProbeCount { probe_count });
    }
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(GainFadeLutError::InvalidTolerance { tolerance });
    }

    let mut max_power_error = 0.0_f64;
    let mut sum_squared_power_error = 0.0_f64;
    let mut worst_position = 0.0_f64;
    let mut max_amplitude_sum_error = 0.0_f64;
    let denom = (probe_count - 1) as f64;

    for idx in 0..probe_count {
        let t = (idx as f64) / denom;
        let g_out = fade_out_lut.evaluate_fade_out(t)?;
        let g_in = fade_in_lut.evaluate_fade_in(t)?;
        let power = g_out * g_out + g_in * g_in;
        let power_error = (power - 1.0).abs();
        sum_squared_power_error += power_error * power_error;
        if power_error > max_power_error {
            max_power_error = power_error;
            worst_position = t;
        }
        let amp_error = ((g_out + g_in) - 1.0).abs();
        if amp_error > max_amplitude_sum_error {
            max_amplitude_sum_error = amp_error;
        }
    }

    let rms_power_error = (sum_squared_power_error / (probe_count as f64)).sqrt();
    let passed = max_power_error <= tolerance;
    let diagnostic_summary = if passed {
        format!(
            "交叉淡变互补功率守恒通过（淡出：{}，淡入：{}，最大功率误差 {:.8} <= {:.8}）",
            fade_out_lut.curve_kind().display_name(),
            fade_in_lut.curve_kind().display_name(),
            max_power_error,
            tolerance
        )
    } else {
        format!(
            "交叉淡变互补功率守恒未通过（淡出：{}，淡入：{}，最大功率误差 {:.8} > {:.8}，最差位置 t={:.6}）",
            fade_out_lut.curve_kind().display_name(),
            fade_in_lut.curve_kind().display_name(),
            max_power_error,
            tolerance,
            worst_position
        )
    };

    Ok(CrossfadePowerAudit {
        fade_out_curve: fade_out_lut.curve_kind(),
        fade_in_curve: fade_in_lut.curve_kind(),
        probe_count,
        tolerance,
        max_power_error,
        rms_power_error,
        worst_position,
        max_amplitude_sum_error,
        passed,
        diagnostic_summary,
    })
}

pub fn enforce_crossfade_power_conservation(
    fade_out_lut: &FadeCurveLut,
    fade_in_lut: &FadeCurveLut,
    probe_count: usize,
) -> Result<CrossfadePowerAudit, GainFadeLutError> {
    let audit = audit_crossfade_power_conservation(
        fade_out_lut,
        fade_in_lut,
        probe_count,
        DEFAULT_POWER_TOLERANCE,
    )?;
    if !audit.passed {
        return Err(GainFadeLutError::PowerConservationExceeded {
            max_error: audit.max_power_error,
            tolerance: audit.tolerance,
            worst_position: audit.worst_position,
        });
    }
    Ok(audit)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainAutomationPoint {
    pub sample_offset: u64,
    pub gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioClipGainEnvelopeSpec {
    pub clip_duration_samples: u64,
    pub clip_gain_db: f64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_in_curve: FadeCurveKind,
    pub fade_out_curve: FadeCurveKind,
    pub automation_points: Vec<GainAutomationPoint>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResolvedClipFadeWindow {
    pub clip_duration_samples: u64,
    pub requested_fade_in_samples: u64,
    pub requested_fade_out_samples: u64,
    pub effective_fade_in_samples: u64,
    pub effective_fade_out_samples: u64,
    pub fade_out_start_sample: u64,
    pub was_clamped: bool,
    pub compression_ratio: f64,
}

impl AudioClipGainEnvelopeSpec {
    pub fn validate(&self) -> Result<(), GainFadeLutError> {
        if self.clip_duration_samples == 0 {
            return Err(GainFadeLutError::InvalidClipDuration {
                duration_samples: self.clip_duration_samples,
            });
        }
        validate_gain_db(self.clip_gain_db)?;
        let mut previous: Option<u64> = None;
        for point in &self.automation_points {
            if point.sample_offset >= self.clip_duration_samples {
                return Err(GainFadeLutError::InvalidAutomationPoint {
                    sample_offset: point.sample_offset,
                    clip_duration_samples: self.clip_duration_samples,
                });
            }
            validate_gain_db(point.gain_db)?;
            if let Some(prev_offset) = previous {
                if point.sample_offset <= prev_offset {
                    return Err(GainFadeLutError::NonMonotonicAutomation {
                        previous_offset: prev_offset,
                        current_offset: point.sample_offset,
                    });
                }
            }
            previous = Some(point.sample_offset);
        }
        Ok(())
    }

    pub fn resolve_fade_window(&self) -> Result<ResolvedClipFadeWindow, GainFadeLutError> {
        self.validate()?;
        let clip_len = self.clip_duration_samples;
        let req_in = self.fade_in_samples;
        let req_out = self.fade_out_samples;
        let total_requested = req_in.saturating_add(req_out);

        let (eff_in, eff_out, was_clamped, compression_ratio) = if total_requested <= clip_len {
            (req_in, req_out, false, 1.0)
        } else if req_in == 0 {
            let ratio = (clip_len as f64) / (req_out as f64);
            (0, clip_len, true, ratio)
        } else if req_out == 0 {
            let ratio = (clip_len as f64) / (req_in as f64);
            (clip_len, 0, true, ratio)
        } else {
            let total_f64 = (req_in as f64) + (req_out as f64);
            let ratio = (clip_len as f64) / total_f64;
            let raw_in = ((req_in as f64) * ratio).floor() as u64;
            let eff_in = if clip_len >= 2 {
                raw_in.clamp(1, clip_len - 1)
            } else {
                raw_in.min(clip_len)
            };
            let eff_out = clip_len - eff_in;
            (eff_in, eff_out, true, ratio)
        };

        Ok(ResolvedClipFadeWindow {
            clip_duration_samples: clip_len,
            requested_fade_in_samples: req_in,
            requested_fade_out_samples: req_out,
            effective_fade_in_samples: eff_in,
            effective_fade_out_samples: eff_out,
            fade_out_start_sample: clip_len - eff_out,
            was_clamped,
            compression_ratio,
        })
    }

    pub fn evaluate_gain_at(
        &self,
        sample_index: u64,
        registry: &FadeLutRegistry,
        resolution: usize,
        curvature: f64,
    ) -> Result<f64, GainFadeLutError> {
        let window = self.resolve_fade_window()?;
        if sample_index >= window.clip_duration_samples {
            return Err(GainFadeLutError::SampleIndexOutOfRange {
                sample_index,
                clip_duration_samples: window.clip_duration_samples,
            });
        }

        let fade_in_factor = if window.effective_fade_in_samples == 0 {
            1.0
        } else if sample_index < window.effective_fade_in_samples {
            if window.effective_fade_in_samples == 1 {
                0.0
            } else {
                let t = (sample_index as f64) / ((window.effective_fade_in_samples - 1) as f64);
                let lut = registry.resolve_or_build(self.fade_in_curve, resolution, curvature)?;
                lut.evaluate_fade_in(t)?
            }
        } else {
            1.0
        };

        let fade_out_factor = if window.effective_fade_out_samples == 0 {
            1.0
        } else if sample_index >= window.fade_out_start_sample {
            if window.effective_fade_out_samples == 1 {
                0.0
            } else {
                let offset = sample_index - window.fade_out_start_sample;
                let t = (offset as f64) / ((window.effective_fade_out_samples - 1) as f64);
                let lut = registry.resolve_or_build(self.fade_out_curve, resolution, curvature)?;
                lut.evaluate_fade_out(t)?
            }
        } else {
            1.0
        };

        let base_linear = db_to_linear(self.clip_gain_db);
        let auto_linear = evaluate_automation_linear(&self.automation_points, sample_index);
        Ok(base_linear * auto_linear * fade_in_factor * fade_out_factor)
    }

    pub fn verify_clip_zero_click_boundaries(
        &self,
        registry: &FadeLutRegistry,
        resolution: usize,
        curvature: f64,
    ) -> Result<(), GainFadeLutError> {
        let window = self.resolve_fade_window()?;
        if window.effective_fade_in_samples > 0 {
            let start_gain = self.evaluate_gain_at(0, registry, resolution, curvature)?;
            if start_gain != 0.0 {
                return Err(GainFadeLutError::BoundaryClickRisk {
                    boundary_name: "片段淡入首帧",
                    actual_gain: start_gain,
                    target_gain: 0.0,
                });
            }
        }
        if window.effective_fade_out_samples > 0 {
            let last_index = window.clip_duration_samples - 1;
            let end_gain = self.evaluate_gain_at(last_index, registry, resolution, curvature)?;
            if end_gain != 0.0 {
                return Err(GainFadeLutError::BoundaryClickRisk {
                    boundary_name: "片段淡出末帧",
                    actual_gain: end_gain,
                    target_gain: 0.0,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default)]
pub struct FadeLutRegistry {
    entries: BTreeMap<FadeLutKey, FadeCurveLut>,
}

impl FadeLutRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn prewarm_standard_curves(
        &mut self,
        resolution: usize,
        curvature: f64,
    ) -> Result<usize, GainFadeLutError> {
        for kind in FadeCurveKind::all_kinds() {
            let key = FadeLutKey::from_params(kind, resolution, curvature)?;
            let lut = FadeCurveLut::build(kind, resolution, curvature)?;
            lut.verify_zero_click_endpoints()?;
            self.entries.insert(key, lut);
        }
        Ok(self.entries.len())
    }

    pub fn get(&self, key: &FadeLutKey) -> Option<&FadeCurveLut> {
        self.entries.get(key)
    }

    pub fn cached_curve_kinds(&self) -> BTreeSet<FadeCurveKind> {
        self.entries.keys().map(|key| key.curve_kind).collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn resolve_or_build(
        &self,
        curve_kind: FadeCurveKind,
        resolution: usize,
        curvature: f64,
    ) -> Result<FadeCurveLut, GainFadeLutError> {
        let key = FadeLutKey::from_params(curve_kind, resolution, curvature)?;
        match self.entries.get(&key) {
            Some(existing) => Ok(existing.clone()),
            None => FadeCurveLut::build(curve_kind, resolution, curvature),
        }
    }
}

pub fn db_to_linear(gain_db: f64) -> f64 {
    if !gain_db.is_finite() || gain_db <= SILENCE_FLOOR_DB {
        return 0.0;
    }
    10.0_f64.powf(gain_db / 20.0)
}

fn validate_lut_params(resolution: usize, curvature: f64) -> Result<(), GainFadeLutError> {
    if !(MIN_LUT_RESOLUTION..=MAX_LUT_RESOLUTION).contains(&resolution) {
        return Err(GainFadeLutError::InvalidResolution {
            resolution,
            min_allowed: MIN_LUT_RESOLUTION,
            max_allowed: MAX_LUT_RESOLUTION,
        });
    }
    if !curvature.is_finite() || !(MIN_CURVATURE..=MAX_CURVATURE).contains(&curvature) {
        return Err(GainFadeLutError::InvalidCurvature {
            curvature,
            min_allowed: MIN_CURVATURE,
            max_allowed: MAX_CURVATURE,
        });
    }
    Ok(())
}

fn validate_gain_db(gain_db: f64) -> Result<(), GainFadeLutError> {
    if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(GainFadeLutError::InvalidGainDb {
            gain_db,
            min_allowed: MIN_GAIN_DB,
            max_allowed: MAX_GAIN_DB,
        });
    }
    Ok(())
}

fn evaluate_analytic_curve(curve_kind: FadeCurveKind, t: f64, curvature: f64) -> f64 {
    match curve_kind {
        FadeCurveKind::Linear => t,
        FadeCurveKind::EqualPower => (FRAC_PI_2 * t).sin(),
        FadeCurveKind::Logarithmic => (1.0 + curvature * t).ln() / (1.0 + curvature).ln(),
        FadeCurveKind::Exponential => ((curvature * t).exp() - 1.0) / (curvature.exp() - 1.0),
        FadeCurveKind::SCurve => 0.5 * (1.0 - (PI * t).cos()),
    }
}

fn evaluate_automation_linear(points: &[GainAutomationPoint], sample_index: u64) -> f64 {
    if points.is_empty() {
        return 1.0;
    }
    if sample_index <= points[0].sample_offset {
        return db_to_linear(points[0].gain_db);
    }
    let last_idx = points.len() - 1;
    if sample_index >= points[last_idx].sample_offset {
        return db_to_linear(points[last_idx].gain_db);
    }
    let mut left_index = 0usize;
    for idx in 0..last_idx {
        if points[idx].sample_offset <= sample_index
            && sample_index <= points[idx + 1].sample_offset
        {
            left_index = idx;
            break;
        }
    }
    let left = points[left_index];
    let right = points[left_index + 1];
    let span = (right.sample_offset - left.sample_offset) as f64;
    let ratio = ((sample_index - left.sample_offset) as f64) / span;
    let interp_db = left.gain_db + ratio * (right.gain_db - left.gain_db);
    db_to_linear(interp_db)
}

#[cfg(test)]
mod tests;
