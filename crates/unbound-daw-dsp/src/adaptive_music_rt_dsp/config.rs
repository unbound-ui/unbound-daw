use crate::adaptive_music_rt_dsp::error::AdaptiveDspError;
use crate::smoother::flush_denormal;

pub const ADAPTIVE_MAX_SEGMENTS: usize = 32;
pub const ADAPTIVE_MAX_VERTICAL_LAYERS: usize = 16;
pub const ADAPTIVE_MAX_ACTIVE_STINGERS: usize = 8;
pub const ADAPTIVE_MAX_STINGER_SLOTS: usize = 16;
pub const ADAPTIVE_MAX_RTPC_SLOTS: usize = 32;
pub const ADAPTIVE_MAX_PENDING_COMMANDS: usize = 256;
pub const ADAPTIVE_MAX_RTPC_CURVE_POINTS: usize = 16;
pub const ADAPTIVE_NO_SEGMENT_ID: u32 = u32::MAX;

pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const DEFAULT_LAYER_SMOOTH_MS: f64 = 20.0;
pub const DEFAULT_DUCK_SMOOTH_MS: f64 = 25.0;
pub const DEFAULT_STINGER_DUCK_DB: f32 = -6.0;
pub const MIN_STINGER_DUCK_DB: f32 = -24.0;
pub const MAX_STINGER_DUCK_DB: f32 = 0.0;
pub const SUBNORMAL_FLUSH_F32: f32 = 1e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurveKind {
    EqualPowerCosSin,
    Linear,
    Logarithmic,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtpcCurveInterpolation {
    Linear,
    SCurve,
    Logarithmic,
    Exponential,
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtpcCurvePoint {
    pub x_norm: f32,
    pub y_gain: f32,
    pub interp: RtpcCurveInterpolation,
}

impl RtpcCurvePoint {
    pub const ZERO: Self = Self {
        x_norm: 0.0,
        y_gain: 1.0,
        interp: RtpcCurveInterpolation::Linear,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayerRtpcMapping {
    pub enabled: bool,
    pub rtpc_slot: usize,
    pub point_count: usize,
    pub points: [RtpcCurvePoint; ADAPTIVE_MAX_RTPC_CURVE_POINTS],
    pub mute_below_threshold: Option<f32>,
}

impl LayerRtpcMapping {
    pub const fn disabled() -> Self {
        Self {
            enabled: false,
            rtpc_slot: 0,
            point_count: 0,
            points: [RtpcCurvePoint::ZERO; ADAPTIVE_MAX_RTPC_CURVE_POINTS],
            mute_below_threshold: None,
        }
    }

    pub fn from_points(
        rtpc_slot: usize,
        src_points: &[RtpcCurvePoint],
        mute_below_threshold: Option<f32>,
    ) -> Result<Self, AdaptiveDspError> {
        if rtpc_slot >= ADAPTIVE_MAX_RTPC_SLOTS {
            return Err(AdaptiveDspError::RtpcSlotOutOfRange {
                slot: rtpc_slot,
                max: ADAPTIVE_MAX_RTPC_SLOTS,
            });
        }
        if src_points.is_empty() {
            return Err(AdaptiveDspError::InvalidCurvePoints {
                reason: "curve must have at least one point",
            });
        }
        if src_points.len() > ADAPTIVE_MAX_RTPC_CURVE_POINTS {
            return Err(AdaptiveDspError::InvalidCurvePoints {
                reason: "curve exceeds maximum control points",
            });
        }
        if let Some(threshold) = mute_below_threshold
            && !threshold.is_finite()
        {
            return Err(AdaptiveDspError::InvalidParameterValue {
                name: "mute_below_threshold",
                value: threshold,
            });
        }

        let mut points = [RtpcCurvePoint::ZERO; ADAPTIVE_MAX_RTPC_CURVE_POINTS];
        let mut prev_x: Option<f32> = None;
        for (idx, &pt) in src_points.iter().enumerate() {
            if !pt.x_norm.is_finite() || !(0.0..=1.0).contains(&pt.x_norm) {
                return Err(AdaptiveDspError::InvalidCurvePoints {
                    reason: "x_norm must be finite and within [0.0, 1.0]",
                });
            }
            if !pt.y_gain.is_finite() || !(0.0..=2.0).contains(&pt.y_gain) {
                return Err(AdaptiveDspError::InvalidCurvePoints {
                    reason: "y_gain must be finite and within [0.0, 2.0]",
                });
            }
            if let Some(px) = prev_x
                && pt.x_norm <= px
            {
                return Err(AdaptiveDspError::InvalidCurvePoints {
                    reason: "x_norm must be strictly increasing",
                });
            }
            prev_x = Some(pt.x_norm);
            points[idx] = pt;
        }

        Ok(Self {
            enabled: true,
            rtpc_slot,
            point_count: src_points.len(),
            points,
            mute_below_threshold,
        })
    }

    #[inline]
    pub fn evaluate(&self, rtpc_norm: f32) -> f64 {
        if !self.enabled || self.point_count == 0 {
            return 1.0;
        }
        let x = if rtpc_norm.is_finite() {
            rtpc_norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if let Some(threshold) = self.mute_below_threshold
            && x < threshold
        {
            return 0.0;
        }
        if self.point_count == 1 || x <= self.points[0].x_norm {
            return f64::from(self.points[0].y_gain);
        }
        let last_idx = self.point_count - 1;
        if x >= self.points[last_idx].x_norm {
            return f64::from(self.points[last_idx].y_gain);
        }

        let mut seg_idx = 0_usize;
        while seg_idx + 1 < self.point_count {
            if x <= self.points[seg_idx + 1].x_norm {
                break;
            }
            seg_idx += 1;
        }

        let p0 = self.points[seg_idx];
        let p1 = self.points[seg_idx + 1];
        let span = f64::from(p1.x_norm) - f64::from(p0.x_norm);
        if span <= 1e-12 {
            return f64::from(p1.y_gain);
        }
        let t = ((f64::from(x) - f64::from(p0.x_norm)) / span).clamp(0.0, 1.0);
        let y0 = f64::from(p0.y_gain);
        let y1 = f64::from(p1.y_gain);

        let shaped = match p0.interp {
            RtpcCurveInterpolation::Linear => t,
            RtpcCurveInterpolation::SCurve => t * t * (3.0 - 2.0 * t),
            RtpcCurveInterpolation::Logarithmic => (1.0 + 9.0 * t).ln() / 10.0_f64.ln(),
            RtpcCurveInterpolation::Exponential => t * t,
            RtpcCurveInterpolation::Step => 0.0,
        };
        flush_denormal((y0 + (y1 - y0) * shaped).clamp(0.0, 2.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SegmentTimingConfig {
    pub entry_cue_sample: u64,
    pub exit_cue_sample: u64,
    pub loop_enabled: bool,
}

impl Default for SegmentTimingConfig {
    fn default() -> Self {
        Self {
            entry_cue_sample: 0,
            exit_cue_sample: 0,
            loop_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StingerDuckConfig {
    pub duck_db: f32,
    pub allow_retrigger: bool,
}

impl Default for StingerDuckConfig {
    fn default() -> Self {
        Self {
            duck_db: DEFAULT_STINGER_DUCK_DB,
            allow_retrigger: true,
        }
    }
}

#[inline]
pub fn sanitize_sample_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    flush_denormal(value)
}

#[inline]
pub fn sanitize_sample_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < SUBNORMAL_FLUSH_F32 || value.is_subnormal() {
        return 0.0;
    }
    value
}

#[inline]
pub fn db_to_linear_f64(db: f32) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    flush_denormal(10.0_f64.powf(f64::from(db) / 20.0))
}

#[inline]
pub fn linear_to_db_f32(linear: f64) -> f32 {
    if !linear.is_finite() || linear <= 1e-12 {
        return -120.0;
    }
    let db = 20.0 * linear.log10();
    sanitize_sample_f32(db as f32)
}

pub fn validate_sample_rate(sample_rate_hz: f32) -> Result<f32, AdaptiveDspError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(AdaptiveDspError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(sample_rate_hz)
}
