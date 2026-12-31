use core::f64::consts::{FRAC_PI_2, FRAC_PI_6, LN_2, LN_10, PI};
use core::fmt;

const BAND_COUNT: usize = 4;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MIN_CROSSOVER_RATIO: f64 = 1.15;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const MIN_DC_BLOCK_HZ: f64 = 1.0;
const MAX_DC_BLOCK_HZ: f64 = 100.0;
const DEFAULT_DC_BLOCK_HZ: f64 = 10.0;
const DEFAULT_BYPASS_SMOOTH_MS: f64 = 5.0;
const MAX_BYPASS_SMOOTH_MS: f64 = 250.0;

const BUTTERWORTH_Q: f64 = 0.707_106_781_186_547_6;
const SQRT_3: f64 = 1.732_050_807_568_877_2;
const TAN_PI_12: f64 = 0.267_949_192_431_122_7;
const SUBNORMAL_THRESHOLD_F64: f64 = 1.0e-24;
const SUBNORMAL_THRESHOLD_F32: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturatorError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidCrossoverOrder,
    InvalidBandIndex,
    InvalidDriveDb,
    InvalidHarmonicBias,
    InvalidMix,
    InvalidOutputGainDb,
    InvalidDcBlockFrequency,
    InvalidBypassSmoothMs,
    BufferLengthMismatch,
}

impl SaturatorError {
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 Hz 到 384000 Hz 之间的有限正数",
            Self::InvalidCrossoverFrequency => {
                "分频点频率必须是高于 20 Hz 且低于奈奎斯特频率 0.45 倍的有限正数"
            }
            Self::InvalidCrossoverOrder => "四频段分频点必须严格递增且相邻频点倍频程比不小于 1.15",
            Self::InvalidBandIndex => "频段索引超出有效范围 0..4",
            Self::InvalidDriveDb => "驱动增益必须在 -24 dB 到 +36 dB 之间且为有限数值",
            Self::InvalidHarmonicBias => "谐波偏置参数必须在 -1.0 到 +1.0 之间且为有限数值",
            Self::InvalidMix => "干湿混合比例必须在 0.0 到 1.0 之间且为有限数值",
            Self::InvalidOutputGainDb => "输出补偿增益必须在 -24 dB 到 +24 dB 之间且为有限数值",
            Self::InvalidDcBlockFrequency => {
                "隔直高通截止频率必须在 1 Hz 到 100 Hz 之间且为有限数值"
            }
            Self::InvalidBypassSmoothMs => "旁通平滑时间必须在 0 ms 到 250 ms 之间且为有限数值",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
        }
    }
}

impl fmt::Display for SaturatorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl core::error::Error for SaturatorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SaturationCurve {
    #[default]
    Tanh,
    Atan,
    Cubic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandParams {
    pub drive_db: f32,
    pub even_bias: f32,
    pub odd_bias: f32,
    pub mix: f32,
    pub output_gain_db: f32,
    pub auto_compensate: bool,
    pub bypass: bool,
    pub curve: SaturationCurve,
    pub dc_block_enabled: bool,
}

impl Default for BandParams {
    fn default() -> Self {
        Self {
            drive_db: 0.0,
            even_bias: 0.0,
            odd_bias: 0.0,
            mix: 1.0,
            output_gain_db: 0.0,
            auto_compensate: false,
            bypass: false,
            curve: SaturationCurve::Tanh,
            dc_block_enabled: true,
        }
    }
}

impl BandParams {
    pub fn validate(&self) -> Result<(), SaturatorError> {
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(SaturatorError::InvalidDriveDb);
        }
        if !self.even_bias.is_finite() || self.even_bias < -1.0 || self.even_bias > 1.0 {
            return Err(SaturatorError::InvalidHarmonicBias);
        }
        if !self.odd_bias.is_finite() || self.odd_bias < -1.0 || self.odd_bias > 1.0 {
            return Err(SaturatorError::InvalidHarmonicBias);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(SaturatorError::InvalidMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(SaturatorError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverConfig {
    pub low_mid_hz: f64,
    pub mid_high_hz: f64,
    pub high_air_hz: f64,
}

impl Default for CrossoverConfig {
    fn default() -> Self {
        Self {
            low_mid_hz: 180.0,
            mid_high_hz: 1_200.0,
            high_air_hz: 5_000.0,
        }
    }
}

impl CrossoverConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), SaturatorError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_freq = sample_rate_hz * 0.45;
        let freqs = [self.low_mid_hz, self.mid_high_hz, self.high_air_hz];
        for freq in freqs {
            if !freq.is_finite() || freq < MIN_CROSSOVER_HZ || freq > max_freq {
                return Err(SaturatorError::InvalidCrossoverFrequency);
            }
        }
        if self.mid_high_hz < self.low_mid_hz * MIN_CROSSOVER_RATIO
            || self.high_air_hz < self.mid_high_hz * MIN_CROSSOVER_RATIO
        {
            return Err(SaturatorError::InvalidCrossoverOrder);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NumericHealthStats {
    pub nan_count: u64,
    pub inf_count: u64,
    pub denormal_count: u64,
    pub clipped_count: u64,
}

impl NumericHealthStats {
    #[must_use]
    pub const fn has_anomalies(&self) -> bool {
        self.nan_count > 0 || self.inf_count > 0 || self.denormal_count > 0
    }

    pub fn reset(&mut self) {
        self.nan_count = 0;
        self.inf_count = 0;
        self.denormal_count = 0;
        self.clipped_count = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }
}

impl BiquadCoeffs {
    fn lowpass_butterworth(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0_inv = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * a0_inv,
            b1: one_minus_cos * a0_inv,
            b2: (one_minus_cos * 0.5) * a0_inv,
            a1: (-2.0 * cos_w) * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }

    fn highpass_butterworth(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0_inv = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * a0_inv,
            b1: (-one_plus_cos) * a0_inv,
            b2: (one_plus_cos * 0.5) * a0_inv,
            a1: (-2.0 * cos_w) * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }

    fn allpass_lr4_match(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0_inv = 1.0 / (1.0 + alpha);
        Self {
            b0: (1.0 - alpha) * a0_inv,
            b1: (-2.0 * cos_w) * a0_inv,
            b2: (1.0 + alpha) * a0_inv,
            a1: (-2.0 * cos_w) * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, input: f64, coeffs: BiquadCoeffs, stats: &mut NumericHealthStats) -> f64 {
        let y = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * y;
        self.z1 = sanitize_f64(next_z1, stats);
        self.z2 = sanitize_f64(next_z2, stats);
        sanitize_f64(y, stats)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Lr4Split {
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    lp_stage1: BiquadState,
    lp_stage2: BiquadState,
    hp_stage1: BiquadState,
    hp_stage2: BiquadState,
}

impl Lr4Split {
    fn configure(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        self.lp_coeffs = BiquadCoeffs::lowpass_butterworth(freq_hz, sample_rate_hz);
        self.hp_coeffs = BiquadCoeffs::highpass_butterworth(freq_hz, sample_rate_hz);
    }

    #[inline]
    fn split(&mut self, input: f64, stats: &mut NumericHealthStats) -> (f64, f64) {
        let lp_mid = self.lp_stage1.process(input, self.lp_coeffs, stats);
        let lp_out = self.lp_stage2.process(lp_mid, self.lp_coeffs, stats);
        let hp_mid = self.hp_stage1.process(input, self.hp_coeffs, stats);
        let hp_out = self.hp_stage2.process(hp_mid, self.hp_coeffs, stats);
        (lp_out, hp_out)
    }

    fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct FourBandCrossover {
    split_mid: Lr4Split,
    split_low: Lr4Split,
    split_high: Lr4Split,
    ap_low_coeffs: BiquadCoeffs,
    ap_high_coeffs: BiquadCoeffs,
    ap_low_state: BiquadState,
    ap_high_state: BiquadState,
}

impl FourBandCrossover {
    fn configure(&mut self, config: CrossoverConfig, sample_rate_hz: f64) {
        self.split_mid.configure(config.mid_high_hz, sample_rate_hz);
        self.split_low.configure(config.low_mid_hz, sample_rate_hz);
        self.split_high
            .configure(config.high_air_hz, sample_rate_hz);
        self.ap_low_coeffs = BiquadCoeffs::allpass_lr4_match(config.low_mid_hz, sample_rate_hz);
        self.ap_high_coeffs = BiquadCoeffs::allpass_lr4_match(config.high_air_hz, sample_rate_hz);
    }

    #[inline]
    fn process(&mut self, input: f64, stats: &mut NumericHealthStats) -> [f64; BAND_COUNT] {
        let (low_mid_sum, high_air_sum) = self.split_mid.split(input, stats);
        let aligned_low_mid = self
            .ap_high_state
            .process(low_mid_sum, self.ap_high_coeffs, stats);
        let aligned_high_air = self
            .ap_low_state
            .process(high_air_sum, self.ap_low_coeffs, stats);
        let (band0, band1) = self.split_low.split(aligned_low_mid, stats);
        let (band2, band3) = self.split_high.split(aligned_high_air, stats);
        [band0, band1, band2, band3]
    }

    fn reset(&mut self) {
        self.split_mid.reset();
        self.split_low.reset();
        self.split_high.reset();
        self.ap_low_state.reset();
        self.ap_high_state.reset();
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DcBlocker {
    coeff_r: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn configure(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.coeff_r = exp_f64(-2.0 * PI * cutoff_hz / sample_rate_hz).clamp(0.5, 0.999_99);
    }

    #[inline]
    fn process(&mut self, input: f64, stats: &mut NumericHealthStats) -> f64 {
        let y = input - self.prev_in + self.coeff_r * self.prev_out;
        self.prev_in = sanitize_f64(input, stats);
        let clean_y = sanitize_f64(y, stats);
        self.prev_out = clean_y;
        clean_y
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct BandState {
    params: BandParams,
    drive_lin: f64,
    output_gain_lin: f64,
    auto_comp_lin: f64,
    bypass_blend: f64,
    bypass_target: f64,
    dc_blocker: DcBlocker,
}

impl Default for BandState {
    fn default() -> Self {
        Self {
            params: BandParams::default(),
            drive_lin: 1.0,
            output_gain_lin: 1.0,
            auto_comp_lin: 1.0,
            bypass_blend: 1.0,
            bypass_target: 1.0,
            dc_blocker: DcBlocker::default(),
        }
    }
}

impl BandState {
    fn apply_params(&mut self, params: BandParams, snap_bypass: bool) {
        self.params = params;
        self.drive_lin = db_to_lin_f64(f64::from(params.drive_db));
        self.output_gain_lin = db_to_lin_f64(f64::from(params.output_gain_db));
        let comp_db = if params.drive_db > 0.0 {
            -0.5 * f64::from(params.drive_db)
        } else {
            0.0
        };
        self.auto_comp_lin = if params.auto_compensate {
            db_to_lin_f64(comp_db)
        } else {
            1.0
        };
        self.bypass_target = if params.bypass { 0.0 } else { 1.0 };
        if snap_bypass {
            self.bypass_blend = self.bypass_target;
        }
    }

    #[inline]
    fn process_sample(
        &mut self,
        dry: f64,
        bypass_step: f64,
        stats: &mut NumericHealthStats,
    ) -> f64 {
        self.advance_bypass(bypass_step);
        if self.bypass_blend <= 0.0 && self.bypass_target <= 0.0 {
            return dry;
        }
        let driven = dry * self.drive_lin;
        let shaped = shape_sample(
            driven,
            self.params.curve,
            f64::from(self.params.even_bias),
            f64::from(self.params.odd_bias),
            stats,
        );
        let debiased = if self.params.dc_block_enabled {
            self.dc_blocker.process(shaped, stats)
        } else {
            shaped
        };
        let wet = debiased * self.auto_comp_lin * self.output_gain_lin;
        let mix = f64::from(self.params.mix);
        let active = dry * (1.0 - mix) + wet * mix;
        let out = dry * (1.0 - self.bypass_blend) + active * self.bypass_blend;
        sanitize_f64(out, stats)
    }

    #[inline]
    fn advance_bypass(&mut self, bypass_step: f64) {
        if bypass_step <= 0.0 {
            self.bypass_blend = self.bypass_target;
            return;
        }
        if self.bypass_blend < self.bypass_target {
            self.bypass_blend = (self.bypass_blend + bypass_step).min(self.bypass_target);
        } else if self.bypass_blend > self.bypass_target {
            self.bypass_blend = (self.bypass_blend - bypass_step).max(self.bypass_target);
        }
    }

    fn reset(&mut self) {
        self.dc_blocker.reset();
        self.bypass_blend = self.bypass_target;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MultibandSaturator {
    sample_rate_hz: f64,
    crossover_config: CrossoverConfig,
    crossover: FourBandCrossover,
    bands: [BandState; BAND_COUNT],
    dc_block_hz: f64,
    bypass_smooth_ms: f64,
    bypass_step: f64,
    stats: NumericHealthStats,
}

impl MultibandSaturator {
    pub fn new(sample_rate_hz: f64) -> Result<Self, SaturatorError> {
        validate_sample_rate(sample_rate_hz)?;
        let crossover_config = CrossoverConfig::default();
        crossover_config.validate(sample_rate_hz)?;
        let mut instance = Self {
            sample_rate_hz,
            crossover_config,
            crossover: FourBandCrossover::default(),
            bands: [BandState::default(); BAND_COUNT],
            dc_block_hz: DEFAULT_DC_BLOCK_HZ,
            bypass_smooth_ms: DEFAULT_BYPASS_SMOOTH_MS,
            bypass_step: compute_bypass_step(DEFAULT_BYPASS_SMOOTH_MS, sample_rate_hz),
            stats: NumericHealthStats::default(),
        };
        instance
            .crossover
            .configure(crossover_config, sample_rate_hz);
        for band in &mut instance.bands {
            band.dc_blocker
                .configure(DEFAULT_DC_BLOCK_HZ, sample_rate_hz);
            band.apply_params(BandParams::default(), true);
        }
        Ok(instance)
    }

    #[must_use]
    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    #[must_use]
    pub const fn crossover_config(&self) -> CrossoverConfig {
        self.crossover_config
    }

    #[must_use]
    pub const fn dc_block_hz(&self) -> f64 {
        self.dc_block_hz
    }

    #[must_use]
    pub const fn bypass_smooth_ms(&self) -> f64 {
        self.bypass_smooth_ms
    }

    #[must_use]
    pub const fn stats(&self) -> NumericHealthStats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats.reset();
    }

    pub fn reset(&mut self) {
        self.crossover.reset();
        for band in &mut self.bands {
            band.reset();
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), SaturatorError> {
        self.crossover_config.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.bypass_step = compute_bypass_step(self.bypass_smooth_ms, sample_rate_hz);
        self.crossover
            .configure(self.crossover_config, sample_rate_hz);
        for band in &mut self.bands {
            band.dc_blocker.configure(self.dc_block_hz, sample_rate_hz);
        }
        self.reset();
        Ok(())
    }

    pub fn set_crossover(&mut self, config: CrossoverConfig) -> Result<(), SaturatorError> {
        config.validate(self.sample_rate_hz)?;
        self.crossover_config = config;
        self.crossover.configure(config, self.sample_rate_hz);
        Ok(())
    }

    pub fn set_dc_block_hz(&mut self, cutoff_hz: f64) -> Result<(), SaturatorError> {
        if !cutoff_hz.is_finite() || cutoff_hz < MIN_DC_BLOCK_HZ || cutoff_hz > MAX_DC_BLOCK_HZ {
            return Err(SaturatorError::InvalidDcBlockFrequency);
        }
        self.dc_block_hz = cutoff_hz;
        for band in &mut self.bands {
            band.dc_blocker.configure(cutoff_hz, self.sample_rate_hz);
        }
        Ok(())
    }

    pub fn set_bypass_smooth_ms(&mut self, smooth_ms: f64) -> Result<(), SaturatorError> {
        if !smooth_ms.is_finite() || smooth_ms < 0.0 || smooth_ms > MAX_BYPASS_SMOOTH_MS {
            return Err(SaturatorError::InvalidBypassSmoothMs);
        }
        self.bypass_smooth_ms = smooth_ms;
        self.bypass_step = compute_bypass_step(smooth_ms, self.sample_rate_hz);
        Ok(())
    }

    pub fn set_band_params(
        &mut self,
        band_index: usize,
        params: BandParams,
    ) -> Result<(), SaturatorError> {
        if band_index >= BAND_COUNT {
            return Err(SaturatorError::InvalidBandIndex);
        }
        params.validate()?;
        self.bands[band_index].apply_params(params, false);
        Ok(())
    }

    pub fn band_params(&self, band_index: usize) -> Result<BandParams, SaturatorError> {
        if band_index >= BAND_COUNT {
            return Err(SaturatorError::InvalidBandIndex);
        }
        Ok(self.bands[band_index].params)
    }

    pub fn band_bypass_blend(&self, band_index: usize) -> Result<f32, SaturatorError> {
        if band_index >= BAND_COUNT {
            return Err(SaturatorError::InvalidBandIndex);
        }
        Ok(self.bands[band_index].bypass_blend as f32)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> f32 {
        let safe_in = sanitize_f32(input, &mut self.stats);
        let split_bands = self.crossover.process(f64::from(safe_in), &mut self.stats);
        let mut sum = 0.0_f64;
        for (band_state, band_sample) in self.bands.iter_mut().zip(split_bands) {
            sum += band_state.process_sample(band_sample, self.bypass_step, &mut self.stats);
        }
        sanitize_f32(sum as f32, &mut self.stats)
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SaturatorError> {
        if input.len() != output.len() {
            return Err(SaturatorError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn split_bands_sample(&mut self, input: f32) -> [f32; BAND_COUNT] {
        let safe_in = sanitize_f32(input, &mut self.stats);
        let bands = self.crossover.process(f64::from(safe_in), &mut self.stats);
        [
            sanitize_f32(bands[0] as f32, &mut self.stats),
            sanitize_f32(bands[1] as f32, &mut self.stats),
            sanitize_f32(bands[2] as f32, &mut self.stats),
            sanitize_f32(bands[3] as f32, &mut self.stats),
        ]
    }
}

#[inline]
pub fn soft_clip_sample(input: f32, curve: SaturationCurve) -> f32 {
    let mut dummy = NumericHealthStats::default();
    let x = f64::from(sanitize_f32(input, &mut dummy));
    apply_curve(x, curve, &mut dummy) as f32
}

#[inline]
fn shape_sample(
    driven: f64,
    curve: SaturationCurve,
    even_bias: f64,
    odd_bias: f64,
    stats: &mut NumericHealthStats,
) -> f64 {
    let asymmetry = even_bias * 0.5;
    let biased = driven + asymmetry;
    let base = apply_curve(biased, curve, stats) - apply_curve(asymmetry, curve, stats);
    if odd_bias == 0.0 {
        return sanitize_f64(base, stats);
    }
    let odd_term = apply_curve(driven * (1.0 + 1.5 * abs_f64(odd_bias)), curve, stats);
    let mix = odd_bias * 0.35;
    let combined = base * (1.0 - abs_f64(mix)) + odd_term * mix;
    sanitize_f64(combined, stats)
}

#[inline]
fn apply_curve(x: f64, curve: SaturationCurve, stats: &mut NumericHealthStats) -> f64 {
    let clean = sanitize_f64(x, stats);
    match curve {
        SaturationCurve::Tanh => {
            if abs_f64(clean) > 3.0 {
                stats.clipped_count = stats.clipped_count.saturating_add(1);
            }
            tanh_f64(clean)
        }
        SaturationCurve::Atan => {
            if abs_f64(clean) > 3.0 {
                stats.clipped_count = stats.clipped_count.saturating_add(1);
            }
            (2.0 / PI) * atan_f64(clean * FRAC_PI_2)
        }
        SaturationCurve::Cubic => {
            let clamped = if clean > 1.5 {
                stats.clipped_count = stats.clipped_count.saturating_add(1);
                1.5
            } else if clean < -1.5 {
                stats.clipped_count = stats.clipped_count.saturating_add(1);
                -1.5
            } else {
                clean
            };
            clamped - (4.0 / 27.0) * clamped * clamped * clamped
        }
    }
}

#[inline]
fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), SaturatorError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(SaturatorError::InvalidSampleRate);
    }
    Ok(())
}

#[inline]
fn compute_bypass_step(smooth_ms: f64, sample_rate_hz: f64) -> f64 {
    if smooth_ms <= 0.0 {
        return 0.0;
    }
    let samples = sample_rate_hz * smooth_ms * 0.001;
    if samples <= 1.0 { 1.0 } else { 1.0 / samples }
}

#[inline]
fn sanitize_f32(value: f32, stats: &mut NumericHealthStats) -> f32 {
    if value.is_nan() {
        stats.nan_count = stats.nan_count.saturating_add(1);
        return 0.0;
    }
    if value.is_infinite() {
        stats.inf_count = stats.inf_count.saturating_add(1);
        return 0.0;
    }
    if value != 0.0 && (value.is_subnormal() || abs_f32(value) < SUBNORMAL_THRESHOLD_F32) {
        stats.denormal_count = stats.denormal_count.saturating_add(1);
        return 0.0;
    }
    value
}

#[inline]
fn sanitize_f64(value: f64, stats: &mut NumericHealthStats) -> f64 {
    if value.is_nan() {
        stats.nan_count = stats.nan_count.saturating_add(1);
        return 0.0;
    }
    if value.is_infinite() {
        stats.inf_count = stats.inf_count.saturating_add(1);
        return 0.0;
    }
    if value != 0.0 && (value.is_subnormal() || abs_f64(value) < SUBNORMAL_THRESHOLD_F64) {
        stats.denormal_count = stats.denormal_count.saturating_add(1);
        return 0.0;
    }
    value
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn db_to_lin_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10 * 0.05))
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let turns = trunc_f64(angle / two_pi);
    let mut x = angle - turns * two_pi;
    if x > PI {
        x -= two_pi;
    } else if x < -PI {
        x += two_pi;
    }
    let sign_cos = if x > FRAC_PI_2 {
        x = PI - x;
        -1.0
    } else if x < -FRAC_PI_2 {
        x = -PI - x;
        -1.0
    } else {
        1.0
    };
    let x2 = x * x;
    let mut sin_term = x;
    let mut sin_sum = x;
    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut k = 1;
    while k <= 8 {
        let f = f64::from(2 * k);
        cos_term *= -x2 / ((f - 1.0) * f);
        cos_sum += cos_term;
        sin_term *= -x2 / (f * (f + 1.0));
        sin_sum += sin_term;
        k += 1;
    }
    (sin_sum, cos_sum * sign_cos)
}

#[inline]
fn trunc_f64(x: f64) -> f64 {
    if x >= 0.0 {
        (x as i64) as f64
    } else {
        -(((-x) as i64) as f64)
    }
}

fn exp_f64(x: f64) -> f64 {
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_float = x / LN_2;
    let mut k = trunc_f64(k_float) as i32;
    let mut r = x - f64::from(k) * LN_2;
    if r > 0.5 * LN_2 {
        k += 1;
        r -= LN_2;
    } else if r < -0.5 * LN_2 {
        k -= 1;
        r += LN_2;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / f64::from(n);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(value: f64, exp: i32) -> f64 {
    let mut result = value;
    let mut remaining = if exp < 0 { -exp } else { exp };
    let mut base = if exp < 0 { 0.5 } else { 2.0 };
    while remaining > 0 {
        if (remaining & 1) != 0 {
            result *= base;
        }
        remaining >>= 1;
        if remaining > 0 {
            base *= base;
        }
    }
    result
}

fn tanh_f64(x: f64) -> f64 {
    if x >= 20.0 {
        return 1.0;
    }
    if x <= -20.0 {
        return -1.0;
    }
    let ax = abs_f64(x);
    if ax < 1.0e-4 {
        return x * (1.0 - x * x / 3.0);
    }
    let e = exp_f64(2.0 * ax);
    let t = (e - 1.0) / (e + 1.0);
    if x < 0.0 { -t } else { t }
}

fn atan_f64(x: f64) -> f64 {
    if x < 0.0 {
        return -atan_f64(-x);
    }
    if x > 1.0 {
        return FRAC_PI_2 - atan_f64(1.0 / x);
    }
    let (reduced, offset) = if x > TAN_PI_12 {
        ((x * SQRT_3 - 1.0) / (x + SQRT_3), FRAC_PI_6)
    } else {
        (x, 0.0)
    };
    let r2 = reduced * reduced;
    let mut power = reduced;
    let mut sum = reduced;
    let mut k = 1;
    while k <= 8 {
        power *= -r2;
        sum += power / f64::from(2 * k + 1);
        k += 1;
    }
    offset + sum
}

#[cfg(test)]
mod tests;
