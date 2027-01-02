#![cfg_attr(not(test), no_std)]

const MAX_WINDOW_SAMPLES: usize = 4096;
const MIN_SAMPLE_RATE_HZ: f64 = 1.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_TIME_MS: f64 = 0.01;
const MAX_TIME_MS: f64 = 10_000.0;
const MAX_HOLD_MS: f64 = 2_000.0;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const DB_FLOOR: f64 = -120.0;
const LINEAR_FLOOR: f64 = 1.0e-6;
const RMS_RECALC_INTERVAL: u64 = 16_384;

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn round_usize(x: f64) -> usize {
    if x <= 0.0 { 0 } else { (x + 0.5) as usize }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + (0x1ff8_0000_0000_0000_u64);
    let mut y = f64::from_bits(guess_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn ldexp_pow2(k: i32) -> f64 {
    let clamped = if k < -1022 {
        -1022
    } else if k > 1023 {
        1023
    } else {
        k
    };
    let biased = (clamped + 1023) as u64;
    f64::from_bits(biased << 52)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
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
    sum * ldexp_pow2(k)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return DB_FLOOR;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i32;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff_u64) | 0x3ff0_0000_0000_0000_u64;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp_biased - 1023;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = 0.0;
    let mut k = 1;
    while k <= 15 {
        sum += pow_t / (k as f64);
        pow_t *= t2;
        k += 2;
    }
    2.0 * sum + (e as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

fn linear_to_db(x: f64) -> f64 {
    if x <= LINEAR_FLOOR || !x.is_finite() {
        DB_FLOOR
    } else {
        let db = 20.0 * log10_f64(x);
        if db < DB_FLOOR { DB_FLOOR } else { db }
    }
}

fn ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 0.0 {
        0.0
    } else {
        clamp_f64(exp_f64(-1.0 / samples), 0.0, 0.999_999_99)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HybridEnvError {
    InvalidSampleRate,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidWindowSamples,
    InvalidPeakBlend,
    InvalidHoldMs,
    InvalidInputSample,
    BufferLengthMismatch,
}

impl HybridEnvError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于 1 Hz 至 768000 Hz 之间",
            Self::InvalidAttackMs => "攻击时间无效，必须为有限数值且位于 0.01 ms 至 10000 ms 之间",
            Self::InvalidReleaseMs => "释放时间无效，必须为有限数值且位于 0.01 ms 至 10000 ms 之间",
            Self::InvalidWindowSamples => "RMS 积分窗口长度无效，必须位于 1 至 4096 采样点之间",
            Self::InvalidPeakBlend => "峰值混合系数无效，必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidHoldMs => "保持时间无效，必须为有限数值且位于 0.0 ms 至 2000 ms 之间",
            Self::InvalidInputSample => "输入音频采样包含非有限数值（NaN 或 Inf）",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    PeakOnly,
    RmsOnly,
    HybridBlend,
    HybridMax,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HybridEnvelopeConfig {
    pub sample_rate_hz: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub rms_window_samples: usize,
    pub peak_blend: f64,
    pub hold_ms: f64,
    pub mode: DetectionMode,
}

impl HybridEnvelopeConfig {
    pub fn default_mix_bus(sample_rate_hz: f64) -> Result<Self, HybridEnvError> {
        let cfg = Self {
            sample_rate_hz,
            attack_ms: 5.0,
            release_ms: 80.0,
            rms_window_samples: 256,
            peak_blend: 0.35,
            hold_ms: 2.0,
            mode: DetectionMode::HybridBlend,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), HybridEnvError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(HybridEnvError::InvalidSampleRate);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_TIME_MS
            || self.attack_ms > MAX_TIME_MS
        {
            return Err(HybridEnvError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_TIME_MS
            || self.release_ms > MAX_TIME_MS
        {
            return Err(HybridEnvError::InvalidReleaseMs);
        }
        if self.rms_window_samples == 0 || self.rms_window_samples > MAX_WINDOW_SAMPLES {
            return Err(HybridEnvError::InvalidWindowSamples);
        }
        if !self.peak_blend.is_finite() || self.peak_blend < 0.0 || self.peak_blend > 1.0 {
            return Err(HybridEnvError::InvalidPeakBlend);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > MAX_HOLD_MS {
            return Err(HybridEnvError::InvalidHoldMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFrame {
    pub peak_env: f64,
    pub rms_env: f64,
    pub hybrid_env: f64,
    pub hybrid_db: f64,
    pub crest_factor_db: f64,
    pub is_attacking: bool,
    pub in_hold: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HybridEnvelopeFollower {
    config: HybridEnvelopeConfig,
    attack_coeff: f64,
    release_coeff: f64,
    hold_samples: usize,
    hold_counter: usize,
    rms_ring: [f64; MAX_WINDOW_SAMPLES],
    rms_write_idx: usize,
    rms_filled: usize,
    rms_sum_sq: f64,
    rms_window_value: f64,
    peak_state: f64,
    rms_state: f64,
    hybrid_state: f64,
    sample_counter: u64,
}

impl HybridEnvelopeFollower {
    pub fn new(config: HybridEnvelopeConfig) -> Result<Self, HybridEnvError> {
        config.validate()?;
        let attack_coeff = ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = ms_to_coeff(config.release_ms, config.sample_rate_hz);
        let hold_samples = round_usize(config.hold_ms * 0.001 * config.sample_rate_hz);
        Ok(Self {
            config,
            attack_coeff,
            release_coeff,
            hold_samples,
            hold_counter: 0,
            rms_ring: [0.0; MAX_WINDOW_SAMPLES],
            rms_write_idx: 0,
            rms_filled: 0,
            rms_sum_sq: 0.0,
            rms_window_value: 0.0,
            peak_state: 0.0,
            rms_state: 0.0,
            hybrid_state: 0.0,
            sample_counter: 0,
        })
    }

    pub fn reset(&mut self) {
        self.hold_counter = 0;
        let mut i = 0;
        while i < self.config.rms_window_samples {
            self.rms_ring[i] = 0.0;
            i += 1;
        }
        self.rms_write_idx = 0;
        self.rms_filled = 0;
        self.rms_sum_sq = 0.0;
        self.rms_window_value = 0.0;
        self.peak_state = 0.0;
        self.rms_state = 0.0;
        self.hybrid_state = 0.0;
        self.sample_counter = 0;
    }

    pub fn config(&self) -> HybridEnvelopeConfig {
        self.config
    }

    pub fn set_config(&mut self, config: HybridEnvelopeConfig) -> Result<(), HybridEnvError> {
        config.validate()?;
        let window_changed = config.rms_window_samples != self.config.rms_window_samples;
        self.config = config;
        self.attack_coeff = ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = ms_to_coeff(config.release_ms, config.sample_rate_hz);
        self.hold_samples = round_usize(config.hold_ms * 0.001 * config.sample_rate_hz);
        if window_changed {
            self.reset_rms_window();
        }
        Ok(())
    }

    pub fn set_attack_ms(&mut self, attack_ms: f64) -> Result<(), HybridEnvError> {
        if !attack_ms.is_finite() || attack_ms < MIN_TIME_MS || attack_ms > MAX_TIME_MS {
            return Err(HybridEnvError::InvalidAttackMs);
        }
        self.config.attack_ms = attack_ms;
        self.attack_coeff = ms_to_coeff(attack_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_release_ms(&mut self, release_ms: f64) -> Result<(), HybridEnvError> {
        if !release_ms.is_finite() || release_ms < MIN_TIME_MS || release_ms > MAX_TIME_MS {
            return Err(HybridEnvError::InvalidReleaseMs);
        }
        self.config.release_ms = release_ms;
        self.release_coeff = ms_to_coeff(release_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_peak_blend(&mut self, peak_blend: f64) -> Result<(), HybridEnvError> {
        if !peak_blend.is_finite() || peak_blend < 0.0 || peak_blend > 1.0 {
            return Err(HybridEnvError::InvalidPeakBlend);
        }
        self.config.peak_blend = peak_blend;
        Ok(())
    }

    pub fn current_peak(&self) -> f64 {
        self.peak_state
    }

    pub fn current_rms(&self) -> f64 {
        self.rms_state
    }

    pub fn current_hybrid(&self) -> f64 {
        self.hybrid_state
    }

    pub fn current_rms_window(&self) -> f64 {
        self.rms_window_value
    }

    pub fn attack_coeff(&self) -> f64 {
        self.attack_coeff
    }

    pub fn release_coeff(&self) -> f64 {
        self.release_coeff
    }

    pub fn hold_samples(&self) -> usize {
        self.hold_samples
    }

    fn reset_rms_window(&mut self) {
        let mut i = 0;
        while i < MAX_WINDOW_SAMPLES {
            self.rms_ring[i] = 0.0;
            i += 1;
        }
        self.rms_write_idx = 0;
        self.rms_filled = 0;
        self.rms_sum_sq = 0.0;
        self.rms_window_value = 0.0;
    }

    fn recompute_rms_sum(&mut self) {
        let mut sum = 0.0;
        let mut i = 0;
        while i < self.rms_filled {
            sum += self.rms_ring[i];
            i += 1;
        }
        self.rms_sum_sq = sum;
    }

    fn push_rms_sq(&mut self, sq: f64) -> f64 {
        let win = self.config.rms_window_samples;
        let prev = self.rms_ring[self.rms_write_idx];
        self.rms_ring[self.rms_write_idx] = sq;
        self.rms_sum_sq = self.rms_sum_sq + sq - prev;
        if self.rms_sum_sq < 0.0 {
            self.rms_sum_sq = 0.0;
        }
        self.rms_write_idx += 1;
        if self.rms_write_idx >= win {
            self.rms_write_idx = 0;
        }
        if self.rms_filled < win {
            self.rms_filled += 1;
        }
        self.sample_counter = self.sample_counter.wrapping_add(1);
        if self.sample_counter % RMS_RECALC_INTERVAL == 0 {
            self.recompute_rms_sum();
        }
        let denom = self.rms_filled as f64;
        if denom <= 0.0 {
            0.0
        } else {
            let val = sqrt_f64(self.rms_sum_sq / denom);
            self.rms_window_value = val;
            val
        }
    }

    fn smooth_value(&self, target: f64, current: f64) -> (f64, bool) {
        if target > current {
            let next = self.attack_coeff * current + (1.0 - self.attack_coeff) * target;
            (next, true)
        } else {
            let next = self.release_coeff * current + (1.0 - self.release_coeff) * target;
            (next, false)
        }
    }

    pub fn process_sample(&mut self, sample: f64) -> Result<EnvelopeFrame, HybridEnvError> {
        if !sample.is_finite() {
            return Err(HybridEnvError::InvalidInputSample);
        }
        let peak_inst = abs_f64(sample);
        let rms_inst = self.push_rms_sq(sample * sample);
        let (peak_next, _) = self.smooth_value(peak_inst, self.peak_state);
        let (rms_next, _) = self.smooth_value(rms_inst, self.rms_state);
        self.peak_state = peak_next;
        self.rms_state = rms_next;

        let target = match self.config.mode {
            DetectionMode::PeakOnly => peak_inst,
            DetectionMode::RmsOnly => rms_inst,
            DetectionMode::HybridBlend => {
                let b = self.config.peak_blend;
                b * peak_inst + (1.0 - b) * rms_inst
            }
            DetectionMode::HybridMax => max_f64(peak_inst, rms_inst),
        };

        let is_attacking: bool;
        let in_hold: bool;
        if target > self.hybrid_state {
            self.hybrid_state =
                self.attack_coeff * self.hybrid_state + (1.0 - self.attack_coeff) * target;
            self.hold_counter = self.hold_samples;
            is_attacking = true;
            in_hold = false;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
            is_attacking = false;
            in_hold = true;
        } else {
            self.hybrid_state =
                self.release_coeff * self.hybrid_state + (1.0 - self.release_coeff) * target;
            is_attacking = false;
            in_hold = false;
        }

        let hybrid_db = linear_to_db(self.hybrid_state);
        let peak_db = linear_to_db(self.peak_state);
        let rms_db = linear_to_db(self.rms_state);
        let crest_factor_db = max_f64(0.0, peak_db - rms_db);

        Ok(EnvelopeFrame {
            peak_env: self.peak_state,
            rms_env: self.rms_state,
            hybrid_env: self.hybrid_state,
            hybrid_db,
            crest_factor_db,
            is_attacking,
            in_hold,
        })
    }

    pub fn process_stereo_linked(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<EnvelopeFrame, HybridEnvError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(HybridEnvError::InvalidInputSample);
        }
        let linked = max_f64(abs_f64(left), abs_f64(right));
        self.process_sample(linked)
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), HybridEnvError> {
        if input.len() != output.len() {
            return Err(HybridEnvError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            let frame = self.process_sample(input[i])?;
            output[i] = frame.hybrid_env;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), HybridEnvError> {
        if input.len() != output.len() {
            return Err(HybridEnvError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            let frame = self.process_sample(input[i] as f64)?;
            output[i] = frame.hybrid_env as f32;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
