use core::error::Error;
use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_CEILING_DB: f64 = -36.0;
const MAX_CEILING_DB: f64 = 6.0;
const MIN_OUTPUT_GAIN_DB: f64 = -36.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const MIN_DC_BLOCK_HZ: f64 = 1.0;
const MAX_DC_BLOCK_HZ: f64 = 120.0;
const DEFAULT_DC_BLOCK_HZ: f64 = 10.0;
const DENORMAL_THRESHOLD: f64 = 1e-24;
const MAX_OVERSAMPLING: usize = 4;
const TAPS_PER_PHASE: usize = 16;
const HALF_TAPS: usize = TAPS_PER_PHASE / 2;
const MAX_DECIM_TAPS: usize = TAPS_PER_PHASE * MAX_OVERSAMPLING;
const KAISER_BETA: f64 = 5.5;
const LN10_OVER_20: f64 = 0.115_129_254_649_702_29;
const TWO_OVER_PI: f64 = 0.636_619_772_367_581_4;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const TWO_PI: f64 = 6.283_185_307_179_586;
const FRAC_PI_6: f64 = 0.523_598_775_598_298_9;
const SQRT_3: f64 = 1.732_050_807_568_877_2;
const TAN_PI_12: f64 = 0.267_949_192_431_122_7;
const LN2: f64 = 0.693_147_180_559_945_3;
const INV_LN2: f64 = 1.442_695_040_888_963_4;
const CUBIC_KNEE_LIMIT: f64 = 1.5;
const CUBIC_COEFF: f64 = 4.0 / 27.0;
const HARD_KNEE_CEILING: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidCeilingDb,
    InvalidOutputGainDb,
    InvalidMix,
    InvalidDcBlockHz,
    MismatchedChannelLength,
}

impl fmt::Display for ClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率无效，必须为有限数值且位于 8000 至 768000 赫兹之间")
            }
            Self::InvalidDriveDb => {
                f.write_str("驱动增益无效，必须为有限数值且位于 -24 至 36 分贝之间")
            }
            Self::InvalidCeilingDb => {
                f.write_str("输出天花板无效，必须为有限数值且位于 -36 至 6 分贝之间")
            }
            Self::InvalidOutputGainDb => {
                f.write_str("输出补偿增益无效，必须为有限数值且位于 -36 至 24 分贝之间")
            }
            Self::InvalidMix => f.write_str("干湿混合比例无效，必须为有限数值且位于 0 至 1 之间"),
            Self::InvalidDcBlockHz => {
                f.write_str("直流阻隔截止频率无效，必须为有限数值且位于 1 至 120 赫兹之间")
            }
            Self::MismatchedChannelLength => f.write_str("左右声道缓冲区长度不一致"),
        }
    }
}

impl Error for ClipperError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipCurve {
    #[default]
    Tanh,
    Atan,
    Cubic,
    HardKnee,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OversamplingFactor {
    X1 = 1,
    X2 = 2,
    #[default]
    X4 = 4,
}

impl OversamplingFactor {
    #[inline]
    pub const fn as_usize(self) -> usize {
        self as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftClipperConfig {
    pub sample_rate_hz: f64,
    pub curve: ClipCurve,
    pub oversampling: OversamplingFactor,
    pub drive_db: f64,
    pub ceiling_db: f64,
    pub output_gain_db: f64,
    pub mix: f64,
    pub dc_block_enabled: bool,
    pub dc_block_hz: f64,
    pub auto_gain_compensate: bool,
}

impl Default for SoftClipperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            curve: ClipCurve::Tanh,
            oversampling: OversamplingFactor::X4,
            drive_db: 0.0,
            ceiling_db: 0.0,
            output_gain_db: 0.0,
            mix: 1.0,
            dc_block_enabled: true,
            dc_block_hz: DEFAULT_DC_BLOCK_HZ,
            auto_gain_compensate: false,
        }
    }
}

impl SoftClipperConfig {
    pub fn validate(&self) -> Result<(), ClipperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ClipperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(ClipperError::InvalidDriveDb);
        }
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(ClipperError::InvalidCeilingDb);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(ClipperError::InvalidOutputGainDb);
        }
        if !self.mix.is_finite() || self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(ClipperError::InvalidMix);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < MIN_DC_BLOCK_HZ
            || self.dc_block_hz > MAX_DC_BLOCK_HZ
        {
            return Err(ClipperError::InvalidDcBlockHz);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    pole: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let pole = compute_dc_pole(sample_rate_hz, cutoff_hz);
        Self {
            pole,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn update_params(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        self.pole = compute_dc_pole(sample_rate_hz, cutoff_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = flush_denormal(x - self.prev_in + self.pole * self.prev_out);
        self.prev_in = x;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone)]
pub struct SoftClipperChannel {
    config: SoftClipperConfig,
    drive_linear: f64,
    ceiling_linear: f64,
    inv_ceiling_linear: f64,
    output_gain_linear: f64,
    interp_kernels: [[f64; TAPS_PER_PHASE]; MAX_OVERSAMPLING],
    decim_kernel: [f64; MAX_DECIM_TAPS],
    decim_len: usize,
    up_history: [f64; TAPS_PER_PHASE],
    up_write_idx: usize,
    down_history: [f64; MAX_DECIM_TAPS],
    down_write_idx: usize,
    dc_blocker: DcBlocker,
}

impl SoftClipperChannel {
    pub fn new(config: SoftClipperConfig) -> Result<Self, ClipperError> {
        config.validate()?;
        let factor = config.oversampling.as_usize();
        let interp_kernels = build_polyphase_interp_kernels(factor);
        let (decim_kernel, decim_len) = build_decim_kernel(factor);
        let drive_linear = db_to_linear(config.drive_db);
        let ceiling_linear = db_to_linear(config.ceiling_db);
        let output_gain_linear = compute_output_gain(&config, drive_linear);
        let dc_blocker = DcBlocker::new(config.sample_rate_hz, config.dc_block_hz);
        Ok(Self {
            config,
            drive_linear,
            ceiling_linear,
            inv_ceiling_linear: 1.0 / ceiling_linear,
            output_gain_linear,
            interp_kernels,
            decim_kernel,
            decim_len,
            up_history: [0.0; TAPS_PER_PHASE],
            up_write_idx: 0,
            down_history: [0.0; MAX_DECIM_TAPS],
            down_write_idx: 0,
            dc_blocker,
        })
    }

    pub fn config(&self) -> SoftClipperConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        if self.config.oversampling == OversamplingFactor::X1 {
            0
        } else {
            HALF_TAPS + (self.decim_len / (2 * self.config.oversampling.as_usize()))
        }
    }

    pub fn set_config(&mut self, config: SoftClipperConfig) -> Result<(), ClipperError> {
        config.validate()?;
        let factor_changed = config.oversampling != self.config.oversampling;
        self.config = config;
        self.drive_linear = db_to_linear(config.drive_db);
        self.ceiling_linear = db_to_linear(config.ceiling_db);
        self.inv_ceiling_linear = 1.0 / self.ceiling_linear;
        self.output_gain_linear = compute_output_gain(&config, self.drive_linear);
        self.dc_blocker
            .update_params(config.sample_rate_hz, config.dc_block_hz);
        if factor_changed {
            let factor = config.oversampling.as_usize();
            self.interp_kernels = build_polyphase_interp_kernels(factor);
            let (decim_kernel, decim_len) = build_decim_kernel(factor);
            self.decim_kernel = decim_kernel;
            self.decim_len = decim_len;
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.up_history.fill(0.0);
        self.up_write_idx = 0;
        self.down_history.fill(0.0);
        self.down_write_idx = 0;
        self.dc_blocker.reset();
    }

    #[inline]
    pub fn process_sample(&mut self, sample: f64) -> f64 {
        let dry = sanitize_sample(sample);
        let shaped = match self.config.oversampling {
            OversamplingFactor::X1 => self.shape_sample(dry),
            OversamplingFactor::X2 | OversamplingFactor::X4 => {
                self.process_oversampled(dry, self.config.oversampling.as_usize())
            }
        };
        let wet_scaled = flush_denormal(shaped * self.output_gain_linear);
        let wet_dc = if self.config.dc_block_enabled {
            self.dc_blocker.process(wet_scaled)
        } else {
            wet_scaled
        };
        let mixed = dry * (1.0 - self.config.mix) + wet_dc * self.config.mix;
        sanitize_sample(mixed)
    }

    pub fn process_buffer(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    #[inline]
    fn shape_sample(&self, input: f64) -> f64 {
        let driven = sanitize_sample(input * self.drive_linear * self.inv_ceiling_linear);
        let clipped = apply_curve(self.config.curve, driven);
        flush_denormal(clipped * self.ceiling_linear)
    }

    #[inline]
    fn process_oversampled(&mut self, dry: f64, factor: usize) -> f64 {
        self.up_history[self.up_write_idx] = dry;
        let mut phase = 0;
        while phase < factor {
            let kernel = &self.interp_kernels[phase];
            let mut acc = 0.0_f64;
            let mut idx = self.up_write_idx;
            let mut tap = 0;
            while tap < TAPS_PER_PHASE {
                acc += self.up_history[idx] * kernel[tap];
                if idx == 0 {
                    idx = TAPS_PER_PHASE - 1;
                } else {
                    idx -= 1;
                }
                tap += 1;
            }
            let shaped = self.shape_sample(acc);
            self.down_history[self.down_write_idx] = shaped;
            self.down_write_idx += 1;
            if self.down_write_idx >= self.decim_len {
                self.down_write_idx = 0;
            }
            phase += 1;
        }
        self.up_write_idx += 1;
        if self.up_write_idx >= TAPS_PER_PHASE {
            self.up_write_idx = 0;
        }

        let mut out = 0.0_f64;
        let mut idx = if self.down_write_idx == 0 {
            self.decim_len - 1
        } else {
            self.down_write_idx - 1
        };
        let mut tap = 0;
        while tap < self.decim_len {
            out += self.down_history[idx] * self.decim_kernel[tap];
            if idx == 0 {
                idx = self.decim_len - 1;
            } else {
                idx -= 1;
            }
            tap += 1;
        }
        sanitize_sample(out)
    }
}

#[derive(Debug, Clone)]
pub struct StereoSoftClipper {
    left: SoftClipperChannel,
    right: SoftClipperChannel,
}

impl StereoSoftClipper {
    pub fn new(config: SoftClipperConfig) -> Result<Self, ClipperError> {
        let left = SoftClipperChannel::new(config)?;
        let right = left.clone();
        Ok(Self { left, right })
    }

    pub fn config(&self) -> SoftClipperConfig {
        self.left.config()
    }

    pub fn latency_samples(&self) -> usize {
        self.left.latency_samples()
    }

    pub fn set_config(&mut self, config: SoftClipperConfig) -> Result<(), ClipperError> {
        self.left.set_config(config)?;
        self.right.set_config(config)
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ClipperError> {
        if left.len() != right.len() {
            return Err(ClipperError::MismatchedChannelLength);
        }
        self.left.process_buffer(left);
        self.right.process_buffer(right);
        Ok(())
    }
}

#[inline]
fn apply_curve(curve: ClipCurve, x: f64) -> f64 {
    match curve {
        ClipCurve::Tanh => approx_tanh(x),
        ClipCurve::Atan => TWO_OVER_PI * approx_atan(HALF_PI * x),
        ClipCurve::Cubic => {
            if x <= -CUBIC_KNEE_LIMIT {
                -HARD_KNEE_CEILING
            } else if x >= CUBIC_KNEE_LIMIT {
                HARD_KNEE_CEILING
            } else {
                x - (x * x * x) * CUBIC_COEFF
            }
        }
        ClipCurve::HardKnee => x.clamp(-HARD_KNEE_CEILING, HARD_KNEE_CEILING),
    }
}

#[inline]
fn compute_output_gain(config: &SoftClipperConfig, drive_linear: f64) -> f64 {
    let user_gain = db_to_linear(config.output_gain_db);
    if config.auto_gain_compensate {
        user_gain / drive_linear.max(1e-6)
    } else {
        user_gain
    }
}

#[inline]
fn compute_dc_pole(sample_rate_hz: f64, cutoff_hz: f64) -> f64 {
    let pole = approx_exp(-TWO_PI * cutoff_hz / sample_rate_hz);
    pole.clamp(0.0, 0.999_999)
}

#[inline]
fn flush_denormal(value: f64) -> f64 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

#[inline]
fn sanitize_sample(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    approx_exp(db * LN10_OVER_20)
}

fn round_to_i64(value: f64) -> i64 {
    if value >= 0.0 {
        (value + 0.5) as i64
    } else {
        (value - 0.5) as i64
    }
}

fn pow2_i64(exp: i64) -> f64 {
    let clamped = exp.clamp(-1020, 1020);
    let bits = ((clamped + 1023) as u64) << 52;
    f64::from_bits(bits)
}

fn approx_exp(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let k = round_to_i64(x * INV_LN2);
    let r = x - (k as f64) * LN2;
    let mut sum = 1.0_f64;
    let mut term = 1.0_f64;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    sum * pow2_i64(k)
}

fn approx_tanh(x: f64) -> f64 {
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    let abs_x = x.abs();
    let e2 = approx_exp(-2.0 * abs_x);
    let mag = (1.0 - e2) / (1.0 + e2);
    if x < 0.0 { -mag } else { mag }
}

fn approx_atan(x: f64) -> f64 {
    let negative = x < 0.0;
    let mut u = x.abs();
    let invert = u > 1.0;
    if invert {
        u = 1.0 / u;
    }
    let shift = u > TAN_PI_12;
    let t = if shift {
        (SQRT_3 * u - 1.0) / (SQRT_3 + u)
    } else {
        u
    };
    let t2 = t * t;
    let mut poly = t;
    let mut power = t;
    let mut k = 1;
    while k <= 6 {
        power = -power * t2;
        poly += power / ((2 * k + 1) as f64);
        k += 1;
    }
    let mut angle = if shift { FRAC_PI_6 + poly } else { poly };
    if invert {
        angle = HALF_PI - angle;
    }
    if negative { -angle } else { angle }
}

fn approx_sin(x: f64) -> f64 {
    let turns = round_to_i64(x / TWO_PI);
    let mut r = x - (turns as f64) * TWO_PI;
    if r > HALF_PI {
        r = PI - r;
    } else if r < -HALF_PI {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut sum = r;
    let mut term = r;
    let mut k = 1;
    while k <= 7 {
        let denom = ((2 * k) * (2 * k + 1)) as f64;
        term = -term * r2 / denom;
        sum += term;
        k += 1;
    }
    sum
}

fn approx_sqrt(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + (1023_u64 << 51));
    let mut iter = 0;
    while iter < 6 {
        guess = 0.5 * (guess + x / guess);
        iter += 1;
    }
    guess
}

fn bessel_i0(x: f64) -> f64 {
    let half_x = x * 0.5;
    let half_x_sq = half_x * half_x;
    let mut sum = 1.0_f64;
    let mut term = 1.0_f64;
    let mut k = 1;
    while k <= 24 {
        let kf = k as f64;
        term *= half_x_sq / (kf * kf);
        sum += term;
        if term < 1e-16 * sum {
            break;
        }
        k += 1;
    }
    sum
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-12 {
        1.0
    } else {
        let px = PI * x;
        approx_sin(px) / px
    }
}

fn build_polyphase_interp_kernels(factor: usize) -> [[f64; TAPS_PER_PHASE]; MAX_OVERSAMPLING] {
    let mut kernels = [[0.0_f64; TAPS_PER_PHASE]; MAX_OVERSAMPLING];
    let half_span = (TAPS_PER_PHASE as f64) * 0.5;
    let inv_i0_beta = 1.0 / bessel_i0(KAISER_BETA);

    let mut phase = 0;
    while phase < factor {
        if phase == 0 {
            kernels[0][HALF_TAPS] = 1.0;
            phase += 1;
            continue;
        }
        let frac = (phase as f64) / (factor as f64);
        let mut sum = 0.0_f64;
        let mut tap = 0;
        while tap < TAPS_PER_PHASE {
            let t = (tap as f64 - HALF_TAPS as f64) - frac;
            let norm = (t / half_span).clamp(-1.0, 1.0);
            let radial = approx_sqrt((1.0 - norm * norm).max(0.0));
            let window = bessel_i0(KAISER_BETA * radial) * inv_i0_beta;
            let weight = sinc(t) * window;
            kernels[phase][tap] = weight;
            sum += weight;
            tap += 1;
        }
        if sum.abs() > 1e-12 {
            let inv_sum = 1.0 / sum;
            let mut tap = 0;
            while tap < TAPS_PER_PHASE {
                kernels[phase][tap] *= inv_sum;
                tap += 1;
            }
        }
        phase += 1;
    }
    kernels
}

fn build_decim_kernel(factor: usize) -> ([f64; MAX_DECIM_TAPS], usize) {
    let mut kernel = [0.0_f64; MAX_DECIM_TAPS];
    if factor <= 1 {
        kernel[0] = 1.0;
        return (kernel, 1);
    }
    let len = TAPS_PER_PHASE * factor;
    let center = ((len - 1) as f64) * 0.5;
    let half_span = (len as f64) * 0.5;
    let inv_i0_beta = 1.0 / bessel_i0(KAISER_BETA);
    let cutoff = 0.9 / (factor as f64);
    let mut sum = 0.0_f64;
    let mut tap = 0;
    while tap < len {
        let t = tap as f64 - center;
        let norm = (t / half_span).clamp(-1.0, 1.0);
        let radial = approx_sqrt((1.0 - norm * norm).max(0.0));
        let window = bessel_i0(KAISER_BETA * radial) * inv_i0_beta;
        let weight = sinc(t * cutoff) * window;
        kernel[tap] = weight;
        sum += weight;
        tap += 1;
    }
    if sum.abs() > 1e-12 {
        let inv_sum = 1.0 / sum;
        let mut tap = 0;
        while tap < len {
            kernel[tap] *= inv_sum;
            tap += 1;
        }
    }
    (kernel, len)
}

#[cfg(test)]
mod tests;
