#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_4: f64 = core::f64::consts::FRAC_PI_4;
const LN_2: f64 = core::f64::consts::LN_2;
const LOG10_E: f64 = core::f64::consts::LOG10_E;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

const MIN_DC_CUTOFF_HZ: f64 = 1.0;
const MAX_DC_CUTOFF_HZ: f64 = 20.0;
const DEFAULT_DC_CUTOFF_HZ: f64 = 5.0;

const MIN_SUBSONIC_CUTOFF_HZ: f64 = 15.0;
const MAX_SUBSONIC_CUTOFF_HZ: f64 = 60.0;
const DEFAULT_SUBSONIC_CUTOFF_HZ: f64 = 30.0;

const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 1_000.0;
const DEFAULT_SMOOTHING_MS: f64 = 20.0;

const MIN_METER_MS: f64 = 10.0;
const MAX_METER_MS: f64 = 5_000.0;
const DEFAULT_METER_MS: f64 = 100.0;

const DENORMAL_FLOOR: f64 = 1.0e-30;
const MIN_DBFS: f64 = -120.0;
const CUTOFF_EPS_HZ: f64 = 1.0e-6;
const CROSSFADE_EPS: f64 = 1.0e-7;
const MAX_DC_POLE: f64 = 0.999_999;

const Q_BUTTERWORTH_2ND: f64 = core::f64::consts::FRAC_1_SQRT_2;
const Q_BUTTERWORTH_4TH_STAGE1: f64 = 0.541_196_100_146_197;
const Q_BUTTERWORTH_4TH_STAGE2: f64 = 1.306_562_964_876_376_6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CascadeError {
    InvalidSampleRate,
    InvalidDcCutoff,
    InvalidSubsonicCutoff,
    InvalidSmoothingTime,
    InvalidMeterTimeConstant,
    NonFiniteParameter,
}

impl CascadeError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，允许范围为 8000 Hz 至 768000 Hz。",
            Self::InvalidDcCutoff => "直流隔直截止频率无效，允许范围为 1 Hz 至 20 Hz。",
            Self::InvalidSubsonicCutoff => "次声波高通截止频率无效，允许范围为 15 Hz 至 60 Hz。",
            Self::InvalidSmoothingTime => "参数平滑时间无效，允许范围为 0 ms 至 1000 ms。",
            Self::InvalidMeterTimeConstant => "直流计量时间常数无效，允许范围为 10 ms 至 5000 ms。",
            Self::NonFiniteParameter => "检测到非有限参数值（NaN 或无穷大）。",
        }
    }
}

impl fmt::Display for CascadeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighpassSlope {
    Bypass,
    Slope12DbPerOct,
    Slope24DbPerOct,
}

impl HighpassSlope {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bypass => "旁通（仅 DC 隔直）",
            Self::Slope12DbPerOct => "二阶 12 dB/oct 巴特沃斯",
            Self::Slope24DbPerOct => "四阶 24 dB/oct 巴特沃斯",
        }
    }

    pub fn stage_count(self) -> usize {
        match self {
            Self::Bypass => 0,
            Self::Slope12DbPerOct => 1,
            Self::Slope24DbPerOct => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CascadeConfig {
    pub sample_rate_hz: f64,
    pub dc_blocker_enabled: bool,
    pub dc_cutoff_hz: f64,
    pub subsonic_slope: HighpassSlope,
    pub subsonic_cutoff_hz: f64,
    pub smoothing_ms: f64,
    pub meter_time_constant_ms: f64,
}

impl Default for CascadeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            dc_blocker_enabled: true,
            dc_cutoff_hz: DEFAULT_DC_CUTOFF_HZ,
            subsonic_slope: HighpassSlope::Slope24DbPerOct,
            subsonic_cutoff_hz: DEFAULT_SUBSONIC_CUTOFF_HZ,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            meter_time_constant_ms: DEFAULT_METER_MS,
        }
    }
}

impl CascadeConfig {
    pub fn validate(&self) -> Result<(), CascadeError> {
        if !self.sample_rate_hz.is_finite()
            || !self.dc_cutoff_hz.is_finite()
            || !self.subsonic_cutoff_hz.is_finite()
            || !self.smoothing_ms.is_finite()
            || !self.meter_time_constant_ms.is_finite()
        {
            return Err(CascadeError::NonFiniteParameter);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(CascadeError::InvalidSampleRate);
        }
        if !(MIN_DC_CUTOFF_HZ..=MAX_DC_CUTOFF_HZ).contains(&self.dc_cutoff_hz) {
            return Err(CascadeError::InvalidDcCutoff);
        }
        if !(MIN_SUBSONIC_CUTOFF_HZ..=MAX_SUBSONIC_CUTOFF_HZ).contains(&self.subsonic_cutoff_hz) {
            return Err(CascadeError::InvalidSubsonicCutoff);
        }
        if !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&self.smoothing_ms) {
            return Err(CascadeError::InvalidSmoothingTime);
        }
        if !(MIN_METER_MS..=MAX_METER_MS).contains(&self.meter_time_constant_ms) {
            return Err(CascadeError::InvalidMeterTimeConstant);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcMeterSnapshot {
    pub input_dc_linear: f64,
    pub output_dc_linear: f64,
    pub input_dc_dbfs: f64,
    pub output_dc_dbfs: f64,
    pub dc_rejection_db: f64,
    pub active_dc_cutoff_hz: f64,
    pub active_subsonic_cutoff_hz: f64,
    pub active_slope: HighpassSlope,
    pub non_finite_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct DcBlockerState {
    x1: f64,
    y1: f64,
    pole: f64,
    gain: f64,
}

impl DcBlockerState {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let (pole, gain) = compute_dc_blocker_coeffs(cutoff_hz, sample_rate_hz);
        Self {
            x1: 0.0,
            y1: 0.0,
            pole,
            gain,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let (pole, gain) = compute_dc_blocker_coeffs(cutoff_hz, sample_rate_hz);
        self.pole = pole;
        self.gain = gain;
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let y = self.gain * (input - self.x1) + self.pole * self.y1;
        self.x1 = flush_denormal(input);
        self.y1 = flush_denormal(y);
        self.y1
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadHighpass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadHighpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let (b0, b1, b2, a1, a2) = compute_highpass_biquad(cutoff_hz, sample_rate_hz, q);
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_params(&mut self, cutoff_hz: f64, sample_rate_hz: f64, q: f64) {
        let (b0, b1, b2, a1, a2) = compute_highpass_biquad(cutoff_hz, sample_rate_hz, q);
        self.b0 = b0;
        self.b1 = b1;
        self.b2 = b2;
        self.a1 = a1;
        self.a2 = a2;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let y = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * y);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelCore {
    dc_blocker: DcBlockerState,
    hp12: BiquadHighpass,
    hp24_stage1: BiquadHighpass,
    hp24_stage2: BiquadHighpass,
    input_dc_est: f64,
    output_dc_est: f64,
}

impl ChannelCore {
    fn new(config: &CascadeConfig) -> Self {
        Self {
            dc_blocker: DcBlockerState::new(config.dc_cutoff_hz, config.sample_rate_hz),
            hp12: BiquadHighpass::new(
                config.subsonic_cutoff_hz,
                config.sample_rate_hz,
                Q_BUTTERWORTH_2ND,
            ),
            hp24_stage1: BiquadHighpass::new(
                config.subsonic_cutoff_hz,
                config.sample_rate_hz,
                Q_BUTTERWORTH_4TH_STAGE1,
            ),
            hp24_stage2: BiquadHighpass::new(
                config.subsonic_cutoff_hz,
                config.sample_rate_hz,
                Q_BUTTERWORTH_4TH_STAGE2,
            ),
            input_dc_est: 0.0,
            output_dc_est: 0.0,
        }
    }

    fn update_dc_coeffs(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.dc_blocker.set_cutoff(cutoff_hz, sample_rate_hz);
    }

    fn update_subsonic_coeffs(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.hp12
            .set_params(cutoff_hz, sample_rate_hz, Q_BUTTERWORTH_2ND);
        self.hp24_stage1
            .set_params(cutoff_hz, sample_rate_hz, Q_BUTTERWORTH_4TH_STAGE1);
        self.hp24_stage2
            .set_params(cutoff_hz, sample_rate_hz, Q_BUTTERWORTH_4TH_STAGE2);
    }

    fn reset(&mut self) {
        self.dc_blocker.reset();
        self.hp12.reset();
        self.hp24_stage1.reset();
        self.hp24_stage2.reset();
        self.input_dc_est = 0.0;
        self.output_dc_est = 0.0;
    }

    fn process_sample(
        &mut self,
        input: f64,
        dc_mix: f64,
        w_hp12: f64,
        w_hp24: f64,
        meter_alpha: f64,
    ) -> f64 {
        self.input_dc_est =
            flush_denormal(self.input_dc_est + meter_alpha * (input - self.input_dc_est));

        let dc_out = self.dc_blocker.process(input);
        let after_dc = input + dc_mix * (dc_out - input);

        let y12 = self.hp12.process(after_dc);
        let y24 = self.hp24_stage2.process(self.hp24_stage1.process(after_dc));

        let w_bypass = (1.0 - w_hp12 - w_hp24).clamp(0.0, 1.0);
        let output = flush_denormal(w_bypass * after_dc + w_hp12 * y12 + w_hp24 * y24);

        self.output_dc_est =
            flush_denormal(self.output_dc_est + meter_alpha * (output - self.output_dc_est));
        output
    }
}

#[derive(Debug, Clone, Copy)]
struct SharedControlState {
    sample_rate_hz: f64,
    smoothing_alpha: f64,
    meter_alpha: f64,
    dc_blocker_enabled: bool,
    target_dc_mix: f64,
    current_dc_mix: f64,
    target_dc_cutoff_hz: f64,
    current_dc_cutoff_hz: f64,
    target_subsonic_cutoff_hz: f64,
    current_subsonic_cutoff_hz: f64,
    target_slope: HighpassSlope,
    w_hp12: f64,
    w_hp24: f64,
    non_finite_samples: u64,
}

impl SharedControlState {
    fn new(config: &CascadeConfig) -> Self {
        let dc_mix = if config.dc_blocker_enabled { 1.0 } else { 0.0 };
        let (w_hp12, w_hp24) = slope_weights(config.subsonic_slope);
        Self {
            sample_rate_hz: config.sample_rate_hz,
            smoothing_alpha: one_pole_alpha_from_ms(config.smoothing_ms, config.sample_rate_hz),
            meter_alpha: one_pole_alpha_from_ms(
                config.meter_time_constant_ms,
                config.sample_rate_hz,
            ),
            dc_blocker_enabled: config.dc_blocker_enabled,
            target_dc_mix: dc_mix,
            current_dc_mix: dc_mix,
            target_dc_cutoff_hz: config.dc_cutoff_hz,
            current_dc_cutoff_hz: config.dc_cutoff_hz,
            target_subsonic_cutoff_hz: config.subsonic_cutoff_hz,
            current_subsonic_cutoff_hz: config.subsonic_cutoff_hz,
            target_slope: config.subsonic_slope,
            w_hp12,
            w_hp24,
            non_finite_samples: 0,
        }
    }

    fn advance(&mut self) -> (bool, bool) {
        let mut dc_changed = false;
        let dc_diff = self.target_dc_cutoff_hz - self.current_dc_cutoff_hz;
        if abs_f64(dc_diff) > CUTOFF_EPS_HZ {
            if self.smoothing_alpha >= 1.0 {
                self.current_dc_cutoff_hz = self.target_dc_cutoff_hz;
            } else {
                self.current_dc_cutoff_hz += self.smoothing_alpha * dc_diff;
            }
            dc_changed = true;
        } else if dc_diff != 0.0 {
            self.current_dc_cutoff_hz = self.target_dc_cutoff_hz;
            dc_changed = true;
        }

        let mut sub_changed = false;
        let sub_diff = self.target_subsonic_cutoff_hz - self.current_subsonic_cutoff_hz;
        if abs_f64(sub_diff) > CUTOFF_EPS_HZ {
            if self.smoothing_alpha >= 1.0 {
                self.current_subsonic_cutoff_hz = self.target_subsonic_cutoff_hz;
            } else {
                self.current_subsonic_cutoff_hz += self.smoothing_alpha * sub_diff;
            }
            sub_changed = true;
        } else if sub_diff != 0.0 {
            self.current_subsonic_cutoff_hz = self.target_subsonic_cutoff_hz;
            sub_changed = true;
        }

        let mix_diff = self.target_dc_mix - self.current_dc_mix;
        if abs_f64(mix_diff) > CROSSFADE_EPS {
            self.current_dc_mix += self.smoothing_alpha * mix_diff;
        } else {
            self.current_dc_mix = self.target_dc_mix;
        }

        let (target_12, target_24) = slope_weights(self.target_slope);
        let d12 = target_12 - self.w_hp12;
        if abs_f64(d12) > CROSSFADE_EPS {
            self.w_hp12 += self.smoothing_alpha * d12;
        } else {
            self.w_hp12 = target_12;
        }

        let d24 = target_24 - self.w_hp24;
        if abs_f64(d24) > CROSSFADE_EPS {
            self.w_hp24 += self.smoothing_alpha * d24;
        } else {
            self.w_hp24 = target_24;
        }

        (dc_changed, sub_changed)
    }

    fn snap_to_targets(&mut self) {
        self.current_dc_mix = self.target_dc_mix;
        self.current_dc_cutoff_hz = self.target_dc_cutoff_hz;
        self.current_subsonic_cutoff_hz = self.target_subsonic_cutoff_hz;
        let (w12, w24) = slope_weights(self.target_slope);
        self.w_hp12 = w12;
        self.w_hp24 = w24;
    }

    fn sanitize(&mut self, sample: f64) -> f64 {
        if sample.is_finite() {
            sample
        } else {
            self.non_finite_samples = self.non_finite_samples.saturating_add(1);
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct DcBlockerSubsonicCascade {
    control: SharedControlState,
    channel: ChannelCore,
}

impl DcBlockerSubsonicCascade {
    pub fn new(config: CascadeConfig) -> Result<Self, CascadeError> {
        config.validate()?;
        Ok(Self {
            control: SharedControlState::new(&config),
            channel: ChannelCore::new(&config),
        })
    }

    pub fn set_dc_blocker_enabled(&mut self, enabled: bool) {
        self.control.dc_blocker_enabled = enabled;
        self.control.target_dc_mix = if enabled { 1.0 } else { 0.0 };
    }

    pub fn set_dc_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), CascadeError> {
        if !cutoff_hz.is_finite() {
            return Err(CascadeError::NonFiniteParameter);
        }
        if !(MIN_DC_CUTOFF_HZ..=MAX_DC_CUTOFF_HZ).contains(&cutoff_hz) {
            return Err(CascadeError::InvalidDcCutoff);
        }
        self.control.target_dc_cutoff_hz = cutoff_hz;
        Ok(())
    }

    pub fn set_subsonic_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), CascadeError> {
        if !cutoff_hz.is_finite() {
            return Err(CascadeError::NonFiniteParameter);
        }
        if !(MIN_SUBSONIC_CUTOFF_HZ..=MAX_SUBSONIC_CUTOFF_HZ).contains(&cutoff_hz) {
            return Err(CascadeError::InvalidSubsonicCutoff);
        }
        self.control.target_subsonic_cutoff_hz = cutoff_hz;
        Ok(())
    }

    pub fn set_subsonic_slope(&mut self, slope: HighpassSlope) {
        self.control.target_slope = slope;
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), CascadeError> {
        if !smoothing_ms.is_finite() {
            return Err(CascadeError::NonFiniteParameter);
        }
        if !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
            return Err(CascadeError::InvalidSmoothingTime);
        }
        self.control.smoothing_alpha =
            one_pole_alpha_from_ms(smoothing_ms, self.control.sample_rate_hz);
        Ok(())
    }

    pub fn set_meter_time_constant_ms(&mut self, meter_ms: f64) -> Result<(), CascadeError> {
        if !meter_ms.is_finite() {
            return Err(CascadeError::NonFiniteParameter);
        }
        if !(MIN_METER_MS..=MAX_METER_MS).contains(&meter_ms) {
            return Err(CascadeError::InvalidMeterTimeConstant);
        }
        self.control.meter_alpha = one_pole_alpha_from_ms(meter_ms, self.control.sample_rate_hz);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.control.snap_to_targets();
        self.control.non_finite_samples = 0;
        self.channel.update_dc_coeffs(
            self.control.current_dc_cutoff_hz,
            self.control.sample_rate_hz,
        );
        self.channel.update_subsonic_coeffs(
            self.control.current_subsonic_cutoff_hz,
            self.control.sample_rate_hz,
        );
        self.channel.reset();
    }

    pub fn process_sample_f64(&mut self, sample: f64) -> f64 {
        let input = self.control.sanitize(sample);
        let (dc_changed, sub_changed) = self.control.advance();
        if dc_changed {
            self.channel.update_dc_coeffs(
                self.control.current_dc_cutoff_hz,
                self.control.sample_rate_hz,
            );
        }
        if sub_changed {
            self.channel.update_subsonic_coeffs(
                self.control.current_subsonic_cutoff_hz,
                self.control.sample_rate_hz,
            );
        }
        self.channel.process_sample(
            input,
            self.control.current_dc_mix,
            self.control.w_hp12,
            self.control.w_hp24,
            self.control.meter_alpha,
        )
    }

    pub fn process_sample_f32(&mut self, sample: f32) -> f32 {
        self.process_sample_f64(sample as f64) as f32
    }

    pub fn process_block_f64(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_f64(*sample);
        }
    }

    pub fn process_block_f32(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_f32(*sample);
        }
    }

    pub fn meter_snapshot(&self) -> DcMeterSnapshot {
        let in_db = linear_to_dbfs(self.channel.input_dc_est);
        let out_db = linear_to_dbfs(self.channel.output_dc_est);
        DcMeterSnapshot {
            input_dc_linear: self.channel.input_dc_est,
            output_dc_linear: self.channel.output_dc_est,
            input_dc_dbfs: in_db,
            output_dc_dbfs: out_db,
            dc_rejection_db: (in_db - out_db).max(0.0),
            active_dc_cutoff_hz: self.control.current_dc_cutoff_hz,
            active_subsonic_cutoff_hz: self.control.current_subsonic_cutoff_hz,
            active_slope: self.control.target_slope,
            non_finite_samples: self.control.non_finite_samples,
        }
    }

    pub fn is_dc_blocker_enabled(&self) -> bool {
        self.control.dc_blocker_enabled
    }

    pub fn dc_blocker_pole(&self) -> f64 {
        self.channel.dc_blocker.pole
    }
}

#[derive(Debug, Clone)]
pub struct StereoDcBlockerSubsonicCascade {
    control: SharedControlState,
    left: ChannelCore,
    right: ChannelCore,
}

impl StereoDcBlockerSubsonicCascade {
    pub fn new(config: CascadeConfig) -> Result<Self, CascadeError> {
        config.validate()?;
        Ok(Self {
            control: SharedControlState::new(&config),
            left: ChannelCore::new(&config),
            right: ChannelCore::new(&config),
        })
    }

    pub fn set_dc_blocker_enabled(&mut self, enabled: bool) {
        self.control.dc_blocker_enabled = enabled;
        self.control.target_dc_mix = if enabled { 1.0 } else { 0.0 };
    }

    pub fn set_dc_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), CascadeError> {
        if !cutoff_hz.is_finite() {
            return Err(CascadeError::NonFiniteParameter);
        }
        if !(MIN_DC_CUTOFF_HZ..=MAX_DC_CUTOFF_HZ).contains(&cutoff_hz) {
            return Err(CascadeError::InvalidDcCutoff);
        }
        self.control.target_dc_cutoff_hz = cutoff_hz;
        Ok(())
    }

    pub fn set_subsonic_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), CascadeError> {
        if !cutoff_hz.is_finite() {
            return Err(CascadeError::NonFiniteParameter);
        }
        if !(MIN_SUBSONIC_CUTOFF_HZ..=MAX_SUBSONIC_CUTOFF_HZ).contains(&cutoff_hz) {
            return Err(CascadeError::InvalidSubsonicCutoff);
        }
        self.control.target_subsonic_cutoff_hz = cutoff_hz;
        Ok(())
    }

    pub fn set_subsonic_slope(&mut self, slope: HighpassSlope) {
        self.control.target_slope = slope;
    }

    pub fn reset(&mut self) {
        self.control.snap_to_targets();
        self.control.non_finite_samples = 0;
        self.left.update_dc_coeffs(
            self.control.current_dc_cutoff_hz,
            self.control.sample_rate_hz,
        );
        self.right.update_dc_coeffs(
            self.control.current_dc_cutoff_hz,
            self.control.sample_rate_hz,
        );
        self.left.update_subsonic_coeffs(
            self.control.current_subsonic_cutoff_hz,
            self.control.sample_rate_hz,
        );
        self.right.update_subsonic_coeffs(
            self.control.current_subsonic_cutoff_hz,
            self.control.sample_rate_hz,
        );
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = self.control.sanitize(left);
        let in_r = self.control.sanitize(right);
        let (dc_changed, sub_changed) = self.control.advance();
        if dc_changed {
            self.left.update_dc_coeffs(
                self.control.current_dc_cutoff_hz,
                self.control.sample_rate_hz,
            );
            self.right.update_dc_coeffs(
                self.control.current_dc_cutoff_hz,
                self.control.sample_rate_hz,
            );
        }
        if sub_changed {
            self.left.update_subsonic_coeffs(
                self.control.current_subsonic_cutoff_hz,
                self.control.sample_rate_hz,
            );
            self.right.update_subsonic_coeffs(
                self.control.current_subsonic_cutoff_hz,
                self.control.sample_rate_hz,
            );
        }
        let out_l = self.left.process_sample(
            in_l,
            self.control.current_dc_mix,
            self.control.w_hp12,
            self.control.w_hp24,
            self.control.meter_alpha,
        );
        let out_r = self.right.process_sample(
            in_r,
            self.control.current_dc_mix,
            self.control.w_hp12,
            self.control.w_hp24,
            self.control.meter_alpha,
        );
        (out_l, out_r)
    }

    pub fn process_frame_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_frame_f64(left as f64, right as f64);
        (out_l as f32, out_r as f32)
    }

    pub fn left_meter(&self) -> DcMeterSnapshot {
        self.build_meter(&self.left)
    }

    pub fn right_meter(&self) -> DcMeterSnapshot {
        self.build_meter(&self.right)
    }

    fn build_meter(&self, ch: &ChannelCore) -> DcMeterSnapshot {
        let in_db = linear_to_dbfs(ch.input_dc_est);
        let out_db = linear_to_dbfs(ch.output_dc_est);
        DcMeterSnapshot {
            input_dc_linear: ch.input_dc_est,
            output_dc_linear: ch.output_dc_est,
            input_dc_dbfs: in_db,
            output_dc_dbfs: out_db,
            dc_rejection_db: (in_db - out_db).max(0.0),
            active_dc_cutoff_hz: self.control.current_dc_cutoff_hz,
            active_subsonic_cutoff_hz: self.control.current_subsonic_cutoff_hz,
            active_slope: self.control.target_slope,
            non_finite_samples: self.control.non_finite_samples,
        }
    }
}

fn slope_weights(slope: HighpassSlope) -> (f64, f64) {
    match slope {
        HighpassSlope::Bypass => (0.0, 0.0),
        HighpassSlope::Slope12DbPerOct => (1.0, 0.0),
        HighpassSlope::Slope24DbPerOct => (0.0, 1.0),
    }
}

fn compute_dc_blocker_coeffs(cutoff_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
    let clamped_fc = cutoff_hz.clamp(MIN_DC_CUTOFF_HZ, sample_rate_hz * 0.45);
    let k = tan_f64(PI * clamped_fc / sample_rate_hz);
    let pole = ((1.0 - k) / (1.0 + k)).clamp(0.0, MAX_DC_POLE);
    let gain = 0.5 * (1.0 + pole);
    (pole, gain)
}

fn compute_highpass_biquad(
    cutoff_hz: f64,
    sample_rate_hz: f64,
    q: f64,
) -> (f64, f64, f64, f64, f64) {
    let clamped_fc = cutoff_hz.clamp(1.0, sample_rate_hz * 0.45);
    let k = tan_f64(PI * clamped_fc / sample_rate_hz);
    let k_sq = k * k;
    let inv_q = 1.0 / q;
    let norm = 1.0 / (1.0 + k * inv_q + k_sq);
    let b0 = norm;
    let b1 = -2.0 * norm;
    let b2 = norm;
    let a1 = 2.0 * (k_sq - 1.0) * norm;
    let a2 = (1.0 - k * inv_q + k_sq) * norm;
    (b0, b1, b2, a1, a2)
}

fn one_pole_alpha_from_ms(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 {
        return 1.0;
    }
    let tau_s = time_ms * 0.001;
    let x = -1.0 / (tau_s * sample_rate_hz);
    (1.0 - exp_f64(x)).clamp(0.0, 1.0)
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn linear_to_dbfs(value: f64) -> f64 {
    let mag = abs_f64(value);
    if mag <= 1.0e-6 {
        MIN_DBFS
    } else {
        (20.0 * log10_f64(mag)).max(MIN_DBFS)
    }
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let truncated = (x as i64) as f64;
    if truncated > x {
        truncated - 1.0
    } else {
        truncated
    }
}

fn sin_cos_kernel(r: f64) -> (f64, f64) {
    let r2 = r * r;
    let sin_val = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0
                        + r2 * (1.0 / 362_880.0
                            + r2 * (-1.0 / 39_916_800.0 + r2 / 6_227_020_800.0))))));
    let cos_val = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0
                + r2 * (-1.0 / 720.0
                    + r2 * (1.0 / 40_320.0 + r2 * (-1.0 / 3_628_800.0 + r2 / 479_001_600.0)))));
    (sin_val, cos_val)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let quadrant_f = floor_f64((x + FRAC_PI_4) / FRAC_PI_2);
    let r = x - quadrant_f * FRAC_PI_2;
    let q = (quadrant_f as i64).rem_euclid(4);
    let (s, c) = sin_cos_kernel(r);
    match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn tan_f64(x: f64) -> f64 {
    let (s, c) = sin_cos_f64(x);
    s / c
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::INFINITY;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let k = k_f as i32;
    ldexp_f64(sum, k)
}

fn ldexp_f64(x: f64, exp: i32) -> f64 {
    if x == 0.0 || !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let sign = bits & 0x8000_0000_0000_0000;
    let mantissa = bits & 0x000f_ffff_ffff_ffff;
    let old_exp = ((bits >> 52) & 0x7ff) as i32;
    let new_exp = old_exp + exp;
    if new_exp >= 0x7ff {
        return f64::from_bits(sign | 0x7ff0_0000_0000_0000);
    }
    if new_exp <= 0 {
        return 0.0;
    }
    f64::from_bits(sign | ((new_exp as u64) << 52) | mantissa)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i32) - 1023;
    let m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = t;
    let mut n = 3;
    while n <= 23 {
        pow_t *= t2;
        sum += pow_t / (n as f64);
        n += 2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

#[cfg(test)]
mod tests;
