use core::error::Error;
use core::fmt;

const FDN_LINES: usize = 4;
const MAX_DELAY_SAMPLES: usize = 4096;
const MIN_DELAY_SAMPLES: usize = 16;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_RT60_SEC: f32 = 0.05;
const MAX_RT60_SEC: f32 = 30.0;
const MAX_DAMPING: f32 = 0.99;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const DEFAULT_DELAYS_48K: [usize; FDN_LINES] = [1117, 1483, 1931, 2411];
const LN2: f64 = core::f64::consts::LN_2;
const LOG2_10: f64 = 3.321_928_094_887_362;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FdnMatrixKind {
    Hadamard4x4,
    Householder4x4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FdnPreset {
    Room,
    Plate,
    Hall,
    Chamber,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FdnError {
    InvalidSampleRate,
    InvalidRt60,
    InvalidDamping,
    InvalidMix,
    InvalidDelayLength,
    BufferLengthMismatch,
    NonFiniteSample,
}

impl FdnError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidRt60 => "混响衰减时间无效：RT60 必须为有限值且位于 0.05 秒至 30.0 秒之间",
            Self::InvalidDamping => "高频阻尼参数无效：必须为有限值且位于 0.0 至 0.99 之间",
            Self::InvalidMix => {
                "干湿比参数无效：wet_mix 与 dry_mix 必须为有限值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidDelayLength => "延迟线长度无效：每条延迟线必须位于 16 至 4096 采样点之间",
            Self::BufferLengthMismatch => "缓冲长度不匹配：输入与输出左右声道切片长度必须一致",
            Self::NonFiniteSample => "检测到非有限音频采样值",
        }
    }
}

impl fmt::Display for FdnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for FdnError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FdnConfig {
    pub sample_rate_hz: f32,
    pub rt60_sec: f32,
    pub damping: f32,
    pub wet_mix: f32,
    pub dry_mix: f32,
    pub delay_samples: [usize; FDN_LINES],
    pub matrix_kind: FdnMatrixKind,
}

impl Default for FdnConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            rt60_sec: 1.8,
            damping: 0.35,
            wet_mix: 0.35,
            dry_mix: 0.65,
            delay_samples: DEFAULT_DELAYS_48K,
            matrix_kind: FdnMatrixKind::Hadamard4x4,
        }
    }
}

impl FdnConfig {
    pub fn from_preset(preset: FdnPreset, sample_rate_hz: f32) -> Result<Self, FdnError> {
        let scale = sample_rate_hz / 48_000.0;
        let (base_delays, rt60_sec, damping, wet_mix, dry_mix, matrix_kind) = match preset {
            FdnPreset::Room => (
                [577, 733, 929, 1181],
                0.7,
                0.45,
                0.28,
                0.72,
                FdnMatrixKind::Householder4x4,
            ),
            FdnPreset::Plate => (
                [829, 1087, 1399, 1747],
                2.2,
                0.22,
                0.40,
                0.60,
                FdnMatrixKind::Hadamard4x4,
            ),
            FdnPreset::Hall => (
                [1499, 1997, 2591, 3253],
                3.4,
                0.38,
                0.45,
                0.55,
                FdnMatrixKind::Hadamard4x4,
            ),
            FdnPreset::Chamber => (
                [997, 1291, 1667, 2089],
                1.5,
                0.30,
                0.35,
                0.65,
                FdnMatrixKind::Householder4x4,
            ),
        };
        let mut delay_samples = [0usize; FDN_LINES];
        let mut idx = 0;
        while idx < FDN_LINES {
            let scaled = (base_delays[idx] as f32 * scale) + 0.5;
            let clamped = if !scaled.is_finite() {
                MIN_DELAY_SAMPLES
            } else {
                let raw = scaled as usize;
                if raw < MIN_DELAY_SAMPLES {
                    MIN_DELAY_SAMPLES
                } else if raw > MAX_DELAY_SAMPLES {
                    MAX_DELAY_SAMPLES
                } else {
                    raw
                }
            };
            delay_samples[idx] = clamped;
            idx += 1;
        }
        let cfg = Self {
            sample_rate_hz,
            rt60_sec,
            damping,
            wet_mix,
            dry_mix,
            delay_samples,
            matrix_kind,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), FdnError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(FdnError::InvalidSampleRate);
        }
        if !self.rt60_sec.is_finite()
            || self.rt60_sec < MIN_RT60_SEC
            || self.rt60_sec > MAX_RT60_SEC
        {
            return Err(FdnError::InvalidRt60);
        }
        if !self.damping.is_finite() || self.damping < 0.0 || self.damping > MAX_DAMPING {
            return Err(FdnError::InvalidDamping);
        }
        if !self.wet_mix.is_finite()
            || self.wet_mix < 0.0
            || self.wet_mix > 1.0
            || !self.dry_mix.is_finite()
            || self.dry_mix < 0.0
            || self.dry_mix > 1.0
        {
            return Err(FdnError::InvalidMix);
        }
        let mut idx = 0;
        while idx < FDN_LINES {
            let len = self.delay_samples[idx];
            if !(MIN_DELAY_SAMPLES..=MAX_DELAY_SAMPLES).contains(&len) {
                return Err(FdnError::InvalidDelayLength);
            }
            idx += 1;
        }
        Ok(())
    }
}

pub struct FdnReverbMatrix {
    config: FdnConfig,
    line_gains: [f32; FDN_LINES],
    delay_buffers: [[f32; MAX_DELAY_SAMPLES]; FDN_LINES],
    write_pos: [usize; FDN_LINES],
    damp_state: [f32; FDN_LINES],
}

impl FdnReverbMatrix {
    pub fn new(config: FdnConfig) -> Result<Self, FdnError> {
        config.validate()?;
        let line_gains =
            compute_line_gains(config.sample_rate_hz, config.rt60_sec, config.delay_samples);
        Ok(Self {
            config,
            line_gains,
            delay_buffers: [[0.0; MAX_DELAY_SAMPLES]; FDN_LINES],
            write_pos: [0; FDN_LINES],
            damp_state: [0.0; FDN_LINES],
        })
    }

    pub fn with_default_48k() -> Self {
        let config = FdnConfig::default();
        let line_gains =
            compute_line_gains(config.sample_rate_hz, config.rt60_sec, config.delay_samples);
        Self {
            config,
            line_gains,
            delay_buffers: [[0.0; MAX_DELAY_SAMPLES]; FDN_LINES],
            write_pos: [0; FDN_LINES],
            damp_state: [0.0; FDN_LINES],
        }
    }

    pub fn config(&self) -> &FdnConfig {
        &self.config
    }

    pub fn line_gains(&self) -> [f32; FDN_LINES] {
        self.line_gains
    }

    pub fn set_config(&mut self, config: FdnConfig) -> Result<(), FdnError> {
        config.validate()?;
        self.line_gains =
            compute_line_gains(config.sample_rate_hz, config.rt60_sec, config.delay_samples);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut line = 0;
        while line < FDN_LINES {
            let mut pos = 0;
            while pos < MAX_DELAY_SAMPLES {
                self.delay_buffers[line][pos] = 0.0;
                pos += 1;
            }
            self.write_pos[line] = 0;
            self.damp_state[line] = 0.0;
            line += 1;
        }
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let input_inj = [0.5 * in_l, 0.5 * in_r, 0.5 * in_l, -0.5 * in_r];
        let mut delayed = [0.0_f32; FDN_LINES];
        let mut scaled = [0.0_f32; FDN_LINES];
        let damp = self.config.damping;
        let one_minus_damp = 1.0 - damp;

        let mut line = 0;
        while line < FDN_LINES {
            let wp = self.write_pos[line];
            let delay_len = self.config.delay_samples[line];
            let rp = (wp + MAX_DELAY_SAMPLES - delay_len) % MAX_DELAY_SAMPLES;
            let tap = self.delay_buffers[line][rp];
            delayed[line] = tap;
            let filtered = flush_denormal(one_minus_damp * tap + damp * self.damp_state[line]);
            self.damp_state[line] = filtered;
            scaled[line] = filtered * self.line_gains[line];
            line += 1;
        }

        let mixed = apply_matrix(self.config.matrix_kind, scaled);

        line = 0;
        while line < FDN_LINES {
            let wp = self.write_pos[line];
            let next_val = flush_denormal(mixed[line] + input_inj[line]);
            self.delay_buffers[line][wp] = next_val;
            self.write_pos[line] = (wp + 1) % MAX_DELAY_SAMPLES;
            line += 1;
        }

        let wet_l = 0.5 * (delayed[0] + delayed[2]);
        let wet_r = 0.5 * (delayed[1] - delayed[3]);
        let out_l = self.config.dry_mix * in_l + self.config.wet_mix * wet_l;
        let out_r = self.config.dry_mix * in_r + self.config.wet_mix * wet_r;
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), FdnError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(FdnError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < len {
            if !in_l[idx].is_finite() || !in_r[idx].is_finite() {
                return Err(FdnError::NonFiniteSample);
            }
            idx += 1;
        }
        idx = 0;
        while idx < len {
            let (yl, yr) = self.process_sample(in_l[idx], in_r[idx]);
            out_l[idx] = yl;
            out_r[idx] = yr;
            idx += 1;
        }
        Ok(())
    }

    pub fn total_energy(&self) -> f64 {
        let mut sum = 0.0_f64;
        let mut line = 0;
        while line < FDN_LINES {
            let mut pos = 0;
            while pos < MAX_DELAY_SAMPLES {
                let v = self.delay_buffers[line][pos] as f64;
                sum += v * v;
                pos += 1;
            }
            line += 1;
        }
        sum
    }
}

pub fn apply_matrix(kind: FdnMatrixKind, input: [f32; FDN_LINES]) -> [f32; FDN_LINES] {
    match kind {
        FdnMatrixKind::Hadamard4x4 => {
            let s0 = input[0] + input[1];
            let d0 = input[0] - input[1];
            let s1 = input[2] + input[3];
            let d1 = input[2] - input[3];
            [
                0.5 * (s0 + s1),
                0.5 * (d0 + d1),
                0.5 * (s0 - s1),
                0.5 * (d0 - d1),
            ]
        }
        FdnMatrixKind::Householder4x4 => {
            let avg = 0.5 * (input[0] + input[1] + input[2] + input[3]);
            [
                input[0] - avg,
                input[1] - avg,
                input[2] - avg,
                input[3] - avg,
            ]
        }
    }
}

pub fn matrix_is_orthonormal(kind: FdnMatrixKind, tolerance: f32) -> bool {
    let mut cols = [[0.0_f32; FDN_LINES]; FDN_LINES];
    let mut col = 0;
    while col < FDN_LINES {
        let mut basis = [0.0_f32; FDN_LINES];
        basis[col] = 1.0;
        cols[col] = apply_matrix(kind, basis);
        col += 1;
    }
    let mut r = 0;
    while r < FDN_LINES {
        let mut c = 0;
        while c < FDN_LINES {
            let mut dot = 0.0_f32;
            let mut k = 0;
            while k < FDN_LINES {
                dot += cols[r][k] * cols[c][k];
                k += 1;
            }
            let expected = if r == c { 1.0 } else { 0.0 };
            if (dot - expected).abs() > tolerance {
                return false;
            }
            c += 1;
        }
        r += 1;
    }
    true
}

pub fn compute_line_gains(
    sample_rate_hz: f32,
    rt60_sec: f32,
    delay_samples: [usize; FDN_LINES],
) -> [f32; FDN_LINES] {
    let denom = (sample_rate_hz as f64) * (rt60_sec as f64);
    let mut gains = [0.0_f32; FDN_LINES];
    let mut idx = 0;
    while idx < FDN_LINES {
        let exponent = -3.0 * (delay_samples[idx] as f64) / denom;
        let val = pow10_f64(exponent);
        gains[idx] = val.clamp(0.0, 0.999_999) as f32;
        idx += 1;
    }
    gains
}

fn sanitize_sample(value: f32) -> f32 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn pow10_f64(x: f64) -> f64 {
    exp2_f64(x * LOG2_10)
}

fn exp2_f64(x: f64) -> f64 {
    if x <= -60.0 {
        return 0.0;
    }
    if x >= 0.0 {
        return 1.0;
    }
    let k = floor_f64(x + 0.5) as i32;
    let frac = x - (k as f64);
    let u = frac * LN2;
    let u2 = u * u;
    let u3 = u2 * u;
    let u4 = u3 * u;
    let u5 = u4 * u;
    let u6 = u5 * u;
    let u7 = u6 * u;
    let poly = 1.0
        + u
        + u2 * 0.5
        + u3 * (1.0 / 6.0)
        + u4 * (1.0 / 24.0)
        + u5 * (1.0 / 120.0)
        + u6 * (1.0 / 720.0)
        + u7 * (1.0 / 5040.0);
    let mut scale = 1.0_f64;
    let mut remaining = -k;
    while remaining > 0 {
        scale *= 0.5;
        remaining -= 1;
    }
    poly * scale
}

fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    if (truncated as f64) > x {
        (truncated - 1) as f64
    } else {
        truncated as f64
    }
}

#[cfg(test)]
mod tests;
