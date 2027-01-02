#![cfg_attr(not(test), no_std)]

use core::fmt;

const TAU: f64 = 6.28318530717958647692;
const LN2: f64 = 0.69314718055994530942;
const INV_LN2: f64 = 1.44269504088896340736;
const LN10_OVER_20: f64 = 0.11512925464970228420;
const INV_SQRT2: f64 = 0.70710678118654752440;
const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_SAMPLE_RATE: f64 = 8000.0;
const MAX_SAMPLE_RATE: f64 = 384000.0;
const MAX_LFO_RATE_HZ: f64 = 25.0;
const MAX_DEPTH_MS: f64 = 25.0;
const MAX_BASE_DELAY_MS: f64 = 60.0;
const MAX_FEEDBACK: f64 = 0.92;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VibratoError {
    InvalidSampleRate,
    InvalidLfoRate,
    InvalidPhaseOffset,
    InvalidBaseDelay,
    InvalidDepth,
    InvalidFeedback,
    InvalidMix,
    InvalidStereoWidth,
    InvalidFilterCutoff,
    InvalidEnvelopeParam,
    InvalidDriftParam,
    InvalidBbdDrive,
    InvalidOutputGain,
    InvalidBufferLength,
    NonFiniteInput,
}

impl fmt::Display for VibratoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须在 8000 到 384000 Hz 的有限范围内",
            Self::InvalidLfoRate => "低频振荡器频率必须在 0.01 到 25.0 Hz 的有限范围内",
            Self::InvalidPhaseOffset => "立体声相位偏移必须是有限数值",
            Self::InvalidBaseDelay => "基础延迟时间必须在 0.5 到 60.0 毫秒的有限范围内",
            Self::InvalidDepth => "调制深度必须在 0.0 到 25.0 毫秒的有限范围内",
            Self::InvalidFeedback => "反馈系数必须在 -0.92 到 0.92 的有限范围内",
            Self::InvalidMix => "干湿混合比必须在 0.0 到 1.0 的有限范围内",
            Self::InvalidStereoWidth => "立体声宽度必须在 0.0 到 2.0 的有限范围内",
            Self::InvalidFilterCutoff => "抗混叠滤波器截止频率必须在有效范围内且低于奈奎斯特频率",
            Self::InvalidEnvelopeParam => "颤音包络渐入参数无效或超出合理范围",
            Self::InvalidDriftParam => "模拟温漂游走参数无效或超出合理范围",
            Self::InvalidBbdDrive => "模拟斗链驱动增益必须在 0.0 到 12.0 dB 的有限范围内",
            Self::InvalidOutputGain => "输出增益必须在 -24.0 到 24.0 dB 的有限范围内",
            Self::InvalidBufferLength => "输入输出缓冲长度不一致或超过单块处理限制",
            Self::NonFiniteInput => "检测到非有限输入采样值",
        };
        f.write_str(msg)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModulationMode {
    Vibrato,
    Chorus,
    EnsembleQuad,
    PitchDrift,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    VintageRoundedTri,
    Cosine,
    SoftSaw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvelopeCurve {
    Linear,
    SmoothStep,
    Exponential,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetKind {
    ClassicVibrato,
    WarmTapeChorus,
    VintageBbdEnsemble,
    VocalDrift,
    DeepRotaryLush,
    SubtleStereoWiden,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeParams {
    pub enabled: bool,
    pub threshold_db: f64,
    pub delay_ms: f64,
    pub fade_in_ms: f64,
    pub release_ms: f64,
    pub curve: EnvelopeCurve,
}

impl EnvelopeParams {
    pub fn default_instant() -> Self {
        Self {
            enabled: false,
            threshold_db: -42.0,
            delay_ms: 80.0,
            fade_in_ms: 250.0,
            release_ms: 180.0,
            curve: EnvelopeCurve::SmoothStep,
        }
    }

    pub fn validate(&self) -> Result<(), VibratoError> {
        if !self.threshold_db.is_finite()
            || self.threshold_db < -96.0
            || self.threshold_db > 0.0
            || !self.delay_ms.is_finite()
            || self.delay_ms < 0.0
            || self.delay_ms > 2000.0
            || !self.fade_in_ms.is_finite()
            || self.fade_in_ms < 1.0
            || self.fade_in_ms > 5000.0
            || !self.release_ms.is_finite()
            || self.release_ms < 5.0
            || self.release_ms > 5000.0
        {
            return Err(VibratoError::InvalidEnvelopeParam);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DriftParams {
    pub enabled: bool,
    pub amount_ms: f64,
    pub wander_rate_hz: f64,
    pub thermal_bias_ms: f64,
    pub seed: u64,
}

impl DriftParams {
    pub fn default_analog() -> Self {
        Self {
            enabled: true,
            amount_ms: 0.35,
            wander_rate_hz: 0.18,
            thermal_bias_ms: 0.12,
            seed: 0x5649_4252_4154_4f31,
        }
    }

    pub fn validate(&self) -> Result<(), VibratoError> {
        if !self.amount_ms.is_finite()
            || self.amount_ms < 0.0
            || self.amount_ms > 5.0
            || !self.wander_rate_hz.is_finite()
            || self.wander_rate_hz < 0.01
            || self.wander_rate_hz > 5.0
            || !self.thermal_bias_ms.is_finite()
            || self.thermal_bias_ms < 0.0
            || self.thermal_bias_ms > 2.0
        {
            return Err(VibratoError::InvalidDriftParam);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VibratoParams {
    pub sample_rate: f64,
    pub mode: ModulationMode,
    pub waveform: LfoWaveform,
    pub lfo_rate_hz: f64,
    pub stereo_phase_deg: f64,
    pub base_delay_ms: f64,
    pub depth_ms: f64,
    pub feedback: f64,
    pub mix: f64,
    pub stereo_width: f64,
    pub pre_lpf_hz: f64,
    pub post_lpf_hz: f64,
    pub bbd_drive_db: f64,
    pub output_gain_db: f64,
    pub dc_block_enabled: bool,
    pub envelope: EnvelopeParams,
    pub drift: DriftParams,
}

impl VibratoParams {
    pub fn from_preset(preset: PresetKind, sample_rate: f64) -> Result<Self, VibratoError> {
        let params = match preset {
            PresetKind::ClassicVibrato => Self {
                sample_rate,
                mode: ModulationMode::Vibrato,
                waveform: LfoWaveform::Sine,
                lfo_rate_hz: 5.2,
                stereo_phase_deg: 90.0,
                base_delay_ms: 6.0,
                depth_ms: 2.2,
                feedback: 0.0,
                mix: 1.0,
                stereo_width: 1.0,
                pre_lpf_hz: 8500.0,
                post_lpf_hz: 7200.0,
                bbd_drive_db: 1.5,
                output_gain_db: 0.0,
                dc_block_enabled: true,
                envelope: EnvelopeParams {
                    enabled: true,
                    threshold_db: -40.0,
                    delay_ms: 60.0,
                    fade_in_ms: 220.0,
                    release_ms: 160.0,
                    curve: EnvelopeCurve::SmoothStep,
                },
                drift: DriftParams::default_analog(),
            },
            PresetKind::WarmTapeChorus => Self {
                sample_rate,
                mode: ModulationMode::Chorus,
                waveform: LfoWaveform::VintageRoundedTri,
                lfo_rate_hz: 0.65,
                stereo_phase_deg: 90.0,
                base_delay_ms: 14.0,
                depth_ms: 3.4,
                feedback: 0.18,
                mix: 0.45,
                stereo_width: 1.15,
                pre_lpf_hz: 9000.0,
                post_lpf_hz: 6800.0,
                bbd_drive_db: 2.5,
                output_gain_db: 0.0,
                dc_block_enabled: true,
                envelope: EnvelopeParams::default_instant(),
                drift: DriftParams {
                    enabled: true,
                    amount_ms: 0.55,
                    wander_rate_hz: 0.12,
                    thermal_bias_ms: 0.25,
                    seed: 0x5441_5045_4348_4f52,
                },
            },
            PresetKind::VintageBbdEnsemble => Self {
                sample_rate,
                mode: ModulationMode::EnsembleQuad,
                waveform: LfoWaveform::Sine,
                lfo_rate_hz: 0.9,
                stereo_phase_deg: 90.0,
                base_delay_ms: 12.0,
                depth_ms: 4.0,
                feedback: 0.22,
                mix: 0.55,
                stereo_width: 1.35,
                pre_lpf_hz: 7000.0,
                post_lpf_hz: 5200.0,
                bbd_drive_db: 3.8,
                output_gain_db: 0.0,
                dc_block_enabled: true,
                envelope: EnvelopeParams::default_instant(),
                drift: DriftParams {
                    enabled: true,
                    amount_ms: 0.45,
                    wander_rate_hz: 0.22,
                    thermal_bias_ms: 0.18,
                    seed: 0x4242_4445_4e53_454d,
                },
            },
            PresetKind::VocalDrift => Self {
                sample_rate,
                mode: ModulationMode::PitchDrift,
                waveform: LfoWaveform::Sine,
                lfo_rate_hz: 4.4,
                stereo_phase_deg: 90.0,
                base_delay_ms: 8.5,
                depth_ms: 1.1,
                feedback: 0.0,
                mix: 0.72,
                stereo_width: 0.85,
                pre_lpf_hz: 11000.0,
                post_lpf_hz: 9500.0,
                bbd_drive_db: 0.8,
                output_gain_db: 0.0,
                dc_block_enabled: true,
                envelope: EnvelopeParams {
                    enabled: true,
                    threshold_db: -38.0,
                    delay_ms: 120.0,
                    fade_in_ms: 300.0,
                    release_ms: 220.0,
                    curve: EnvelopeCurve::Exponential,
                },
                drift: DriftParams {
                    enabled: true,
                    amount_ms: 0.28,
                    wander_rate_hz: 0.25,
                    thermal_bias_ms: 0.08,
                    seed: 0x564f_4341_4c44_5249,
                },
            },
            PresetKind::DeepRotaryLush => Self {
                sample_rate,
                mode: ModulationMode::EnsembleQuad,
                waveform: LfoWaveform::Triangle,
                lfo_rate_hz: 2.1,
                stereo_phase_deg: 90.0,
                base_delay_ms: 10.5,
                depth_ms: 5.5,
                feedback: 0.35,
                mix: 0.65,
                stereo_width: 1.5,
                pre_lpf_hz: 7800.0,
                post_lpf_hz: 6000.0,
                bbd_drive_db: 3.0,
                output_gain_db: -0.5,
                dc_block_enabled: true,
                envelope: EnvelopeParams::default_instant(),
                drift: DriftParams::default_analog(),
            },
            PresetKind::SubtleStereoWiden => Self {
                sample_rate,
                mode: ModulationMode::Chorus,
                waveform: LfoWaveform::Sine,
                lfo_rate_hz: 0.35,
                stereo_phase_deg: 90.0,
                base_delay_ms: 9.0,
                depth_ms: 1.4,
                feedback: 0.05,
                mix: 0.35,
                stereo_width: 1.4,
                pre_lpf_hz: 12000.0,
                post_lpf_hz: 11000.0,
                bbd_drive_db: 0.0,
                output_gain_db: 0.0,
                dc_block_enabled: true,
                envelope: EnvelopeParams::default_instant(),
                drift: DriftParams {
                    enabled: true,
                    amount_ms: 0.15,
                    wander_rate_hz: 0.09,
                    thermal_bias_ms: 0.05,
                    seed: 0x5749_4445_4e30_3031,
                },
            },
        };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), VibratoError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(VibratoError::InvalidSampleRate);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < 0.01
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(VibratoError::InvalidLfoRate);
        }
        if !self.stereo_phase_deg.is_finite() {
            return Err(VibratoError::InvalidPhaseOffset);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < 0.5
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(VibratoError::InvalidBaseDelay);
        }
        if !self.depth_ms.is_finite() || self.depth_ms < 0.0 || self.depth_ms > MAX_DEPTH_MS {
            return Err(VibratoError::InvalidDepth);
        }
        let max_delay_samples = (self.base_delay_ms
            + self.depth_ms
            + self.drift.amount_ms
            + self.drift.thermal_bias_ms)
            * 0.001
            * self.sample_rate;
        if !max_delay_samples.is_finite() || max_delay_samples > (MAX_DELAY_SAMPLES - 8) as f64 {
            return Err(VibratoError::InvalidBaseDelay);
        }
        if !self.feedback.is_finite() || abs_f64(self.feedback) > MAX_FEEDBACK {
            return Err(VibratoError::InvalidFeedback);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(VibratoError::InvalidMix);
        }
        if !self.stereo_width.is_finite() || self.stereo_width < 0.0 || self.stereo_width > 2.0 {
            return Err(VibratoError::InvalidStereoWidth);
        }
        let nyquist = self.sample_rate * 0.5;
        if !self.pre_lpf_hz.is_finite()
            || self.pre_lpf_hz < 200.0
            || self.pre_lpf_hz >= nyquist * 0.96
            || !self.post_lpf_hz.is_finite()
            || self.post_lpf_hz < 200.0
            || self.post_lpf_hz >= nyquist * 0.96
        {
            return Err(VibratoError::InvalidFilterCutoff);
        }
        if !self.bbd_drive_db.is_finite() || self.bbd_drive_db < 0.0 || self.bbd_drive_db > 12.0 {
            return Err(VibratoError::InvalidBbdDrive);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 24.0
        {
            return Err(VibratoError::InvalidOutputGain);
        }
        self.envelope.validate()?;
        self.drift.validate()?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TelemetrySnapshot {
    pub processed_frames: u64,
    pub envelope_amount: f64,
    pub lfo_quad: [f64; 4],
    pub drift_left_ms: f64,
    pub drift_right_ms: f64,
    pub effective_delay_left_ms: f64,
    pub effective_delay_right_ms: f64,
    pub peak_output: f64,
}

#[derive(Clone, Copy, Debug)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass_butterworth(sample_rate: f64, cutoff_hz: f64) -> Self {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_fc = clamp_f64(cutoff_hz, 50.0, safe_sr * 0.48);
        let omega = TAU * safe_fc / safe_sr;
        let sin_w = sin_rad(omega);
        let cos_w = cos_rad(omega);
        let alpha = sin_w / (2.0 * INV_SQRT2);
        let b0 = (1.0 - cos_w) * 0.5;
        let b1 = 1.0 - cos_w;
        let b2 = (1.0 - cos_w) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        let inv_a0 = if abs_f64(a0) > 1e-18 { 1.0 / a0 } else { 1.0 };
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, coeffs: &BiquadCoeffs, x: f64) -> f64 {
        let y = coeffs.b0 * x + self.z1;
        self.z1 = coeffs.b1 * x - coeffs.a1 * y + self.z2;
        self.z2 = coeffs.b2 * x - coeffs.a2 * y;
        if y.is_finite() {
            y
        } else {
            self.reset();
            0.0
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct AntiAliasFilter {
    coeffs: BiquadCoeffs,
    stage1: BiquadState,
    stage2: BiquadState,
}

impl AntiAliasFilter {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        Self {
            coeffs: BiquadCoeffs::lowpass_butterworth(sample_rate, cutoff_hz),
            stage1: BiquadState::new(),
            stage2: BiquadState::new(),
        }
    }

    fn configure(&mut self, sample_rate: f64, cutoff_hz: f64) {
        self.coeffs = BiquadCoeffs::lowpass_butterworth(sample_rate, cutoff_hz);
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process(&mut self, x: f64) -> f64 {
        let mid = self.stage1.process(&self.coeffs, x);
        self.stage2.process(&self.coeffs, mid)
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    coeff: f64,
    prev_x: f64,
    prev_y: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64) -> Self {
        let coeff = clamp_f64(exp_f64(-TAU * 18.0 / sample_rate), 0.9, 0.9999);
        Self {
            coeff,
            prev_x: 0.0,
            prev_y: 0.0,
        }
    }

    fn configure(&mut self, sample_rate: f64) {
        self.coeff = clamp_f64(exp_f64(-TAU * 18.0 / sample_rate), 0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.prev_x + self.coeff * self.prev_y;
        self.prev_x = x;
        self.prev_y = if y.is_finite() { y } else { 0.0 };
        self.prev_y
    }
}

#[derive(Clone, Debug)]
pub struct HermiteDelayLine {
    buffer: [f64; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl Default for HermiteDelayLine {
    fn default() -> Self {
        Self::new()
    }
}

impl HermiteDelayLine {
    pub fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
    }

    pub fn write(&mut self, sample: f64) {
        let safe = if sample.is_finite() { sample } else { 0.0 };
        self.buffer[self.write_pos] = safe;
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    pub fn read_hermite(&self, delay_samples: f64) -> f64 {
        let max_d = (MAX_DELAY_SAMPLES - 4) as f64;
        let d = clamp_f64(delay_samples, 1.0, max_d);
        let int_part = floor_f64(d) as usize;
        let frac = d - int_part as f64;
        let newest = (self.write_pos + MAX_DELAY_SAMPLES - 1) & DELAY_MASK;
        let idx0 = (newest + MAX_DELAY_SAMPLES - int_part) & DELAY_MASK;
        let idx_m1 = (idx0 + 1) & DELAY_MASK;
        let idx_p1 = (idx0 + MAX_DELAY_SAMPLES - 1) & DELAY_MASK;
        let idx_p2 = (idx0 + MAX_DELAY_SAMPLES - 2) & DELAY_MASK;
        let y_m1 = self.buffer[idx_m1];
        let y0 = self.buffer[idx0];
        let y1 = self.buffer[idx_p1];
        let y2 = self.buffer[idx_p2];
        hermite_4pt(y_m1, y0, y1, y2, frac)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PolyphaseLfo {
    phase: f64,
    inc: f64,
    stereo_offset_turns: f64,
    waveform: LfoWaveform,
}

impl PolyphaseLfo {
    pub fn new(
        sample_rate: f64,
        rate_hz: f64,
        stereo_phase_deg: f64,
        waveform: LfoWaveform,
    ) -> Self {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_rate = clamp_f64(rate_hz, 0.01, MAX_LFO_RATE_HZ);
        Self {
            phase: 0.0,
            inc: safe_rate / safe_sr,
            stereo_offset_turns: wrap_unit(stereo_phase_deg / 360.0),
            waveform,
        }
    }

    pub fn configure(
        &mut self,
        sample_rate: f64,
        rate_hz: f64,
        stereo_phase_deg: f64,
        waveform: LfoWaveform,
    ) {
        let safe_sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        let safe_rate = clamp_f64(rate_hz, 0.01, MAX_LFO_RATE_HZ);
        self.inc = safe_rate / safe_sr;
        self.stereo_offset_turns = wrap_unit(stereo_phase_deg / 360.0);
        self.waveform = waveform;
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    pub fn next_quadrature(&mut self) -> [f64; 4] {
        let p0 = self.phase;
        let p1 = wrap_unit(p0 + self.stereo_offset_turns);
        let p2 = wrap_unit(p0 + 0.5);
        let p3 = wrap_unit(p1 + 0.5);
        self.phase = wrap_unit(self.phase + self.inc);
        [
            eval_lfo(self.waveform, p0),
            eval_lfo(self.waveform, p1),
            eval_lfo(self.waveform, p2),
            eval_lfo(self.waveform, p3),
        ]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VibratoEnvelope {
    rms_state: f64,
    rms_alpha: f64,
    gate_active: bool,
    hold_samples: u64,
    delay_samples_target: u64,
    ramp: f64,
    attack_inc: f64,
    release_dec: f64,
    threshold_lin: f64,
    curve: EnvelopeCurve,
    enabled: bool,
}

impl VibratoEnvelope {
    pub fn new(sample_rate: f64, params: EnvelopeParams) -> Self {
        let mut env = Self {
            rms_state: 0.0,
            rms_alpha: 0.0,
            gate_active: false,
            hold_samples: 0,
            delay_samples_target: 0,
            ramp: 0.0,
            attack_inc: 0.0,
            release_dec: 0.0,
            threshold_lin: 0.0,
            curve: params.curve,
            enabled: params.enabled,
        };
        env.configure(sample_rate, params);
        env
    }

    pub fn configure(&mut self, sample_rate: f64, params: EnvelopeParams) {
        let sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        self.enabled = params.enabled;
        self.curve = params.curve;
        self.rms_alpha = clamp_f64(1.0 - exp_f64(-1.0 / (sr * 0.015)), 0.0001, 0.25);
        self.threshold_lin = db_to_lin(params.threshold_db);
        self.delay_samples_target = (params.delay_ms * 0.001 * sr) as u64;
        let fade_samples = clamp_f64(params.fade_in_ms * 0.001 * sr, 1.0, 1.0e9);
        let rel_samples = clamp_f64(params.release_ms * 0.001 * sr, 1.0, 1.0e9);
        self.attack_inc = 1.0 / fade_samples;
        self.release_dec = 1.0 / rel_samples;
    }

    pub fn reset(&mut self) {
        self.rms_state = 0.0;
        self.gate_active = false;
        self.hold_samples = 0;
        self.ramp = 0.0;
    }

    pub fn process(&mut self, left: f64, right: f64) -> f64 {
        if !self.enabled {
            return 1.0;
        }
        let energy = 0.5 * (left * left + right * right);
        self.rms_state += self.rms_alpha * (energy - self.rms_state);
        let level = sqrt_f64(if self.rms_state > 0.0 {
            self.rms_state
        } else {
            0.0
        });
        let hyst_off = self.threshold_lin * 0.707;
        if self.gate_active {
            if level < hyst_off {
                self.gate_active = false;
            }
        } else if level >= self.threshold_lin {
            self.gate_active = true;
            self.hold_samples = 0;
        }
        if self.gate_active {
            if self.hold_samples < self.delay_samples_target {
                self.hold_samples += 1;
            } else {
                self.ramp = clamp_f64(self.ramp + self.attack_inc, 0.0, 1.0);
            }
        } else {
            self.hold_samples = 0;
            self.ramp = clamp_f64(self.ramp - self.release_dec, 0.0, 1.0);
        }
        shape_envelope(self.ramp, self.curve)
    }

    pub fn current_value(&self) -> f64 {
        if !self.enabled {
            1.0
        } else {
            shape_envelope(self.ramp, self.curve)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ThermalDriftGenerator {
    rng_state: u64,
    seed: u64,
    walk_l: f64,
    walk_r: f64,
    smooth_l: f64,
    smooth_r: f64,
    thermal_phase: f64,
    thermal_inc: f64,
    smooth_alpha: f64,
    step_scale: f64,
    amount_ms: f64,
    thermal_bias_ms: f64,
    enabled: bool,
}

impl ThermalDriftGenerator {
    pub fn new(sample_rate: f64, params: DriftParams) -> Self {
        let mut drift_gen = Self {
            rng_state: 0,
            seed: params.seed,
            walk_l: 0.0,
            walk_r: 0.0,
            smooth_l: 0.0,
            smooth_r: 0.0,
            thermal_phase: 0.0,
            thermal_inc: 0.0,
            smooth_alpha: 0.0,
            step_scale: 0.0,
            amount_ms: params.amount_ms,
            thermal_bias_ms: params.thermal_bias_ms,
            enabled: params.enabled,
        };
        drift_gen.configure(sample_rate, params);
        drift_gen.reset();
        drift_gen
    }

    pub fn configure(&mut self, sample_rate: f64, params: DriftParams) {
        let sr = clamp_f64(sample_rate, MIN_SAMPLE_RATE, MAX_SAMPLE_RATE);
        self.enabled = params.enabled;
        self.amount_ms = params.amount_ms;
        self.thermal_bias_ms = params.thermal_bias_ms;
        self.seed = if params.seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            params.seed
        };
        self.thermal_inc = clamp_f64(params.wander_rate_hz * 0.25, 0.0025, 1.25) / sr;
        self.smooth_alpha = clamp_f64(1.0 - exp_f64(-TAU * params.wander_rate_hz / sr), 1e-6, 0.05);
        self.step_scale = sqrt_f64(self.smooth_alpha * 2.0) * 0.85;
    }

    pub fn reset(&mut self) {
        self.rng_state = if self.seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            self.seed
        };
        self.walk_l = 0.0;
        self.walk_r = 0.0;
        self.smooth_l = 0.0;
        self.smooth_r = 0.0;
        self.thermal_phase = 0.0;
    }

    pub fn next_pair_ms(&mut self) -> (f64, f64) {
        if !self.enabled {
            return (0.0, 0.0);
        }
        let n_l = self.next_bipolar();
        let n_r = self.next_bipolar();
        let restore = 0.9995;
        self.walk_l = clamp_f64(self.walk_l * restore + n_l * self.step_scale, -1.0, 1.0);
        self.walk_r = clamp_f64(self.walk_r * restore + n_r * self.step_scale, -1.0, 1.0);
        self.smooth_l += self.smooth_alpha * (self.walk_l - self.smooth_l);
        self.smooth_r += self.smooth_alpha * (self.walk_r - self.smooth_r);
        let bias_l = sin_turns(self.thermal_phase) * self.thermal_bias_ms;
        let bias_r = cos_turns(self.thermal_phase * 0.73 + 0.17) * self.thermal_bias_ms;
        self.thermal_phase = wrap_unit(self.thermal_phase + self.thermal_inc);
        let out_l = clamp_f64(
            self.smooth_l * self.amount_ms + bias_l,
            -(self.amount_ms + self.thermal_bias_ms),
            self.amount_ms + self.thermal_bias_ms,
        );
        let out_r = clamp_f64(
            self.smooth_r * self.amount_ms + bias_r,
            -(self.amount_ms + self.thermal_bias_ms),
            self.amount_ms + self.thermal_bias_ms,
        );
        (out_l, out_r)
    }

    fn next_bipolar(&mut self) -> f64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        let unit = ((x >> 11) as f64) * (1.0 / ((1u64 << 53) as f64));
        unit * 2.0 - 1.0
    }
}

#[derive(Clone, Debug)]
pub struct BucketVibratoChorus {
    params: VibratoParams,
    delay_l: HermiteDelayLine,
    delay_r: HermiteDelayLine,
    lfo: PolyphaseLfo,
    envelope: VibratoEnvelope,
    drift: ThermalDriftGenerator,
    pre_lpf_l: AntiAliasFilter,
    pre_lpf_r: AntiAliasFilter,
    post_lpf_l: AntiAliasFilter,
    post_lpf_r: AntiAliasFilter,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    fb_l: f64,
    fb_r: f64,
    drive_lin: f64,
    output_gain_lin: f64,
    last_telemetry: TelemetrySnapshot,
}

impl BucketVibratoChorus {
    pub fn new(params: VibratoParams) -> Result<Self, VibratoError> {
        params.validate()?;
        let sr = params.sample_rate;
        Ok(Self {
            params,
            delay_l: HermiteDelayLine::new(),
            delay_r: HermiteDelayLine::new(),
            lfo: PolyphaseLfo::new(
                sr,
                params.lfo_rate_hz,
                params.stereo_phase_deg,
                params.waveform,
            ),
            envelope: VibratoEnvelope::new(sr, params.envelope),
            drift: ThermalDriftGenerator::new(sr, params.drift),
            pre_lpf_l: AntiAliasFilter::new(sr, params.pre_lpf_hz),
            pre_lpf_r: AntiAliasFilter::new(sr, params.pre_lpf_hz),
            post_lpf_l: AntiAliasFilter::new(sr, params.post_lpf_hz),
            post_lpf_r: AntiAliasFilter::new(sr, params.post_lpf_hz),
            dc_l: DcBlocker::new(sr),
            dc_r: DcBlocker::new(sr),
            fb_l: 0.0,
            fb_r: 0.0,
            drive_lin: db_to_lin(params.bbd_drive_db),
            output_gain_lin: db_to_lin(params.output_gain_db),
            last_telemetry: TelemetrySnapshot {
                processed_frames: 0,
                envelope_amount: if params.envelope.enabled { 0.0 } else { 1.0 },
                lfo_quad: [0.0; 4],
                drift_left_ms: 0.0,
                drift_right_ms: 0.0,
                effective_delay_left_ms: params.base_delay_ms,
                effective_delay_right_ms: params.base_delay_ms,
                peak_output: 0.0,
            },
        })
    }

    pub fn from_preset(preset: PresetKind, sample_rate: f64) -> Result<Self, VibratoError> {
        let params = VibratoParams::from_preset(preset, sample_rate)?;
        Self::new(params)
    }

    pub fn params(&self) -> &VibratoParams {
        &self.params
    }

    pub fn set_params(&mut self, params: VibratoParams) -> Result<(), VibratoError> {
        params.validate()?;
        let sr = params.sample_rate;
        self.params = params;
        self.lfo.configure(
            sr,
            params.lfo_rate_hz,
            params.stereo_phase_deg,
            params.waveform,
        );
        self.envelope.configure(sr, params.envelope);
        self.drift.configure(sr, params.drift);
        self.pre_lpf_l.configure(sr, params.pre_lpf_hz);
        self.pre_lpf_r.configure(sr, params.pre_lpf_hz);
        self.post_lpf_l.configure(sr, params.post_lpf_hz);
        self.post_lpf_r.configure(sr, params.post_lpf_hz);
        self.dc_l.configure(sr);
        self.dc_r.configure(sr);
        self.drive_lin = db_to_lin(params.bbd_drive_db);
        self.output_gain_lin = db_to_lin(params.output_gain_db);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.delay_l.reset();
        self.delay_r.reset();
        self.lfo.reset();
        self.envelope.reset();
        self.drift.reset();
        self.pre_lpf_l.reset();
        self.pre_lpf_r.reset();
        self.post_lpf_l.reset();
        self.post_lpf_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.fb_l = 0.0;
        self.fb_r = 0.0;
        self.last_telemetry = TelemetrySnapshot {
            processed_frames: 0,
            envelope_amount: if self.params.envelope.enabled {
                0.0
            } else {
                1.0
            },
            lfo_quad: [0.0; 4],
            drift_left_ms: 0.0,
            drift_right_ms: 0.0,
            effective_delay_left_ms: self.params.base_delay_ms,
            effective_delay_right_ms: self.params.base_delay_ms,
            peak_output: 0.0,
        };
    }

    pub fn telemetry(&self) -> TelemetrySnapshot {
        self.last_telemetry
    }

    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> Result<(f64, f64), VibratoError> {
        if !in_l.is_finite() || !in_r.is_finite() {
            return Err(VibratoError::NonFiniteInput);
        }
        let sr = self.params.sample_rate;
        let ms_to_samp = sr * 0.001;
        let env = self.envelope.process(in_l, in_r);
        let quad = self.lfo.next_quadrature();
        let (drift_l_ms, drift_r_ms) = self.drift.next_pair_ms();

        let drive_in_l =
            apply_bbd_saturation(in_l + self.fb_l * self.params.feedback, self.drive_lin);
        let drive_in_r =
            apply_bbd_saturation(in_r + self.fb_r * self.params.feedback, self.drive_lin);

        let pre_l = self.pre_lpf_l.process(drive_in_l);
        let pre_r = self.pre_lpf_r.process(drive_in_r);

        self.delay_l.write(pre_l);
        self.delay_r.write(pre_r);

        let mod_depth = self.params.depth_ms * env;
        let (delay_l_ms, delay_r_ms, raw_wet_l, raw_wet_r) = match self.params.mode {
            ModulationMode::Vibrato => {
                let d_l =
                    clamp_delay_ms(self.params.base_delay_ms + quad[0] * mod_depth + drift_l_ms);
                let d_r =
                    clamp_delay_ms(self.params.base_delay_ms + quad[1] * mod_depth + drift_r_ms);
                let w_l = self.delay_l.read_hermite(d_l * ms_to_samp);
                let w_r = self.delay_r.read_hermite(d_r * ms_to_samp);
                (d_l, d_r, w_l, w_r)
            }
            ModulationMode::Chorus => {
                let d_l =
                    clamp_delay_ms(self.params.base_delay_ms + quad[0] * mod_depth + drift_l_ms);
                let d_r =
                    clamp_delay_ms(self.params.base_delay_ms + quad[1] * mod_depth + drift_r_ms);
                let w_l = self.delay_l.read_hermite(d_l * ms_to_samp);
                let w_r = self.delay_r.read_hermite(d_r * ms_to_samp);
                (d_l, d_r, w_l, w_r)
            }
            ModulationMode::EnsembleQuad => {
                let d0 =
                    clamp_delay_ms(self.params.base_delay_ms + quad[0] * mod_depth + drift_l_ms);
                let d1 =
                    clamp_delay_ms(self.params.base_delay_ms + quad[1] * mod_depth + drift_r_ms);
                let d2 = clamp_delay_ms(
                    self.params.base_delay_ms + quad[2] * mod_depth - drift_l_ms * 0.5,
                );
                let d3 = clamp_delay_ms(
                    self.params.base_delay_ms + quad[3] * mod_depth - drift_r_ms * 0.5,
                );
                let t0 = self.delay_l.read_hermite(d0 * ms_to_samp);
                let t1 = self.delay_r.read_hermite(d1 * ms_to_samp);
                let t2 = self.delay_l.read_hermite(d2 * ms_to_samp);
                let t3 = self.delay_r.read_hermite(d3 * ms_to_samp);
                let w_l = 0.65 * t0 + 0.35 * t2;
                let w_r = 0.65 * t1 + 0.35 * t3;
                (d0, d1, w_l, w_r)
            }
            ModulationMode::PitchDrift => {
                let slow_l = drift_l_ms * 1.35 + quad[0] * mod_depth * 0.6;
                let slow_r = drift_r_ms * 1.35 + quad[1] * mod_depth * 0.6;
                let d_l = clamp_delay_ms(self.params.base_delay_ms + slow_l);
                let d_r = clamp_delay_ms(self.params.base_delay_ms + slow_r);
                let w_l = self.delay_l.read_hermite(d_l * ms_to_samp);
                let w_r = self.delay_r.read_hermite(d_r * ms_to_samp);
                (d_l, d_r, w_l, w_r)
            }
        };

        let post_l = self.post_lpf_l.process(raw_wet_l);
        let post_r = self.post_lpf_r.process(raw_wet_r);

        let (wet_l, wet_r) = if self.params.dc_block_enabled {
            (self.dc_l.process(post_l), self.dc_r.process(post_r))
        } else {
            (post_l, post_r)
        };

        self.fb_l = clamp_f64(wet_l, -2.0, 2.0);
        self.fb_r = clamp_f64(wet_r, -2.0, 2.0);

        let (wide_l, wide_r) = apply_stereo_width(wet_l, wet_r, self.params.stereo_width);
        let mix = self.params.mix;
        let dry = 1.0 - mix;
        let out_l = (in_l * dry + wide_l * mix) * self.output_gain_lin;
        let out_r = (in_r * dry + wide_r * mix) * self.output_gain_lin;
        let safe_l = if out_l.is_finite() { out_l } else { 0.0 };
        let safe_r = if out_r.is_finite() { out_r } else { 0.0 };
        let frame_peak = max_f64(abs_f64(safe_l), abs_f64(safe_r));

        self.last_telemetry.processed_frames += 1;
        self.last_telemetry.envelope_amount = env;
        self.last_telemetry.lfo_quad = quad;
        self.last_telemetry.drift_left_ms = drift_l_ms;
        self.last_telemetry.drift_right_ms = drift_r_ms;
        self.last_telemetry.effective_delay_left_ms = delay_l_ms;
        self.last_telemetry.effective_delay_right_ms = delay_r_ms;
        if frame_peak > self.last_telemetry.peak_output {
            self.last_telemetry.peak_output = frame_peak;
        }
        Ok((safe_l, safe_r))
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), VibratoError> {
        let len = in_l.len();
        if len != in_r.len() || len != out_l.len() || len != out_r.len() {
            return Err(VibratoError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < len {
            let (l, r) = self.process_frame(in_l[i], in_r[i])?;
            out_l[i] = l;
            out_r[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn compute_state_checksum(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_u64(h, self.last_telemetry.processed_frames);
        h = fnv_f64(h, self.last_telemetry.envelope_amount);
        h = fnv_f64(h, self.last_telemetry.drift_left_ms);
        h = fnv_f64(h, self.last_telemetry.drift_right_ms);
        h = fnv_f64(h, self.last_telemetry.effective_delay_left_ms);
        h = fnv_f64(h, self.last_telemetry.effective_delay_right_ms);
        h = fnv_f64(h, self.last_telemetry.peak_output);
        h = fnv_f64(h, self.lfo.phase());
        h
    }
}

pub fn hermite_4pt(y_m1: f64, y0: f64, y1: f64, y2: f64, frac: f64) -> f64 {
    let c0 = y0;
    let c1 = 0.5 * (y1 - y_m1);
    let c2 = y_m1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - y_m1) + 1.5 * (y0 - y1);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}

fn eval_lfo(waveform: LfoWaveform, phase_turns: f64) -> f64 {
    let p = wrap_unit(phase_turns);
    match waveform {
        LfoWaveform::Sine => sin_turns(p),
        LfoWaveform::Cosine => cos_turns(p),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::VintageRoundedTri => {
            let tri = if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            };
            0.78 * tri + 0.22 * sin_turns(p)
        }
        LfoWaveform::SoftSaw => {
            let saw = p * 2.0 - 1.0;
            tanh_approx(saw * 1.4) / tanh_approx(1.4)
        }
    }
}

fn shape_envelope(ramp: f64, curve: EnvelopeCurve) -> f64 {
    let x = clamp_f64(ramp, 0.0, 1.0);
    match curve {
        EnvelopeCurve::Linear => x,
        EnvelopeCurve::SmoothStep => x * x * (3.0 - 2.0 * x),
        EnvelopeCurve::Exponential => {
            let denom = 1.0 - exp_f64(-3.5);
            if abs_f64(denom) > 1e-12 {
                (1.0 - exp_f64(-3.5 * x)) / denom
            } else {
                x
            }
        }
    }
}

fn apply_bbd_saturation(x: f64, drive_lin: f64) -> f64 {
    if drive_lin <= 1.0001 {
        return x;
    }
    let driven = x * drive_lin;
    let shaped = tanh_approx(driven);
    shaped / tanh_approx(drive_lin)
}

fn apply_stereo_width(left: f64, right: f64, width: f64) -> (f64, f64) {
    let mid = 0.5 * (left + right);
    let side = 0.5 * (left - right) * width;
    (mid + side, mid - side)
}

fn clamp_delay_ms(ms: f64) -> f64 {
    clamp_f64(ms, 0.25, MAX_BASE_DELAY_MS + MAX_DEPTH_MS + 6.0)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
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

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn wrap_unit(x: f64) -> f64 {
    let r = x - floor_f64(x);
    if r >= 1.0 {
        0.0
    } else if r < 0.0 {
        r + 1.0
    } else {
        r
    }
}

fn sin_turns(turns: f64) -> f64 {
    let p = wrap_unit(turns);
    let (quad, sign) = if p <= 0.25 {
        (p, 1.0)
    } else if p <= 0.5 {
        (0.5 - p, 1.0)
    } else if p <= 0.75 {
        (p - 0.5, -1.0)
    } else {
        (1.0 - p, -1.0)
    };
    let x = quad * TAU;
    let x2 = x * x;
    let s = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0 - x2 / 362880.0))));
    sign * s
}

fn cos_turns(turns: f64) -> f64 {
    sin_turns(turns + 0.25)
}

fn sin_rad(rad: f64) -> f64 {
    sin_turns(rad / TAU)
}

fn cos_rad(rad: f64) -> f64 {
    cos_turns(rad / TAU)
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -40.0, 40.0);
    let k = floor_f64(clamped * INV_LN2 + 0.5);
    let r = clamped - k * LN2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r2 * r * (1.0 / 6.0)
        + r2 * r2 * (1.0 / 24.0)
        + r2 * r2 * r * (1.0 / 120.0)
        + r2 * r2 * r2 * (1.0 / 720.0);
    let ki = k as i32;
    let scale = if ki >= 0 {
        let mut s = 1.0;
        let mut n = 0;
        while n < ki {
            s *= 2.0;
            n += 1;
        }
        s
    } else {
        let mut s = 1.0;
        let mut n = 0;
        let lim = -ki;
        while n < lim {
            s *= 0.5;
            n += 1;
        }
        s
    };
    poly * scale
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 12 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

fn tanh_approx(x: f64) -> f64 {
    let c = clamp_f64(x, -12.0, 12.0);
    let e2 = exp_f64(2.0 * c);
    (e2 - 1.0) / (e2 + 1.0)
}

fn db_to_lin(db: f64) -> f64 {
    exp_f64(db * LN10_OVER_20)
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        i += 1;
    }
    hash
}

fn fnv_f64(hash: u64, value: f64) -> u64 {
    fnv_u64(hash, value.to_bits())
}

#[cfg(test)]
mod tests;
