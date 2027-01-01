use core::error::Error;
use core::fmt;

const BAND_COUNT: usize = 3;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const PI: f64 = core::f64::consts::PI;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const DENORMAL_FLOOR_F32: f32 = 1.0e-20;
const DENORMAL_FLOOR_F64: f64 = 1.0e-30;
const MIN_LEVEL_LINEAR: f64 = 1.0e-12;
const MIN_DB: f64 = -240.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 20.0;
const MAX_CROSSOVER_RATIO: f32 = 0.45;
const MIN_CROSSOVER_SPREAD: f32 = 1.25;
const MIN_THRESHOLD_DB: f32 = -80.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_HYSTERESIS_DB: f32 = 0.0;
const MAX_HYSTERESIS_DB: f32 = 24.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 100.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 250.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 2_000.0;
const MIN_RELEASE_MS: f32 = 5.0;
const MAX_RELEASE_MS: f32 = 5_000.0;
const MIN_RANGE_DB: f32 = -96.0;
const MAX_RANGE_DB: f32 = 0.0;
const MIN_MAKEUP_GAIN_DB: f32 = -24.0;
const MAX_MAKEUP_GAIN_DB: f32 = 24.0;
const MIN_RMS_WINDOW_MS: f32 = 1.0;
const MAX_RMS_WINDOW_MS: f32 = 200.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Opening,
    Open,
    Holding,
    Closing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MultibandGateExpanderError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidCrossoverOrder,
    InvalidBandIndex,
    InvalidThreshold,
    InvalidHysteresis,
    InvalidRatio,
    InvalidAttackTime,
    InvalidHoldTime,
    InvalidReleaseTime,
    InvalidRange,
    InvalidMakeupGain,
    InvalidStereoLink,
    InvalidRmsWindow,
    InvalidDryWet,
    InvalidOutputGain,
    BufferLengthMismatch,
    OddInterleavedLength,
}

impl MultibandGateExpanderError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 384000 Hz 之间的有限值",
            Self::InvalidCrossoverFrequency => {
                "分频频率无效，必须为有限值且位于 20 Hz 至采样率的 0.45 倍之间"
            }
            Self::InvalidCrossoverOrder => {
                "高低分频点顺序无效，高频分频点必须至少高于低频分频点的 1.25 倍"
            }
            Self::InvalidBandIndex => "频段索引越界，仅支持低、中、高三个频段（0..3）",
            Self::InvalidThreshold => "门限参数无效，必须为 -80.0 至 0.0 dB 之间的有限值",
            Self::InvalidHysteresis => "滞后回差无效，必须为 0.0 至 24.0 dB 之间的有限值",
            Self::InvalidRatio => "扩展比无效，必须为 1.0 至 100.0 之间的有限值",
            Self::InvalidAttackTime => "启动时间无效，必须为 0.05 至 250.0 ms 之间的有限值",
            Self::InvalidHoldTime => "保持时间无效，必须为 0.0 至 2000.0 ms 之间的有限值",
            Self::InvalidReleaseTime => "释放时间无效，必须为 5.0 至 5000.0 ms 之间的有限值",
            Self::InvalidRange => "最大衰减深度无效，必须为 -96.0 至 0.0 dB 之间的有限值",
            Self::InvalidMakeupGain => "频段补偿增益无效，必须为 -24.0 至 24.0 dB 之间的有限值",
            Self::InvalidStereoLink => "立体声联动系数无效，必须为 0.0 至 1.0 之间的有限值",
            Self::InvalidRmsWindow => "均方根检波窗口无效，必须为 1.0 至 200.0 ms 之间的有限值",
            Self::InvalidDryWet => "干湿混合比无效，必须为 0.0 至 1.0 之间的有限值",
            Self::InvalidOutputGain => "总输出增益无效，必须为 -24.0 至 24.0 dB 之间的有限值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for MultibandGateExpanderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for MultibandGateExpanderError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandConfig {
    pub enabled: bool,
    pub solo: bool,
    pub threshold_db: f32,
    pub hysteresis_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub range_db: f32,
    pub makeup_gain_db: f32,
}

impl BandConfig {
    pub fn new_low() -> Self {
        Self {
            enabled: true,
            solo: false,
            threshold_db: -42.0,
            hysteresis_db: 3.0,
            ratio: 6.0,
            attack_ms: 2.0,
            hold_ms: 40.0,
            release_ms: 140.0,
            range_db: -36.0,
            makeup_gain_db: 0.0,
        }
    }

    pub fn new_mid() -> Self {
        Self {
            enabled: true,
            solo: false,
            threshold_db: -45.0,
            hysteresis_db: 3.0,
            ratio: 8.0,
            attack_ms: 1.0,
            hold_ms: 30.0,
            release_ms: 110.0,
            range_db: -42.0,
            makeup_gain_db: 0.0,
        }
    }

    pub fn new_high() -> Self {
        Self {
            enabled: true,
            solo: false,
            threshold_db: -48.0,
            hysteresis_db: 4.0,
            ratio: 10.0,
            attack_ms: 0.5,
            hold_ms: 25.0,
            release_ms: 90.0,
            range_db: -48.0,
            makeup_gain_db: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), MultibandGateExpanderError> {
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(MultibandGateExpanderError::InvalidThreshold);
        }
        if !self.hysteresis_db.is_finite()
            || self.hysteresis_db < MIN_HYSTERESIS_DB
            || self.hysteresis_db > MAX_HYSTERESIS_DB
        {
            return Err(MultibandGateExpanderError::InvalidHysteresis);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(MultibandGateExpanderError::InvalidRatio);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(MultibandGateExpanderError::InvalidAttackTime);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(MultibandGateExpanderError::InvalidHoldTime);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(MultibandGateExpanderError::InvalidReleaseTime);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(MultibandGateExpanderError::InvalidRange);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < MIN_MAKEUP_GAIN_DB
            || self.makeup_gain_db > MAX_MAKEUP_GAIN_DB
        {
            return Err(MultibandGateExpanderError::InvalidMakeupGain);
        }
        Ok(())
    }
}

impl Default for BandConfig {
    fn default() -> Self {
        Self::new_mid()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandGateExpanderConfig {
    pub sample_rate_hz: f32,
    pub low_crossover_hz: f32,
    pub high_crossover_hz: f32,
    pub stereo_link: f32,
    pub detection_mode: DetectionMode,
    pub rms_window_ms: f32,
    pub dry_wet: f32,
    pub output_gain_db: f32,
    pub bypass: bool,
    pub bands: [BandConfig; BAND_COUNT],
}

impl MultibandGateExpanderConfig {
    pub fn validate(&self) -> Result<(), MultibandGateExpanderError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MultibandGateExpanderError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * MAX_CROSSOVER_RATIO;
        if !self.low_crossover_hz.is_finite()
            || self.low_crossover_hz < MIN_CROSSOVER_HZ
            || self.low_crossover_hz > max_freq
        {
            return Err(MultibandGateExpanderError::InvalidCrossoverFrequency);
        }
        if !self.high_crossover_hz.is_finite()
            || self.high_crossover_hz < MIN_CROSSOVER_HZ
            || self.high_crossover_hz > max_freq
        {
            return Err(MultibandGateExpanderError::InvalidCrossoverFrequency);
        }
        if self.high_crossover_hz < self.low_crossover_hz * MIN_CROSSOVER_SPREAD {
            return Err(MultibandGateExpanderError::InvalidCrossoverOrder);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(MultibandGateExpanderError::InvalidStereoLink);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(MultibandGateExpanderError::InvalidRmsWindow);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(MultibandGateExpanderError::InvalidDryWet);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(MultibandGateExpanderError::InvalidOutputGain);
        }
        for band in &self.bands {
            band.validate()?;
        }
        Ok(())
    }
}

impl Default for MultibandGateExpanderConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            low_crossover_hz: 200.0,
            high_crossover_hz: 3_200.0,
            stereo_link: 1.0,
            detection_mode: DetectionMode::Hybrid,
            rms_window_ms: 10.0,
            dry_wet: 1.0,
            output_gain_db: 0.0,
            bypass: false,
            bands: [
                BandConfig::new_low(),
                BandConfig::new_mid(),
                BandConfig::new_high(),
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandTelemetry {
    pub gain_reduction_db_left: f32,
    pub gain_reduction_db_right: f32,
    pub gate_state_left: GateState,
    pub gate_state_right: GateState,
    pub detector_level_db_left: f32,
    pub detector_level_db_right: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandGateExpanderTelemetry {
    pub bands: [BandTelemetry; BAND_COUNT],
    pub denormals_flushed: u64,
    pub non_finite_sanitized: u64,
    pub processed_frames: u64,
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
    fn lowpass_butterworth(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let k = tan_f64(PI * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k / FRAC_1_SQRT_2 + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k / FRAC_1_SQRT_2 + k2) * norm,
        }
    }

    fn highpass_butterworth(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let k = tan_f64(PI * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k / FRAC_1_SQRT_2 + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k / FRAC_1_SQRT_2 + k2) * norm,
        }
    }

    fn allpass_second_order(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let k = tan_f64(PI * freq_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k / FRAC_1_SQRT_2 + k2);
        let a1 = 2.0 * (k2 - 1.0) * norm;
        let a2 = (1.0 - k / FRAC_1_SQRT_2 + k2) * norm;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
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

    fn process(&mut self, input: f64, c: BiquadCoeffs, denormals: &mut u64) -> f64 {
        let output = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * output + self.z2;
        let next_z2 = c.b2 * input - c.a2 * output;
        self.z1 = flush_denormal_f64(next_z1, denormals);
        self.z2 = flush_denormal_f64(next_z2, denormals);
        flush_denormal_f64(output, denormals)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Lr4StageState {
    s1: BiquadState,
    s2: BiquadState,
}

impl Lr4StageState {
    fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }

    fn process(&mut self, input: f64, c: BiquadCoeffs, denormals: &mut u64) -> f64 {
        let mid = self.s1.process(input, c, denormals);
        self.s2.process(mid, c, denormals)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelCrossoverState {
    low_split_lp: Lr4StageState,
    low_split_hp: Lr4StageState,
    low_allpass: BiquadState,
    high_split_lp: Lr4StageState,
    high_split_hp: Lr4StageState,
}

impl ChannelCrossoverState {
    fn reset(&mut self) {
        self.low_split_lp.reset();
        self.low_split_hp.reset();
        self.low_allpass.reset();
        self.high_split_lp.reset();
        self.high_split_hp.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct CrossoverCoeffs {
    low_lp: BiquadCoeffs,
    low_hp: BiquadCoeffs,
    high_lp: BiquadCoeffs,
    high_hp: BiquadCoeffs,
    low_ap: BiquadCoeffs,
}

impl CrossoverCoeffs {
    fn from_config(sample_rate_hz: f64, low_hz: f64, high_hz: f64) -> Self {
        Self {
            low_lp: BiquadCoeffs::lowpass_butterworth(sample_rate_hz, low_hz),
            low_hp: BiquadCoeffs::highpass_butterworth(sample_rate_hz, low_hz),
            high_lp: BiquadCoeffs::lowpass_butterworth(sample_rate_hz, high_hz),
            high_hp: BiquadCoeffs::highpass_butterworth(sample_rate_hz, high_hz),
            low_ap: BiquadCoeffs::allpass_second_order(sample_rate_hz, high_hz),
        }
    }

    fn split(
        self,
        input: f64,
        state: &mut ChannelCrossoverState,
        denormals: &mut u64,
    ) -> [f64; BAND_COUNT] {
        let low_raw = state.low_split_lp.process(input, self.low_lp, denormals);
        let low = state.low_allpass.process(low_raw, self.low_ap, denormals);
        let upper = state.low_split_hp.process(input, self.low_hp, denormals);
        let mid = state.high_split_lp.process(upper, self.high_lp, denormals);
        let high = state.high_split_hp.process(upper, self.high_hp, denormals);
        [low, mid, high]
    }
}

#[derive(Debug, Clone, Copy)]
struct BandCoeffs {
    attack_coeff: f64,
    release_coeff: f64,
    hold_samples: u32,
    threshold_db: f64,
    close_threshold_db: f64,
    expansion_slope: f64,
    range_db: f64,
    makeup_linear: f64,
}

impl BandCoeffs {
    fn from_config(cfg: BandConfig, sample_rate_hz: f64) -> Self {
        let attack_coeff = time_ms_to_coeff(cfg.attack_ms as f64, sample_rate_hz);
        let release_coeff = time_ms_to_coeff(cfg.release_ms as f64, sample_rate_hz);
        let hold_raw = (cfg.hold_ms as f64) * sample_rate_hz * 0.001;
        let hold_samples = if hold_raw <= 0.0 {
            0
        } else {
            let rounded = hold_raw + 0.5;
            if rounded >= u32::MAX as f64 {
                u32::MAX
            } else {
                rounded as u32
            }
        };
        let threshold_db = cfg.threshold_db as f64;
        let close_threshold_db = threshold_db - (cfg.hysteresis_db as f64);
        let ratio = cfg.ratio as f64;
        let expansion_slope = 1.0 - (1.0 / ratio);
        Self {
            attack_coeff,
            release_coeff,
            hold_samples,
            threshold_db,
            close_threshold_db,
            expansion_slope,
            range_db: cfg.range_db as f64,
            makeup_linear: db_to_linear_f64(cfg.makeup_gain_db as f64),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BandRuntime {
    peak_left: f64,
    peak_right: f64,
    rms_sq_left: f64,
    rms_sq_right: f64,
    gain_left: f64,
    gain_right: f64,
    hold_left: u32,
    hold_right: u32,
    state_left: GateState,
    state_right: GateState,
    level_db_left: f64,
    level_db_right: f64,
    coeffs: BandCoeffs,
}

impl BandRuntime {
    fn new(cfg: BandConfig, sample_rate_hz: f64) -> Self {
        let coeffs = BandCoeffs::from_config(cfg, sample_rate_hz);
        let initial_gain = db_to_linear_f64(coeffs.range_db);
        Self {
            peak_left: 0.0,
            peak_right: 0.0,
            rms_sq_left: 0.0,
            rms_sq_right: 0.0,
            gain_left: initial_gain,
            gain_right: initial_gain,
            hold_left: 0,
            hold_right: 0,
            state_left: GateState::Closed,
            state_right: GateState::Closed,
            level_db_left: MIN_DB,
            level_db_right: MIN_DB,
            coeffs,
        }
    }

    fn reset(&mut self) {
        let initial_gain = db_to_linear_f64(self.coeffs.range_db);
        self.peak_left = 0.0;
        self.peak_right = 0.0;
        self.rms_sq_left = 0.0;
        self.rms_sq_right = 0.0;
        self.gain_left = initial_gain;
        self.gain_right = initial_gain;
        self.hold_left = 0;
        self.hold_right = 0;
        self.state_left = GateState::Closed;
        self.state_right = GateState::Closed;
        self.level_db_left = MIN_DB;
        self.level_db_right = MIN_DB;
    }

    fn update_coeffs(&mut self, cfg: BandConfig, sample_rate_hz: f64) {
        self.coeffs = BandCoeffs::from_config(cfg, sample_rate_hz);
    }

    fn process_sample(
        &mut self,
        left: f64,
        right: f64,
        rms_coeff: f64,
        mode: DetectionMode,
        stereo_link: f64,
        denormals: &mut u64,
    ) -> (f64, f64) {
        let abs_l = abs_f64(left);
        let abs_r = abs_f64(right);

        self.peak_left = if abs_l > self.peak_left {
            abs_l
        } else {
            flush_denormal_f64(
                self.coeffs.release_coeff * self.peak_left
                    + (1.0 - self.coeffs.release_coeff) * abs_l,
                denormals,
            )
        };
        self.peak_right = if abs_r > self.peak_right {
            abs_r
        } else {
            flush_denormal_f64(
                self.coeffs.release_coeff * self.peak_right
                    + (1.0 - self.coeffs.release_coeff) * abs_r,
                denormals,
            )
        };

        let sq_l = left * left;
        let sq_r = right * right;
        self.rms_sq_left = flush_denormal_f64(
            rms_coeff * self.rms_sq_left + (1.0 - rms_coeff) * sq_l,
            denormals,
        );
        self.rms_sq_right = flush_denormal_f64(
            rms_coeff * self.rms_sq_right + (1.0 - rms_coeff) * sq_r,
            denormals,
        );

        let rms_l = sqrt_f64(self.rms_sq_left);
        let rms_r = sqrt_f64(self.rms_sq_right);

        let det_l = match mode {
            DetectionMode::Peak => self.peak_left,
            DetectionMode::Rms => rms_l,
            DetectionMode::Hybrid => max_f64(self.peak_left, rms_l),
        };
        let det_r = match mode {
            DetectionMode::Peak => self.peak_right,
            DetectionMode::Rms => rms_r,
            DetectionMode::Hybrid => max_f64(self.peak_right, rms_r),
        };

        let linked = max_f64(det_l, det_r);
        let eff_l = det_l + stereo_link * (linked - det_l);
        let eff_r = det_r + stereo_link * (linked - det_r);

        let db_l = linear_to_db_f64(eff_l);
        let db_r = linear_to_db_f64(eff_r);
        self.level_db_left = db_l;
        self.level_db_right = db_r;

        let (next_state_l, next_hold_l, next_gain_l) = step_gate_channel(
            self.state_left,
            self.hold_left,
            self.gain_left,
            db_l,
            self.coeffs,
            denormals,
        );
        self.state_left = next_state_l;
        self.hold_left = next_hold_l;
        self.gain_left = next_gain_l;

        let (next_state_r, next_hold_r, next_gain_r) = step_gate_channel(
            self.state_right,
            self.hold_right,
            self.gain_right,
            db_r,
            self.coeffs,
            denormals,
        );
        self.state_right = next_state_r;
        self.hold_right = next_hold_r;
        self.gain_right = next_gain_r;

        let out_l =
            flush_denormal_f64(left * self.gain_left * self.coeffs.makeup_linear, denormals);
        let out_r = flush_denormal_f64(
            right * self.gain_right * self.coeffs.makeup_linear,
            denormals,
        );
        (out_l, out_r)
    }

    fn telemetry(&self) -> BandTelemetry {
        BandTelemetry {
            gain_reduction_db_left: linear_to_db_f64(self.gain_left) as f32,
            gain_reduction_db_right: linear_to_db_f64(self.gain_right) as f32,
            gate_state_left: self.state_left,
            gate_state_right: self.state_right,
            detector_level_db_left: self.level_db_left as f32,
            detector_level_db_right: self.level_db_right as f32,
        }
    }
}

fn step_gate_channel(
    state: GateState,
    hold_remaining: u32,
    current_gain: f64,
    level_db: f64,
    c: BandCoeffs,
    denormals: &mut u64,
) -> (GateState, u32, f64) {
    let (next_state, next_hold, target_gain) = match state {
        GateState::Closed | GateState::Closing => {
            if level_db >= c.threshold_db {
                (GateState::Opening, c.hold_samples, 1.0)
            } else {
                let target_db = compute_expansion_gain_db(level_db, c);
                let target = db_to_linear_f64(target_db);
                let st = if abs_f64(current_gain - target) <= 1.0e-5 {
                    GateState::Closed
                } else {
                    GateState::Closing
                };
                (st, 0, target)
            }
        }
        GateState::Opening | GateState::Open => {
            if level_db >= c.close_threshold_db {
                let st = if current_gain >= 0.999 {
                    GateState::Open
                } else {
                    GateState::Opening
                };
                (st, c.hold_samples, 1.0)
            } else if c.hold_samples > 0 {
                (GateState::Holding, c.hold_samples - 1, 1.0)
            } else {
                let target_db = compute_expansion_gain_db(level_db, c);
                (GateState::Closing, 0, db_to_linear_f64(target_db))
            }
        }
        GateState::Holding => {
            if level_db >= c.close_threshold_db {
                (GateState::Open, c.hold_samples, 1.0)
            } else if hold_remaining > 0 {
                (GateState::Holding, hold_remaining - 1, 1.0)
            } else {
                let target_db = compute_expansion_gain_db(level_db, c);
                (GateState::Closing, 0, db_to_linear_f64(target_db))
            }
        }
    };

    let coeff = if target_gain > current_gain {
        c.attack_coeff
    } else {
        c.release_coeff
    };
    let next_gain = flush_denormal_f64(
        coeff * current_gain + (1.0 - coeff) * target_gain,
        denormals,
    );
    let clamped_gain = clamp_f64(next_gain, db_to_linear_f64(c.range_db), 1.0);
    (next_state, next_hold, clamped_gain)
}

fn compute_expansion_gain_db(level_db: f64, c: BandCoeffs) -> f64 {
    if level_db >= c.threshold_db {
        return 0.0;
    }
    let deficit = c.threshold_db - level_db;
    let reduction = -deficit * c.expansion_slope;
    clamp_f64(reduction, c.range_db, 0.0)
}

#[derive(Debug, Clone)]
pub struct MultibandGateExpander {
    config: MultibandGateExpanderConfig,
    crossover_coeffs: CrossoverCoeffs,
    crossover_left: ChannelCrossoverState,
    crossover_right: ChannelCrossoverState,
    bands: [BandRuntime; BAND_COUNT],
    rms_coeff: f64,
    output_gain_linear: f64,
    denormals_flushed: u64,
    non_finite_sanitized: u64,
    processed_frames: u64,
}

impl MultibandGateExpander {
    pub fn new(config: MultibandGateExpanderConfig) -> Result<Self, MultibandGateExpanderError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let crossover_coeffs = CrossoverCoeffs::from_config(
            sr,
            config.low_crossover_hz as f64,
            config.high_crossover_hz as f64,
        );
        let bands = [
            BandRuntime::new(config.bands[0], sr),
            BandRuntime::new(config.bands[1], sr),
            BandRuntime::new(config.bands[2], sr),
        ];
        Ok(Self {
            config,
            crossover_coeffs,
            crossover_left: ChannelCrossoverState::default(),
            crossover_right: ChannelCrossoverState::default(),
            bands,
            rms_coeff: time_ms_to_coeff(config.rms_window_ms as f64, sr),
            output_gain_linear: db_to_linear_f64(config.output_gain_db as f64),
            denormals_flushed: 0,
            non_finite_sanitized: 0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> MultibandGateExpanderConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: MultibandGateExpanderConfig,
    ) -> Result<(), MultibandGateExpanderError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        self.crossover_coeffs = CrossoverCoeffs::from_config(
            sr,
            config.low_crossover_hz as f64,
            config.high_crossover_hz as f64,
        );
        self.rms_coeff = time_ms_to_coeff(config.rms_window_ms as f64, sr);
        self.output_gain_linear = db_to_linear_f64(config.output_gain_db as f64);
        for idx in 0..BAND_COUNT {
            self.bands[idx].update_coeffs(config.bands[idx], sr);
        }
        self.config = config;
        Ok(())
    }

    pub fn set_band_config(
        &mut self,
        band_index: usize,
        band_config: BandConfig,
    ) -> Result<(), MultibandGateExpanderError> {
        if band_index >= BAND_COUNT {
            return Err(MultibandGateExpanderError::InvalidBandIndex);
        }
        band_config.validate()?;
        self.config.bands[band_index] = band_config;
        self.bands[band_index].update_coeffs(band_config, self.config.sample_rate_hz as f64);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover_left.reset();
        self.crossover_right.reset();
        for band in &mut self.bands {
            band.reset();
        }
        self.denormals_flushed = 0;
        self.non_finite_sanitized = 0;
        self.processed_frames = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample_f32(
            left,
            &mut self.denormals_flushed,
            &mut self.non_finite_sanitized,
        ) as f64;
        let dry_r = sanitize_sample_f32(
            right,
            &mut self.denormals_flushed,
            &mut self.non_finite_sanitized,
        ) as f64;

        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            return (dry_l as f32, dry_r as f32);
        }

        let left_bands = self.crossover_coeffs.split(
            dry_l,
            &mut self.crossover_left,
            &mut self.denormals_flushed,
        );
        let right_bands = self.crossover_coeffs.split(
            dry_r,
            &mut self.crossover_right,
            &mut self.denormals_flushed,
        );

        let any_solo =
            self.config.bands[0].solo || self.config.bands[1].solo || self.config.bands[2].solo;
        let stereo_link = self.config.stereo_link as f64;

        let mut wet_l = 0.0;
        let mut wet_r = 0.0;

        for idx in 0..BAND_COUNT {
            let band_cfg = self.config.bands[idx];
            let (proc_l, proc_r) = if band_cfg.enabled {
                self.bands[idx].process_sample(
                    left_bands[idx],
                    right_bands[idx],
                    self.rms_coeff,
                    self.config.detection_mode,
                    stereo_link,
                    &mut self.denormals_flushed,
                )
            } else {
                (left_bands[idx], right_bands[idx])
            };

            if !any_solo || band_cfg.solo {
                wet_l += proc_l;
                wet_r += proc_r;
            }
        }

        let mix = self.config.dry_wet as f64;
        let out_l = (dry_l * (1.0 - mix) + wet_l * mix) * self.output_gain_linear;
        let out_r = (dry_r * (1.0 - mix) + wet_r * mix) * self.output_gain_linear;

        let clean_l = sanitize_sample_f32(
            out_l as f32,
            &mut self.denormals_flushed,
            &mut self.non_finite_sanitized,
        );
        let clean_r = sanitize_sample_f32(
            out_r as f32,
            &mut self.denormals_flushed,
            &mut self.non_finite_sanitized,
        );
        (clean_l, clean_r)
    }

    pub fn process_stereo_slice(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MultibandGateExpanderError> {
        if left.len() != right.len() {
            return Err(MultibandGateExpanderError::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), MultibandGateExpanderError> {
        if buffer.len() % 2 != 0 {
            return Err(MultibandGateExpanderError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_frame(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> MultibandGateExpanderTelemetry {
        MultibandGateExpanderTelemetry {
            bands: [
                self.bands[0].telemetry(),
                self.bands[1].telemetry(),
                self.bands[2].telemetry(),
            ],
            denormals_flushed: self.denormals_flushed,
            non_finite_sanitized: self.non_finite_sanitized,
            processed_frames: self.processed_frames,
        }
    }
}

fn sanitize_sample_f32(sample: f32, denormals: &mut u64, non_finite: &mut u64) -> f32 {
    if !sample.is_finite() {
        *non_finite = non_finite.saturating_add(1);
        return 0.0;
    }
    let abs = if sample < 0.0 { -sample } else { sample };
    if abs > 0.0 && abs < DENORMAL_FLOOR_F32 {
        *denormals = denormals.saturating_add(1);
        return 0.0;
    }
    sample
}

fn flush_denormal_f64(value: f64, denormals: &mut u64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let abs = abs_f64(value);
    if abs > 0.0 && abs < DENORMAL_FLOOR_F64 {
        *denormals = denormals.saturating_add(1);
        return 0.0;
    }
    value
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 {
        return 0.0;
    }
    let samples = time_ms * sample_rate_hz * 0.001;
    exp_f64(-1.0 / samples)
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn linear_to_db_f64(linear: f64) -> f64 {
    if linear <= MIN_LEVEL_LINEAR {
        return MIN_DB;
    }
    20.0 * ln_f64(linear) / LN_10
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = x;
    let mut shift = 0i32;
    while y >= 4.0 {
        y *= 0.25;
        shift += 1;
    }
    while y < 0.25 {
        y *= 4.0;
        shift -= 1;
    }
    let mut g = 0.5 * (y + 1.0);
    for _ in 0..10 {
        g = 0.5 * (g + y / g);
    }
    if shift > 0 {
        let mut s = 0;
        while s < shift {
            g *= 2.0;
            s += 1;
        }
    } else if shift < 0 {
        let mut s = 0;
        while s > shift {
            g *= 0.5;
            s -= 1;
        }
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = (x / LN_2) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i32;
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_pow2(sum, k)
}

fn scale_pow2(mut value: f64, exp: i32) -> f64 {
    let mut e = exp;
    while e > 0 {
        value *= 2.0;
        e -= 1;
    }
    while e < 0 {
        value *= 0.5;
        e += 1;
    }
    value
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return MIN_DB;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i32;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_raw - 1023;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut denom = 3.0;
    for _ in 0..9 {
        term *= t2;
        sum += term / denom;
        denom += 2.0;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let mut r = x % two_pi;
    if r > PI {
        r -= two_pi;
    } else if r < -PI {
        r += two_pi;
    }
    let half_pi = PI * 0.5;
    let mut sign_cos = 1.0;
    if r > half_pi {
        r = PI - r;
        sign_cos = -1.0;
    } else if r < -half_pi {
        r = -PI - r;
        sign_cos = -1.0;
    }
    let r2 = r * r;
    let s = r * (1.0 - r2 / 6.0 * (1.0 - r2 / 20.0 * (1.0 - r2 / 42.0 * (1.0 - r2 / 72.0))));
    let c = sign_cos * (1.0 - r2 / 2.0 * (1.0 - r2 / 12.0 * (1.0 - r2 / 30.0 * (1.0 - r2 / 56.0))));
    (s, c)
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    if abs_f64(c) < 1.0e-12 {
        return 1.0e12;
    }
    s / c
}

#[cfg(test)]
mod tests;
