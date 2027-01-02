#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48000.0;
const MIN_WIDTH_PERCENT: f32 = 0.0;
const MAX_WIDTH_PERCENT: f32 = 200.0;
const DEFAULT_WIDTH_PERCENT: f32 = 100.0;
const MIN_BALANCE: f32 = -1.0;
const MAX_BALANCE: f32 = 1.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 2000.0;
const DEFAULT_SMOOTHING_MS: f32 = 12.0;
const INV_SQRT_2: f32 = 0.70710677;
const MINUS_4_5_DB_CENTER: f32 = 0.59460354;
const HALF_PI: f32 = core::f32::consts::FRAC_PI_2;
const QUARTER_PI: f32 = core::f32::consts::FRAC_PI_4;
const LN_10_OVER_20: f32 = 0.115129255;
const CORRELATION_SMOOTH_COEFF: f32 = 0.002;
const EPS_DENOM: f32 = 1.0e-12;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum StereoWidthError {
    InvalidSampleRate,
    InvalidWidthPercent,
    InvalidBalance,
    InvalidMidSideGainDb,
    InvalidOutputTrimDb,
    InvalidSmoothingMs,
    NonFiniteSample,
    ChannelLengthMismatch,
    InvalidInterleavedLength,
}

impl StereoWidthError {
    #[must_use]
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidWidthPercent => "立体声宽度百分比必须为有限值且位于 0% 至 200% 之间",
            Self::InvalidBalance => "左右微调平衡值必须为有限值且位于 -1.0 至 +1.0 之间",
            Self::InvalidMidSideGainDb => {
                "中侧通道增益必须为有限值且位于 -24.0 dB 至 +24.0 dB 之间"
            }
            Self::InvalidOutputTrimDb => "输出微调增益必须为有限值且位于 -24.0 dB 至 +24.0 dB 之间",
            Self::InvalidSmoothingMs => {
                "参数平滑时间常数必须为有限值且位于 0.0 ms 至 2000.0 ms 之间"
            }
            Self::NonFiniteSample => "输入音频采样包含非有限值",
            Self::ChannelLengthMismatch => "左右声道缓冲区长度不一致",
            Self::InvalidInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for StereoWidthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum GainLawMode {
    #[default]
    Minus3Db,
    Minus4_5Db,
    ZeroDb,
}

impl GainLawMode {
    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Minus3Db => "等功率 -3 dB 法则",
            Self::Minus4_5Db => "折中补偿 -4.5 dB 法则",
            Self::ZeroDb => "线性 0 dB 法则",
        }
    }

    #[must_use]
    pub fn center_gain(self) -> f32 {
        match self {
            Self::Minus3Db => INV_SQRT_2,
            Self::Minus4_5Db => MINUS_4_5_DB_CENTER,
            Self::ZeroDb => 1.0,
        }
    }

    #[must_use]
    pub fn balance_gains(self, balance: f32) -> (f32, f32) {
        let clamped = clamp_f32(balance, MIN_BALANCE, MAX_BALANCE);
        let u = (clamped + 1.0) * 0.5;
        match self {
            Self::Minus3Db => {
                let (s, c) = sin_cos_half_pi_f32(u);
                (c, s)
            }
            Self::Minus4_5Db => {
                let (s, c) = sin_cos_half_pi_f32(u);
                (c * sqrt_f32(c), s * sqrt_f32(s))
            }
            Self::ZeroDb => {
                if clamped <= 0.0 {
                    (1.0, 1.0 + clamped)
                } else {
                    (1.0 - clamped, 1.0)
                }
            }
        }
    }
}

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum MidSideNormMode {
    #[default]
    UnityRoundTrip,
    EqualPower,
}

impl MidSideNormMode {
    #[must_use]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UnityRoundTrip => "单位往返归一化",
            Self::EqualPower => "等功率正交归一化",
        }
    }

    #[must_use]
    pub fn encode(self, left: f32, right: f32) -> MidSideFrame {
        match self {
            Self::UnityRoundTrip => MidSideFrame {
                mid: (left + right) * 0.5,
                side: (left - right) * 0.5,
            },
            Self::EqualPower => MidSideFrame {
                mid: (left + right) * INV_SQRT_2,
                side: (left - right) * INV_SQRT_2,
            },
        }
    }

    #[must_use]
    pub fn decode(self, mid: f32, side: f32) -> StereoFrame {
        match self {
            Self::UnityRoundTrip => StereoFrame {
                left: mid + side,
                right: mid - side,
            },
            Self::EqualPower => StereoFrame {
                left: (mid + side) * INV_SQRT_2,
                right: (mid - side) * INV_SQRT_2,
            },
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

impl StereoFrame {
    #[must_use]
    pub fn new(left: f32, right: f32) -> Self {
        Self { left, right }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MidSideFrame {
    pub mid: f32,
    pub side: f32,
}

impl MidSideFrame {
    #[must_use]
    pub fn new(mid: f32, side: f32) -> Self {
        Self { mid, side }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct StereoWidthConfig {
    pub sample_rate: f32,
    pub width_percent: f32,
    pub balance: f32,
    pub mid_gain_db: f32,
    pub side_gain_db: f32,
    pub output_trim_db: f32,
    pub smoothing_ms: f32,
    pub gain_law: GainLawMode,
    pub norm_mode: MidSideNormMode,
    pub swap_lr: bool,
    pub invert_left: bool,
    pub invert_right: bool,
    pub bypass: bool,
}

impl Default for StereoWidthConfig {
    fn default() -> Self {
        Self {
            sample_rate: DEFAULT_SAMPLE_RATE_HZ,
            width_percent: DEFAULT_WIDTH_PERCENT,
            balance: 0.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            output_trim_db: 0.0,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            gain_law: GainLawMode::Minus3Db,
            norm_mode: MidSideNormMode::UnityRoundTrip,
            swap_lr: false,
            invert_left: false,
            invert_right: false,
            bypass: false,
        }
    }
}

impl StereoWidthConfig {
    pub fn validate(&self) -> Result<(), StereoWidthError> {
        validate_sample_rate(self.sample_rate)?;
        validate_width_percent(self.width_percent)?;
        validate_balance(self.balance)?;
        validate_ms_gain_db(self.mid_gain_db)?;
        validate_ms_gain_db(self.side_gain_db)?;
        validate_trim_db(self.output_trim_db)?;
        validate_smoothing_ms(self.smoothing_ms)?;
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct StereoWidthTelemetry {
    pub effective_width_ratio: f32,
    pub left_balance_gain: f32,
    pub right_balance_gain: f32,
    pub mid_gain_linear: f32,
    pub side_gain_linear: f32,
    pub output_trim_linear: f32,
    pub smoothed_correlation: f32,
    pub energy_mid: f32,
    pub energy_side: f32,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    #[must_use]
    pub fn new(initial: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        }
    }

    pub fn set_time_ms(&mut self, smoothing_ms: f32, sample_rate: f32) {
        if smoothing_ms <= 0.0 || sample_rate <= 0.0 {
            self.coeff = 1.0;
            return;
        }
        let tau_samples = smoothing_ms * 0.001 * sample_rate;
        if tau_samples <= EPS_DENOM {
            self.coeff = 1.0;
            return;
        }
        let alpha = 1.0 - exp_neg_f32(1.0 / tau_samples);
        self.coeff = clamp_f32(alpha, 1.0e-6, 1.0);
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    pub fn snap_to_target(&mut self) {
        self.current = self.target;
    }

    #[must_use]
    pub fn current(&self) -> f32 {
        self.current
    }

    #[must_use]
    pub fn target(&self) -> f32 {
        self.target
    }

    #[must_use]
    pub fn coeff(&self) -> f32 {
        self.coeff
    }

    pub fn next(&mut self) -> f32 {
        if self.coeff >= 1.0 {
            self.current = self.target;
            return self.current;
        }
        let delta = self.target - self.current;
        if abs_f32(delta) <= 1.0e-9 {
            self.current = self.target;
        } else {
            self.current += delta * self.coeff;
        }
        self.current
    }

    #[must_use]
    pub fn is_settled(&self, tolerance: f32) -> bool {
        abs_f32(self.target - self.current) <= tolerance
    }
}

#[derive(Copy, Clone, Debug)]
pub struct StereoWidthMidSideDsp {
    config: StereoWidthConfig,
    width_smoother: OnePoleSmoother,
    left_gain_smoother: OnePoleSmoother,
    right_gain_smoother: OnePoleSmoother,
    mid_gain_smoother: OnePoleSmoother,
    side_gain_smoother: OnePoleSmoother,
    trim_gain_smoother: OnePoleSmoother,
    energy_left: f32,
    energy_right: f32,
    cross_lr: f32,
    energy_mid: f32,
    energy_side: f32,
    smoothed_correlation: f32,
}

impl StereoWidthMidSideDsp {
    pub fn new(config: StereoWidthConfig) -> Result<Self, StereoWidthError> {
        config.validate()?;
        let width_ratio = config.width_percent * 0.01;
        let (left_bal, right_bal) = config.gain_law.balance_gains(config.balance);
        let mid_lin = db_to_linear_f32(config.mid_gain_db);
        let side_lin = db_to_linear_f32(config.side_gain_db);
        let trim_lin = db_to_linear_f32(config.output_trim_db);

        let mut width_smoother = OnePoleSmoother::new(width_ratio);
        let mut left_gain_smoother = OnePoleSmoother::new(left_bal);
        let mut right_gain_smoother = OnePoleSmoother::new(right_bal);
        let mut mid_gain_smoother = OnePoleSmoother::new(mid_lin);
        let mut side_gain_smoother = OnePoleSmoother::new(side_lin);
        let mut trim_gain_smoother = OnePoleSmoother::new(trim_lin);

        width_smoother.set_time_ms(config.smoothing_ms, config.sample_rate);
        left_gain_smoother.set_time_ms(config.smoothing_ms, config.sample_rate);
        right_gain_smoother.set_time_ms(config.smoothing_ms, config.sample_rate);
        mid_gain_smoother.set_time_ms(config.smoothing_ms, config.sample_rate);
        side_gain_smoother.set_time_ms(config.smoothing_ms, config.sample_rate);
        trim_gain_smoother.set_time_ms(config.smoothing_ms, config.sample_rate);

        Ok(Self {
            config,
            width_smoother,
            left_gain_smoother,
            right_gain_smoother,
            mid_gain_smoother,
            side_gain_smoother,
            trim_gain_smoother,
            energy_left: 0.0,
            energy_right: 0.0,
            cross_lr: 0.0,
            energy_mid: 0.0,
            energy_side: 0.0,
            smoothed_correlation: 1.0,
        })
    }

    pub fn from_sample_rate(sample_rate: f32) -> Result<Self, StereoWidthError> {
        let config = StereoWidthConfig {
            sample_rate,
            ..StereoWidthConfig::default()
        };
        Self::new(config)
    }

    #[must_use]
    pub fn config(&self) -> StereoWidthConfig {
        self.config
    }

    pub fn apply_config(&mut self, config: StereoWidthConfig) -> Result<(), StereoWidthError> {
        config.validate()?;
        self.config = config;
        self.update_smoother_times();
        self.width_smoother.set_target(config.width_percent * 0.01);
        let (left_bal, right_bal) = config.gain_law.balance_gains(config.balance);
        self.left_gain_smoother.set_target(left_bal);
        self.right_gain_smoother.set_target(right_bal);
        self.mid_gain_smoother
            .set_target(db_to_linear_f32(config.mid_gain_db));
        self.side_gain_smoother
            .set_target(db_to_linear_f32(config.side_gain_db));
        self.trim_gain_smoother
            .set_target(db_to_linear_f32(config.output_trim_db));
        Ok(())
    }

    pub fn set_width_percent(&mut self, width_percent: f32) -> Result<(), StereoWidthError> {
        validate_width_percent(width_percent)?;
        self.config.width_percent = width_percent;
        self.width_smoother.set_target(width_percent * 0.01);
        Ok(())
    }

    pub fn set_balance(&mut self, balance: f32) -> Result<(), StereoWidthError> {
        validate_balance(balance)?;
        self.config.balance = balance;
        let (left_bal, right_bal) = self.config.gain_law.balance_gains(balance);
        self.left_gain_smoother.set_target(left_bal);
        self.right_gain_smoother.set_target(right_bal);
        Ok(())
    }

    pub fn set_mid_gain_db(&mut self, db: f32) -> Result<(), StereoWidthError> {
        validate_ms_gain_db(db)?;
        self.config.mid_gain_db = db;
        self.mid_gain_smoother.set_target(db_to_linear_f32(db));
        Ok(())
    }

    pub fn set_side_gain_db(&mut self, db: f32) -> Result<(), StereoWidthError> {
        validate_ms_gain_db(db)?;
        self.config.side_gain_db = db;
        self.side_gain_smoother.set_target(db_to_linear_f32(db));
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, db: f32) -> Result<(), StereoWidthError> {
        validate_trim_db(db)?;
        self.config.output_trim_db = db;
        self.trim_gain_smoother.set_target(db_to_linear_f32(db));
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f32) -> Result<(), StereoWidthError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.config.smoothing_ms = smoothing_ms;
        self.update_smoother_times();
        Ok(())
    }

    pub fn set_gain_law(&mut self, gain_law: GainLawMode) {
        self.config.gain_law = gain_law;
        let (left_bal, right_bal) = gain_law.balance_gains(self.config.balance);
        self.left_gain_smoother.set_target(left_bal);
        self.right_gain_smoother.set_target(right_bal);
    }

    pub fn set_norm_mode(&mut self, norm_mode: MidSideNormMode) {
        self.config.norm_mode = norm_mode;
    }

    pub fn set_swap_lr(&mut self, swap_lr: bool) {
        self.config.swap_lr = swap_lr;
    }

    pub fn set_polarity(&mut self, invert_left: bool, invert_right: bool) {
        self.config.invert_left = invert_left;
        self.config.invert_right = invert_right;
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn snap_parameters(&mut self) {
        self.width_smoother.snap_to_target();
        self.left_gain_smoother.snap_to_target();
        self.right_gain_smoother.snap_to_target();
        self.mid_gain_smoother.snap_to_target();
        self.side_gain_smoother.snap_to_target();
        self.trim_gain_smoother.snap_to_target();
    }

    pub fn reset_state(&mut self) {
        self.snap_parameters();
        self.energy_left = 0.0;
        self.energy_right = 0.0;
        self.cross_lr = 0.0;
        self.energy_mid = 0.0;
        self.energy_side = 0.0;
        self.smoothed_correlation = 1.0;
    }

    pub fn process_sample(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<StereoFrame, StereoWidthError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(StereoWidthError::NonFiniteSample);
        }

        let width_ratio = self.width_smoother.next();
        let left_bal = self.left_gain_smoother.next();
        let right_bal = self.right_gain_smoother.next();
        let mid_lin = self.mid_gain_smoother.next();
        let side_lin = self.side_gain_smoother.next();
        let trim_lin = self.trim_gain_smoother.next();

        if self.config.bypass {
            self.update_meters(left, right, (left + right) * 0.5, (left - right) * 0.5);
            return Ok(StereoFrame::new(left, right));
        }

        let (mut in_l, mut in_r) = if self.config.swap_lr {
            (right, left)
        } else {
            (left, right)
        };
        if self.config.invert_left {
            in_l = -in_l;
        }
        if self.config.invert_right {
            in_r = -in_r;
        }

        let ms = self.config.norm_mode.encode(in_l, in_r);
        let scaled_mid = ms.mid * mid_lin;
        let scaled_side = ms.side * width_ratio * side_lin;
        let decoded = self.config.norm_mode.decode(scaled_mid, scaled_side);

        let out_l = decoded.left * left_bal * trim_lin;
        let out_r = decoded.right * right_bal * trim_lin;

        if !out_l.is_finite() || !out_r.is_finite() {
            return Err(StereoWidthError::NonFiniteSample);
        }

        self.update_meters(out_l, out_r, scaled_mid, scaled_side);
        Ok(StereoFrame::new(out_l, out_r))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), StereoWidthError> {
        if left.len() != right.len() {
            return Err(StereoWidthError::ChannelLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let out = self.process_sample(left[idx], right[idx])?;
            left[idx] = out.left;
            right[idx] = out.right;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), StereoWidthError> {
        if buffer.len() % 2 != 0 {
            return Err(StereoWidthError::InvalidInterleavedLength);
        }
        let mut idx = 0usize;
        while idx < buffer.len() {
            let out = self.process_sample(buffer[idx], buffer[idx + 1])?;
            buffer[idx] = out.left;
            buffer[idx + 1] = out.right;
            idx += 2;
        }
        Ok(())
    }

    #[must_use]
    pub fn telemetry(&self) -> StereoWidthTelemetry {
        StereoWidthTelemetry {
            effective_width_ratio: self.width_smoother.current(),
            left_balance_gain: self.left_gain_smoother.current(),
            right_balance_gain: self.right_gain_smoother.current(),
            mid_gain_linear: self.mid_gain_smoother.current(),
            side_gain_linear: self.side_gain_smoother.current(),
            output_trim_linear: self.trim_gain_smoother.current(),
            smoothed_correlation: self.smoothed_correlation,
            energy_mid: self.energy_mid,
            energy_side: self.energy_side,
        }
    }

    fn update_smoother_times(&mut self) {
        let ms = self.config.smoothing_ms;
        let sr = self.config.sample_rate;
        self.width_smoother.set_time_ms(ms, sr);
        self.left_gain_smoother.set_time_ms(ms, sr);
        self.right_gain_smoother.set_time_ms(ms, sr);
        self.mid_gain_smoother.set_time_ms(ms, sr);
        self.side_gain_smoother.set_time_ms(ms, sr);
        self.trim_gain_smoother.set_time_ms(ms, sr);
    }

    fn update_meters(&mut self, left: f32, right: f32, mid: f32, side: f32) {
        let k = CORRELATION_SMOOTH_COEFF;
        let keep = 1.0 - k;
        self.energy_left = keep * self.energy_left + k * (left * left);
        self.energy_right = keep * self.energy_right + k * (right * right);
        self.cross_lr = keep * self.cross_lr + k * (left * right);
        self.energy_mid = keep * self.energy_mid + k * (mid * mid);
        self.energy_side = keep * self.energy_side + k * (side * side);

        let denom = sqrt_f32(self.energy_left * self.energy_right);
        if denom > EPS_DENOM {
            let corr = clamp_f32(self.cross_lr / denom, -1.0, 1.0);
            self.smoothed_correlation = corr;
        } else {
            self.smoothed_correlation = 0.0;
        }
    }
}

pub fn width_scale_from_percent(width_percent: f32) -> Result<(f32, f32), StereoWidthError> {
    validate_width_percent(width_percent)?;
    let ratio = width_percent * 0.01;
    Ok((1.0, ratio))
}

pub fn compensated_width_ms_gains(width_percent: f32) -> Result<(f32, f32), StereoWidthError> {
    validate_width_percent(width_percent)?;
    let u = clamp_f32(width_percent / MAX_WIDTH_PERCENT, 0.0, 1.0);
    let (s, c) = sin_cos_half_pi_f32(u);
    Ok((c * 1.4142135, s * 1.4142135))
}

pub fn encode_mid_side(left: f32, right: f32, mode: MidSideNormMode) -> MidSideFrame {
    mode.encode(left, right)
}

pub fn decode_mid_side(mid: f32, side: f32, mode: MidSideNormMode) -> StereoFrame {
    mode.decode(mid, side)
}

fn validate_sample_rate(sample_rate: f32) -> Result<(), StereoWidthError> {
    if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate)
    {
        return Err(StereoWidthError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_width_percent(width_percent: f32) -> Result<(), StereoWidthError> {
    if !width_percent.is_finite()
        || !(MIN_WIDTH_PERCENT..=MAX_WIDTH_PERCENT).contains(&width_percent)
    {
        return Err(StereoWidthError::InvalidWidthPercent);
    }
    Ok(())
}

fn validate_balance(balance: f32) -> Result<(), StereoWidthError> {
    if !balance.is_finite() || !(MIN_BALANCE..=MAX_BALANCE).contains(&balance) {
        return Err(StereoWidthError::InvalidBalance);
    }
    Ok(())
}

fn validate_ms_gain_db(db: f32) -> Result<(), StereoWidthError> {
    if !db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&db) {
        return Err(StereoWidthError::InvalidMidSideGainDb);
    }
    Ok(())
}

fn validate_trim_db(db: f32) -> Result<(), StereoWidthError> {
    if !db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&db) {
        return Err(StereoWidthError::InvalidOutputTrimDb);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f32) -> Result<(), StereoWidthError> {
    if !smoothing_ms.is_finite() || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
        return Err(StereoWidthError::InvalidSmoothingMs);
    }
    Ok(())
}

#[must_use]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[must_use]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[must_use]
fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut scaled = x;
    let mut shift = 0i32;
    while scaled >= 4.0 {
        scaled *= 0.25;
        shift += 1;
    }
    while scaled < 0.25 {
        scaled *= 4.0;
        shift -= 1;
    }
    let mut guess = 0.5 * (scaled + 1.0);
    let mut iter = 0usize;
    while iter < 7 {
        guess = 0.5 * (guess + scaled / guess);
        iter += 1;
    }
    while shift > 0 {
        guess *= 2.0;
        shift -= 1;
    }
    while shift < 0 {
        guess *= 0.5;
        shift += 1;
    }
    guess
}

#[must_use]
fn sin_cos_half_pi_f32(u: f32) -> (f32, f32) {
    let t = clamp_f32(u, 0.0, 1.0);
    let theta = t * HALF_PI;
    if theta <= QUARTER_PI {
        let s = sin_small_f32(theta);
        let c = cos_small_f32(theta);
        (s, c)
    } else {
        let comp = HALF_PI - theta;
        let s = cos_small_f32(comp);
        let c = sin_small_f32(comp);
        (s, c)
    }
}

#[must_use]
fn sin_small_f32(x: f32) -> f32 {
    let x2 = x * x;
    let term = x2 * (1.0 / 5040.0) - (1.0 / 120.0);
    let poly = x2 * term + (1.0 / 6.0);
    x * (1.0 - x2 * poly)
}

#[must_use]
fn cos_small_f32(x: f32) -> f32 {
    let x2 = x * x;
    let inner = x2 * (1.0 / 40320.0) - (1.0 / 720.0);
    let mid = x2 * inner + (1.0 / 24.0);
    1.0 - x2 * (0.5 - x2 * mid)
}

#[must_use]
fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 1.0;
    }
    if x < -80.0 {
        return 0.0;
    }
    if x > 80.0 {
        return 5.540622e34;
    }
    let mut reduced = x;
    let mut squarings = 0usize;
    while abs_f32(reduced) > 0.25 && squarings < 12 {
        reduced *= 0.5;
        squarings += 1;
    }
    let mut y = 1.0 + reduced;
    let mut power = reduced;
    let mut fact = 1.0;
    let mut n = 2usize;
    while n <= 8 {
        power *= reduced;
        fact *= n as f32;
        y += power / fact;
        n += 1;
    }
    let mut s = 0usize;
    while s < squarings {
        y *= y;
        s += 1;
    }
    y
}

#[must_use]
fn exp_neg_f32(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    exp_f32(-x)
}

#[must_use]
fn db_to_linear_f32(db: f32) -> f32 {
    exp_f32(db * LN_10_OVER_20)
}

#[cfg(test)]
mod tests;
