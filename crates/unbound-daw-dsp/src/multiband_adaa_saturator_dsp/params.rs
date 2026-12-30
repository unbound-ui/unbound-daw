use super::{DSP_BAND_COUNT, DSP_HARMONIC_BINS, DSP_SPECTRUM_BINS, DSP_SPLIT_COUNT};

pub const DEFAULT_SPLIT_HZ: [f32; DSP_SPLIT_COUNT] = [160.0, 1200.0, 5600.0];
pub const MIN_SPLIT_HZ: f32 = 40.0;
pub const MAX_SPLIT_HZ: f32 = 18_000.0;
pub const SPLIT_MIN_RATIO: f32 = 1.25;
pub const MIN_DRIVE_DB: f32 = 0.0;
pub const MAX_DRIVE_DB: f32 = 36.0;
pub const MIN_TRIM_DB: f32 = -24.0;
pub const MAX_TRIM_DB: f32 = 24.0;
pub const MIN_ENV_ATTACK_MS: f32 = 0.5;
pub const MAX_ENV_ATTACK_MS: f32 = 250.0;
pub const MIN_ENV_RELEASE_MS: f32 = 5.0;
pub const MAX_ENV_RELEASE_MS: f32 = 1000.0;
pub const AUTO_GAIN_MAX_DB: f64 = 18.0;
pub const METER_FLOOR_DB: f32 = -120.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspTopology {
    Triode,
    Pentode,
    Jfet,
    Transformer,
    Wavefolder,
    Bitcrusher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspCrossoverMode {
    MinimumPhaseLr4,
    LinearPhaseFirLr4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspAdaaOrder {
    Off,
    FirstOrder,
    SecondOrder,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspBandParams {
    pub topology: DspTopology,
    pub adaa_order: DspAdaaOrder,
    pub drive_db: f32,
    pub bias_dc: f32,
    pub dynamics_depth: f32,
    pub env_attack_ms: f32,
    pub env_release_ms: f32,
    pub ms_ratio: f32,
    pub band_mix: f32,
    pub output_trim_db: f32,
    pub solo: bool,
    pub mute: bool,
    pub bypass: bool,
}

impl Default for DspBandParams {
    fn default() -> Self {
        Self {
            topology: DspTopology::Triode,
            adaa_order: DspAdaaOrder::SecondOrder,
            drive_db: 0.0,
            bias_dc: 0.0,
            dynamics_depth: 0.0,
            env_attack_ms: 10.0,
            env_release_ms: 80.0,
            ms_ratio: 0.0,
            band_mix: 1.0,
            output_trim_db: 0.0,
            solo: false,
            mute: false,
            bypass: false,
        }
    }
}

impl DspBandParams {
    pub fn sanitized(self) -> Self {
        Self {
            topology: self.topology,
            adaa_order: self.adaa_order,
            drive_db: clamp_finite(self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB, 0.0),
            bias_dc: clamp_finite(self.bias_dc, -1.0, 1.0, 0.0),
            dynamics_depth: clamp_finite(self.dynamics_depth, -1.0, 1.0, 0.0),
            env_attack_ms: clamp_finite(
                self.env_attack_ms,
                MIN_ENV_ATTACK_MS,
                MAX_ENV_ATTACK_MS,
                10.0,
            ),
            env_release_ms: clamp_finite(
                self.env_release_ms,
                MIN_ENV_RELEASE_MS,
                MAX_ENV_RELEASE_MS,
                80.0,
            ),
            ms_ratio: clamp_finite(self.ms_ratio, -1.0, 1.0, 0.0),
            band_mix: clamp_finite(self.band_mix, 0.0, 1.0, 1.0),
            output_trim_db: clamp_finite(self.output_trim_db, MIN_TRIM_DB, MAX_TRIM_DB, 0.0),
            solo: self.solo,
            mute: self.mute,
            bypass: self.bypass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DspSaturatorParams {
    pub split_hz: [f32; DSP_SPLIT_COUNT],
    pub crossover_mode: DspCrossoverMode,
    pub bands: [DspBandParams; DSP_BAND_COUNT],
    pub auto_level_compensation: bool,
    pub input_trim_db: f32,
    pub output_trim_db: f32,
    pub global_mix: f32,
    pub selected_band: u8,
}

impl Default for DspSaturatorParams {
    fn default() -> Self {
        Self {
            split_hz: DEFAULT_SPLIT_HZ,
            crossover_mode: DspCrossoverMode::MinimumPhaseLr4,
            bands: [DspBandParams::default(); DSP_BAND_COUNT],
            auto_level_compensation: false,
            input_trim_db: 0.0,
            output_trim_db: 0.0,
            global_mix: 1.0,
            selected_band: 0,
        }
    }
}

impl DspSaturatorParams {
    pub fn sanitized(&self, sample_rate: f64) -> Self {
        let nyquist_cap = ((sample_rate * 0.45) as f32).clamp(200.0, MAX_SPLIT_HZ);
        let max_s0 = (nyquist_cap / (SPLIT_MIN_RATIO * SPLIT_MIN_RATIO)).max(MIN_SPLIT_HZ);
        let s0 = clamp_finite(self.split_hz[0], MIN_SPLIT_HZ, max_s0, DEFAULT_SPLIT_HZ[0]);
        let min_s1 = (s0 * SPLIT_MIN_RATIO).min(nyquist_cap / SPLIT_MIN_RATIO);
        let max_s1 = (nyquist_cap / SPLIT_MIN_RATIO).max(min_s1);
        let s1 = clamp_finite(
            self.split_hz[1],
            min_s1,
            max_s1,
            DEFAULT_SPLIT_HZ[1].clamp(min_s1, max_s1),
        );
        let min_s2 = (s1 * SPLIT_MIN_RATIO).min(nyquist_cap);
        let s2 = clamp_finite(
            self.split_hz[2],
            min_s2,
            nyquist_cap,
            DEFAULT_SPLIT_HZ[2].clamp(min_s2, nyquist_cap),
        );
        let mut bands = [DspBandParams::default(); DSP_BAND_COUNT];
        let mut idx = 0;
        while idx < DSP_BAND_COUNT {
            bands[idx] = self.bands[idx].sanitized();
            idx += 1;
        }
        Self {
            split_hz: [s0, s1, s2],
            crossover_mode: self.crossover_mode,
            bands,
            auto_level_compensation: self.auto_level_compensation,
            input_trim_db: clamp_finite(self.input_trim_db, MIN_TRIM_DB, MAX_TRIM_DB, 0.0),
            output_trim_db: clamp_finite(self.output_trim_db, MIN_TRIM_DB, MAX_TRIM_DB, 0.0),
            global_mix: clamp_finite(self.global_mix, 0.0, 1.0, 1.0),
            selected_band: self.selected_band.min((DSP_BAND_COUNT - 1) as u8),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SaturatorMeterSnapshot {
    pub band_in_db: [f32; DSP_BAND_COUNT],
    pub band_out_db: [f32; DSP_BAND_COUNT],
    pub band_env_mod: [f32; DSP_BAND_COUNT],
    pub band_auto_gain_db: [f32; DSP_BAND_COUNT],
    pub pre_spectrum_db: [f32; DSP_SPECTRUM_BINS],
    pub post_spectrum_db: [f32; DSP_SPECTRUM_BINS],
    pub harmonic_thd_db: [f32; DSP_HARMONIC_BINS],
    pub total_thd_pct: f32,
    pub active_point_in: f32,
    pub active_point_out: f32,
    pub global_auto_gain_db: f32,
}

impl Default for SaturatorMeterSnapshot {
    fn default() -> Self {
        Self {
            band_in_db: [METER_FLOOR_DB; DSP_BAND_COUNT],
            band_out_db: [METER_FLOOR_DB; DSP_BAND_COUNT],
            band_env_mod: [0.0; DSP_BAND_COUNT],
            band_auto_gain_db: [0.0; DSP_BAND_COUNT],
            pre_spectrum_db: [METER_FLOOR_DB; DSP_SPECTRUM_BINS],
            post_spectrum_db: [METER_FLOOR_DB; DSP_SPECTRUM_BINS],
            harmonic_thd_db: [METER_FLOOR_DB; DSP_HARMONIC_BINS],
            total_thd_pct: 0.0,
            active_point_in: 0.0,
            active_point_out: 0.0,
            global_auto_gain_db: 0.0,
        }
    }
}

#[inline]
pub fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if db.is_finite() {
        10.0_f64.powf(db * 0.05)
    } else {
        1.0
    }
}

#[inline]
pub fn linear_to_db(linear: f64) -> f32 {
    if !linear.is_finite() || linear <= 1e-6 {
        METER_FLOOR_DB
    } else {
        (20.0 * linear.log10()).clamp(f64::from(METER_FLOOR_DB), 24.0) as f32
    }
}
