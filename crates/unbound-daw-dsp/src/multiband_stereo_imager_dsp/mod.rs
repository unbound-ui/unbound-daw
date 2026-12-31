use core::fmt;

const BAND_COUNT: usize = 4;
const MAX_BLOCK_FRAMES: usize = 4096;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 20.0;
const MIN_CROSSOVER_GAP_RATIO: f64 = 1.15;
const MAX_CROSSOVER_NYQUIST_RATIO: f64 = 0.45;
const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.0;
const MIN_PAN: f32 = -1.0;
const MAX_PAN: f32 = 1.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_CORRELATION_WINDOW_MS: f32 = 5.0;
const MAX_CORRELATION_WINDOW_MS: f32 = 500.0;
const MIN_SMOOTHING_MS: f32 = 1.0;
const MAX_SMOOTHING_MS: f32 = 200.0;
const MIN_MONO_MAKER_HZ: f32 = 20.0;
const MAX_MONO_MAKER_HZ: f32 = 500.0;
const DEFAULT_SAFE_LIMIT_ABS: f64 = 4.0;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
const EPSILON_ENERGY_F64: f64 = 1.0e-18;
const PHASE_ALERT_THRESHOLD: f32 = -0.2;
const PHASE_ALERT_MIN_RMS: f32 = 1.0e-4;
const SQRT1_2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const PI_F64: f64 = core::f64::consts::PI;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const TWO_OVER_PI_F64: f64 = core::f64::consts::FRAC_2_PI;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const INV_LN_2_F64: f64 = core::f64::consts::LOG2_E;
const LN_10_OVER_20_F64: f64 = 0.115_129_254_649_702_29;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultibandImagerError {
    InvalidSampleRate,
    InvalidCrossoverFrequencies,
    InvalidBandIndex,
    InvalidWidth,
    InvalidPan,
    InvalidGainDb,
    InvalidTimeConstant,
    InvalidMonoMakerFrequency,
    InvalidBlockLength,
    NonFiniteParameter,
}

impl fmt::Display for MultibandImagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效：必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidCrossoverFrequencies => {
                "分频点无效：须满足 20 Hz <= f0 < f1 < f2 <= 0.45 倍采样率，且相邻比例不低于 1.15"
            }
            Self::InvalidBandIndex => "频段索引无效：仅支持 0 至 3 共四个频段",
            Self::InvalidWidth => "立体声宽度无效：必须在 0.0 至 2.0 之间且为有限数值",
            Self::InvalidPan => "声像位置无效：必须在 -1.0 至 1.0 之间且为有限数值",
            Self::InvalidGainDb => "增益参数无效：必须在 -24.0 dB 至 24.0 dB 之间且为有限数值",
            Self::InvalidTimeConstant => "时间常数无效：必须为有限正数且处于允许范围内",
            Self::InvalidMonoMakerFrequency => {
                "低频收单频率无效：必须在 20 Hz 至 500 Hz 之间且低于奈奎斯特安全上限"
            }
            Self::InvalidBlockLength => {
                "音频块长度无效：不可超过 4096 帧且左右声道缓冲区长度必须一致"
            }
            Self::NonFiniteParameter => "参数包含非有限数值",
        };
        f.write_str(msg)
    }
}

impl core::error::Error for MultibandImagerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImagerBand {
    Low = 0,
    LowMid = 1,
    HighMid = 2,
    High = 3,
}

impl ImagerBand {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Result<Self, MultibandImagerError> {
        match index {
            0 => Ok(Self::Low),
            1 => Ok(Self::LowMid),
            2 => Ok(Self::HighMid),
            3 => Ok(Self::High),
            _ => Err(MultibandImagerError::InvalidBandIndex),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Low => "低频",
            Self::LowMid => "中低频",
            Self::HighMid => "中高频",
            Self::High => "高频",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandParams {
    pub width: f32,
    pub pan: f32,
    pub gain_db: f32,
    pub phase_invert_right: bool,
    pub mute: bool,
    pub solo: bool,
}

impl Default for BandParams {
    fn default() -> Self {
        Self {
            width: 1.0,
            pan: 0.0,
            gain_db: 0.0,
            phase_invert_right: false,
            mute: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandImagerConfig {
    pub sample_rate_hz: f32,
    pub crossover_hz: [f32; 3],
    pub bands: [BandParams; BAND_COUNT],
    pub mono_maker_enabled: bool,
    pub mono_maker_hz: f32,
    pub output_gain_db: f32,
    pub correlation_window_ms: f32,
    pub smoothing_ms: f32,
    pub bypass: bool,
}

impl Default for MultibandImagerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_hz: [120.0, 800.0, 4_000.0],
            bands: [BandParams::default(); BAND_COUNT],
            mono_maker_enabled: false,
            mono_maker_hz: 90.0,
            output_gain_db: 0.0,
            correlation_window_ms: 50.0,
            smoothing_ms: 15.0,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BandTelemetry {
    pub correlation: f32,
    pub balance: f32,
    pub mid_rms: f32,
    pub side_rms: f32,
    pub peak_abs: f32,
    pub width_effective: f32,
    pub phase_alert: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ImagerTelemetry {
    pub overall_correlation: f32,
    pub overall_balance: f32,
    pub overall_mid_rms: f32,
    pub overall_side_rms: f32,
    pub overall_peak_abs: f32,
    pub bands: [BandTelemetry; BAND_COUNT],
    pub processed_frames: u64,
    pub sanitized_samples: u64,
    pub any_phase_alert: bool,
}

#[derive(Debug, Clone, Copy)]
struct BiquadTdf2 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for BiquadTdf2 {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl BiquadTdf2 {
    fn set_butterworth_lowpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let omega = (2.0 * PI_F64 * cutoff_hz / sample_rate_hz).clamp(1.0e-6, PI_F64 * 0.99);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * SQRT1_2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = ((1.0 - cos_w) * 0.5) * inv_a0;
        self.b0 = b0;
        self.b1 = (1.0 - cos_w) * inv_a0;
        self.b2 = b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_butterworth_highpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let omega = (2.0 * PI_F64 * cutoff_hz / sample_rate_hz).clamp(1.0e-6, PI_F64 * 0.99);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * SQRT1_2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b0 = b0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_butterworth_allpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let omega = (2.0 * PI_F64 * cutoff_hz / sample_rate_hz).clamp(1.0e-6, PI_F64 * 0.99);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w * SQRT1_2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (1.0 - alpha) * inv_a0;
        self.b1 = (-2.0 * cos_w) * inv_a0;
        self.b2 = 1.0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let out = self.b0 * x + self.z1;
        let z1 = self.b1 * x - self.a1 * out + self.z2;
        let z2 = self.b2 * x - self.a2 * out;
        self.z1 = flush_denormal_f64(z1);
        self.z2 = flush_denormal_f64(z2);
        flush_denormal_f64(out)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Lr4FilterPair {
    lp1: BiquadTdf2,
    lp2: BiquadTdf2,
    hp1: BiquadTdf2,
    hp2: BiquadTdf2,
}

impl Lr4FilterPair {
    fn set_frequency(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.lp1.set_butterworth_lowpass(cutoff_hz, sample_rate_hz);
        self.lp2.set_butterworth_lowpass(cutoff_hz, sample_rate_hz);
        self.hp1.set_butterworth_highpass(cutoff_hz, sample_rate_hz);
        self.hp2.set_butterworth_highpass(cutoff_hz, sample_rate_hz);
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        let lp = self.lp2.process(self.lp1.process(x));
        let hp = self.hp2.process(self.hp1.process(x));
        (lp, hp)
    }

    #[inline]
    fn highpass_only(&mut self, x: f64) -> f64 {
        self.hp2.process(self.hp1.process(x))
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelCrossover {
    split_mid: Lr4FilterPair,
    split_low: Lr4FilterPair,
    split_high: Lr4FilterPair,
    align_low: BiquadTdf2,
    align_high: BiquadTdf2,
}

impl ChannelCrossover {
    fn set_frequencies(&mut self, crossover_hz: [f32; 3], sample_rate_hz: f64) {
        let f0 = crossover_hz[0] as f64;
        let f1 = crossover_hz[1] as f64;
        let f2 = crossover_hz[2] as f64;
        self.split_mid.set_frequency(f1, sample_rate_hz);
        self.split_low.set_frequency(f0, sample_rate_hz);
        self.split_high.set_frequency(f2, sample_rate_hz);
        self.align_low.set_butterworth_allpass(f2, sample_rate_hz);
        self.align_high.set_butterworth_allpass(f0, sample_rate_hz);
    }

    #[inline]
    fn split4(&mut self, x: f64) -> [f64; BAND_COUNT] {
        let (low_raw, high_raw) = self.split_mid.split(x);
        let low_aligned = self.align_low.process(low_raw);
        let high_aligned = self.align_high.process(high_raw);
        let (b0, b1) = self.split_low.split(low_aligned);
        let (b2, b3) = self.split_high.split(high_aligned);
        [b0, b1, b2, b3]
    }

    fn reset(&mut self) {
        self.split_mid.reset();
        self.split_low.reset();
        self.split_high.reset();
        self.align_low.reset();
        self.align_high.reset();
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct CorrelationMeter {
    cov_lr: f64,
    var_l: f64,
    var_r: f64,
    var_m: f64,
    var_s: f64,
    peak_abs: f64,
}

impl CorrelationMeter {
    #[inline]
    fn update(&mut self, left: f64, right: f64, alpha: f64) {
        let mid = (left + right) * 0.5;
        let side = (left - right) * 0.5;
        let one_minus_alpha = 1.0 - alpha;
        self.cov_lr = flush_denormal_f64(self.cov_lr * one_minus_alpha + left * right * alpha);
        self.var_l = flush_denormal_f64(self.var_l * one_minus_alpha + left * left * alpha);
        self.var_r = flush_denormal_f64(self.var_r * one_minus_alpha + right * right * alpha);
        self.var_m = flush_denormal_f64(self.var_m * one_minus_alpha + mid * mid * alpha);
        self.var_s = flush_denormal_f64(self.var_s * one_minus_alpha + side * side * alpha);
        let sample_peak = max_f64(abs_f64(left), abs_f64(right));
        let decayed_peak = self.peak_abs * one_minus_alpha;
        self.peak_abs = flush_denormal_f64(max_f64(sample_peak, decayed_peak));
    }

    #[inline]
    fn correlation(&self) -> f32 {
        let denom_sq = self.var_l * self.var_r;
        if denom_sq <= EPSILON_ENERGY_F64 * EPSILON_ENERGY_F64 {
            return 0.0;
        }
        let denom = sqrt_f64(denom_sq);
        if denom <= EPSILON_ENERGY_F64 {
            return 0.0;
        }
        (self.cov_lr / denom).clamp(-1.0, 1.0) as f32
    }

    #[inline]
    fn balance(&self) -> f32 {
        let sum = self.var_l + self.var_r;
        if sum <= EPSILON_ENERGY_F64 {
            return 0.0;
        }
        ((self.var_r - self.var_l) / sum).clamp(-1.0, 1.0) as f32
    }

    #[inline]
    fn mid_rms(&self) -> f32 {
        if self.var_m <= EPSILON_ENERGY_F64 {
            0.0
        } else {
            sqrt_f64(self.var_m) as f32
        }
    }

    #[inline]
    fn side_rms(&self) -> f32 {
        if self.var_s <= EPSILON_ENERGY_F64 {
            0.0
        } else {
            sqrt_f64(self.var_s) as f32
        }
    }

    #[inline]
    fn peak(&self) -> f32 {
        self.peak_abs as f32
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Copy)]
struct BandSmoothState {
    width: f64,
    pan: f64,
    gain_lin: f64,
}

impl Default for BandSmoothState {
    fn default() -> Self {
        Self {
            width: 1.0,
            pan: 0.0,
            gain_lin: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MultibandStereoImagerDsp {
    config: MultibandImagerConfig,
    crossover_l: ChannelCrossover,
    crossover_r: ChannelCrossover,
    mono_maker_hp: Lr4FilterPair,
    band_meters: [CorrelationMeter; BAND_COUNT],
    overall_meter: CorrelationMeter,
    band_smooth: [BandSmoothState; BAND_COUNT],
    output_gain_smooth: f64,
    target_band_gain_lin: [f64; BAND_COUNT],
    target_output_gain_lin: f64,
    meter_alpha: f64,
    smooth_alpha: f64,
    any_solo: bool,
    processed_frames: u64,
    sanitized_samples: u64,
}

impl MultibandStereoImagerDsp {
    pub fn new(config: MultibandImagerConfig) -> Result<Self, MultibandImagerError> {
        validate_config(&config)?;
        let mut dsp = Self {
            config,
            crossover_l: ChannelCrossover::default(),
            crossover_r: ChannelCrossover::default(),
            mono_maker_hp: Lr4FilterPair::default(),
            band_meters: [CorrelationMeter::default(); BAND_COUNT],
            overall_meter: CorrelationMeter::default(),
            band_smooth: [BandSmoothState::default(); BAND_COUNT],
            output_gain_smooth: db_to_linear_f64(config.output_gain_db as f64),
            target_band_gain_lin: [1.0; BAND_COUNT],
            target_output_gain_lin: db_to_linear_f64(config.output_gain_db as f64),
            meter_alpha: 0.01,
            smooth_alpha: 0.01,
            any_solo: false,
            processed_frames: 0,
            sanitized_samples: 0,
        };
        dsp.recompute_coefficients();
        dsp.snap_smoothers();
        Ok(dsp)
    }

    pub fn with_sample_rate(sample_rate_hz: f32) -> Result<Self, MultibandImagerError> {
        let config = MultibandImagerConfig {
            sample_rate_hz,
            ..MultibandImagerConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> &MultibandImagerConfig {
        &self.config
    }

    pub fn set_config(
        &mut self,
        config: MultibandImagerConfig,
    ) -> Result<(), MultibandImagerError> {
        validate_config(&config)?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), MultibandImagerError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_crossovers(self.config.crossover_hz, sample_rate_hz)?;
        validate_mono_maker(self.config.mono_maker_hz, sample_rate_hz)?;
        self.config.sample_rate_hz = sample_rate_hz;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_crossover_hz(&mut self, crossover_hz: [f32; 3]) -> Result<(), MultibandImagerError> {
        validate_crossovers(crossover_hz, self.config.sample_rate_hz)?;
        self.config.crossover_hz = crossover_hz;
        self.crossover_l
            .set_frequencies(crossover_hz, self.config.sample_rate_hz as f64);
        self.crossover_r
            .set_frequencies(crossover_hz, self.config.sample_rate_hz as f64);
        Ok(())
    }

    pub fn set_band_params(
        &mut self,
        band: ImagerBand,
        params: BandParams,
    ) -> Result<(), MultibandImagerError> {
        validate_band_params(&params)?;
        let idx = band.index();
        self.config.bands[idx] = params;
        self.target_band_gain_lin[idx] = db_to_linear_f64(params.gain_db as f64);
        self.refresh_solo_flag();
        Ok(())
    }

    pub fn set_band_width(
        &mut self,
        band: ImagerBand,
        width: f32,
    ) -> Result<(), MultibandImagerError> {
        validate_width(width)?;
        self.config.bands[band.index()].width = width;
        Ok(())
    }

    pub fn set_band_pan(&mut self, band: ImagerBand, pan: f32) -> Result<(), MultibandImagerError> {
        validate_pan(pan)?;
        self.config.bands[band.index()].pan = pan;
        Ok(())
    }

    pub fn set_band_gain_db(
        &mut self,
        band: ImagerBand,
        gain_db: f32,
    ) -> Result<(), MultibandImagerError> {
        validate_gain_db(gain_db)?;
        let idx = band.index();
        self.config.bands[idx].gain_db = gain_db;
        self.target_band_gain_lin[idx] = db_to_linear_f64(gain_db as f64);
        Ok(())
    }

    pub fn set_mono_maker(
        &mut self,
        enabled: bool,
        cutoff_hz: f32,
    ) -> Result<(), MultibandImagerError> {
        validate_mono_maker(cutoff_hz, self.config.sample_rate_hz)?;
        self.config.mono_maker_enabled = enabled;
        self.config.mono_maker_hz = cutoff_hz;
        self.mono_maker_hp
            .set_frequency(cutoff_hz as f64, self.config.sample_rate_hz as f64);
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f32) -> Result<(), MultibandImagerError> {
        validate_gain_db(gain_db)?;
        self.config.output_gain_db = gain_db;
        self.target_output_gain_lin = db_to_linear_f64(gain_db as f64);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.crossover_l.reset();
        self.crossover_r.reset();
        self.mono_maker_hp.reset();
        for meter in &mut self.band_meters {
            meter.reset();
        }
        self.overall_meter.reset();
        self.snap_smoothers();
        self.processed_frames = 0;
        self.sanitized_samples = 0;
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (in_l, san_l) = sanitize_input_f64(left);
        let (in_r, san_r) = sanitize_input_f64(right);
        self.sanitized_samples = self.sanitized_samples.saturating_add(san_l + san_r);
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            self.overall_meter.update(in_l, in_r, self.meter_alpha);
            return (in_l as f32, in_r as f32);
        }

        let bands_l = self.crossover_l.split4(in_l);
        let bands_r = self.crossover_r.split4(in_r);

        let mut sum_l = 0.0;
        let mut sum_r = 0.0;

        for i in 0..BAND_COUNT {
            let params = self.config.bands[i];
            let target_gain = self.target_band_gain_lin[i];
            let smooth = &mut self.band_smooth[i];
            smooth.width += (params.width as f64 - smooth.width) * self.smooth_alpha;
            smooth.pan += (params.pan as f64 - smooth.pan) * self.smooth_alpha;
            smooth.gain_lin += (target_gain - smooth.gain_lin) * self.smooth_alpha;

            let active = if self.any_solo {
                params.solo && !params.mute
            } else {
                !params.mute
            };

            let mut bl = bands_l[i];
            let mut br = bands_r[i];
            if params.phase_invert_right {
                br = -br;
            }

            let mid = (bl + br) * 0.5;
            let side = (bl - br) * 0.5 * smooth.width;
            bl = mid + side;
            br = mid - side;

            let pan_angle = (smooth.pan + 1.0) * 0.25 * PI_F64;
            let (pan_r, pan_l) = sin_cos_f64(pan_angle);
            let gain_l = pan_l * core::f64::consts::SQRT_2 * smooth.gain_lin;
            let gain_r = pan_r * core::f64::consts::SQRT_2 * smooth.gain_lin;

            let out_bl = bl * gain_l;
            let out_br = br * gain_r;

            if active {
                self.band_meters[i].update(out_bl, out_br, self.meter_alpha);
                sum_l += out_bl;
                sum_r += out_br;
            } else {
                self.band_meters[i].update(0.0, 0.0, self.meter_alpha);
            }
        }

        if self.config.mono_maker_enabled {
            let mid = (sum_l + sum_r) * 0.5;
            let side = (sum_l - sum_r) * 0.5;
            let side_hp = self.mono_maker_hp.highpass_only(side);
            sum_l = mid + side_hp;
            sum_r = mid - side_hp;
        }

        self.output_gain_smooth +=
            (self.target_output_gain_lin - self.output_gain_smooth) * self.smooth_alpha;

        let out_l_raw = sum_l * self.output_gain_smooth;
        let out_r_raw = sum_r * self.output_gain_smooth;
        let (out_l, san_ol) = sanitize_output_f64(out_l_raw);
        let (out_r, san_or) = sanitize_output_f64(out_r_raw);
        self.sanitized_samples = self.sanitized_samples.saturating_add(san_ol + san_or);

        self.overall_meter.update(out_l, out_r, self.meter_alpha);
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<ImagerTelemetry, MultibandImagerError> {
        if left.len() != right.len() || left.len() > MAX_BLOCK_FRAMES {
            return Err(MultibandImagerError::InvalidBlockLength);
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(self.telemetry())
    }

    pub fn telemetry(&self) -> ImagerTelemetry {
        let mut bands = [BandTelemetry::default(); BAND_COUNT];
        let mut any_phase_alert = false;
        for i in 0..BAND_COUNT {
            let m = &self.band_meters[i];
            let corr = m.correlation();
            let mid_rms = m.mid_rms();
            let side_rms = m.side_rms();
            let energy_rms = max_f64(mid_rms as f64, side_rms as f64) as f32;
            let phase_alert = corr < PHASE_ALERT_THRESHOLD && energy_rms > PHASE_ALERT_MIN_RMS;
            if phase_alert {
                any_phase_alert = true;
            }
            bands[i] = BandTelemetry {
                correlation: corr,
                balance: m.balance(),
                mid_rms,
                side_rms,
                peak_abs: m.peak(),
                width_effective: self.band_smooth[i].width as f32,
                phase_alert,
            };
        }

        let overall_corr = self.overall_meter.correlation();
        let overall_mid_rms = self.overall_meter.mid_rms();
        let overall_side_rms = self.overall_meter.side_rms();
        let overall_rms = max_f64(overall_mid_rms as f64, overall_side_rms as f64) as f32;
        if overall_corr < PHASE_ALERT_THRESHOLD && overall_rms > PHASE_ALERT_MIN_RMS {
            any_phase_alert = true;
        }

        ImagerTelemetry {
            overall_correlation: overall_corr,
            overall_balance: self.overall_meter.balance(),
            overall_mid_rms,
            overall_side_rms,
            overall_peak_abs: self.overall_meter.peak(),
            bands,
            processed_frames: self.processed_frames,
            sanitized_samples: self.sanitized_samples,
            any_phase_alert,
        }
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz as f64;
        self.crossover_l
            .set_frequencies(self.config.crossover_hz, sr);
        self.crossover_r
            .set_frequencies(self.config.crossover_hz, sr);
        self.mono_maker_hp
            .set_frequency(self.config.mono_maker_hz as f64, sr);
        self.meter_alpha = time_ms_to_alpha(self.config.correlation_window_ms as f64, sr);
        self.smooth_alpha = time_ms_to_alpha(self.config.smoothing_ms as f64, sr);
        for i in 0..BAND_COUNT {
            self.target_band_gain_lin[i] = db_to_linear_f64(self.config.bands[i].gain_db as f64);
        }
        self.target_output_gain_lin = db_to_linear_f64(self.config.output_gain_db as f64);
        self.refresh_solo_flag();
    }

    fn snap_smoothers(&mut self) {
        for i in 0..BAND_COUNT {
            self.band_smooth[i] = BandSmoothState {
                width: self.config.bands[i].width as f64,
                pan: self.config.bands[i].pan as f64,
                gain_lin: self.target_band_gain_lin[i],
            };
        }
        self.output_gain_smooth = self.target_output_gain_lin;
    }

    fn refresh_solo_flag(&mut self) {
        let mut solo = false;
        for band in &self.config.bands {
            if band.solo {
                solo = true;
                break;
            }
        }
        self.any_solo = solo;
    }
}

fn validate_config(config: &MultibandImagerConfig) -> Result<(), MultibandImagerError> {
    validate_sample_rate(config.sample_rate_hz)?;
    validate_crossovers(config.crossover_hz, config.sample_rate_hz)?;
    for band in &config.bands {
        validate_band_params(band)?;
    }
    validate_mono_maker(config.mono_maker_hz, config.sample_rate_hz)?;
    validate_gain_db(config.output_gain_db)?;
    validate_time_ms(
        config.correlation_window_ms,
        MIN_CORRELATION_WINDOW_MS,
        MAX_CORRELATION_WINDOW_MS,
    )?;
    validate_time_ms(config.smoothing_ms, MIN_SMOOTHING_MS, MAX_SMOOTHING_MS)?;
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), MultibandImagerError> {
    if !sample_rate_hz.is_finite() {
        return Err(MultibandImagerError::InvalidSampleRate);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(MultibandImagerError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_crossovers(
    crossover_hz: [f32; 3],
    sample_rate_hz: f32,
) -> Result<(), MultibandImagerError> {
    let max_hz = sample_rate_hz as f64 * MAX_CROSSOVER_NYQUIST_RATIO;
    for freq in crossover_hz {
        if !freq.is_finite() || freq < MIN_CROSSOVER_HZ || (freq as f64) > max_hz {
            return Err(MultibandImagerError::InvalidCrossoverFrequencies);
        }
    }
    let f0 = crossover_hz[0] as f64;
    let f1 = crossover_hz[1] as f64;
    let f2 = crossover_hz[2] as f64;
    if f1 < f0 * MIN_CROSSOVER_GAP_RATIO || f2 < f1 * MIN_CROSSOVER_GAP_RATIO {
        return Err(MultibandImagerError::InvalidCrossoverFrequencies);
    }
    Ok(())
}

fn validate_band_params(params: &BandParams) -> Result<(), MultibandImagerError> {
    validate_width(params.width)?;
    validate_pan(params.pan)?;
    validate_gain_db(params.gain_db)?;
    Ok(())
}

fn validate_width(width: f32) -> Result<(), MultibandImagerError> {
    if !width.is_finite() {
        return Err(MultibandImagerError::NonFiniteParameter);
    }
    if !(MIN_WIDTH..=MAX_WIDTH).contains(&width) {
        return Err(MultibandImagerError::InvalidWidth);
    }
    Ok(())
}

fn validate_pan(pan: f32) -> Result<(), MultibandImagerError> {
    if !pan.is_finite() {
        return Err(MultibandImagerError::NonFiniteParameter);
    }
    if !(MIN_PAN..=MAX_PAN).contains(&pan) {
        return Err(MultibandImagerError::InvalidPan);
    }
    Ok(())
}

fn validate_gain_db(gain_db: f32) -> Result<(), MultibandImagerError> {
    if !gain_db.is_finite() {
        return Err(MultibandImagerError::NonFiniteParameter);
    }
    if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(MultibandImagerError::InvalidGainDb);
    }
    Ok(())
}

fn validate_time_ms(value_ms: f32, min_ms: f32, max_ms: f32) -> Result<(), MultibandImagerError> {
    if !value_ms.is_finite() || !(min_ms..=max_ms).contains(&value_ms) {
        return Err(MultibandImagerError::InvalidTimeConstant);
    }
    Ok(())
}

fn validate_mono_maker(cutoff_hz: f32, sample_rate_hz: f32) -> Result<(), MultibandImagerError> {
    let max_hz = min_f64(
        MAX_MONO_MAKER_HZ as f64,
        sample_rate_hz as f64 * MAX_CROSSOVER_NYQUIST_RATIO,
    );
    if !cutoff_hz.is_finite() || cutoff_hz < MIN_MONO_MAKER_HZ || (cutoff_hz as f64) > max_hz {
        return Err(MultibandImagerError::InvalidMonoMakerFrequency);
    }
    Ok(())
}

#[inline]
fn time_ms_to_alpha(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = max_f64(1.0, time_ms * 0.001 * sample_rate_hz);
    let alpha = 1.0 - exp_f64(-1.0 / samples);
    alpha.clamp(1.0e-6, 1.0)
}

#[inline]
fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_input_f64(x: f32) -> (f64, u64) {
    if !x.is_finite() {
        return (0.0, 1);
    }
    let v = x as f64;
    if abs_f64(v) < DENORMAL_THRESHOLD_F64 {
        (0.0, 0)
    } else {
        (v, 0)
    }
}

#[inline]
fn sanitize_output_f64(x: f64) -> (f64, u64) {
    if !x.is_finite() {
        return (0.0, 1);
    }
    if x > DEFAULT_SAFE_LIMIT_ABS {
        return (DEFAULT_SAFE_LIMIT_ABS, 1);
    }
    if x < -DEFAULT_SAFE_LIMIT_ABS {
        return (-DEFAULT_SAFE_LIMIT_ABS, 1);
    }
    if abs_f64(x) < DENORMAL_THRESHOLD_F64 {
        (0.0, 0)
    } else {
        (x, 0)
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

#[inline]
fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(approx_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

#[inline]
fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let q = round_to_i64(angle * TWO_OVER_PI_F64);
    let r = angle - (q as f64) * HALF_PI_F64;
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0 + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 - r2 / 3_628_800.0))));
    match q.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k = round_to_i64(clamped * INV_LN_2_F64);
    let r = clamped - (k as f64) * LN_2_F64;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0 + r * (1.0 / 5_040.0 + r / 40_320.0)))))));
    if !(-1022..=1023).contains(&k) {
        return if k < 0 { 0.0 } else { f64::MAX };
    }
    let scale = f64::from_bits(((k + 1023) as u64) << 52);
    poly * scale
}

#[inline]
fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * LN_10_OVER_20_F64)
}

#[cfg(test)]
mod tests;
