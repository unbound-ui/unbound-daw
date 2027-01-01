use core::error::Error;
use core::f32::consts::{FRAC_1_SQRT_2, LN_2, LN_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_PIVOT_FREQ_HZ: f32 = 40.0;
const MAX_PIVOT_FREQ_RATIO: f32 = 0.45;
const MIN_TILT_DB: f32 = -12.0;
const MAX_TILT_DB: f32 = 12.0;
const MIN_SIDE_MONO_FREQ_HZ: f32 = 20.0;
const MAX_SIDE_MONO_FREQ_RATIO: f32 = 0.4;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 500.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidSideTiltEqError {
    NonFiniteParameter,
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidTiltDb,
    InvalidSideMonoFreq,
    InvalidGainDb,
    InvalidMix,
    InvalidSmoothingMs,
    MismatchedChannelLength,
}

impl MidSideTiltEqError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteParameter => "参数包含非有限值（NaN 或无穷大）",
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间",
            Self::InvalidPivotFrequency => {
                "倾斜中心支点频率无效，必须在 40 Hz 到 0.45 倍采样率之间"
            }
            Self::InvalidTiltDb => "倾斜斜率增益无效，必须在 -12.0 dB 到 12.0 dB 之间",
            Self::InvalidSideMonoFreq => {
                "侧声道低频单声道截止频率无效，必须在 20 Hz 到 0.4 倍采样率之间"
            }
            Self::InvalidGainDb => "声道修剪增益无效，必须在 -24.0 dB 到 24.0 dB 之间",
            Self::InvalidMix => "干湿比无效，必须在 0.0 到 1.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须在 0.0 ms 到 500.0 ms 之间",
            Self::MismatchedChannelLength => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for MidSideTiltEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for MidSideTiltEqError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonoMakerSlope {
    Slope6Db,
    Slope12Db,
    Slope24Db,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideTiltEqConfig {
    pub sample_rate: f32,
    pub pivot_freq_hz: f32,
    pub mid_tilt_db: f32,
    pub side_tilt_db: f32,
    pub mid_gain_db: f32,
    pub side_gain_db: f32,
    pub side_mono_enabled: bool,
    pub side_mono_freq_hz: f32,
    pub side_mono_slope: MonoMakerSlope,
    pub mix: f32,
    pub bypass: bool,
    pub smoothing_ms: f32,
}

impl Default for MidSideTiltEqConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            pivot_freq_hz: 1_000.0,
            mid_tilt_db: 0.0,
            side_tilt_db: 0.0,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            side_mono_enabled: true,
            side_mono_freq_hz: 120.0,
            side_mono_slope: MonoMakerSlope::Slope12Db,
            mix: 1.0,
            bypass: false,
            smoothing_ms: 10.0,
        }
    }
}

impl MidSideTiltEqConfig {
    pub fn validate(&self) -> Result<(), MidSideTiltEqError> {
        if !self.sample_rate.is_finite()
            || !self.pivot_freq_hz.is_finite()
            || !self.mid_tilt_db.is_finite()
            || !self.side_tilt_db.is_finite()
            || !self.mid_gain_db.is_finite()
            || !self.side_gain_db.is_finite()
            || !self.side_mono_freq_hz.is_finite()
            || !self.mix.is_finite()
            || !self.smoothing_ms.is_finite()
        {
            return Err(MidSideTiltEqError::NonFiniteParameter);
        }
        if self.sample_rate < MIN_SAMPLE_RATE || self.sample_rate > MAX_SAMPLE_RATE {
            return Err(MidSideTiltEqError::InvalidSampleRate);
        }
        let max_pivot = self.sample_rate * MAX_PIVOT_FREQ_RATIO;
        if self.pivot_freq_hz < MIN_PIVOT_FREQ_HZ || self.pivot_freq_hz > max_pivot {
            return Err(MidSideTiltEqError::InvalidPivotFrequency);
        }
        if self.mid_tilt_db < MIN_TILT_DB || self.mid_tilt_db > MAX_TILT_DB {
            return Err(MidSideTiltEqError::InvalidTiltDb);
        }
        if self.side_tilt_db < MIN_TILT_DB || self.side_tilt_db > MAX_TILT_DB {
            return Err(MidSideTiltEqError::InvalidTiltDb);
        }
        if self.mid_gain_db < MIN_GAIN_DB || self.mid_gain_db > MAX_GAIN_DB {
            return Err(MidSideTiltEqError::InvalidGainDb);
        }
        if self.side_gain_db < MIN_GAIN_DB || self.side_gain_db > MAX_GAIN_DB {
            return Err(MidSideTiltEqError::InvalidGainDb);
        }
        let max_mono = self.sample_rate * MAX_SIDE_MONO_FREQ_RATIO;
        if self.side_mono_freq_hz < MIN_SIDE_MONO_FREQ_HZ || self.side_mono_freq_hz > max_mono {
            return Err(MidSideTiltEqError::InvalidSideMonoFreq);
        }
        if self.mix < 0.0 || self.mix > 1.0 {
            return Err(MidSideTiltEqError::InvalidMix);
        }
        if self.smoothing_ms < MIN_SMOOTHING_MS || self.smoothing_ms > MAX_SMOOTHING_MS {
            return Err(MidSideTiltEqError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideTiltEqTelemetry {
    pub frames_processed: u64,
    pub sanitized_samples: u64,
    pub mid_peak: f32,
    pub side_peak: f32,
    pub out_peak: f32,
    pub stereo_correlation: f32,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleTilt {
    b0: f32,
    a1: f32,
    state: f32,
}

impl OnePoleTilt {
    fn new() -> Self {
        Self {
            b0: 0.0,
            a1: 0.0,
            state: 0.0,
        }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn set_coeffs(&mut self, b0: f32, a1: f32) {
        self.b0 = b0;
        self.a1 = a1;
    }

    fn process(&mut self, input: f32, lo_gain: f32, hi_gain: f32) -> f32 {
        let lp = self.b0 * input + self.state;
        let next_state = self.b0 * input - self.a1 * lp;
        self.state = flush_denormal(next_state);
        let hp = input - lp;
        lo_gain * lp + hi_gain * hp
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighPass {
    b0: f32,
    a1: f32,
    state: f32,
}

impl OnePoleHighPass {
    fn new() -> Self {
        Self {
            b0: 1.0,
            a1: 0.0,
            state: 0.0,
        }
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn set_coeffs(&mut self, b0: f32, a1: f32) {
        self.b0 = b0;
        self.a1 = a1;
    }

    fn process(&mut self, input: f32) -> f32 {
        let y = self.b0 * input + self.state;
        let next_state = -self.b0 * input - self.a1 * y;
        self.state = flush_denormal(next_state);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadHighPass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    s1: f32,
    s2: f32,
}

impl BiquadHighPass {
    fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            s1: 0.0,
            s2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    fn set_coeffs(&mut self, b0: f32, b1: f32, b2: f32, a1: f32, a2: f32) {
        self.b0 = b0;
        self.b1 = b1;
        self.b2 = b2;
        self.a1 = a1;
        self.a2 = a2;
    }

    fn process(&mut self, input: f32) -> f32 {
        let y = self.b0 * input + self.s1;
        let next_s1 = self.b1 * input - self.a1 * y + self.s2;
        let next_s2 = self.b2 * input - self.a2 * y;
        self.s1 = flush_denormal(next_s1);
        self.s2 = flush_denormal(next_s2);
        y
    }
}

pub fn encode_mid_side(left: f32, right: f32) -> (f32, f32) {
    (
        (left + right) * FRAC_1_SQRT_2,
        (left - right) * FRAC_1_SQRT_2,
    )
}

pub fn decode_mid_side(mid: f32, side: f32) -> (f32, f32) {
    ((mid + side) * FRAC_1_SQRT_2, (mid - side) * FRAC_1_SQRT_2)
}

pub struct MidSideTiltEq {
    config: MidSideTiltEqConfig,
    smooth_alpha: f32,
    tilt_b0_cur: f32,
    tilt_b0_tgt: f32,
    tilt_a1_cur: f32,
    tilt_a1_tgt: f32,
    mid_lo_cur: f32,
    mid_lo_tgt: f32,
    mid_hi_cur: f32,
    mid_hi_tgt: f32,
    side_lo_cur: f32,
    side_lo_tgt: f32,
    side_hi_cur: f32,
    side_hi_tgt: f32,
    mid_trim_cur: f32,
    mid_trim_tgt: f32,
    side_trim_cur: f32,
    side_trim_tgt: f32,
    mix_cur: f32,
    mix_tgt: f32,
    hp1_b0_cur: f32,
    hp1_b0_tgt: f32,
    hp1_a1_cur: f32,
    hp1_a1_tgt: f32,
    hp2_b0_cur: f32,
    hp2_b0_tgt: f32,
    hp2_b1_cur: f32,
    hp2_b1_tgt: f32,
    hp2_b2_cur: f32,
    hp2_b2_tgt: f32,
    hp2_a1_cur: f32,
    hp2_a1_tgt: f32,
    hp2_a2_cur: f32,
    hp2_a2_tgt: f32,
    mid_tilt: OnePoleTilt,
    side_tilt: OnePoleTilt,
    side_hp1: OnePoleHighPass,
    side_hp2_a: BiquadHighPass,
    side_hp2_b: BiquadHighPass,
    frames_processed: u64,
    sanitized_count: u64,
    mid_peak: f32,
    side_peak: f32,
    out_peak: f32,
    energy_l: f64,
    energy_r: f64,
    cross_lr: f64,
}

impl MidSideTiltEq {
    pub fn new(config: MidSideTiltEqConfig) -> Result<Self, MidSideTiltEqError> {
        config.validate()?;
        let mut proc = Self {
            config,
            smooth_alpha: compute_smooth_alpha(config.smoothing_ms, config.sample_rate),
            tilt_b0_cur: 0.0,
            tilt_b0_tgt: 0.0,
            tilt_a1_cur: 0.0,
            tilt_a1_tgt: 0.0,
            mid_lo_cur: 1.0,
            mid_lo_tgt: 1.0,
            mid_hi_cur: 1.0,
            mid_hi_tgt: 1.0,
            side_lo_cur: 1.0,
            side_lo_tgt: 1.0,
            side_hi_cur: 1.0,
            side_hi_tgt: 1.0,
            mid_trim_cur: 1.0,
            mid_trim_tgt: 1.0,
            side_trim_cur: 1.0,
            side_trim_tgt: 1.0,
            mix_cur: 1.0,
            mix_tgt: 1.0,
            hp1_b0_cur: 1.0,
            hp1_b0_tgt: 1.0,
            hp1_a1_cur: 0.0,
            hp1_a1_tgt: 0.0,
            hp2_b0_cur: 1.0,
            hp2_b0_tgt: 1.0,
            hp2_b1_cur: 0.0,
            hp2_b1_tgt: 0.0,
            hp2_b2_cur: 0.0,
            hp2_b2_tgt: 0.0,
            hp2_a1_cur: 0.0,
            hp2_a1_tgt: 0.0,
            hp2_a2_cur: 0.0,
            hp2_a2_tgt: 0.0,
            mid_tilt: OnePoleTilt::new(),
            side_tilt: OnePoleTilt::new(),
            side_hp1: OnePoleHighPass::new(),
            side_hp2_a: BiquadHighPass::new(),
            side_hp2_b: BiquadHighPass::new(),
            frames_processed: 0,
            sanitized_count: 0,
            mid_peak: 0.0,
            side_peak: 0.0,
            out_peak: 0.0,
            energy_l: 0.0,
            energy_r: 0.0,
            cross_lr: 0.0,
        };
        proc.update_targets(true);
        Ok(proc)
    }

    pub fn config(&self) -> &MidSideTiltEqConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: MidSideTiltEqConfig) -> Result<(), MidSideTiltEqError> {
        config.validate()?;
        self.config = config;
        self.smooth_alpha = compute_smooth_alpha(config.smoothing_ms, config.sample_rate);
        self.update_targets(false);
        Ok(())
    }

    pub fn set_pivot_freq_hz(&mut self, freq_hz: f32) -> Result<(), MidSideTiltEqError> {
        if !freq_hz.is_finite() {
            return Err(MidSideTiltEqError::NonFiniteParameter);
        }
        let max_pivot = self.config.sample_rate * MAX_PIVOT_FREQ_RATIO;
        if freq_hz < MIN_PIVOT_FREQ_HZ || freq_hz > max_pivot {
            return Err(MidSideTiltEqError::InvalidPivotFrequency);
        }
        self.config.pivot_freq_hz = freq_hz;
        self.update_targets(false);
        Ok(())
    }

    pub fn set_mid_tilt_db(&mut self, tilt_db: f32) -> Result<(), MidSideTiltEqError> {
        if !tilt_db.is_finite() {
            return Err(MidSideTiltEqError::NonFiniteParameter);
        }
        if !(MIN_TILT_DB..=MAX_TILT_DB).contains(&tilt_db) {
            return Err(MidSideTiltEqError::InvalidTiltDb);
        }
        self.config.mid_tilt_db = tilt_db;
        self.update_targets(false);
        Ok(())
    }

    pub fn set_side_tilt_db(&mut self, tilt_db: f32) -> Result<(), MidSideTiltEqError> {
        if !tilt_db.is_finite() {
            return Err(MidSideTiltEqError::NonFiniteParameter);
        }
        if !(MIN_TILT_DB..=MAX_TILT_DB).contains(&tilt_db) {
            return Err(MidSideTiltEqError::InvalidTiltDb);
        }
        self.config.side_tilt_db = tilt_db;
        self.update_targets(false);
        Ok(())
    }

    pub fn set_side_mono_freq_hz(&mut self, freq_hz: f32) -> Result<(), MidSideTiltEqError> {
        if !freq_hz.is_finite() {
            return Err(MidSideTiltEqError::NonFiniteParameter);
        }
        let max_mono = self.config.sample_rate * MAX_SIDE_MONO_FREQ_RATIO;
        if freq_hz < MIN_SIDE_MONO_FREQ_HZ || freq_hz > max_mono {
            return Err(MidSideTiltEqError::InvalidSideMonoFreq);
        }
        self.config.side_mono_freq_hz = freq_hz;
        self.update_targets(false);
        Ok(())
    }

    pub fn set_side_mono_enabled(&mut self, enabled: bool) {
        self.config.side_mono_enabled = enabled;
        if !enabled {
            self.side_hp1.reset();
            self.side_hp2_a.reset();
            self.side_hp2_b.reset();
        }
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        self.mix_tgt = if bypass { 0.0 } else { self.config.mix };
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), MidSideTiltEqError> {
        if !mix.is_finite() {
            return Err(MidSideTiltEqError::NonFiniteParameter);
        }
        if !(0.0..=1.0).contains(&mix) {
            return Err(MidSideTiltEqError::InvalidMix);
        }
        self.config.mix = mix;
        if !self.config.bypass {
            self.mix_tgt = mix;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.mid_tilt.reset();
        self.side_tilt.reset();
        self.side_hp1.reset();
        self.side_hp2_a.reset();
        self.side_hp2_b.reset();
        self.update_targets(true);
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.frames_processed = 0;
        self.sanitized_count = 0;
        self.mid_peak = 0.0;
        self.side_peak = 0.0;
        self.out_peak = 0.0;
        self.energy_l = 0.0;
        self.energy_r = 0.0;
        self.cross_lr = 0.0;
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left, &mut self.sanitized_count);
        let in_r = sanitize_sample(right, &mut self.sanitized_count);

        self.step_smoothers();

        self.mid_tilt.set_coeffs(self.tilt_b0_cur, self.tilt_a1_cur);
        self.side_tilt
            .set_coeffs(self.tilt_b0_cur, self.tilt_a1_cur);
        self.side_hp1.set_coeffs(self.hp1_b0_cur, self.hp1_a1_cur);
        self.side_hp2_a.set_coeffs(
            self.hp2_b0_cur,
            self.hp2_b1_cur,
            self.hp2_b2_cur,
            self.hp2_a1_cur,
            self.hp2_a2_cur,
        );
        self.side_hp2_b.set_coeffs(
            self.hp2_b0_cur,
            self.hp2_b1_cur,
            self.hp2_b2_cur,
            self.hp2_a1_cur,
            self.hp2_a2_cur,
        );

        let (mid_in, side_in) = encode_mid_side(in_l, in_r);
        let mut mid = self
            .mid_tilt
            .process(mid_in, self.mid_lo_cur, self.mid_hi_cur)
            * self.mid_trim_cur;
        let mut side = self
            .side_tilt
            .process(side_in, self.side_lo_cur, self.side_hi_cur)
            * self.side_trim_cur;

        if self.config.side_mono_enabled {
            side = match self.config.side_mono_slope {
                MonoMakerSlope::Slope6Db => self.side_hp1.process(side),
                MonoMakerSlope::Slope12Db => self.side_hp2_a.process(side),
                MonoMakerSlope::Slope24Db => {
                    let stage1 = self.side_hp2_a.process(side);
                    self.side_hp2_b.process(stage1)
                }
            };
        }

        mid = sanitize_sample(mid, &mut self.sanitized_count);
        side = sanitize_sample(side, &mut self.sanitized_count);

        let (wet_l, wet_r) = decode_mid_side(mid, side);
        let dry = 1.0 - self.mix_cur;
        let out_l = sanitize_sample(dry * in_l + self.mix_cur * wet_l, &mut self.sanitized_count);
        let out_r = sanitize_sample(dry * in_r + self.mix_cur * wet_r, &mut self.sanitized_count);

        let abs_m = abs_f32(mid);
        if abs_m > self.mid_peak {
            self.mid_peak = abs_m;
        }
        let abs_s = abs_f32(side);
        if abs_s > self.side_peak {
            self.side_peak = abs_s;
        }
        let peak_lr = max_f32(abs_f32(out_l), abs_f32(out_r));
        if peak_lr > self.out_peak {
            self.out_peak = peak_lr;
        }
        let l64 = out_l as f64;
        let r64 = out_r as f64;
        self.energy_l += l64 * l64;
        self.energy_r += r64 * r64;
        self.cross_lr += l64 * r64;
        self.frames_processed = self.frames_processed.saturating_add(1);

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MidSideTiltEqError> {
        if left.len() != right.len() {
            return Err(MidSideTiltEqError::MismatchedChannelLength);
        }
        let len = left.len();
        let mut i = 0;
        while i < len {
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> MidSideTiltEqTelemetry {
        let denom = self.energy_l * self.energy_r;
        let correlation = if denom > 1.0e-30 {
            let corr = self.cross_lr / (sqrt_approx(denom as f32) as f64);
            clamp_f32(corr as f32, -1.0, 1.0)
        } else {
            0.0
        };
        MidSideTiltEqTelemetry {
            frames_processed: self.frames_processed,
            sanitized_samples: self.sanitized_count,
            mid_peak: self.mid_peak,
            side_peak: self.side_peak,
            out_peak: self.out_peak,
            stereo_correlation: correlation,
        }
    }

    fn update_targets(&mut self, snap: bool) {
        let sr = self.config.sample_rate;
        let (tilt_b0, tilt_a1) = one_pole_lp_coeffs(self.config.pivot_freq_hz, sr);
        self.tilt_b0_tgt = tilt_b0;
        self.tilt_a1_tgt = tilt_a1;

        self.mid_hi_tgt = db_to_lin(self.config.mid_tilt_db);
        self.mid_lo_tgt = db_to_lin(-self.config.mid_tilt_db);
        self.side_hi_tgt = db_to_lin(self.config.side_tilt_db);
        self.side_lo_tgt = db_to_lin(-self.config.side_tilt_db);
        self.mid_trim_tgt = db_to_lin(self.config.mid_gain_db);
        self.side_trim_tgt = db_to_lin(self.config.side_gain_db);
        self.mix_tgt = if self.config.bypass {
            0.0
        } else {
            self.config.mix
        };

        let (hp1_b0, hp1_a1) = one_pole_hp_coeffs(self.config.side_mono_freq_hz, sr);
        self.hp1_b0_tgt = hp1_b0;
        self.hp1_a1_tgt = hp1_a1;

        let (hp2_b0, hp2_b1, hp2_b2, hp2_a1, hp2_a2) =
            biquad_hp_coeffs(self.config.side_mono_freq_hz, sr, FRAC_1_SQRT_2);
        self.hp2_b0_tgt = hp2_b0;
        self.hp2_b1_tgt = hp2_b1;
        self.hp2_b2_tgt = hp2_b2;
        self.hp2_a1_tgt = hp2_a1;
        self.hp2_a2_tgt = hp2_a2;

        if snap {
            self.tilt_b0_cur = self.tilt_b0_tgt;
            self.tilt_a1_cur = self.tilt_a1_tgt;
            self.mid_lo_cur = self.mid_lo_tgt;
            self.mid_hi_cur = self.mid_hi_tgt;
            self.side_lo_cur = self.side_lo_tgt;
            self.side_hi_cur = self.side_hi_tgt;
            self.mid_trim_cur = self.mid_trim_tgt;
            self.side_trim_cur = self.side_trim_tgt;
            self.mix_cur = self.mix_tgt;
            self.hp1_b0_cur = self.hp1_b0_tgt;
            self.hp1_a1_cur = self.hp1_a1_tgt;
            self.hp2_b0_cur = self.hp2_b0_tgt;
            self.hp2_b1_cur = self.hp2_b1_tgt;
            self.hp2_b2_cur = self.hp2_b2_tgt;
            self.hp2_a1_cur = self.hp2_a1_tgt;
            self.hp2_a2_cur = self.hp2_a2_tgt;
        }
    }

    fn step_smoothers(&mut self) {
        let a = self.smooth_alpha;
        self.tilt_b0_cur += a * (self.tilt_b0_tgt - self.tilt_b0_cur);
        self.tilt_a1_cur += a * (self.tilt_a1_tgt - self.tilt_a1_cur);
        self.mid_lo_cur += a * (self.mid_lo_tgt - self.mid_lo_cur);
        self.mid_hi_cur += a * (self.mid_hi_tgt - self.mid_hi_cur);
        self.side_lo_cur += a * (self.side_lo_tgt - self.side_lo_cur);
        self.side_hi_cur += a * (self.side_hi_tgt - self.side_hi_cur);
        self.mid_trim_cur += a * (self.mid_trim_tgt - self.mid_trim_cur);
        self.side_trim_cur += a * (self.side_trim_tgt - self.side_trim_cur);
        self.mix_cur += a * (self.mix_tgt - self.mix_cur);
        self.hp1_b0_cur += a * (self.hp1_b0_tgt - self.hp1_b0_cur);
        self.hp1_a1_cur += a * (self.hp1_a1_tgt - self.hp1_a1_cur);
        self.hp2_b0_cur += a * (self.hp2_b0_tgt - self.hp2_b0_cur);
        self.hp2_b1_cur += a * (self.hp2_b1_tgt - self.hp2_b1_cur);
        self.hp2_b2_cur += a * (self.hp2_b2_tgt - self.hp2_b2_cur);
        self.hp2_a1_cur += a * (self.hp2_a1_tgt - self.hp2_a1_cur);
        self.hp2_a2_cur += a * (self.hp2_a2_tgt - self.hp2_a2_cur);
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn sanitize_sample(x: f32, counter: &mut u64) -> f32 {
    if !x.is_finite() {
        *counter = counter.saturating_add(1);
        0.0
    } else if abs_f32(x) < DENORMAL_THRESHOLD {
        if x != 0.0 {
            *counter = counter.saturating_add(1);
        }
        0.0
    } else {
        x
    }
}

fn compute_smooth_alpha(smoothing_ms: f32, sample_rate: f32) -> f32 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = smoothing_ms * 0.001 * sample_rate;
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    clamp_f32(1.0 - exp_approx(-1.0 / tau_samples), 0.0, 1.0)
}

fn one_pole_lp_coeffs(freq_hz: f32, sample_rate: f32) -> (f32, f32) {
    let ratio = clamp_f32(freq_hz / sample_rate, 0.0001, 0.49);
    let k = tan_approx(PI * ratio);
    let inv = 1.0 / (k + 1.0);
    (k * inv, (k - 1.0) * inv)
}

fn one_pole_hp_coeffs(freq_hz: f32, sample_rate: f32) -> (f32, f32) {
    let ratio = clamp_f32(freq_hz / sample_rate, 0.0001, 0.49);
    let k = tan_approx(PI * ratio);
    let inv = 1.0 / (k + 1.0);
    (inv, (k - 1.0) * inv)
}

fn biquad_hp_coeffs(freq_hz: f32, sample_rate: f32, q: f32) -> (f32, f32, f32, f32, f32) {
    let ratio = clamp_f32(freq_hz / sample_rate, 0.0001, 0.49);
    let w0 = 2.0 * PI * ratio;
    let cos_w0 = cos_approx(w0);
    let sin_w0 = sin_approx(w0);
    let alpha = sin_w0 / (2.0 * max_f32(q, 0.1));
    let a0 = 1.0 + alpha;
    let inv_a0 = 1.0 / a0;
    let b0 = ((1.0 + cos_w0) * 0.5) * inv_a0;
    let b1 = -(1.0 + cos_w0) * inv_a0;
    let b2 = b0;
    let a1 = (-2.0 * cos_w0) * inv_a0;
    let a2 = (1.0 - alpha) * inv_a0;
    (b0, b1, b2, a1, a2)
}

fn db_to_lin(db: f32) -> f32 {
    exp_approx(db * (LN_10 / 20.0))
}

fn sin_approx(x: f32) -> f32 {
    let mut t = x;
    let two_pi = 2.0 * PI;
    while t > PI {
        t -= two_pi;
    }
    while t < -PI {
        t += two_pi;
    }
    let sign = if t > PI * 0.5 {
        t = PI - t;
        1.0
    } else if t < -PI * 0.5 {
        t = -PI - t;
        1.0
    } else {
        1.0
    };
    let x2 = t * t;
    sign * t
        * (1.0
            + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 + x2 * (-1.0 / 5040.0 + x2 * (1.0 / 362880.0)))))
}

fn cos_approx(x: f32) -> f32 {
    sin_approx(x + PI * 0.5)
}

fn tan_approx(x: f32) -> f32 {
    let half_pi = PI * 0.5;
    let clamped = clamp_f32(x, -half_pi + 1.0e-4, half_pi - 1.0e-4);
    let shifted = if clamped > PI * 0.25 {
        let u = half_pi - clamped;
        return cos_approx(u) / sin_approx(u);
    } else if clamped < -PI * 0.25 {
        let u = half_pi + clamped;
        return -(cos_approx(u) / sin_approx(u));
    } else {
        clamped
    };
    sin_approx(shifted) / cos_approx(shifted)
}

fn exp_approx(x: f32) -> f32 {
    let clamped = clamp_f32(x, -80.0, 80.0);
    let k_float = clamped / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let er = 1.0 + r + r2 * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0))));
    let mut scale = 1.0;
    let mut steps = if k >= 0 { k } else { -k };
    let mut base = if k >= 0 { 2.0 } else { 0.5 };
    while steps > 0 {
        if (steps & 1) != 0 {
            scale *= base;
        }
        base *= base;
        steps >>= 1;
    }
    er * scale
}

fn sqrt_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 10 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

#[cfg(test)]
mod tests;
