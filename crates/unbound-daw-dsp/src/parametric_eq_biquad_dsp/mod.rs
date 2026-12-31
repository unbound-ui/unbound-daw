use core::f64::consts::{FRAC_PI_2, LN_2, LN_10, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_FREQ_HZ: f32 = 10.0;
const NYQUIST_MARGIN_RATIO: f32 = 0.49;
const MIN_Q: f32 = 0.1;
const MAX_Q: f32 = 24.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_OUTPUT_GAIN_DB: f32 = -36.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const DENORMAL_F32: f32 = 1e-24;
const DENORMAL_F64: f64 = 1e-24;
const SQRT2_F64: f64 = core::f64::consts::SQRT_2;
const INV_SQRT2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const BAND_COUNT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParametricEqError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidQ,
    InvalidGainDb,
    InvalidOutputGainDb,
    InvalidBandIndex,
    BufferLengthMismatch,
}

impl fmt::Display for ParametricEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率无效：须为有限值且位于 8000 Hz 至 384000 Hz 之间")
            }
            Self::InvalidFrequency => {
                f.write_str("频段频率无效：须为有限值且位于 10 Hz 至奈奎斯特频率的 0.49 倍之间")
            }
            Self::InvalidQ => f.write_str("品质因数 Q 无效：须为有限值且位于 0.1 至 24.0 之间"),
            Self::InvalidGainDb => {
                f.write_str("频段增益无效：须为有限值且位于 -24.0 dB 至 24.0 dB 之间")
            }
            Self::InvalidOutputGainDb => {
                f.write_str("输出增益无效：须为有限值且位于 -36.0 dB 至 24.0 dB 之间")
            }
            Self::InvalidBandIndex => f.write_str("频段索引无效：经典三段均衡器仅支持 0、1、2"),
            Self::BufferLengthMismatch => f.write_str("输入与输出缓冲区长度不一致"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqBandKind {
    LowShelf,
    Peaking,
    HighShelf,
    LowPass,
    HighPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqBandConfig {
    pub enabled: bool,
    pub kind: EqBandKind,
    pub frequency_hz: f32,
    pub q: f32,
    pub gain_db: f32,
}

impl EqBandConfig {
    pub fn low_shelf(frequency_hz: f32, q: f32, gain_db: f32) -> Self {
        Self {
            enabled: true,
            kind: EqBandKind::LowShelf,
            frequency_hz,
            q,
            gain_db,
        }
    }

    pub fn peaking(frequency_hz: f32, q: f32, gain_db: f32) -> Self {
        Self {
            enabled: true,
            kind: EqBandKind::Peaking,
            frequency_hz,
            q,
            gain_db,
        }
    }

    pub fn high_shelf(frequency_hz: f32, q: f32, gain_db: f32) -> Self {
        Self {
            enabled: true,
            kind: EqBandKind::HighShelf,
            frequency_hz,
            q,
            gain_db,
        }
    }

    pub fn low_pass(frequency_hz: f32, q: f32) -> Self {
        Self {
            enabled: true,
            kind: EqBandKind::LowPass,
            frequency_hz,
            q,
            gain_db: 0.0,
        }
    }

    pub fn high_pass(frequency_hz: f32, q: f32) -> Self {
        Self {
            enabled: true,
            kind: EqBandKind::HighPass,
            frequency_hz,
            q,
            gain_db: 0.0,
        }
    }

    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), ParametricEqError> {
        validate_sample_rate(sample_rate_hz)?;
        let max_freq = sample_rate_hz * NYQUIST_MARGIN_RATIO;
        if !self.frequency_hz.is_finite()
            || self.frequency_hz < MIN_FREQ_HZ
            || self.frequency_hz > max_freq
        {
            return Err(ParametricEqError::InvalidFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(ParametricEqError::InvalidQ);
        }
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            return Err(ParametricEqError::InvalidGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParametricEq3Config {
    pub sample_rate_hz: f32,
    pub bypass: bool,
    pub output_gain_db: f32,
    pub bands: [EqBandConfig; BAND_COUNT],
}

impl ParametricEq3Config {
    pub fn new_flat(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            bypass: false,
            output_gain_db: 0.0,
            bands: [
                EqBandConfig::low_shelf(120.0, 0.707_106_77, 0.0),
                EqBandConfig::peaking(1_000.0, 1.0, 0.0),
                EqBandConfig::high_shelf(8_000.0, 0.707_106_77, 0.0),
            ],
        }
    }

    pub fn validate(&self) -> Result<(), ParametricEqError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(ParametricEqError::InvalidOutputGainDb);
        }
        let mut i = 0usize;
        while i < BAND_COUNT {
            self.bands[i].validate(self.sample_rate_hz)?;
            i += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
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

    pub fn coeffs(&self) -> (f64, f64, f64, f64, f64) {
        (self.b0, self.b1, self.b2, self.a1, self.a2)
    }

    pub fn from_band(band: EqBandConfig, sample_rate_hz: f32) -> Result<Self, ParametricEqError> {
        band.validate(sample_rate_hz)?;
        if !band.enabled {
            return Ok(Self::identity());
        }
        let sr = f64::from(sample_rate_hz);
        let freq = f64::from(band.frequency_hz);
        let q = f64::from(band.q);
        let w0 = TAU * freq / sr;
        let (sin_w0, cos_w0) = sin_cos_core(w0);
        let alpha = sin_w0 / (2.0 * q);
        let amp = pow10_core(f64::from(band.gain_db) / 40.0);

        let (b0, b1, b2, a0, a1, a2) = match band.kind {
            EqBandKind::Peaking => {
                if band.gain_db.abs() < 1e-6 {
                    return Ok(Self::identity());
                }
                (
                    1.0 + alpha * amp,
                    -2.0 * cos_w0,
                    1.0 - alpha * amp,
                    1.0 + alpha / amp,
                    -2.0 * cos_w0,
                    1.0 - alpha / amp,
                )
            }
            EqBandKind::LowShelf => {
                if band.gain_db.abs() < 1e-6 {
                    return Ok(Self::identity());
                }
                let two_sqrt_a_alpha = 2.0 * sqrt_core(amp) * alpha;
                let a_plus = amp + 1.0;
                let a_minus = amp - 1.0;
                (
                    amp * (a_plus - a_minus * cos_w0 + two_sqrt_a_alpha),
                    2.0 * amp * (a_minus - a_plus * cos_w0),
                    amp * (a_plus - a_minus * cos_w0 - two_sqrt_a_alpha),
                    a_plus + a_minus * cos_w0 + two_sqrt_a_alpha,
                    -2.0 * (a_minus + a_plus * cos_w0),
                    a_plus + a_minus * cos_w0 - two_sqrt_a_alpha,
                )
            }
            EqBandKind::HighShelf => {
                if band.gain_db.abs() < 1e-6 {
                    return Ok(Self::identity());
                }
                let two_sqrt_a_alpha = 2.0 * sqrt_core(amp) * alpha;
                let a_plus = amp + 1.0;
                let a_minus = amp - 1.0;
                (
                    amp * (a_plus + a_minus * cos_w0 + two_sqrt_a_alpha),
                    -2.0 * amp * (a_minus + a_plus * cos_w0),
                    amp * (a_plus + a_minus * cos_w0 - two_sqrt_a_alpha),
                    a_plus - a_minus * cos_w0 + two_sqrt_a_alpha,
                    2.0 * (a_minus - a_plus * cos_w0),
                    a_plus - a_minus * cos_w0 - two_sqrt_a_alpha,
                )
            }
            EqBandKind::LowPass => {
                let one_minus_cos = 1.0 - cos_w0;
                (
                    one_minus_cos * 0.5,
                    one_minus_cos,
                    one_minus_cos * 0.5,
                    1.0 + alpha,
                    -2.0 * cos_w0,
                    1.0 - alpha,
                )
            }
            EqBandKind::HighPass => {
                let one_plus_cos = 1.0 + cos_w0;
                (
                    one_plus_cos * 0.5,
                    -one_plus_cos,
                    one_plus_cos * 0.5,
                    1.0 + alpha,
                    -2.0 * cos_w0,
                    1.0 - alpha,
                )
            }
        };

        let inv_a0 = 1.0 / a0;
        Ok(Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        })
    }

    pub fn magnitude_db(&self, freq_hz: f32, sample_rate_hz: f32) -> f32 {
        let sr = f64::from(sample_rate_hz.max(MIN_SAMPLE_RATE_HZ));
        let f = f64::from(freq_hz.clamp(0.0, sample_rate_hz * 0.5));
        let w = TAU * f / sr;
        let (sin1, cos1) = sin_cos_core(w);
        let (sin2, cos2) = sin_cos_core(2.0 * w);

        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);

        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = (den_re * den_re + den_im * den_im).max(1e-24);
        let mag = sqrt_core(num_mag_sq / den_mag_sq).max(1e-12);
        (20.0 * log10_core(mag)) as f32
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

    fn process_sample(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let next_z2 = c.b2 * input - c.a2 * out;
        self.z1 = sanitize_state(next_z1);
        self.z2 = sanitize_state(next_z2);
        sanitize_state(out)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParametricEqTelemetry {
    pub processed_frames: u64,
    pub sanitized_samples: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct ParametricEq3Processor {
    config: ParametricEq3Config,
    coeffs: [BiquadCoeffs; BAND_COUNT],
    states: [BiquadState; BAND_COUNT],
    output_gain_lin: f64,
}

impl ParametricEq3Processor {
    pub fn new(config: ParametricEq3Config) -> Result<Self, ParametricEqError> {
        config.validate()?;
        let coeffs = compute_all_coeffs(&config)?;
        let output_gain_lin = db_to_linear(f64::from(config.output_gain_db));
        Ok(Self {
            config,
            coeffs,
            states: [BiquadState::default(); BAND_COUNT],
            output_gain_lin,
        })
    }

    pub fn config(&self) -> ParametricEq3Config {
        self.config
    }

    pub fn set_config(&mut self, config: ParametricEq3Config) -> Result<(), ParametricEqError> {
        config.validate()?;
        self.coeffs = compute_all_coeffs(&config)?;
        self.output_gain_lin = db_to_linear(f64::from(config.output_gain_db));
        self.config = config;
        Ok(())
    }

    pub fn set_band(&mut self, index: usize, band: EqBandConfig) -> Result<(), ParametricEqError> {
        if index >= BAND_COUNT {
            return Err(ParametricEqError::InvalidBandIndex);
        }
        let next_coeffs = BiquadCoeffs::from_band(band, self.config.sample_rate_hz)?;
        self.config.bands[index] = band;
        self.coeffs[index] = next_coeffs;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_output_gain_db(&mut self, output_gain_db: f32) -> Result<(), ParametricEqError> {
        if !output_gain_db.is_finite()
            || output_gain_db < MIN_OUTPUT_GAIN_DB
            || output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(ParametricEqError::InvalidOutputGainDb);
        }
        self.config.output_gain_db = output_gain_db;
        self.output_gain_lin = db_to_linear(f64::from(output_gain_db));
        Ok(())
    }

    pub fn band_coeffs(&self, index: usize) -> Result<BiquadCoeffs, ParametricEqError> {
        if index >= BAND_COUNT {
            return Err(ParametricEqError::InvalidBandIndex);
        }
        Ok(self.coeffs[index])
    }

    pub fn reset(&mut self) {
        let mut i = 0usize;
        while i < BAND_COUNT {
            self.states[i].reset();
            i += 1;
        }
    }

    pub fn response_db(&self, freq_hz: f32) -> f32 {
        if self.config.bypass {
            return 0.0;
        }
        let mut total = self.config.output_gain_db;
        let mut i = 0usize;
        while i < BAND_COUNT {
            total += self.coeffs[i].magnitude_db(freq_hz, self.config.sample_rate_hz);
            i += 1;
        }
        total
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let (clean, _) = sanitize_f32(input);
        if self.config.bypass {
            return clean;
        }
        let mut x = f64::from(clean);
        let mut i = 0usize;
        while i < BAND_COUNT {
            x = self.states[i].process_sample(x, self.coeffs[i]);
            i += 1;
        }
        let scaled = x * self.output_gain_lin;
        let (out, _) = sanitize_f32(scaled as f32);
        out
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) -> ParametricEqTelemetry {
        let mut sanitized = 0u64;
        let mut idx = 0usize;
        while idx < buffer.len() {
            let (clean, was_sanitized) = sanitize_f32(buffer[idx]);
            if was_sanitized {
                sanitized += 1;
            }
            if self.config.bypass {
                buffer[idx] = clean;
            } else {
                let mut x = f64::from(clean);
                let mut b = 0usize;
                while b < BAND_COUNT {
                    x = self.states[b].process_sample(x, self.coeffs[b]);
                    b += 1;
                }
                let (out, out_sanitized) = sanitize_f32((x * self.output_gain_lin) as f32);
                if out_sanitized {
                    sanitized += 1;
                }
                buffer[idx] = out;
            }
            idx += 1;
        }
        ParametricEqTelemetry {
            processed_frames: buffer.len() as u64,
            sanitized_samples: sanitized,
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<ParametricEqTelemetry, ParametricEqError> {
        if input.len() != output.len() {
            return Err(ParametricEqError::BufferLengthMismatch);
        }
        let mut sanitized = 0u64;
        let mut idx = 0usize;
        while idx < input.len() {
            let (clean, was_sanitized) = sanitize_f32(input[idx]);
            if was_sanitized {
                sanitized += 1;
            }
            if self.config.bypass {
                output[idx] = clean;
            } else {
                let mut x = f64::from(clean);
                let mut b = 0usize;
                while b < BAND_COUNT {
                    x = self.states[b].process_sample(x, self.coeffs[b]);
                    b += 1;
                }
                let (out, out_sanitized) = sanitize_f32((x * self.output_gain_lin) as f32);
                if out_sanitized {
                    sanitized += 1;
                }
                output[idx] = out;
            }
            idx += 1;
        }
        Ok(ParametricEqTelemetry {
            processed_frames: input.len() as u64,
            sanitized_samples: sanitized,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoParametricEq3Processor {
    config: ParametricEq3Config,
    coeffs: [BiquadCoeffs; BAND_COUNT],
    left_states: [BiquadState; BAND_COUNT],
    right_states: [BiquadState; BAND_COUNT],
    output_gain_lin: f64,
}

impl StereoParametricEq3Processor {
    pub fn new(config: ParametricEq3Config) -> Result<Self, ParametricEqError> {
        config.validate()?;
        let coeffs = compute_all_coeffs(&config)?;
        let output_gain_lin = db_to_linear(f64::from(config.output_gain_db));
        Ok(Self {
            config,
            coeffs,
            left_states: [BiquadState::default(); BAND_COUNT],
            right_states: [BiquadState::default(); BAND_COUNT],
            output_gain_lin,
        })
    }

    pub fn config(&self) -> ParametricEq3Config {
        self.config
    }

    pub fn set_config(&mut self, config: ParametricEq3Config) -> Result<(), ParametricEqError> {
        config.validate()?;
        self.coeffs = compute_all_coeffs(&config)?;
        self.output_gain_lin = db_to_linear(f64::from(config.output_gain_db));
        self.config = config;
        Ok(())
    }

    pub fn set_band(&mut self, index: usize, band: EqBandConfig) -> Result<(), ParametricEqError> {
        if index >= BAND_COUNT {
            return Err(ParametricEqError::InvalidBandIndex);
        }
        let next_coeffs = BiquadCoeffs::from_band(band, self.config.sample_rate_hz)?;
        self.config.bands[index] = band;
        self.coeffs[index] = next_coeffs;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_output_gain_db(&mut self, output_gain_db: f32) -> Result<(), ParametricEqError> {
        if !output_gain_db.is_finite()
            || output_gain_db < MIN_OUTPUT_GAIN_DB
            || output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(ParametricEqError::InvalidOutputGainDb);
        }
        self.config.output_gain_db = output_gain_db;
        self.output_gain_lin = db_to_linear(f64::from(output_gain_db));
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut i = 0usize;
        while i < BAND_COUNT {
            self.left_states[i].reset();
            self.right_states[i].reset();
            i += 1;
        }
    }

    pub fn response_db(&self, freq_hz: f32) -> f32 {
        if self.config.bypass {
            return 0.0;
        }
        let mut total = self.config.output_gain_db;
        let mut i = 0usize;
        while i < BAND_COUNT {
            total += self.coeffs[i].magnitude_db(freq_hz, self.config.sample_rate_hz);
            i += 1;
        }
        total
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, _) = sanitize_f32(left);
        let (clean_r, _) = sanitize_f32(right);
        if self.config.bypass {
            return (clean_l, clean_r);
        }
        let mut xl = f64::from(clean_l);
        let mut xr = f64::from(clean_r);
        let mut b = 0usize;
        while b < BAND_COUNT {
            xl = self.left_states[b].process_sample(xl, self.coeffs[b]);
            xr = self.right_states[b].process_sample(xr, self.coeffs[b]);
            b += 1;
        }
        let (out_l, _) = sanitize_f32((xl * self.output_gain_lin) as f32);
        let (out_r, _) = sanitize_f32((xr * self.output_gain_lin) as f32);
        (out_l, out_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<ParametricEqTelemetry, ParametricEqError> {
        if left.len() != right.len() {
            return Err(ParametricEqError::BufferLengthMismatch);
        }
        let mut sanitized = 0u64;
        let mut idx = 0usize;
        while idx < left.len() {
            let (clean_l, sl) = sanitize_f32(left[idx]);
            let (clean_r, sr) = sanitize_f32(right[idx]);
            if sl {
                sanitized += 1;
            }
            if sr {
                sanitized += 1;
            }
            if self.config.bypass {
                left[idx] = clean_l;
                right[idx] = clean_r;
            } else {
                let mut xl = f64::from(clean_l);
                let mut xr = f64::from(clean_r);
                let mut b = 0usize;
                while b < BAND_COUNT {
                    xl = self.left_states[b].process_sample(xl, self.coeffs[b]);
                    xr = self.right_states[b].process_sample(xr, self.coeffs[b]);
                    b += 1;
                }
                let (out_l, osl) = sanitize_f32((xl * self.output_gain_lin) as f32);
                let (out_r, osr) = sanitize_f32((xr * self.output_gain_lin) as f32);
                if osl {
                    sanitized += 1;
                }
                if osr {
                    sanitized += 1;
                }
                left[idx] = out_l;
                right[idx] = out_r;
            }
            idx += 1;
        }
        Ok(ParametricEqTelemetry {
            processed_frames: left.len() as u64,
            sanitized_samples: sanitized,
        })
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<ParametricEqTelemetry, ParametricEqError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(ParametricEqError::BufferLengthMismatch);
        }
        let mut sanitized = 0u64;
        let mut idx = 0usize;
        while idx < len {
            let (clean_l, sl) = sanitize_f32(in_left[idx]);
            let (clean_r, sr) = sanitize_f32(in_right[idx]);
            if sl {
                sanitized += 1;
            }
            if sr {
                sanitized += 1;
            }
            if self.config.bypass {
                out_left[idx] = clean_l;
                out_right[idx] = clean_r;
            } else {
                let mut xl = f64::from(clean_l);
                let mut xr = f64::from(clean_r);
                let mut b = 0usize;
                while b < BAND_COUNT {
                    xl = self.left_states[b].process_sample(xl, self.coeffs[b]);
                    xr = self.right_states[b].process_sample(xr, self.coeffs[b]);
                    b += 1;
                }
                let (ol, osl) = sanitize_f32((xl * self.output_gain_lin) as f32);
                let (or_val, osr) = sanitize_f32((xr * self.output_gain_lin) as f32);
                if osl {
                    sanitized += 1;
                }
                if osr {
                    sanitized += 1;
                }
                out_left[idx] = ol;
                out_right[idx] = or_val;
            }
            idx += 1;
        }
        Ok(ParametricEqTelemetry {
            processed_frames: len as u64,
            sanitized_samples: sanitized,
        })
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), ParametricEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(ParametricEqError::InvalidSampleRate);
    }
    Ok(())
}

fn compute_all_coeffs(
    config: &ParametricEq3Config,
) -> Result<[BiquadCoeffs; BAND_COUNT], ParametricEqError> {
    let c0 = BiquadCoeffs::from_band(config.bands[0], config.sample_rate_hz)?;
    let c1 = BiquadCoeffs::from_band(config.bands[1], config.sample_rate_hz)?;
    let c2 = BiquadCoeffs::from_band(config.bands[2], config.sample_rate_hz)?;
    Ok([c0, c1, c2])
}

fn sanitize_f32(x: f32) -> (f32, bool) {
    if !x.is_finite() || x.abs() < DENORMAL_F32 {
        return (0.0, x != 0.0);
    }
    (x, false)
}

fn sanitize_state(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_F64 {
        return 0.0;
    }
    x
}

fn db_to_linear(db: f64) -> f64 {
    pow10_core(db / 20.0)
}

fn sqrt_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = exp / 2;
    let guess_bits = ((half_exp + 1023) as u64) << 52;
    let mut y = f64::from_bits(guess_bits);
    let mut i = 0usize;
    while i < 8 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn sin_cos_core(x: f64) -> (f64, f64) {
    let mut r = x % TAU;
    if r > PI {
        r -= TAU;
    } else if r < -PI {
        r += TAU;
    }
    let mut quadrant = 0i32;
    if r > FRAC_PI_2 {
        r = PI - r;
        quadrant = 1;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
        quadrant = 1;
    }
    let s = sin_taylor(r);
    let c = cos_taylor(r);
    if quadrant == 0 { (s, c) } else { (s, -c) }
}

fn sin_taylor(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1usize;
    while n <= 9 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * x2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn cos_taylor(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 9 {
        let denom = ((2 * n - 1) * (2 * n)) as f64;
        term = -term * x2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn exp_core(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k_f = (x / LN_2 + if x >= 0.0 { 0.5 } else { -0.5 }) as i64;
    let r = x - (k_f as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 16 {
        term = term * r / (n as f64);
        sum += term;
        n += 1;
    }
    let scale_exp = k_f + 1023;
    if scale_exp <= 0 {
        return 0.0;
    }
    if scale_exp >= 2047 {
        return f64::MAX;
    }
    let scale = f64::from_bits((scale_exp as u64) << 52);
    sum * scale
}

fn ln_core(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & ((1u64 << 52) - 1)) | (1023u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if m > SQRT2_F64 {
        m *= 0.5;
        exp += 1;
    } else if m < INV_SQRT2_F64 {
        m *= 2.0;
        exp -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = t;
    let mut k = 1usize;
    while k <= 12 {
        pow_t *= t2;
        sum += pow_t / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn pow10_core(x: f64) -> f64 {
    exp_core(x * LN_10)
}

fn log10_core(x: f64) -> f64 {
    ln_core(x) / LN_10
}

#[cfg(test)]
mod tests;
