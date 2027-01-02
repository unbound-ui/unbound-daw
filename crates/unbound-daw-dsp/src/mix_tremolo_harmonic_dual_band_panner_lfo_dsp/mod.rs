#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TWO_PI_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const QUARTER_PI_F64: f64 = core::f64::consts::FRAC_PI_4;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const INV_LN_2_F64: f64 = core::f64::consts::LOG2_E;
const LN_10_DIV_20: f64 = core::f64::consts::LN_10 / 20.0;
const BUTTERWORTH_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;
const SQRT_2_F64: f64 = core::f64::consts::SQRT_2;
const DENORMAL_FLOOR: f64 = 1.0e-24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicTremoloError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidLfoRate,
    InvalidDepth,
    InvalidStereoPhase,
    InvalidPanWidth,
    InvalidMix,
    InvalidShapeSkew,
    InvalidSmoothingMs,
    InvalidGainDb,
    InvalidBandBalance,
    InvalidCrossCoupling,
    BufferLengthMismatch,
    OddInterleavedLength,
}

impl HarmonicTremoloError {
    pub fn display_message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFreq => "分频点频率必须为有限正数且低于奈奎斯特频率的 45%",
            Self::InvalidLfoRate => "LFO 速率必须为有限数且在 0.05 Hz 至 40.0 Hz 之间",
            Self::InvalidDepth => "调制深度必须在 0.0 至 1.0 之间",
            Self::InvalidStereoPhase => "立体声相位偏移必须在 0.0 至 360.0 度之间",
            Self::InvalidPanWidth => "声像摆动宽度必须在 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比必须在 0.0 至 1.0 之间",
            Self::InvalidShapeSkew => "波形偏斜度必须在 0.05 至 0.95 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限数且在 0.0 ms 至 500.0 ms 之间",
            Self::InvalidGainDb => "输出增益必须为有限数且在 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidBandBalance => "高低频平衡增益必须为有限数且在 -12.0 dB 至 12.0 dB 之间",
            Self::InvalidCrossCoupling => "谐波交叉耦合度必须在 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for HarmonicTremoloError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_message())
    }
}

impl Error for HarmonicTremoloError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    RampUp,
    RampDown,
    SquareSoft,
    VintageTube,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TremoloMode {
    HarmonicDualBand,
    ClassicAmplitude,
    StereoAutoPanner,
    HybridHarmonicPan,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicTremoloParams {
    pub sample_rate_hz: f64,
    pub crossover_freq_hz: f64,
    pub lfo_rate_hz: f64,
    pub depth: f64,
    pub stereo_phase_deg: f64,
    pub pan_width: f64,
    pub waveform: LfoWaveform,
    pub mode: TremoloMode,
    pub shape_skew: f64,
    pub smoothing_ms: f64,
    pub output_gain_db: f64,
    pub low_band_gain_db: f64,
    pub high_band_gain_db: f64,
    pub mix: f64,
    pub cross_coupling: f64,
}

impl Default for HarmonicTremoloParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            crossover_freq_hz: 800.0,
            lfo_rate_hz: 4.0,
            depth: 0.75,
            stereo_phase_deg: 90.0,
            pan_width: 0.65,
            waveform: LfoWaveform::VintageTube,
            mode: TremoloMode::HybridHarmonicPan,
            shape_skew: 0.5,
            smoothing_ms: 12.0,
            output_gain_db: 0.0,
            low_band_gain_db: 0.0,
            high_band_gain_db: 0.0,
            mix: 1.0,
            cross_coupling: 0.12,
        }
    }
}

impl HarmonicTremoloParams {
    pub fn validate(&self) -> Result<(), HarmonicTremoloError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(HarmonicTremoloError::InvalidSampleRate);
        }
        let max_crossover = self.sample_rate_hz * 0.225;
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz < 40.0
            || self.crossover_freq_hz > max_crossover
        {
            return Err(HarmonicTremoloError::InvalidCrossoverFreq);
        }
        if !self.lfo_rate_hz.is_finite() || self.lfo_rate_hz < 0.05 || self.lfo_rate_hz > 40.0 {
            return Err(HarmonicTremoloError::InvalidLfoRate);
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(HarmonicTremoloError::InvalidDepth);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(HarmonicTremoloError::InvalidStereoPhase);
        }
        if !self.pan_width.is_finite() || self.pan_width < 0.0 || self.pan_width > 1.0 {
            return Err(HarmonicTremoloError::InvalidPanWidth);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(HarmonicTremoloError::InvalidMix);
        }
        if !self.shape_skew.is_finite() || self.shape_skew < 0.05 || self.shape_skew > 0.95 {
            return Err(HarmonicTremoloError::InvalidShapeSkew);
        }
        if !self.smoothing_ms.is_finite() || self.smoothing_ms < 0.0 || self.smoothing_ms > 500.0 {
            return Err(HarmonicTremoloError::InvalidSmoothingMs);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 24.0
        {
            return Err(HarmonicTremoloError::InvalidGainDb);
        }
        if !self.low_band_gain_db.is_finite()
            || self.low_band_gain_db < -12.0
            || self.low_band_gain_db > 12.0
            || !self.high_band_gain_db.is_finite()
            || self.high_band_gain_db < -12.0
            || self.high_band_gain_db > 12.0
        {
            return Err(HarmonicTremoloError::InvalidBandBalance);
        }
        if !self.cross_coupling.is_finite()
            || self.cross_coupling < 0.0
            || self.cross_coupling > 1.0
        {
            return Err(HarmonicTremoloError::InvalidCrossCoupling);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TremoloTelemetry {
    pub lfo_phase_left: f64,
    pub lfo_phase_right: f64,
    pub low_gain_left: f64,
    pub high_gain_left: f64,
    pub low_gain_right: f64,
    pub high_gain_right: f64,
    pub pan_position: f64,
    pub peak_in: f32,
    pub peak_out: f32,
    pub processed_frames: u64,
}

impl Default for TremoloTelemetry {
    fn default() -> Self {
        Self {
            lfo_phase_left: 0.0,
            lfo_phase_right: 0.0,
            low_gain_left: 1.0,
            high_gain_left: 1.0,
            low_gain_right: 1.0,
            high_gain_right: 1.0,
            pan_position: 0.0,
            peak_in: 0.0,
            peak_out: 0.0,
            processed_frames: 0,
        }
    }
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn wrap_phase_unit(p: f64) -> f64 {
    if !p.is_finite() {
        return 0.0;
    }
    let mut r = p - ((p as i64) as f64);
    if r < 0.0 {
        r += 1.0;
    }
    if r >= 1.0 {
        r -= 1.0;
    }
    r
}

#[inline]
fn sin_kernel(x: f64) -> f64 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let x11 = x9 * x2;
    x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0 - x11 / 39_916_800.0
}

#[inline]
fn cos_kernel(x: f64) -> f64 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    let x8 = x6 * x2;
    let x10 = x8 * x2;
    1.0 - x2 / 2.0 + x4 / 24.0 - x6 / 720.0 + x8 / 40_320.0 - x10 / 3_628_800.0
}

#[inline]
fn sin_cos_rad(angle: f64) -> (f64, f64) {
    let mut a = angle;
    let cycles = (a / TWO_PI_F64) as i64;
    a -= (cycles as f64) * TWO_PI_F64;
    if a > PI_F64 {
        a -= TWO_PI_F64;
    } else if a < -PI_F64 {
        a += TWO_PI_F64;
    }
    if a > HALF_PI_F64 {
        let r = PI_F64 - a;
        (sin_kernel(r), -cos_kernel(r))
    } else if a < -HALF_PI_F64 {
        let r = -PI_F64 - a;
        (sin_kernel(r), -cos_kernel(r))
    } else {
        (sin_kernel(a), cos_kernel(a))
    }
}

#[inline]
fn exp_approx(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let k_f = x * INV_LN_2_F64;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i64
    } else {
        (k_f - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r4 * r2;
    let r7 = r6 * r;
    let r8 = r4 * r4;
    let poly = 1.0
        + r
        + r2 / 2.0
        + r3 / 6.0
        + r4 / 24.0
        + r5 / 120.0
        + r6 / 720.0
        + r7 / 5_040.0
        + r8 / 40_320.0;
    let exp_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * LN_10_DIV_20)
}

#[inline]
fn soft_tanh(x: f64) -> f64 {
    let xc = clamp_f64(x, -10.0, 10.0);
    let e2 = exp_approx(2.0 * xc);
    (e2 - 1.0) / (e2 + 1.0)
}

#[inline]
fn skew_phase(phase: f64, skew: f64) -> f64 {
    let p = wrap_phase_unit(phase);
    let s = clamp_f64(skew, 0.05, 0.95);
    if p < s {
        0.5 * (p / s)
    } else {
        0.5 + 0.5 * ((p - s) / (1.0 - s))
    }
}

#[inline]
fn eval_lfo_unipolar(phase: f64, waveform: LfoWaveform, skew: f64) -> f64 {
    let p = skew_phase(phase, skew);
    let v = match waveform {
        LfoWaveform::Sine => {
            let (s, _) = sin_cos_rad(p * TWO_PI_F64);
            0.5 + 0.5 * s
        }
        LfoWaveform::Triangle => {
            if p < 0.5 {
                p * 2.0
            } else {
                2.0 - p * 2.0
            }
        }
        LfoWaveform::RampUp => p,
        LfoWaveform::RampDown => 1.0 - p,
        LfoWaveform::SquareSoft => {
            let (s, _) = sin_cos_rad(p * TWO_PI_F64);
            0.5 + 0.5 * soft_tanh(s * 5.0)
        }
        LfoWaveform::VintageTube => {
            let (s1, _) = sin_cos_rad(p * TWO_PI_F64);
            let (_, c2) = sin_cos_rad(p * TWO_PI_F64 * 2.0);
            let shaped = 0.5 + 0.44 * s1 + 0.06 * (1.0 - c2) * 0.5;
            let softened = shaped * shaped * (3.0 - 2.0 * shaped);
            clamp_f64(0.35 * shaped + 0.65 * softened, 0.0, 1.0)
        }
    };
    clamp_f64(v, 0.0, 1.0)
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        }
    }

    fn configure_time(&mut self, sample_rate_hz: f64, smoothing_ms: f64) {
        if smoothing_ms <= 0.0 {
            self.coeff = 1.0;
        } else {
            let tau_samples = sample_rate_hz * (smoothing_ms * 0.001);
            self.coeff = clamp_f64(1.0 - exp_approx(-1.0 / tau_samples), 0.0, 1.0);
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        let delta = self.target - self.current;
        if delta.abs() < 1.0e-12 {
            self.current = self.target;
        } else {
            self.current += self.coeff * delta;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadDf2T {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadDf2T {
    fn new_identity() -> Self {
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

    fn configure_lowpass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let w0 = TWO_PI_F64 * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_rad(w0);
        let alpha = sin_w0 / (2.0 * q);
        let a0_inv = 1.0 / (1.0 + alpha);
        let b1_raw = 1.0 - cos_w0;
        self.b0 = (0.5 * b1_raw) * a0_inv;
        self.b1 = b1_raw * a0_inv;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w0) * a0_inv;
        self.a2 = (1.0 - alpha) * a0_inv;
    }

    fn configure_highpass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let w0 = TWO_PI_F64 * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_rad(w0);
        let alpha = sin_w0 / (2.0 * q);
        let a0_inv = 1.0 / (1.0 + alpha);
        let b_half = 0.5 * (1.0 + cos_w0);
        self.b0 = b_half * a0_inv;
        self.b1 = -(1.0 + cos_w0) * a0_inv;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w0) * a0_inv;
        self.a2 = (1.0 - alpha) * a0_inv;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Crossover {
    lp1: BiquadDf2T,
    lp2: BiquadDf2T,
    hp1: BiquadDf2T,
    hp2: BiquadDf2T,
}

impl Lr4Crossover {
    fn new() -> Self {
        Self {
            lp1: BiquadDf2T::new_identity(),
            lp2: BiquadDf2T::new_identity(),
            hp1: BiquadDf2T::new_identity(),
            hp2: BiquadDf2T::new_identity(),
        }
    }

    fn configure(&mut self, sample_rate_hz: f64, crossover_freq_hz: f64) {
        self.lp1
            .configure_lowpass(sample_rate_hz, crossover_freq_hz, BUTTERWORTH_Q);
        self.lp2
            .configure_lowpass(sample_rate_hz, crossover_freq_hz, BUTTERWORTH_Q);
        self.hp1
            .configure_highpass(sample_rate_hz, crossover_freq_hz, BUTTERWORTH_Q);
        self.hp2
            .configure_highpass(sample_rate_hz, crossover_freq_hz, BUTTERWORTH_Q);
    }

    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp2.process(self.lp1.process(x));
        let high = self.hp2.process(self.hp1.process(x));
        (low, high)
    }
}

#[inline]
fn constant_power_pan(pan: f64) -> (f64, f64) {
    let p = clamp_f64(pan, -1.0, 1.0);
    let theta = (p + 1.0) * QUARTER_PI_F64;
    let (s, c) = sin_cos_rad(theta);
    (c * SQRT_2_F64, s * SQRT_2_F64)
}

#[derive(Debug, Clone)]
pub struct HarmonicTremoloProcessor {
    params: HarmonicTremoloParams,
    crossover_left: Lr4Crossover,
    crossover_right: Lr4Crossover,
    lfo_phase: f64,
    phase_inc: f64,
    depth_smoother: OnePoleSmoother,
    pan_width_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    output_gain_smoother: OnePoleSmoother,
    low_gain_smoother: OnePoleSmoother,
    high_gain_smoother: OnePoleSmoother,
    cross_coupling_smoother: OnePoleSmoother,
    bypassed: bool,
    telemetry: TremoloTelemetry,
}

impl HarmonicTremoloProcessor {
    pub fn new(params: HarmonicTremoloParams) -> Result<Self, HarmonicTremoloError> {
        params.validate()?;
        let mut proc = Self {
            params,
            crossover_left: Lr4Crossover::new(),
            crossover_right: Lr4Crossover::new(),
            lfo_phase: 0.0,
            phase_inc: params.lfo_rate_hz / params.sample_rate_hz,
            depth_smoother: OnePoleSmoother::new(params.depth),
            pan_width_smoother: OnePoleSmoother::new(params.pan_width),
            mix_smoother: OnePoleSmoother::new(params.mix),
            output_gain_smoother: OnePoleSmoother::new(db_to_linear(params.output_gain_db)),
            low_gain_smoother: OnePoleSmoother::new(db_to_linear(params.low_band_gain_db)),
            high_gain_smoother: OnePoleSmoother::new(db_to_linear(params.high_band_gain_db)),
            cross_coupling_smoother: OnePoleSmoother::new(params.cross_coupling),
            bypassed: false,
            telemetry: TremoloTelemetry::default(),
        };
        proc.crossover_left
            .configure(params.sample_rate_hz, params.crossover_freq_hz);
        proc.crossover_right
            .configure(params.sample_rate_hz, params.crossover_freq_hz);
        proc.reconfigure_smoothers();
        Ok(proc)
    }

    fn reconfigure_smoothers(&mut self) {
        let sr = self.params.sample_rate_hz;
        let ms = self.params.smoothing_ms;
        self.depth_smoother.configure_time(sr, ms);
        self.pan_width_smoother.configure_time(sr, ms);
        self.mix_smoother.configure_time(sr, ms);
        self.output_gain_smoother.configure_time(sr, ms);
        self.low_gain_smoother.configure_time(sr, ms);
        self.high_gain_smoother.configure_time(sr, ms);
        self.cross_coupling_smoother.configure_time(sr, ms);
    }

    pub fn update_params(
        &mut self,
        params: HarmonicTremoloParams,
    ) -> Result<(), HarmonicTremoloError> {
        params.validate()?;
        let need_crossover = (params.sample_rate_hz - self.params.sample_rate_hz).abs() > 1.0e-9
            || (params.crossover_freq_hz - self.params.crossover_freq_hz).abs() > 1.0e-9;
        self.params = params;
        self.phase_inc = params.lfo_rate_hz / params.sample_rate_hz;
        if need_crossover {
            self.crossover_left
                .configure(params.sample_rate_hz, params.crossover_freq_hz);
            self.crossover_right
                .configure(params.sample_rate_hz, params.crossover_freq_hz);
        }
        self.reconfigure_smoothers();
        self.depth_smoother.set_target(params.depth);
        self.pan_width_smoother.set_target(params.pan_width);
        self.mix_smoother.set_target(params.mix);
        self.output_gain_smoother
            .set_target(db_to_linear(params.output_gain_db));
        self.low_gain_smoother
            .set_target(db_to_linear(params.low_band_gain_db));
        self.high_gain_smoother
            .set_target(db_to_linear(params.high_band_gain_db));
        self.cross_coupling_smoother
            .set_target(params.cross_coupling);
        Ok(())
    }

    pub fn params(&self) -> &HarmonicTremoloParams {
        &self.params
    }

    pub fn reset(&mut self) {
        self.crossover_left.reset();
        self.crossover_right.reset();
        self.lfo_phase = 0.0;
        self.depth_smoother.snap(self.params.depth);
        self.pan_width_smoother.snap(self.params.pan_width);
        self.mix_smoother.snap(self.params.mix);
        self.output_gain_smoother
            .snap(db_to_linear(self.params.output_gain_db));
        self.low_gain_smoother
            .snap(db_to_linear(self.params.low_band_gain_db));
        self.high_gain_smoother
            .snap(db_to_linear(self.params.high_band_gain_db));
        self.cross_coupling_smoother
            .snap(self.params.cross_coupling);
        self.telemetry = TremoloTelemetry::default();
    }

    pub fn set_phase_deg(&mut self, deg: f64) {
        self.lfo_phase = wrap_phase_unit(deg / 360.0);
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn telemetry(&self) -> TremoloTelemetry {
        self.telemetry
    }

    #[inline]
    fn compute_band_gains(mode: TremoloMode, u: f64, depth: f64, coupling: f64) -> (f64, f64) {
        match mode {
            TremoloMode::HarmonicDualBand | TremoloMode::HybridHarmonicPan => {
                let inv_u = 1.0 - u;
                let low_mod = u + coupling * (inv_u - 0.5) * 0.5;
                let high_mod = inv_u + coupling * (u - 0.5) * 0.5;
                let g_low = 1.0 - depth * clamp_f64(low_mod, 0.0, 1.0);
                let g_high = 1.0 - depth * clamp_f64(high_mod, 0.0, 1.0);
                (g_low, g_high)
            }
            TremoloMode::ClassicAmplitude => {
                let g = 1.0 - depth * u;
                (g, g)
            }
            TremoloMode::StereoAutoPanner => (1.0, 1.0),
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = if left.is_finite() { left as f64 } else { 0.0 };
        let dry_r = if right.is_finite() { right as f64 } else { 0.0 };

        let in_peak = dry_l.abs().max(dry_r.abs()) as f32;
        if in_peak > self.telemetry.peak_in {
            self.telemetry.peak_in = in_peak;
        }

        if self.bypassed {
            self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
            if in_peak > self.telemetry.peak_out {
                self.telemetry.peak_out = in_peak;
            }
            return (dry_l as f32, dry_r as f32);
        }

        let depth = self.depth_smoother.next();
        let pan_width = self.pan_width_smoother.next();
        let mix = self.mix_smoother.next();
        let out_gain = self.output_gain_smoother.next();
        let low_bal = self.low_gain_smoother.next();
        let high_bal = self.high_gain_smoother.next();
        let coupling = self.cross_coupling_smoother.next();

        let phase_l = self.lfo_phase;
        let phase_r = wrap_phase_unit(self.lfo_phase + self.params.stereo_phase_deg / 360.0);

        let u_l = eval_lfo_unipolar(phase_l, self.params.waveform, self.params.shape_skew);
        let u_r = eval_lfo_unipolar(phase_r, self.params.waveform, self.params.shape_skew);

        let (low_g_l, high_g_l) = Self::compute_band_gains(self.params.mode, u_l, depth, coupling);
        let (low_g_r, high_g_r) = Self::compute_band_gains(self.params.mode, u_r, depth, coupling);

        let (low_l, high_l) = self.crossover_left.split(dry_l);
        let (low_r, high_r) = self.crossover_right.split(dry_r);

        let mod_l = low_l * low_g_l * low_bal + high_l * high_g_l * high_bal;
        let mod_r = low_r * low_g_r * low_bal + high_r * high_g_r * high_bal;

        let (panned_l, panned_r, pan_pos) = match self.params.mode {
            TremoloMode::StereoAutoPanner | TremoloMode::HybridHarmonicPan => {
                let pan = (u_l * 2.0 - 1.0) * pan_width;
                let (pan_l, pan_r) = constant_power_pan(pan);
                let (inv_pan_l, inv_pan_r) = constant_power_pan(-pan);
                let mid_l = mod_l * pan_l * 0.5 + mod_r * inv_pan_l * 0.5;
                let mid_r = mod_r * pan_r * 0.5 + mod_l * inv_pan_r * 0.5;
                (
                    mid_l * 2.0 * 0.5 + mod_l * (1.0 - pan_width) * 0.5,
                    mid_r * 2.0 * 0.5 + mod_r * (1.0 - pan_width) * 0.5,
                    pan,
                )
            }
            TremoloMode::HarmonicDualBand | TremoloMode::ClassicAmplitude => (mod_l, mod_r, 0.0),
        };

        let wet_l = panned_l * out_gain;
        let wet_r = panned_r * out_gain;

        let final_l = (dry_l * (1.0 - mix) + wet_l * mix) as f32;
        let final_r = (dry_r * (1.0 - mix) + wet_r * mix) as f32;

        let out_peak = final_l.abs().max(final_r.abs());
        if out_peak > self.telemetry.peak_out {
            self.telemetry.peak_out = out_peak;
        }

        self.telemetry.lfo_phase_left = phase_l;
        self.telemetry.lfo_phase_right = phase_r;
        self.telemetry.low_gain_left = low_g_l;
        self.telemetry.high_gain_left = high_g_l;
        self.telemetry.low_gain_right = low_g_r;
        self.telemetry.high_gain_right = high_g_r;
        self.telemetry.pan_position = pan_pos;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        self.lfo_phase = wrap_phase_unit(self.lfo_phase + self.phase_inc);

        (final_l, final_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HarmonicTremoloError> {
        if left.len() != right.len() {
            return Err(HarmonicTremoloError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), HarmonicTremoloError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(HarmonicTremoloError::OddInterleavedLength);
        }
        let frames = buffer.len() / 2;
        for idx in 0..frames {
            let l_idx = idx * 2;
            let r_idx = l_idx + 1;
            let (out_l, out_r) = self.process_frame(buffer[l_idx], buffer[r_idx]);
            buffer[l_idx] = out_l;
            buffer[r_idx] = out_r;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
