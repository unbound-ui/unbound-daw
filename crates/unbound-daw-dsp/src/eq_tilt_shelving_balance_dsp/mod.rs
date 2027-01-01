#[cfg(test)]
mod tests;

const TAU: f64 = core::f64::consts::TAU;
const FRAC_2_PI: f64 = core::f64::consts::FRAC_2_PI;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_10: f64 = core::f64::consts::LOG10_E;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const BUTTERWORTH_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PIVOT_HZ: f64 = 20.0;
const MAX_PIVOT_HZ: f64 = 20_000.0;
const MAX_TILT_ABS_DB: f64 = 12.0;
const MIN_SHELF_Q: f64 = 0.25;
const MAX_SHELF_Q: f64 = 2.0;
const MIN_LOW_CUT_HZ: f64 = 10.0;
const MAX_LOW_CUT_HZ: f64 = 1_000.0;
const MIN_HIGH_CUT_HZ: f64 = 1_000.0;
const MAX_HIGH_CUT_HZ: f64 = 24_000.0;
const MAX_OUTPUT_TRIM_ABS_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const NYQUIST_RATIO_LIMIT: f64 = 0.49;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const PARAM_SNAP_EPSILON: f64 = 1.0e-6;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_PIVOT_HZ: f64 = 1_000.0;
const DEFAULT_LOW_CUT_HZ: f64 = 25.0;
const DEFAULT_HIGH_CUT_HZ: f64 = 20_000.0;
const DEFAULT_SMOOTHING_MS: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltEqError {
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidTiltGainDb,
    InvalidShelfQ,
    InvalidLowCutFrequency,
    InvalidHighCutFrequency,
    InvalidOutputTrimDb,
    InvalidMix,
    InvalidSmoothingTimeMs,
    CutoffExceedsNyquist,
    MismatchedBufferLengths,
}

impl core::fmt::Display for TiltEqError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 Hz 至 384000 Hz 之间的有限数值",
            Self::InvalidPivotFrequency => "支点频率无效，必须为 20 Hz 至 20000 Hz 之间的有限数值",
            Self::InvalidTiltGainDb => "倾角增益无效，必须为 -12.0 dB 至 +12.0 dB 之间的有限数值",
            Self::InvalidShelfQ => "高低架斜率 Q 值无效，必须为 0.25 至 2.0 之间的有限数值",
            Self::InvalidLowCutFrequency => "低切频率无效，必须为 10 Hz 至 1000 Hz 之间的有限数值",
            Self::InvalidHighCutFrequency => {
                "高切频率无效，必须为 1000 Hz 至 24000 Hz 之间的有限数值"
            }
            Self::InvalidOutputTrimDb => {
                "输出增益补偿无效，必须为 -24.0 dB 至 +24.0 dB 之间的有限数值"
            }
            Self::InvalidMix => "干湿混合比无效，必须为 0.0 至 1.0 之间的有限数值",
            Self::InvalidSmoothingTimeMs => {
                "参数平滑时间无效，必须为 0 ms 至 500 ms 之间的有限数值"
            }
            Self::CutoffExceedsNyquist => "截止频率或支点频率超出当前采样率奈奎斯特安全上限",
            Self::MismatchedBufferLengths => "左右声道缓冲切片长度不一致",
        };
        f.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEqConfig {
    pub sample_rate_hz: f64,
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub shelf_q: f64,
    pub low_cut_enabled: bool,
    pub low_cut_hz: f64,
    pub high_cut_enabled: bool,
    pub high_cut_hz: f64,
    pub output_trim_db: f64,
    pub mix: f64,
    pub smoothing_ms: f64,
}

impl Default for TiltEqConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            pivot_hz: DEFAULT_PIVOT_HZ,
            tilt_db: 0.0,
            shelf_q: BUTTERWORTH_Q,
            low_cut_enabled: false,
            low_cut_hz: DEFAULT_LOW_CUT_HZ,
            high_cut_enabled: false,
            high_cut_hz: DEFAULT_HIGH_CUT_HZ,
            output_trim_db: 0.0,
            mix: 1.0,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
        }
    }
}

impl TiltEqConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Result<Self, TiltEqError> {
        let mut config = Self {
            sample_rate_hz,
            ..Self::default()
        };
        let safe_max = sample_rate_hz * NYQUIST_RATIO_LIMIT;
        if config.high_cut_hz >= safe_max {
            config.high_cut_hz = (safe_max * 0.9).max(MIN_HIGH_CUT_HZ);
        }
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), TiltEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TiltEqError::InvalidSampleRate);
        }
        if !self.pivot_hz.is_finite()
            || self.pivot_hz < MIN_PIVOT_HZ
            || self.pivot_hz > MAX_PIVOT_HZ
        {
            return Err(TiltEqError::InvalidPivotFrequency);
        }
        let nyquist_limit = self.sample_rate_hz * NYQUIST_RATIO_LIMIT;
        if self.pivot_hz >= nyquist_limit {
            return Err(TiltEqError::CutoffExceedsNyquist);
        }
        if !self.tilt_db.is_finite() || self.tilt_db.abs() > MAX_TILT_ABS_DB {
            return Err(TiltEqError::InvalidTiltGainDb);
        }
        if !self.shelf_q.is_finite() || self.shelf_q < MIN_SHELF_Q || self.shelf_q > MAX_SHELF_Q {
            return Err(TiltEqError::InvalidShelfQ);
        }
        if !self.low_cut_hz.is_finite()
            || self.low_cut_hz < MIN_LOW_CUT_HZ
            || self.low_cut_hz > MAX_LOW_CUT_HZ
        {
            return Err(TiltEqError::InvalidLowCutFrequency);
        }
        if self.low_cut_enabled && self.low_cut_hz >= nyquist_limit {
            return Err(TiltEqError::CutoffExceedsNyquist);
        }
        if !self.high_cut_hz.is_finite()
            || self.high_cut_hz < MIN_HIGH_CUT_HZ
            || self.high_cut_hz > MAX_HIGH_CUT_HZ
        {
            return Err(TiltEqError::InvalidHighCutFrequency);
        }
        if self.high_cut_enabled && self.high_cut_hz >= nyquist_limit {
            return Err(TiltEqError::CutoffExceedsNyquist);
        }
        if !self.output_trim_db.is_finite() || self.output_trim_db.abs() > MAX_OUTPUT_TRIM_ABS_DB {
            return Err(TiltEqError::InvalidOutputTrimDb);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(TiltEqError::InvalidMix);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(TiltEqError::InvalidSmoothingTimeMs);
        }
        Ok(())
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

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn low_shelf(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        if gain_db.abs() < 1.0e-12 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha) * inv_a0,
            b1: 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w) * inv_a0,
            b2: a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0,
            a1: -2.0 * ((a - 1.0) + (a + 1.0) * cos_w) * inv_a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0,
        }
    }

    fn high_shelf(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        if gain_db.abs() < 1.0e-12 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha) * inv_a0,
            b1: -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w) * inv_a0,
            b2: a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0,
            a1: 2.0 * ((a - 1.0) - (a + 1.0) * cos_w) * inv_a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0,
        }
    }

    fn high_pass_butterworth(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 + cos_w) * inv_a0;
        Self {
            b0,
            b1: -(1.0 + cos_w) * inv_a0,
            b2: b0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn low_pass_butterworth(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w0);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 - cos_w) * inv_a0;
        Self {
            b0,
            b1: (1.0 - cos_w) * inv_a0,
            b2: b0,
            a1: -2.0 * cos_w * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn evaluate_complex(&self, cos_w: f64, sin_w: f64, cos_2w: f64, sin_2w: f64) -> (f64, f64) {
        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 <= DENORMAL_THRESHOLD {
            return (1.0, 0.0);
        }
        let inv_mag2 = 1.0 / den_mag2;
        (
            (num_re * den_re + num_im * den_im) * inv_mag2,
            (num_im * den_re - num_re * den_im) * inv_mag2,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: &BiquadCoeffs) -> f64 {
        let x = sanitize_f64(input);
        let y = sanitize_f64(c.b0 * x + self.z1);
        self.z1 = sanitize_f64(c.b1 * x - c.a1 * y + self.z2);
        self.z2 = sanitize_f64(c.b2 * x - c.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelState {
    low_shelf: BiquadState,
    high_shelf: BiquadState,
    low_cut: BiquadState,
    high_cut: BiquadState,
}

impl ChannelState {
    fn new() -> Self {
        Self {
            low_shelf: BiquadState::new(),
            high_shelf: BiquadState::new(),
            low_cut: BiquadState::new(),
            high_cut: BiquadState::new(),
        }
    }

    fn reset(&mut self) {
        self.low_shelf.reset();
        self.high_shelf.reset();
        self.low_cut.reset();
        self.high_cut.reset();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, coeff: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_coeff(&mut self, coeff: f64) {
        self.coeff = coeff;
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn step(&mut self) -> (f64, bool) {
        let diff = self.target - self.current;
        if diff.abs() <= PARAM_SNAP_EPSILON {
            let changed = self.current != self.target;
            self.current = self.target;
            return (self.current, changed);
        }
        self.current = sanitize_f64(self.current + diff * self.coeff);
        (self.current, true)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TiltEqProcessor {
    config: TiltEqConfig,
    low_shelf_coeffs: BiquadCoeffs,
    high_shelf_coeffs: BiquadCoeffs,
    low_cut_coeffs: BiquadCoeffs,
    high_cut_coeffs: BiquadCoeffs,
    tilt_smoother: OnePoleSmoother,
    pivot_smoother: OnePoleSmoother,
    q_smoother: OnePoleSmoother,
    trim_gain_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    left_state: ChannelState,
    right_state: ChannelState,
}

impl TiltEqProcessor {
    pub fn new(config: TiltEqConfig) -> Result<Self, TiltEqError> {
        config.validate()?;
        let coeff = compute_smoothing_coeff(config.sample_rate_hz, config.smoothing_ms);
        let half_tilt = config.tilt_db * 0.5;
        let low_shelf_coeffs = BiquadCoeffs::low_shelf(
            config.sample_rate_hz,
            config.pivot_hz,
            -half_tilt,
            config.shelf_q,
        );
        let high_shelf_coeffs = BiquadCoeffs::high_shelf(
            config.sample_rate_hz,
            config.pivot_hz,
            half_tilt,
            config.shelf_q,
        );
        let low_cut_coeffs = if config.low_cut_enabled {
            BiquadCoeffs::high_pass_butterworth(config.sample_rate_hz, config.low_cut_hz)
        } else {
            BiquadCoeffs::identity()
        };
        let high_cut_coeffs = if config.high_cut_enabled {
            BiquadCoeffs::low_pass_butterworth(config.sample_rate_hz, config.high_cut_hz)
        } else {
            BiquadCoeffs::identity()
        };
        let trim_lin = db_to_lin_f64(config.output_trim_db);
        Ok(Self {
            config,
            low_shelf_coeffs,
            high_shelf_coeffs,
            low_cut_coeffs,
            high_cut_coeffs,
            tilt_smoother: OnePoleSmoother::new(config.tilt_db, coeff),
            pivot_smoother: OnePoleSmoother::new(config.pivot_hz, coeff),
            q_smoother: OnePoleSmoother::new(config.shelf_q, coeff),
            trim_gain_smoother: OnePoleSmoother::new(trim_lin, coeff),
            mix_smoother: OnePoleSmoother::new(config.mix, coeff),
            left_state: ChannelState::new(),
            right_state: ChannelState::new(),
        })
    }

    pub fn config(&self) -> &TiltEqConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TiltEqConfig) -> Result<(), TiltEqError> {
        config.validate()?;
        let sample_rate_changed =
            (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-9;
        let coeff = compute_smoothing_coeff(config.sample_rate_hz, config.smoothing_ms);
        self.tilt_smoother.set_coeff(coeff);
        self.pivot_smoother.set_coeff(coeff);
        self.q_smoother.set_coeff(coeff);
        self.trim_gain_smoother.set_coeff(coeff);
        self.mix_smoother.set_coeff(coeff);
        self.config = config;
        self.tilt_smoother.set_target(config.tilt_db);
        self.pivot_smoother.set_target(config.pivot_hz);
        self.q_smoother.set_target(config.shelf_q);
        self.trim_gain_smoother
            .set_target(db_to_lin_f64(config.output_trim_db));
        self.mix_smoother.set_target(config.mix);
        self.refresh_cut_coeffs();
        if sample_rate_changed {
            self.snap_parameters();
            self.reset();
        }
        Ok(())
    }

    pub fn set_tilt_db(&mut self, tilt_db: f64) -> Result<(), TiltEqError> {
        if !tilt_db.is_finite() || tilt_db.abs() > MAX_TILT_ABS_DB {
            return Err(TiltEqError::InvalidTiltGainDb);
        }
        self.config.tilt_db = tilt_db;
        self.tilt_smoother.set_target(tilt_db);
        Ok(())
    }

    pub fn set_pivot_hz(&mut self, pivot_hz: f64) -> Result<(), TiltEqError> {
        if !pivot_hz.is_finite() || pivot_hz < MIN_PIVOT_HZ || pivot_hz > MAX_PIVOT_HZ {
            return Err(TiltEqError::InvalidPivotFrequency);
        }
        if pivot_hz >= self.config.sample_rate_hz * NYQUIST_RATIO_LIMIT {
            return Err(TiltEqError::CutoffExceedsNyquist);
        }
        self.config.pivot_hz = pivot_hz;
        self.pivot_smoother.set_target(pivot_hz);
        Ok(())
    }

    pub fn set_shelf_q(&mut self, shelf_q: f64) -> Result<(), TiltEqError> {
        if !shelf_q.is_finite() || shelf_q < MIN_SHELF_Q || shelf_q > MAX_SHELF_Q {
            return Err(TiltEqError::InvalidShelfQ);
        }
        self.config.shelf_q = shelf_q;
        self.q_smoother.set_target(shelf_q);
        Ok(())
    }

    pub fn set_low_cut(&mut self, enabled: bool, cutoff_hz: f64) -> Result<(), TiltEqError> {
        if !cutoff_hz.is_finite() || cutoff_hz < MIN_LOW_CUT_HZ || cutoff_hz > MAX_LOW_CUT_HZ {
            return Err(TiltEqError::InvalidLowCutFrequency);
        }
        if enabled && cutoff_hz >= self.config.sample_rate_hz * NYQUIST_RATIO_LIMIT {
            return Err(TiltEqError::CutoffExceedsNyquist);
        }
        self.config.low_cut_enabled = enabled;
        self.config.low_cut_hz = cutoff_hz;
        self.refresh_cut_coeffs();
        Ok(())
    }

    pub fn set_high_cut(&mut self, enabled: bool, cutoff_hz: f64) -> Result<(), TiltEqError> {
        if !cutoff_hz.is_finite() || cutoff_hz < MIN_HIGH_CUT_HZ || cutoff_hz > MAX_HIGH_CUT_HZ {
            return Err(TiltEqError::InvalidHighCutFrequency);
        }
        if enabled && cutoff_hz >= self.config.sample_rate_hz * NYQUIST_RATIO_LIMIT {
            return Err(TiltEqError::CutoffExceedsNyquist);
        }
        self.config.high_cut_enabled = enabled;
        self.config.high_cut_hz = cutoff_hz;
        self.refresh_cut_coeffs();
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, trim_db: f64) -> Result<(), TiltEqError> {
        if !trim_db.is_finite() || trim_db.abs() > MAX_OUTPUT_TRIM_ABS_DB {
            return Err(TiltEqError::InvalidOutputTrimDb);
        }
        self.config.output_trim_db = trim_db;
        self.trim_gain_smoother.set_target(db_to_lin_f64(trim_db));
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), TiltEqError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(TiltEqError::InvalidMix);
        }
        self.config.mix = mix;
        self.mix_smoother.set_target(mix);
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.tilt_smoother.snap();
        self.pivot_smoother.snap();
        self.q_smoother.snap();
        self.trim_gain_smoother.snap();
        self.mix_smoother.snap();
        self.refresh_shelf_coeffs();
        self.refresh_cut_coeffs();
    }

    pub fn reset(&mut self) {
        self.left_state.reset();
        self.right_state.reset();
    }

    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (_, tilt_changed) = self.tilt_smoother.step();
        let (_, pivot_changed) = self.pivot_smoother.step();
        let (_, q_changed) = self.q_smoother.step();
        if tilt_changed || pivot_changed || q_changed {
            self.refresh_shelf_coeffs();
        }
        let (trim_lin, _) = self.trim_gain_smoother.step();
        let (mix, _) = self.mix_smoother.step();

        let dry_l = sanitize_f64(left as f64);
        let dry_r = sanitize_f64(right as f64);

        let wet_l = process_channel(
            dry_l,
            &mut self.left_state,
            &self.low_shelf_coeffs,
            &self.high_shelf_coeffs,
            &self.low_cut_coeffs,
            &self.high_cut_coeffs,
            self.config.low_cut_enabled,
            self.config.high_cut_enabled,
            trim_lin,
        );
        let wet_r = process_channel(
            dry_r,
            &mut self.right_state,
            &self.low_shelf_coeffs,
            &self.high_shelf_coeffs,
            &self.low_cut_coeffs,
            &self.high_cut_coeffs,
            self.config.low_cut_enabled,
            self.config.high_cut_enabled,
            trim_lin,
        );

        let out_l = sanitize_f64(dry_l * (1.0 - mix) + wet_l * mix);
        let out_r = sanitize_f64(dry_r * (1.0 - mix) + wet_r * mix);
        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::MismatchedBufferLengths);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return 0.0;
        }
        let clamped_freq = freq_hz.min(self.config.sample_rate_hz * NYQUIST_RATIO_LIMIT);
        let w = TAU * clamped_freq / self.config.sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(w);
        let (sin_2w, cos_2w) = sin_cos_f64(2.0 * w);

        let half_tilt = self.config.tilt_db * 0.5;
        let low_shelf = BiquadCoeffs::low_shelf(
            self.config.sample_rate_hz,
            self.config.pivot_hz,
            -half_tilt,
            self.config.shelf_q,
        );
        let high_shelf = BiquadCoeffs::high_shelf(
            self.config.sample_rate_hz,
            self.config.pivot_hz,
            half_tilt,
            self.config.shelf_q,
        );

        let mut h = complex_mul(
            low_shelf.evaluate_complex(cos_w, sin_w, cos_2w, sin_2w),
            high_shelf.evaluate_complex(cos_w, sin_w, cos_2w, sin_2w),
        );
        if self.config.low_cut_enabled {
            let low_cut = BiquadCoeffs::high_pass_butterworth(
                self.config.sample_rate_hz,
                self.config.low_cut_hz,
            );
            h = complex_mul(h, low_cut.evaluate_complex(cos_w, sin_w, cos_2w, sin_2w));
        }
        if self.config.high_cut_enabled {
            let high_cut = BiquadCoeffs::low_pass_butterworth(
                self.config.sample_rate_hz,
                self.config.high_cut_hz,
            );
            h = complex_mul(h, high_cut.evaluate_complex(cos_w, sin_w, cos_2w, sin_2w));
        }

        let trim_lin = db_to_lin_f64(self.config.output_trim_db);
        let wet_re = h.0 * trim_lin;
        let wet_im = h.1 * trim_lin;
        let mix = self.config.mix;
        let total_re = (1.0 - mix) + mix * wet_re;
        let total_im = mix * wet_im;
        let mag = sqrt_f64(total_re * total_re + total_im * total_im);
        lin_to_db_f64(mag)
    }

    fn refresh_shelf_coeffs(&mut self) {
        let half_tilt = self.tilt_smoother.current * 0.5;
        let pivot = self.pivot_smoother.current;
        let q = self.q_smoother.current;
        self.low_shelf_coeffs =
            BiquadCoeffs::low_shelf(self.config.sample_rate_hz, pivot, -half_tilt, q);
        self.high_shelf_coeffs =
            BiquadCoeffs::high_shelf(self.config.sample_rate_hz, pivot, half_tilt, q);
    }

    fn refresh_cut_coeffs(&mut self) {
        self.low_cut_coeffs = if self.config.low_cut_enabled {
            BiquadCoeffs::high_pass_butterworth(self.config.sample_rate_hz, self.config.low_cut_hz)
        } else {
            BiquadCoeffs::identity()
        };
        self.high_cut_coeffs = if self.config.high_cut_enabled {
            BiquadCoeffs::low_pass_butterworth(self.config.sample_rate_hz, self.config.high_cut_hz)
        } else {
            BiquadCoeffs::identity()
        };
    }
}

#[allow(clippy::too_many_arguments)]
fn process_channel(
    input: f64,
    state: &mut ChannelState,
    low_shelf: &BiquadCoeffs,
    high_shelf: &BiquadCoeffs,
    low_cut: &BiquadCoeffs,
    high_cut: &BiquadCoeffs,
    low_cut_enabled: bool,
    high_cut_enabled: bool,
    trim_lin: f64,
) -> f64 {
    let mut y = state.low_shelf.process(input, low_shelf);
    y = state.high_shelf.process(y, high_shelf);
    if low_cut_enabled {
        y = state.low_cut.process(y, low_cut);
    }
    if high_cut_enabled {
        y = state.high_cut.process(y, high_cut);
    }
    sanitize_f64(y * trim_lin)
}

fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn compute_smoothing_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = sample_rate_hz * smoothing_ms * 0.001;
    let coeff = 1.0 - exp_f64(-1.0 / tau_samples);
    coeff.clamp(1.0e-6, 1.0)
}

fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn db_to_lin_f64(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

fn lin_to_db_f64(lin: f64) -> f64 {
    let safe = if lin.is_finite() && lin > 1.0e-12 {
        lin
    } else {
        1.0e-12
    };
    20.0 * log10_f64(safe)
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5) as i64 as f64
    } else {
        (x - 0.5) as i64 as f64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut scaled = x;
    let mut exp_adjust = 0i32;
    let bits_raw = scaled.to_bits();
    let exp_raw = ((bits_raw >> 52) & 0x7ff) as i32;
    if exp_raw == 0 {
        scaled *= 18_014_398_509_481_984.0;
        exp_adjust = -27;
    }
    let bits = scaled.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let half = exp >> 1;
    let rem = exp - (half << 1);
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    if rem != 0 {
        m *= 2.0;
    }
    let mut g = 0.5 * (m + 1.0);
    let mut i = 0;
    while i < 8 {
        g = 0.5 * (g + m / g);
        i += 1;
    }
    let total_exp = half + exp_adjust + 1023;
    let scale = f64::from_bits((total_exp as u64) << 52);
    g * scale
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let k = round_f64(x * FRAC_2_PI);
    let r = x - k * FRAC_PI_2;
    let r2 = r * r;
    let sin_r = r
        * (1.0
            - r2 / 6.0
                * (1.0
                    - r2 / 20.0
                        * (1.0
                            - r2 / 42.0
                                * (1.0 - r2 / 72.0 * (1.0 - r2 / 110.0 * (1.0 - r2 / 156.0))))));
    let cos_r = 1.0
        - r2 / 2.0
            * (1.0
                - r2 / 12.0
                    * (1.0
                        - r2 / 30.0
                            * (1.0
                                - r2 / 56.0
                                    * (1.0
                                        - r2 / 90.0 * (1.0 - r2 / 132.0 * (1.0 - r2 / 182.0))))));
    match (k as i64).rem_euclid(4) {
        0 => (sin_r, cos_r),
        1 => (cos_r, -sin_r),
        2 => (-sin_r, -cos_r),
        _ => (-cos_r, sin_r),
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::from_bits((1723_u64) << 52);
    }
    let k = round_f64(x * INV_LN_2);
    let r = x - k * LN_2;
    let mut acc = 1.0;
    let mut i = 12;
    while i >= 1 {
        acc = 1.0 + acc * r / (i as f64);
        i -= 1;
    }
    let ki = k as i32 + 1023;
    let scale = f64::from_bits((ki as u64) << 52);
    acc * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut scaled = x;
    let mut exp_adjust = 0i32;
    let bits_raw = scaled.to_bits();
    if ((bits_raw >> 52) & 0x7ff) == 0 {
        scaled *= 18_014_398_509_481_984.0;
        exp_adjust = -54;
    }
    let bits = scaled.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023 + exp_adjust;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1;
    while k <= 11 {
        term *= t2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}
