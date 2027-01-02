#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_2: f64 = 1.0 / LN_2;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CORNER_HZ: f64 = 10.0;
const NYQUIST_RATIO_LIMIT: f64 = 0.45;
const MIN_GAIN_DB: f64 = -18.0;
const MAX_GAIN_DB: f64 = 18.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.1;
const MAX_SMOOTHING_MS: f64 = 500.0;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_LOW_FREQ_HZ: f64 = 120.0;
const DEFAULT_HIGH_FREQ_HZ: f64 = 4_500.0;
const DEFAULT_SMOOTHING_MS: f64 = 15.0;

const DENORMAL_THRESHOLD_F64: f64 = 1e-24;
const DENORMAL_THRESHOLD_F32: f32 = 1e-24;
const FLAT_GAIN_EPSILON_DB: f64 = 1e-9;
const SMOOTH_EPSILON_HZ: f64 = 1e-4;
const SMOOTH_EPSILON_DB: f64 = 1e-5;
const COS_SINGULARITY_EPS: f64 = 1e-7;
const DIV_EPS: f64 = 1e-18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaxandallError {
    InvalidSampleRate,
    InvalidLowCorner,
    InvalidHighCorner,
    CornerOrderInvalid,
    InvalidGain,
    InvalidTrim,
    InvalidSmoothing,
    InvalidBlockLength,
}

impl BaxandallError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 至 384000 Hz 之间",
            Self::InvalidLowCorner => "低架拐点频率必须为有限正数且低于奈奎斯特上限",
            Self::InvalidHighCorner => "高架拐点频率必须为有限正数且低于奈奎斯特上限",
            Self::CornerOrderInvalid => "低架拐点频率必须严格低于高架拐点频率",
            Self::InvalidGain => "高低架增益必须为有限值且在 -18.0 至 +18.0 dB 之间",
            Self::InvalidTrim => "输出补偿增益必须为有限值且在 -24.0 至 +24.0 dB 之间",
            Self::InvalidSmoothing => "平滑时间常数必须为有限正数且在 0.1 至 500.0 ms 之间",
            Self::InvalidBlockLength => "左右声道缓冲区长度必须一致",
        }
    }
}

impl fmt::Display for BaxandallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Linked,
    DualIndependent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaxandallSlopeMode {
    FirstOrderBroad,
    SecondOrderGentle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn magnitude_response_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        if !freq_hz.is_finite() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return 0.0;
        }
        let omega = TAU * clamp_f64(freq_hz, 0.0, sample_rate_hz * 0.5) / sample_rate_hz;
        let (s1, c1) = approx_sin_cos(omega);
        let (s2, c2) = approx_sin_cos(2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq <= DIV_EPS {
            return 0.0;
        }
        sanitize_f64(approx_sqrt(num_sq / den_sq))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelParams {
    pub low_freq_hz: f64,
    pub high_freq_hz: f64,
    pub low_gain_db: f64,
    pub high_gain_db: f64,
    pub output_trim_db: f64,
    pub bypass: bool,
}

impl Default for ChannelParams {
    fn default() -> Self {
        Self {
            low_freq_hz: DEFAULT_LOW_FREQ_HZ,
            high_freq_hz: DEFAULT_HIGH_FREQ_HZ,
            low_gain_db: 0.0,
            high_gain_db: 0.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaxandallConfig {
    pub sample_rate_hz: f64,
    pub smoothing_ms: f64,
    pub link_mode: StereoLinkMode,
    pub slope_mode: BaxandallSlopeMode,
    pub left: ChannelParams,
    pub right: ChannelParams,
}

impl Default for BaxandallConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            link_mode: StereoLinkMode::Linked,
            slope_mode: BaxandallSlopeMode::FirstOrderBroad,
            left: ChannelParams::default(),
            right: ChannelParams::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaxandallTelemetry {
    pub non_finite_flushes: u64,
    pub low_freq_left_hz: f64,
    pub high_freq_left_hz: f64,
    pub low_freq_right_hz: f64,
    pub high_freq_right_hz: f64,
    pub peak_left: f32,
    pub peak_right: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process_sample(&mut self, input: f64, coeffs: BiquadCoeffs) -> (f64, bool) {
        let mut flushed = false;
        let x = if input.is_finite() {
            flush_denormal_f64(input)
        } else {
            flushed = true;
            0.0
        };
        let y_raw = coeffs.b0 * x + self.z1;
        let z1_raw = coeffs.b1 * x - coeffs.a1 * y_raw + self.z2;
        let z2_raw = coeffs.b2 * x - coeffs.a2 * y_raw;
        if !y_raw.is_finite() || !z1_raw.is_finite() || !z2_raw.is_finite() {
            self.reset();
            return (0.0, true);
        }
        self.z1 = flush_denormal_f64(z1_raw);
        self.z2 = flush_denormal_f64(z2_raw);
        (flush_denormal_f64(y_raw), flushed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelSmoother {
    low_freq_hz: f64,
    high_freq_hz: f64,
    low_gain_db: f64,
    high_gain_db: f64,
    output_trim_db: f64,
}

impl ChannelSmoother {
    fn from_params(params: ChannelParams) -> Self {
        Self {
            low_freq_hz: params.low_freq_hz,
            high_freq_hz: params.high_freq_hz,
            low_gain_db: params.low_gain_db,
            high_gain_db: params.high_gain_db,
            output_trim_db: params.output_trim_db,
        }
    }

    fn snap_to(&mut self, params: ChannelParams) {
        self.low_freq_hz = params.low_freq_hz;
        self.high_freq_hz = params.high_freq_hz;
        self.low_gain_db = params.low_gain_db;
        self.high_gain_db = params.high_gain_db;
        self.output_trim_db = params.output_trim_db;
    }

    fn advance(&mut self, target: ChannelParams, alpha: f64) -> bool {
        let mut changed = false;
        let next_low_f = smooth_step(
            self.low_freq_hz,
            target.low_freq_hz,
            alpha,
            SMOOTH_EPSILON_HZ,
        );
        if (next_low_f - self.low_freq_hz).abs() > 0.0 {
            self.low_freq_hz = next_low_f;
            changed = true;
        }
        let next_high_f = smooth_step(
            self.high_freq_hz,
            target.high_freq_hz,
            alpha,
            SMOOTH_EPSILON_HZ,
        );
        if (next_high_f - self.high_freq_hz).abs() > 0.0 {
            self.high_freq_hz = next_high_f;
            changed = true;
        }
        let next_low_g = smooth_step(
            self.low_gain_db,
            target.low_gain_db,
            alpha,
            SMOOTH_EPSILON_DB,
        );
        if (next_low_g - self.low_gain_db).abs() > 0.0 {
            self.low_gain_db = next_low_g;
            changed = true;
        }
        let next_high_g = smooth_step(
            self.high_gain_db,
            target.high_gain_db,
            alpha,
            SMOOTH_EPSILON_DB,
        );
        if (next_high_g - self.high_gain_db).abs() > 0.0 {
            self.high_gain_db = next_high_g;
            changed = true;
        }
        let next_trim = smooth_step(
            self.output_trim_db,
            target.output_trim_db,
            alpha,
            SMOOTH_EPSILON_DB,
        );
        if (next_trim - self.output_trim_db).abs() > 0.0 {
            self.output_trim_db = next_trim;
            changed = true;
        }
        changed
    }

    fn current_params(&self, bypass: bool) -> ChannelParams {
        ChannelParams {
            low_freq_hz: self.low_freq_hz,
            high_freq_hz: self.high_freq_hz,
            low_gain_db: self.low_gain_db,
            high_gain_db: self.high_gain_db,
            output_trim_db: self.output_trim_db,
            bypass,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelProcessor {
    low_shelf: BiquadState,
    high_shelf: BiquadState,
    low_coeffs: BiquadCoeffs,
    high_coeffs: BiquadCoeffs,
    trim_amp: f64,
    smoother: ChannelSmoother,
}

impl ChannelProcessor {
    fn new(
        sample_rate_hz: f64,
        params: ChannelParams,
        slope_mode: BaxandallSlopeMode,
    ) -> Result<Self, BaxandallError> {
        let low_coeffs = compute_low_shelf_coeffs(
            sample_rate_hz,
            params.low_freq_hz,
            params.low_gain_db,
            slope_mode,
        )?;
        let high_coeffs = compute_high_shelf_coeffs(
            sample_rate_hz,
            params.high_freq_hz,
            params.high_gain_db,
            slope_mode,
        )?;
        Ok(Self {
            low_shelf: BiquadState::zero(),
            high_shelf: BiquadState::zero(),
            low_coeffs,
            high_coeffs,
            trim_amp: db_to_amp(params.output_trim_db),
            smoother: ChannelSmoother::from_params(params),
        })
    }

    fn reset(&mut self) {
        self.low_shelf.reset();
        self.high_shelf.reset();
    }

    fn refresh_coeffs(&mut self, sample_rate_hz: f64, slope_mode: BaxandallSlopeMode) {
        if let Ok(c) = compute_low_shelf_coeffs(
            sample_rate_hz,
            self.smoother.low_freq_hz,
            self.smoother.low_gain_db,
            slope_mode,
        ) {
            self.low_coeffs = c;
        }
        if let Ok(c) = compute_high_shelf_coeffs(
            sample_rate_hz,
            self.smoother.high_freq_hz,
            self.smoother.high_gain_db,
            slope_mode,
        ) {
            self.high_coeffs = c;
        }
        let amp = db_to_amp(self.smoother.output_trim_db);
        self.trim_amp = if amp.is_finite() { amp } else { 1.0 };
    }

    fn process_sample(
        &mut self,
        input: f64,
        target: ChannelParams,
        sample_rate_hz: f64,
        slope_mode: BaxandallSlopeMode,
        smooth_alpha: f64,
    ) -> (f64, bool) {
        if self.smoother.advance(target, smooth_alpha) {
            self.refresh_coeffs(sample_rate_hz, slope_mode);
        }
        if target.bypass {
            let safe = if input.is_finite() {
                flush_denormal_f64(input)
            } else {
                return (0.0, true);
            };
            self.reset();
            return (safe, false);
        }
        let (mid, flush_low) = self.low_shelf.process_sample(input, self.low_coeffs);
        let (out_raw, flush_high) = self.high_shelf.process_sample(mid, self.high_coeffs);
        let scaled = out_raw * self.trim_amp;
        if !scaled.is_finite() {
            self.reset();
            return (0.0, true);
        }
        (flush_denormal_f64(scaled), flush_low || flush_high)
    }

    fn magnitude_response_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let low_mag = self
            .low_coeffs
            .magnitude_response_at(freq_hz, sample_rate_hz);
        let high_mag = self
            .high_coeffs
            .magnitude_response_at(freq_hz, sample_rate_hz);
        sanitize_f64(low_mag * high_mag * self.trim_amp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaxandallToneStackDsp {
    config: BaxandallConfig,
    left: ChannelProcessor,
    right: ChannelProcessor,
    smooth_alpha: f64,
    non_finite_flushes: u64,
    peak_left: f32,
    peak_right: f32,
}

impl BaxandallToneStackDsp {
    pub fn new(mut config: BaxandallConfig) -> Result<Self, BaxandallError> {
        if matches!(config.link_mode, StereoLinkMode::Linked) {
            config.right = config.left;
        }
        validate_config(&config)?;
        let left = ChannelProcessor::new(config.sample_rate_hz, config.left, config.slope_mode)?;
        let right = ChannelProcessor::new(config.sample_rate_hz, config.right, config.slope_mode)?;
        let smooth_alpha = compute_smoothing_alpha(config.sample_rate_hz, config.smoothing_ms);
        Ok(Self {
            config,
            left,
            right,
            smooth_alpha,
            non_finite_flushes: 0,
            peak_left: 0.0,
            peak_right: 0.0,
        })
    }

    pub fn with_sample_rate(sample_rate_hz: f64) -> Result<Self, BaxandallError> {
        let config = BaxandallConfig {
            sample_rate_hz,
            ..BaxandallConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> BaxandallConfig {
        self.config
    }

    pub fn set_config(&mut self, mut config: BaxandallConfig) -> Result<(), BaxandallError> {
        if matches!(config.link_mode, StereoLinkMode::Linked) {
            config.right = config.left;
        }
        validate_config(&config)?;
        self.config = config;
        self.smooth_alpha = compute_smoothing_alpha(config.sample_rate_hz, config.smoothing_ms);
        Ok(())
    }

    pub fn set_link_mode(&mut self, mode: StereoLinkMode) {
        self.config.link_mode = mode;
        if matches!(mode, StereoLinkMode::Linked) {
            self.config.right = self.config.left;
        }
    }

    pub fn set_slope_mode(&mut self, mode: BaxandallSlopeMode) {
        self.config.slope_mode = mode;
        self.left.refresh_coeffs(self.config.sample_rate_hz, mode);
        self.right.refresh_coeffs(self.config.sample_rate_hz, mode);
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), BaxandallError> {
        validate_smoothing(smoothing_ms)?;
        self.config.smoothing_ms = smoothing_ms;
        self.smooth_alpha = compute_smoothing_alpha(self.config.sample_rate_hz, smoothing_ms);
        Ok(())
    }

    pub fn set_left_params(&mut self, params: ChannelParams) -> Result<(), BaxandallError> {
        validate_channel_params(&params, self.config.sample_rate_hz)?;
        self.config.left = params;
        if matches!(self.config.link_mode, StereoLinkMode::Linked) {
            self.config.right = params;
        }
        Ok(())
    }

    pub fn set_right_params(&mut self, params: ChannelParams) -> Result<(), BaxandallError> {
        validate_channel_params(&params, self.config.sample_rate_hz)?;
        if matches!(self.config.link_mode, StereoLinkMode::Linked) {
            self.config.left = params;
            self.config.right = params;
        } else {
            self.config.right = params;
        }
        Ok(())
    }

    pub fn set_linked_params(&mut self, params: ChannelParams) -> Result<(), BaxandallError> {
        validate_channel_params(&params, self.config.sample_rate_hz)?;
        self.config.left = params;
        self.config.right = params;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), BaxandallError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_channel_params(&self.config.left, sample_rate_hz)?;
        validate_channel_params(&self.config.right, sample_rate_hz)?;
        self.config.sample_rate_hz = sample_rate_hz;
        self.smooth_alpha = compute_smoothing_alpha(sample_rate_hz, self.config.smoothing_ms);
        self.left
            .refresh_coeffs(sample_rate_hz, self.config.slope_mode);
        self.right
            .refresh_coeffs(sample_rate_hz, self.config.slope_mode);
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.left.smoother.snap_to(self.config.left);
        self.right.smoother.snap_to(self.config.right);
        self.left
            .refresh_coeffs(self.config.sample_rate_hz, self.config.slope_mode);
        self.right
            .refresh_coeffs(self.config.sample_rate_hz, self.config.slope_mode);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn reset_telemetry(&mut self) {
        self.non_finite_flushes = 0;
        self.peak_left = 0.0;
        self.peak_right = 0.0;
    }

    pub fn telemetry(&self) -> BaxandallTelemetry {
        BaxandallTelemetry {
            non_finite_flushes: self.non_finite_flushes,
            low_freq_left_hz: self.left.smoother.low_freq_hz,
            high_freq_left_hz: self.left.smoother.high_freq_hz,
            low_freq_right_hz: self.right.smoother.low_freq_hz,
            high_freq_right_hz: self.right.smoother.high_freq_hz,
            peak_left: self.peak_left,
            peak_right: self.peak_right,
        }
    }

    pub fn left_coeffs(&self) -> (BiquadCoeffs, BiquadCoeffs) {
        (self.left.low_coeffs, self.left.high_coeffs)
    }

    pub fn right_coeffs(&self) -> (BiquadCoeffs, BiquadCoeffs) {
        (self.right.low_coeffs, self.right.high_coeffs)
    }

    pub fn current_left_params(&self) -> ChannelParams {
        self.left.smoother.current_params(self.config.left.bypass)
    }

    pub fn current_right_params(&self) -> ChannelParams {
        self.right.smoother.current_params(self.config.right.bypass)
    }

    pub fn magnitude_response_left(&self, freq_hz: f64) -> f64 {
        self.left
            .magnitude_response_at(freq_hz, self.config.sample_rate_hz)
    }

    pub fn magnitude_response_right(&self, freq_hz: f64) -> f64 {
        self.right
            .magnitude_response_at(freq_hz, self.config.sample_rate_hz)
    }

    pub fn process_frame_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let right_target = if matches!(self.config.link_mode, StereoLinkMode::Linked) {
            self.config.left
        } else {
            self.config.right
        };
        let (out_l, flush_l) = self.left.process_sample(
            left,
            self.config.left,
            self.config.sample_rate_hz,
            self.config.slope_mode,
            self.smooth_alpha,
        );
        let (out_r, flush_r) = self.right.process_sample(
            right,
            right_target,
            self.config.sample_rate_hz,
            self.config.slope_mode,
            self.smooth_alpha,
        );
        if flush_l {
            self.non_finite_flushes = self.non_finite_flushes.saturating_add(1);
        }
        if flush_r {
            self.non_finite_flushes = self.non_finite_flushes.saturating_add(1);
        }
        let abs_l = out_l.abs() as f32;
        let abs_r = out_r.abs() as f32;
        if abs_l.is_finite() && abs_l > self.peak_left {
            self.peak_left = abs_l;
        }
        if abs_r.is_finite() && abs_r > self.peak_right {
            self.peak_right = abs_r;
        }
        (out_l, out_r)
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame_f64(left as f64, right as f64);
        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BaxandallError> {
        if left.len() != right.len() {
            return Err(BaxandallError::InvalidBlockLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_block_f64_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), BaxandallError> {
        if left.len() != right.len() {
            return Err(BaxandallError::InvalidBlockLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame_f64(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(&mut self, buffer: &mut [f32]) {
        let pairs = buffer.len() / 2;
        for idx in 0..pairs {
            let base = idx * 2;
            let (out_l, out_r) = self.process_frame(buffer[base], buffer[base + 1]);
            buffer[base] = out_l;
            buffer[base + 1] = out_r;
        }
    }
}

pub fn validate_config(config: &BaxandallConfig) -> Result<(), BaxandallError> {
    validate_sample_rate(config.sample_rate_hz)?;
    validate_smoothing(config.smoothing_ms)?;
    validate_channel_params(&config.left, config.sample_rate_hz)?;
    validate_channel_params(&config.right, config.sample_rate_hz)?;
    Ok(())
}

pub fn compute_low_shelf_coeffs(
    sample_rate_hz: f64,
    corner_hz: f64,
    gain_db: f64,
    slope_mode: BaxandallSlopeMode,
) -> Result<BiquadCoeffs, BaxandallError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_corner(corner_hz, sample_rate_hz, true)?;
    validate_gain(gain_db)?;
    if gain_db.abs() < FLAT_GAIN_EPSILON_DB {
        return Ok(BiquadCoeffs::identity());
    }
    let coeffs = match slope_mode {
        BaxandallSlopeMode::FirstOrderBroad => {
            let v = db_to_amp(gain_db.abs());
            let k = approx_tan(PI * corner_hz / sample_rate_hz);
            if gain_db >= 0.0 {
                normalize_first_order(1.0 + v * k, v * k - 1.0, 1.0 + k, k - 1.0)
            } else {
                normalize_first_order(1.0 + k, k - 1.0, 1.0 + v * k, v * k - 1.0)
            }
        }
        BaxandallSlopeMode::SecondOrderGentle => {
            let a = approx_pow10(gain_db / 40.0);
            let omega = TAU * corner_hz / sample_rate_hz;
            let (sin_w, cos_w) = approx_sin_cos(omega);
            let alpha = sin_w * FRAC_1_SQRT_2;
            let two_sqrt_a_alpha = 2.0 * approx_sqrt(a) * alpha;
            let ap1 = a + 1.0;
            let am1 = a - 1.0;
            let b0 = a * (ap1 - am1 * cos_w + two_sqrt_a_alpha);
            let b1 = 2.0 * a * (am1 - ap1 * cos_w);
            let b2 = a * (ap1 - am1 * cos_w - two_sqrt_a_alpha);
            let a0 = ap1 + am1 * cos_w + two_sqrt_a_alpha;
            let a1 = -2.0 * (am1 + ap1 * cos_w);
            let a2 = ap1 + am1 * cos_w - two_sqrt_a_alpha;
            normalize_second_order(b0, b1, b2, a0, a1, a2)
        }
    };
    Ok(coeffs)
}

pub fn compute_high_shelf_coeffs(
    sample_rate_hz: f64,
    corner_hz: f64,
    gain_db: f64,
    slope_mode: BaxandallSlopeMode,
) -> Result<BiquadCoeffs, BaxandallError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_corner(corner_hz, sample_rate_hz, false)?;
    validate_gain(gain_db)?;
    if gain_db.abs() < FLAT_GAIN_EPSILON_DB {
        return Ok(BiquadCoeffs::identity());
    }
    let coeffs = match slope_mode {
        BaxandallSlopeMode::FirstOrderBroad => {
            let v = db_to_amp(gain_db.abs());
            let k = approx_tan(PI * corner_hz / sample_rate_hz);
            if gain_db >= 0.0 {
                normalize_first_order(v + k, k - v, 1.0 + k, k - 1.0)
            } else {
                normalize_first_order(1.0 + k, k - 1.0, v + k, k - v)
            }
        }
        BaxandallSlopeMode::SecondOrderGentle => {
            let a = approx_pow10(gain_db / 40.0);
            let omega = TAU * corner_hz / sample_rate_hz;
            let (sin_w, cos_w) = approx_sin_cos(omega);
            let alpha = sin_w * FRAC_1_SQRT_2;
            let two_sqrt_a_alpha = 2.0 * approx_sqrt(a) * alpha;
            let ap1 = a + 1.0;
            let am1 = a - 1.0;
            let b0 = a * (ap1 + am1 * cos_w + two_sqrt_a_alpha);
            let b1 = -2.0 * a * (am1 + ap1 * cos_w);
            let b2 = a * (ap1 + am1 * cos_w - two_sqrt_a_alpha);
            let a0 = ap1 - am1 * cos_w + two_sqrt_a_alpha;
            let a1 = 2.0 * (am1 - ap1 * cos_w);
            let a2 = ap1 - am1 * cos_w - two_sqrt_a_alpha;
            normalize_second_order(b0, b1, b2, a0, a1, a2)
        }
    };
    Ok(coeffs)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), BaxandallError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(BaxandallError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_smoothing(smoothing_ms: f64) -> Result<(), BaxandallError> {
    if !smoothing_ms.is_finite()
        || smoothing_ms < MIN_SMOOTHING_MS
        || smoothing_ms > MAX_SMOOTHING_MS
    {
        return Err(BaxandallError::InvalidSmoothing);
    }
    Ok(())
}

fn validate_corner(
    corner_hz: f64,
    sample_rate_hz: f64,
    is_low: bool,
) -> Result<(), BaxandallError> {
    let max_hz = sample_rate_hz * NYQUIST_RATIO_LIMIT;
    if !corner_hz.is_finite() || corner_hz < MIN_CORNER_HZ || corner_hz > max_hz {
        return Err(if is_low {
            BaxandallError::InvalidLowCorner
        } else {
            BaxandallError::InvalidHighCorner
        });
    }
    Ok(())
}

fn validate_gain(gain_db: f64) -> Result<(), BaxandallError> {
    if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
        return Err(BaxandallError::InvalidGain);
    }
    Ok(())
}

fn validate_channel_params(
    params: &ChannelParams,
    sample_rate_hz: f64,
) -> Result<(), BaxandallError> {
    validate_corner(params.low_freq_hz, sample_rate_hz, true)?;
    validate_corner(params.high_freq_hz, sample_rate_hz, false)?;
    if params.low_freq_hz >= params.high_freq_hz {
        return Err(BaxandallError::CornerOrderInvalid);
    }
    validate_gain(params.low_gain_db)?;
    validate_gain(params.high_gain_db)?;
    if !params.output_trim_db.is_finite()
        || params.output_trim_db < MIN_TRIM_DB
        || params.output_trim_db > MAX_TRIM_DB
    {
        return Err(BaxandallError::InvalidTrim);
    }
    Ok(())
}

fn normalize_first_order(b0: f64, b1: f64, a0: f64, a1: f64) -> BiquadCoeffs {
    if a0.abs() <= DIV_EPS || !a0.is_finite() {
        return BiquadCoeffs::identity();
    }
    let inv = 1.0 / a0;
    let coeffs = BiquadCoeffs {
        b0: b0 * inv,
        b1: b1 * inv,
        b2: 0.0,
        a1: a1 * inv,
        a2: 0.0,
    };
    if coeffs.is_finite() {
        coeffs
    } else {
        BiquadCoeffs::identity()
    }
}

fn normalize_second_order(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> BiquadCoeffs {
    if a0.abs() <= DIV_EPS || !a0.is_finite() {
        return BiquadCoeffs::identity();
    }
    let inv = 1.0 / a0;
    let coeffs = BiquadCoeffs {
        b0: b0 * inv,
        b1: b1 * inv,
        b2: b2 * inv,
        a1: a1 * inv,
        a2: a2 * inv,
    };
    if coeffs.is_finite() {
        coeffs
    } else {
        BiquadCoeffs::identity()
    }
}

fn compute_smoothing_alpha(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    let samples = sample_rate_hz * (smoothing_ms * 0.001);
    if !samples.is_finite() || samples <= 1.0 {
        return 1.0;
    }
    let alpha = 1.0 - approx_exp(-1.0 / samples);
    clamp_f64(alpha, 1e-6, 1.0)
}

fn smooth_step(current: f64, target: f64, alpha: f64, eps: f64) -> f64 {
    let diff = target - current;
    if diff.abs() <= eps {
        return target;
    }
    let next = current + diff * alpha;
    if next.is_finite() { next } else { target }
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

fn flush_denormal_f64(value: f64) -> f64 {
    if value.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD_F32 {
        0.0
    } else {
        value
    }
}

fn round_nearest_i32(x: f64) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn approx_exp(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k = round_nearest_i32(clamped * INV_LN_2);
    let r = clamped - (k as f64) * LN_2;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0 + r * (1.0 / 5_040.0 + r * (1.0 / 40_320.0))))))));
    let biased = (k + 1_023) as i64;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2_047 {
        return f64::INFINITY;
    }
    let scale = f64::from_bits((biased as u64) << 52);
    poly * scale
}

fn approx_pow10(x: f64) -> f64 {
    approx_exp(x * LN_10)
}

fn db_to_amp(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    approx_pow10(db / 20.0)
}

fn approx_sin_cos(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let turns = round_nearest_i32(angle / TAU);
    let mut x = angle - (turns as f64) * TAU;
    let mut sign_c = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        sign_c = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        sign_c = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 * (1.0 / 39_916_800.0))))));
    let cos_val = sign_c
        * (1.0
            + x2 * (-0.5
                + x2 * (1.0 / 24.0
                    + x2 * (-1.0 / 720.0
                        + x2 * (1.0 / 40_320.0
                            + x2 * (-1.0 / 3_628_800.0 + x2 * (1.0 / 479_001_600.0)))))));
    (sin_val, cos_val)
}

fn approx_tan(angle: f64) -> f64 {
    let safe_angle = clamp_f64(angle, -PI * 0.499, PI * 0.499);
    let (s, c) = approx_sin_cos(safe_angle);
    if c.abs() <= COS_SINGULARITY_EPS {
        if s >= 0.0 {
            1.0 / COS_SINGULARITY_EPS
        } else {
            -1.0 / COS_SINGULARITY_EPS
        }
    } else {
        s / c
    }
}

fn approx_sqrt(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let half_bits = (x.to_bits() >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(half_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

#[cfg(test)]
mod tests;
