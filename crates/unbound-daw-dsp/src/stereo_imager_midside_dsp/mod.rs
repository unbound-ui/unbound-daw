use core::fmt;

const BAND_COUNT: usize = 4;
const CROSSOVER_COUNT: usize = 3;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MIN_BAND_RATIO: f64 = 1.25;
const NYQUIST_SAFETY_RATIO: f64 = 0.45;
const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.5;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 12.0;
const MIN_PAN: f32 = -1.0;
const MAX_PAN: f32 = 1.0;
const MIN_LOW_MONO_CUTOFF_HZ: f32 = 20.0;
const MAX_LOW_MONO_CUTOFF_HZ: f32 = 500.0;
const MIN_LOW_MONO_AMOUNT: f32 = 0.0;
const MAX_LOW_MONO_AMOUNT: f32 = 1.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 200.0;
const MIN_METER_WINDOW_MS: f32 = 10.0;
const MAX_METER_WINDOW_MS: f32 = 2_000.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 12.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const EPSILON_ENERGY: f64 = 1.0e-24;
const FLOOR_DB: f32 = -120.0;
const CEIL_DB: f32 = 24.0;
const ANTI_PHASE_THRESHOLD: f32 = -0.2;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const FRAC_PI_2_F64: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4_F64: f64 = core::f64::consts::FRAC_PI_4;
const LN_10_F64: f64 = core::f64::consts::LN_10;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const INV_LN_10_F64: f64 = core::f64::consts::LOG10_E;
const SQRT_2_F64: f64 = core::f64::consts::SQRT_2;
const INV_SQRT_2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const DEFAULT_CROSSOVER_HZ: [f32; CROSSOVER_COUNT] = [120.0, 600.0, 4_000.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoImagerError {
    InvalidSampleRate,
    InvalidCrossoverFrequency(usize),
    NonMonotonicCrossover(usize),
    CrossoverNearNyquist(usize),
    InvalidBandWidth(usize),
    InvalidBandGainDb(usize),
    InvalidBandPan(usize),
    InvalidLowMonoCutoff,
    InvalidLowMonoAmount,
    InvalidSmoothingMs,
    InvalidMeterWindowMs,
    InvalidOutputGainDb,
    ChannelLengthMismatch { left_len: usize, right_len: usize },
}

impl StereoImagerError {
    pub fn as_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidCrossoverFrequency(_) => "分频点频率无效，必须大于等于 20 Hz 且为有限数值",
            Self::NonMonotonicCrossover(_) => "分频点必须严格递增，且相邻频段比值至少为 1.25",
            Self::CrossoverNearNyquist(_) => "分频点频率过高，不能超过采样率奈奎斯特频率的 90%",
            Self::InvalidBandWidth(_) => "频段立体声宽度无效，必须在 0.0 至 2.5 之间且为有限数值",
            Self::InvalidBandGainDb(_) => {
                "频段中/侧增益无效，必须在 -24.0 dB 至 +12.0 dB 之间且为有限数值"
            }
            Self::InvalidBandPan(_) => "频段声像平衡无效，必须在 -1.0 至 +1.0 之间且为有限数值",
            Self::InvalidLowMonoCutoff => {
                "低频单声道收敛截止频率无效，必须在 20 Hz 至 500 Hz 之间且为有限数值"
            }
            Self::InvalidLowMonoAmount => {
                "低频单声道收敛强度无效，必须在 0.0 至 1.0 之间且为有限数值"
            }
            Self::InvalidSmoothingMs => {
                "参数平滑时间无效，必须在 0.0 ms 至 200.0 ms 之间且为有限数值"
            }
            Self::InvalidMeterWindowMs => {
                "电平与相关性测量窗口无效，必须在 10.0 ms 至 2000.0 ms 之间且为有限数值"
            }
            Self::InvalidOutputGainDb => {
                "输出总增益无效，必须在 -24.0 dB 至 +12.0 dB 之间且为有限数值"
            }
            Self::ChannelLengthMismatch { .. } => "左右声道缓冲区长度不一致，无法执行分块处理",
        }
    }
}

impl fmt::Display for StereoImagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCrossoverFrequency(idx)
            | Self::NonMonotonicCrossover(idx)
            | Self::CrossoverNearNyquist(idx) => {
                write!(f, "{}（分频点索引 {}）", self.as_zh(), idx)
            }
            Self::InvalidBandWidth(idx)
            | Self::InvalidBandGainDb(idx)
            | Self::InvalidBandPan(idx) => {
                write!(f, "{}（频段索引 {}）", self.as_zh(), idx)
            }
            Self::ChannelLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "{}（左声道 {}，右声道 {}）",
                    self.as_zh(),
                    left_len,
                    right_len
                )
            }
            _ => f.write_str(self.as_zh()),
        }
    }
}

impl core::error::Error for StereoImagerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonoConvergenceMode {
    MidOnly,
    #[default]
    EllipticalFilter,
}

impl MonoConvergenceMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MidOnly => "纯中置衰减",
            Self::EllipticalFilter => "椭圆高通收敛",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandImagerParams {
    pub width: f32,
    pub mid_gain_db: f32,
    pub side_gain_db: f32,
    pub pan: f32,
    pub bypass: bool,
    pub solo: bool,
    pub solo_side: bool,
}

impl Default for BandImagerParams {
    fn default() -> Self {
        Self {
            width: 1.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            pan: 0.0,
            bypass: false,
            solo: false,
            solo_side: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LowMonoConfig {
    pub enabled: bool,
    pub cutoff_hz: f32,
    pub amount: f32,
    pub mode: MonoConvergenceMode,
}

impl Default for LowMonoConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            cutoff_hz: 120.0,
            amount: 1.0,
            mode: MonoConvergenceMode::EllipticalFilter,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoImagerConfig {
    pub sample_rate_hz: f32,
    pub crossover_hz: [f32; CROSSOVER_COUNT],
    pub bands: [BandImagerParams; BAND_COUNT],
    pub low_mono: LowMonoConfig,
    pub smoothing_ms: f32,
    pub meter_window_ms: f32,
    pub output_gain_db: f32,
    pub bypass: bool,
}

impl Default for StereoImagerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_hz: DEFAULT_CROSSOVER_HZ,
            bands: [BandImagerParams::default(); BAND_COUNT],
            low_mono: LowMonoConfig::default(),
            smoothing_ms: 8.0,
            meter_window_ms: 150.0,
            output_gain_db: 0.0,
            bypass: false,
        }
    }
}

impl StereoImagerConfig {
    pub fn validate(&self) -> Result<(), StereoImagerError> {
        let sr = f64::from(self.sample_rate_hz);
        if !sr.is_finite() || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sr) {
            return Err(StereoImagerError::InvalidSampleRate);
        }

        let max_allowed_hz = sr * NYQUIST_SAFETY_RATIO;
        let mut prev_hz = 0.0_f64;
        for (idx, &raw_hz) in self.crossover_hz.iter().enumerate() {
            let hz = f64::from(raw_hz);
            if !hz.is_finite() || hz < MIN_CROSSOVER_HZ {
                return Err(StereoImagerError::InvalidCrossoverFrequency(idx));
            }
            if hz > max_allowed_hz {
                return Err(StereoImagerError::CrossoverNearNyquist(idx));
            }
            if idx > 0 && hz < prev_hz * MIN_BAND_RATIO {
                return Err(StereoImagerError::NonMonotonicCrossover(idx));
            }
            prev_hz = hz;
        }

        for (idx, band) in self.bands.iter().enumerate() {
            if !band.width.is_finite() || !(MIN_WIDTH..=MAX_WIDTH).contains(&band.width) {
                return Err(StereoImagerError::InvalidBandWidth(idx));
            }
            if !band.mid_gain_db.is_finite()
                || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&band.mid_gain_db)
            {
                return Err(StereoImagerError::InvalidBandGainDb(idx));
            }
            if !band.side_gain_db.is_finite()
                || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&band.side_gain_db)
            {
                return Err(StereoImagerError::InvalidBandGainDb(idx));
            }
            if !band.pan.is_finite() || !(MIN_PAN..=MAX_PAN).contains(&band.pan) {
                return Err(StereoImagerError::InvalidBandPan(idx));
            }
        }

        let low_cutoff = f64::from(self.low_mono.cutoff_hz);
        if !low_cutoff.is_finite()
            || !(MIN_LOW_MONO_CUTOFF_HZ..=MAX_LOW_MONO_CUTOFF_HZ).contains(&self.low_mono.cutoff_hz)
            || low_cutoff > max_allowed_hz
        {
            return Err(StereoImagerError::InvalidLowMonoCutoff);
        }
        if !self.low_mono.amount.is_finite()
            || !(MIN_LOW_MONO_AMOUNT..=MAX_LOW_MONO_AMOUNT).contains(&self.low_mono.amount)
        {
            return Err(StereoImagerError::InvalidLowMonoAmount);
        }

        if !self.smoothing_ms.is_finite()
            || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&self.smoothing_ms)
        {
            return Err(StereoImagerError::InvalidSmoothingMs);
        }
        if !self.meter_window_ms.is_finite()
            || !(MIN_METER_WINDOW_MS..=MAX_METER_WINDOW_MS).contains(&self.meter_window_ms)
        {
            return Err(StereoImagerError::InvalidMeterWindowMs);
        }
        if !self.output_gain_db.is_finite()
            || !(MIN_OUTPUT_GAIN_DB..=MAX_OUTPUT_GAIN_DB).contains(&self.output_gain_db)
        {
            return Err(StereoImagerError::InvalidOutputGainDb);
        }

        Ok(())
    }

    pub fn band_count() -> usize {
        BAND_COUNT
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImagerTelemetry {
    pub correlation: f32,
    pub band_correlation: [f32; BAND_COUNT],
    pub band_peak_l: [f32; BAND_COUNT],
    pub band_peak_r: [f32; BAND_COUNT],
    pub mid_rms_db: f32,
    pub side_rms_db: f32,
    pub side_to_mid_db: f32,
    pub width_estimate: f32,
    pub mono_compatible: bool,
    pub anti_phase_frames: u64,
    pub processed_frames: u64,
    pub sanitized_samples: u64,
}

impl Default for ImagerTelemetry {
    fn default() -> Self {
        Self {
            correlation: 1.0,
            band_correlation: [1.0; BAND_COUNT],
            band_peak_l: [0.0; BAND_COUNT],
            band_peak_r: [0.0; BAND_COUNT],
            mid_rms_db: FLOOR_DB,
            side_rms_db: FLOOR_DB,
            side_to_mid_db: FLOOR_DB,
            width_estimate: 0.0,
            mono_compatible: true,
            anti_phase_frames: 0,
            processed_frames: 0,
            sanitized_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lp(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU_F64 * cutoff_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / SQRT_2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cos_w) * inv_a0;
        let b0 = 0.5 * b1;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn butterworth_hp(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU_F64 * cutoff_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / SQRT_2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 + cos_w) * inv_a0;
        let b1 = -(1.0 + cos_w) * inv_a0;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn allpass_lr4_match(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = TAU_F64 * cutoff_hz / sample_rate_hz;
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let alpha = sin_w / SQRT_2_F64;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 - alpha) * inv_a0;
        let b1 = (-2.0 * cos_w) * inv_a0;
        Self {
            b0,
            b1,
            b2: 1.0,
            a1: b1,
            a2: b0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4FilterPair {
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    ap_coeffs: BiquadCoeffs,
    lp_s1: BiquadState,
    lp_s2: BiquadState,
    hp_s1: BiquadState,
    hp_s2: BiquadState,
}

impl Lr4FilterPair {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            lp_coeffs: BiquadCoeffs::butterworth_lp(cutoff_hz, sample_rate_hz),
            hp_coeffs: BiquadCoeffs::butterworth_hp(cutoff_hz, sample_rate_hz),
            ap_coeffs: BiquadCoeffs::allpass_lr4_match(cutoff_hz, sample_rate_hz),
            lp_s1: BiquadState::default(),
            lp_s2: BiquadState::default(),
            hp_s1: BiquadState::default(),
            hp_s2: BiquadState::default(),
        }
    }

    fn update_coeffs(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.lp_coeffs = BiquadCoeffs::butterworth_lp(cutoff_hz, sample_rate_hz);
        self.hp_coeffs = BiquadCoeffs::butterworth_hp(cutoff_hz, sample_rate_hz);
        self.ap_coeffs = BiquadCoeffs::allpass_lr4_match(cutoff_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.lp_s1.reset();
        self.lp_s2.reset();
        self.hp_s1.reset();
        self.hp_s2.reset();
    }

    fn split(&mut self, input: f64) -> (f64, f64) {
        let lp = self
            .lp_s2
            .process(self.lp_s1.process(input, &self.lp_coeffs), &self.lp_coeffs);
        let hp = self
            .hp_s2
            .process(self.hp_s1.process(input, &self.hp_coeffs), &self.hp_coeffs);
        (lp, hp)
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelCrossover {
    split_mid: Lr4FilterPair,
    split_low: Lr4FilterPair,
    split_high: Lr4FilterPair,
    ap_low_half: BiquadState,
    ap_high_half: BiquadState,
}

impl ChannelCrossover {
    fn new(crossovers: [f32; CROSSOVER_COUNT], sample_rate_hz: f64) -> Self {
        Self {
            split_mid: Lr4FilterPair::new(f64::from(crossovers[1]), sample_rate_hz),
            split_low: Lr4FilterPair::new(f64::from(crossovers[0]), sample_rate_hz),
            split_high: Lr4FilterPair::new(f64::from(crossovers[2]), sample_rate_hz),
            ap_low_half: BiquadState::default(),
            ap_high_half: BiquadState::default(),
        }
    }

    fn update_coeffs(&mut self, crossovers: [f32; CROSSOVER_COUNT], sample_rate_hz: f64) {
        self.split_low
            .update_coeffs(f64::from(crossovers[0]), sample_rate_hz);
        self.split_mid
            .update_coeffs(f64::from(crossovers[1]), sample_rate_hz);
        self.split_high
            .update_coeffs(f64::from(crossovers[2]), sample_rate_hz);
    }

    fn reset(&mut self) {
        self.split_mid.reset();
        self.split_low.reset();
        self.split_high.reset();
        self.ap_low_half.reset();
        self.ap_high_half.reset();
    }

    fn split_4_bands(&mut self, input: f64) -> [f64; BAND_COUNT] {
        let (low_half, high_half) = self.split_mid.split(input);
        let ap_high_coeffs = self.split_high.ap_coeffs;
        let ap_low_coeffs = self.split_low.ap_coeffs;
        let aligned_low = self.ap_low_half.process(low_half, &ap_high_coeffs);
        let aligned_high = self.ap_high_half.process(high_half, &ap_low_coeffs);
        let (b0, b1) = self.split_low.split(aligned_low);
        let (b2, b3) = self.split_high.split(aligned_high);
        [b0, b1, b2, b3]
    }
}

#[derive(Debug, Clone, Copy)]
struct BandSmoother {
    width: f64,
    mid_gain: f64,
    side_gain: f64,
    pan_l: f64,
    pan_r: f64,
}

impl BandSmoother {
    fn from_params(params: &BandImagerParams) -> Self {
        let (pan_l, pan_r) = pan_gains(f64::from(params.pan));
        Self {
            width: f64::from(params.width),
            mid_gain: db_to_lin_f64(f64::from(params.mid_gain_db)),
            side_gain: db_to_lin_f64(f64::from(params.side_gain_db)),
            pan_l,
            pan_r,
        }
    }

    fn step(&mut self, target: &BandImagerParams, coeff: f64) {
        let target_width = f64::from(target.width);
        let target_mid = db_to_lin_f64(f64::from(target.mid_gain_db));
        let target_side = db_to_lin_f64(f64::from(target.side_gain_db));
        let (target_pan_l, target_pan_r) = pan_gains(f64::from(target.pan));
        self.width += (target_width - self.width) * coeff;
        self.mid_gain += (target_mid - self.mid_gain) * coeff;
        self.side_gain += (target_side - self.side_gain) * coeff;
        self.pan_l += (target_pan_l - self.pan_l) * coeff;
        self.pan_r += (target_pan_r - self.pan_r) * coeff;
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct CorrelationTracker {
    sum_ll: f64,
    sum_rr: f64,
    sum_lr: f64,
    sum_mm: f64,
    sum_ss: f64,
}

impl CorrelationTracker {
    fn reset(&mut self) {
        self.sum_ll = 0.0;
        self.sum_rr = 0.0;
        self.sum_lr = 0.0;
        self.sum_mm = 0.0;
        self.sum_ss = 0.0;
    }

    fn update(&mut self, left: f64, right: f64, coeff: f64) {
        let mid = 0.5 * (left + right);
        let side = 0.5 * (left - right);
        self.sum_ll += (left * left - self.sum_ll) * coeff;
        self.sum_rr += (right * right - self.sum_rr) * coeff;
        self.sum_lr += (left * right - self.sum_lr) * coeff;
        self.sum_mm += (mid * mid - self.sum_mm) * coeff;
        self.sum_ss += (side * side - self.sum_ss) * coeff;
    }

    fn correlation(&self) -> f32 {
        let denom = sqrt_f64(self.sum_ll * self.sum_rr);
        if denom <= EPSILON_ENERGY {
            return 1.0;
        }
        clamp_f64(self.sum_lr / denom, -1.0, 1.0) as f32
    }

    fn mid_rms_db(&self) -> f32 {
        energy_to_db(self.sum_mm)
    }

    fn side_rms_db(&self) -> f32 {
        energy_to_db(self.sum_ss)
    }

    fn width_estimate(&self) -> f32 {
        let m_rms = sqrt_f64(self.sum_mm.max(0.0));
        let s_rms = sqrt_f64(self.sum_ss.max(0.0));
        let total = m_rms + s_rms;
        if total <= EPSILON_ENERGY {
            return 0.0;
        }
        clamp_f64(s_rms / total, 0.0, 1.0) as f32
    }
}

#[derive(Debug, Clone)]
pub struct StereoImagerDsp {
    config: StereoImagerConfig,
    xo_left: ChannelCrossover,
    xo_right: ChannelCrossover,
    elliptical_hp_coeffs: BiquadCoeffs,
    elliptical_hp_s1: BiquadState,
    elliptical_hp_s2: BiquadState,
    smoothers: [BandSmoother; BAND_COUNT],
    low_mono_amount_smooth: f64,
    output_gain_smooth: f64,
    smooth_coeff: f64,
    meter_coeff: f64,
    overall_meter: CorrelationTracker,
    band_meters: [CorrelationTracker; BAND_COUNT],
    band_peak_l: [f64; BAND_COUNT],
    band_peak_r: [f64; BAND_COUNT],
    anti_phase_frames: u64,
    processed_frames: u64,
    sanitized_samples: u64,
}

impl StereoImagerDsp {
    pub fn new(config: StereoImagerConfig) -> Result<Self, StereoImagerError> {
        config.validate()?;
        let sr = f64::from(config.sample_rate_hz);
        let smooth_coeff = time_ms_to_coeff(f64::from(config.smoothing_ms), sr);
        let meter_coeff = time_ms_to_coeff(f64::from(config.meter_window_ms), sr);
        let elliptical_hp_coeffs =
            BiquadCoeffs::butterworth_hp(f64::from(config.low_mono.cutoff_hz), sr);
        let smoothers = [
            BandSmoother::from_params(&config.bands[0]),
            BandSmoother::from_params(&config.bands[1]),
            BandSmoother::from_params(&config.bands[2]),
            BandSmoother::from_params(&config.bands[3]),
        ];
        Ok(Self {
            xo_left: ChannelCrossover::new(config.crossover_hz, sr),
            xo_right: ChannelCrossover::new(config.crossover_hz, sr),
            elliptical_hp_coeffs,
            elliptical_hp_s1: BiquadState::default(),
            elliptical_hp_s2: BiquadState::default(),
            smoothers,
            low_mono_amount_smooth: if config.low_mono.enabled {
                f64::from(config.low_mono.amount)
            } else {
                0.0
            },
            output_gain_smooth: db_to_lin_f64(f64::from(config.output_gain_db)),
            smooth_coeff,
            meter_coeff,
            overall_meter: CorrelationTracker::default(),
            band_meters: [CorrelationTracker::default(); BAND_COUNT],
            band_peak_l: [0.0; BAND_COUNT],
            band_peak_r: [0.0; BAND_COUNT],
            anti_phase_frames: 0,
            processed_frames: 0,
            sanitized_samples: 0,
            config,
        })
    }

    pub fn config(&self) -> &StereoImagerConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: StereoImagerConfig) -> Result<(), StereoImagerError> {
        config.validate()?;
        let sr = f64::from(config.sample_rate_hz);
        self.xo_left.update_coeffs(config.crossover_hz, sr);
        self.xo_right.update_coeffs(config.crossover_hz, sr);
        self.elliptical_hp_coeffs =
            BiquadCoeffs::butterworth_hp(f64::from(config.low_mono.cutoff_hz), sr);
        self.smooth_coeff = time_ms_to_coeff(f64::from(config.smoothing_ms), sr);
        self.meter_coeff = time_ms_to_coeff(f64::from(config.meter_window_ms), sr);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.xo_left.reset();
        self.xo_right.reset();
        self.elliptical_hp_s1.reset();
        self.elliptical_hp_s2.reset();
        self.smoothers = [
            BandSmoother::from_params(&self.config.bands[0]),
            BandSmoother::from_params(&self.config.bands[1]),
            BandSmoother::from_params(&self.config.bands[2]),
            BandSmoother::from_params(&self.config.bands[3]),
        ];
        self.low_mono_amount_smooth = if self.config.low_mono.enabled {
            f64::from(self.config.low_mono.amount)
        } else {
            0.0
        };
        self.output_gain_smooth = db_to_lin_f64(f64::from(self.config.output_gain_db));
        self.overall_meter.reset();
        for meter in &mut self.band_meters {
            meter.reset();
        }
        self.band_peak_l = [0.0; BAND_COUNT];
        self.band_peak_r = [0.0; BAND_COUNT];
        self.anti_phase_frames = 0;
        self.processed_frames = 0;
        self.sanitized_samples = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = self.sanitize_input(left);
        let in_r = self.sanitize_input(right);
        self.processed_frames = self.processed_frames.saturating_add(1);

        let target_low_mono = if self.config.low_mono.enabled {
            f64::from(self.config.low_mono.amount)
        } else {
            0.0
        };
        self.low_mono_amount_smooth +=
            (target_low_mono - self.low_mono_amount_smooth) * self.smooth_coeff;
        let target_out_gain = db_to_lin_f64(f64::from(self.config.output_gain_db));
        self.output_gain_smooth += (target_out_gain - self.output_gain_smooth) * self.smooth_coeff;

        if self.config.bypass {
            self.overall_meter.update(in_l, in_r, self.meter_coeff);
            return (in_l as f32, in_r as f32);
        }

        let bands_l = self.xo_left.split_4_bands(in_l);
        let bands_r = self.xo_right.split_4_bands(in_r);

        let any_solo = self.config.bands.iter().any(|b| b.solo);
        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;

        for idx in 0..BAND_COUNT {
            let params = &self.config.bands[idx];
            self.smoothers[idx].step(params, self.smooth_coeff);
            let bl = bands_l[idx];
            let br = bands_r[idx];

            let (out_bl, out_br) = if any_solo && !params.solo {
                (0.0, 0.0)
            } else if params.bypass {
                (bl, br)
            } else {
                let s = &self.smoothers[idx];
                let mid = 0.5 * (bl + br) * s.mid_gain;
                let side = 0.5 * (bl - br) * s.side_gain * s.width;
                let l_ms = if params.solo_side { side } else { mid + side };
                let r_ms = if params.solo_side { -side } else { mid - side };
                (l_ms * s.pan_l, r_ms * s.pan_r)
            };

            self.band_meters[idx].update(out_bl, out_br, self.meter_coeff);
            let abs_l = abs_f64(out_bl);
            let abs_r = abs_f64(out_br);
            if abs_l > self.band_peak_l[idx] {
                self.band_peak_l[idx] = abs_l;
            }
            if abs_r > self.band_peak_r[idx] {
                self.band_peak_r[idx] = abs_r;
            }

            sum_l += out_bl;
            sum_r += out_br;
        }

        let (mono_l, mono_r) = self.apply_low_mono(sum_l, sum_r);
        let final_l = self.sanitize_output(mono_l * self.output_gain_smooth);
        let final_r = self.sanitize_output(mono_r * self.output_gain_smooth);

        self.overall_meter
            .update(final_l, final_r, self.meter_coeff);
        if self.overall_meter.correlation() < ANTI_PHASE_THRESHOLD {
            self.anti_phase_frames = self.anti_phase_frames.saturating_add(1);
        }

        (final_l as f32, final_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), StereoImagerError> {
        if left.len() != right.len() {
            return Err(StereoImagerError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> ImagerTelemetry {
        let mut band_correlation = [1.0_f32; BAND_COUNT];
        let mut band_peak_l = [0.0_f32; BAND_COUNT];
        let mut band_peak_r = [0.0_f32; BAND_COUNT];
        for idx in 0..BAND_COUNT {
            band_correlation[idx] = self.band_meters[idx].correlation();
            band_peak_l[idx] = self.band_peak_l[idx] as f32;
            band_peak_r[idx] = self.band_peak_r[idx] as f32;
        }
        let correlation = self.overall_meter.correlation();
        let mid_rms_db = self.overall_meter.mid_rms_db();
        let side_rms_db = self.overall_meter.side_rms_db();
        let side_to_mid_db = if mid_rms_db <= FLOOR_DB {
            FLOOR_DB
        } else {
            clamp_f64(
                f64::from(side_rms_db - mid_rms_db),
                f64::from(FLOOR_DB),
                f64::from(CEIL_DB),
            ) as f32
        };
        ImagerTelemetry {
            correlation,
            band_correlation,
            band_peak_l,
            band_peak_r,
            mid_rms_db,
            side_rms_db,
            side_to_mid_db,
            width_estimate: self.overall_meter.width_estimate(),
            mono_compatible: correlation >= 0.0,
            anti_phase_frames: self.anti_phase_frames,
            processed_frames: self.processed_frames,
            sanitized_samples: self.sanitized_samples,
        }
    }

    fn apply_low_mono(&mut self, left: f64, right: f64) -> (f64, f64) {
        let amount = clamp_f64(self.low_mono_amount_smooth, 0.0, 1.0);
        if amount <= 0.0 {
            return (left, right);
        }
        let mid = 0.5 * (left + right);
        let side = 0.5 * (left - right);
        let processed_side = match self.config.low_mono.mode {
            MonoConvergenceMode::MidOnly => side * (1.0 - amount),
            MonoConvergenceMode::EllipticalFilter => {
                let hp = self.elliptical_hp_s2.process(
                    self.elliptical_hp_s1
                        .process(side, &self.elliptical_hp_coeffs),
                    &self.elliptical_hp_coeffs,
                );
                side + (hp - side) * amount
            }
        };
        (mid + processed_side, mid - processed_side)
    }

    fn sanitize_input(&mut self, value: f32) -> f64 {
        let v = f64::from(value);
        if !v.is_finite() {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            return 0.0;
        }
        flush_denormal(v)
    }

    fn sanitize_output(&mut self, value: f64) -> f64 {
        if !value.is_finite() {
            self.sanitized_samples = self.sanitized_samples.saturating_add(1);
            return 0.0;
        }
        flush_denormal(value)
    }
}

fn pan_gains(pan: f64) -> (f64, f64) {
    let clamped = clamp_f64(pan, -1.0, 1.0);
    let angle = (clamped + 1.0) * FRAC_PI_4_F64;
    (cos_f64(angle) * SQRT_2_F64, sin_f64(angle) * SQRT_2_F64)
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    let samples = sample_rate_hz * (time_ms * 0.001);
    clamp_f64(1.0 - exp_f64(-1.0 / samples), 0.0, 1.0)
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let mut scaled = value;
    let mut scale = 1.0_f64;
    while scaled >= 4.0 {
        scaled *= 0.25;
        scale *= 2.0;
    }
    while scaled < 0.25 {
        scaled *= 4.0;
        scale *= 0.5;
    }
    let mut x = 0.5 * (1.0 + scaled);
    for _ in 0..8 {
        x = 0.5 * (x + scaled / x);
    }
    x * scale
}

fn wrap_pi(mut angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let turns = (angle / TAU_F64) as i64;
    angle -= (turns as f64) * TAU_F64;
    while angle > PI_F64 {
        angle -= TAU_F64;
    }
    while angle < -PI_F64 {
        angle += TAU_F64;
    }
    angle
}

fn sin_f64(angle: f64) -> f64 {
    let mut x = wrap_pi(angle);
    if x > FRAC_PI_2_F64 {
        x = PI_F64 - x;
    } else if x < -FRAC_PI_2_F64 {
        x = -PI_F64 - x;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    for n in 1..10 {
        let d = (2 * n) as f64;
        term *= -x2 / (d * (d + 1.0));
        sum += term;
    }
    sum
}

fn cos_f64(angle: f64) -> f64 {
    sin_f64(angle + FRAC_PI_2_F64)
}

fn exp_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return if value > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if value > 700.0 {
        return f64::MAX;
    }
    if value < -700.0 {
        return 0.0;
    }
    let k_float = value / LN_2_F64;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = value - (k as f64) * LN_2_F64;
    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    for n in 1..18 {
        term *= r / (n as f64);
        sum += term;
    }
    if k >= 0 {
        let mut scale = 1.0_f64;
        for _ in 0..k {
            scale *= 2.0;
        }
        sum * scale
    } else {
        let mut scale = 1.0_f64;
        for _ in 0..(-k) {
            scale *= 0.5;
        }
        sum * scale
    }
}

fn ln_f64(mut value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return -1.0e9;
    }
    let mut k = 0_i64;
    while value >= SQRT_2_F64 {
        value *= 0.5;
        k += 1;
    }
    while value < INV_SQRT_2_F64 {
        value *= 2.0;
        k -= 1;
    }
    let t = (value - 1.0) / (value + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    for n in 1..16 {
        term *= t2;
        sum += term / ((2 * n + 1) as f64);
    }
    2.0 * sum + (k as f64) * LN_2_F64
}

fn db_to_lin_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10_F64 / 20.0))
}

fn energy_to_db(energy: f64) -> f32 {
    if energy <= EPSILON_ENERGY {
        return FLOOR_DB;
    }
    let db = 10.0 * ln_f64(energy) * INV_LN_10_F64;
    clamp_f64(db, f64::from(FLOOR_DB), f64::from(CEIL_DB)) as f32
}

#[cfg(test)]
mod tests;
