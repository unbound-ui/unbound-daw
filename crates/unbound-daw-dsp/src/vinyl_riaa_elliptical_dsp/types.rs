#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiaaFilterMode {
    Bypass,
    PreEmphasis,
    DeEmphasis,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VinylDspConfig {
    pub sample_rate_hz: f64,
    pub riaa_mode: RiaaFilterMode,
    pub elliptical_hpf_hz: f32,
    pub elliptical_enabled: bool,
    pub velocity_ceiling_norm: f32,
    pub accel_ceiling_norm: f32,
    pub sibilance_deess_db: f32,
}

impl Default for VinylDspConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            riaa_mode: RiaaFilterMode::Bypass,
            elliptical_hpf_hz: 120.0,
            elliptical_enabled: true,
            velocity_ceiling_norm: 0.98,
            accel_ceiling_norm: 0.85,
            sibilance_deess_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VinylDspTelemetry {
    pub peak_velocity_norm: f32,
    pub peak_acceleration_norm: f32,
    pub sub_bass_correlation: f32,
    pub deess_gain_reduction_db: f32,
    pub limiter_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VinylDspError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    BufferLengthMismatch,
}

#[derive(Debug, Clone)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}
