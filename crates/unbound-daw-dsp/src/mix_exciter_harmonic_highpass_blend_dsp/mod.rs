#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f32 = 3.141_592_7;
const TWO_PI: f32 = 6.283_185_5;
const HALF_PI: f32 = 1.570_796_4;
const INV_SQRT_2: f32 = 0.707_106_77;
const LOG2_10_DIV_20: f32 = 0.166_096_4;
const LN_2: f32 = 0.693_147_2;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CROSSOVER_HZ: f32 = 100.0;
const MAX_NYQUIST_RATIO: f32 = 0.45;
const MIN_DRIVE_DB: f32 = 0.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidDrive,
    InvalidHarmonicBalance,
    InvalidBlend,
    InvalidOutputTrim,
    BufferLengthMismatch,
}

impl ExciterError {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 范围内",
            Self::InvalidCrossoverFreq => {
                "分频截止频率必须为有限正数且不低于 100 Hz、低于奈奎斯特频率的 45%"
            }
            Self::InvalidDrive => "激励驱动量必须为有限值且处于 0.0 dB 至 24.0 dB 范围内",
            Self::InvalidHarmonicBalance => {
                "偶次与奇次谐波权重必须为有限值且处于 0.0 至 1.0 范围内"
            }
            Self::InvalidBlend => "干湿混合比例必须为有限值且处于 0.0 至 1.0 范围内",
            Self::InvalidOutputTrim => "输出补偿增益必须为有限值且处于 -24.0 dB 至 12.0 dB 范围内",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for ExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossoverSlope {
    FirstOrder6Db,
    SecondOrder12Db,
    FourthOrder24Db,
}

impl CrossoverSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FirstOrder6Db => "一阶高通 6 dB/oct",
            Self::SecondOrder12Db => "二阶巴特沃斯高通 12 dB/oct",
            Self::FourthOrder24Db => "四阶级联高通 24 dB/oct",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicMode {
    EvenWarm,
    OddBright,
    Balanced,
}

impl HarmonicMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EvenWarm => "偶次温暖",
            Self::OddBright => "奇次明亮",
            Self::Balanced => "均衡激励",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturationCurve {
    SoftTanh,
    SoftAlgebraic,
    AsymmetricTube,
}

impl SaturationCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SoftTanh => "双曲正切软饱和",
            Self::SoftAlgebraic => "代数软饱和",
            Self::AsymmetricTube => "非对称电子管软饱和",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterConfig {
    pub sample_rate_hz: f32,
    pub crossover_freq_hz: f32,
    pub slope: CrossoverSlope,
    pub drive_db: f32,
    pub even_amount: f32,
    pub odd_amount: f32,
    pub blend_wet: f32,
    pub output_trim_db: f32,
    pub curve: SaturationCurve,
    pub dc_block_enabled: bool,
    pub bypass: bool,
}

impl Default for ExciterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_freq_hz: 3_200.0,
            slope: CrossoverSlope::SecondOrder12Db,
            drive_db: 6.0,
            even_amount: 0.45,
            odd_amount: 0.55,
            blend_wet: 0.35,
            output_trim_db: 0.0,
            curve: SaturationCurve::SoftTanh,
            dc_block_enabled: true,
            bypass: false,
        }
    }
}

impl ExciterConfig {
    pub fn preset(mode: HarmonicMode, sample_rate_hz: f32) -> Result<Self, ExciterError> {
        let cfg = match mode {
            HarmonicMode::EvenWarm => Self {
                sample_rate_hz,
                crossover_freq_hz: 2_400.0,
                slope: CrossoverSlope::SecondOrder12Db,
                drive_db: 5.5,
                even_amount: 0.85,
                odd_amount: 0.15,
                blend_wet: 0.4,
                output_trim_db: 0.0,
                curve: SaturationCurve::AsymmetricTube,
                dc_block_enabled: true,
                bypass: false,
            },
            HarmonicMode::OddBright => Self {
                sample_rate_hz,
                crossover_freq_hz: 4_200.0,
                slope: CrossoverSlope::FourthOrder24Db,
                drive_db: 7.5,
                even_amount: 0.15,
                odd_amount: 0.9,
                blend_wet: 0.32,
                output_trim_db: -0.5,
                curve: SaturationCurve::SoftTanh,
                dc_block_enabled: true,
                bypass: false,
            },
            HarmonicMode::Balanced => Self {
                sample_rate_hz,
                crossover_freq_hz: 3_200.0,
                slope: CrossoverSlope::SecondOrder12Db,
                drive_db: 6.0,
                even_amount: 0.5,
                odd_amount: 0.5,
                blend_wet: 0.35,
                output_trim_db: 0.0,
                curve: SaturationCurve::SoftAlgebraic,
                dc_block_enabled: true,
                bypass: false,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ExciterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ExciterError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz < MIN_CROSSOVER_HZ
            || self.crossover_freq_hz > max_cutoff
        {
            return Err(ExciterError::InvalidCrossoverFreq);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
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
        if !self.blend_wet.is_finite() || self.blend_wet < 0.0 || self.blend_wet > 1.0 {
            return Err(ExciterError::InvalidBlend);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(ExciterError::InvalidOutputTrim);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ExciterTelemetry {
    pub dry_rms: f32,
    pub high_band_rms: f32,
    pub harmonic_rms: f32,
    pub output_peak: f32,
    pub dc_estimate: f32,
    pub processed_frames: u64,
    pub non_finite_sanitized: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct OnePoleHighPass {
    alpha: f32,
    prev_in: f32,
    prev_out: f32,
}

impl OnePoleHighPass {
    fn from_params(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let rc = 1.0 / (TWO_PI * cutoff_hz);
        let dt = 1.0 / sample_rate_hz;
        let alpha = clamp_f32(rc / (rc + dt), 0.0, 0.999_9);
        Self {
            alpha,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn update_params(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let rc = 1.0 / (TWO_PI * cutoff_hz);
        let dt = 1.0 / sample_rate_hz;
        self.alpha = clamp_f32(rc / (rc + dt), 0.0, 0.999_9);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let output = flush_denormal(self.alpha * (self.prev_out + input - self.prev_in));
        self.prev_in = flush_denormal(input);
        self.prev_out = output;
        output
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct BiquadHighPass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl BiquadHighPass {
    fn from_params(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut filter = Self::default();
        filter.update_params(cutoff_hz, sample_rate_hz);
        filter
    }

    fn update_params(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let omega = TWO_PI * cutoff_hz / sample_rate_hz;
        let cos_w = cos_approx(omega);
        let sin_w = sin_approx(omega);
        let alpha = sin_w * INV_SQRT_2 * 0.5;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let half_plus = (1.0 + cos_w) * 0.5;
        self.b0 = half_plus * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = half_plus * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * output + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * output);
        flush_denormal(output)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct DcBlocker {
    pole: f32,
    prev_in: f32,
    prev_out: f32,
}

impl DcBlocker {
    fn from_sample_rate(sample_rate_hz: f32) -> Self {
        let cutoff = 18.0;
        let pole = clamp_f32(1.0 - (TWO_PI * cutoff / sample_rate_hz), 0.9, 0.999_9);
        Self {
            pole,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f32) {
        let cutoff = 18.0;
        self.pole = clamp_f32(1.0 - (TWO_PI * cutoff / sample_rate_hz), 0.9, 0.999_9);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let output = flush_denormal(input - self.prev_in + self.pole * self.prev_out);
        self.prev_in = flush_denormal(input);
        self.prev_out = output;
        output
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct ExciterChannelState {
    hp_one_pole: OnePoleHighPass,
    hp_stage_a: BiquadHighPass,
    hp_stage_b: BiquadHighPass,
    dc_blocker: DcBlocker,
}

impl ExciterChannelState {
    fn from_config(config: &ExciterConfig) -> Self {
        Self {
            hp_one_pole: OnePoleHighPass::from_params(
                config.crossover_freq_hz,
                config.sample_rate_hz,
            ),
            hp_stage_a: BiquadHighPass::from_params(
                config.crossover_freq_hz,
                config.sample_rate_hz,
            ),
            hp_stage_b: BiquadHighPass::from_params(
                config.crossover_freq_hz,
                config.sample_rate_hz,
            ),
            dc_blocker: DcBlocker::from_sample_rate(config.sample_rate_hz),
        }
    }

    fn update_config(&mut self, config: &ExciterConfig) {
        self.hp_one_pole
            .update_params(config.crossover_freq_hz, config.sample_rate_hz);
        self.hp_stage_a
            .update_params(config.crossover_freq_hz, config.sample_rate_hz);
        self.hp_stage_b
            .update_params(config.crossover_freq_hz, config.sample_rate_hz);
        self.dc_blocker.update_sample_rate(config.sample_rate_hz);
    }

    fn reset(&mut self) {
        self.hp_one_pole.reset();
        self.hp_stage_a.reset();
        self.hp_stage_b.reset();
        self.dc_blocker.reset();
    }

    fn extract_high_band(&mut self, sample: f32, slope: CrossoverSlope) -> f32 {
        match slope {
            CrossoverSlope::FirstOrder6Db => self.hp_one_pole.process(sample),
            CrossoverSlope::SecondOrder12Db => self.hp_stage_a.process(sample),
            CrossoverSlope::FourthOrder24Db => {
                let first = self.hp_stage_a.process(sample);
                self.hp_stage_b.process(first)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicExciterDsp {
    config: ExciterConfig,
    drive_linear: f32,
    trim_linear: f32,
    state: ExciterChannelState,
    telemetry: ExciterTelemetry,
}

impl HarmonicExciterDsp {
    pub fn new(config: ExciterConfig) -> Result<Self, ExciterError> {
        config.validate()?;
        Ok(Self {
            drive_linear: db_to_linear(config.drive_db),
            trim_linear: db_to_linear(config.output_trim_db),
            state: ExciterChannelState::from_config(&config),
            telemetry: ExciterTelemetry::default(),
            config,
        })
    }

    pub fn config(&self) -> ExciterConfig {
        self.config
    }

    pub fn set_config(&mut self, config: ExciterConfig) -> Result<(), ExciterError> {
        config.validate()?;
        self.drive_linear = db_to_linear(config.drive_db);
        self.trim_linear = db_to_linear(config.output_trim_db);
        self.state.update_config(&config);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.telemetry = ExciterTelemetry::default();
    }

    pub fn telemetry(&self) -> ExciterTelemetry {
        self.telemetry
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input, &mut self.telemetry.non_finite_sanitized);
        if self.config.bypass {
            let out = dry;
            self.telemetry.dry_rms = abs_f32(dry);
            self.telemetry.high_band_rms = 0.0;
            self.telemetry.harmonic_rms = 0.0;
            let peak = abs_f32(out);
            if peak > self.telemetry.output_peak {
                self.telemetry.output_peak = peak;
            }
            self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
            return out;
        }

        let high = self.state.extract_high_band(dry, self.config.slope);
        let saturated = apply_harmonic_saturation(
            high,
            self.drive_linear,
            self.config.even_amount,
            self.config.odd_amount,
            self.config.curve,
        );
        let harmonics = if self.config.dc_block_enabled {
            self.state.dc_blocker.process(saturated)
        } else {
            saturated
        };
        let dry_gain = 1.0 - self.config.blend_wet * 0.25;
        let mixed = dry * dry_gain + harmonics * self.config.blend_wet;
        let out = sanitize_sample(
            mixed * self.trim_linear,
            &mut self.telemetry.non_finite_sanitized,
        );

        self.telemetry.dc_estimate =
            flush_denormal(self.telemetry.dc_estimate * 0.999 + out * 0.001);
        let out_peak = abs_f32(out);
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }
        self.telemetry.dry_rms =
            sqrt_f32(self.telemetry.dry_rms * self.telemetry.dry_rms * 0.99 + dry * dry * 0.01);
        self.telemetry.high_band_rms = sqrt_f32(
            self.telemetry.high_band_rms * self.telemetry.high_band_rms * 0.99 + high * high * 0.01,
        );
        self.telemetry.harmonic_rms = sqrt_f32(
            self.telemetry.harmonic_rms * self.telemetry.harmonic_rms * 0.99
                + harmonics * harmonics * 0.01,
        );
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        out
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), ExciterError> {
        if input.len() != output.len() {
            return Err(ExciterError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoHarmonicExciterDsp {
    left: HarmonicExciterDsp,
    right: HarmonicExciterDsp,
}

impl StereoHarmonicExciterDsp {
    pub fn new(config: ExciterConfig) -> Result<Self, ExciterError> {
        let left = HarmonicExciterDsp::new(config)?;
        let right = HarmonicExciterDsp::new(config)?;
        Ok(Self { left, right })
    }

    pub fn config(&self) -> ExciterConfig {
        self.left.config()
    }

    pub fn set_config(&mut self, config: ExciterConfig) -> Result<(), ExciterError> {
        config.validate()?;
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), ExciterError> {
        if in_left.len() != in_right.len()
            || in_left.len() != out_left.len()
            || in_left.len() != out_right.len()
        {
            return Err(ExciterError::BufferLengthMismatch);
        }
        for i in 0..in_left.len() {
            let (l, r) = self.process_frame(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> ExciterTelemetry {
        let l = self.left.telemetry();
        let r = self.right.telemetry();
        ExciterTelemetry {
            dry_rms: (l.dry_rms + r.dry_rms) * 0.5,
            high_band_rms: (l.high_band_rms + r.high_band_rms) * 0.5,
            harmonic_rms: (l.harmonic_rms + r.harmonic_rms) * 0.5,
            output_peak: if l.output_peak > r.output_peak {
                l.output_peak
            } else {
                r.output_peak
            },
            dc_estimate: (l.dc_estimate + r.dc_estimate) * 0.5,
            processed_frames: l.processed_frames,
            non_finite_sanitized: l
                .non_finite_sanitized
                .saturating_add(r.non_finite_sanitized),
        }
    }
}

fn apply_harmonic_saturation(
    input: f32,
    drive_linear: f32,
    even_amount: f32,
    odd_amount: f32,
    curve: SaturationCurve,
) -> f32 {
    let driven = clamp_f32(input * drive_linear, -16.0, 16.0);
    let odd_sig = match curve {
        SaturationCurve::SoftTanh => tanh_pade(driven),
        SaturationCurve::SoftAlgebraic => soft_algebraic(driven),
        SaturationCurve::AsymmetricTube => tanh_pade(driven * 1.15),
    };
    let even_raw = (driven * driven) / (1.0 + abs_f32(driven));
    let even_sig = match curve {
        SaturationCurve::SoftTanh => tanh_pade(even_raw),
        SaturationCurve::SoftAlgebraic => soft_algebraic(even_raw),
        SaturationCurve::AsymmetricTube => tanh_pade(even_raw * 1.35 + 0.1 * odd_sig * odd_sig),
    };
    let norm = even_amount + odd_amount;
    let combined = if norm > 1.0e-6 {
        (even_sig * even_amount + odd_sig * odd_amount) / norm
    } else {
        0.0
    };
    flush_denormal(combined)
}

fn tanh_pade(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn soft_algebraic(x: f32) -> f32 {
    x / (1.0 + abs_f32(x))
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
    } else {
        flush_denormal(clamp_f32(x, -16.0, 16.0))
    }
}

fn clamp_f32(x: f32, min: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0u32;
    while i < 8 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn wrap_phase(mut x: f32) -> f32 {
    while x > PI {
        x -= TWO_PI;
    }
    while x < -PI {
        x += TWO_PI;
    }
    x
}

fn sin_approx(x: f32) -> f32 {
    let mut theta = wrap_phase(x);
    let mut sign = 1.0;
    if theta < 0.0 {
        theta = -theta;
        sign = -1.0;
    }
    if theta > HALF_PI {
        theta = PI - theta;
    }
    let t2 = theta * theta;
    let poly = 1.0 + t2 * (-1.0 / 6.0 + t2 * (1.0 / 120.0 - t2 / 5040.0));
    sign * theta * poly
}

fn cos_approx(x: f32) -> f32 {
    sin_approx(x + HALF_PI)
}

fn exp2_approx(x: f32) -> f32 {
    let clamped = clamp_f32(x, -8.0, 8.0);
    let mut int_part = 0i32;
    let mut frac = clamped;
    while frac >= 1.0 {
        frac -= 1.0;
        int_part += 1;
    }
    while frac < 0.0 {
        frac += 1.0;
        int_part -= 1;
    }
    let u = frac * LN_2;
    let u2 = u * u;
    let pow_frac = 1.0 + u + u2 * 0.5 + u2 * u * (1.0 / 6.0) + u2 * u2 * (1.0 / 24.0);
    let mut scale = 1.0f32;
    if int_part > 0 {
        let mut i = 0i32;
        while i < int_part {
            scale *= 2.0;
            i += 1;
        }
    } else if int_part < 0 {
        let mut i = 0i32;
        while i > int_part {
            scale *= 0.5;
            i -= 1;
        }
    }
    scale * pow_frac
}

fn db_to_linear(db: f32) -> f32 {
    exp2_approx(db * LOG2_10_DIV_20)
}

#[cfg(test)]
mod tests;
