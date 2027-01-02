#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_THRESHOLD_DB: f32 = -96.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_RANGE_FLOOR_DB: f32 = -96.0;
const MAX_RANGE_FLOOR_DB: f32 = 0.0;
const MAX_ATTACK_MS: f32 = 500.0;
const MAX_HOLD_MS: f32 = 5_000.0;
const MAX_RELEASE_MS: f32 = 5_000.0;
const MIN_GAIN_EPS: f32 = 1.0e-5;
const OPEN_GAIN_EPS: f32 = 1.0e-4;
const SILENCE_FLOOR_DB: f32 = -140.0;
const SILENCE_FLOOR_LIN: f32 = 1.0e-7;
const DETECTOR_WINDOW_CAP: usize = 64;
const RMS_RECOMPUTE_INTERVAL: u32 = 4_096;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const SQRT_2: f64 = core::f64::consts::SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateError {
    InvalidSampleRate,
    InvalidOpenThreshold,
    InvalidCloseThreshold,
    HysteresisOrderInvalid,
    InvalidRangeFloor,
    InvalidAttackTime,
    InvalidHoldTime,
    InvalidReleaseTime,
    InvalidDetectorWindow,
    BufferLengthMismatch,
}

impl fmt::Display for GateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间且为有限值",
            Self::InvalidOpenThreshold => "开门阈值无效，必须在 -96 dB 到 0 dB 之间且为有限值",
            Self::InvalidCloseThreshold => "关门阈值无效，必须在 -96 dB 到 0 dB 之间且为有限值",
            Self::HysteresisOrderInvalid => "滞回参数无效，关门阈值不能高于开门阈值",
            Self::InvalidRangeFloor => "衰减底限无效，必须在 -96 dB 到 0 dB 之间且为有限值",
            Self::InvalidAttackTime => "启动时间无效，必须在 0 ms 到 500 ms 之间且为有限值",
            Self::InvalidHoldTime => "保持时间无效，必须在 0 ms 到 5000 ms 之间且为有限值",
            Self::InvalidReleaseTime => "释放时间无效，必须在 0 ms 到 5000 ms 之间且为有限值",
            Self::InvalidDetectorWindow => "检测窗口长度无效，必须在 1 到 64 个采样点之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GateStage {
    #[default]
    Closed,
    Attack,
    Open,
    Hold,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StereoLinkMode {
    #[default]
    LinkedPeak,
    LinkedRms,
    DualMono,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoiseGateConfig {
    pub sample_rate_hz: f32,
    pub open_threshold_db: f32,
    pub close_threshold_db: f32,
    pub range_floor_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub stereo_link: StereoLinkMode,
    pub detector_window_samples: usize,
    pub bypass: bool,
}

impl Default for NoiseGateConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            open_threshold_db: -30.0,
            close_threshold_db: -36.0,
            range_floor_db: -40.0,
            attack_ms: 2.0,
            hold_ms: 50.0,
            release_ms: 120.0,
            stereo_link: StereoLinkMode::LinkedPeak,
            detector_window_samples: 16,
            bypass: false,
        }
    }
}

impl NoiseGateConfig {
    pub fn validate(&self) -> Result<(), GateError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(GateError::InvalidSampleRate);
        }
        if !self.open_threshold_db.is_finite()
            || self.open_threshold_db < MIN_THRESHOLD_DB
            || self.open_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(GateError::InvalidOpenThreshold);
        }
        if !self.close_threshold_db.is_finite()
            || self.close_threshold_db < MIN_THRESHOLD_DB
            || self.close_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(GateError::InvalidCloseThreshold);
        }
        if self.close_threshold_db > self.open_threshold_db {
            return Err(GateError::HysteresisOrderInvalid);
        }
        if !self.range_floor_db.is_finite()
            || self.range_floor_db < MIN_RANGE_FLOOR_DB
            || self.range_floor_db > MAX_RANGE_FLOOR_DB
        {
            return Err(GateError::InvalidRangeFloor);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.0 || self.attack_ms > MAX_ATTACK_MS {
            return Err(GateError::InvalidAttackTime);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > MAX_HOLD_MS {
            return Err(GateError::InvalidHoldTime);
        }
        if !self.release_ms.is_finite() || self.release_ms < 0.0 || self.release_ms > MAX_RELEASE_MS
        {
            return Err(GateError::InvalidReleaseTime);
        }
        if self.detector_window_samples == 0 || self.detector_window_samples > DETECTOR_WINDOW_CAP {
            return Err(GateError::InvalidDetectorWindow);
        }
        Ok(())
    }

    pub fn hysteresis_db(&self) -> f32 {
        (self.open_threshold_db - self.close_threshold_db).max(0.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ChannelTelemetry {
    pub stage: GateStage,
    pub detector_db: f32,
    pub gain_linear: f32,
    pub gain_reduction_db: f32,
    pub hold_remaining_samples: u64,
    pub open_count: u64,
    pub close_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StereoGateTelemetry {
    pub left: ChannelTelemetry,
    pub right: ChannelTelemetry,
    pub linked: bool,
    pub frames_processed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PreparedParams {
    open_thresh_lin: f32,
    close_thresh_lin: f32,
    floor_gain: f32,
    attack_coeff: f32,
    release_coeff: f32,
    hold_samples: u64,
}

impl PreparedParams {
    fn from_config(config: &NoiseGateConfig) -> Self {
        let open_thresh_lin = db_to_linear(config.open_threshold_db);
        let close_thresh_lin = db_to_linear(config.close_threshold_db).min(open_thresh_lin);
        let floor_gain = db_to_linear(config.range_floor_db).clamp(0.0, 1.0);
        let attack_coeff = one_pole_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = one_pole_coeff(config.release_ms, config.sample_rate_hz);
        let hold_f = (config.hold_ms as f64) * (config.sample_rate_hz as f64) * 0.001;
        let hold_samples = if hold_f <= 0.0 {
            0
        } else {
            (hold_f + 0.5) as u64
        };
        Self {
            open_thresh_lin,
            close_thresh_lin,
            floor_gain,
            attack_coeff,
            release_coeff,
            hold_samples,
        }
    }
}

#[derive(Debug, Clone)]
struct StackRmsWindow {
    buf: [f32; DETECTOR_WINDOW_CAP],
    idx: usize,
    len: usize,
    sum_sq: f64,
    tick_count: u32,
}

impl StackRmsWindow {
    fn new(window_len: usize) -> Self {
        Self {
            buf: [0.0; DETECTOR_WINDOW_CAP],
            idx: 0,
            len: window_len.clamp(1, DETECTOR_WINDOW_CAP),
            sum_sq: 0.0,
            tick_count: 0,
        }
    }

    fn set_window_len(&mut self, window_len: usize) {
        let clamped = window_len.clamp(1, DETECTOR_WINDOW_CAP);
        if clamped != self.len {
            self.len = clamped;
            self.reset();
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; DETECTOR_WINDOW_CAP];
        self.idx = 0;
        self.sum_sq = 0.0;
        self.tick_count = 0;
    }

    fn push_and_rms(&mut self, power: f32) -> f32 {
        let clean = if power.is_finite() && power > 0.0 {
            power
        } else {
            0.0
        };
        let old = self.buf[self.idx] as f64;
        self.buf[self.idx] = clean;
        self.idx += 1;
        if self.idx >= self.len {
            self.idx = 0;
        }
        self.sum_sq += (clean as f64) - old;
        self.tick_count = self.tick_count.wrapping_add(1);
        if self.tick_count >= RMS_RECOMPUTE_INTERVAL || self.sum_sq < 0.0 {
            self.tick_count = 0;
            let mut acc = 0.0f64;
            let mut i = 0usize;
            while i < self.len {
                acc += self.buf[i] as f64;
                i += 1;
            }
            self.sum_sq = acc;
        }
        let mean_sq = (self.sum_sq / (self.len as f64)).max(0.0);
        sqrt_f64(mean_sq) as f32
    }
}

#[derive(Debug, Clone, Copy)]
struct GateEnvelopeState {
    stage: GateStage,
    gain: f32,
    hold_remaining: u64,
    last_detector_amp: f32,
    open_count: u64,
    close_count: u64,
}

impl GateEnvelopeState {
    fn new(floor_gain: f32) -> Self {
        Self {
            stage: GateStage::Closed,
            gain: floor_gain.clamp(0.0, 1.0),
            hold_remaining: 0,
            last_detector_amp: 0.0,
            open_count: 0,
            close_count: 0,
        }
    }

    fn reset(&mut self, floor_gain: f32) {
        self.stage = GateStage::Closed;
        self.gain = floor_gain.clamp(0.0, 1.0);
        self.hold_remaining = 0;
        self.last_detector_amp = 0.0;
        self.open_count = 0;
        self.close_count = 0;
    }

    fn clamp_to_floor(&mut self, floor_gain: f32) {
        let floor = floor_gain.clamp(0.0, 1.0);
        if self.gain < floor {
            self.gain = floor;
        } else if self.gain > 1.0 {
            self.gain = 1.0;
        }
        if self.stage == GateStage::Closed {
            self.gain = floor;
        }
    }

    fn step(&mut self, detector_amp: f32, params: &PreparedParams) -> f32 {
        let amp = if detector_amp.is_finite() && detector_amp > 0.0 {
            detector_amp
        } else {
            0.0
        };
        self.last_detector_amp = amp;
        let floor = params.floor_gain;

        match self.stage {
            GateStage::Closed => {
                if amp >= params.open_thresh_lin {
                    self.open_count = self.open_count.saturating_add(1);
                    self.hold_remaining = 0;
                    if params.attack_coeff >= 1.0 {
                        self.gain = 1.0;
                        self.stage = GateStage::Open;
                    } else {
                        self.stage = GateStage::Attack;
                        self.advance_attack(params.attack_coeff);
                    }
                } else {
                    self.gain = floor;
                }
            }
            GateStage::Attack => {
                if amp < params.close_thresh_lin {
                    self.enter_hold_or_release(params);
                } else {
                    self.advance_attack(params.attack_coeff);
                }
            }
            GateStage::Open => {
                self.gain = 1.0;
                if amp < params.close_thresh_lin {
                    self.enter_hold_or_release(params);
                }
            }
            GateStage::Hold => {
                if amp >= params.open_thresh_lin {
                    self.hold_remaining = 0;
                    if self.gain >= 1.0 - OPEN_GAIN_EPS || params.attack_coeff >= 1.0 {
                        self.gain = 1.0;
                        self.stage = GateStage::Open;
                    } else {
                        self.stage = GateStage::Attack;
                        self.advance_attack(params.attack_coeff);
                    }
                } else if self.hold_remaining > 1 {
                    self.hold_remaining -= 1;
                } else {
                    self.hold_remaining = 0;
                    self.begin_release(params);
                }
            }
            GateStage::Release => {
                if amp >= params.open_thresh_lin {
                    self.hold_remaining = 0;
                    if params.attack_coeff >= 1.0 {
                        self.gain = 1.0;
                        self.stage = GateStage::Open;
                    } else {
                        self.stage = GateStage::Attack;
                        self.advance_attack(params.attack_coeff);
                    }
                } else {
                    self.advance_release(floor, params.release_coeff);
                }
            }
        }

        if self.gain < floor {
            self.gain = floor;
        } else if self.gain > 1.0 {
            self.gain = 1.0;
        }
        self.gain
    }

    fn advance_attack(&mut self, attack_coeff: f32) {
        self.gain += attack_coeff * (1.0 - self.gain);
        if 1.0 - self.gain <= OPEN_GAIN_EPS || attack_coeff >= 1.0 {
            self.gain = 1.0;
            self.stage = GateStage::Open;
        }
    }

    fn enter_hold_or_release(&mut self, params: &PreparedParams) {
        if params.hold_samples > 0 {
            self.stage = GateStage::Hold;
            self.hold_remaining = params.hold_samples;
        } else {
            self.begin_release(params);
        }
    }

    fn begin_release(&mut self, params: &PreparedParams) {
        if params.release_coeff >= 1.0 {
            self.gain = params.floor_gain;
            self.stage = GateStage::Closed;
            self.close_count = self.close_count.saturating_add(1);
        } else {
            self.stage = GateStage::Release;
            self.advance_release(params.floor_gain, params.release_coeff);
        }
    }

    fn advance_release(&mut self, floor_gain: f32, release_coeff: f32) {
        self.gain += release_coeff * (floor_gain - self.gain);
        if self.gain - floor_gain <= MIN_GAIN_EPS || release_coeff >= 1.0 {
            self.gain = floor_gain;
            self.stage = GateStage::Closed;
            self.close_count = self.close_count.saturating_add(1);
        }
    }

    fn telemetry(&self) -> ChannelTelemetry {
        ChannelTelemetry {
            stage: self.stage,
            detector_db: linear_to_db(self.last_detector_amp),
            gain_linear: self.gain,
            gain_reduction_db: linear_to_db(self.gain),
            hold_remaining_samples: self.hold_remaining,
            open_count: self.open_count,
            close_count: self.close_count,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NoiseGateProcessor {
    config: NoiseGateConfig,
    params: PreparedParams,
    left_state: GateEnvelopeState,
    right_state: GateEnvelopeState,
    left_rms: StackRmsWindow,
    right_rms: StackRmsWindow,
    linked_rms: StackRmsWindow,
    frames_processed: u64,
}

impl NoiseGateProcessor {
    pub fn new(config: NoiseGateConfig) -> Result<Self, GateError> {
        config.validate()?;
        let params = PreparedParams::from_config(&config);
        Ok(Self {
            left_state: GateEnvelopeState::new(params.floor_gain),
            right_state: GateEnvelopeState::new(params.floor_gain),
            left_rms: StackRmsWindow::new(config.detector_window_samples),
            right_rms: StackRmsWindow::new(config.detector_window_samples),
            linked_rms: StackRmsWindow::new(config.detector_window_samples),
            config,
            params,
            frames_processed: 0,
        })
    }

    pub fn config(&self) -> &NoiseGateConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: NoiseGateConfig) -> Result<(), GateError> {
        config.validate()?;
        let params = PreparedParams::from_config(&config);
        self.left_rms.set_window_len(config.detector_window_samples);
        self.right_rms
            .set_window_len(config.detector_window_samples);
        self.linked_rms
            .set_window_len(config.detector_window_samples);
        self.left_state.clamp_to_floor(params.floor_gain);
        self.right_state.clamp_to_floor(params.floor_gain);
        self.config = config;
        self.params = params;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_state.reset(self.params.floor_gain);
        self.right_state.reset(self.params.floor_gain);
        self.left_rms.reset();
        self.right_rms.reset();
        self.linked_rms.reset();
        self.frames_processed = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_frame_with_sidechain(left, right, left, right)
    }

    pub fn process_frame_with_sidechain(
        &mut self,
        left: f32,
        right: f32,
        key_left: f32,
        key_right: f32,
    ) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let kl = sanitize_sample(key_left);
        let kr = sanitize_sample(key_right);
        self.frames_processed = self.frames_processed.saturating_add(1);

        if self.config.bypass {
            return (in_l, in_r);
        }

        let (gain_l, gain_r) = match self.config.stereo_link {
            StereoLinkMode::LinkedPeak => {
                let amp_l = abs_f32(kl);
                let amp_r = abs_f32(kr);
                let detector = if amp_l >= amp_r { amp_l } else { amp_r };
                let g = self.left_state.step(detector, &self.params);
                self.right_state = self.left_state;
                (g, g)
            }
            StereoLinkMode::LinkedRms => {
                let power = 0.5 * (kl * kl + kr * kr);
                let detector = self.linked_rms.push_and_rms(power);
                let g = self.left_state.step(detector, &self.params);
                self.right_state = self.left_state;
                (g, g)
            }
            StereoLinkMode::DualMono => {
                let det_l = self.left_rms.push_and_rms(kl * kl);
                let det_r = self.right_rms.push_and_rms(kr * kr);
                let gl = self.left_state.step(det_l, &self.params);
                let gr = self.right_state.step(det_r, &self.params);
                (gl, gr)
            }
        };

        (in_l * gain_l, in_r * gain_r)
    }

    pub fn process_block(&mut self, left: &mut [f32], right: &mut [f32]) -> Result<(), GateError> {
        if left.len() != right.len() {
            return Err(GateError::BufferLengthMismatch);
        }
        let mut i = 0usize;
        while i < left.len() {
            let (out_l, out_r) = self.process_frame(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> StereoGateTelemetry {
        StereoGateTelemetry {
            left: self.left_state.telemetry(),
            right: self.right_state.telemetry(),
            linked: !matches!(self.config.stereo_link, StereoLinkMode::DualMono),
            frames_processed: self.frames_processed,
        }
    }

    pub fn is_bypassed(&self) -> bool {
        self.config.bypass
    }

    pub fn floor_gain_linear(&self) -> f32 {
        self.params.floor_gain
    }

    pub fn open_threshold_linear(&self) -> f32 {
        self.params.open_thresh_lin
    }

    pub fn close_threshold_linear(&self) -> f32 {
        self.params.close_thresh_lin
    }

    pub fn hold_samples(&self) -> u64 {
        self.params.hold_samples
    }
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= SILENCE_FLOOR_DB {
        return 0.0;
    }
    if db >= 0.0 {
        return exp_f64((db.min(60.0) as f64) * LN_10_OVER_20) as f32;
    }
    exp_f64((db as f64) * LN_10_OVER_20) as f32
}

pub fn linear_to_db(gain: f32) -> f32 {
    if !gain.is_finite() || gain <= SILENCE_FLOOR_LIN {
        return SILENCE_FLOOR_DB;
    }
    (20.0 * ln_f64(gain as f64) / LN_10) as f32
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if !time_ms.is_finite()
        || time_ms <= 0.0
        || !sample_rate_hz.is_finite()
        || sample_rate_hz <= 0.0
    {
        return 1.0;
    }
    let tau_samples = (time_ms as f64) * (sample_rate_hz as f64) * 0.001;
    if tau_samples <= 1.0e-3 {
        return 1.0;
    }
    let coeff = 1.0 - exp_f64(-1.0 / tau_samples);
    (coeff as f32).clamp(0.0, 1.0)
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let guess_bits = (x.to_bits() >> 1) + 0x1ff8_0000_0000_0000;
    let mut g = f64::from_bits(guess_bits);
    let mut i = 0;
    while i < 6 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 708.0 {
        return f64::INFINITY;
    }
    let k_f = x / LN_2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i64
    } else {
        (k_f - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut poly = 1.0f64;
    let mut term = 1.0f64;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        poly += term;
        n += 1;
    }
    ldexp_f64(poly, k as i32)
}

fn ldexp_f64(mant: f64, exp: i32) -> f64 {
    if mant == 0.0 || !mant.is_finite() {
        return mant;
    }
    let bits = mant.to_bits();
    let sign = bits & 0x8000_0000_0000_0000;
    let cur_exp = ((bits >> 52) & 0x7ff) as i32;
    let frac = bits & 0x000f_ffff_ffff_ffff;
    let new_exp = cur_exp + exp;
    if new_exp <= 0 {
        return 0.0;
    }
    if new_exp >= 0x7ff {
        return f64::from_bits(sign | 0x7ff0_0000_0000_0000);
    }
    f64::from_bits(sign | ((new_exp as u64) << 52) | frac)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -32.236_191_301_916_64;
    }
    let bits = x.to_bits();
    let mut exp = (((bits >> 52) & 0x7ff) as i32) - 1023;
    let frac = bits & 0x000f_ffff_ffff_ffff;
    let mut m = f64::from_bits((1023u64 << 52) | frac);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow = t;
    let mut sum = t;
    let mut k = 3;
    while k <= 19 {
        pow *= t2;
        sum += pow / (k as f64);
        k += 2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

#[cfg(test)]
mod tests;
