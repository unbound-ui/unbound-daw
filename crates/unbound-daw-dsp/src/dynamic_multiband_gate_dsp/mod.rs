use core::error::Error;
use core::fmt;

const BAND_COUNT: usize = 3;
const CHANNEL_COUNT: usize = 2;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const LOG10_E_F64: f64 = core::f64::consts::LOG10_E;
const INV_SQRT_2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 20.0;
const MIN_CROSSOVER_RATIO: f32 = 1.25;
const MAX_NYQUIST_FRACTION: f32 = 0.45;

const MIN_THRESHOLD_DB: f32 = -90.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_HYSTERESIS_DB: f32 = 0.0;
const MAX_HYSTERESIS_DB: f32 = 24.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 12.0;
const MIN_RANGE_DB: f32 = -96.0;
const MAX_RANGE_DB: f32 = 0.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 500.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 2_000.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 5_000.0;
const MIN_MAKEUP_DB: f32 = -24.0;
const MAX_MAKEUP_DB: f32 = 24.0;
const MIN_RMS_WINDOW_MS: f32 = 1.0;
const MAX_RMS_WINDOW_MS: f32 = 200.0;

const FLOOR_DB: f64 = -120.0;
const FLOOR_LINEAR: f64 = 1.0e-6;
const DENORMAL_FLOOR_F64: f64 = 1.0e-30;
const DENORMAL_FLOOR_F32: f32 = 1.0e-25;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidCrossoverOrder,
    InvalidThreshold,
    InvalidHysteresis,
    InvalidRatio,
    InvalidKnee,
    InvalidRange,
    InvalidAttack,
    InvalidHold,
    InvalidRelease,
    InvalidMakeupGain,
    InvalidRmsWindow,
    ChannelLengthMismatch,
}

impl GateError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 Hz 至 384000 Hz 的有限范围内",
            Self::InvalidCrossoverFrequency => {
                "分频点频率无效，必须为有限数值且满足最低频率与奈奎斯特安全裕量"
            }
            Self::InvalidCrossoverOrder => {
                "分频点顺序无效，中高分频点必须至少高于低中分频点 1.25 倍"
            }
            Self::InvalidThreshold => "开启阈值无效，必须位于 -90 dB 至 0 dB 之间",
            Self::InvalidHysteresis => "滞回宽度无效，必须位于 0 dB 至 24 dB 之间",
            Self::InvalidRatio => "扩展比无效，必须位于 1.0 至 20.0 之间",
            Self::InvalidKnee => "软拐点宽度无效，必须位于 0 dB 至 12 dB 之间",
            Self::InvalidRange => "最大衰减量无效，必须位于 -96 dB 至 0 dB 之间",
            Self::InvalidAttack => "启动时间无效，必须位于 0.05 ms 至 500 ms 之间",
            Self::InvalidHold => "保持时间无效，必须位于 0 ms 至 2000 ms 之间",
            Self::InvalidRelease => "释放时间无效，必须位于 1 ms 至 5000 ms 之间",
            Self::InvalidMakeupGain => "补偿增益无效，必须位于 -24 dB 至 24 dB 之间",
            Self::InvalidRmsWindow => "均方根检测窗口无效，必须位于 1 ms 至 200 ms 之间",
            Self::ChannelLengthMismatch => "左右声道缓冲长度不一致，无法执行立体声块处理",
        }
    }
}

impl fmt::Display for GateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for GateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BandIndex {
    Low = 0,
    Mid = 1,
    High = 2,
}

impl BandIndex {
    fn as_usize(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Attack,
    Open,
    Hold,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverConfig {
    pub low_mid_hz: f32,
    pub mid_high_hz: f32,
}

impl CrossoverConfig {
    pub fn default_config() -> Self {
        Self {
            low_mid_hz: 200.0,
            mid_high_hz: 2_500.0,
        }
    }

    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), GateError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist_limit = sample_rate_hz * MAX_NYQUIST_FRACTION;
        if !self.low_mid_hz.is_finite()
            || !self.mid_high_hz.is_finite()
            || self.low_mid_hz < MIN_CROSSOVER_HZ
            || self.mid_high_hz > nyquist_limit
        {
            return Err(GateError::InvalidCrossoverFrequency);
        }
        if self.mid_high_hz < self.low_mid_hz * MIN_CROSSOVER_RATIO {
            return Err(GateError::InvalidCrossoverOrder);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandGateConfig {
    pub enabled: bool,
    pub solo: bool,
    pub open_threshold_db: f32,
    pub hysteresis_db: f32,
    pub ratio: f32,
    pub knee_db: f32,
    pub range_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub makeup_gain_db: f32,
    pub detector_mode: DetectorMode,
    pub rms_window_ms: f32,
}

impl BandGateConfig {
    pub fn default_for_band(band: BandIndex) -> Self {
        let (open_threshold_db, release_ms) = match band {
            BandIndex::Low => (-38.0, 140.0),
            BandIndex::Mid => (-42.0, 100.0),
            BandIndex::High => (-46.0, 80.0),
        };
        Self {
            enabled: true,
            solo: false,
            open_threshold_db,
            hysteresis_db: 4.0,
            ratio: 8.0,
            knee_db: 2.0,
            range_db: -60.0,
            attack_ms: 1.5,
            hold_ms: 25.0,
            release_ms,
            makeup_gain_db: 0.0,
            detector_mode: DetectorMode::Peak,
            rms_window_ms: 10.0,
        }
    }

    pub fn validate(&self) -> Result<(), GateError> {
        if !in_range_f32(self.open_threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(GateError::InvalidThreshold);
        }
        if !in_range_f32(self.hysteresis_db, MIN_HYSTERESIS_DB, MAX_HYSTERESIS_DB) {
            return Err(GateError::InvalidHysteresis);
        }
        if !in_range_f32(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(GateError::InvalidRatio);
        }
        if !in_range_f32(self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB) {
            return Err(GateError::InvalidKnee);
        }
        if !in_range_f32(self.range_db, MIN_RANGE_DB, MAX_RANGE_DB) {
            return Err(GateError::InvalidRange);
        }
        if !in_range_f32(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(GateError::InvalidAttack);
        }
        if !in_range_f32(self.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS) {
            return Err(GateError::InvalidHold);
        }
        if !in_range_f32(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(GateError::InvalidRelease);
        }
        if !in_range_f32(self.makeup_gain_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB) {
            return Err(GateError::InvalidMakeupGain);
        }
        if !in_range_f32(self.rms_window_ms, MIN_RMS_WINDOW_MS, MAX_RMS_WINDOW_MS) {
            return Err(GateError::InvalidRmsWindow);
        }
        Ok(())
    }

    pub fn close_threshold_db(&self) -> f32 {
        (self.open_threshold_db - self.hysteresis_db).max(MIN_THRESHOLD_DB - MAX_HYSTERESIS_DB)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandGateConfig {
    pub bypass: bool,
    pub stereo_link: bool,
    pub crossover: CrossoverConfig,
    pub bands: [BandGateConfig; BAND_COUNT],
}

impl MultibandGateConfig {
    pub fn default_config() -> Self {
        Self {
            bypass: false,
            stereo_link: true,
            crossover: CrossoverConfig::default_config(),
            bands: [
                BandGateConfig::default_for_band(BandIndex::Low),
                BandGateConfig::default_for_band(BandIndex::Mid),
                BandGateConfig::default_for_band(BandIndex::High),
            ],
        }
    }

    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), GateError> {
        self.crossover.validate(sample_rate_hz)?;
        for band in &self.bands {
            band.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTelemetry {
    pub envelope_db: f32,
    pub gain_reduction_db: f32,
    pub applied_gain_linear: f32,
    pub state: GateState,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandGateTelemetry {
    pub bands: [BandTelemetry; BAND_COUNT],
    pub output_peak_linear: f32,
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
    fn lowpass_butterworth(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI_F64 * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let k_over_q = k / INV_SQRT_2_F64;
        let norm = 1.0 / (1.0 + k_over_q + k2);
        let b0 = k2 * norm;
        Self {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k_over_q + k2) * norm,
        }
    }

    fn highpass_butterworth(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI_F64 * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let k_over_q = k / INV_SQRT_2_F64;
        let norm = 1.0 / (1.0 + k_over_q + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k_over_q + k2) * norm,
        }
    }

    fn allpass_lr4_match(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI_F64 * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let k_over_q = k / INV_SQRT_2_F64;
        let norm = 1.0 / (1.0 + k_over_q + k2);
        let a2 = (1.0 - k_over_q + k2) * norm;
        let a1 = 2.0 * (k2 - 1.0) * norm;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.coeffs.b0 * input + self.z1;
        self.z1 = self.coeffs.b1 * input - self.coeffs.a1 * out + self.z2;
        self.z2 = self.coeffs.b2 * input - self.coeffs.a2 * out;
        self.z1 = flush_denormal_f64(self.z1);
        self.z2 = flush_denormal_f64(self.z2);
        flush_denormal_f64(out)
    }
}

#[derive(Debug, Clone, Copy)]
struct ThreeBandLr4Crossover {
    low1_a: BiquadState,
    low1_b: BiquadState,
    high1_a: BiquadState,
    high1_b: BiquadState,
    low2_a: BiquadState,
    low2_b: BiquadState,
    high2_a: BiquadState,
    high2_b: BiquadState,
    low_align: BiquadState,
}

impl ThreeBandLr4Crossover {
    fn new(config: CrossoverConfig, sample_rate_hz: f32) -> Self {
        let fs = sample_rate_hz as f64;
        let f1 = config.low_mid_hz as f64;
        let f2 = config.mid_high_hz as f64;
        let lp1 = BiquadCoeffs::lowpass_butterworth(f1, fs);
        let hp1 = BiquadCoeffs::highpass_butterworth(f1, fs);
        let lp2 = BiquadCoeffs::lowpass_butterworth(f2, fs);
        let hp2 = BiquadCoeffs::highpass_butterworth(f2, fs);
        let ap2 = BiquadCoeffs::allpass_lr4_match(f2, fs);
        Self {
            low1_a: BiquadState::new(lp1),
            low1_b: BiquadState::new(lp1),
            high1_a: BiquadState::new(hp1),
            high1_b: BiquadState::new(hp1),
            low2_a: BiquadState::new(lp2),
            low2_b: BiquadState::new(lp2),
            high2_a: BiquadState::new(hp2),
            high2_b: BiquadState::new(hp2),
            low_align: BiquadState::new(ap2),
        }
    }

    fn update(&mut self, config: CrossoverConfig, sample_rate_hz: f32) {
        let fs = sample_rate_hz as f64;
        let f1 = config.low_mid_hz as f64;
        let f2 = config.mid_high_hz as f64;
        let lp1 = BiquadCoeffs::lowpass_butterworth(f1, fs);
        let hp1 = BiquadCoeffs::highpass_butterworth(f1, fs);
        let lp2 = BiquadCoeffs::lowpass_butterworth(f2, fs);
        let hp2 = BiquadCoeffs::highpass_butterworth(f2, fs);
        let ap2 = BiquadCoeffs::allpass_lr4_match(f2, fs);
        self.low1_a.set_coeffs(lp1);
        self.low1_b.set_coeffs(lp1);
        self.high1_a.set_coeffs(hp1);
        self.high1_b.set_coeffs(hp1);
        self.low2_a.set_coeffs(lp2);
        self.low2_b.set_coeffs(lp2);
        self.high2_a.set_coeffs(hp2);
        self.high2_b.set_coeffs(hp2);
        self.low_align.set_coeffs(ap2);
    }

    fn reset(&mut self) {
        self.low1_a.reset();
        self.low1_b.reset();
        self.high1_a.reset();
        self.high1_b.reset();
        self.low2_a.reset();
        self.low2_b.reset();
        self.high2_a.reset();
        self.high2_b.reset();
        self.low_align.reset();
    }

    fn split(&mut self, input: f64) -> [f64; BAND_COUNT] {
        let low_raw = self.low1_b.process(self.low1_a.process(input));
        let high_one = self.high1_b.process(self.high1_a.process(input));
        let low = self.low_align.process(low_raw);
        let mid = self.low2_b.process(self.low2_a.process(high_one));
        let high = self.high2_b.process(self.high2_a.process(high_one));
        [low, mid, high]
    }
}

#[derive(Debug, Clone, Copy)]
struct BandGateCoeffs {
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    hold_samples: u32,
    makeup_linear: f64,
    open_threshold_db: f64,
    close_threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    range_db: f64,
}

impl BandGateCoeffs {
    fn from_config(config: &BandGateConfig, sample_rate_hz: f32) -> Self {
        let fs = sample_rate_hz as f64;
        let hold_samples = round_to_u32((config.hold_ms as f64) * 0.001 * fs);
        Self {
            attack_coeff: one_pole_coeff(config.attack_ms as f64, fs),
            release_coeff: one_pole_coeff(config.release_ms as f64, fs),
            rms_coeff: one_pole_coeff(config.rms_window_ms as f64, fs),
            hold_samples,
            makeup_linear: pow10_f64((config.makeup_gain_db as f64) / 20.0),
            open_threshold_db: config.open_threshold_db as f64,
            close_threshold_db: config.close_threshold_db() as f64,
            ratio: config.ratio as f64,
            knee_db: config.knee_db as f64,
            range_db: config.range_db as f64,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BandGateState {
    coeffs: BandGateCoeffs,
    rms_power: f64,
    envelope_db: f64,
    current_gain_db: f64,
    hold_remaining: u32,
    state: GateState,
}

impl BandGateState {
    fn new(config: &BandGateConfig, sample_rate_hz: f32) -> Self {
        let coeffs = BandGateCoeffs::from_config(config, sample_rate_hz);
        Self {
            coeffs,
            rms_power: 0.0,
            envelope_db: FLOOR_DB,
            current_gain_db: coeffs.range_db,
            hold_remaining: 0,
            state: GateState::Closed,
        }
    }

    fn update_config(&mut self, config: &BandGateConfig, sample_rate_hz: f32) {
        self.coeffs = BandGateCoeffs::from_config(config, sample_rate_hz);
        if self.current_gain_db < self.coeffs.range_db {
            self.current_gain_db = self.coeffs.range_db;
        }
        if self.hold_remaining > self.coeffs.hold_samples {
            self.hold_remaining = self.coeffs.hold_samples;
        }
    }

    fn reset(&mut self) {
        self.rms_power = 0.0;
        self.envelope_db = FLOOR_DB;
        self.current_gain_db = self.coeffs.range_db;
        self.hold_remaining = 0;
        self.state = GateState::Closed;
    }

    fn compute_gain(&mut self, config: &BandGateConfig, detector_level: f64) -> f64 {
        let level = if detector_level.is_finite() {
            detector_level.max(0.0)
        } else {
            0.0
        };
        let detected_linear = match config.detector_mode {
            DetectorMode::Peak => level,
            DetectorMode::Rms => {
                let sq = level * level;
                self.rms_power =
                    self.coeffs.rms_coeff * self.rms_power + (1.0 - self.coeffs.rms_coeff) * sq;
                self.rms_power = flush_denormal_f64(self.rms_power);
                sqrt_f64(self.rms_power)
            }
        };
        let input_db = linear_to_db_safe(detected_linear);
        self.envelope_db = input_db;

        if !config.enabled {
            self.state = GateState::Open;
            self.current_gain_db = 0.0;
            self.hold_remaining = 0;
            return self.coeffs.makeup_linear;
        }

        let target_gain_db = self.step_hysteresis(input_db);
        let coeff = if target_gain_db > self.current_gain_db {
            self.coeffs.attack_coeff
        } else {
            self.coeffs.release_coeff
        };
        self.current_gain_db = coeff * self.current_gain_db + (1.0 - coeff) * target_gain_db;
        self.current_gain_db = self.current_gain_db.clamp(self.coeffs.range_db, 0.0);
        self.current_gain_db = flush_denormal_f64(self.current_gain_db);

        let linear_gr = pow10_f64(self.current_gain_db / 20.0);
        linear_gr * self.coeffs.makeup_linear
    }

    fn step_hysteresis(&mut self, input_db: f64) -> f64 {
        let open_th = self.coeffs.open_threshold_db;
        let close_th = self.coeffs.close_threshold_db;

        match self.state {
            GateState::Closed => {
                if input_db >= open_th {
                    self.state = GateState::Attack;
                    self.hold_remaining = self.coeffs.hold_samples;
                    0.0
                } else {
                    expander_gain_db(
                        input_db,
                        close_th,
                        self.coeffs.ratio,
                        self.coeffs.knee_db,
                        self.coeffs.range_db,
                    )
                }
            }
            GateState::Attack => {
                if input_db < close_th {
                    if self.coeffs.hold_samples > 0 {
                        self.state = GateState::Hold;
                        self.hold_remaining = self.coeffs.hold_samples;
                        0.0
                    } else {
                        self.state = GateState::Release;
                        expander_gain_db(
                            input_db,
                            close_th,
                            self.coeffs.ratio,
                            self.coeffs.knee_db,
                            self.coeffs.range_db,
                        )
                    }
                } else if self.current_gain_db >= -0.05 {
                    self.state = GateState::Open;
                    0.0
                } else {
                    0.0
                }
            }
            GateState::Open => {
                if input_db < close_th {
                    if self.coeffs.hold_samples > 0 {
                        self.state = GateState::Hold;
                        self.hold_remaining = self.coeffs.hold_samples;
                        0.0
                    } else {
                        self.state = GateState::Release;
                        expander_gain_db(
                            input_db,
                            close_th,
                            self.coeffs.ratio,
                            self.coeffs.knee_db,
                            self.coeffs.range_db,
                        )
                    }
                } else {
                    0.0
                }
            }
            GateState::Hold => {
                if input_db >= open_th {
                    self.state = GateState::Open;
                    self.hold_remaining = self.coeffs.hold_samples;
                    0.0
                } else if self.hold_remaining > 0 {
                    self.hold_remaining -= 1;
                    0.0
                } else {
                    self.state = GateState::Release;
                    expander_gain_db(
                        input_db,
                        close_th,
                        self.coeffs.ratio,
                        self.coeffs.knee_db,
                        self.coeffs.range_db,
                    )
                }
            }
            GateState::Release => {
                if input_db >= open_th {
                    self.state = GateState::Attack;
                    self.hold_remaining = self.coeffs.hold_samples;
                    0.0
                } else {
                    let target = expander_gain_db(
                        input_db,
                        close_th,
                        self.coeffs.ratio,
                        self.coeffs.knee_db,
                        self.coeffs.range_db,
                    );
                    if abs_f64(self.current_gain_db - self.coeffs.range_db) <= 0.1
                        && target <= self.coeffs.range_db + 0.1
                    {
                        self.state = GateState::Closed;
                    }
                    target
                }
            }
        }
    }

    fn telemetry(&self, config: &BandGateConfig) -> BandTelemetry {
        let applied_gain = if config.enabled {
            pow10_f64(self.current_gain_db / 20.0) * self.coeffs.makeup_linear
        } else {
            self.coeffs.makeup_linear
        };
        BandTelemetry {
            envelope_db: self.envelope_db as f32,
            gain_reduction_db: self.current_gain_db as f32,
            applied_gain_linear: applied_gain as f32,
            state: self.state,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DynamicMultibandGateDsp {
    sample_rate_hz: f32,
    config: MultibandGateConfig,
    crossovers: [ThreeBandLr4Crossover; CHANNEL_COUNT],
    gates: [[BandGateState; BAND_COUNT]; CHANNEL_COUNT],
    output_peak_linear: f32,
}

impl DynamicMultibandGateDsp {
    pub fn new(sample_rate_hz: f32, config: MultibandGateConfig) -> Result<Self, GateError> {
        config.validate(sample_rate_hz)?;
        let crossover_l = ThreeBandLr4Crossover::new(config.crossover, sample_rate_hz);
        let crossover_r = ThreeBandLr4Crossover::new(config.crossover, sample_rate_hz);
        let gates_l = [
            BandGateState::new(&config.bands[0], sample_rate_hz),
            BandGateState::new(&config.bands[1], sample_rate_hz),
            BandGateState::new(&config.bands[2], sample_rate_hz),
        ];
        let gates_r = [
            BandGateState::new(&config.bands[0], sample_rate_hz),
            BandGateState::new(&config.bands[1], sample_rate_hz),
            BandGateState::new(&config.bands[2], sample_rate_hz),
        ];
        Ok(Self {
            sample_rate_hz,
            config,
            crossovers: [crossover_l, crossover_r],
            gates: [gates_l, gates_r],
            output_peak_linear: 0.0,
        })
    }

    pub fn default_for_sample_rate(sample_rate_hz: f32) -> Result<Self, GateError> {
        Self::new(sample_rate_hz, MultibandGateConfig::default_config())
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn config(&self) -> &MultibandGateConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: MultibandGateConfig) -> Result<(), GateError> {
        config.validate(self.sample_rate_hz)?;
        self.config = config;
        for ch in 0..CHANNEL_COUNT {
            self.crossovers[ch].update(config.crossover, self.sample_rate_hz);
            for band in 0..BAND_COUNT {
                self.gates[ch][band].update_config(&config.bands[band], self.sample_rate_hz);
            }
        }
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), GateError> {
        self.config.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        for ch in 0..CHANNEL_COUNT {
            self.crossovers[ch].update(self.config.crossover, sample_rate_hz);
            for band in 0..BAND_COUNT {
                self.gates[ch][band].update_config(&self.config.bands[band], sample_rate_hz);
            }
        }
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band: BandIndex,
        band_config: BandGateConfig,
    ) -> Result<(), GateError> {
        band_config.validate()?;
        let idx = band.as_usize();
        self.config.bands[idx] = band_config;
        for ch in 0..CHANNEL_COUNT {
            self.gates[ch][idx].update_config(&band_config, self.sample_rate_hz);
        }
        Ok(())
    }

    pub fn set_crossover(&mut self, crossover: CrossoverConfig) -> Result<(), GateError> {
        crossover.validate(self.sample_rate_hz)?;
        self.config.crossover = crossover;
        for ch in 0..CHANNEL_COUNT {
            self.crossovers[ch].update(crossover, self.sample_rate_hz);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        for ch in 0..CHANNEL_COUNT {
            self.crossovers[ch].reset();
            for band in 0..BAND_COUNT {
                self.gates[ch][band].reset();
            }
        }
        self.output_peak_linear = 0.0;
    }

    pub fn process_sample(&mut self, sample: f32) -> f32 {
        let clean = sanitize_sample_f32(sample);
        if self.config.bypass {
            self.record_peak(clean);
            return clean;
        }
        let bands = self.crossovers[0].split(clean as f64);
        let any_solo = self.any_band_solo();
        let mut sum = 0.0;
        for idx in 0..BAND_COUNT {
            let gain =
                self.gates[0][idx].compute_gain(&self.config.bands[idx], abs_f64(bands[idx]));
            if !any_solo || self.config.bands[idx].solo {
                sum += bands[idx] * gain;
            }
        }
        let out = flush_denormal_f32(sum as f32);
        self.record_peak(out);
        out
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = sanitize_sample_f32(left);
        let clean_r = sanitize_sample_f32(right);
        if self.config.bypass {
            self.record_peak(clean_l.abs().max(clean_r.abs()));
            return (clean_l, clean_r);
        }
        let bands_l = self.crossovers[0].split(clean_l as f64);
        let bands_r = self.crossovers[1].split(clean_r as f64);
        let any_solo = self.any_band_solo();
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        for idx in 0..BAND_COUNT {
            let cfg = &self.config.bands[idx];
            let (gain_l, gain_r) = if self.config.stereo_link {
                let linked_level = abs_f64(bands_l[idx]).max(abs_f64(bands_r[idx]));
                let g = self.gates[0][idx].compute_gain(cfg, linked_level);
                self.gates[1][idx].current_gain_db = self.gates[0][idx].current_gain_db;
                self.gates[1][idx].envelope_db = self.gates[0][idx].envelope_db;
                self.gates[1][idx].state = self.gates[0][idx].state;
                (g, g)
            } else {
                let gl = self.gates[0][idx].compute_gain(cfg, abs_f64(bands_l[idx]));
                let gr = self.gates[1][idx].compute_gain(cfg, abs_f64(bands_r[idx]));
                (gl, gr)
            };
            if !any_solo || cfg.solo {
                sum_l += bands_l[idx] * gain_l;
                sum_r += bands_r[idx] * gain_r;
            }
        }
        let out_l = flush_denormal_f32(sum_l as f32);
        let out_r = flush_denormal_f32(sum_r as f32);
        self.record_peak(out_l.abs().max(out_r.abs()));
        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), GateError> {
        if left.len() != right.len() {
            return Err(GateError::ChannelLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> MultibandGateTelemetry {
        MultibandGateTelemetry {
            bands: [
                self.gates[0][0].telemetry(&self.config.bands[0]),
                self.gates[0][1].telemetry(&self.config.bands[1]),
                self.gates[0][2].telemetry(&self.config.bands[2]),
            ],
            output_peak_linear: self.output_peak_linear,
        }
    }

    fn any_band_solo(&self) -> bool {
        self.config.bands[0].solo || self.config.bands[1].solo || self.config.bands[2].solo
    }

    fn record_peak(&mut self, sample: f32) {
        let level = abs_f32(sample);
        if level > self.output_peak_linear {
            self.output_peak_linear = level;
        } else {
            self.output_peak_linear *= 0.9995;
            self.output_peak_linear = flush_denormal_f32(self.output_peak_linear);
        }
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), GateError> {
    if !in_range_f32(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
        return Err(GateError::InvalidSampleRate);
    }
    Ok(())
}

fn in_range_f32(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn sanitize_sample_f32(sample: f32) -> f32 {
    if sample.is_finite() {
        flush_denormal_f32(sample)
    } else {
        0.0
    }
}

fn expander_gain_db(
    input_db: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    range_db: f64,
) -> f64 {
    let slope = ratio - 1.0;
    if slope <= 0.0 {
        return 0.0;
    }
    let delta = input_db - threshold_db;
    let raw_gr = if knee_db > 0.0 {
        let half_knee = 0.5 * knee_db;
        if delta >= half_knee {
            0.0
        } else if delta <= -half_knee {
            slope * delta
        } else {
            let x = half_knee - delta;
            -slope * (x * x) / (2.0 * knee_db)
        }
    } else if delta >= 0.0 {
        0.0
    } else {
        slope * delta
    };
    raw_gr.clamp(range_db, 0.0)
}

fn one_pole_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 0.001 {
        0.0
    } else {
        exp_f64(-1.0 / samples).clamp(0.0, 0.999_999)
    }
}

fn round_to_u32(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        0
    } else if value >= (u32::MAX as f64) {
        u32::MAX
    } else {
        (value + 0.5) as u32
    }
}

fn linear_to_db_safe(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= FLOOR_LINEAR {
        FLOOR_DB
    } else {
        (20.0 * log10_f64(linear)).max(FLOOR_DB)
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal_f32(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        x
    }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut v = x;
    let mut scale = 1.0;
    while v > 4.0 {
        v *= 0.25;
        scale *= 2.0;
    }
    while v < 0.25 {
        v *= 4.0;
        scale *= 0.5;
    }
    let mut g = 0.5 * (v + 1.0);
    for _ in 0..8 {
        g = 0.5 * (g + v / g);
    }
    g * scale
}

fn sin_cos_f64(radians: f64) -> (f64, f64) {
    if !radians.is_finite() {
        return (0.0, 1.0);
    }
    let turns = (radians / TAU_F64) as i64;
    let mut x = radians - (turns as f64) * TAU_F64;
    if x > PI_F64 {
        x -= TAU_F64;
    } else if x < -PI_F64 {
        x += TAU_F64;
    }
    let mut sign_cos = 1.0;
    if x > HALF_PI_F64 {
        x = PI_F64 - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI_F64 {
        x = -PI_F64 - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let mut s = x;
    let mut s_term = x;
    let mut c = 1.0;
    let mut c_term = 1.0;
    for n in 1..=7 {
        let nf = (2 * n) as f64;
        c_term *= -x2 / ((nf - 1.0) * nf);
        c += c_term;
        s_term *= -x2 / (nf * (nf + 1.0));
        s += s_term;
    }
    (s, c * sign_cos)
}

fn tan_f64(radians: f64) -> f64 {
    let (s, c) = sin_cos_f64(radians);
    if abs_f64(c) < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let k_f = x / LN2_F64;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i64
    } else {
        (k_f - 0.5) as i64
    };
    let r = x - (k as f64) * LN2_F64;
    let mut sum = 1.0;
    let mut term = 1.0;
    for n in 1..=14 {
        term *= r / (n as f64);
        sum += term;
    }
    let biased = (k + 1023).clamp(1, 2046) as u64;
    let pow2 = f64::from_bits(biased << 52);
    sum * pow2
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return FLOOR_DB;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i64) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut acc = y;
    for k in 1..=9 {
        term *= y2;
        acc += term / ((2 * k + 1) as f64);
    }
    2.0 * acc + (e as f64) * LN2_F64
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E_F64
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10_F64)
}

#[cfg(test)]
mod tests;
