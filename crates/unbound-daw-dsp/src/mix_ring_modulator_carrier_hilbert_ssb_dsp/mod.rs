#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_DRIVE: f64 = 4.0;
const MAX_FEEDBACK: f64 = 0.95;
const MAX_LFO_RATE_HZ: f64 = 40.0;
const DC_BLOCK_HZ: f64 = 15.0;

const HILBERT_A_COEFFS: [f64; 4] = [
    0.692_387_8,
    0.936_065_432_295_9,
    0.988_229_522_686_0,
    0.998_748_845_273_7,
];

const HILBERT_B_COEFFS: [f64; 4] = [
    0.402_192_116_242_6,
    0.856_171_088_242_0,
    0.972_290_954_565_1,
    0.995_288_479_127_8,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingModError {
    InvalidSampleRate,
    InvalidCarrierFreq,
    InvalidMix,
    InvalidDrive,
    InvalidFeedback,
    InvalidLfoRate,
    InvalidLfoDepth,
    InvalidBufferLength,
    NonFiniteSample,
}

impl RingModError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 Hz 之间",
            Self::InvalidCarrierFreq => "载波频率必须为有限值且绝对值不得超过奈奎斯特频率",
            Self::InvalidMix => "干湿比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDrive => "二极管驱动量必须为有限值且位于 0.0 至 4.0 之间",
            Self::InvalidFeedback => "反馈增益必须为有限值且位于 -0.95 至 0.95 之间",
            Self::InvalidLfoRate => "载波调制速率必须为有限值且位于 0.0 至 40.0 Hz 之间",
            Self::InvalidLfoDepth => "载波调制深度必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidBufferLength => "输入与输出缓冲区长度必须一致且非空",
            Self::NonFiniteSample => "检测到非有限音频采样值",
        }
    }
}

impl fmt::Display for RingModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationMode {
    RingMod,
    AmplitudeMod,
    DiodeRingMod,
    SsbUpper,
    SsbLower,
    SsbBipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierWaveform {
    Sine,
    Triangle,
    SquareSoft,
    SawSoft,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingModConfig {
    pub sample_rate_hz: f64,
    pub carrier_freq_hz: f64,
    pub mode: ModulationMode,
    pub waveform: CarrierWaveform,
    pub mix: f64,
    pub drive: f64,
    pub feedback: f64,
    pub lfo_rate_hz: f64,
    pub lfo_depth: f64,
    pub stereo_phase_offset_rad: f64,
    pub dc_block_enabled: bool,
}

impl RingModConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Result<Self, RingModError> {
        let cfg = Self {
            sample_rate_hz,
            carrier_freq_hz: 220.0,
            mode: ModulationMode::RingMod,
            waveform: CarrierWaveform::Sine,
            mix: 1.0,
            drive: 1.0,
            feedback: 0.0,
            lfo_rate_hz: 0.0,
            lfo_depth: 0.0,
            stereo_phase_offset_rad: 0.0,
            dc_block_enabled: true,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), RingModError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RingModError::InvalidSampleRate);
        }
        let nyquist = 0.5 * self.sample_rate_hz;
        if !self.carrier_freq_hz.is_finite() || abs_f64(self.carrier_freq_hz) > nyquist {
            return Err(RingModError::InvalidCarrierFreq);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(RingModError::InvalidMix);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > MAX_DRIVE {
            return Err(RingModError::InvalidDrive);
        }
        if !self.feedback.is_finite() || abs_f64(self.feedback) > MAX_FEEDBACK {
            return Err(RingModError::InvalidFeedback);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < 0.0
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(RingModError::InvalidLfoRate);
        }
        if !self.lfo_depth.is_finite() || self.lfo_depth < 0.0 || self.lfo_depth > 1.0 {
            return Err(RingModError::InvalidLfoDepth);
        }
        if !self.stereo_phase_offset_rad.is_finite() {
            return Err(RingModError::InvalidCarrierFreq);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessorStats {
    pub processed_frames: u64,
    pub input_peak: f32,
    pub output_peak: f32,
    pub last_carrier_hz: f64,
    pub energy_acc: f64,
}

impl ProcessorStats {
    fn new() -> Self {
        Self {
            processed_frames: 0,
            input_peak: 0.0,
            output_peak: 0.0,
            last_carrier_hz: 0.0,
            energy_acc: 0.0,
        }
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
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
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
pub fn wrap_phase(phase: f64) -> f64 {
    let shifted = (phase + PI_F64) / TAU_F64;
    let wrapped = (shifted - floor_f64(shifted)) * TAU_F64 - PI_F64;
    if wrapped <= -PI_F64 {
        wrapped + TAU_F64
    } else {
        wrapped
    }
}

#[inline]
fn sin_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = 1.0 / 1_307_674_368_000.0;
    acc = acc * x2 - 1.0 / 6_227_020_800.0;
    acc = acc * x2 + 1.0 / 39_916_800.0;
    acc = acc * x2 - 1.0 / 362_880.0;
    acc = acc * x2 + 1.0 / 5_040.0;
    acc = acc * x2 - 1.0 / 120.0;
    acc = acc * x2 + 1.0 / 6.0;
    x * (1.0 - x2 * acc)
}

#[inline]
fn cos_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = -1.0 / 87_178_291_200.0;
    acc = acc * x2 + 1.0 / 479_001_600.0;
    acc = acc * x2 - 1.0 / 3_628_800.0;
    acc = acc * x2 + 1.0 / 40_320.0;
    acc = acc * x2 - 1.0 / 720.0;
    acc = acc * x2 + 1.0 / 24.0;
    acc = acc * x2 - 0.5;
    1.0 + x2 * acc
}

#[inline]
pub fn sin_cos_f64(phase: f64) -> (f64, f64) {
    let p = wrap_phase(phase);
    if p > HALF_PI_F64 {
        let r = PI_F64 - p;
        (sin_reduced(r), -cos_reduced(r))
    } else if p < -HALF_PI_F64 {
        let r = -PI_F64 - p;
        (sin_reduced(r), -cos_reduced(r))
    } else {
        (sin_reduced(p), cos_reduced(p))
    }
}

#[inline]
pub fn tanh_soft(x: f64) -> f64 {
    let c = clamp_f64(x, -3.0, 3.0);
    let c2 = c * c;
    c * (27.0 + c2) / (27.0 + 9.0 * c2)
}

#[inline]
fn diode_bridge(x: f64, drive: f64) -> f64 {
    let scaled = x * (0.25 + drive * 0.75);
    let asym = scaled + 0.04 * scaled * scaled;
    tanh_soft(asym)
}

#[inline]
fn eval_waveform(phase: f64, waveform: CarrierWaveform) -> f64 {
    let p = wrap_phase(phase);
    match waveform {
        CarrierWaveform::Sine => sin_cos_f64(p).0,
        CarrierWaveform::Triangle => {
            let norm = p / HALF_PI_F64;
            if norm > 1.0 {
                2.0 - norm
            } else if norm < -1.0 {
                -2.0 - norm
            } else {
                norm
            }
        }
        CarrierWaveform::SquareSoft => tanh_soft(3.2 * sin_cos_f64(p).0),
        CarrierWaveform::SawSoft => {
            let raw = p / PI_F64;
            tanh_soft(1.25 * raw)
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassStage {
    coeff_sq: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl AllpassStage {
    fn new(coeff: f64) -> Self {
        Self {
            coeff_sq: coeff * coeff,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = self.coeff_sq * (input + self.y2) - self.x2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = out;
        out
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct HilbertAllpassPair {
    branch_a: [AllpassStage; 4],
    branch_b: [AllpassStage; 4],
    delay_a: f64,
}

impl Default for HilbertAllpassPair {
    fn default() -> Self {
        Self::new()
    }
}

impl HilbertAllpassPair {
    pub fn new() -> Self {
        Self {
            branch_a: [
                AllpassStage::new(HILBERT_A_COEFFS[0]),
                AllpassStage::new(HILBERT_A_COEFFS[1]),
                AllpassStage::new(HILBERT_A_COEFFS[2]),
                AllpassStage::new(HILBERT_A_COEFFS[3]),
            ],
            branch_b: [
                AllpassStage::new(HILBERT_B_COEFFS[0]),
                AllpassStage::new(HILBERT_B_COEFFS[1]),
                AllpassStage::new(HILBERT_B_COEFFS[2]),
                AllpassStage::new(HILBERT_B_COEFFS[3]),
            ],
            delay_a: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> (f64, f64) {
        let mut a = input;
        for stage in &mut self.branch_a {
            a = stage.process(a);
        }
        let in_phase = self.delay_a;
        self.delay_a = a;

        let mut b = input;
        for stage in &mut self.branch_b {
            b = stage.process(b);
        }
        (in_phase, b)
    }

    pub fn reset(&mut self) {
        for stage in &mut self.branch_a {
            stage.reset();
        }
        for stage in &mut self.branch_b {
            stage.reset();
        }
        self.delay_a = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    pole: f64,
    prev_x: f64,
    prev_y: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let pole = clamp_f64(1.0 - TAU_F64 * DC_BLOCK_HZ / sample_rate_hz, 0.95, 0.9999);
        Self {
            pole,
            prev_x: 0.0,
            prev_y: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.prev_x + self.pole * self.prev_y;
        self.prev_x = x;
        self.prev_y = y;
        y
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct RingModChannel {
    hilbert: HilbertAllpassPair,
    dc_blocker: DcBlocker,
    feedback_sample: f64,
}

impl RingModChannel {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            hilbert: HilbertAllpassPair::new(),
            dc_blocker: DcBlocker::new(sample_rate_hz),
            feedback_sample: 0.0,
        }
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f64) {
        self.dc_blocker.pole =
            clamp_f64(1.0 - TAU_F64 * DC_BLOCK_HZ / sample_rate_hz, 0.95, 0.9999);
    }

    fn reset(&mut self) {
        self.hilbert.reset();
        self.dc_blocker.reset();
        self.feedback_sample = 0.0;
    }

    #[inline]
    fn process_sample(
        &mut self,
        dry: f64,
        carrier_cos: f64,
        carrier_sin: f64,
        cfg: &RingModConfig,
    ) -> f64 {
        let excited = dry + cfg.feedback * self.feedback_sample;
        let wet_raw = match cfg.mode {
            ModulationMode::RingMod => excited * carrier_cos,
            ModulationMode::AmplitudeMod => excited * (0.5 + 0.5 * carrier_cos),
            ModulationMode::DiodeRingMod => {
                let c = diode_bridge(carrier_cos, cfg.drive);
                let s = diode_bridge(excited, cfg.drive);
                let pos = diode_bridge(s + c, cfg.drive);
                let neg = diode_bridge(s - c, cfg.drive);
                0.5 * (pos - neg)
            }
            ModulationMode::SsbUpper => {
                let (i_val, q_val) = self.hilbert.process(excited);
                i_val * carrier_cos + q_val * carrier_sin
            }
            ModulationMode::SsbLower => {
                let (i_val, q_val) = self.hilbert.process(excited);
                i_val * carrier_cos - q_val * carrier_sin
            }
            ModulationMode::SsbBipolar => {
                let (i_val, q_val) = self.hilbert.process(excited);
                if cfg.carrier_freq_hz >= 0.0 {
                    i_val * carrier_cos + q_val * carrier_sin
                } else {
                    i_val * carrier_cos - q_val * carrier_sin
                }
            }
        };

        let wet = if cfg.dc_block_enabled {
            self.dc_blocker.process(wet_raw)
        } else {
            wet_raw
        };

        self.feedback_sample = clamp_f64(wet, -4.0, 4.0);
        dry * (1.0 - cfg.mix) + wet * cfg.mix
    }
}

#[derive(Debug, Clone)]
pub struct RingModHilbertSsbProcessor {
    config: RingModConfig,
    carrier_phase: f64,
    lfo_phase: f64,
    left: RingModChannel,
    right: RingModChannel,
    stats: ProcessorStats,
}

impl RingModHilbertSsbProcessor {
    pub fn new(config: RingModConfig) -> Result<Self, RingModError> {
        config.validate()?;
        Ok(Self {
            left: RingModChannel::new(config.sample_rate_hz),
            right: RingModChannel::new(config.sample_rate_hz),
            carrier_phase: 0.0,
            lfo_phase: 0.0,
            stats: ProcessorStats::new(),
            config,
        })
    }

    pub fn config(&self) -> RingModConfig {
        self.config
    }

    pub fn set_config(&mut self, config: RingModConfig) -> Result<(), RingModError> {
        config.validate()?;
        if abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1e-6 {
            self.left.update_sample_rate(config.sample_rate_hz);
            self.right.update_sample_rate(config.sample_rate_hz);
        }
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.carrier_phase = 0.0;
        self.lfo_phase = 0.0;
        self.left.reset();
        self.right.reset();
        self.stats = ProcessorStats::new();
    }

    pub fn stats(&self) -> ProcessorStats {
        self.stats
    }

    #[inline]
    fn advance_carrier(&mut self) -> (f64, f64, f64, f64) {
        let base_freq = abs_f64(self.config.carrier_freq_hz);
        let instant_freq = if self.config.lfo_rate_hz > 0.0 && self.config.lfo_depth > 0.0 {
            let lfo_val = sin_cos_f64(self.lfo_phase).0;
            self.lfo_phase = wrap_phase(
                self.lfo_phase + TAU_F64 * self.config.lfo_rate_hz / self.config.sample_rate_hz,
            );
            let nyquist = 0.5 * self.config.sample_rate_hz;
            clamp_f64(
                base_freq * (1.0 + 0.5 * self.config.lfo_depth * lfo_val),
                0.0,
                nyquist,
            )
        } else {
            base_freq
        };

        let left_phase = self.carrier_phase;
        let right_phase = wrap_phase(self.carrier_phase + self.config.stereo_phase_offset_rad);
        self.stats.last_carrier_hz = instant_freq;

        let inc = TAU_F64 * instant_freq / self.config.sample_rate_hz;
        self.carrier_phase = wrap_phase(self.carrier_phase + inc);

        let (lc, ls) = if self.config.waveform == CarrierWaveform::Sine {
            let (s, c) = sin_cos_f64(left_phase);
            (c, s)
        } else {
            (
                eval_waveform(left_phase + HALF_PI_F64, self.config.waveform),
                eval_waveform(left_phase, self.config.waveform),
            )
        };

        let (rc, rs) = if self.config.waveform == CarrierWaveform::Sine {
            let (s, c) = sin_cos_f64(right_phase);
            (c, s)
        } else {
            (
                eval_waveform(right_phase + HALF_PI_F64, self.config.waveform),
                eval_waveform(right_phase, self.config.waveform),
            )
        };

        (lc, ls, rc, rs)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> Result<f32, RingModError> {
        if !input.is_finite() {
            return Err(RingModError::NonFiniteSample);
        }
        let (lc, ls, _, _) = self.advance_carrier();
        let out = self.left.process_sample(input as f64, lc, ls, &self.config) as f32;
        if !out.is_finite() {
            return Err(RingModError::NonFiniteSample);
        }
        let in_abs = abs_f32(input);
        let out_abs = abs_f32(out);
        if in_abs > self.stats.input_peak {
            self.stats.input_peak = in_abs;
        }
        if out_abs > self.stats.output_peak {
            self.stats.output_peak = out_abs;
        }
        self.stats.energy_acc += (out as f64) * (out as f64);
        self.stats.processed_frames = self.stats.processed_frames.saturating_add(1);
        Ok(out)
    }

    #[inline]
    pub fn process_stereo_sample(
        &mut self,
        left_in: f32,
        right_in: f32,
    ) -> Result<(f32, f32), RingModError> {
        if !left_in.is_finite() || !right_in.is_finite() {
            return Err(RingModError::NonFiniteSample);
        }
        let (lc, ls, rc, rs) = self.advance_carrier();
        let out_l = self
            .left
            .process_sample(left_in as f64, lc, ls, &self.config) as f32;
        let out_r = self
            .right
            .process_sample(right_in as f64, rc, rs, &self.config) as f32;
        if !out_l.is_finite() || !out_r.is_finite() {
            return Err(RingModError::NonFiniteSample);
        }
        let in_peak = {
            let la = abs_f32(left_in);
            let ra = abs_f32(right_in);
            if la > ra { la } else { ra }
        };
        let out_peak = {
            let la = abs_f32(out_l);
            let ra = abs_f32(out_r);
            if la > ra { la } else { ra }
        };
        if in_peak > self.stats.input_peak {
            self.stats.input_peak = in_peak;
        }
        if out_peak > self.stats.output_peak {
            self.stats.output_peak = out_peak;
        }
        self.stats.energy_acc +=
            0.5 * ((out_l as f64) * (out_l as f64) + (out_r as f64) * (out_r as f64));
        self.stats.processed_frames = self.stats.processed_frames.saturating_add(1);
        Ok((out_l, out_r))
    }

    pub fn process_block(&mut self, input: &[f32], output: &mut [f32]) -> Result<(), RingModError> {
        if input.is_empty() || input.len() != output.len() {
            return Err(RingModError::InvalidBufferLength);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src)?;
        }
        Ok(())
    }

    pub fn process_in_place_mono(&mut self, buffer: &mut [f32]) -> Result<(), RingModError> {
        if buffer.is_empty() {
            return Err(RingModError::InvalidBufferLength);
        }
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample)?;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), RingModError> {
        let len = in_l.len();
        if len == 0 || in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(RingModError::InvalidBufferLength);
        }
        for idx in 0..len {
            let (l, r) = self.process_stereo_sample(in_l[idx], in_r[idx])?;
            out_l[idx] = l;
            out_r[idx] = r;
        }
        Ok(())
    }

    pub fn process_in_place_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), RingModError> {
        if left.is_empty() || left.len() != right.len() {
            return Err(RingModError::InvalidBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (ol, or) = self.process_stereo_sample(*l, *r)?;
            *l = ol;
            *r = or;
        }
        Ok(())
    }
}

pub fn goertzel_power(samples: &[f32], sample_rate_hz: f64, target_freq_hz: f64) -> f64 {
    if samples.is_empty() || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let omega = TAU_F64 * target_freq_hz / sample_rate_hz;
    let coeff = 2.0 * sin_cos_f64(omega).1;
    let mut s1 = 0.0;
    let mut s2 = 0.0;
    for &sample in samples {
        let s0 = (sample as f64) + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let n = samples.len() as f64;
    let power = s1 * s1 + s2 * s2 - coeff * s1 * s2;
    if power < 0.0 { 0.0 } else { power / (n * n) }
}

#[cfg(test)]
mod tests;
