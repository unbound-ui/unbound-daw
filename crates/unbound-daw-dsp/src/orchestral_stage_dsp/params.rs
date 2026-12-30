use thiserror::Error;

pub const MAX_ORCHESTRAL_SECTIONS: usize = 32;
pub const SPEED_OF_SOUND_MPS: f32 = 343.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const STAGE_MIN_X_METERS: f32 = -10.0;
pub const STAGE_MAX_X_METERS: f32 = 10.0;
pub const STAGE_MIN_Y_METERS: f32 = 0.0;
pub const STAGE_MAX_Y_METERS: f32 = 14.0;
pub const ORCHESTRAL_DENORMAL_THRESHOLD: f32 = 1e-24;
pub const OUTPUT_BOUND_LIMIT: f32 = 4.0;
pub const INPUT_BOUND_LIMIT: f32 = 1024.0;
pub const SILENCE_FLOOR_DB: f32 = -120.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum StageDspError {
    #[error("采样率超出有效范围：{0} Hz")]
    InvalidSampleRate(f32),
    #[error("声部数量无效：请求 {requested}，允许范围 1..={max}")]
    InvalidSectionCount { requested: usize, max: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressionControlFrame {
    pub cc1_dynamics: f32,
    pub cc11_expression: f32,
    pub cc7_volume: f32,
    pub vibrato_depth: f32,
    pub vibrato_rate_hz: f32,
}

impl Default for ExpressionControlFrame {
    fn default() -> Self {
        Self {
            cc1_dynamics: 0.75,
            cc11_expression: 1.0,
            cc7_volume: 1.0,
            vibrato_depth: 0.0,
            vibrato_rate_hz: 5.2,
        }
    }
}

impl ExpressionControlFrame {
    pub fn sanitized(self) -> Self {
        Self {
            cc1_dynamics: finite_or(self.cc1_dynamics, 0.75).clamp(0.0, 1.0),
            cc11_expression: finite_or(self.cc11_expression, 1.0).clamp(0.0, 1.0),
            cc7_volume: finite_or(self.cc7_volume, 1.0).clamp(0.0, 1.0),
            vibrato_depth: finite_or(self.vibrato_depth, 0.0).clamp(0.0, 1.0),
            vibrato_rate_hz: finite_or(self.vibrato_rate_hz, 5.2).clamp(3.5, 7.5),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicMixLevels {
    pub close_gain: f32,
    pub decca_tree_gain: f32,
    pub outrigger_gain: f32,
    pub ambient_gain: f32,
    pub hall_decay_seconds: f32,
    pub stereo_width: f32,
}

impl Default for MicMixLevels {
    fn default() -> Self {
        Self {
            close_gain: 0.35,
            decca_tree_gain: 0.85,
            outrigger_gain: 0.45,
            ambient_gain: 0.40,
            hall_decay_seconds: 1.8,
            stereo_width: 1.0,
        }
    }
}

impl MicMixLevels {
    pub fn sanitized(self) -> Self {
        Self {
            close_gain: finite_or(self.close_gain, 0.35).clamp(0.0, 2.0),
            decca_tree_gain: finite_or(self.decca_tree_gain, 0.85).clamp(0.0, 2.0),
            outrigger_gain: finite_or(self.outrigger_gain, 0.45).clamp(0.0, 2.0),
            ambient_gain: finite_or(self.ambient_gain, 0.40).clamp(0.0, 2.0),
            hall_decay_seconds: finite_or(self.hall_decay_seconds, 1.8).clamp(0.4, 6.0),
            stereo_width: finite_or(self.stereo_width, 1.0).clamp(0.0, 2.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StagePolarPosition {
    pub radius_meters: f32,
    pub azimuth_degrees: f32,
}

impl StagePolarPosition {
    pub fn new(radius_meters: f32, azimuth_degrees: f32) -> Self {
        Self {
            radius_meters: finite_or(radius_meters, 4.0).clamp(0.0, 17.5),
            azimuth_degrees: finite_or(azimuth_degrees, 0.0).clamp(-90.0, 90.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionStagePlacement {
    pub stage_x_meters: f32,
    pub stage_y_meters: f32,
    pub solo_or_mute_gain: f32,
}

impl Default for SectionStagePlacement {
    fn default() -> Self {
        Self {
            stage_x_meters: 0.0,
            stage_y_meters: 4.0,
            solo_or_mute_gain: 1.0,
        }
    }
}

impl SectionStagePlacement {
    pub fn sanitized(self) -> Self {
        Self {
            stage_x_meters: finite_or(self.stage_x_meters, 0.0)
                .clamp(STAGE_MIN_X_METERS, STAGE_MAX_X_METERS),
            stage_y_meters: finite_or(self.stage_y_meters, 4.0)
                .clamp(STAGE_MIN_Y_METERS, STAGE_MAX_Y_METERS),
            solo_or_mute_gain: finite_or(self.solo_or_mute_gain, 1.0).clamp(0.0, 2.0),
        }
    }

    pub fn from_polar(radius_meters: f32, azimuth_degrees: f32, solo_or_mute_gain: f32) -> Self {
        let polar = StagePolarPosition::new(radius_meters, azimuth_degrees);
        let radians = polar.azimuth_degrees.to_radians();
        let x = polar.radius_meters * radians.sin();
        let y = polar.radius_meters * radians.cos();
        Self {
            stage_x_meters: x,
            stage_y_meters: y,
            solo_or_mute_gain,
        }
        .sanitized()
    }

    pub fn to_polar(self) -> StagePolarPosition {
        let clean = self.sanitized();
        let radius_meters = clean.stage_x_meters.hypot(clean.stage_y_meters);
        let azimuth_degrees = if radius_meters <= 1e-6 {
            0.0
        } else {
            clean
                .stage_x_meters
                .atan2(clean.stage_y_meters)
                .to_degrees()
        };
        StagePolarPosition {
            radius_meters,
            azimuth_degrees,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageAcousticTelemetry {
    pub decca_center_delay_ms: f32,
    pub early_reflection_ms: f32,
    pub close_peak_db: f32,
    pub decca_peak_db: f32,
    pub outrigger_peak_db: f32,
    pub ambient_peak_db: f32,
}

impl Default for StageAcousticTelemetry {
    fn default() -> Self {
        Self {
            decca_center_delay_ms: 0.0,
            early_reflection_ms: 0.0,
            close_peak_db: SILENCE_FLOOR_DB,
            decca_peak_db: SILENCE_FLOOR_DB,
            outrigger_peak_db: SILENCE_FLOOR_DB,
            ambient_peak_db: SILENCE_FLOOR_DB,
        }
    }
}

#[inline]
pub fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[inline]
pub fn flush_denormal_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < ORCHESTRAL_DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_input_sample(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < ORCHESTRAL_DENORMAL_THRESHOLD {
        0.0
    } else {
        value.clamp(-INPUT_BOUND_LIMIT, INPUT_BOUND_LIMIT)
    }
}

#[inline]
pub fn sanitize_output_sample(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < ORCHESTRAL_DENORMAL_THRESHOLD {
        0.0
    } else {
        value.clamp(-OUTPUT_BOUND_LIMIT, OUTPUT_BOUND_LIMIT)
    }
}

#[inline]
pub fn linear_peak_to_db(peak: f32) -> f32 {
    if !peak.is_finite() || peak <= 1e-6 {
        SILENCE_FLOOR_DB
    } else {
        (20.0 * peak.log10()).max(SILENCE_FLOOR_DB)
    }
}
