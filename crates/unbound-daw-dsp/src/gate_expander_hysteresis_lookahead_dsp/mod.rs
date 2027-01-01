#![no_std]

use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 2048;
const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const SILENCE_FLOOR_DB: f32 = -144.0;
const SILENCE_FLOOR_LIN: f32 = 1.0e-7;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_THRESHOLD_DB: f32 = -120.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_FLOOR_DB: f32 = -120.0;
const MAX_FLOOR_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 100.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 500.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 2_000.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 5_000.0;
const MIN_LOOKAHEAD_MS: f32 = 0.0;
const MAX_LOOKAHEAD_MS: f32 = 40.0;
const MIN_SIDECHAIN_HZ: f32 = 20.0;
const TWO_PI: f32 = 6.283_185_5;
const LOG2_E: f32 = 1.442_695;
const LOG2_10_DIV_20: f32 = 0.166_096_4;
const TWENTY_LOG10_2: f32 = 6.020_6;
const DETECTOR_RELEASE_MS: f32 = 15.0;
const OPEN_SETTLE_TOLERANCE: f32 = 1.0e-3;
const CLOSE_SETTLE_TOLERANCE: f32 = 1.0e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateExpanderError {
    InvalidSampleRate,
    InvalidThresholdRange,
    InvalidThresholdOrder,
    InvalidFloorRange,
    InvalidRatioRange,
    InvalidTimingRange,
    InvalidLookaheadRange,
    InvalidSidechainRange,
    BufferLengthMismatch,
}

impl GateExpanderError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidThresholdRange => "门限值无效，必须在 -120.0 dB 至 0.0 dB 之间且为有限值",
            Self::InvalidThresholdOrder => "关闭门限不能高于开启门限",
            Self::InvalidFloorRange => {
                "最大衰减深度无效，必须在 -120.0 dB 至 0.0 dB 之间且为有限值"
            }
            Self::InvalidRatioRange => "扩展比率无效，必须在 1.0 至 100.0 之间且为有限值",
            Self::InvalidTimingRange => "起音、保持或释放时间无效，必须为有限值且处于允许范围内",
            Self::InvalidLookaheadRange => {
                "前瞻时间无效，必须在 0.0 ms 至当前采样率缓冲上限之间且为有限值"
            }
            Self::InvalidSidechainRange => {
                "侧链带通频率无效，必须满足 20 Hz <= 低切 < 高切 <= 0.45 * 采样率"
            }
            Self::BufferLengthMismatch => "输入与输出缓冲长度不一致",
        }
    }
}

impl fmt::Display for GateExpanderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GatePhase {
    Closed,
    Attack,
    Open,
    Hold,
    Release,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GateExpanderParams {
    pub sample_rate_hz: f32,
    pub open_threshold_db: f32,
    pub close_threshold_db: f32,
    pub floor_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub lookahead_ms: f32,
    pub sidechain_bp_enabled: bool,
    pub sidechain_low_hz: f32,
    pub sidechain_high_hz: f32,
}

impl Default for GateExpanderParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            open_threshold_db: -32.0,
            close_threshold_db: -38.0,
            floor_db: -60.0,
            ratio: 8.0,
            attack_ms: 0.5,
            hold_ms: 50.0,
            release_ms: 120.0,
            lookahead_ms: 2.0,
            sidechain_bp_enabled: false,
            sidechain_low_hz: 120.0,
            sidechain_high_hz: 8_000.0,
        }
    }
}

impl GateExpanderParams {
    pub fn validate(&self) -> Result<(), GateExpanderError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(GateExpanderError::InvalidSampleRate);
        }
        if !self.open_threshold_db.is_finite()
            || self.open_threshold_db < MIN_THRESHOLD_DB
            || self.open_threshold_db > MAX_THRESHOLD_DB
            || !self.close_threshold_db.is_finite()
            || self.close_threshold_db < MIN_THRESHOLD_DB
            || self.close_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(GateExpanderError::InvalidThresholdRange);
        }
        if self.close_threshold_db > self.open_threshold_db {
            return Err(GateExpanderError::InvalidThresholdOrder);
        }
        if !self.floor_db.is_finite()
            || self.floor_db < MIN_FLOOR_DB
            || self.floor_db > MAX_FLOOR_DB
        {
            return Err(GateExpanderError::InvalidFloorRange);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(GateExpanderError::InvalidRatioRange);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
            || !self.hold_ms.is_finite()
            || self.hold_ms < MIN_HOLD_MS
            || self.hold_ms > MAX_HOLD_MS
            || !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(GateExpanderError::InvalidTimingRange);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(GateExpanderError::InvalidLookaheadRange);
        }
        let max_sc_hz = self.sample_rate_hz * 0.45;
        if !self.sidechain_low_hz.is_finite()
            || !self.sidechain_high_hz.is_finite()
            || self.sidechain_low_hz < MIN_SIDECHAIN_HZ
            || self.sidechain_high_hz > max_sc_hz
            || self.sidechain_low_hz >= self.sidechain_high_hz
        {
            return Err(GateExpanderError::InvalidSidechainRange);
        }
        let lookahead_samples = ms_to_samples(self.lookahead_ms, self.sample_rate_hz);
        if lookahead_samples >= MAX_LOOKAHEAD_SAMPLES {
            return Err(GateExpanderError::InvalidLookaheadRange);
        }
        Ok(())
    }
}

#[inline]
pub fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if !a.is_finite() {
        b
    } else if !b.is_finite() {
        a
    } else if a >= b {
        a
    } else {
        b
    }
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if !x.is_finite() {
        lo
    } else if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let truncated = x as i32;
    let t_f32 = truncated as f32;
    if x < t_f32 { t_f32 - 1.0 } else { t_f32 }
}

#[inline]
fn ms_to_samples(ms: f32, sample_rate_hz: f32) -> usize {
    let raw = ms * 0.001 * sample_rate_hz + 0.5;
    if !raw.is_finite() || raw <= 0.0 {
        0
    } else if raw >= (MAX_LOOKAHEAD_SAMPLES * 100) as f32 {
        MAX_LOOKAHEAD_SAMPLES * 100
    } else {
        raw as usize
    }
}

#[inline]
fn pow2_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f32(x, -126.0, 126.0);
    let i_floor = floor_f32(clamped);
    let i_part = i_floor as i32;
    let frac = clamped - i_floor;
    let poly = 1.0
        + frac
            * (0.693_147_2
                + frac
                    * (0.240_226_5
                        + frac * (0.055_504_1 + frac * (0.009_618_1 + frac * 0.001_333_4))));
    let exp_bits = ((i_part + 127) as u32) << 23;
    let scale = f32::from_bits(exp_bits);
    sanitize_sample(scale * poly)
}

#[inline]
fn log2_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -126.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 23) & 0xFF) as i32;
    let exp_unbiased = (exp_raw - 127) as f32;
    let mant_bits = (bits & 0x007F_FFFF) | 0x3F80_0000;
    let m = f32::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let ln_m = 2.0 * t * (1.0 + t2 * (0.333_333_3 + t2 * (0.2 + t2 * 0.142_857_1)));
    exp_unbiased + ln_m * LOG2_E
}

#[inline]
fn exp_f32(x: f32) -> f32 {
    pow2_f32(x * LOG2_E)
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= SILENCE_FLOOR_DB {
        0.0
    } else if db >= 0.0 {
        1.0
    } else {
        clamp_f32(pow2_f32(db * LOG2_10_DIV_20), 0.0, 1.0)
    }
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let safe = sanitize_sample(abs_f32(linear));
    if safe <= SILENCE_FLOOR_LIN {
        SILENCE_FLOOR_DB
    } else {
        clamp_f32(log2_f32(safe) * TWENTY_LOG10_2, SILENCE_FLOOR_DB, 0.0)
    }
}

#[inline]
fn smoothing_coeff(ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = max_f32(ms, 0.01) * 0.001 * sample_rate_hz;
    clamp_f32(exp_f32(-1.0 / tau_samples), 0.0, 0.999_999)
}

#[inline]
fn one_pole_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let x = -TWO_PI * cutoff_hz / sample_rate_hz;
    clamp_f32(1.0 - exp_f32(x), 0.0, 1.0)
}

pub struct GateExpanderHysteresisLookaheadDsp {
    params: GateExpanderParams,
    ring_left: [f32; MAX_LOOKAHEAD_SAMPLES],
    ring_right: [f32; MAX_LOOKAHEAD_SAMPLES],
    write_idx: usize,
    lookahead_samples: usize,
    hold_samples: usize,
    hold_counter: usize,
    phase: GatePhase,
    detector_lin: f32,
    detector_release_coeff: f32,
    current_gain_lin: f32,
    floor_lin: f32,
    attack_coeff: f32,
    release_coeff: f32,
    sc_hp_alpha: f32,
    sc_lp_alpha: f32,
    sc_hp_prev_in: f32,
    sc_hp_prev_out: f32,
    sc_lp_state: f32,
}

impl GateExpanderHysteresisLookaheadDsp {
    pub fn new(params: GateExpanderParams) -> Result<Self, GateExpanderError> {
        params.validate()?;
        let mut dsp = Self {
            params,
            ring_left: [0.0; MAX_LOOKAHEAD_SAMPLES],
            ring_right: [0.0; MAX_LOOKAHEAD_SAMPLES],
            write_idx: 0,
            lookahead_samples: 0,
            hold_samples: 0,
            hold_counter: 0,
            phase: GatePhase::Closed,
            detector_lin: 0.0,
            detector_release_coeff: 0.0,
            current_gain_lin: 0.0,
            floor_lin: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            sc_hp_alpha: 0.0,
            sc_lp_alpha: 0.0,
            sc_hp_prev_in: 0.0,
            sc_hp_prev_out: 0.0,
            sc_lp_state: 0.0,
        };
        dsp.recompute_coefficients();
        dsp.reset();
        Ok(dsp)
    }

    pub fn params(&self) -> GateExpanderParams {
        self.params
    }

    pub fn set_params(&mut self, params: GateExpanderParams) -> Result<(), GateExpanderError> {
        params.validate()?;
        self.params = params;
        self.recompute_coefficients();
        if self.hold_counter > self.hold_samples {
            self.hold_counter = self.hold_samples;
        }
        Ok(())
    }

    fn recompute_coefficients(&mut self) {
        let fs = self.params.sample_rate_hz;
        self.lookahead_samples = ms_to_samples(self.params.lookahead_ms, fs);
        self.hold_samples = ms_to_samples(self.params.hold_ms, fs);
        self.detector_release_coeff = smoothing_coeff(DETECTOR_RELEASE_MS, fs);
        self.attack_coeff = smoothing_coeff(self.params.attack_ms, fs);
        self.release_coeff = smoothing_coeff(self.params.release_ms, fs);
        self.floor_lin = db_to_linear(self.params.floor_db);
        self.sc_hp_alpha = clamp_f32(
            1.0 - one_pole_alpha(self.params.sidechain_low_hz, fs),
            0.0,
            0.999_999,
        );
        self.sc_lp_alpha = one_pole_alpha(self.params.sidechain_high_hz, fs);
    }

    pub fn reset(&mut self) {
        for sample in &mut self.ring_left {
            *sample = 0.0;
        }
        for sample in &mut self.ring_right {
            *sample = 0.0;
        }
        self.write_idx = 0;
        self.hold_counter = 0;
        self.phase = GatePhase::Closed;
        self.detector_lin = 0.0;
        self.current_gain_lin = self.floor_lin;
        self.sc_hp_prev_in = 0.0;
        self.sc_hp_prev_out = 0.0;
        self.sc_lp_state = 0.0;
    }

    pub fn phase(&self) -> GatePhase {
        self.phase
    }

    pub fn is_gate_open(&self) -> bool {
        matches!(
            self.phase,
            GatePhase::Attack | GatePhase::Open | GatePhase::Hold
        )
    }

    pub fn current_gain_linear(&self) -> f32 {
        self.current_gain_lin
    }

    pub fn current_gain_reduction_db(&self) -> f32 {
        linear_to_db(self.current_gain_lin)
    }

    pub fn envelope_db(&self) -> f32 {
        linear_to_db(self.detector_lin)
    }

    pub fn lookahead_latency_samples(&self) -> usize {
        self.lookahead_samples
    }

    #[inline]
    fn filter_sidechain(&mut self, input: f32) -> f32 {
        let clean = sanitize_sample(input);
        if !self.params.sidechain_bp_enabled {
            return clean;
        }
        let hp =
            sanitize_sample(self.sc_hp_alpha * (self.sc_hp_prev_out + clean - self.sc_hp_prev_in));
        self.sc_hp_prev_in = clean;
        self.sc_hp_prev_out = hp;
        let lp = sanitize_sample(self.sc_lp_state + self.sc_lp_alpha * (hp - self.sc_lp_state));
        self.sc_lp_state = lp;
        lp
    }

    #[inline]
    fn compute_expander_target_gain(&self, level_db: f32) -> f32 {
        if level_db >= self.params.close_threshold_db {
            return 1.0;
        }
        let below_db = self.params.close_threshold_db - level_db;
        let attenuation_db = below_db * (self.params.ratio - 1.0);
        let target_db = max_f32(-attenuation_db, self.params.floor_db);
        max_f32(db_to_linear(target_db), self.floor_lin)
    }

    #[inline]
    fn update_hysteresis_and_gain(&mut self, level_db: f32) -> f32 {
        if level_db >= self.params.open_threshold_db {
            self.hold_counter = self.hold_samples;
            self.phase = if self.current_gain_lin >= 1.0 - OPEN_SETTLE_TOLERANCE {
                GatePhase::Open
            } else {
                GatePhase::Attack
            };
        } else if level_db >= self.params.close_threshold_db {
            match self.phase {
                GatePhase::Attack => {
                    self.hold_counter = self.hold_samples;
                    if self.current_gain_lin >= 1.0 - OPEN_SETTLE_TOLERANCE {
                        self.phase = GatePhase::Open;
                    }
                }
                GatePhase::Open => {
                    self.hold_counter = self.hold_samples;
                }
                GatePhase::Hold => {
                    if self.hold_counter > 0 {
                        self.hold_counter -= 1;
                    } else {
                        self.phase = GatePhase::Release;
                    }
                }
                GatePhase::Closed | GatePhase::Release => {}
            }
        } else {
            match self.phase {
                GatePhase::Attack | GatePhase::Open => {
                    if self.hold_samples > 0 {
                        self.hold_counter = self.hold_samples;
                        self.phase = GatePhase::Hold;
                    } else {
                        self.phase = GatePhase::Release;
                    }
                }
                GatePhase::Hold => {
                    if self.hold_counter > 0 {
                        self.hold_counter -= 1;
                    } else {
                        self.phase = GatePhase::Release;
                    }
                }
                GatePhase::Release | GatePhase::Closed => {}
            }
        }

        let target_gain = match self.phase {
            GatePhase::Attack | GatePhase::Open | GatePhase::Hold => 1.0,
            GatePhase::Release | GatePhase::Closed => self.compute_expander_target_gain(level_db),
        };

        let coeff = if target_gain > self.current_gain_lin {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next_gain =
            sanitize_sample(coeff * self.current_gain_lin + (1.0 - coeff) * target_gain);
        self.current_gain_lin = clamp_f32(next_gain, self.floor_lin, 1.0);

        match self.phase {
            GatePhase::Attack if self.current_gain_lin >= 1.0 - OPEN_SETTLE_TOLERANCE => {
                self.phase = GatePhase::Open;
            }
            GatePhase::Release
                if abs_f32(self.current_gain_lin - target_gain) <= CLOSE_SETTLE_TOLERANCE =>
            {
                self.phase = GatePhase::Closed;
            }
            _ => {}
        }

        self.current_gain_lin
    }

    pub fn process_frame_stereo_sidechain(
        &mut self,
        left: f32,
        right: f32,
        sidechain: f32,
    ) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let sc_filtered = self.filter_sidechain(sidechain);
        let rect = abs_f32(sc_filtered);
        self.detector_lin = if rect >= self.detector_lin {
            rect
        } else {
            sanitize_sample(
                self.detector_release_coeff * self.detector_lin
                    + (1.0 - self.detector_release_coeff) * rect,
            )
        };
        let level_db = linear_to_db(self.detector_lin);
        let gain = self.update_hysteresis_and_gain(level_db);

        let (delayed_l, delayed_r) = if self.lookahead_samples == 0 {
            (in_l, in_r)
        } else {
            let read_idx = (self.write_idx + MAX_LOOKAHEAD_SAMPLES - self.lookahead_samples)
                % MAX_LOOKAHEAD_SAMPLES;
            let dl = self.ring_left[read_idx];
            let dr = self.ring_right[read_idx];
            self.ring_left[self.write_idx] = in_l;
            self.ring_right[self.write_idx] = in_r;
            self.write_idx = (self.write_idx + 1) % MAX_LOOKAHEAD_SAMPLES;
            (dl, dr)
        };

        (
            sanitize_sample(delayed_l * gain),
            sanitize_sample(delayed_r * gain),
        )
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let detector_in = max_f32(abs_f32(in_l), abs_f32(in_r));
        self.process_frame_stereo_sidechain(in_l, in_r, detector_in)
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (out_l, _) = self.process_frame_stereo(input, input);
        out_l
    }

    pub fn process_block_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), GateExpanderError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(GateExpanderError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (ol, or) = self.process_frame_stereo(in_left[i], in_right[i]);
            out_left[i] = ol;
            out_right[i] = or;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
