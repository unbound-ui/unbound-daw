#[cfg(test)]
mod tests;

const PI_F64: f64 = core::f64::consts::PI;
const TWO_PI_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN_10_F64: f64 = core::f64::consts::LN_10;
const INV_LN_10_F64: f64 = core::f64::consts::LOG10_E;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 20.0;
const MAX_NYQUIST_RATIO: f32 = 0.45;
const MAX_DRIVE: f32 = 10.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 12.0;
const MIN_Q: f32 = 0.25;
const MAX_Q: f32 = 8.0;
const DC_BLOCK_CUTOFF_HZ: f64 = 20.0;
const BUTTERWORTH_Q: f64 = 0.707_106_781_186_547_6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidDrive,
    InvalidHarmonicBalance,
    InvalidMix,
    InvalidOutputTrim,
    InvalidBandwidth,
    NonFiniteInput,
    ChannelBufferMismatch,
}

impl ExciterError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 到 384000 Hz 之间的有限数值",
            Self::InvalidCrossoverFreq => {
                "分频频率必须为有限数值且满足 20 Hz <= 频率 < 0.45 * 采样率"
            }
            Self::InvalidDrive => "激励驱动量必须是 0.0 到 10.0 之间的有限数值",
            Self::InvalidHarmonicBalance => "偶次与奇次谐波权重必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidMix => "干湿混合比例必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidOutputTrim => "输出增益微调必须是 -24.0 到 12.0 dB 之间的有限数值",
            Self::InvalidBandwidth => "带通谐波塑形品质因数必须是 0.25 到 8.0 之间的有限数值",
            Self::NonFiniteInput => "输入缓冲包含非有限浮点采样值",
            Self::ChannelBufferMismatch => "左右声道缓冲长度不一致",
        }
    }
}

impl core::fmt::Display for ExciterError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for ExciterError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HarmonicTopology {
    TubeAsymmetric,
    TapeSymmetric,
    #[default]
    BalancedAural,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterParams {
    pub sample_rate: f32,
    pub crossover_hz: f32,
    pub drive: f32,
    pub even_amount: f32,
    pub odd_amount: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub harmonic_q: f32,
    pub wet_polarity_invert: bool,
    pub dc_block_enabled: bool,
    pub topology: HarmonicTopology,
}

impl Default for ExciterParams {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            crossover_hz: 2_500.0,
            drive: 1.5,
            even_amount: 0.45,
            odd_amount: 0.35,
            mix: 0.25,
            output_trim_db: 0.0,
            harmonic_q: 0.707,
            wet_polarity_invert: false,
            dc_block_enabled: true,
            topology: HarmonicTopology::BalancedAural,
        }
    }
}

impl ExciterParams {
    pub fn validate(&self) -> Result<(), ExciterError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(ExciterError::InvalidSampleRate);
        }
        let max_fc = self.sample_rate * MAX_NYQUIST_RATIO;
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz >= max_fc
        {
            return Err(ExciterError::InvalidCrossoverFreq);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > MAX_DRIVE {
            return Err(ExciterError::InvalidDrive);
        }
        if !self.even_amount.is_finite()
            || self.even_amount < 0.0
            || self.even_amount > 1.0
            || !self.odd_amount.is_finite()
            || self.odd_amount < 0.0
            || self.odd_amount > 1.0
        {
            return Err(ExciterError::InvalidHarmonicBalance);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ExciterError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(ExciterError::InvalidOutputTrim);
        }
        if !self.harmonic_q.is_finite() || self.harmonic_q < MIN_Q || self.harmonic_q > MAX_Q {
            return Err(ExciterError::InvalidBandwidth);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExciterMeterSnapshot {
    pub low_peak: f32,
    pub high_peak: f32,
    pub even_rms: f32,
    pub odd_rms: f32,
    pub wet_peak: f32,
    pub output_peak: f32,
    pub clipped_samples: u64,
}

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Biquad {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lowpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let omega = TWO_PI_F64 * freq_hz / sample_rate;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cos_w) * inv_a0;
        self.b0 = 0.5 * b1;
        self.b1 = b1;
        self.b2 = 0.5 * b1;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let omega = TWO_PI_F64 * freq_hz / sample_rate;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 + cos_w) * inv_a0;
        self.b0 = b0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_bandpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let omega = TWO_PI_F64 * freq_hz / sample_rate;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = alpha * inv_a0;
        self.b1 = 0.0;
        self.b2 = -alpha * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        let z1 = self.b1 * input - self.a1 * out + self.z2;
        let z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_denormal(z1);
        self.z2 = flush_denormal(z2);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Lr4Crossover {
    lp1: Biquad,
    lp2: Biquad,
    hp1: Biquad,
    hp2: Biquad,
}

impl Lr4Crossover {
    fn configure(&mut self, sample_rate: f64, crossover_hz: f64) {
        self.lp1
            .set_lowpass(sample_rate, crossover_hz, BUTTERWORTH_Q);
        self.lp2
            .set_lowpass(sample_rate, crossover_hz, BUTTERWORTH_Q);
        self.hp1
            .set_highpass(sample_rate, crossover_hz, BUTTERWORTH_Q);
        self.hp2
            .set_highpass(sample_rate, crossover_hz, BUTTERWORTH_Q);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    fn split(&mut self, input: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(input));
        let high = self.hp2.process(self.hp1.process(input));
        (low, high)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    x_prev: f64,
    y_prev: f64,
}

impl Default for DcBlocker {
    fn default() -> Self {
        Self {
            r: 0.995,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }
}

impl DcBlocker {
    fn configure(&mut self, sample_rate: f64, cutoff_hz: f64) {
        let r = exp_f64(-TWO_PI_F64 * cutoff_hz / sample_rate);
        self.r = clamp_f64(r, 0.85, 0.9999);
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = input - self.x_prev + self.r * self.y_prev;
        self.x_prev = input;
        self.y_prev = flush_denormal(out);
        self.y_prev
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelState {
    crossover: Lr4Crossover,
    even_dc_blocker: DcBlocker,
    harmonic_focus: Biquad,
}

impl ChannelState {
    fn configure(&mut self, sample_rate: f64, crossover_hz: f64, harmonic_q: f64) {
        self.crossover.configure(sample_rate, crossover_hz);
        self.even_dc_blocker
            .configure(sample_rate, DC_BLOCK_CUTOFF_HZ);
        let focus_hz = clamp_f64(
            crossover_hz * 1.4,
            MIN_CROSSOVER_HZ as f64,
            sample_rate * 0.44,
        );
        self.harmonic_focus
            .set_bandpass(sample_rate, focus_hz, harmonic_q);
    }

    fn reset(&mut self) {
        self.crossover.reset();
        self.even_dc_blocker.reset();
        self.harmonic_focus.reset();
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HarmonicExciterAuralDsp {
    params: ExciterParams,
    channels: [ChannelState; 2],
    output_trim_lin: f64,
    even_weight: f64,
    odd_weight: f64,
    meter_low_peak: f64,
    meter_high_peak: f64,
    meter_even_sq_sum: f64,
    meter_odd_sq_sum: f64,
    meter_wet_peak: f64,
    meter_out_peak: f64,
    meter_samples: u64,
    clipped_samples: u64,
}

impl HarmonicExciterAuralDsp {
    pub fn new(params: ExciterParams) -> Result<Self, ExciterError> {
        params.validate()?;
        let mut engine = Self {
            params,
            channels: [ChannelState::default(); 2],
            output_trim_lin: 1.0,
            even_weight: 0.45,
            odd_weight: 0.35,
            meter_low_peak: 0.0,
            meter_high_peak: 0.0,
            meter_even_sq_sum: 0.0,
            meter_odd_sq_sum: 0.0,
            meter_wet_peak: 0.0,
            meter_out_peak: 0.0,
            meter_samples: 0,
            clipped_samples: 0,
        };
        engine.reconfigure_coeffs();
        Ok(engine)
    }

    pub fn params(&self) -> ExciterParams {
        self.params
    }

    pub fn set_params(&mut self, params: ExciterParams) -> Result<(), ExciterError> {
        params.validate()?;
        self.params = params;
        self.reconfigure_coeffs();
        Ok(())
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.meter_low_peak = 0.0;
        self.meter_high_peak = 0.0;
        self.meter_even_sq_sum = 0.0;
        self.meter_odd_sq_sum = 0.0;
        self.meter_wet_peak = 0.0;
        self.meter_out_peak = 0.0;
        self.meter_samples = 0;
        self.clipped_samples = 0;
    }

    pub fn meter_snapshot(&self) -> ExciterMeterSnapshot {
        let denom = if self.meter_samples == 0 {
            1.0
        } else {
            self.meter_samples as f64
        };
        ExciterMeterSnapshot {
            low_peak: self.meter_low_peak as f32,
            high_peak: self.meter_high_peak as f32,
            even_rms: sqrt_f64(self.meter_even_sq_sum / denom) as f32,
            odd_rms: sqrt_f64(self.meter_odd_sq_sum / denom) as f32,
            wet_peak: self.meter_wet_peak as f32,
            output_peak: self.meter_out_peak as f32,
            clipped_samples: self.clipped_samples,
        }
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        self.process_channel_sample(0, input as f64) as f32
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let out_l = self.process_channel_sample(0, left as f64) as f32;
        let out_r = self.process_channel_sample(1, right as f64) as f32;
        (out_l, out_r)
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), ExciterError> {
        if input.len() != output.len() {
            return Err(ExciterError::ChannelBufferMismatch);
        }
        for &sample in input {
            if !sample.is_finite() {
                return Err(ExciterError::NonFiniteInput);
            }
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_mono_sample(*src);
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), ExciterError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(ExciterError::ChannelBufferMismatch);
        }
        for i in 0..len {
            if !left_in[i].is_finite() || !right_in[i].is_finite() {
                return Err(ExciterError::NonFiniteInput);
            }
        }
        for i in 0..len {
            let (out_l, out_r) = self.process_stereo_frame(left_in[i], right_in[i]);
            left_out[i] = out_l;
            right_out[i] = out_r;
        }
        Ok(())
    }

    fn reconfigure_coeffs(&mut self) {
        let sr = self.params.sample_rate as f64;
        let fc = self.params.crossover_hz as f64;
        let q = self.params.harmonic_q as f64;
        for ch in &mut self.channels {
            ch.configure(sr, fc, q);
        }
        self.output_trim_lin = db_to_lin_f64(self.params.output_trim_db as f64);
        let (topo_even, topo_odd) = match self.params.topology {
            HarmonicTopology::TubeAsymmetric => (1.25, 0.65),
            HarmonicTopology::TapeSymmetric => (0.55, 1.30),
            HarmonicTopology::BalancedAural => (1.0, 1.0),
        };
        self.even_weight = (self.params.even_amount as f64) * topo_even;
        self.odd_weight = (self.params.odd_amount as f64) * topo_odd;
    }

    fn process_channel_sample(&mut self, channel_index: usize, input: f64) -> f64 {
        let safe_in = if input.is_finite() { input } else { 0.0 };
        let drive = self.params.drive as f64;
        let mix = self.params.mix as f64;
        let dc_block = self.params.dc_block_enabled;
        let polarity = if self.params.wet_polarity_invert {
            -1.0
        } else {
            1.0
        };
        let (low, high) = self.channels[channel_index].crossover.split(safe_in);
        let dry_sum = low + high;

        let driven = high * drive;
        let raw_even = (driven * driven) / (1.0 + 0.5 * driven * driven);
        let even_sig = if dc_block {
            self.channels[channel_index]
                .even_dc_blocker
                .process(raw_even)
        } else {
            raw_even
        };
        let odd_sig = if drive > 0.0 { tanh_f64(driven) } else { 0.0 };
        let blended = self.even_weight * even_sig + self.odd_weight * odd_sig;
        let shaped = self.channels[channel_index].harmonic_focus.process(blended);
        let wet = shaped * polarity;
        let out = (dry_sum + mix * wet) * self.output_trim_lin;

        let abs_low = abs_f64(low);
        let abs_high = abs_f64(high);
        let abs_wet = abs_f64(wet);
        let abs_out = abs_f64(out);
        if abs_low > self.meter_low_peak {
            self.meter_low_peak = abs_low;
        }
        if abs_high > self.meter_high_peak {
            self.meter_high_peak = abs_high;
        }
        if abs_wet > self.meter_wet_peak {
            self.meter_wet_peak = abs_wet;
        }
        if abs_out > self.meter_out_peak {
            self.meter_out_peak = abs_out;
        }
        if abs_out > 1.0 {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        self.meter_even_sq_sum += even_sig * even_sig;
        self.meter_odd_sq_sum += odd_sig * odd_sig;
        self.meter_samples = self.meter_samples.saturating_add(1);

        flush_denormal(out)
    }
}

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

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < 1.0e-30 { 0.0 } else { x }
}

fn wrap_pi_f64(mut x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let cycles = (x / TWO_PI_F64) as i64;
    x -= (cycles as f64) * TWO_PI_F64;
    while x > PI_F64 {
        x -= TWO_PI_F64;
    }
    while x < -PI_F64 {
        x += TWO_PI_F64;
    }
    x
}

fn sin_f64(x: f64) -> f64 {
    let mut t = wrap_pi_f64(x);
    if t > HALF_PI_F64 {
        t = PI_F64 - t;
    } else if t < -HALF_PI_F64 {
        t = -PI_F64 - t;
    }
    let t2 = t * t;
    t * (1.0
        + t2 * (-1.0 / 6.0
            + t2 * (1.0 / 120.0
                + t2 * (-1.0 / 5_040.0 + t2 * (1.0 / 362_880.0 - t2 / 39_916_800.0)))))
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI_F64)
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let kf = (x / LN_2_F64) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = kf as i32;
    let r = x - (k as f64) * LN_2_F64;
    let r2 = r * r;
    let p = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r * (1.0 / 5_040.0))))));
    let scale = if k >= -1022 && k <= 1023 {
        f64::from_bits(((k + 1023) as u64) << 52)
    } else if k < -1022 {
        0.0
    } else {
        f64::from_bits(0x7fe0_0000_0000_0000)
    };
    p * scale
}

fn tanh_f64(x: f64) -> f64 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2 = exp_f64(2.0 * x);
    (e2 - 1.0) / (e2 + 1.0)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    for _ in 0..5 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let y = (mant - 1.0) / (mant + 1.0);
    let y2 = y * y;
    let series = y
        * (1.0
            + y2 * (1.0 / 3.0
                + y2 * (1.0 / 5.0
                    + y2 * (1.0 / 7.0 + y2 * (1.0 / 9.0 + y2 * (1.0 / 11.0 + y2 / 13.0))))));
    2.0 * series + (exp as f64) * LN_2_F64
}

pub fn db_to_lin_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10_F64 / 20.0))
}

pub fn lin_to_db_f64(lin: f64) -> f64 {
    if lin <= 1.0e-12 {
        -240.0
    } else {
        20.0 * ln_f64(lin) * INV_LN_10_F64
    }
}
